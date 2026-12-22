use std::path::Path;

use falcon_engine::core::CommandError;
use rune::{El, text};

use super::keymap::Action;
use super::words::{self, Names};
use crate::theme::{Colors, text as ty};

pub(crate) enum ErrorKind<'a> {
    CannotWrite,
    CannotRead,
    Missing,
    Network,
    Plugin,
    Driver,
    Job,
    Engine(&'a Names<'a>, &'a CommandError),
}

#[derive(Debug, PartialEq)]
pub(crate) struct Explained {
    pub title: String,
    pub cause: String,
    pub next: Option<(&'static str, Action)>,
    pub details: String,
}

impl Explained {
    pub fn retry(mut self, action: Action) -> Self {
        self.next = Some(("Retry", action));
        self
    }
}

pub(crate) fn details(raw: &str, c: &Colors) -> El {
    text("Details").font(ty::LABEL).color(c.accent).focusable(true).help(raw.to_owned())
}

pub(crate) fn explain(kind: ErrorKind<'_>, raw: &str, path: Option<&Path>) -> Explained {
    eprintln!("falcon: {raw}");
    describe(kind, raw, path)
}

pub(crate) fn describe(kind: ErrorKind<'_>, raw: &str, path: Option<&Path>) -> Explained {
    let title = if matches!(kind, ErrorKind::CannotWrite) { "Not saved" } else { "Not done" };
    let name = path.and_then(Path::file_name).map(|name| name.to_string_lossy()).unwrap_or("The file".into());
    let cause = match kind {
        ErrorKind::CannotWrite | ErrorKind::CannotRead => {
            let writing = matches!(kind, ErrorKind::CannotWrite);
            let (action, next) = if writing {
                ("written", "Check the output folder and try again.")
            } else {
                ("opened", "Check the file and its permissions, then try again.")
            };
            let reason = words::io_reason(raw);
            let plain = raw.split(" (os error").next().unwrap_or(raw).trim().trim_end_matches('.');
            if reason == plain || reason.contains(['/', '\\']) {
                format!("{name} could not be {action}. {next}")
            } else {
                format!("{name} could not be {action} because {reason}. {next}")
            }
        }
        ErrorKind::Missing => format!("File not found: {name}. Locate the file and open it again."),
        ErrorKind::Network => {
            let message = raw.to_lowercase();
            if message.contains("authentication") || message.contains("permission denied") {
                "Git could not sign in. Check your credentials and repository access."
            } else if message.contains("does not exist") || message.contains("not found") {
                "Git could not find the repository. Check the address and your access."
            } else if message.contains("remote") || message.contains("upstream") {
                "Git could not reach the remote repository. Check the remote address and branch."
            } else {
                "Git could not finish the operation. Check the repository address and your connection."
            }.to_owned()
        }
        ErrorKind::Plugin if path.is_some() => format!("{name} is not a usable Python 3 interpreter. Choose a Python 3 executable."),
        ErrorKind::Plugin => "The plugin could not run. Check its settings and try again.".to_owned(),
        ErrorKind::Job if raw.to_lowercase().contains("board") => "The job could not use the board. Open the board and check the job settings.".to_owned(),
        ErrorKind::Job => "The job failed. Check its settings and output folder, then run it again.".to_owned(),
        ErrorKind::Driver => "The database connection failed. Check the driver and connection settings, then reconnect.".to_owned(),
        ErrorKind::Engine(names, error) => words::command_error(names, error),
    };
    Explained { title: title.into(), cause, next: None, details: raw.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_failure_keeps_the_path_and_os_code_out_of_the_cause() {
        let raw = "Permission denied (os error 13)";
        let error = explain(ErrorKind::CannotWrite, raw, Some(Path::new("/Users/a/x/p-studio.png")));
        assert_eq!(error.title, "Not saved");
        assert_eq!(error.cause, "p-studio.png could not be written because the file or its folder is read-only, or another program holds the file. Check the output folder and try again.");
        assert_eq!(error.details, raw);
    }
}
