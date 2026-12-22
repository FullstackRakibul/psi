//! Terminal mode, for coding CLIs that do not speak ACP (aider, Crush): the
//! program runs in a pseudo-terminal and the UI draws it with xterm.js. There
//! are no review cards, so [`crate::agents::connect::plan`] admits these agents
//! only in git-tracked folders, where every change can be reverted.

use crate::agents::connect::find_program;
use crate::agents::Launch;
use anyhow::{anyhow, Context, Result};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Mutex;

/// What the reader thread reports.
pub enum TermEvent {
    Output(Vec<u8>),
    /// The program ended; carries its exit code when known.
    Exited(Option<u32>),
}

pub struct Term {
    /// Options so Drop can hand them to a closing thread.
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    child: Mutex<Box<dyn Child + Send + Sync>>,
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize { rows: rows.max(2), cols: cols.max(10), pixel_width: 0, pixel_height: 0 }
}

impl Term {
    /// Start `launch` in `cwd`. `on_event` runs on a reader thread until the program exits.
    pub fn spawn(launch: &Launch, cwd: &Path, cols: u16, rows: u16, mut on_event: impl FnMut(TermEvent) + Send + 'static) -> Result<Term> {
        let pair = native_pty_system().openpty(size(cols, rows)).map_err(|e| anyhow!("cannot open a terminal: {e}"))?;
        let program = find_program(&launch.program).with_context(|| format!("`{}` is not on this computer", launch.program))?;
        let mut cmd = CommandBuilder::new(program);
        cmd.args(&launch.args);
        cmd.cwd(cwd);
        for (k, v) in &launch.env {
            cmd.env(k, v);
        }
        cmd.env("TERM", "xterm-256color");
        let child = pair.slave.spawn_command(cmd).map_err(|e| anyhow!("cannot start `{}`: {e}", launch.program))?;
        drop(pair.slave); // the child holds its own end; reads end when it exits
        let mut reader = pair.master.try_clone_reader().map_err(|e| anyhow!("{e}"))?;
        let writer = pair.master.take_writer().map_err(|e| anyhow!("{e}"))?;
        let term = Term { master: Mutex::new(Some(pair.master)), writer: Mutex::new(Some(writer)), child: Mutex::new(child) };
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => on_event(TermEvent::Output(buf[..n].to_vec())),
                }
            }
            on_event(TermEvent::Exited(None));
        });
        Ok(term)
    }

    /// Keystrokes from the UI.
    pub fn write(&self, data: &[u8]) -> Result<()> {
        let mut guard = self.writer.lock().map_err(|_| anyhow!("terminal unavailable"))?;
        let w = guard.as_mut().context("the terminal is closed")?;
        w.write_all(data)?;
        Ok(w.flush()?)
    }

    pub fn resize(&self, cols: u16, rows: u16) -> Result<()> {
        let guard = self.master.lock().map_err(|_| anyhow!("terminal unavailable"))?;
        guard.as_ref().context("the terminal is closed")?.resize(size(cols, rows)).map_err(|e| anyhow!("{e}"))
    }

    /// Exit code once the program has ended, else None.
    pub fn exit_code(&self) -> Option<u32> {
        self.child.lock().ok()?.try_wait().ok().flatten().map(|s| s.exit_code())
    }

    pub fn kill(&self) {
        if let Ok(mut c) = self.child.lock() {
            let _ = c.kill();
        }
    }
}

impl Drop for Term {
    /// Closing a Windows pseudo-console can block until conhost lets go, so the
    /// pipes close on their own thread and the caller never waits.
    fn drop(&mut self) {
        self.kill();
        let master = self.master.lock().ok().and_then(|mut m| m.take());
        let writer = self.writer.lock().ok().and_then(|mut w| w.take());
        std::thread::spawn(move || drop((writer, master)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn runs_a_program_and_streams_its_output() {
        let d = tempfile::tempdir().unwrap();
        let (program, args) = if cfg!(windows) { ("cmd", vec!["/C", "echo psi-term-ok"]) } else { ("sh", vec!["-c", "echo psi-term-ok"]) };
        let launch = Launch { program: program.into(), args: args.iter().map(|a| a.to_string()).collect(), env: BTreeMap::new() };
        let (tx, rx) = mpsc::channel();
        let term = Term::spawn(&launch, d.path(), 80, 24, move |e| {
            let _ = tx.send(e);
        })
        .unwrap();
        let mut out = Vec::new();
        while let Ok(e) = rx.recv_timeout(Duration::from_secs(15)) {
            match e {
                TermEvent::Output(b) => {
                    // Windows ConPTY asks where the cursor is before it starts; xterm.js answers in the app.
                    if b.windows(4).any(|w| w == b"\x1b[6n") {
                        term.write(b"\x1b[1;1R").unwrap();
                    }
                    out.extend(b);
                    // ConPTY keeps the pipe open until the terminal is closed: stop once seen.
                    if String::from_utf8_lossy(&out).contains("psi-term-ok") {
                        break;
                    }
                }
                TermEvent::Exited(_) => break,
            }
        }
        assert!(String::from_utf8_lossy(&out).contains("psi-term-ok"), "{}", String::from_utf8_lossy(&out));
        term.resize(100, 30).ok();
        term.kill();
    }

    #[test]
    fn a_missing_program_is_refused_clearly() {
        let d = tempfile::tempdir().unwrap();
        let launch = Launch { program: "psi-no-such-program-42".into(), args: vec![], env: BTreeMap::new() };
        let err = Term::spawn(&launch, d.path(), 80, 24, |_| {}).err().unwrap().to_string();
        assert!(err.contains("not on this computer"), "{err}");
    }
}
