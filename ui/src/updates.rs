//! Opt-in update check. Nothing here runs unless the person clicks a button.
//! It works on the source folder the app was built from (the one-paste script's folder), using git.
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

pub enum Msg {
    Checked { current: String, behind: Vec<String> },
    Failed(String),
    Progress(String),
    Done,
}

/// The source folder, found from where the core program lives (`<src>/build/turbomc-server`).
pub fn source_dir() -> Option<PathBuf> {
    let core = std::env::var_os("TURBOMC_CORE").map(PathBuf::from).or_else(|| std::env::current_exe().ok())?;
    let canon = core.canonicalize().unwrap_or(core);
    canon.ancestors().skip(1).find(|p| p.join(".git").exists() && p.join("scripts/update.sh").exists()).map(|p| p.to_path_buf())
}

fn git(src: &PathBuf, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git").arg("-C").arg(src).args(args).output().map_err(|e| format!("could not run git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().lines().last().unwrap_or("git failed").to_string())
    }
}

pub fn check(tx: Sender<Msg>) {
    std::thread::spawn(move || {
        let Some(src) = source_dir() else {
            let _ = tx.send(Msg::Failed("This copy was not installed with the update script, so there is nothing to check.".into()));
            return;
        };
        let result = (|| {
            git(&src, &["fetch", "-q", "origin", "main"])?;
            let current = git(&src, &["rev-parse", "--short", "HEAD"])?;
            let log = git(&src, &["log", "--format=%s", "HEAD..origin/main"])?;
            Ok::<_, String>((current, log.lines().map(str::to_string).collect::<Vec<_>>()))
        })();
        let _ = tx.send(match result {
            Ok((current, behind)) => Msg::Checked { current, behind },
            Err(e) => Msg::Failed(e),
        });
    });
}

pub fn update(tx: Sender<Msg>) {
    std::thread::spawn(move || {
        let Some(src) = source_dir() else {
            let _ = tx.send(Msg::Failed("No source folder found.".into()));
            return;
        };
        // run a copy: the script rewrites the source folder, including itself, while it runs
        let copy = std::env::temp_dir().join("turbomc-update.sh");
        if let Err(e) = std::fs::copy(src.join("scripts/update.sh"), &copy) {
            let _ = tx.send(Msg::Failed(format!("could not prepare the updater: {e}")));
            return;
        }
        let child = Command::new("bash")
            .arg(&copy)
            .env("TURBOMC_SRC", &src)
            .env("TURBOMC_NO_DEPS", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(Msg::Failed(format!("could not start the updater: {e}")));
                return;
            }
        };
        let stderr = child.stderr.take();
        let tx2 = tx.clone();
        let err_thread = std::thread::spawn(move || {
            let mut last = String::new();
            if let Some(s) = stderr {
                for line in BufReader::new(s).lines().map_while(Result::ok) {
                    if !line.trim().is_empty() {
                        last = line.clone();
                    }
                    let _ = tx2.send(Msg::Progress(line));
                }
            }
            last
        });
        if let Some(out) = child.stdout.take() {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let clean: String = line.chars().filter(|c| !c.is_control()).collect();
                if !clean.trim().is_empty() {
                    let _ = tx.send(Msg::Progress(clean));
                }
            }
        }
        let last_err = err_thread.join().unwrap_or_default();
        match child.wait() {
            Ok(s) if s.success() => {
                let _ = tx.send(Msg::Done);
            }
            _ => {
                let _ = tx.send(Msg::Failed(last_err));
            }
        }
    });
}
