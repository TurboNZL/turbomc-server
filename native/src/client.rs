//! The socket to `turbomc-server --serve`, on its own threads so the window never waits for it.

use crate::model::Phase;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

pub enum FromCore {
    Phase(Phase),
    Line(String),
}

pub struct Client {
    pub from: Receiver<FromCore>,
    to: Sender<String>,
}

impl Client {
    pub fn send(&self, line: String) {
        let _ = self.to.send(line);
    }
}

/// The same rule as the core and the Electron window.
fn socket_path() -> PathBuf {
    let var = |k| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(p) = var("TURBOMC_SOCKET") {
        return p;
    }
    if let Some(dir) = var("XDG_RUNTIME_DIR") {
        return dir.join("turbomc-server.sock");
    }
    let uid = std::os::unix::fs::MetadataExt::uid(&std::fs::metadata("/proc/self").expect("/proc/self"));
    PathBuf::from(format!("/tmp/turbomc-server-{uid}.sock"))
}

/// `$TURBOMC_CORE`, the installed package, then the old window's command on the PATH (it takes `--serve` too).
fn find_core() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("TURBOMC_CORE") {
        return Some(p.into());
    }
    let packaged = PathBuf::from("/opt/turbomc-server/turbomc-server.sh");
    if packaged.is_file() {
        return Some(packaged);
    }
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join("turbomc-server-classic")).find(|p| p.is_file())
}

fn open(tell: &dyn Fn(Phase)) -> Result<UnixStream, String> {
    let path = socket_path();
    if let Ok(s) = UnixStream::connect(&path) {
        return Ok(s);
    }
    let core = find_core().ok_or("TurboMC Server is not installed. Install it, or set TURBOMC_CORE to the turbomc-server program.")?;
    tell(Phase::Starting);
    // its own process group: closing this window or its terminal must never take a running server with it
    let mut child = Command::new(&core)
        .args(["--serve", "--exit-when-idle"])
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{} could not be run: {e}", core.display()))?;
    for _ in 0..300 {
        std::thread::sleep(Duration::from_millis(100));
        if let Ok(s) = UnixStream::connect(&path) {
            return Ok(s);
        }
        if let Ok(Some(status)) = child.try_wait()
            && !status.success()
        {
            return Err(format!("{} stopped with {status}. Run it with --serve in a terminal to see why.", core.display()));
        }
    }
    Err(format!("{} did not start listening within 30 seconds.", core.display()))
}

/// Connects, starting the core if nothing is listening. `wake` is called after each thing put in `from`.
pub fn connect(wake: impl Fn() + Send + 'static) -> Client {
    let (tx_from, from) = channel();
    let (to, rx_to) = channel::<String>();
    std::thread::spawn(move || {
        let tell = |m: FromCore| {
            let _ = tx_from.send(m);
            wake();
        };
        let stream = match open(&|p| tell(FromCore::Phase(p))) {
            Ok(s) => s,
            Err(why) => return tell(FromCore::Phase(Phase::Failed(why))),
        };
        let mut writer = match stream.try_clone() {
            Ok(w) => w,
            Err(e) => return tell(FromCore::Phase(Phase::Failed(e.to_string()))),
        };
        std::thread::spawn(move || {
            for line in rx_to {
                if writeln!(writer, "{line}").is_err() {
                    break;
                }
            }
        });
        tell(FromCore::Phase(Phase::Ready));
        for line in BufReader::new(stream).lines() {
            match line {
                Ok(l) => tell(FromCore::Line(l)),
                Err(_) => break,
            }
        }
        tell(FromCore::Phase(Phase::Failed("The connection to the server manager was lost.".into())));
    });
    Client { from, to }
}
