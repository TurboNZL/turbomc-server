//! What the window knows and does, with nothing on screen and no socket: lines from the core go in, requests come out.
//! The API is `docs/development/API.md`.

use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};

/// As many console lines as the Electron window draws.
pub const KEPT_LINES: usize = 1500;

#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    Connecting,
    Starting,
    Ready,
    Failed(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub software: String,
    pub version: String,
    pub state: String,
    pub group: String,
    pub path: String,
}

impl Server {
    fn read(v: &Value) -> Server {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        Server { id: s("id"), name: s("name"), software: s("softwareName"), version: s("version"), state: s("state"), group: s("group"), path: s("path") }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub level: String,
    pub text: String,
}

impl Line {
    fn read(v: &Value) -> Line {
        Line { level: v["level"].as_str().unwrap_or("info").to_lowercase(), text: v["text"].as_str().unwrap_or("").to_string() }
    }
}

#[derive(Default)]
pub struct Console {
    pub lines: VecDeque<Line>,
    /// Goes up whenever `lines` changes, so the painter knows when to lay them out again.
    pub rev: u64,
    pub loaded: bool,
}

impl Console {
    fn push(&mut self, line: Line) {
        self.lines.push_back(line);
        while self.lines.len() > KEPT_LINES {
            self.lines.pop_front();
        }
        self.rev += 1;
    }
}

/// The questions and complaints the core can come back with.
#[derive(Debug, Clone, PartialEq)]
pub enum Dialog {
    Eula { id: String },
    Java { id: String, major: u64, text: String, task: Option<u64>, downloading: bool, error: Option<String> },
    Error { title: String, text: String },
}

enum Pending {
    Servers,
    Console(String),
    Start(String),
    AcceptEula(String),
    Java,
    Other,
}

pub struct Model {
    pub phase: Phase,
    pub servers: Vec<Server>,
    pub loaded: bool,
    pub selected: Option<String>,
    pub consoles: HashMap<String, Console>,
    /// exit code of servers that stopped unexpectedly
    pub crashed: HashMap<String, i64>,
    pub dialog: Option<Dialog>,
    restarting: HashSet<String>,
    pending: HashMap<u64, Pending>,
    next_id: u64,
    /// requests waiting to be written to the core, one JSON object each
    pub out: Vec<String>,
}

impl Default for Model {
    fn default() -> Model {
        Model { phase: Phase::Connecting, servers: Vec::new(), loaded: false, selected: None, consoles: HashMap::new(), crashed: HashMap::new(), dialog: None, restarting: HashSet::new(), pending: HashMap::new(), next_id: 0, out: Vec::new() }
    }
}

impl Model {
    fn call(&mut self, method: &str, params: Value, then: Pending) {
        self.next_id += 1;
        self.pending.insert(self.next_id, then);
        self.out.push(json!({ "id": self.next_id, "method": method, "params": params }).to_string());
    }

    pub fn set_phase(&mut self, phase: Phase) {
        if phase == Phase::Ready {
            // a new connection: whatever was on its way, and whatever was printed meanwhile, is gone
            self.pending.clear();
            self.consoles.clear();
            self.restarting.clear();
            self.call("servers.list", json!({}), Pending::Servers);
        }
        self.phase = phase;
    }

    pub fn server(&self) -> Option<&Server> {
        self.servers.iter().find(|s| Some(&s.id) == self.selected.as_ref())
    }

    pub fn select(&mut self, id: &str) {
        self.selected = Some(id.to_string());
        self.load_console();
    }

    fn load_console(&mut self) {
        let Some(id) = self.selected.clone() else { return };
        let console = self.consoles.entry(id.clone()).or_default();
        if !console.loaded {
            console.loaded = true;
            self.call("servers.console", json!({ "id": id, "max": KEPT_LINES }), Pending::Console(id));
        }
    }

    pub fn start(&mut self, id: &str) {
        self.dialog = None;
        self.crashed.remove(id);
        self.call("servers.start", json!({ "id": id }), Pending::Start(id.to_string()));
    }

    pub fn stop(&mut self, id: &str) {
        self.call("servers.stop", json!({ "id": id }), Pending::Other);
    }

    pub fn kill(&mut self, id: &str) {
        self.restarting.remove(id);
        self.call("servers.kill", json!({ "id": id }), Pending::Other);
    }

    /// Stop, wait for it to have stopped, start.
    pub fn restart(&mut self, id: &str) {
        self.restarting.insert(id.to_string());
        self.stop(id);
    }

    /// Sends a console command; returns it as it was sent.
    pub fn command(&mut self, id: &str, text: &str) -> Option<String> {
        let text = text.trim().trim_start_matches('/');
        if text.is_empty() {
            return None;
        }
        self.call("servers.command", json!({ "id": id, "text": text }), Pending::Other);
        Some(text.to_string())
    }

    pub fn agree_to_eula(&mut self, id: &str) {
        self.dialog = None;
        self.call("servers.acceptEula", json!({ "id": id }), Pending::AcceptEula(id.to_string()));
    }

    pub fn download_java(&mut self) {
        let Some(Dialog::Java { major, downloading, error, .. }) = &mut self.dialog else { return };
        (*downloading, *error) = (true, None);
        let major = *major;
        self.call("java.install", json!({ "major": major }), Pending::Java);
    }

    /// One line from the core: an answer if it has an `id`, otherwise an event.
    pub fn receive(&mut self, line: &str) {
        let Ok(v) = serde_json::from_str::<Value>(line) else { return };
        match v["id"].as_u64() {
            Some(id) => self.answer(id, &v),
            None => self.event(&v),
        }
    }

    fn answer(&mut self, id: u64, v: &Value) {
        let Some(what) = self.pending.remove(&id) else { return };
        let ok = v["ok"] == true;
        let error = v["error"].as_str().unwrap_or("The server manager did not say why.");
        match what {
            Pending::Servers if ok => {
                self.servers = v["result"].as_array().into_iter().flatten().map(Server::read).collect();
                self.servers.sort_by_key(|s| (s.group.to_lowercase(), s.name.to_lowercase()));
                self.loaded = true;
                if self.server().is_none() {
                    self.selected = self.servers.first().map(|s| s.id.clone());
                }
                self.load_console();
            }
            Pending::Console(server) => {
                // answers and events share one stream, so this holds every line that came before it
                let console = self.consoles.entry(server).or_default();
                console.lines = v["result"].as_array().into_iter().flatten().map(Line::read).collect();
                console.rev += 1;
            }
            Pending::Start(server) if !ok => self.start_problem(server, error),
            Pending::AcceptEula(server) if ok => self.start(&server),
            Pending::Java => {
                if let Some(Dialog::Java { task, downloading, error: shown, .. }) = &mut self.dialog {
                    if ok {
                        *task = v["result"]["task"].as_u64();
                    } else {
                        (*downloading, *shown) = (false, Some(error.to_string()));
                    }
                }
            }
            _ if !ok => self.dialog = Some(Dialog::Error { title: "That did not work".into(), text: error.into() }),
            _ => {}
        }
    }

    fn start_problem(&mut self, id: String, code: &str) {
        self.dialog = Some(if code == "eula" {
            Dialog::Eula { id }
        } else if let Some(rest) = code.strip_prefix("java:") {
            let (major, text) = rest.split_once(':').unwrap_or(("0", rest));
            Dialog::Java { id, major: major.parse().unwrap_or(0), text: text.into(), task: None, downloading: false, error: None }
        } else {
            Dialog::Error { title: "The server did not start".into(), text: code.into() }
        });
    }

    fn event(&mut self, v: &Value) {
        let server = v["server"].as_str().unwrap_or("").to_string();
        match v["event"].as_str().unwrap_or("") {
            // a console not asked for yet will get these lines with its history
            "console.line" => {
                if let Some(c) = self.consoles.get_mut(&server) {
                    c.push(Line::read(v));
                }
            }
            "server.state" => {
                let state = v["state"].as_str().unwrap_or("").to_string();
                if state == "starting" {
                    self.crashed.remove(&server);
                }
                if let Some(s) = self.servers.iter_mut().find(|s| s.id == server) {
                    s.state = state.clone();
                }
                if state == "stopped" && self.restarting.remove(&server) {
                    self.start(&server);
                }
            }
            "server.exited" => {
                if v["crashed"] == true {
                    self.restarting.remove(&server);
                    self.crashed.insert(server, v["code"].as_i64().unwrap_or(-1));
                }
            }
            "servers.changed" => self.call("servers.list", json!({}), Pending::Servers),
            "task" => {
                let Some(Dialog::Java { id, task, downloading, error, .. }) = &mut self.dialog else { return };
                if task.is_none() || v["task"].as_u64() != *task {
                    return;
                }
                match v["state"].as_str() {
                    Some("done") => {
                        let id = id.clone();
                        self.start(&id);
                    }
                    Some("failed") => (*downloading, *error) = (false, Some(v["error"].as_str().unwrap_or("The download failed.").into())),
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(m: &mut Model) -> Vec<(u64, String)> {
        m.out.drain(..).map(|l| serde_json::from_str::<Value>(&l).unwrap()).map(|v| (v["id"].as_u64().unwrap(), v["method"].as_str().unwrap().to_string())).collect()
    }

    fn connected() -> Model {
        let mut m = Model::default();
        m.set_phase(Phase::Ready);
        let id = sent(&mut m)[0].0;
        m.receive(&json!({ "id": id, "ok": true, "result": [{ "id": "a", "name": "Alpha", "state": "stopped" }] }).to_string());
        m
    }

    #[test]
    fn the_history_replaces_lines_that_raced_it_and_later_lines_follow() {
        let mut m = connected();
        let id = sent(&mut m)[0].0;
        m.receive(r#"{"event":"console.line","server":"a","text":"one","level":"Info"}"#);
        m.receive(&json!({ "id": id, "ok": true, "result": [{ "text": "one", "level": "info" }] }).to_string());
        m.receive(r#"{"event":"console.line","server":"a","text":"two","level":"Warning"}"#);
        let got: Vec<_> = m.consoles["a"].lines.iter().map(|l| (l.text.as_str(), l.level.as_str())).collect();
        assert_eq!(got, [("one", "info"), ("two", "warning")]);
    }

    #[test]
    fn the_console_keeps_only_the_newest_lines() {
        let mut m = connected();
        for i in 0..KEPT_LINES + 10 {
            m.receive(&json!({ "event": "console.line", "server": "a", "text": i.to_string() }).to_string());
        }
        assert_eq!((m.consoles["a"].lines.len(), m.consoles["a"].lines[0].text.as_str()), (KEPT_LINES, "10"));
    }

    #[test]
    fn eula_and_java_are_asked_about_and_the_start_is_tried_again() {
        let mut m = connected();
        sent(&mut m);
        m.start("a");
        let id = sent(&mut m)[0].0;
        m.receive(&json!({ "id": id, "ok": false, "error": "eula" }).to_string());
        assert_eq!(m.dialog, Some(Dialog::Eula { id: "a".into() }));
        m.agree_to_eula("a");
        let id = sent(&mut m)[0].0;
        m.receive(&json!({ "id": id, "ok": true, "result": {} }).to_string());
        let (id, method) = sent(&mut m).remove(0);
        assert_eq!(method, "servers.start");
        m.receive(&json!({ "id": id, "ok": false, "error": "java:21:No Java 21 here: install one" }).to_string());
        assert!(matches!(&m.dialog, Some(Dialog::Java { major: 21, text, .. }) if text == "No Java 21 here: install one"));
        m.download_java();
        let id = sent(&mut m)[0].0;
        m.receive(&json!({ "id": id, "ok": true, "result": { "task": 7 } }).to_string());
        m.receive(r#"{"event":"task","task":7,"state":"done"}"#);
        assert_eq!(sent(&mut m)[0].1, "servers.start");
        assert_eq!(m.dialog, None);
    }

    #[test]
    fn restart_waits_for_the_stop_and_a_crash_cancels_it() {
        let mut m = connected();
        sent(&mut m);
        m.restart("a");
        assert_eq!(sent(&mut m)[0].1, "servers.stop");
        m.receive(r#"{"event":"server.state","server":"a","state":"stopped"}"#);
        assert_eq!(sent(&mut m)[0].1, "servers.start");
        m.restart("a");
        sent(&mut m);
        m.receive(r#"{"event":"server.exited","server":"a","code":1,"crashed":true}"#);
        m.receive(r#"{"event":"server.state","server":"a","state":"stopped"}"#);
        assert!(sent(&mut m).is_empty());
        assert_eq!(m.crashed["a"], 1);
    }

    #[test]
    fn a_command_loses_its_slash_and_nothing_is_sent_for_nothing() {
        let mut m = connected();
        sent(&mut m);
        assert_eq!(m.command("a", " /say hi "), Some("say hi".into()));
        assert_eq!(m.command("a", " / "), None);
        assert_eq!(sent(&mut m).len(), 1);
    }
}
