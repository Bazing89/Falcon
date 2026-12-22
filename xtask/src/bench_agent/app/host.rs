use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
pub(super) struct Endpoint {
    pub port: std::num::NonZeroU16,
    pub token: String,
}

pub(crate) struct Host {
    child: Child,
    lines: Receiver<String>,
}

impl Host {
    pub(super) fn start(run: &Path, falcon: &Path) -> Result<(Host, Endpoint), String> {
        let app = falcon.with_file_name(format!("falcon-app{}", std::env::consts::EXE_SUFFIX));
        let home = run.join("client");
        fs::create_dir(&home).map_err(|e| format!("create private host folder {}: {e}", home.display()))?;
        let mut command = Command::new(&app);
        command.current_dir(run).args(["--bench-agent-host", "--list-scenes"]).stdin(Stdio::piped()).stdout(Stdio::piped()).env_clear();
        for key in ["PATH", "SystemRoot", "SystemDrive", crate::kicad_cli::PROGRAM_ENV, "LANG"] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        for key in ["HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "TEMP", "TMP", "TMPDIR"] {
            command.env(key, &home);
        }
        let mut child = command.env("KELVIN_OFFLINE", "1").env("GIT_CEILING_DIRECTORIES", run).spawn().map_err(|e| format!("start the private benchmark host {} beside the Falcon CLI: {e}", app.display()))?;
        let stdout = child.stdout.take().expect("piped host stdout");
        let (send, lines) = channel();
        let host = Host { child, lines };
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        let line = host.lines.recv_timeout(Duration::from_secs(120)).map_err(|e| format!("{} did not open the benchmark project: {e}", app.display()))?;
        let endpoint: Endpoint = serde_json::from_str(&line).map_err(|e| format!("invalid benchmark host greeting: {e}"))?;
        if endpoint.token.is_empty() {
            return Err("the benchmark host supplied no attach token".into());
        }
        Ok((host, endpoint))
    }

    pub(crate) fn finish(mut self) -> Result<Value, String> {
        drop(self.child.stdin.take());
        let line = self.lines.recv_timeout(Duration::from_secs(10)).map_err(|e| format!("benchmark host failed before shutdown: {e}"))?;
        let status = self.child.wait().map_err(|e| format!("wait for benchmark host: {e}"))?;
        if !status.success() {
            return Err(format!("benchmark host exited with {status}"));
        }
        serde_json::from_str(&line).map_err(|e| format!("invalid benchmark host report: {e}"))
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
