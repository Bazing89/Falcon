use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use rune::Waker;
use vt100::{Callbacks, Parser, Screen};

use super::LaunchProfile;

mod process_tree;

pub(super) struct TerminalSession {
    pub parser: Arc<Mutex<Parser<Replies>>>,
    master: Box<dyn MasterPty + Send>,
    writer: SyncSender<Vec<u8>>,
    stop: Option<Sender<()>>,
    status: Arc<Status>,
    _profile: LaunchProfile,
}

#[derive(Default)]
struct Status {
    exited: AtomicBool,
    eof: AtomicBool,
    changed: AtomicBool,
    wake: Option<Waker>,
}

impl Status {
    fn publish(&self) {
        if !self.changed.swap(true, Ordering::AcqRel)
            && let Some(wake) = &self.wake
        {
            wake();
        }
    }
}

impl TerminalSession {
    pub fn spawn(
        profile: LaunchProfile,
        cols: u16,
        rows: u16,
        wake: Option<Waker>,
    ) -> io::Result<Self> {
        let pair = native_pty_system()
            .openpty(size(cols, rows))
            .map_err(pty_error)?;
        let mut command = CommandBuilder::new(&profile.program);
        command.args(&profile.args);
        command.cwd(&profile.cwd);
        for key in ["KELVIN_ATTACH_PORT", kelvin_ax::attach::TOKEN_VAR] {
            command.env_remove(key);
        }
        for (key, value) in &profile.env {
            command.env(key, value);
        }

        let status = Arc::new(Status {
            wake,
            ..Status::default()
        });
        let (writes, input) = mpsc::sync_channel::<Vec<u8>>(64);
        let parser = Arc::new(Mutex::new(Parser::new_with_callbacks(
            rows.max(1),
            cols.max(1),
            2_000,
            Replies(writes.clone()),
        )));
        let mut reader = pair.master.try_clone_reader().map_err(pty_error)?;
        let mut writer = pair.master.take_writer().map_err(pty_error)?;
        let mut child = pair.slave.spawn_command(command).map_err(pty_error)?;
        drop(pair.slave);
        let tree = match process_tree::Tree::of(&*child) {
            Ok(tree) => tree,
            Err(error) => {
                abort(&mut *child);
                return Err(error);
            }
        };

        let output = parser.clone();
        let output_status = status.clone();
        if let Err(error) = thread::Builder::new()
            .name("kelvin-terminal-reader".into())
            .spawn(move || {
                let mut buffer = [0_u8; 8192];
                loop {
                    let len = match reader.read(&mut buffer) {
                        Ok(0) => break,
                        Ok(len) => len,
                        Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                        Err(_) => break,
                    };
                    output
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .process(&buffer[..len]);
                    output_status.publish();
                }
                output_status.eof.store(true, Ordering::Release);
                output_status.publish();
            })
        {
            tree.terminate();
            abort(&mut *child);
            return Err(error);
        }

        if let Err(error) = thread::Builder::new()
            .name("kelvin-terminal-writer".into())
            .spawn(move || {
                while let Ok(bytes) = input.recv() {
                    if writer
                        .write_all(&bytes)
                        .and_then(|()| writer.flush())
                        .is_err()
                    {
                        break;
                    }
                }
            })
        {
            tree.terminate();
            abort(&mut *child);
            return Err(error);
        }

        let (stop, shutdown) = mpsc::channel();
        let child = Arc::new(Mutex::new(child));
        let watched = child.clone();
        let exit_status = status.clone();
        if let Err(error) = thread::Builder::new()
            .name("kelvin-terminal-reaper".into())
            .spawn(move || {
                let mut child = watched.lock().unwrap_or_else(PoisonError::into_inner);
                loop {
                    if !matches!(
                        shutdown.recv_timeout(Duration::from_millis(25)),
                        Err(RecvTimeoutError::Timeout)
                    ) {
                        tree.terminate();
                        abort(&mut **child);
                        break;
                    }
                    if !matches!(child.try_wait(), Ok(None)) {
                        tree.terminate();
                        break;
                    }
                }
                exit_status.exited.store(true, Ordering::Release);
                exit_status.publish();
            })
        {
            abort(&mut **child.lock().unwrap_or_else(PoisonError::into_inner));
            return Err(error);
        }

        Ok(Self {
            parser,
            master: pair.master,
            writer: writes,
            stop: Some(stop),
            status,
            _profile: profile,
        })
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.writer
            .try_send(bytes.to_vec())
            .map_err(|error| match error {
                mpsc::TrySendError::Full(_) => {
                    io::Error::new(io::ErrorKind::WouldBlock, "terminal input queue is full")
                }
                mpsc::TrySendError::Disconnected(_) => {
                    io::Error::new(io::ErrorKind::BrokenPipe, "terminal input closed")
                }
            })
    }

    pub fn resize(&mut self, cols: u16, rows: u16) -> io::Result<()> {
        let size = size(cols, rows);
        let mut parser = self.parser.lock().unwrap_or_else(PoisonError::into_inner);
        self.master.resize(size).map_err(pty_error)?;
        parser.screen_mut().set_size(size.rows, size.cols);
        Ok(())
    }

    pub fn kill(&mut self) -> io::Result<()> {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        Ok(())
    }

    pub fn exited(&self) -> bool {
        self.status.exited.load(Ordering::Acquire) || self.status.eof.load(Ordering::Acquire)
    }

    pub fn take_changed(&self) -> bool {
        self.status.changed.swap(false, Ordering::AcqRel)
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = self.kill();
    }
}

pub(super) struct Replies(SyncSender<Vec<u8>>);

impl Callbacks for Replies {
    fn unhandled_csi(
        &mut self,
        screen: &mut Screen,
        private: Option<u8>,
        second: Option<u8>,
        args: &[&[u16]],
        command: char,
    ) {
        if second.is_some() {
            return;
        }
        let arg = args
            .first()
            .and_then(|args| args.first())
            .copied()
            .unwrap_or(0);
        let reply = match (private, command, arg) {
            (None, 'n', 5) => "\x1b[0n".to_owned(),
            (None, 'n', 6) | (Some(b'?'), 'n', 6) => {
                let (row, col) = screen.cursor_position();
                let prefix = if private.is_some() { "?" } else { "" };
                format!("\x1b[{prefix}{};{}R", row + 1, col + 1)
            }
            (None, 'c', 0) => "\x1b[?1;2c".to_owned(),
            (Some(b'>'), 'c', 0) => "\x1b[>0;0;0c".to_owned(),
            (Some(b'?'), 'u', 0) => "\x1b[?0u".to_owned(),
            (None, 't', 18) => {
                let (rows, cols) = screen.size();
                format!("\x1b[8;{rows};{cols}t")
            }
            _ => return,
        };
        let _ = self.0.try_send(reply.into_bytes());
    }
}

fn abort(child: &mut dyn Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows: rows.max(1),
        cols: cols.max(1),
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn pty_error(error: impl std::fmt::Display) -> io::Error {
    io::Error::other(error.to_string())
}

#[cfg(all(test, unix))]
#[test]
fn native_pty_propagates_resize_input_and_exit() {
    use std::time::Instant;

    let profile = LaunchProfile {
        name: "test shell".into(),
        program: "/bin/sh".into(),
        args: vec![
            "-c".into(),
            "test -t 0 && stty size && IFS= read -r input && stty size && printf 'received:%s\\n' \"$input\"".into(),
        ],
        env: Vec::new(),
        cwd: std::env::temp_dir(),
        mcp_config: None,
    };
    let mut terminal = TerminalSession::spawn(profile, 43, 12, None).unwrap();
    let wait_for_output = |terminal: &TerminalSession, expected: &str| {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            let text = terminal.parser.lock().unwrap().screen().contents();
            if text.contains(expected) {
                break;
            }
            assert!(Instant::now() < end, "expected {expected:?} in {text:?}");
            thread::sleep(Duration::from_millis(5));
        }
    };
    wait_for_output(&terminal, "12 43");
    terminal.resize(65, 18).unwrap();
    terminal.write_bytes(b"terminal input\r").unwrap();
    wait_for_output(&terminal, "18 65");
    wait_for_output(&terminal, "received:terminal input");
    let end = Instant::now() + Duration::from_secs(5);
    while !terminal.exited() {
        assert!(Instant::now() < end, "the PTY did not report exit");
        thread::sleep(Duration::from_millis(5));
    }
}
