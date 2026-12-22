use std::collections::BTreeMap;
#[cfg(windows)]
use std::ffi::OsStr;
use std::ffi::OsString;
use std::fmt;
use std::io::Write;
use std::path::{Path, PathBuf};

use falcon_ax::access::Level;
use falcon_ax::attach::TOKEN_VAR;
use falcon_ax::ax::{find_program, search_dirs};
use serde::Deserialize;
use serde_json::json;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Like {
    Claude,
    Codex,
    Droid,
}

impl Like {
    pub const ALL: [Like; 3] = [Like::Claude, Like::Codex, Like::Droid];

    fn program(self) -> &'static str {
        match self {
            Like::Claude => "claude",
            Like::Codex => "codex",
            Like::Droid => "droid",
        }
    }

    pub fn shown(self) -> &'static str {
        match self {
            Like::Claude => "Claude",
            Like::Codex => "Codex",
            Like::Droid => "Droid",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Agent {
    pub name: String,
    pub like: Like,
    pub program: PathBuf,
    pub env: Vec<(String, String)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Configured {
    name: String,
    like: Like,
    program: String,
    #[serde(default)]
    env: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    #[serde(default)]
    agents: Vec<Configured>,
    #[serde(default)]
    level: Level,
}

#[derive(Debug, PartialEq)]
pub enum ConfigError {
    Unreadable {
        file: PathBuf,
        cause: String,
    },
    Malformed {
        file: PathBuf,
        cause: String,
    },
    NoProgram {
        file: PathBuf,
        agent: String,
        program: String,
    },
    UnsetVariable {
        file: PathBuf,
        agent: String,
        key: String,
        from: String,
    },
    SameName {
        file: PathBuf,
        agent: String,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Unreadable { file, cause } => write!(f, "{}: {cause}", file.display()),
            ConfigError::Malformed { file, cause } => write!(
                f,
                "{}: {cause}; each agent needs name, like (claude, codex or droid) and program",
                file.display()
            ),
            ConfigError::NoProgram {
                file,
                agent,
                program,
            } => write!(
                f,
                "{}: agent {agent} names the program {program}, which is not on this computer",
                file.display()
            ),
            ConfigError::UnsetVariable {
                file,
                agent,
                key,
                from,
            } => write!(
                f,
                "{}: agent {agent} takes {key} from ${from}, which is not set",
                file.display()
            ),
            ConfigError::SameName { file, agent } => write!(
                f,
                "{}: two agents are named {agent}; give each its own name",
                file.display()
            ),
        }
    }
}

fn read(file: &Path) -> Result<Option<ConfigFile>, ConfigError> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(ConfigError::Unreadable {
                file: file.to_path_buf(),
                cause: error.to_string(),
            });
        }
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| ConfigError::Malformed {
            file: file.to_path_buf(),
            cause: error.to_string(),
        })
}

pub fn level(file: &Path) -> Result<Level, ConfigError> {
    Ok(read(file)?.map(|config| config.level).unwrap_or_default())
}

pub fn detect(dirs: &[PathBuf]) -> Vec<Agent> {
    Like::ALL
        .iter()
        .filter_map(|&like| {
            find_program(like.program(), dirs).map(|program| Agent {
                name: like.shown().to_owned(),
                like,
                program,
                env: Vec::new(),
            })
        })
        .collect()
}

fn value_of(
    file: &Path,
    agent: &str,
    key: String,
    value: String,
    lookup: &impl Fn(&str) -> Option<String>,
) -> Result<(String, String), ConfigError> {
    if let Some(literal) = value.strip_prefix("$$") {
        return Ok((key, format!("${literal}")));
    }
    match value.strip_prefix('$') {
        Some(from) => lookup(from)
            .map(|value| (key.clone(), value))
            .ok_or_else(|| ConfigError::UnsetVariable {
                file: file.to_path_buf(),
                agent: agent.to_owned(),
                key,
                from: from.to_owned(),
            }),
        None => Ok((key, value)),
    }
}

pub fn configured(
    file: &Path,
    dirs: &[PathBuf],
    lookup: impl Fn(&str) -> Option<String>,
) -> Result<Vec<Agent>, ConfigError> {
    let Some(config) = read(file)? else {
        return Ok(Vec::new());
    };
    let mut agents = Vec::new();
    for agent in config.agents {
        if agents.iter().any(|known: &Agent| known.name == agent.name) {
            return Err(ConfigError::SameName {
                file: file.to_path_buf(),
                agent: agent.name,
            });
        }
        let program = find_program(&agent.program, dirs).ok_or_else(|| ConfigError::NoProgram {
            file: file.to_path_buf(),
            agent: agent.name.clone(),
            program: agent.program.clone(),
        })?;
        let env = agent
            .env
            .into_iter()
            .map(|(key, value)| value_of(file, &agent.name, key, value, &lookup))
            .collect::<Result<_, _>>()?;
        agents.push(Agent {
            name: agent.name,
            like: agent.like,
            program,
            env,
        });
    }
    Ok(agents)
}

pub struct Home {
    pub config: PathBuf,
    pub dirs: Vec<PathBuf>,
    pub falcon: Option<PathBuf>,
}

impl Home {
    pub fn of_this_computer() -> Home {
        let base = falcon_plugins::config_dir().join("agent");
        let dirs = search_dirs(
            std::env::var_os("PATH").as_deref(),
            std::env::var_os("HOME").map(PathBuf::from).as_deref(),
        );
        Home {
            config: base.join("agents.json"),
            falcon: falcon_cli(&dirs),
            dirs,
        }
    }

    #[cfg(test)]
    pub fn in_folder(base: &Path, dirs: Vec<PathBuf>, falcon: Option<PathBuf>) -> Home {
        Home {
            config: base.join("agents.json"),
            dirs,
            falcon,
        }
    }
}

const MISSING_FALCON_CLI: &str = concat!(
    "Falcon CLI was not found. For development, build falcon and falcon-app together ",
    "(on Windows, run scripts/start-dev.ps1). For an installed build, reinstall Falcon ",
    "or put the falcon executable on PATH."
);

fn falcon_cli(dirs: &[PathBuf]) -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "falcon.exe"
    } else {
        "falcon"
    };
    let beside = std::env::current_exe().ok().and_then(|exe| {
        exe.ancestors()
            .skip(1)
            .take(2)
            .map(|dir| dir.join(name))
            .find(|path| path.is_file())
    });
    beside.or_else(|| find_program("falcon", dirs))
}

pub struct TempMcpConfig {
    pub path: PathBuf,
}

impl Drop for TempMcpConfig {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

pub struct LaunchProfile {
    pub name: String,
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub env: Vec<(OsString, OsString)>,
    pub cwd: PathBuf,
    pub(crate) mcp_config: Option<TempMcpConfig>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Claude,
    Codex,
    Shell,
}

fn env_for(
    agent: Option<&Agent>,
    name: &str,
    cwd: &Path,
    run: &str,
    attach: Option<(u16, &str)>,
    falcon: Option<&Path>,
) -> Vec<(OsString, OsString)> {
    let mut env = agent.map_or_else(Vec::new, |agent| {
        agent
            .env
            .iter()
            .map(|(key, value)| (OsString::from(key), OsString::from(value)))
            .collect()
    });
    env.retain(|(key, _)| {
        !key.to_str().is_some_and(|key| {
            key.eq_ignore_ascii_case("FALCON_ATTACH_PORT") || key.eq_ignore_ascii_case(TOKEN_VAR)
        })
    });
    env.push((OsString::from("FALCON_AGENT_NAME"), OsString::from(name)));
    env.push((OsString::from("FALCON_AGENT_RUN"), OsString::from(run)));
    env.push((OsString::from("TERM"), OsString::from("xterm-256color")));
    env.push((OsString::from("COLORTERM"), OsString::from("truecolor")));
    if let Some((port, token)) = attach {
        env.push((
            OsString::from("FALCON_ATTACH_PORT"),
            OsString::from(port.to_string()),
        ));
        env.push((OsString::from(TOKEN_VAR), OsString::from(token)));
    }
    if let Some(falcon) = falcon.and_then(Path::parent) {
        let current = env
            .iter()
            .rev()
            .find(|(key, _)| {
                key.to_str()
                    .is_some_and(|key| key.eq_ignore_ascii_case("PATH"))
            })
            .map(|(_, path)| path.clone())
            .or_else(|| std::env::var_os("PATH"))
            .unwrap_or_default();
        let mut path = falcon.as_os_str().to_os_string();
        path.push(if cfg!(windows) { ";" } else { ":" });
        path.push(current);
        env.push(("PATH".into(), path));
    }
    env.push((OsString::from("PWD"), cwd.as_os_str().to_owned()));
    env
}

fn mcp_file(falcon: &Path, port: u16, name: &str, run: &str) -> Result<TempMcpConfig, String> {
    let falcon = falcon
        .to_str()
        .ok_or_else(|| "the falcon executable path is not valid UTF-8".to_owned())?;
    let path = std::env::temp_dir().join(format!("falcon-mcp-{}.json", uuid::Uuid::new_v4()));
    let mut env = serde_json::Map::new();
    env.insert("FALCON_AGENT_NAME".to_owned(), json!(name));
    env.insert("FALCON_AGENT_RUN".to_owned(), json!(run));
    env.insert(TOKEN_VAR.to_owned(), json!(format!("${{{TOKEN_VAR}}}")));
    let value = json!({"mcpServers":{"falcon":{"type":"stdio","command":falcon,"args":["mcp","--attach",port.to_string()],"env":env}}});
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&path).map_err(|error| error.to_string())?;
    let config = TempMcpConfig { path };
    file.write_all(&serde_json::to_vec(&value).expect("MCP configuration serializes"))
        .map_err(|error| error.to_string())?;
    Ok(config)
}

pub fn build(
    kind: Kind,
    cwd: &Path,
    home: &Home,
    attach: Option<(u16, &str)>,
    run: &str,
) -> Result<LaunchProfile, String> {
    if !cwd.is_absolute() {
        return Err(format!(
            "terminal working directory is not absolute: {}",
            cwd.display()
        ));
    }
    if kind != Kind::Shell && attach.is_none() {
        return Err("Falcon's attach listener is unavailable".to_owned());
    }
    let agent = match kind {
        Kind::Claude | Kind::Codex => {
            let own = configured(&home.config, &home.dirs, |name| std::env::var(name).ok())
                .map_err(|error| error.to_string())?;
            let like = if kind == Kind::Claude {
                Like::Claude
            } else {
                Like::Codex
            };
            own.iter()
                .find(|agent| agent.like == like)
                .cloned()
                .or_else(|| {
                    detect(&home.dirs)
                        .into_iter()
                        .find(|agent| agent.like == like)
                })
        }
        Kind::Shell => None,
    };
    let (program, name) = match (&kind, &agent) {
        (Kind::Shell, _) => {
            #[cfg(windows)]
            {
                (
                    PathBuf::from(
                        std::env::var_os("ComSpec").unwrap_or_else(|| OsString::from("cmd.exe")),
                    ),
                    "Shell".to_owned(),
                )
            }
            #[cfg(not(windows))]
            {
                (
                    PathBuf::from(
                        std::env::var_os("SHELL").unwrap_or_else(|| OsString::from("/bin/sh")),
                    ),
                    "Shell".to_owned(),
                )
            }
        }
        (_, Some(agent)) => (agent.program.clone(), agent.name.clone()),
        _ => return Err(format!("{} is not installed or configured", kind.name())),
    };
    let mut args = Vec::new();
    let mut mcp_config = None;
    if let Some((port, _)) = attach {
        match kind {
            Kind::Claude => {
                let falcon = home
                    .falcon
                    .as_deref()
                    .ok_or(MISSING_FALCON_CLI)?;
                let config = mcp_file(falcon, port, &name, run)?;
                args.extend([
                    OsString::from("--mcp-config"),
                    config.path.clone().into_os_string(),
                ]);
                mcp_config = Some(config);
            }
            Kind::Codex => {
                let falcon = home
                    .falcon
                    .as_deref()
                    .ok_or(MISSING_FALCON_CLI)?;
                let falcon = falcon
                    .to_str()
                    .ok_or_else(|| "the falcon executable path is not valid UTF-8".to_owned())?;
                args.extend([
                    OsString::from("-c"),
                    OsString::from(format!(
                        "mcp_servers.falcon.command={}",
                        serde_json::to_string(falcon).unwrap()
                    )),
                ]);
                args.extend([
                    OsString::from("-c"),
                    OsString::from(
                        "mcp_servers.falcon.args=[\"mcp\",\"--attach\",\"".to_owned()
                            + &port.to_string()
                            + "\"]",
                    ),
                ]);
                args.extend([
                    OsString::from("-c"),
                    OsString::from(format!(
                        "mcp_servers.falcon.env_vars=[{}]",
                        serde_json::to_string(TOKEN_VAR).unwrap()
                    )),
                ]);
                args.extend([
                    OsString::from("-c"),
                    OsString::from(format!(
                        "mcp_servers.falcon.env.FALCON_AGENT_NAME={}",
                        serde_json::to_string(&name).unwrap()
                    )),
                ]);
                args.extend([
                    OsString::from("-c"),
                    OsString::from(format!(
                        "mcp_servers.falcon.env.FALCON_AGENT_RUN={}",
                        serde_json::to_string(run).unwrap()
                    )),
                ]);
                args.extend([
                    OsString::from("-c"),
                    OsString::from("mcp_servers.falcon.tool_timeout_sec=86400"),
                ]);
            }
            Kind::Shell => {}
        }
    }
    #[cfg(windows)]
    if kind == Kind::Shell {
        args.push(OsString::from("/k"));
    }
    #[cfg(not(windows))]
    if kind == Kind::Shell {
        args.push(OsString::from("-i"));
    }
    #[cfg(windows)]
    let mut program = program;
    #[cfg(windows)]
    if matches!(
        program.extension().and_then(OsStr::to_str),
        Some("cmd" | "bat")
    ) {
        let command = std::iter::once(program.to_string_lossy().to_string())
            .chain(args.iter().map(|arg| arg.to_string_lossy().to_string()))
            .map(|arg| format!("\"{}\"", arg.replace('"', "\\\"")))
            .collect::<Vec<_>>()
            .join(" ");
        args = vec![
            OsString::from("/d"),
            OsString::from("/s"),
            OsString::from("/c"),
            OsString::from(command),
        ];
        program =
            PathBuf::from(std::env::var_os("ComSpec").unwrap_or_else(|| OsString::from("cmd.exe")));
    }
    Ok(LaunchProfile {
        name: name.clone(),
        program,
        args,
        env: env_for(
            agent.as_ref(),
            &name,
            cwd,
            run,
            attach,
            home.falcon.as_deref(),
        ),
        cwd: cwd.to_path_buf(),
        mcp_config,
    })
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Claude => "Claude",
            Kind::Codex => "Codex",
            Kind::Shell => "shell",
        }
    }
}
