use falcon_ax::attach::DEFAULT_PORT;
use falcon_ax::cli::argparse::Command;
use falcon_ax::cli::{FALCON_COMMANDS, tree};
use falcon_ax::{exporters, parts, plot, studio, update};
use falcon_render::model3d::pbr::Preset;

const MCP: &str = "usage: falcon mcp [PROJECT] [--level LEVEL] [--full-tools]
       falcon mcp --attach [PORT] [--level LEVEL]
The default tools are open, search, do and render. Use --full-tools for the complete list, 32 per page via nextCursor. An attached app uses the default tools.
The stricter of --level and FALCON_LEVEL wins.";

pub fn answer(args: &[String]) -> Option<String> {
    if !args.iter().any(|arg| arg == "--help" || arg == "-h") {
        return None;
    }
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let studio_flag = words.contains(&"--studio");
    let text = match words.as_slice() {
        ["ax" | "sim", ..]
        | ["sch", "sim" | "diff", ..]
        | ["fab", "check", ..]
        | ["pcb", "fab" | "ibom" | "stitch" | "autoroute" | "models" | "stackup" | "diff", ..] => return None,
        ["do", ..] => crate::once::USAGE.to_string(),
        ["mcp", ..] if words.iter().any(|word| *word == "--attach" || word.starts_with("--attach=")) => attach(),
        ["mcp", ..] => MCP.to_string(),
        ["api", ..] => falcon_ax::cli::api::USAGE.to_string(),
        ["render", ..] => falcon_ax::preview::USAGE.to_string(),
        [name @ ("parts" | "lib"), rest @ ..] => parts_help(name, rest)?,
        ["plugin", rest @ ..] => plugin(rest)?,
        ["fab", ..] => format!("usage: falcon fab <check>\n{}", extensions("fab")),
        ["pcb", "export", "pcb3d", ..] => studio::PCB3D_USAGE.to_string(),
        ["pcb", "export", "glb", ..] if studio_flag => studio::GLB_USAGE.to_string(),
        ["pcb", "render", ..] if studio_flag => studio_render(),
        ["pcb", "place", ..] => exporters::PLACE_USAGE.to_string(),
        ["pcb", "jobfile", ..] => exporters::JOBFILE_USAGE.to_string(),
        ["pcb", "vrml", ..] => format!("{}\nThe other options are those of falcon pcb export vrml. Units are millimetres.", exporters::VRML_USAGE),
        ["pcb", "drill", ..] => drill(),
        ["pcb", "plot", ..] => plot::USAGE.to_string(),
        ["pcb", "update", ..] => update::USAGE.to_string(),
        _ => from_tree(&words),
    };
    Some(text.trim_end().to_string())
}

pub fn relabel(args: &[String], stdout: &str) -> String {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let root = tree();
    let (chain, label) = match words.as_slice() {
        ["pcb", name @ ("drill" | "vrml"), ..] => (located(&root, &["pcb", "export", *name]), format!("falcon pcb {name}")),
        _ => {
            let chain = located(&root, &words);
            let label = falcon_path(&chain);
            (chain, label)
        }
    };
    let kicad = match chain.as_slice() {
        [.., parent, command] => format!("{} {}", parent.name, command.name),
        _ => root.name.to_string(),
    };
    stdout.replacen(&format!("Usage: {kicad} ["), &format!("Usage: {label} ["), 1)
}

fn located<'a>(root: &'a Command, words: &[&str]) -> Vec<&'a Command> {
    let mut chain = vec![root];
    for word in words.iter().filter(|word| !word.starts_with('-')) {
        let Some(next) = chain[chain.len() - 1].find(word) else { break };
        chain.push(next);
    }
    chain
}

fn falcon_path(chain: &[&Command]) -> String {
    chain.iter().skip(1).fold("falcon".to_string(), |path, command| format!("{path} {}", command.name))
}

fn from_tree(words: &[&str]) -> String {
    let root = tree();
    let chain = located(&root, words);
    let path = falcon_path(&chain);
    let mut text = chain[chain.len() - 1].help(&path);
    if let Some(prefix) = path.strip_prefix("falcon ") {
        text.push_str(&extensions(prefix));
    }
    text
}

fn extensions(prefix: &str) -> String {
    let lines: String = FALCON_COMMANDS
        .iter()
        .filter(|(name, _)| {
            matches!(prefix, "sym" | "fp") && *name == "parts check"
                || name.strip_prefix(prefix).is_some_and(|rest| rest.starts_with(' '))
        })
        .map(|(name, about)| format!("  {name:<24}{about}\n"))
        .collect();
    if lines.is_empty() { lines } else { format!("\nFalcon commands:\n{lines}") }
}

fn attach() -> String {
    format!(
        "usage: falcon mcp --attach [PORT] [--level LEVEL]

Serves MCP over stdio for a running falcon-app, on the design that the app has open.
  PORT            the app's agent port (default: FALCON_ATTACH_PORT, else {DEFAULT_PORT})
  --level LEVEL   read, design, project or all. The stricter of --level and FALCON_LEVEL wins."
    )
}

fn parts_help(command: &str, rest: &[&str]) -> Option<String> {
    let line = |name: &str| {
        let found = parts::USAGE.lines().find(|line| line.contains(&format!("falcon parts {name} ")))?;
        Some(format!("usage: {}", found.trim().trim_start_matches("usage: ").replacen("parts", command, 1)))
    };
    match *rest.first()? {
        "check" => Some(format!("{}\n\n{}", line("check")?, parts::CHECK_HELP)),
        "create-part" => Some(format!("{}\n\n{}", line("create-part")?, falcon_engine::parts::spec_help())),
        name @ ("import" | "search") => line(name),
        flag if flag.starts_with('-') => Some(parts::USAGE.replace("falcon parts ", &format!("falcon {command} "))),
        _ => None,
    }
}

fn plugin(rest: &[&str]) -> Option<String> {
    let usage = falcon_ax::plugin::run(&[]).stderr;
    let name = *rest.first()?;
    if name.starts_with('-') {
        return Some(usage);
    }
    let mut lines = usage.lines().skip_while(|line| !line.strip_prefix("  ").and_then(|line| line.strip_prefix(name)).is_some_and(|after| after.starts_with(' ')));
    let first = lines.next()?.trim_start();
    let more: String = lines.take_while(|line| line.starts_with("      ")).map(|line| format!("\n{line}")).collect();
    Some(format!("usage: falcon plugin {first}{more}\n{}", usage.lines().last()?))
}

fn drill() -> String {
    let root = tree();
    let chain = located(&root, &["pcb", "export", "drill"]);
    format!(
        "{}\nFalcon options:\n  --drill-offset X,Y      drill origin in nanometres, instead of --drill-origin\n  --gerber-format-unset   with --format gerber, keep the writer's own coordinate format",
        chain[chain.len() - 1].help("falcon pcb drill")
    )
}

fn studio_render() -> String {
    let presets: Vec<&str> = Preset::ALL.iter().map(|preset| preset.key()).collect();
    format!(
        "usage: falcon pcb render --studio [PRESET] [--turntable N] [--bench N] [--no-synth] [render options] BOARD

  --studio [PRESET]   studio lighting; PRESET is one of {}
  --turntable N       N frames from 2 to 1440, and an MP4 when ffmpeg is on the PATH
  --bench N           time N frames
  --no-synth          use installed 3D models only
--quality, --floor and the --light options do not apply with --studio.

{}",
        presets.join(", "),
        from_tree(&["pcb", "render"])
    )
}
