use std::sync::mpsc::Sender;

use falcon_ax::attach::tool_name;
use falcon_ax::ax::{Out, Syntax};
use falcon_ax::codemode;
use falcon_engine::ax::{self as facade, Edited};
use falcon_engine::core::{Applied, Author, Call, Diff, Engine, QUERIES, Transaction, describe};
use falcon_plugins::Failure;
use serde_json::Value;

use super::{BoardChange, State, to_value};
use crate::shell::feedback::Kind;

pub(super) fn said(failure: &Failure, named: Option<Out>) -> String {
    match named {
        Some(out) => codemode::failed(failure, &[], out),
        None => failure.to_string(),
    }
}

fn shown(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(|item| item.as_str().map_or_else(|| item.to_string(), str::to_owned)).collect::<Vec<_>>().join(" "),
        other => other.to_string(),
    }
}

fn title(call: &Call) -> &'static str {
    falcon_engine::core::find_command(&call.command).map_or("Change the design", |def| def.title)
}

fn shown_call(s: &State, call: &Call) -> String {
    let args = &call.args;
    let ids = args["ids"].as_array().into_iter().flatten().chain(args.get("id"));
    let refs = ids.filter_map(Value::as_str).filter_map(falcon_engine::kiid::Kiid::parse).map(|id| {
        s.names().reference(id).or_else(|| crate::shell::tools::board::description(s, id).map(|(kind, _)| kind)).unwrap_or_else(|| "the item".to_owned())
    }).collect::<Vec<_>>();
    let subject = refs.join(", ");
    if call.command == "item.move" && !subject.is_empty() {
        let mut line = format!("Move {subject}");
        for (axis, negative, positive) in [("dx", "left", "right"), ("dy", "up", "down")] {
            if let Some(nm) = args[axis].as_i64().filter(|n| *n != 0) {
                let direction = if nm < 0 { negative } else { positive };
                let nm = nm.unsigned_abs();
                let fraction = format!("{:06}", nm % 1_000_000);
                let precision = fraction.trim_end_matches('0').len().max(2);
                line.push_str(&format!(" {}.{} mm {direction}", nm / 1_000_000, &fraction[..precision]));
            }
        }
        return line;
    }
    if call.command == "label.add" {
        let kind = crate::shell::names::item_kind(args["kind"].as_str().unwrap_or("label"));
        return format!("Add {} {}", kind.to_lowercase(), args["text"].as_str().unwrap_or_default());
    }
    if subject.is_empty() { title(call).to_owned() } else { format!("{} · {subject}", title(call)) }
}

fn file_line(call: &Call) -> Option<String> {
    let named = falcon_plugins::file_arguments(&call.command, &call.args);
    if named.is_empty() {
        return None;
    }
    let paths = named.iter().map(|(key, value)| format!("{} {}", key.replace('_', " "), shown(value))).collect::<Vec<_>>().join(", ");
    Some(format!("{} · {paths}", title(call)).chars().map(|c| if c.is_control() { ' ' } else { c }).collect())
}

pub(super) fn card_lines(s: &State, calls: &[Call], asked: &[Call], summary: usize) -> (Vec<String>, usize) {
    let mut lines: Vec<String> = asked.iter().filter_map(file_line).collect();
    let files = lines.len();
    lines.extend(calls.iter().filter(|call| falcon_plugins::file_arguments(&call.command, &call.args).is_empty()).take(summary.saturating_sub(files)).map(|call| shown_call(s, call)));
    if calls.len() > lines.len() {
        lines.push(format!("and {} more", calls.len() - lines.len()));
    }
    (lines, files)
}

pub(super) fn barred(tool: &str, args: &Value) -> Option<String> {
    let mcp = Some(Out { format: Default::default(), syntax: Syntax::Mcp });
    let queried = match tool {
        "query" => args["name"].as_str().and_then(|name| falcon_plugins::barred_query(name, &args["args"])),
        _ => QUERIES.iter().find(|def| tool_name(def.name) == tool).and_then(|def| falcon_plugins::barred_query(def.name, args)),
    };
    if let Some(failure) = queried {
        return Some(said(&failure, mcp));
    }
    let previews = tool == "preview_batch" || (tool == "edit" && args["preview"].as_bool() == Some(true));
    let calls = previews.then(|| serde_json::from_value::<Vec<Call>>(args["calls"].clone()).ok()).flatten()?;
    falcon_plugins::refused_in_preview(&calls).err().map(|failure| said(&failure, mcp.filter(|_| tool == "edit")))
}

pub(super) fn apply_for_agent(engine: &mut Engine, calls: Vec<Call>, agent: Author, named: Option<Out>) -> Result<(Value, Applied), (String, String)> {
    match named {
        Some(out) => facade::apply_resolved(engine, calls, agent).map(|(edited, applied)| (serde_json::json!({ "text": out.text(&edited, &edited.next) }), applied)).map_err(|error| (out.error(&error), error.cause)),
        None => engine.apply(Transaction { label: describe(&calls), author: agent, calls }).map(|applied| (to_value(&applied), applied)).map_err(|error| (error.to_string(), error.to_string())),
    }
}

impl State {
    pub(super) fn nothing_to_review(&mut self, session: u64, calls: Vec<Call>, named: Option<Out>, reply: Sender<Result<Value, String>>, diff: Diff) {
        if falcon_plugins::runs_alone(&calls) {
            let author = self.agent_name(session);
            return self.run_alone(calls, author, named, reply);
        }
        let revision = self.engine.as_ref().map_or(0, Engine::revision);
        let _ = reply.send(Ok(match named {
            Some(out) => {
                let unchanged = Edited { revision, applied: false, description: describe(&calls), warnings: Vec::new(), added: 0, changed: 0, removed: 0, steps: None, stopped_at: None, unrouted: None, items: Vec::new(), output: Vec::new(), next: Vec::new() };
                serde_json::json!({ "text": out.text(&unchanged, &[]) })
            }
            None => serde_json::json!({ "diff": diff }),
        }));
    }

    fn run_alone(&mut self, calls: Vec<Call>, author: String, named: Option<Out>, reply: Sender<Result<Value, String>>) {
        let title = describe(&calls);
        let engine = self.engine.as_mut().expect("a proposal needs a project");
        let board = match apply_for_agent(engine, calls, Author::Agent { name: author.clone() }, named) {
            Ok((answer, applied)) => {
                let board = self.board_change(&applied.diff);
                let _ = reply.send(Ok(answer));
                self.say(Kind::Agent, "Run for an agent", format!("{title}, by {author}."));
                board
            }
            Err((answer, cause)) => {
                let _ = reply.send(Err(answer));
                let words = self.refusal_words(cause);
                self.say(Kind::Refusal { near: None }, "The agent's call failed", words);
                BoardChange::None
            }
        };
        self.refresh(board);
    }
}

#[cfg(test)]
mod tests;
