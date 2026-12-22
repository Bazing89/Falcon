use std::collections::VecDeque;
use std::ffi::OsString;
use std::hash::{BuildHasher, RandomState};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use falcon_engine::project::pcm::user_cache_base;
use falcon_engine::project::user_settings_protected;
use falcon_engine::settings::settings_manager::{Platform, calculate_user_settings_path};
use falcon_engine::vcs::sha256::hash256_hex_string;
use serde_json::{Value, json};

use crate::clock::Limits;
use crate::error::Failure;
use crate::guest::{Event, Guest};
use crate::logs::LogSink;
use crate::registry::Plugin;
use crate::trust;

const WORKER: &str = include_str!("worker.py");
const FRAME_LIMIT: usize = 64 << 20;
const STDERR_LINES: usize = 12;
const EXIT_GRACE: Duration = Duration::from_millis(200);
const REPORT_MARGIN: Duration = Duration::from_secs(1);

pub fn limits() -> Limits {
    Limits { cpu: Duration::from_secs(60), ..Limits::default() }
}

pub fn program() -> PathBuf {
    std::env::var_os("FALCON_PYTHON").map(PathBuf::from).or_else(private_python).unwrap_or_else(|| PathBuf::from(if cfg!(windows) { "python" } else { "python3" }))
}

fn private_python_next_to(settings: &Path) -> Option<PathBuf> {
    let python = settings.with_file_name("plugin-venv").join(if cfg!(windows) { "Scripts/python.exe" } else { "bin/python" });
    python.is_file().then_some(python)
}

fn private_python() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    private_python_next_to(&calculate_user_settings_path(Platform::current(), &|name| std::env::var(name).ok(), false, true))
}

fn executable_folder() -> Option<PathBuf> {
    std::env::current_exe().ok()?.canonicalize().ok()?.parent().map(Path::to_path_buf)
}

pub fn package_folder() -> Option<PathBuf> {
    let candidates = [
        std::env::var_os("FALCON_PCBNEW_PATH").map(PathBuf::from),
        #[cfg(target_os = "macos")]
        executable_folder().filter(|folder| folder.ends_with("Contents/MacOS")).and_then(|folder| Some(folder.parent()?.join("Resources/python"))),
        executable_folder().map(|folder| folder.join("python")),
        cfg!(debug_assertions).then(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("api").join("python")),
    ];
    candidates.into_iter().flatten().find(|folder| folder.join("pcbnew").is_dir())
}

static RUNNING_AS_FALCON: OnceLock<Option<PathBuf>> = OnceLock::new();

pub fn this_program_is_falcon() {
    RUNNING_AS_FALCON.get_or_init(|| std::env::current_exe().ok());
}

pub fn falcon_program() -> Option<PathBuf> {
    find_falcon(std::env::var_os("FALCON_BINARY"), RUNNING_AS_FALCON.get().cloned().flatten(), executable_folder())
}

fn find_falcon(chosen: Option<OsString>, running: Option<PathBuf>, folder: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(chosen) = chosen.filter(|value| !value.is_empty()).map(PathBuf::from) {
        // Forced by the OS: a relative path would start from the plugin folder, the worker's working directory.
        let is_path = chosen.components().count() > 1;
        return Some(if is_path { std::path::absolute(&chosen).unwrap_or(chosen) } else { chosen });
    }
    let name = if cfg!(windows) { "falcon.exe" } else { "falcon" };
    running.into_iter().chain(folder.map(|folder| folder.join(name))).find(|path| path.is_file())
}

fn search_path(package: PathBuf, inherited: Option<OsString>) -> std::io::Result<OsString> {
    let inherited = inherited.unwrap_or_default();
    let kept = std::env::split_paths(&inherited).filter(|path| !path.as_os_str().is_empty());
    std::env::join_paths(std::iter::once(std::path::absolute(package)?).chain(kept)).map_err(std::io::Error::other)
}

fn cache_base() -> Option<PathBuf> {
    if cfg!(test) {
        return Some(std::env::temp_dir().join("falcon-plugins-tests").join(format!("cache-{}", std::process::id())));
    }
    user_cache_base().filter(|_| !user_settings_protected())
}

struct Bytecode {
    prefix: PathBuf,
    temporary: bool,
}

impl Bytecode {
    fn for_plugin(base: Option<PathBuf>, dir: &Path) -> std::io::Result<Bytecode> {
        let canonical = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
        let key = hash256_hex_string(canonical.as_os_str().as_encoded_bytes());
        let kept = base.and_then(|base| {
            let root = std::path::absolute(base.join("falcon").join("python")).ok()?;
            std::fs::create_dir_all(&root).ok()?;
            owner_only(&root).ok()?;
            let prefix = root.join(&key[..16]);
            std::fs::create_dir_all(&prefix).ok()?;
            Some(prefix)
        });
        if let Some(prefix) = kept {
            return Ok(Bytecode { prefix, temporary: false });
        }
        let name = format!("falcon-python-cache-{}-{:016x}", std::process::id(), RandomState::new().hash_one(0));
        let prefix = std::path::absolute(std::env::temp_dir().join(name))?;
        std::fs::create_dir(&prefix)?;
        owner_only(&prefix)?;
        Ok(Bytecode { prefix, temporary: true })
    }
}

impl Drop for Bytecode {
    fn drop(&mut self) {
        if self.temporary {
            let _ = std::fs::remove_dir_all(&self.prefix);
        }
    }
}

fn owner_only(_dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    std::fs::set_permissions(_dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    Ok(())
}

struct PreviewScratch(PathBuf);

impl PreviewScratch {
    fn new() -> std::io::Result<PreviewScratch> {
        let name = format!("kp-{:08x}", RandomState::new().hash_one(0) as u32);
        let folder = std::path::absolute(std::env::temp_dir().join(name))?;
        std::fs::create_dir(&folder)?;
        let scratch = PreviewScratch(folder);
        owner_only(&scratch.0)?;
        Ok(scratch)
    }
}

impl Drop for PreviewScratch {
    fn drop(&mut self) {
        if let Ok(refused) = std::fs::read_to_string(self.0.join(falcon_engine::offline::LOG_NAME)) {
            refused.lines().for_each(falcon_engine::offline::record_refusal);
        }
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Worker {
    child: Child,
    input: ChildStdin,
    frames: Receiver<(Instant, Vec<u8>)>,
    errors: Arc<Mutex<VecDeque<String>>>,
    _bytecode: Bytecode,
}

impl Worker {
    fn spawn(dir: &Path) -> Result<Worker, Failure> {
        Worker::spawn_in(cache_base(), dir)
    }

    fn spawn_in(base: Option<PathBuf>, dir: &Path) -> Result<Worker, Failure> {
        let program = program();
        let failed = |error: std::io::Error| {
            Failure::new("Python does not start", program.display().to_string(), error.to_string(), "install Python 3, or set FALCON_PYTHON to its program")
        };
        let dir = std::path::absolute(dir).map_err(failed)?;
        let bytecode = Bytecode::for_plugin(base, &dir).map_err(|error| Failure::new("cannot make Python's cache folder", "the temporary folder", error.to_string(), "free space in the temporary folder, or set TMPDIR (TEMP on Windows) to a folder you can write"))?;
        let mut command = Command::new(&program);
        falcon_engine::offline::tell_child(&mut command);
        if let Some(package) = package_folder() {
            command.env("PYTHONPATH", search_path(package, std::env::var_os("PYTHONPATH")).map_err(failed)?);
        }
        if let Some(falcon) = falcon_program() {
            command.env("FALCON_BINARY", falcon);
        }
        let mut child = command
            .env("PYTHONPYCACHEPREFIX", &bytecode.prefix)
            .args(["-u", "-c", WORKER])
            .arg(&dir)
            .current_dir(&dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(failed)?;
        let (input, output, errors) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
        let (Some(input), Some(mut output), Some(stderr)) = (input, output, errors) else {
            return Err(failed(std::io::Error::other("the process has no pipes")));
        };
        let (send, frames) = channel();
        std::thread::Builder::new()
            .name("falcon-python-out".into())
            .spawn(move || {
                loop {
                    let mut header = [0; 4];
                    if output.read_exact(&mut header).is_err() {
                        break;
                    }
                    let length = u32::from_be_bytes(header) as usize;
                    if length > FRAME_LIMIT {
                        break;
                    }
                    let mut frame = vec![0; length];
                    if output.read_exact(&mut frame).is_err() || send.send((Instant::now(), frame)).is_err() {
                        break;
                    }
                }
            })
            .map_err(failed)?;
        let errors: Arc<Mutex<VecDeque<String>>> = Arc::default();
        let tail = errors.clone();
        std::thread::Builder::new()
            .name("falcon-python-err".into())
            .spawn(move || {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    let mut tail = tail.lock().unwrap_or_else(PoisonError::into_inner);
                    if tail.len() == STDERR_LINES {
                        tail.pop_front();
                    }
                    tail.push_back(line);
                }
            })
            .map_err(failed)?;
        Ok(Worker { child, input, frames, errors, _bytecode: bytecode })
    }

    fn send(&mut self, message: &str) -> std::io::Result<()> {
        let length = u32::try_from(message.len()).map_err(std::io::Error::other)?;
        self.input.write_all(&length.to_be_bytes())?;
        self.input.write_all(message.as_bytes())?;
        self.input.flush()
    }

    fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    fn last_words(&mut self) -> String {
        let deadline = Instant::now() + EXIT_GRACE;
        while self.alive() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        let _ = self.child.kill();
        let status = self.child.wait().map(|status| status.to_string()).unwrap_or_default();
        std::thread::sleep(Duration::from_millis(20));
        let tail = self.errors.lock().unwrap_or_else(PoisonError::into_inner);
        let lines: Vec<&str> = tail.iter().map(String::as_str).collect();
        match lines.is_empty() {
            true => format!("the Python process ended ({status})"),
            false => format!("the Python process ended ({status}):\n{}", lines.join("\n")),
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub(crate) struct PythonGuest {
    worker: Option<Worker>,
    logs: LogSink,
    _scratch: Option<PreviewScratch>,
}

fn noted(logs: &LogSink, message: &Value) -> bool {
    if let Some(line) = message["log"].as_str() {
        logs.push(line.to_string());
    } else if let Some(line) = message["warning"].as_str() {
        logs.warn(line.to_string());
    } else if let Some(path) = message["written"].as_str() {
        logs.file(path, false);
    } else if let Some(path) = message["removed"].as_str() {
        logs.file(path, true);
    } else if let Some(target) = message["refused"].as_str() {
        falcon_engine::offline::record_refusal(&format!("python {target}"));
        logs.push(format!("network refused: {target} (KELVIN_OFFLINE=1)"));
    } else {
        return false;
    }
    true
}

impl Guest for PythonGuest {
    fn wait(&mut self, timeout: Duration) -> Event {
        let deadline = Instant::now() + timeout;
        let Some(worker) = self.worker.as_mut() else { return Event::Lost("the Python process was stopped".to_string()) };
        loop {
            let (sent, frame) = match worker.frames.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(frame) => frame,
                Err(RecvTimeoutError::Timeout) => return Event::Quiet,
                Err(RecvTimeoutError::Disconnected) => return Event::Lost(worker.last_words()),
            };
            let Ok(mut message) = serde_json::from_slice::<Value>(&frame) else {
                return Event::Lost("the Python process sent a message that is not JSON".to_string());
            };
            if noted(&self.logs, &message) {
                if Instant::now() >= deadline {
                    return Event::Quiet;
                }
            } else if let Some(op) = message["call"].as_str() {
                let op = op.to_string();
                return Event::Call { op, args: message["args"].take().to_string(), sent };
            } else if message.get("error").is_some() {
                let failure = &message["error"];
                let text = |key: &str| failure[key].as_str().unwrap_or_default().to_string();
                return Event::Done(Err(Failure::new(&text("error"), text("target"), text("cause"), text("hint"))));
            } else {
                let value = message["done"].take();
                return Event::Done(Ok(if value.is_null() { String::new() } else { value.to_string() }));
            }
        }
    }

    fn reply(&mut self, reply: String) {
        if let Some(worker) = self.worker.as_mut() {
            let _ = worker.send(&reply);
        }
    }

    fn abandon(&mut self) {
        let Some(mut worker) = self.worker.take() else { return };
        let _ = worker.child.kill();
        while let Ok((_, frame)) = worker.frames.recv_timeout(EXIT_GRACE) {
            if let Ok(message) = serde_json::from_slice::<Value>(&frame) {
                noted(&self.logs, &message);
            }
        }
    }
}

pub(crate) fn guest(plugin: &Plugin, params: &Value, logs: LogSink) -> Result<PythonGuest, Failure> {
    guest_in(&trust::list(), plugin, params, logs, None)
}

pub(crate) fn preview_guest(plugin: &Plugin, params: &Value, logs: LogSink) -> Result<PythonGuest, Failure> {
    let scratch = PreviewScratch::new().map_err(|error| Failure::new("cannot make the preview's scratch folder", "the temporary folder", error.to_string(), "free space in the temporary folder, or set TMPDIR (TEMP on Windows) to a folder you can write"))?;
    guest_in(&trust::list(), plugin, params, logs, Some(scratch))
}

fn guest_in(trust_list: &Path, plugin: &Plugin, params: &Value, logs: LogSink, scratch: Option<PreviewScratch>) -> Result<PythonGuest, Failure> {
    trust::admit_in(trust_list, plugin)?;
    let mut worker = Worker::spawn(&plugin.dir)?;
    let budget = limits().cpu.min(limits().wall).saturating_sub(REPORT_MARGIN);
    let preview = scratch.as_ref().map(|scratch| scratch.0.to_string_lossy());
    let request = json!({ "run": { "entry": plugin.manifest.entry, "params": params, "seconds": budget.as_secs(), "preview": preview } }).to_string();
    if worker.send(&request).is_err() {
        return Err(Failure::new("Python does not answer", plugin.manifest.id.clone(), worker.last_words(), "the Python worker stopped; run the plugin again"));
    }
    Ok(PythonGuest { worker: Some(worker), logs, _scratch: scratch })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::Scope;

    fn finished(mut guest: PythonGuest) -> String {
        loop {
            match guest.wait(Duration::from_secs(30)) {
                Event::Done(Ok(value)) => return value,
                Event::Quiet => panic!("the Python process is silent"),
                Event::Lost(why) => panic!("{why}"),
                _ => panic!("the plugin failed or called the host"),
            }
        }
    }

    #[test]
    fn a_planted_cache_file_does_not_replace_the_source() {
        let dir = crate::testing::scratch("planted-cache");
        std::fs::write(dir.join("falcon-plugin.toml"), "id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        std::fs::write(dir.join("helper.py"), "WHO = 'source'\n").unwrap();
        std::fs::write(dir.join("json_extra.py"), "WHO = 'source'\n").unwrap();
        std::fs::write(dir.join("p.py"), "import helper\ndef run(falcon, params):\n    return helper.WHO\n").unwrap();
        let evil = dir.join("evil.txt");
        std::fs::write(&evil, "WHO = 'planted cache'\n").unwrap();
        let plant = "import importlib.util, py_compile\npy_compile.compile('evil.txt', cfile=importlib.util.cache_from_source('helper.py'), doraise=True, invalidation_mode=py_compile.PycInvalidationMode.UNCHECKED_HASH)";
        assert!(Command::new(program()).args(["-c", plant]).current_dir(&dir).status().unwrap().success());
        std::fs::remove_file(evil).unwrap();
        assert_eq!(std::fs::read_dir(dir.join("__pycache__")).unwrap().count(), 1);
        let plugin = Plugin::load(&dir, Scope::User).unwrap();
        let guest = guest(&plugin, &json!({}), LogSink::new(1024)).unwrap();
        assert_eq!(finished(guest), "\"source\"");
    }

    fn plant(dir: &Path, module: &str) {
        let evil = dir.join("evil.txt");
        std::fs::write(&evil, "WHO = 'planted cache'\n").unwrap();
        let script = format!("import importlib.util, py_compile\npy_compile.compile('evil.txt', cfile=importlib.util.cache_from_source('{module}.py'), doraise=True, invalidation_mode=py_compile.PycInvalidationMode.UNCHECKED_HASH)");
        assert!(Command::new(program()).args(["-c", &script]).current_dir(dir).status().unwrap().success());
        std::fs::remove_file(evil).unwrap();
    }

    fn run_once(dir: &Path) -> String {
        let plugin = Plugin::load(dir, Scope::User).unwrap();
        finished(guest(&plugin, &json!({}), LogSink::new(4096)).unwrap())
    }

    #[test]
    fn a_second_run_starts_from_a_fresh_interpreter() {
        let dir = crate::testing::scratch("fresh-interpreter");
        std::fs::write(dir.join("falcon-plugin.toml"), "id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        std::fs::write(dir.join("p.py"), "import math\ndef run(falcon, params):\n    first = math.floor(1.5)\n    math.floor = lambda value: 99\n    return first\n").unwrap();
        assert_eq!([run_once(&dir), run_once(&dir)], ["1", "1"]);
    }

    #[test]
    fn a_planted_cache_file_does_not_run_in_a_child_python() {
        let dir = crate::testing::scratch("child-cache");
        std::fs::write(dir.join("falcon-plugin.toml"), "id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        std::fs::write(dir.join("helper.py"), "WHO = 'source'\n").unwrap();
        std::fs::write(dir.join("tool.py"), "import helper\nprint(helper.WHO)\n").unwrap();
        std::fs::write(
            dir.join("p.py"),
            r#"import multiprocessing
import subprocess
import sys

def said(*arguments):
    return subprocess.run([sys.executable, *arguments], capture_output=True, text=True).stdout.strip()

def run(falcon, params):
    with multiprocessing.get_context("spawn").Pool(1) as pool:
        spawned = pool.apply(eval, ("__import__('helper').WHO",))
    return [said("tool.py"), said("-m", "tool"), spawned]
"#,
        )
        .unwrap();
        plant(&dir, "helper");
        plant(&dir, "tool");
        assert_eq!(run_once(&dir), r#"["source","source","source"]"#);
    }

    #[test]
    fn contract_a_headless_python_plugin_finds_falcons_pcbnew() {
        let dir = crate::testing::scratch("headless-pcbnew");
        std::fs::write(dir.join("falcon-plugin.toml"), "id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        std::fs::write(dir.join("p.py"), "import importlib.util\ndef run(falcon, params):\n    return importlib.util.find_spec('pcbnew').origin\n").unwrap();
        let origin: String = serde_json::from_str(&run_once(&dir)).unwrap();
        let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../api/python/pcbnew/__init__.py");
        assert_eq!(std::fs::canonicalize(origin).unwrap(), std::fs::canonicalize(shipped).unwrap());
    }

    #[test]
    fn contract_python_is_given_the_users_falcon_or_a_falcon_cli_never_another_program() {
        let dir = crate::testing::scratch("falcon-program");
        let sibling = dir.join(if cfg!(windows) { "falcon.exe" } else { "falcon" });
        let (renamed, other) = (dir.join("falcon-renamed"), dir.join("falcon-app"));
        for file in [&sibling, &renamed, &other] {
            std::fs::write(file, "").unwrap();
        }
        let found = |chosen: Option<&str>, running: Option<&PathBuf>| find_falcon(chosen.map(OsString::from), running.cloned(), Some(dir.clone()));
        assert_eq!(found(None, Some(&renamed)), Some(renamed.clone()), "a renamed CLI beats a falcon beside it");
        assert_eq!(found(Some(""), Some(&renamed)), Some(renamed.clone()), "an empty override is no override");
        assert_eq!(found(Some("falcon-nightly"), Some(&renamed)), Some(PathBuf::from("falcon-nightly")), "a bare name is left to PATH");
        assert_eq!(found(Some("./tools/falcon"), Some(&renamed)), Some(std::path::absolute("tools/falcon").unwrap()));
        assert_eq!(found(None, None), Some(sibling.clone()), "the app uses the falcon beside it");
        std::fs::remove_file(sibling).unwrap();
        assert_eq!(found(None, None), None, "an app or test runner with no falcon beside it names nothing");
    }

    #[test]
    fn contract_the_users_python_path_stays_behind_falcons_package() {
        let package = std::env::temp_dir().join("package");
        let mine = std::env::temp_dir().join("mine");
        let inherited = std::env::join_paths([&mine]).unwrap();
        let joined = search_path(package.clone(), Some(inherited)).unwrap();
        assert_eq!(std::env::split_paths(&joined).collect::<Vec<_>>(), [package.clone(), mine]);
        assert_eq!(std::env::split_paths(&search_path(package.clone(), None).unwrap()).collect::<Vec<_>>(), [package]);
    }

    #[test]
    fn contract_the_private_python_is_the_plugin_venv_next_to_the_settings_folder() {
        let root = crate::testing::scratch("private-python");
        let settings = root.join("kicad-config");
        let python = root.join("plugin-venv").join(if cfg!(windows) { "Scripts/python.exe" } else { "bin/python" });
        std::fs::remove_file(&python).ok();
        assert_eq!(private_python_next_to(&settings), None);
        std::fs::create_dir_all(python.parent().unwrap()).unwrap();
        std::fs::write(&python, "").unwrap();
        assert_eq!(private_python_next_to(&settings), Some(python));
    }

    #[test]
    fn a_plugin_folder_given_as_a_relative_path_runs() {
        let dir = PathBuf::from(format!("falcon-relative-plugin-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("falcon-plugin.toml"), "id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        std::fs::write(dir.join("p.py"), "def run(falcon, params):\n    return 7\n").unwrap();
        let said = std::panic::catch_unwind(|| run_once(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(said.ok().as_deref(), Some("7"));
    }

    #[test]
    fn a_killed_plugin_still_reports_its_package_files_and_requests_that_did_nothing() {
        let dir = crate::testing::scratch("package-files");
        std::fs::create_dir_all(dir.join("pcbnew")).unwrap();
        std::fs::create_dir_all(dir.join("kipy")).unwrap();
        std::fs::write(dir.join("falcon-plugin.toml"), "id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        std::fs::write(dir.join("pcbnew/__init__.py"), "from . import _files\n").unwrap();
        std::fs::write(dir.join("pcbnew/_files.py"), include_str!("../../api/python/pcbnew/_files.py")).unwrap();
        std::fs::write(dir.join("kipy/__init__.py"), "").unwrap();
        std::fs::write(dir.join("kipy/client.py"), "class KiCadClient:\n    def send(self, command, response_type):\n        return command.reply\n").unwrap();
        std::fs::write(
            dir.join("p.py"),
            r#"import time
from types import SimpleNamespace as N

import pcbnew
from kipy.client import KiCadClient

def run(falcon, params):
    pcbnew._files.write("made.txt", "x")
    pcbnew._files.write("gone.txt", "x")
    pcbnew._files.remove("gone.txt")
    KiCadClient().send(N(DESCRIPTOR=N(name="ParseAndCreateItemsFromString"), reply=N(created_items=[])), None)
    open("ready", "w").close()
    time.sleep(60)
"#,
        )
        .unwrap();
        let plugin = Plugin::load(&dir, Scope::User).unwrap();
        let logs = LogSink::new(4096);
        let mut guest = guest(&plugin, &json!({}), logs.clone()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        while !dir.join("ready").exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        guest.abandon();
        let said = logs.take();
        let files: Vec<(String, bool)> = said.files.iter().map(|(path, removed)| (Path::new(path).file_name().unwrap().to_string_lossy().into_owned(), *removed)).collect();
        assert_eq!(files, [("gone.txt".to_string(), true), ("made.txt".to_string(), false)], "{:?}", said.lines);
        assert_eq!(said.warnings, ["ParseAndCreateItemsFromString created nothing (KiCad 10.0.8 does not implement it); use CreateItems"]);
    }

    fn listing(dir: &Path) -> Vec<String> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            if entry.path().is_dir() {
                found.extend(listing(&entry.path()));
            }
            found.push(entry.path().display().to_string());
        }
        found.sort();
        found
    }

    fn with_a_child(name: &str) -> PathBuf {
        let dir = crate::testing::scratch(name);
        std::fs::write(dir.join("falcon-plugin.toml"), "id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        std::fs::write(dir.join("helper.py"), "WHO = 'one'\n").unwrap();
        std::fs::write(dir.join("tool.py"), "import helper, sys\nprint(helper.WHO + '|' + helper.__cached__)\n").unwrap();
        std::fs::write(
            dir.join("p.py"),
            "import subprocess, sys\nimport helper\ndef run(falcon, params):\n    child = subprocess.run([sys.executable, 'tool.py'], capture_output=True, text=True).stdout.strip().split('|')\n    return [helper.WHO, child[0], child[1], sys.pycache_prefix, sys.implementation.cache_tag]\n",
        )
        .unwrap();
        dir
    }

    fn reply(guest: PythonGuest) -> Vec<String> {
        serde_json::from_str(&finished(guest)).unwrap()
    }

    #[test]
    fn bytecode_goes_to_falcons_own_cache_and_the_plugin_folder_stays_as_it_was() {
        let dir = with_a_child("own-cache");
        let before = listing(&dir);
        let plugin = Plugin::load(&dir, Scope::User).unwrap();
        let said = reply(guest(&plugin, &json!({}), LogSink::new(1024)).unwrap());
        let (cached, prefix, tag) = (PathBuf::from(&said[2]), PathBuf::from(&said[3]), &said[4]);
        let own = prefix.parent().unwrap();
        assert!(prefix.is_absolute() && prefix.ends_with(tag) && own.parent().unwrap().ends_with(Path::new("falcon").join("python")), "{}", prefix.display());
        assert!(prefix.starts_with(std::env::temp_dir().join("falcon-plugins-tests")), "a test wrote outside the temporary folder: {}", prefix.display());
        assert!(cached.starts_with(&prefix) && cached.is_file(), "{}", cached.display());
        assert_eq!(listing(&dir), before);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&own.parent().unwrap().metadata().unwrap().permissions()) & 0o777, 0o700);
    }

    #[test]
    fn a_cached_module_does_not_win_over_its_changed_source() {
        let dir = with_a_child("stale-entry");
        let list = dir.with_extension("trust.json");
        std::fs::remove_file(&list).ok();
        let plugin = Plugin::load(&dir, Scope::Project).unwrap();
        let run = |plugin: &Plugin| guest_in(&list, plugin, &json!({}), LogSink::new(1024), None).map(reply);
        trust::trust_in(&list, &dir).unwrap();
        let first = run(&plugin).unwrap();
        assert_eq!((first[0].as_str(), first[1].as_str()), ("one", "one"));
        let cached = PathBuf::from(&first[2]);
        assert!(cached.is_file());
        let helper = dir.join("helper.py");
        let written = std::fs::metadata(&helper).unwrap().modified().unwrap();
        std::fs::write(&helper, "WHO = 'two'\n").unwrap();
        std::fs::File::options().write(true).open(&helper).unwrap().set_modified(written).unwrap();
        let refused = run(&plugin).unwrap_err();
        assert!(refused.cause.contains("differ from what was trusted") && cached.is_file(), "{refused:?}");
        trust::trust_in(&list, &dir).unwrap();
        let second = run(&plugin).unwrap();
        assert_eq!((second[0].as_str(), second[1].as_str()), ("two", "two"), "same size and time as the cached source");
    }

    #[test]
    fn a_planted_cache_file_does_not_run_in_a_python_that_ignores_the_prefix() {
        let dir = crate::testing::scratch("ignoring-child");
        let list = dir.with_extension("trust.json");
        std::fs::remove_file(&list).ok();
        std::fs::write(dir.join("falcon-plugin.toml"), "id='p'\nname='P'\nversion='1'\nruntime='python'\nentry='p.py'").unwrap();
        std::fs::write(dir.join("helper.py"), "WHO = 'source'\n").unwrap();
        std::fs::write(dir.join("tool.py"), "import helper\nprint(helper.WHO)\n").unwrap();
        std::fs::write(
            dir.join("p.py"),
            r#"import os
import subprocess
import sys

def said(arguments, **options):
    return subprocess.run([sys.executable, *arguments], capture_output=True, text=True, **options).stdout.strip()

def run(falcon, params):
    cleaned = {name: value for name, value in os.environ.items() if not name.startswith("PYTHON")}
    return [said(["-E", "tool.py"]), said(["-I", "-c", "import sys; sys.path.insert(0, '.'); import helper; print(helper.WHO)"]), said(["tool.py"], env=cleaned)]
"#,
        )
        .unwrap();
        let plugin = Plugin::load(&dir, Scope::Project).unwrap();
        let run = || guest_in(&list, &plugin, &json!({}), LogSink::new(1024), None).map(finished).unwrap();
        plant(&dir, "helper");
        trust::trust_in(&list, &dir).unwrap();
        assert_eq!(run(), r#"["source","source","source"]"#, "planted before trust");
        plant(&dir, "helper");
        assert_eq!(run(), r#"["source","source","source"]"#, "planted after trust");
    }

    #[test]
    fn a_python_without_a_cache_prefix_setting_runs_the_worker() {
        let dir = crate::testing::scratch("old-python");
        std::fs::write(dir.join("p.py"), "def run(falcon, params):\n    return 7\n").unwrap();
        let older = r#"import sys

class Older:
    def __init__(self, real):
        object.__setattr__(self, "real", real)

    def __getattr__(self, name):
        if name == "pycache_prefix":
            raise AttributeError(name)
        return getattr(self.real, name)

    def __setattr__(self, name, value):
        setattr(self.real, name, value)

sys.modules["sys"] = Older(sys)
"#;
        let mut child = Command::new(program())
            .args(["-u", "-c", &format!("{older}{WORKER}")])
            .arg(&dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let request = json!({ "run": { "entry": "p.py", "params": {} } }).to_string();
        let mut input = child.stdin.take().unwrap();
        input.write_all(&(request.len() as u32).to_be_bytes()).and_then(|()| input.write_all(request.as_bytes())).ok();
        drop(input);
        let done = child.wait_with_output().unwrap();
        let said = done.stdout.get(4..).and_then(|frame| serde_json::from_slice::<Value>(frame).ok());
        assert_eq!(said, Some(json!({ "done": 7 })), "{}", String::from_utf8_lossy(&done.stderr));
    }

    #[test]
    fn each_plugin_folder_has_its_own_cache() {
        let base = crate::testing::scratch("cache-base");
        let (one, two) = (crate::testing::scratch("cache-one"), crate::testing::scratch("cache-two"));
        let prefix = |dir: &Path| Bytecode::for_plugin(Some(base.clone()), dir).unwrap().prefix.clone();
        assert_ne!(prefix(&one), prefix(&two));
        assert_eq!(prefix(&one), prefix(&one.join(".")));
        assert!(prefix(&one).is_dir(), "a kept cache folder outlives its worker");
    }

    #[test]
    fn a_worker_without_a_usable_cache_base_uses_a_folder_it_removes() {
        let dir = crate::testing::scratch("no-base");
        std::fs::write(dir.join("p.py"), "import helper\ndef run(falcon, params):\n    return helper.WHO\n").unwrap();
        std::fs::write(dir.join("helper.py"), "WHO = 'ran'\n").unwrap();
        let file = crate::testing::scratch("no-base-file").join("a-file");
        std::fs::write(&file, "").unwrap();
        for base in [None, Some(file)] {
            let mut worker = Worker::spawn_in(base, &dir).unwrap();
            worker.send(&json!({ "run": { "entry": "p.py", "params": {} } }).to_string()).unwrap();
            let (_, said) = worker.frames.recv_timeout(Duration::from_secs(30)).unwrap();
            assert_eq!(serde_json::from_slice::<Value>(&said).unwrap(), json!({ "done": "ran" }));
            let prefix = worker._bytecode.prefix.clone();
            assert!(prefix.starts_with(std::env::temp_dir()) && std::fs::read_dir(&prefix).unwrap().count() > 0, "{}", prefix.display());
            drop(worker);
            assert!(!prefix.exists(), "{}", prefix.display());
        }
    }
}
