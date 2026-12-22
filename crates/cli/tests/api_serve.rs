use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const BOARD: &str = r#"(kicad_pcb (version 20260206) (generator "pcbnew") (generator_version "10.0") (general (thickness 1.6)) (paper "A4") (layers (0 "F.Cu" signal) (2 "B.Cu" signal) (25 "Edge.Cuts" user)))"#;

struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("falcon-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("t.kicad_pcb"), BOARD).unwrap();
    dir
}

fn serve(dir: &Path, socket: &Path, idle: &str) -> Server {
    let child = Command::new(env!("CARGO_BIN_EXE_falcon"))
        .current_dir(dir)
        .args(["api", "serve", "t.kicad_pcb", "--exit-after-idle", idle, "--socket"])
        .arg(socket)
        .env("KELVIN_OFFLINE", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    Server(child)
}

fn ready_lines(server: &mut Server) -> Vec<String> {
    let stdout = server.0.stdout.take().unwrap();
    BufReader::new(stdout).lines().map(Result::unwrap).take(3).collect()
}

fn finish(server: &mut Server) -> (Option<i32>, String) {
    let started = Instant::now();
    let status = loop {
        if let Some(status) = server.0.try_wait().unwrap() {
            break status;
        }
        assert!(started.elapsed() < Duration::from_secs(20), "the server did not end");
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut errors = String::new();
    server.0.stderr.take().unwrap().read_to_string(&mut errors).unwrap();
    (status.code(), errors)
}

fn connect(socket: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    std::os::unix::net::UnixStream::connect(socket)?;
    #[cfg(windows)]
    std::fs::File::options().read(true).write(true).open(format!(r"\\.\pipe\{}", socket.display()))?;
    Ok(())
}

#[test]
fn contract_api_serve_says_ready_once_it_accepts_and_exits_cleanly_when_idle() {
    let dir = project("serve-idle");
    let socket = dir.join("s.sock");
    let started = Instant::now();
    let mut server = serve(&dir, &socket, "1");
    let lines = ready_lines(&mut server);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[0], format!("KICAD_API_SOCKET=ipc://{}", socket.display()));
    assert!(lines[1].strip_prefix("KICAD_API_TOKEN=").is_some_and(|token| !token.is_empty()), "{lines:?}");
    assert_eq!(lines[2], "FALCON_API_READY=1");
    connect(&socket).expect("a client connects as soon as the server says ready");
    let (code, errors) = finish(&mut server);
    assert_eq!(code, Some(0), "{errors}");
    assert!(started.elapsed() >= Duration::from_secs(1), "the server ended before the idle time");
    assert!(errors.contains("stopped after 1 s with no request") && !errors.contains("discarded"), "{errors}");
    assert!(!socket.exists());
    assert_eq!(std::fs::read_dir(&dir).unwrap().filter(|entry| entry.as_ref().unwrap().path().extension().is_some_and(|ext| ext == "lck")).count(), 0);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn contract_api_serve_on_a_taken_socket_names_it_and_never_says_ready() {
    let first_dir = project("serve-taken-first");
    let second_dir = project("serve-taken-second");
    let socket = first_dir.join("s.sock");
    let mut first = serve(&first_dir, &socket, "60");
    assert_eq!(ready_lines(&mut first).len(), 3);
    let mut second = serve(&second_dir, &socket, "1");
    assert_eq!(ready_lines(&mut second), Vec::<String>::new());
    let (code, errors) = finish(&mut second);
    assert_eq!(code, Some(2), "{errors}");
    assert!(errors.contains("cannot listen on") && errors.contains("s.sock") && errors.contains("--socket"), "{errors}");
    connect(&socket).expect("the first server still listens");
    drop(first);
    std::fs::remove_dir_all(first_dir).unwrap();
    std::fs::remove_dir_all(second_dir).unwrap();
}

#[test]
fn contract_api_serve_refuses_an_idle_time_outside_its_bounds_and_opens_nothing() {
    let dir = project("serve-bounds");
    for idle in ["0", "86401", "1.5", "soon"] {
        let mut server = serve(&dir, &dir.join("s.sock"), idle);
        assert_eq!(ready_lines(&mut server), Vec::<String>::new(), "{idle}");
        let (code, errors) = finish(&mut server);
        assert_eq!(code, Some(1), "{idle}: {errors}");
        assert!(errors.contains("from 1 to 86400"), "{idle}: {errors}");
    }
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn closing_the_parent_pipe_releases_the_same_board_for_the_next_python_server() {
    let dir = project("serve-reopen");
    for _ in 0..2 {
        let child = Command::new(env!("CARGO_BIN_EXE_falcon"))
            .current_dir(&dir)
            .args(["api", "serve", "t.kicad_pcb", "--exit-on-eof", "--socket"])
            .arg(dir.join("api.sock"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut server = Server(child);
        assert_eq!(ready_lines(&mut server).last().map(String::as_str), Some("FALCON_API_READY=1"));
        drop(server.0.stdin.take());
        let (code, errors) = finish(&mut server);
        assert_eq!(code, Some(0), "{errors}");
        assert!(!dir.join("~t.kicad_pcb.lck").exists());
    }
    std::fs::remove_dir_all(dir).unwrap();
}
