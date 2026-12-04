use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;

/// Status reported back from a spawned script.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum CommandStatus {
    #[default]
    Running,
    Success,
    Failure,
}

/// A handle to a command in flight. The app polls `rx` each frame.
pub struct CommandHandle {
    pub kind: crate::app::CommandKind,
    pub rx: mpsc::Receiver<(crate::app::CommandKind, CommandStatus, Vec<String>)>,
}

impl CommandHandle {
    pub fn new(kind: crate::app::CommandKind, root: &Path, script: &str) -> Self {
        let (tx, rx) = mpsc::channel();
        let root = root.to_path_buf();
        let script = script.to_string();

        thread::spawn(move || {
            let (status, output) = run_blocking(&root, &script);
            let _ = tx.send((kind, status, output));
        });

        Self { kind, rx }
    }

    /// Non-blocking poll: returns Some when the command has finished.
    pub fn try_recv(&mut self) -> Option<(CommandStatus, Vec<String>)> {
        match self.rx.try_recv() {
            Ok((_, status, output)) => Some((status, output)),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Some((CommandStatus::Failure, Vec::new()))
            }
        }
    }
}

/// Run the script, capturing all stdout/stderr lines into a local vector.
fn run_blocking(root: &Path, script: &str) -> (CommandStatus, Vec<String>) {
    let mut output: Vec<String> = Vec::new();

    let mut parts = script.split_whitespace();
    let cmd = parts.next().unwrap_or(script);
    let args: Vec<&str> = parts.collect();

    let mut child = match Command::new(cmd)
        .args(&args)
        .current_dir(root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            output.push(format!("failed to spawn {script}: {e}"));
            return (CommandStatus::Failure, output);
        }
    };

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    if let Some(out) = stdout {
        let mut reader = std::io::BufReader::new(out);
        let mut line = String::new();
        while std::io::BufRead::read_line(&mut reader, &mut line).unwrap_or(0) > 0 {
            output.push(line.trim_end().to_string());
            line.clear();
        }
    }
    if let Some(err) = stderr {
        let mut reader = std::io::BufReader::new(err);
        let mut line = String::new();
        while std::io::BufRead::read_line(&mut reader, &mut line).unwrap_or(0) > 0 {
            output.push(format!("[stderr] {}", line.trim_end()));
            line.clear();
        }
    }

    let status = child
        .wait()
        .map_or(CommandStatus::Failure, |s| {
            if s.success() {
                CommandStatus::Success
            } else {
                CommandStatus::Failure
            }
        });

    // Cap output size.
    while output.len() > 5000 {
        output.remove(0);
    }

    (status, output)
}

/// Check whether a `um-*.scope` systemd user unit is active (a run is in progress).
pub fn is_run_active() -> bool {
    let output = std::process::Command::new("systemctl")
        .args([
            "--user",
            "list-units",
            "--state=active",
            "--no-legend",
            "um-*.scope",
        ])
        .output();
    match output {
        Ok(o) => !o.stdout.is_empty(),
        Err(_) => false,
    }
}
