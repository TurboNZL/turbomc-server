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

const ASSET: &str = "https://github.com/TurboNZL/turbomc-server/releases/download/nightly";
const SCRIPT: &str = "https://raw.githubusercontent.com/TurboNZL/turbomc-server/main/scripts/update.sh";

fn asset_base() -> String {
    std::env::var("TURBOMC_ASSET").unwrap_or_else(|_| ASSET.to_string())
}

/// The folder of a ready-made install (it has a COMMIT file next to bin/), if that is what is running.
pub fn app_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let canon = exe.canonicalize().unwrap_or(exe);
    canon.ancestors().skip(1).find(|p| p.join("COMMIT").exists() && p.join("bin").exists()).map(|p| p.to_path_buf())
}

fn curl(url: &str) -> Result<String, String> {
    let out = Command::new("curl").args(["-fsSL", "-m", "30", url]).output().map_err(|e| format!("could not run curl: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        Err("could not reach GitHub (no ready-made build published yet, or no internet)".into())
    }
}

/// Titles of the changes between two commits, best effort (empty if GitHub's API says no).
fn changes(old: &str, new: &str) -> Vec<String> {
    let Ok(body) = curl(&format!("https://api.github.com/repos/TurboNZL/turbomc-server/compare/{old}...{new}")) else { return vec![] };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) else { return vec![] };
    v["commits"].as_array().map(|a| a.iter().rev().filter_map(|c| c["commit"]["message"].as_str().map(|m| m.lines().next().unwrap_or("").to_string())).collect()).unwrap_or_default()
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
        if let Some(dir) = app_dir() {
            let result = (|| {
                let mine = std::fs::read_to_string(dir.join("COMMIT")).map_err(|e| e.to_string())?.trim().to_string();
                let latest = curl(&format!("{}/COMMIT", asset_base()))?.trim().to_string();
                let short = mine.chars().take(9).collect::<String>();
                if mine == latest || latest.is_empty() {
                    return Ok::<_, String>((short, vec![]));
                }
                let list = changes(&mine, &latest);
                Ok((short, if list.is_empty() { vec!["A newer build is available.".to_string()] } else { list }))
            })();
            let _ = tx.send(match result {
                Ok((current, behind)) => Msg::Checked { current, behind },
                Err(e) => Msg::Failed(e),
            });
            return;
        }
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
        let copy = std::env::temp_dir().join("turbomc-update.sh");
        let mut envs: Vec<(&str, String)> = vec![];
        if app_dir().is_some() {
            // a ready-made install: fetch the current updater and let it swap the files
            match curl(SCRIPT).and_then(|s| std::fs::write(&copy, s).map_err(|e| e.to_string())) {
                Ok(()) => {}
                Err(e) => {
                    let _ = tx.send(Msg::Failed(format!("could not fetch the updater: {e}")));
                    return;
                }
            }
            if let Some(dir) = app_dir() {
                envs.push(("TURBOMC_APP", dir.to_string_lossy().to_string()));
            }
        } else {
            let Some(src) = source_dir() else {
                let _ = tx.send(Msg::Failed("No source folder found.".into()));
                return;
            };
            // run a copy: the script rewrites the source folder, including itself, while it runs
            if let Err(e) = std::fs::copy(src.join("scripts/update.sh"), &copy) {
                let _ = tx.send(Msg::Failed(format!("could not prepare the updater: {e}")));
                return;
            }
            envs.push(("TURBOMC_SRC", src.to_string_lossy().to_string()));
            envs.push(("TURBOMC_BUILD", "1".into()));
        }
        let child = Command::new("bash")
            .arg(&copy)
            .envs(envs)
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
