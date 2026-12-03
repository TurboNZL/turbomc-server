//! What the window knows and how it reacts. No drawing in here: `views.rs` turns this into screens.
use crate::client::{Client, Incoming};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use turboui_core::{Event, Theme};

#[derive(Clone, Debug, PartialEq)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub software: String,
    pub software_name: String,
    pub version: String,
    pub state: String,
    pub eula: bool,
    pub imported: bool,
}

impl Server {
    pub fn running(&self) -> bool {
        self.state != "stopped"
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Console,
    Version,
    Plugins,
    Notes,
    Worlds,
    Properties,
    Backups,
    Network,
    Disk,
    Settings,
}

impl Page {
    pub const ALL: [Page; 10] = [Page::Console, Page::Version, Page::Plugins, Page::Notes, Page::Worlds, Page::Properties, Page::Backups, Page::Network, Page::Disk, Page::Settings];
    pub fn label(self) -> &'static str {
        match self {
            Page::Console => "Console",
            Page::Version => "Server version",
            Page::Plugins => "Mods and plugins",
            Page::Notes => "Notes",
            Page::Worlds => "Worlds",
            Page::Properties => "Properties",
            Page::Backups => "Backups",
            Page::Network => "Network",
            Page::Disk => "Disk space",
            Page::Settings => "Settings",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Page::Console => "play",
            Page::Version | Page::Settings => "settings",
            Page::Plugins | Page::Worlds => "folder",
            Page::Notes | Page::Properties => "edit",
            Page::Backups => "export",
            Page::Network => "play",
            Page::Disk => "folder",
        }
    }
    pub fn key(self) -> &'static str {
        self.label()
    }
    fn from_key(k: &str) -> Option<Page> {
        Page::ALL.into_iter().find(|p| p.key() == k)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    List,
    Server(String, Page),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    NewServer,
    ConfirmVersion { id: String, software: String, version: String },
    Eula(String),
    /// no suitable Java: offer to download one (server id, major version, explanation)
    Java { id: String, major: u32, text: String, busy: bool },
    Message { title: String, text: String },
    /// property changes that a console command can apply to the running server right now: (server id, [(what, command)])
    LiveApply { id: String, commands: Vec<(String, String)> },
    ConfirmDelete(String),
    ConfirmWorld { id: String, name: String },
    Updates,
    /// add a server folder you already have: what was found in it (None until checked)
    Import(Option<Found>),
}

/// What looking inside a server folder turned up.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Found {
    pub error: String,
    pub path: String,
    pub name: String,
    pub jar: String,
    pub software: String,
    pub version: String,
    pub java: u32,
    pub min_mem: u32,
    pub max_mem: u32,
    pub script: String,
    pub eula: bool,
}

/// A server's network details and what UPnP has opened.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Net {
    pub port: u32,
    pub addresses: Vec<(String, String)>,
    pub running: bool,
    pub port_free: bool,
    pub upnp_open: bool,
    pub external_ip: String,
    pub busy: bool,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct UpdateInfo {
    /// idle, checking, current, available, updating, done, failed
    pub phase: String,
    pub version: String,
    pub behind: Vec<String>,
    pub line: String,
    pub error: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Backup {
    pub path: String,
    pub name: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Addon {
    pub file: String,
    pub title: String,
    pub version: String,
    pub size: u64,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Playit {
    pub installed: bool,
    pub linked: bool,
    pub state: String,
    pub message: String,
    pub claim_url: String,
    pub tunnel_url: String,
    pub busy: bool,
}

impl Playit {
    fn from_json(v: &Value, busy: bool) -> Playit {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        Playit { installed: v["installed"].as_bool().unwrap_or(false), linked: v["linked"].as_bool().unwrap_or(false), state: s("state"), message: s("message"), claim_url: s("claimUrl"), tunnel_url: s("tunnelUrl"), busy }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub project: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub downloads: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TaskInfo {
    pub number: i64,
    pub progress: f32,
    pub status: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NewServerForm {
    pub software: usize,
    pub versions: Vec<(String, bool)>,
    pub version: Option<String>,
    pub unstable: bool,
    pub loading: bool,
}

enum Tag {
    ImportInspect,
    ImportRun,
    VersionList,
    VersionChange,
    List,
    Software,
    Versions,
    Create,
    Start(String),
    Console(String),
    Props,
    Backups,
    Addons,
    AddonSearch,
    AddonInstall,
    Notes,
    Worlds,
    Settings,
    PlayitStatus,
    PlayitServer,
    PlayitLink,
    PlayitInstall,
    JavaInstall(String),
    Network,
    NetOpen,
    NetClose,
    Disk,
    Refresh(String),
    Quiet,
}

pub struct App {
    pub theme: Theme,
    client: Option<Client>,
    pub connection_error: Option<String>,
    pending: HashMap<u64, Tag>,
    pub servers: Vec<Server>,
    pub selected: Option<usize>,
    pub screen: Screen,
    pub dialog: Option<Dialog>,
    pub software: Vec<(String, String)>,
    pub form: NewServerForm,
    /// The version picker on a server's Server version page.
    pub vform: NewServerForm,
    pub task: Option<TaskInfo>,
    /// True when `task` is a version change (otherwise it is a new server).
    task_is_version: bool,
    task_is_addon: bool,
    pub addons: Vec<Addon>,
    pub addon_folder: String,
    /// 0 = installed, 1 = find on Modrinth
    pub addon_tab: usize,
    pub addon_sel: Option<usize>,
    pub hits: Vec<Hit>,
    pub hit_sel: Option<usize>,
    pub hits_total: u64,
    pub searching: bool,
    pub worlds: Vec<(String, u64, bool)>,
    pub net: Net,
    pub disk_total: u64,
    pub disk: Vec<(String, u64)>,
    pub world_sel: Option<usize>,
    pub notes_dirty: bool,
    pub playit: Playit,
    pub upd: UpdateInfo,
    upd_rx: Option<std::sync::mpsc::Receiver<crate::updates::Msg>>,
    pub pl_enabled: bool,
    pub pl_address: String,
    pub console: HashMap<String, Vec<(String, String)>>,
    pub scroll: HashMap<String, f32>,
    pub follow: bool,
    pub hovered: Option<String>,
    pub focus: Option<String>,
    pub inputs: HashMap<String, String>,
    pub props: Vec<(String, String, String)>,
    pub backups: Vec<Backup>,
    pub backup_sel: Option<usize>,
    pub toast: Option<(String, Instant)>,
    pub motion: crate::anim::Motion,
    /// The dialog that is closing: still drawn while it fades out.
    pub last_dialog: Option<Dialog>,
    select_after_refresh: Option<String>,
}

impl App {
    pub fn new(theme: Theme) -> App {
        let mut app = App {
            theme,
            client: None,
            connection_error: None,
            pending: HashMap::new(),
            servers: vec![],
            selected: None,
            screen: Screen::List,
            dialog: None,
            software: vec![],
            form: NewServerForm { software: 0, versions: vec![], version: None, unstable: false, loading: false },
            vform: NewServerForm { software: 0, versions: vec![], version: None, unstable: false, loading: false },
            task: None,
            task_is_version: false,
            task_is_addon: false,
            addons: vec![],
            addon_folder: String::new(),
            addon_tab: 0,
            addon_sel: None,
            hits: vec![],
            hit_sel: None,
            hits_total: 0,
            searching: false,
            worlds: vec![],
            net: Net::default(),
            disk_total: 0,
            disk: vec![],
            world_sel: None,
            notes_dirty: false,
            playit: Playit::default(),
            upd: UpdateInfo { phase: "idle".into(), ..Default::default() },
            upd_rx: None,
            pl_enabled: false,
            pl_address: String::new(),
            console: HashMap::new(),
            scroll: HashMap::new(),
            follow: true,
            hovered: None,
            focus: None,
            inputs: HashMap::new(),
            props: vec![],
            backups: vec![],
            backup_sel: None,
            toast: None,
            motion: crate::anim::Motion::new(),
            last_dialog: None,
            select_after_refresh: None,
        };
        app.connect();
        app
    }

    pub fn connect(&mut self) {
        match Client::connect() {
            Ok(c) => {
                self.client = Some(c);
                self.connection_error = None;
                self.call(Tag::List, "servers.list", json!({}));
                self.call(Tag::Software, "software.list", json!({}));
            }
            Err(e) => self.connection_error = Some(e),
        }
    }

    fn call(&mut self, tag: Tag, method: &str, params: Value) {
        if let Some(c) = self.client.as_mut() {
            let id = c.call(method, params);
            self.pending.insert(id, tag);
        }
    }

    pub fn selected_server(&self) -> Option<&Server> {
        self.selected.and_then(|i| self.servers.get(i))
    }

    pub fn open_server(&self) -> Option<&Server> {
        match &self.screen {
            Screen::Server(id, _) => self.servers.iter().find(|s| &s.id == id),
            Screen::List => None,
        }
    }

    pub fn toast(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now()));
    }

    pub fn input(&self, id: &str) -> &str {
        self.inputs.get(id).map(String::as_str).unwrap_or("")
    }

    /// The scroll offset to show for an area (the console sticks to the end while `follow` is on).
    pub fn scroll_of(&self, id: &str) -> f32 {
        if id == "console" && self.follow {
            f32::MAX
        } else {
            self.scroll.get(id).copied().unwrap_or(0.0)
        }
    }

    fn fetch_versions(&mut self) {
        let Some((key, _)) = self.software.get(self.form.software).cloned() else { return };
        self.form.loading = true;
        self.form.versions.clear();
        self.form.version = None;
        let unstable = self.form.unstable;
        self.call(Tag::Versions, "software.versions", json!({ "software": key, "unstable": unstable }));
    }

    fn fetch_version_page_versions(&mut self) {
        let Some((key, _)) = self.software.get(self.vform.software).cloned() else { return };
        self.vform.loading = true;
        self.vform.versions.clear();
        self.vform.version = None;
        let unstable = self.vform.unstable;
        self.call(Tag::VersionList, "software.versions", json!({ "software": key, "unstable": unstable }));
    }

    /// Saves the notes if they were edited (called before leaving a page).
    fn flush_notes(&mut self) {
        if self.notes_dirty {
            if let Screen::Server(sid, _) = self.screen.clone() {
                let text = self.input("notes").to_string();
                self.call(Tag::Quiet, "servers.notes.set", json!({ "id": sid, "text": text }));
            }
            self.notes_dirty = false;
        }
    }

    fn open_page(&mut self, id: &str, page: Page) {
        self.flush_notes();
        self.screen = Screen::Server(id.to_string(), page);
        self.focus = None;
        match page {
            Page::Console => {
                self.follow = true;
                self.call(Tag::Console(id.to_string()), "servers.console", json!({ "id": id, "max": 500 }));
            }
            Page::Properties => {
                for k in self.inputs.keys().filter(|k| k.starts_with("prop:")).cloned().collect::<Vec<_>>() {
                    self.inputs.remove(&k);
                }
                self.call(Tag::Props, "servers.properties.get", json!({ "id": id }));
            }
            Page::Version => {
                let current = self.servers.iter().find(|s| s.id == id).map(|s| s.software.clone()).unwrap_or_default();
                self.vform.software = self.software.iter().position(|(k, _)| *k == current).unwrap_or(0);
                self.vform.unstable = false;
                self.fetch_version_page_versions();
            }
            Page::Plugins => {
                self.addon_tab = 0;
                self.addon_sel = None;
                self.hits.clear();
                self.hit_sel = None;
                self.inputs.remove("addon-search");
                self.call(Tag::Addons, "servers.addons.list", json!({ "id": id }));
            }
            Page::Notes => {
                self.inputs.remove("notes");
                self.call(Tag::Notes, "servers.notes.get", json!({ "id": id }));
            }
            Page::Worlds => {
                self.world_sel = None;
                self.call(Tag::Worlds, "servers.worlds.list", json!({ "id": id }));
            }
            Page::Settings => {
                self.call(Tag::Settings, "servers.settings.get", json!({ "id": id }));
                self.call(Tag::PlayitStatus, "playit.status", json!({}));
                self.call(Tag::PlayitServer, "servers.playit.get", json!({ "id": id }));
            }
            Page::Network => {
                self.net.message.clear();
                self.call(Tag::Network, "servers.network.get", json!({ "id": id }));
            }
            Page::Disk => self.call(Tag::Disk, "servers.disk.get", json!({ "id": id })),
            Page::Backups => {
                self.backup_sel = None;
                self.call(Tag::Backups, "servers.backups.list", json!({ "id": id }));
            }
            _ => {}
        }
    }

    /// Applies something the user did or the clock. Returns whether the screen must be redrawn.
    pub fn event(&mut self, ev: &Event) -> bool {
        match ev {
            Event::Tick => self.tick(),
            Event::Hover(h) => {
                let changed = self.hovered != *h;
                self.hovered = h.clone();
                changed
            }
            Event::Scroll { id, dy, viewport, content } => {
                let max = (content - viewport).max(0.0);
                let current = if id == "console" && self.follow { max } else { self.scroll.get(id).copied().unwrap_or(0.0).min(max) };
                let next = (current + dy).clamp(0.0, max);
                if id == "console" {
                    self.follow = next >= max - 1.0;
                }
                self.scroll.insert(id.clone(), next);
                true
            }
            Event::Key { key, text, ctrl, .. } => self.key(key, text.as_deref(), *ctrl),
            Event::Click(id) => self.click(id),
        }
    }

    fn tick(&mut self) -> bool {
        let mut changed = self.step_animations();
        if let Some((_, since)) = &self.toast {
            if since.elapsed() > Duration::from_secs(5) {
                self.toast = None;
                changed = true;
            }
        }
        if let Some(rx) = &self.upd_rx {
            let msgs: Vec<_> = rx.try_iter().collect();
            for msg in msgs {
                changed = true;
                match msg {
                    crate::updates::Msg::Checked { current, behind } => {
                        self.upd.version = current;
                        self.upd.phase = if behind.is_empty() { "current".into() } else { "available".into() };
                        self.upd.behind = behind;
                    }
                    crate::updates::Msg::Progress(line) => self.upd.line = line,
                    crate::updates::Msg::Done => {
                        self.upd.phase = "done".into();
                        self.upd_rx = None;
                    }
                    crate::updates::Msg::Failed(e) => {
                        self.upd.phase = "failed".into();
                        self.upd.error = e;
                        self.upd_rx = None;
                    }
                }
                if self.upd_rx.is_none() {
                    break;
                }
            }
        }
        let incoming = self.client.as_mut().map(|c| c.poll()).unwrap_or_default();
        for msg in incoming {
            changed = true;
            match msg {
                Incoming::Response { id, ok, result, error } => {
                    if let Some(tag) = self.pending.remove(&id) {
                        self.on_response(tag, ok, result, error);
                    }
                }
                Incoming::Event(v) => self.on_event(&v),
                Incoming::Closed => {
                    self.client = None;
                    self.connection_error = Some("The connection to the core was lost.".into());
                }
            }
        }
        changed
    }

    fn on_event(&mut self, v: &Value) {
        let str_of = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        match v.get("event").and_then(Value::as_str).unwrap_or("") {
            "servers.changed" => self.call(Tag::List, "servers.list", json!({})),
            "playit.changed" => {
                let busy = self.playit.busy;
                self.playit = Playit::from_json(v, busy);
                if let Screen::Server(sid, Page::Settings) = self.screen.clone() {
                    self.call(Tag::PlayitServer, "servers.playit.get", json!({ "id": sid }));
                }
            }
            "addons.changed" => {
                if let Screen::Server(sid, Page::Plugins) = self.screen.clone() {
                    self.call(Tag::Addons, "servers.addons.list", json!({ "id": sid }));
                }
            }
            "server.state" => {
                let (id, state) = (str_of("server"), str_of("state"));
                if let Some(s) = self.servers.iter_mut().find(|s| s.id == id) {
                    s.state = state;
                }
            }
            "server.exited" => {
                if v.get("crashed").and_then(Value::as_bool).unwrap_or(false) {
                    let name = self.servers.iter().find(|s| s.id == str_of("server")).map(|s| s.name.clone()).unwrap_or_default();
                    self.toast(format!("{name} stopped unexpectedly. See its console."));
                }
            }
            "console.line" => {
                let lines = self.console.entry(str_of("server")).or_default();
                lines.push((str_of("level"), str_of("text")));
                if lines.len() > 500 {
                    lines.drain(0..lines.len() - 500);
                }
            }
            "task" => {
                let number = v.get("task").and_then(Value::as_i64).unwrap_or(0);
                if self.task.as_ref().map(|t| t.number) != Some(number) {
                    return;
                }
                match v.get("state").and_then(Value::as_str).unwrap_or("") {
                    "done" => {
                        self.task = None;
                        if self.task_is_addon {
                            self.toast("Installed. Start the server to use it.");
                            self.addon_tab = 0;
                            if let Screen::Server(sid, _) = self.screen.clone() {
                                self.call(Tag::Addons, "servers.addons.list", json!({ "id": sid }));
                            }
                        } else if self.task_is_version {
                            self.toast("Installed. Start the server to use it.");
                        } else {
                            self.dialog = None;
                            self.select_after_refresh = Some(self.input("new-name").to_string());
                        }
                        self.call(Tag::List, "servers.list", json!({}));
                    }
                    "failed" => {
                        self.task = None;
                        let title = if self.task_is_addon { "Could not install it" } else if self.task_is_version { "Could not change the version" } else { "Could not create the server" };
                        self.dialog = Some(Dialog::Message { title: title.into(), text: str_of("error") });
                    }
                    _ => {
                        if let Some(t) = self.task.as_mut() {
                            if let Some(p) = v.get("progress").and_then(Value::as_f64) {
                                t.progress = p as f32;
                            }
                            if v.get("status").is_some() {
                                t.status = str_of("status");
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn on_response(&mut self, tag: Tag, ok: bool, result: Value, error: String) {
        match tag {
            Tag::List if ok => {
                let keep = self.selected_server().map(|s| s.id.clone());
                self.servers = result
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|s| {
                                let g = |k: &str| s.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                                Server { id: g("id"), name: g("name"), software: g("software"), software_name: g("softwareName"), version: g("version"), state: g("state"), eula: s.get("eula").and_then(Value::as_bool).unwrap_or(false), imported: s.get("imported").and_then(Value::as_bool).unwrap_or(false) }
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let want = self.select_after_refresh.take();
                self.selected = match want {
                    Some(name) if !name.is_empty() => self.servers.iter().position(|s| s.name == name),
                    _ => keep.and_then(|id| self.servers.iter().position(|s| s.id == id)),
                }
                .or(if self.servers.is_empty() { None } else { Some(0) });
            }
            Tag::Software if ok => {
                self.software = result.as_array().map(|a| a.iter().map(|s| (s["key"].as_str().unwrap_or("").to_string(), s["name"].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
            }
            Tag::Versions => {
                self.form.loading = false;
                if ok {
                    self.form.versions = result.as_array().map(|a| a.iter().map(|v| (v["id"].as_str().unwrap_or("").to_string(), v["stable"].as_bool().unwrap_or(true))).collect()).unwrap_or_default();
                    self.form.version = self.form.versions.first().map(|v| v.0.clone());
                } else {
                    self.toast(format!("Could not load versions: {error}"));
                }
            }
            Tag::VersionList => {
                self.vform.loading = false;
                if ok {
                    self.vform.versions = result.as_array().map(|a| a.iter().map(|v| (v["id"].as_str().unwrap_or("").to_string(), v["stable"].as_bool().unwrap_or(true))).collect()).unwrap_or_default();
                } else {
                    self.toast(format!("Could not load versions: {error}"));
                }
            }
            Tag::VersionChange => {
                if ok {
                    let number = result["task"].as_i64().unwrap_or(0);
                    self.task_is_version = true;
                    self.task_is_addon = false;
                    self.task = Some(TaskInfo { number, progress: 0.0, status: "Starting...".into() });
                } else {
                    self.task = None;
                    self.dialog = Some(Dialog::Message { title: "Could not change the version".into(), text: error });
                }
            }
            Tag::AddonInstall => {
                if ok {
                    self.task = Some(TaskInfo { number: result["task"].as_i64().unwrap_or(0), progress: 0.0, status: "Starting...".into() });
                } else {
                    self.task = None;
                    self.dialog = Some(Dialog::Message { title: "Could not install it".into(), text: error });
                }
            }
            Tag::ImportInspect if ok => {
                let g = |k: &str| result[k].as_str().unwrap_or("").to_string();
                let n = |k: &str| result[k].as_u64().unwrap_or(0) as u32;
                self.dialog = Some(Dialog::Import(Some(Found {
                    error: g("error"), path: g("path"), name: g("name"), jar: g("jar"), software: g("softwareName"), version: g("version"),
                    java: n("javaMajor"), min_mem: n("minMem"), max_mem: n("maxMem"), script: g("script"), eula: result["eula"].as_bool().unwrap_or(false),
                })));
            }
            Tag::ImportRun => {
                if !ok {
                    self.dialog = Some(Dialog::Message { title: "Could not import it".into(), text: error });
                }
            }
            Tag::Create => {
                if ok {
                    let number = result["task"].as_i64().unwrap_or(0);
                    self.task_is_version = false;
                    self.task_is_addon = false;
                    self.task = Some(TaskInfo { number, progress: 0.0, status: "Starting...".into() });
                } else {
                    self.task = None;
                    self.dialog = Some(Dialog::Message { title: "Could not create the server".into(), text: error });
                }
            }
            Tag::Start(id) => {
                if !ok {
                    if error == "eula" {
                        self.dialog = Some(Dialog::Eula(id));
                    } else if let Some(rest) = error.strip_prefix("java:") {
                        let (major, text) = rest.split_once(':').map(|x| (x.0.parse().unwrap_or(0), x.1)).unwrap_or((0, rest));
                        self.dialog = Some(Dialog::Java { id, major, text: text.to_string(), busy: false });
                    } else {
                        self.dialog = Some(Dialog::Message { title: "Could not start the server".into(), text: error });
                    }
                }
            }
            Tag::Console(id) if ok => {
                let lines = result.as_array().map(|a| a.iter().map(|l| (l["level"].as_str().unwrap_or("info").to_string(), l["text"].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
                self.console.insert(id, lines);
            }
            Tag::Props if ok => {
                self.props = result.as_array().map(|a| a.iter().map(|p| (p["key"].as_str().unwrap_or("").to_string(), p["value"].as_str().unwrap_or("").to_string(), p["description"].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
            }
            Tag::PlayitStatus if ok => self.playit = Playit::from_json(&result, self.playit.busy),
            Tag::PlayitServer if ok => {
                self.pl_enabled = result["enabled"].as_bool().unwrap_or(false);
                self.pl_address = result["address"].as_str().unwrap_or("").to_string();
            }
            Tag::Network if ok => {
                let busy = self.net.busy;
                let message = std::mem::take(&mut self.net.message);
                self.net = Net {
                    port: result["port"].as_u64().unwrap_or(25565) as u32,
                    addresses: result["addresses"].as_array().map(|a| a.iter().map(|x| (x["name"].as_str().unwrap_or("").to_string(), x["ip"].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default(),
                    running: result["running"].as_bool().unwrap_or(false),
                    port_free: result["portFree"].as_bool().unwrap_or(true),
                    upnp_open: result["upnpOpen"].as_bool().unwrap_or(false),
                    external_ip: result["externalIp"].as_str().unwrap_or("").to_string(),
                    busy,
                    message,
                };
            }
            Tag::NetOpen | Tag::NetClose => {
                self.net.busy = false;
                if ok {
                    self.net.upnp_open = matches!(tag, Tag::NetOpen);
                    self.net.external_ip = result["externalIp"].as_str().unwrap_or("").to_string();
                    self.net.message = if self.net.upnp_open { "Port opened on your router.".into() } else { "Port closed.".into() };
                } else {
                    self.net.message = error;
                }
            }
            Tag::Disk if ok => {
                self.disk_total = result["total"].as_f64().unwrap_or(0.0) as u64;
                self.disk = result["entries"].as_array().map(|a| a.iter().map(|e| (e["name"].as_str().unwrap_or("").to_string(), e["size"].as_f64().unwrap_or(0.0) as u64)).collect()).unwrap_or_default();
            }
            Tag::JavaInstall(id) => {
                if ok {
                    self.dialog = None;
                    self.toast("Java is installed. Starting the server...");
                    self.call(Tag::Start(id.clone()), "servers.start", json!({ "id": id }));
                } else {
                    self.dialog = Some(Dialog::Message { title: "Could not download Java".into(), text: error });
                }
            }
            Tag::PlayitInstall => {
                self.playit.busy = false;
                if ok {
                    self.playit.installed = true;
                    self.toast("playit is installed.");
                } else {
                    self.dialog = Some(Dialog::Message { title: "Could not install playit".into(), text: error });
                }
            }
            Tag::PlayitLink => {
                if ok {
                    let url = result["url"].as_str().unwrap_or("").to_string();
                    let _ = std::process::Command::new("xdg-open").arg(&url).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
                    self.playit.claim_url = url;
                    self.playit.state = "linking".into();
                } else {
                    self.dialog = Some(Dialog::Message { title: "Could not link playit".into(), text: error });
                }
            }
            Tag::Notes if ok => {
                self.inputs.insert("notes".into(), result["text"].as_str().unwrap_or("").to_string());
                self.notes_dirty = false;
            }
            Tag::Worlds if ok => {
                self.worlds = result.as_array().map(|a| a.iter().map(|w| (w["name"].as_str().unwrap_or("").to_string(), w["size"].as_f64().unwrap_or(0.0) as u64, w["active"].as_bool().unwrap_or(false))).collect()).unwrap_or_default();
                self.world_sel = None;
            }
            Tag::Settings if ok => {
                let num = |k: &str| match result[k].as_i64().unwrap_or(0) { 0 => String::new(), n => n.to_string() };
                self.inputs.insert("set:min".into(), num("minMemory"));
                self.inputs.insert("set:max".into(), num("maxMemory"));
                self.inputs.insert("set:args".into(), result["jvmArgs"].as_str().unwrap_or("").to_string());
                self.inputs.insert("set:java".into(), result["javaPath"].as_str().unwrap_or("").to_string());
            }
            Tag::Addons if ok => {
                self.addon_folder = result["folder"].as_str().unwrap_or("").to_string();
                self.addons = result["items"].as_array().map(|a| a.iter().map(|x| Addon {
                    file: x["file"].as_str().unwrap_or("").to_string(),
                    title: x["title"].as_str().unwrap_or("").to_string(),
                    version: x["version"].as_str().unwrap_or("").to_string(),
                    size: x["size"].as_f64().unwrap_or(0.0) as u64,
                    enabled: x["enabled"].as_bool().unwrap_or(true),
                }).collect()).unwrap_or_default();
                self.addon_sel = None;
            }
            Tag::AddonSearch => {
                self.searching = false;
                if ok {
                    self.hits_total = result["total"].as_u64().unwrap_or(0);
                    self.hits = result["items"].as_array().map(|a| a.iter().map(|x| Hit {
                        project: x["project"].as_str().unwrap_or("").to_string(),
                        title: x["title"].as_str().unwrap_or("").to_string(),
                        author: x["author"].as_str().unwrap_or("").to_string(),
                        description: x["description"].as_str().unwrap_or("").to_string(),
                        downloads: x["downloads"].as_f64().unwrap_or(0.0) as u64,
                    }).collect()).unwrap_or_default();
                    self.hit_sel = None;
                } else {
                    self.dialog = Some(Dialog::Message { title: "Could not search Modrinth".into(), text: error });
                }
            }
            Tag::Backups if ok => {
                self.backups = result.as_array().map(|a| a.iter().map(|b| Backup { path: b["path"].as_str().unwrap_or("").to_string(), name: b["name"].as_str().unwrap_or("").to_string(), size: b["size"].as_f64().unwrap_or(0.0) as u64 }).collect()).unwrap_or_default();
            }
            Tag::Refresh(id) => {
                if ok {
                    self.toast("Done.");
                    self.call(Tag::Backups, "servers.backups.list", json!({ "id": id }));
                } else {
                    self.dialog = Some(Dialog::Message { title: "That did not work".into(), text: error });
                }
            }
            Tag::Quiet => {
                if !ok {
                    self.dialog = Some(Dialog::Message { title: "That did not work".into(), text: error });
                }
            }
            _ => {
                if !ok {
                    self.toast(error);
                }
            }
        }
    }

    fn click(&mut self, id: &str) -> bool {
        // dialogs first: nothing under them can be clicked
        if self.dialog.is_some() {
            return self.click_dialog(id);
        }
        if let Some(rest) = id.strip_prefix("input:") {
            self.focus = Some(rest.to_string());
            return true;
        }
        if let Some(n) = id.strip_prefix("srv:").and_then(|n| n.parse::<usize>().ok()) {
            if n < self.servers.len() {
                if self.selected == Some(n) {
                    let sid = self.servers[n].id.clone();
                    self.open_page(&sid, Page::Console);
                } else {
                    self.selected = Some(n);
                }
            }
            return true;
        }
        if let Some(p) = id.strip_prefix("page:").and_then(Page::from_key) {
            if let Screen::Server(sid, _) = self.screen.clone() {
                self.open_page(&sid, p);
            }
            return true;
        }
        if let Some(i) = id.strip_prefix("vsw:").and_then(|n| n.parse::<usize>().ok()) {
            self.vform.software = i;
            self.fetch_version_page_versions();
            return true;
        }
        if let Some(v) = id.strip_prefix("vver:") {
            self.vform.version = Some(v.to_string());
            return true;
        }
        if id == "vunstable" {
            self.vform.unstable = !self.vform.unstable;
            self.fetch_version_page_versions();
            return true;
        }
        if id == "vinstall" {
            if let (Screen::Server(sid, _), Some(version), Some((software, _))) = (self.screen.clone(), self.vform.version.clone(), self.software.get(self.vform.software).cloned()) {
                self.dialog = Some(Dialog::ConfirmVersion { id: sid, software, version });
            }
            return true;
        }
        if let Some(k) = id.strip_prefix("togg:") {
            let key = format!("prop:{k}");
            let current = self.inputs.get(&key).cloned().or_else(|| self.props.iter().find(|p| p.0 == k).map(|p| p.1.clone())).unwrap_or_default();
            self.inputs.insert(key, if current == "true" { "false".into() } else { "true".into() });
            return true;
        }
        if let Some(n) = id.strip_prefix("bk:sel:").and_then(|n| n.parse::<usize>().ok()) {
            self.backup_sel = Some(n);
            return true;
        }
        if let Some(n) = id.strip_prefix("ad:sel:").and_then(|n| n.parse::<usize>().ok()) {
            self.addon_sel = Some(n);
            return true;
        }
        if let Some(n) = id.strip_prefix("ad:hit:").and_then(|n| n.parse::<usize>().ok()) {
            self.hit_sel = Some(n);
            return true;
        }
        if let Some(n) = id.strip_prefix("wd:sel:").and_then(|n| n.parse::<usize>().ok()) {
            self.world_sel = Some(n);
            return true;
        }
        match id {
            "wd:active" | "wd:delete" => {
                if let (Screen::Server(sid, _), Some((name, _, _))) = (self.screen.clone(), self.world_sel.and_then(|i| self.worlds.get(i)).cloned()) {
                    if id == "wd:delete" {
                        self.dialog = Some(Dialog::ConfirmWorld { id: sid, name });
                    } else {
                        self.call(Tag::Quiet, "servers.worlds.setActive", json!({ "id": sid, "name": name }));
                        self.call(Tag::Worlds, "servers.worlds.list", json!({ "id": sid }));
                        self.toast("That world will load next time the server starts.");
                    }
                }
            }
            "pl:install" => {
                self.playit.busy = true;
                self.call(Tag::PlayitInstall, "playit.install", json!({}));
            }
            "pl:tunnel" => {
                let url = self.playit.tunnel_url.clone();
                let _ = std::process::Command::new("xdg-open").arg(&url).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
            }
            "pl:link" => self.call(Tag::PlayitLink, "playit.link", json!({})),
            "pl:unlink" => {
                self.call(Tag::Quiet, "playit.unlink", json!({}));
                self.call(Tag::PlayitStatus, "playit.status", json!({}));
            }
            "pl:toggle" => {
                if let Screen::Server(sid, _) = self.screen.clone() {
                    self.pl_enabled = !self.pl_enabled;
                    self.call(Tag::Quiet, "servers.playit.set", json!({ "id": sid, "enabled": self.pl_enabled }));
                    self.toast(if self.pl_enabled { "The tunnel starts with the server." } else { "The tunnel is off for this server." });
                }
            }
            "notes:save" => {
                self.flush_notes();
                self.toast("Notes saved.");
            }
            "set:save" => {
                if let Screen::Server(sid, _) = self.screen.clone() {
                    let n = |k: &str| self.input(k).trim().parse::<i64>().unwrap_or(0);
                    let params = json!({ "id": sid, "minMemory": n("set:min"), "maxMemory": n("set:max"), "jvmArgs": self.input("set:args"), "javaPath": self.input("set:java") });
                    self.toast("Saved. Applies the next time the server starts.");
                    self.call(Tag::Quiet, "servers.settings.set", params);
                }
            }
            "ad:tab:0" => self.addon_tab = 0,
            "ad:tab:1" => {
                self.addon_tab = 1;
                if self.hits.is_empty() && !self.searching {
                    self.search_addons();
                }
            }
            "ad:search" => self.search_addons(),
            "ad:toggle" | "ad:remove" => {
                if let (Screen::Server(sid, _), Some(a)) = (self.screen.clone(), self.addon_sel.and_then(|i| self.addons.get(i)).cloned()) {
                    if id == "ad:remove" {
                        self.call(Tag::Quiet, "servers.addons.remove", json!({ "id": sid, "file": a.file }));
                    } else {
                        self.call(Tag::Quiet, "servers.addons.enable", json!({ "id": sid, "file": a.file, "enabled": !a.enabled }));
                    }
                    // the answer to either is just "ok"; ask for the list again once the core has done it
                    self.call(Tag::Addons, "servers.addons.list", json!({ "id": sid }));
                }
            }
            "ad:install" => {
                if let (Screen::Server(sid, _), Some(h)) = (self.screen.clone(), self.hit_sel.and_then(|i| self.hits.get(i)).cloned()) {
                    self.task_is_addon = true;
                    self.task_is_version = false;
                    self.task = Some(TaskInfo { number: -1, progress: 0.0, status: "Starting...".into() });
                    self.call(Tag::AddonInstall, "servers.addons.install", json!({ "id": sid, "project": h.project, "title": h.title }));
                }
            }
            "import" => {
                self.dialog = Some(Dialog::Import(None));
                self.inputs.insert("import-path".into(), String::new());
                self.focus = Some("import-path".into());
            }
            "add" => {
                self.dialog = Some(Dialog::NewServer);
                self.inputs.insert("new-name".into(), "My server".into());
                self.focus = Some("new-name".into());
                self.form.unstable = false;
                if self.software.is_empty() {
                    self.call(Tag::Software, "software.list", json!({}));
                }
                self.fetch_versions();
            }
            "upd:open" => {
                self.dialog = Some(Dialog::Updates);
                if self.upd.phase == "done" || self.upd.phase == "failed" {
                    self.upd.phase = "idle".into();
                }
            }
            "refresh" => {
                self.call(Tag::List, "servers.list", json!({}));
            }
            "retry" => self.connect(),
            "back" => {
                self.flush_notes();
                self.screen = Screen::List;
                self.focus = None;
            }
            "act:start" | "start" => {
                let target = self.open_server().or_else(|| self.selected_server()).map(|s| s.id.clone());
                if let Some(sid) = target {
                    self.call(Tag::Start(sid.clone()), "servers.start", json!({ "id": sid }));
                }
            }
            "act:stop" | "stop" => {
                if let Some(sid) = self.open_server().or_else(|| self.selected_server()).map(|s| s.id.clone()) {
                    self.call(Tag::Quiet, "servers.stop", json!({ "id": sid }));
                }
            }
            "act:kill" | "kill" => {
                if let Some(sid) = self.open_server().or_else(|| self.selected_server()).map(|s| s.id.clone()) {
                    self.call(Tag::Quiet, "servers.kill", json!({ "id": sid }));
                }
            }
            "act:edit" => {
                if let Some(sid) = self.selected_server().map(|s| s.id.clone()) {
                    self.open_page(&sid, Page::Console);
                }
            }
            "act:delete" => {
                if let Some(sid) = self.selected_server().map(|s| s.id.clone()) {
                    self.dialog = Some(Dialog::ConfirmDelete(sid));
                }
            }
            "net:open" | "net:close" => {
                if let Screen::Server(sid, _) = self.screen.clone() {
                    if !self.net.busy {
                        self.net.busy = true;
                        self.net.message = if id == "net:open" { "Asking your router...".into() } else { "Closing...".into() };
                        let (tag, method) = if id == "net:open" { (Tag::NetOpen, "servers.network.open") } else { (Tag::NetClose, "servers.network.close") };
                        self.call(tag, method, json!({ "id": sid }));
                    }
                }
            }
            "net:refresh" => {
                if let Screen::Server(sid, _) = self.screen.clone() {
                    self.call(Tag::Network, "servers.network.get", json!({ "id": sid }));
                }
            }
            "props:save" => {
                if let Screen::Server(sid, _) = self.screen.clone() {
                    let mut values = serde_json::Map::new();
                    for (k, v, _) in &self.props {
                        if let Some(edited) = self.inputs.get(&format!("prop:{k}")) {
                            if edited != v {
                                values.insert(k.clone(), json!(edited));
                            }
                        }
                    }
                    if values.is_empty() {
                        self.toast("Nothing changed.");
                    } else {
                        let live: Vec<(String, String)> = if self.selected_server().map(|s| s.state == "running").unwrap_or(false) {
                            values.iter().filter_map(|(k, v)| live_command(k, v.as_str().unwrap_or(""))).collect()
                        } else {
                            vec![]
                        };
                        if live.is_empty() {
                            self.toast("Saved. Changes apply the next time the server starts.");
                        } else {
                            self.dialog = Some(Dialog::LiveApply { id: sid.clone(), commands: live });
                        }
                        self.call(Tag::Quiet, "servers.properties.set", json!({ "id": sid, "values": values }));
                        self.call(Tag::Props, "servers.properties.get", json!({ "id": sid }));
                    }
                }
            }
            "bk:create" => {
                if let Screen::Server(sid, _) = self.screen.clone() {
                    self.toast("Creating the backup...");
                    self.call(Tag::Refresh(sid.clone()), "servers.backups.create", json!({ "id": sid, "label": "" }));
                }
            }
            "bk:restore" => {
                if let (Screen::Server(sid, _), Some(i)) = (self.screen.clone(), self.backup_sel) {
                    if let Some(b) = self.backups.get(i) {
                        let path = b.path.clone();
                        self.toast("Restoring...");
                        self.call(Tag::Refresh(sid.clone()), "servers.backups.restore", json!({ "id": sid, "path": path }));
                    }
                }
            }
            "bk:delete" => {
                if let (Screen::Server(sid, _), Some(i)) = (self.screen.clone(), self.backup_sel) {
                    if let Some(b) = self.backups.get(i) {
                        let path = b.path.clone();
                        self.call(Tag::Refresh(sid.clone()), "servers.backups.delete", json!({ "id": sid, "path": path }));
                        self.backup_sel = None;
                    }
                }
            }
            _ => return false,
        }
        true
    }

    fn click_dialog(&mut self, id: &str) -> bool {
        match (self.dialog.clone(), id) {
            (Some(Dialog::Import(found)), _) => {
                if id == "input:import-path" {
                    self.focus = Some("import-path".into());
                } else if id == "dlg:check" {
                    self.inspect_folder();
                } else if id == "dlg:import" {
                    if let Some(f) = found.filter(|f| f.error.is_empty()) {
                        self.task_is_version = false;
                        self.task_is_addon = false;
                        self.inputs.insert("new-name".into(), f.name.clone());
                        self.call(Tag::ImportRun, "servers.import", json!({ "path": f.path, "name": f.name }));
                    }
                } else if id == "dlg:cancel" {
                    self.dialog = None;
                } else {
                    return false;
                }
                true
            }
            (Some(Dialog::NewServer), _) => {
                if let Some(i) = id.strip_prefix("sw:").and_then(|n| n.parse::<usize>().ok()) {
                    self.form.software = i;
                    self.fetch_versions();
                } else if let Some(v) = id.strip_prefix("ver:") {
                    self.form.version = Some(v.to_string());
                } else if id == "unstable" {
                    self.form.unstable = !self.form.unstable;
                    self.fetch_versions();
                } else if id == "input:new-name" {
                    self.focus = Some("new-name".into());
                } else if id == "dlg:cancel" {
                    self.dialog = None;
                    self.task = None;
                } else if id == "dlg:create" {
                    self.create_server();
                } else {
                    return false;
                }
                true
            }
            (Some(Dialog::ConfirmVersion { id: sid, software, version }), "dlg:yes") => {
                self.dialog = None;
                self.task = Some(TaskInfo { number: -1, progress: 0.0, status: "Starting...".into() });
                self.task_is_version = true;
                self.task_is_addon = false;
                self.call(Tag::VersionChange, "servers.version.change", json!({ "id": sid, "software": software, "version": version, "backup": true }));
                true
            }
            (Some(Dialog::Java { id, major, text, busy }), "dlg:yes") => {
                if !busy {
                    let (id, major, text) = (id.clone(), major, text.clone());
                    self.dialog = Some(Dialog::Java { id: id.clone(), major, text, busy: true });
                    self.call(Tag::JavaInstall(id), "java.install", json!({ "major": major }));
                }
                true
            }
            (Some(Dialog::LiveApply { id, commands }), "dlg:yes") => {
                let (id, commands) = (id.clone(), commands.clone());
                self.dialog = None;
                for (_, cmd) in &commands {
                    self.call(Tag::Quiet, "servers.command", json!({ "id": id, "text": cmd }));
                }
                self.toast("Saved and applied to the running server.");
                true
            }
            (Some(Dialog::LiveApply { .. }), "dlg:no") => {
                self.dialog = None;
                self.toast("Saved. The changes apply the next time the server starts.");
                true
            }
            (Some(Dialog::Eula(sid)), "dlg:yes") => {
                self.dialog = None;
                self.call(Tag::Quiet, "servers.acceptEula", json!({ "id": sid }));
                self.call(Tag::Start(sid.clone()), "servers.start", json!({ "id": sid }));
                true
            }
            (Some(Dialog::Updates), "dlg:check") => {
                let (tx, rx) = std::sync::mpsc::channel();
                self.upd_rx = Some(rx);
                self.upd.phase = "checking".into();
                crate::updates::check(tx);
                true
            }
            (Some(Dialog::Updates), "dlg:go") => {
                let (tx, rx) = std::sync::mpsc::channel();
                self.upd_rx = Some(rx);
                self.upd.phase = "updating".into();
                self.upd.line = "Starting...".into();
                crate::updates::update(tx);
                true
            }
            (Some(Dialog::ConfirmWorld { id: sid, name }), "dlg:yes") => {
                self.dialog = None;
                self.call(Tag::Quiet, "servers.worlds.delete", json!({ "id": sid, "name": name }));
                self.call(Tag::Worlds, "servers.worlds.list", json!({ "id": sid }));
                true
            }
            (Some(Dialog::ConfirmDelete(sid)), "dlg:yes") => {
                self.dialog = None;
                self.screen = Screen::List;
                self.call(Tag::Quiet, "servers.delete", json!({ "id": sid }));
                true
            }
            (Some(_), "dlg:no" | "dlg:ok" | "dlg:cancel") => {
                self.dialog = None;
                true
            }
            _ => false,
        }
    }

    fn search_addons(&mut self) {
        if let Screen::Server(sid, _) = self.screen.clone() {
            self.searching = true;
            let q = self.input("addon-search").trim().to_string();
            self.call(Tag::AddonSearch, "servers.addons.search", json!({ "id": sid, "query": q }));
        }
    }

    fn inspect_folder(&mut self) {
        let path = self.input("import-path").trim().to_string();
        if !path.is_empty() {
            self.call(Tag::ImportInspect, "servers.import.inspect", json!({ "path": path }));
        }
    }

    fn create_server(&mut self) {
        if self.task.is_some() {
            return;
        }
        let name = self.input("new-name").trim().to_string();
        let (Some(version), Some((software, _))) = (self.form.version.clone(), self.software.get(self.form.software).cloned()) else {
            self.toast("Pick a version first.");
            return;
        };
        if name.is_empty() {
            self.toast("Give the server a name.");
            return;
        }
        self.task = Some(TaskInfo { number: -1, progress: 0.0, status: "Starting...".into() });
        self.call(Tag::Create, "servers.create", json!({ "name": name, "software": software, "version": version }));
    }

    fn key(&mut self, key: &str, text: Option<&str>, ctrl: bool) -> bool {
        if key == "escape" {
            if self.dialog.is_some() && self.task.is_none() {
                self.dialog = None;
            } else {
                self.focus = None;
            }
            return true;
        }
        let Some(focus) = self.focus.clone() else {
            if key == "enter" && matches!(self.dialog, Some(Dialog::Eula(_) | Dialog::ConfirmDelete(_))) {
                return self.click_dialog("dlg:yes");
            }
            if key == "enter" && matches!(self.dialog, Some(Dialog::Message { .. })) {
                self.dialog = None;
                return true;
            }
            return false;
        };
        // editing a property starts from its current value
        if !self.inputs.contains_key(&focus) {
            if let Some(name) = focus.strip_prefix("prop:") {
                if let Some(p) = self.props.iter().find(|p| p.0 == name) {
                    self.inputs.insert(focus.clone(), p.1.clone());
                }
            }
        }
        match key {
            "backspace" => {
                self.notes_dirty |= focus == "notes";
                self.inputs.entry(focus).or_default().pop();
            }
            "enter" => {
                if focus == "cmd" {
                    let text = self.input("cmd").trim().to_string();
                    if !text.is_empty() {
                        if let Some(sid) = self.open_server().map(|s| s.id.clone()) {
                            self.call(Tag::Quiet, "servers.command", json!({ "id": sid, "text": text }));
                        }
                    }
                    self.inputs.insert("cmd".into(), String::new());
                } else if focus == "notes" {
                    self.inputs.entry(focus).or_default().push('\n');
                    self.notes_dirty = true;
                } else if focus == "addon-search" {
                    self.search_addons();
                } else if focus == "new-name" {
                    self.create_server();
                } else if focus == "import-path" {
                    self.inspect_folder();
                }
            }
            "v" if ctrl => {}
            _ => match text {
                Some(t) if !ctrl => {
                    self.notes_dirty |= focus == "notes";
                    self.inputs.entry(focus).or_default().push_str(t)
                }
                _ => return false,
            },
        }
        true
    }
}

/// The console command that applies a server.properties change to a running server, if there is one.
/// Returns (what changed, the command without a leading slash).
pub fn live_command(key: &str, value: &str) -> Option<(String, String)> {
    let v = value.trim().to_lowercase();
    match key {
        "white-list" if v == "true" || v == "false" => Some((format!("Whitelist {}", if v == "true" { "on" } else { "off" }), format!("whitelist {}", if v == "true" { "on" } else { "off" }))),
        "enforce-whitelist" if v == "true" => Some(("Enforce the whitelist".into(), "whitelist reload".into())),
        "difficulty" => {
            let name = match v.as_str() { "0" => "peaceful", "1" => "easy", "2" => "normal", "3" => "hard", "peaceful" | "easy" | "normal" | "hard" => v.as_str(), _ => return None };
            Some((format!("Difficulty: {name}"), format!("difficulty {name}")))
        }
        "gamemode" => {
            let name = match v.as_str() { "0" => "survival", "1" => "creative", "2" => "adventure", "3" => "spectator", "survival" | "creative" | "adventure" | "spectator" => v.as_str(), _ => return None };
            Some((format!("Default game mode: {name}"), format!("defaultgamemode {name}")))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::live_command;

    #[test]
    fn whitelist_difficulty_and_gamemode_map_to_console_commands() {
        assert_eq!(live_command("white-list", "true").unwrap().1, "whitelist on");
        assert_eq!(live_command("white-list", "false").unwrap().1, "whitelist off");
        assert_eq!(live_command("enforce-whitelist", "true").unwrap().1, "whitelist reload");
        assert_eq!(live_command("difficulty", "2").unwrap().1, "difficulty normal");
        assert_eq!(live_command("difficulty", "HARD").unwrap().1, "difficulty hard");
        assert_eq!(live_command("gamemode", "creative").unwrap().1, "defaultgamemode creative");
        assert_eq!(live_command("gamemode", "3").unwrap().1, "defaultgamemode spectator");
    }

    #[test]
    fn other_properties_and_bad_values_have_no_live_command() {
        assert!(live_command("motd", "hello").is_none());
        assert!(live_command("max-players", "20").is_none());
        assert!(live_command("white-list", "maybe").is_none());
        assert!(live_command("difficulty", "9").is_none());
        assert!(live_command("enforce-whitelist", "false").is_none());
    }
}
