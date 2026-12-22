use std::io::{IsTerminal, Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::time::Duration;

use falcon_ax::access::{Access, Level, asked_level};
use falcon_ax::attach::MAX_LINE_BYTES;
use falcon_ax::{ax, do_tool};
use falcon_engine::ax::toon;
use serde_json::{Value, json};

use crate::mcp::Recover;
use crate::session::{Session, agent_open};
use crate::surface::do_once;

pub const USAGE: &str = "usage: falcon do PROJECT CODE [--save] [--json] [--level LEVEL]

Runs one JavaScript script on one project, for agents without MCP. The script is the body of a function: return the result, and call falcon.* as in falcon mcp's do tool (falcon ax search QUERY finds the names).
  PROJECT         a .kicad_pro, .kicad_pcb or .kicad_sch file, its name without extension, or a folder holding one design; only this path is opened, nothing is created, and a path outside its folder needs level all.
  CODE            the script, or - to read it from standard input (at most 4194304 bytes, as in falcon mcp)
  --save          run for real and write the project through the checked save, as do {save: true} does; without it the script is a preview, its edits are shown and rolled back, and nothing is written
  --json          print one JSON object: ok, exit, mode, level, saved, dropped_unsaved_edits and the reply or error
  --level LEVEL   read, design, project or all; the stricter of --level and FALCON_LEVEL wins, and the project's own pin can only lower it (default project)
A script runs at most 120 seconds. A save that the checks hold back (new errors, changed rules, unchecked files) is refused, and falcon do has no accept or expected_rules: use falcon mcp for that.
Exit codes: 0 done, 1 failed, 2 bad command line, 3 --save did not save. Unsaved design edits are dropped. Direct file outputs such as registered libraries can survive a refused save. Check the files in the reply. No draft, result id or job outlives this command.";

const FAILED: i32 = 1;
const USAGE_ERROR: i32 = 2;
const NOT_SAVED: i32 = 3;

struct Request {
    project: String,
    code: String,
    save: bool,
    json: bool,
    level: Option<Level>,
}

struct Done {
    exit: i32,
    level: Level,
    reply: Result<Value, String>,
    saved: bool,
    dropped: bool,
    draft: Option<String>,
    stopped: Option<&'static str>,
}

impl Done {
    fn failed(level: Level, message: String) -> Done {
        Done { exit: FAILED, level, reply: Err(message), saved: false, dropped: false, draft: None, stopped: None }
    }
}

fn parse(args: &[String], variable: Option<&str>) -> Result<Request, String> {
    let (mut words, mut save, mut json, mut flag): (Vec<String>, bool, bool, Option<String>) = (Vec::new(), false, false, None);
    let mut rest = args.iter();
    while let Some(word) = rest.next() {
        if word == "--" {
            words.extend(rest.by_ref().cloned());
            break;
        } else if word == "--save" {
            save = true;
        } else if word == "--json" {
            json = true;
        } else if word == "--level" || word.starts_with("--level=") {
            if flag.is_some() {
                return Err("--level is given twice".to_owned());
            }
            flag = Some(match word.strip_prefix("--level=") {
                Some(value) => value.to_owned(),
                None => rest.next().ok_or("--level needs read, design, project or all")?.clone(),
            });
        } else if word.len() > 1 && word.starts_with('-') {
            return Err(format!("unknown option {word}; to pass a script that starts with - give it after -- or on standard input with -"));
        } else {
            words.push(word.clone());
        }
    }
    let [project, code] = <[String; 2]>::try_from(words).map_err(|words| match words.len() {
        0 => "falcon do needs PROJECT and CODE".to_owned(),
        1 => "falcon do needs CODE after PROJECT; pass - to read the script from standard input".to_owned(),
        count => format!("falcon do takes PROJECT and one CODE argument, not {count} words; quote the script as one argument, or pass - and send it on standard input"),
    })?;
    if project.is_empty() {
        return Err("PROJECT is empty".to_owned());
    }
    Ok(Request { project, code, save, json, level: asked_level(flag.as_deref(), variable)? })
}

fn script(bytes: Vec<u8>) -> Result<String, String> {
    if bytes.len() > MAX_LINE_BYTES {
        return Err(format!("the script is over {MAX_LINE_BYTES} bytes, the most falcon mcp takes; split the work into smaller scripts"));
    }
    let text = String::from_utf8(bytes).map_err(|_| "the script is not UTF-8".to_owned())?;
    if text.trim().is_empty() {
        return Err("the script is empty".to_owned());
    }
    Ok(text)
}

fn stdin_script() -> Result<String, String> {
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return Err("CODE is - but standard input is a terminal; pipe the script in, for example: cat script.js | falcon do PROJECT -".to_owned());
    }
    let mut bytes = Vec::new();
    stdin.lock().take(MAX_LINE_BYTES as u64 + 1).read_to_end(&mut bytes).map_err(|error| format!("cannot read the script from standard input: {error}"))?;
    script(bytes)
}

fn say(text: &str) {
    let _ = writeln!(std::io::stdout().lock(), "{text}");
}

fn cause(panic: &(dyn std::any::Any + Send)) -> &str {
    panic.downcast_ref::<String>().map(String::as_str).or_else(|| panic.downcast_ref::<&str>().copied()).unwrap_or("no message")
}

fn once(request: &Request, code: String) -> Done {
    let asked = Path::new(&request.project);
    if !asked.exists() && ax::design_file(asked).is_none() {
        return Done::failed(request.level.unwrap_or_default(), format!("no project at {}. falcon do opens an existing project and never creates one; falcon mcp creates one with do {{path, create: true}}", request.project));
    }
    let mut session = Session::new(None);
    session.access = Access::new(request.level.unwrap_or_default());
    if let Err(message) = agent_open(&mut session, "open", json!({ "path": request.project })) {
        return Done::failed(session.access.level(), message);
    }
    let level = session.access.level();
    if request.save {
        if level < Level::Design {
            return Done::failed(level, format!("--save needs level design or higher, and this run is at level {} (from --level, FALCON_LEVEL or the project's .falcon/agent-level)", level.name()));
        }
        if let Err(why) = session.recovery.before_write() {
            return Done::failed(level, format!("{why} falcon do keeps no draft and cannot recover one; use falcon mcp for that."));
        }
    }
    let mut draft = None;
    if let Some(engine) = &session.engine {
        draft = session.recovery.note(engine);
    }
    let job = Recover::begin_call(&mut session);
    job.bound(Duration::from_secs(do_tool::LIMIT_SECONDS));
    let args = if request.save { json!({ "code": code, "save": true }) } else { json!({ "code": code, "preview": true }) };
    let mut panicked = false;
    let reply = match catch_unwind(AssertUnwindSafe(|| do_once(&mut session, args))) {
        Ok(reply) => reply.and_then(|output| serde_json::from_str::<Value>(&output.text).map_err(|error| format!("could not decode the script report ({error}). Check the project files before retrying"))),
        Err(panic) => {
            panicked = true;
            let message = format!("Falcon failed inside do: {}. The run was abandoned; check the project files before relying on them", cause(panic.as_ref()));
            Recover::recover(&mut session);
            Err(message)
        }
    };
    let stopped = job.stopped_because();
    let mut dropped = panicked;
    if session.has_unsaved() {
        if let Some(engine) = &session.engine {
            session.recovery.leave(engine);
        }
        dropped = true;
    }
    let saved = reply.as_ref().is_ok_and(|reply| reply["persisted"] == true);
    let exit = match &reply {
        Err(_) => FAILED,
        Ok(_) if request.save && !saved => NOT_SAVED,
        Ok(value) if stopped.is_some() || !value["build_failed"].is_null() => FAILED,
        Ok(_) => 0,
    };
    Done { exit, level, reply, saved, dropped, draft, stopped }
}

fn report(request: &Request, done: &Done) {
    let mode = if request.save { "save" } else { "preview" };
    if request.json {
        let mut object = json!({ "ok": done.exit == 0, "exit": done.exit, "mode": mode, "level": done.level.name(), "saved": done.saved, "dropped_unsaved_edits": done.dropped });
        match &done.reply {
            Ok(reply) => object["reply"] = reply.clone(),
            Err(message) => object["error"] = serde_json::from_str::<Value>(message).ok().filter(Value::is_object).unwrap_or_else(|| json!(message)),
        }
        if let Some(note) = &done.draft {
            object["recovery_draft"] = json!(note);
        }
        if let Some(why) = done.stopped {
            object["stopped"] = json!(why);
        }
        say(&object.to_string());
        return;
    }
    match &done.reply {
        Ok(reply) => say(toon::to_string(reply).trim_end()),
        Err(message) => eprintln!("{}", message.trim_end()),
    }
    if let Some(note) = &done.draft {
        eprintln!("{}", note.trim_end());
    }
    let status = match (&done.reply, request.save, done.saved) {
        (_, true, true) => "saved: the checked save wrote the project.".to_owned(),
        (Err(_), true, _) => "NOT SAVED: the run failed. Unsaved edits were dropped and no draft was kept; check the project files if the message above names a write.".to_owned(),
        (Ok(_), true, false) => "NOT SAVED: the checked save refused or failed (see saved above). Unsaved edits were dropped and no draft was kept; fix the cause and run it again.".to_owned(),
        (_, false, _) if done.exit != 0 => "preview failed. No design edits were kept.".to_owned(),
        (_, false, _) => "preview only: nothing was written. Run it again with --save to apply it.".to_owned(),
    };
    eprintln!("falcon do: {status}");
    if let Some(why) = done.stopped {
        eprintln!("falcon do: stopped ({why}); the result is incomplete.");
    }
}

pub fn run(args: &[String]) -> i32 {
    let variable = std::env::var("FALCON_LEVEL").ok().filter(|word| !word.is_empty());
    let request = match parse(args, variable.as_deref()) {
        Ok(request) => request,
        Err(message) => {
            eprintln!("falcon do: {message}\nusage: falcon do PROJECT CODE [--save] [--json] [--level LEVEL]; falcon do --help explains it");
            return USAGE_ERROR;
        }
    };
    let code = if request.code == "-" { stdin_script() } else { script(request.code.clone().into_bytes()) };
    let code = match code {
        Ok(code) => code,
        Err(message) => {
            eprintln!("falcon do: {message}");
            return USAGE_ERROR;
        }
    };
    let done = once(&request, code);
    report(&request, &done);
    done.exit
}
