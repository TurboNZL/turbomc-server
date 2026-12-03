//! Turns the app state into screens. Everything here is built from TurboUI blocks and theme tokens.
use crate::app::{App, Dialog, Page, Screen};
use turboui_core::{button, checkbox, col, cube, dialog_at, icon, label, progress, row, spacer, surface, text_input, Align, ButtonKind, Color, Node, Theme};

/// Animated hover amount (0 to 1) of an element.
fn hv(app: &App, id: &str) -> f32 {
    app.hover_amount(id)
}

fn hov(app: &App, id: &str) -> bool {
    app.hovered.as_deref() == Some(id)
}

fn hline(t: &Theme) -> Node {
    col().h(1.0).bg(t.role("border"))
}
fn vline(t: &Theme) -> Node {
    col().w(1.0).bg(t.role("border"))
}

/// A toolbar or action-list entry: icon then text.
fn tool(app: &App, id: &str, ico: &str, text: &str, enabled: bool) -> Node {
    let t = &app.theme;
    let c = if enabled { t.role("text") } else { t.role("disabled") };
    let mut n = row().gap(7.0).pad_xy(10.0, 6.0).align(Align::Center).radius(t.num("radius_ctl"))
        .child(icon(ico, 16.0, c))
        .child(label(text).size(t.num("text_md")).color(c));
    if enabled {
        n = n.id(id);
        if hv(app, id) > 0.01 {
            n = n.bg(t.role("hover").faded(hv(app, id)));
        }
    }
    n
}

fn state_color(t: &Theme, state: &str) -> Color {
    match state {
        "running" => t.role("ok"),
        "starting" | "stopping" => t.role("warn"),
        _ => t.role("disabled"),
    }
}

fn status_bar(app: &App, left: String) -> Node {
    let t = &app.theme;
    row().h(26.0).pad_xy(10.0, 0.0).align(Align::Center)
        .child(label(left).size(t.num("text_sm")).color(t.role("muted")))
        .child(spacer())
        .child(label("TurboMC Server").size(t.num("text_sm")).color(t.role("muted")))
}

/// The window background: ambient light in glass styles, a plain fill otherwise.
fn backdrop(t: &Theme) -> Node {
    let n = col().bg(if t.glass().is_some() { t.role("view") } else { t.role("window") });
    if t.glass().is_some() {
        n.radials(t.ambient().to_vec()).pad(t.num("float")).gap(t.num("float"))
    } else {
        n
    }
}

pub fn root(app: &App) -> Node {
    let t = &app.theme;
    let content = if let Some(err) = &app.connection_error {
        disconnected(app, err)
    } else {
        match &app.screen {
            Screen::List => list_screen(app),
            Screen::Server(..) => server_screen(app),
        }
    };
    let p = app.amount("screen", 1.0);
    let mut page = col().bg(t.role("view")).child(content.grow(1.0).opacity(p).translate(0.0, (1.0 - p) * 10.0));
    if let Some((text, _)) = &app.toast {
        let k = app.amount("toast", 0.0);
        page = page.child(
            col().overlay().align(Align::Center).justify(turboui_core::Justify::End).pad(40.0).opacity(k).translate(0.0, (1.0 - k) * 24.0)
                .child(surface(t, row().pad_xy(18.0, 10.0).child(label(text.clone()).size(t.num("text_md")).color(t.role("text"))), 18.0)),
        );
    }
    if let Some(d) = app.dialog.as_ref().or(app.last_dialog.as_ref()) {
        page = page.child(dialog_view(app, d));
    }
    page
}

fn disconnected(app: &App, err: &str) -> Node {
    let t = &app.theme;
    backdrop(t).grow(1.0).align(Align::Center).justify(turboui_core::Justify::Center).gap(14.0)
        .child(cube(72.0, t.role("accent")))
        .child(label("Can't reach the TurboMC core").bold().size(t.num("text_lg")).color(t.role("text")))
        .child(label(err.to_string()).size(t.num("text_md")).color(t.role("muted")))
        .child(button(t, "retry", "Try again", ButtonKind::Primary, hv(app, "retry"), true))
}

// ---------------------------------------------------------------- the list of servers

fn list_screen(app: &App) -> Node {
    let t = &app.theme;
    let sel = app.selected_server();
    let on = sel.is_some();
    let running = sel.map_or(false, |s| s.running());
    let toolbar = row().pad(4.0).gap(2.0).align(Align::Center)
        .child(tool(app, "add", "plus", "Add Server", true))
        .child(tool(app, "import", "folder", "Import", true))
        .child(col().w(1.0).h(22.0).bg(t.role("border")))
        .child(tool(app, "refresh", "folder", "Refresh", true))
        .child(col().w(1.0).h(22.0).bg(t.role("border")))
        .child(tool(app, "upd:open", "settings", "Updates", true));
    let actions = col().w(176.0).pad(6.0).gap(1.0)
        .child(tool(app, "act:start", "play", "Start", on && !running))
        .child(tool(app, "act:stop", "stop", "Stop", on && running))
        .child(tool(app, "act:kill", "kill", "Kill", on && running))
        .child(col().h(1.0).bg(t.role("border")))
        .child(tool(app, "act:edit", "edit", "Open", on))
        .child(tool(app, "act:delete", "delete", "Delete", on && !running));
    let tiles = if app.servers.is_empty() {
        col().gap(10.0).pad(30.0).align(Align::Center)
            .child(cube(64.0, t.role("accent")))
            .child(label("No servers yet").bold().size(t.num("text_lg")).color(t.role("text")))
            .child(label("Add one to get started: pick the software and a Minecraft version.").size(t.num("text_md")).color(t.role("muted")))
    } else {
        row().wrap().gap(6.0).children(app.servers.iter().enumerate().map(|(i, s)| {
            let id = format!("srv:{i}");
            let mut n = col().id(id.clone()).w(116.0).h(104.0).pad(8.0).gap(6.0).align(Align::Center).radius(t.num("radius_card").min(16.0))
                .child(cube(56.0, t.role("accent")))
                .child(
                    row().gap(5.0).align(Align::Center)
                        .child(icon("dot", 8.0, state_color(t, &s.state)))
                        .child(label(s.name.clone()).size(t.num("text_md")).color(t.role("text"))),
                );
            if app.selected == Some(i) {
                n = n.bg(t.role("selection")).border(1.0, t.role("accent"));
            } else if hv(app, &id) > 0.01 {
                n = n.bg(t.role("hover").faded(hv(app, &id)));
            }
            n
        }))
    };
    let group = col().gap(8.0)
        .child(row().gap(8.0).align(Align::Center).child(label("Servers").size(t.num("text_md")).color(t.role("muted"))).child(hline(t).grow(1.0)))
        .child(tiles);
    let status = match sel {
        Some(s) => format!("{} {}  -  {}", s.software_name, s.version, s.state),
        None => format!("{} servers", app.servers.len()),
    };
    if t.glass().is_some() {
        let f = t.num("float");
        backdrop(t)
            .child(surface(t, toolbar.pad_xy(10.0, 4.0), 9999.0))
            .child(row().grow(1.0).gap(f).child(col().grow(1.0).pad(10.0).clip().child(group)).child(surface(t, actions.pad(12.0), t.num("radius_bar"))))
            .child(status_bar(app, status))
    } else {
        col().bg(t.role("window"))
            .child(toolbar)
            .child(hline(t))
            .child(row().grow(1.0).child(col().grow(1.0).bg(t.role("view")).pad(10.0).clip().child(group)).child(vline(t)).child(actions))
            .child(hline(t))
            .child(status_bar(app, status))
    }
}

// ---------------------------------------------------------------- one server

fn level_color(t: &Theme, level: &str) -> Color {
    match level {
        "error" => t.role("err"),
        "warn" => t.role("warn"),
        "manager" => t.role("accent"),
        "debug" => t.role("muted"),
        _ => t.role("text"),
    }
}

fn console_page(app: &App, sid: &str) -> Node {
    let t = &app.theme;
    let lines = app.console.get(sid).map(Vec::as_slice).unwrap_or(&[]);
    let list = col().gap(2.0).children(lines.iter().map(|(level, text)| label(text.clone()).mono().size(12.0).color(level_color(t, level))));
    let area = col().grow(1.0).pad(10.0).bg(t.role("console_bg")).border(1.0, t.role("border")).radius(t.num("radius_card").min(12.0))
        .child(col().grow(1.0).child(list).scroll_area("console", app.scroll_of("console")));
    let focused = app.focus.as_deref() == Some("cmd");
    let running = app.open_server().map_or(false, |s| s.running());
    col().grow(1.0).gap(8.0)
        .child(area)
        .child(text_input(t, "input:cmd", app.input("cmd"), if running { "Type a command and press Enter" } else { "Start the server to send commands" }, focused))
}

fn properties_page(app: &App) -> Node {
    let t = &app.theme;
    let rows = app.props.iter().map(|(k, v, desc)| {
        let key = format!("prop:{k}");
        let value = app.inputs.get(&key).cloned().unwrap_or_else(|| v.clone());
        let focused = app.focus.as_deref() == Some(key.as_str());
        let editor = if value == "true" || value == "false" {
            checkbox(t, &format!("togg:{k}"), value == "true", "")
        } else {
            text_input(t, &format!("input:{key}"), &value, "", focused).w(260.0)
        };
        let mut r = col().gap(2.0).pad_xy(6.0, 5.0)
            .child(row().gap(12.0).align(Align::Center).child(col().w(230.0).child(label(k.clone()).size(t.num("text_md")).color(t.role("text")))).child(editor));
        if !desc.is_empty() {
            r = r.child(label(desc.clone()).size(11.0).color(t.role("muted")));
        }
        r
    });
    let list = col().gap(2.0).children(rows);
    col().grow(1.0).gap(8.0)
        .child(col().grow(1.0).pad(6.0).bg(t.role("console_bg")).border(1.0, t.role("border")).radius(t.num("radius_card").min(12.0)).child(col().grow(1.0).child(list).scroll_area("props", app.scroll_of("props"))))
        .child(row().gap(8.0).child(spacer()).child(button(t, "props:save", "Save changes", ButtonKind::Primary, hv(app, "props:save"), true)))
}

fn fmt_size(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64)
    } else if bytes >= 1 << 20 {
        format!("{:.1} MB", bytes as f64 / (1u64 << 20) as f64)
    } else {
        format!("{} KB", bytes / 1024)
    }
}

fn backups_page(app: &App) -> Node {
    let t = &app.theme;
    let rows = app.backups.iter().enumerate().map(|(i, b)| {
        let id = format!("bk:sel:{i}");
        let mut r = row().id(id.clone()).gap(12.0).pad_xy(10.0, 8.0).align(Align::Center).radius(t.num("radius_ctl").min(10.0))
            .child(icon("export", 16.0, t.role("text")))
            .child(label(b.name.clone()).size(t.num("text_md")).color(t.role("text")))
            .child(spacer())
            .child(label(fmt_size(b.size)).size(t.num("text_sm")).color(t.role("muted")));
        if app.backup_sel == Some(i) {
            r = r.bg(t.role("selection"));
        } else if hv(app, &id) > 0.01 {
            r = r.bg(t.role("hover").faded(hv(app, &id)));
        }
        r
    });
    let body = if app.backups.is_empty() {
        col().grow(1.0).align(Align::Center).justify(turboui_core::Justify::Center)
            .child(label("No backups yet.").size(t.num("text_md")).color(t.role("muted")))
    } else {
        col().grow(1.0).child(col().gap(2.0).children(rows).scroll_area("backups", app.scroll_of("backups")))
    };
    let sel = app.backup_sel.is_some();
    let stopped = app.open_server().map_or(true, |s| !s.running());
    col().grow(1.0).gap(8.0)
        .child(row().gap(8.0)
            .child(button(t, "bk:create", "Create backup", ButtonKind::Primary, hv(app, "bk:create"), true))
            .child(spacer())
            .child(button(t, "bk:restore", "Restore", ButtonKind::Normal, hv(app, "bk:restore"), sel && stopped))
            .child(button(t, "bk:delete", "Delete", ButtonKind::Danger, hv(app, "bk:delete"), sel)))
        .child(col().grow(1.0).pad(6.0).bg(t.role("console_bg")).border(1.0, t.role("border")).radius(t.num("radius_card").min(12.0)).child(body))
        .child(label(if stopped { "Backups are zip files of the world folders." } else { "Stop the server to restore a backup." }).size(t.num("text_sm")).color(t.role("muted")))
}

fn version_page(app: &App) -> Node {
    let t = &app.theme;
    let f = &app.vform;
    let Some(server) = app.open_server() else { return col() };
    let busy = app.task.is_some();
    let sw_buttons = row().gap(6.0).children(app.software.iter().enumerate().map(|(i, (_, name))| {
        let kind = if i == f.software { ButtonKind::Primary } else { ButtonKind::Normal };
        button(t, &format!("vsw:{i}"), name, kind, hv(app, &format!("vsw:{i}")), !busy)
    }));
    let list_body: Node = if f.loading {
        col().pad(12.0).child(label("Loading versions...").size(t.num("text_md")).color(t.role("muted")))
    } else {
        col().gap(1.0).children(f.versions.iter().map(|(v, stable)| {
            let id = format!("vver:{v}");
            let is_current = *v == server.version && app.software.get(f.software).map_or(false, |(k, _)| *k == server.software);
            let mut r = row().id(id.clone()).gap(8.0).pad_xy(10.0, 5.0).align(Align::Center).radius(6.0).child(label(v.clone()).size(t.num("text_md")).color(t.role("text")));
            if is_current {
                r = r.child(label("installed").size(t.num("text_sm")).color(t.role("ok")));
            }
            if !stable {
                r = r.child(label("snapshot").size(t.num("text_sm")).color(t.role("warn")));
            }
            if f.version.as_deref() == Some(v.as_str()) {
                r = r.bg(t.role("selection"));
            } else if hv(app, &id) > 0.01 {
                r = r.bg(t.role("hover").faded(hv(app, &id)));
            }
            r
        }))
    };
    let list = col().grow(1.0).pad(4.0).bg(t.role("console_bg")).border(1.0, t.role("border")).radius(t.num("radius_card").min(12.0)).clip()
        .child(col().child(list_body).scroll_area("vversions", app.scroll.get("vversions").copied().unwrap_or(0.0)));
    let status: Node = match &app.task {
        Some(task) => col().gap(4.0).child(progress(t, app.amount("progress", 0.0), 420.0)).child(label(if task.status.is_empty() { "Working...".to_string() } else { task.status.clone() }).size(t.num("text_sm")).color(t.role("muted"))),
        None => col().child(label(if server.running() { "Stop the server before changing its version." } else { "Your world and settings are kept; the world is backed up first." }).size(t.num("text_sm")).color(t.role("muted"))),
    };
    col().grow(1.0).gap(8.0)
        .child(label(format!("Installed: {} {}", server.software_name, server.version)).size(t.num("text_md")).color(t.role("text")))
        .child(sw_buttons)
        .child(row().align(Align::Center).child(label("Minecraft version").size(t.num("text_sm")).color(t.role("muted"))).child(spacer()).child(checkbox(t, "vunstable", f.unstable, "Show snapshots")))
        .child(list)
        .child(status)
        .child(row().gap(8.0).child(spacer()).child(button(t, "vinstall", "Install this version", ButtonKind::Primary, hv(app, "vinstall"), !busy && !server.running() && f.version.is_some())))
}

/// One line of a description: cut at a word and end with an ellipsis. (Text wrapping isn't in TurboUI yet.)
fn short(text: &str, max: usize) -> String {
    let line = text.lines().next().unwrap_or("").trim();
    if line.chars().count() <= max {
        return line.to_string();
    }
    let cut: String = line.chars().take(max).collect();
    let cut = cut.rsplit_once(' ').map(|x| x.0).unwrap_or(&cut);
    format!("{}…", cut.trim_end_matches([',', '.', ' ']))
}

fn fmt_count(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1e6)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1e3)
    } else {
        n.to_string()
    }
}

fn addons_page(app: &App) -> Node {
    let t = &app.theme;
    let Some(server) = app.open_server() else { return col() };
    let noun = if server.software == "fabric" { "mods" } else { "plugins" };
    if server.software == "vanilla" {
        return col().grow(1.0).align(Align::Center).justify(turboui_core::Justify::Center).gap(8.0)
            .child(label("Vanilla can't run mods or plugins.").bold().size(t.num("text_lg")).color(t.role("text")))
            .child(label("Switch to Paper, Purpur or Fabric on the Server version page.").size(t.num("text_md")).color(t.role("muted")));
    }
    let busy = app.task.is_some();
    let tab = |i: usize, text: &str| {
        let id = format!("ad:tab:{i}");
        button(t, &id, text, if app.addon_tab == i { ButtonKind::Primary } else { ButtonKind::Normal }, hv(app, &id), true)
    };
    let tabs = row().gap(6.0).child(tab(0, "Installed")).child(tab(1, "Find on Modrinth"));
    let frame = |inner: Node| col().grow(1.0).pad(4.0).bg(t.role("console_bg")).border(1.0, t.role("border")).radius(t.num("radius_card").min(12.0)).clip().child(inner);
    let status: Node = match &app.task {
        Some(task) => col().gap(4.0).child(progress(t, app.amount("progress", 0.0), 420.0)).child(label(if task.status.is_empty() { "Working...".to_string() } else { task.status.clone() }).size(t.num("text_sm")).color(t.role("muted"))),
        None => col(),
    };
    let stopped = !server.running();
    let body = if app.addon_tab == 0 {
        let list: Node = if app.addons.is_empty() {
            col().grow(1.0).align(Align::Center).justify(turboui_core::Justify::Center)
                .child(label(format!("No {noun} yet. Use Find on Modrinth to add some.")).size(t.num("text_md")).color(t.role("muted")))
        } else {
            let rows = app.addons.iter().enumerate().map(|(i, a)| {
                let id = format!("ad:sel:{i}");
                let fg = if a.enabled { t.role("text") } else { t.role("disabled") };
                let mut r = row().id(id.clone()).gap(10.0).pad_xy(10.0, 7.0).align(Align::Center).radius(6.0)
                    .child(icon("folder", 16.0, fg))
                    .child(label(a.title.clone()).size(t.num("text_md")).color(fg));
                if !a.version.is_empty() {
                    r = r.child(label(a.version.clone()).size(t.num("text_sm")).color(t.role("muted")));
                }
                if !a.enabled {
                    r = r.child(label("off").size(t.num("text_sm")).color(t.role("warn")));
                }
                r = r.child(spacer()).child(label(fmt_size(a.size)).size(t.num("text_sm")).color(t.role("muted")));
                if app.addon_sel == Some(i) {
                    r = r.bg(t.role("selection"));
                } else if hv(app, &id) > 0.01 {
                    r = r.bg(t.role("hover").faded(hv(app, &id)));
                }
                r
            });
            col().grow(1.0).child(col().gap(1.0).children(rows).scroll_area("addons", app.scroll_of("addons")))
        };
        let sel = app.addon_sel.and_then(|i| app.addons.get(i));
        let toggle_text = if sel.map_or(true, |a| a.enabled) { "Turn off" } else { "Turn on" };
        col().grow(1.0).gap(8.0)
            .child(frame(list))
            .child(row().gap(8.0).child(spacer())
                .child(button(t, "ad:toggle", toggle_text, ButtonKind::Normal, hv(app, "ad:toggle"), sel.is_some() && stopped))
                .child(button(t, "ad:remove", "Remove", ButtonKind::Danger, hv(app, "ad:remove"), sel.is_some() && stopped)))
    } else {
        let focused = app.focus.as_deref() == Some("addon-search");
        let list: Node = if app.searching {
            col().pad(12.0).child(label("Searching...").size(t.num("text_md")).color(t.role("muted")))
        } else if app.hits.is_empty() {
            col().pad(12.0).child(label("Nothing found for this version.").size(t.num("text_md")).color(t.role("muted")))
        } else {
            col().gap(1.0).children(app.hits.iter().enumerate().map(|(i, h)| {
                let id = format!("ad:hit:{i}");
                let mut r = col().id(id.clone()).gap(2.0).pad_xy(10.0, 7.0).radius(6.0)
                    .child(row().gap(8.0).align(Align::Center)
                        .child(label(h.title.clone()).bold().size(t.num("text_md")).color(t.role("text")))
                        .child(label(format!("by {}", h.author)).size(t.num("text_sm")).color(t.role("muted")))
                        .child(spacer())
                        .child(label(format!("{} downloads", fmt_count(h.downloads))).size(t.num("text_sm")).color(t.role("muted"))))
                    .child(label(short(&h.description, 120)).size(t.num("text_sm")).color(t.role("muted")));
                if app.hit_sel == Some(i) {
                    r = r.bg(t.role("selection"));
                } else if hv(app, &id) > 0.01 {
                    r = r.bg(t.role("hover").faded(hv(app, &id)));
                }
                r
            }))
        };
        let scrolled = col().child(list).scroll_area("hits", app.scroll_of("hits"));
        col().grow(1.0).gap(8.0)
            .child(row().gap(8.0).child(text_input(t, "input:addon-search", app.input("addon-search"), &format!("Search {noun} for Minecraft {}", server.version), focused).grow(1.0))
                .child(button(t, "ad:search", "Search", ButtonKind::Normal, hv(app, "ad:search"), !app.searching)))
            .child(frame(scrolled))
            .child(row().gap(8.0).align(Align::Center)
                .child(label(if stopped { "Dependencies are added for you. From modrinth.com." } else { "Stop the server before adding anything." }).size(t.num("text_sm")).color(t.role("muted")))
                .child(spacer())
                .child(button(t, "ad:install", "Install", ButtonKind::Primary, hv(app, "ad:install"), !busy && stopped && app.hit_sel.is_some())))
    };
    col().grow(1.0).gap(8.0).child(tabs).child(body).child(status)
}

fn notes_page(app: &App) -> Node {
    let t = &app.theme;
    let focused = app.focus.as_deref() == Some("notes");
    let text = app.input("notes");
    let mut lines: Vec<String> = text.split('\n').map(|l| if l.is_empty() { " ".to_string() } else { l.to_string() }).collect();
    if focused {
        if let Some(last) = lines.last_mut() {
            last.push('|');
        }
    }
    let body = if text.is_empty() && !focused {
        col().child(label("Click here to write notes about this server: ports, plugins, who has OP...").size(t.num("text_md")).color(t.role("muted")))
    } else {
        col().gap(2.0).children(lines.into_iter().map(|l| label(l).size(t.num("text_md")).color(t.role("text"))))
    };
    col().grow(1.0).gap(8.0)
        .child(col().id("input:notes").grow(1.0).pad(10.0).bg(t.role("input_bg")).border(1.0, if focused { t.role("accent") } else { t.role("border") }).radius(t.num("radius_card").min(12.0)).clip()
            .child(col().grow(1.0).child(body).scroll_area("notes", app.scroll_of("notes"))))
        .child(row().gap(8.0).align(Align::Center).child(label("Saved as notes.txt next to the server. Enter starts a new line.").size(t.num("text_sm")).color(t.role("muted"))).child(spacer())
            .child(button(t, "notes:save", "Save", ButtonKind::Primary, hv(app, "notes:save"), app.notes_dirty)))
}

fn worlds_page(app: &App) -> Node {
    let t = &app.theme;
    let stopped = app.open_server().map_or(true, |s| !s.running());
    let list: Node = if app.worlds.is_empty() {
        col().grow(1.0).align(Align::Center).justify(turboui_core::Justify::Center)
            .child(label("No worlds yet. Start the server once to make one.").size(t.num("text_md")).color(t.role("muted")))
    } else {
        col().grow(1.0).child(col().gap(1.0).children(app.worlds.iter().enumerate().map(|(i, (name, size, active))| {
            let id = format!("wd:sel:{i}");
            let mut r = row().id(id.clone()).gap(10.0).pad_xy(10.0, 8.0).align(Align::Center).radius(6.0)
                .child(icon("folder", 16.0, t.role("text")))
                .child(label(name.clone()).size(t.num("text_md")).color(t.role("text")));
            if *active {
                r = r.child(label("in use").size(t.num("text_sm")).color(t.role("ok")));
            }
            r = r.child(spacer()).child(label(fmt_size(*size)).size(t.num("text_sm")).color(t.role("muted")));
            if app.world_sel == Some(i) {
                r = r.bg(t.role("selection"));
            } else if hv(app, &id) > 0.01 {
                r = r.bg(t.role("hover").faded(hv(app, &id)));
            }
            r
        })).scroll_area("worlds", app.scroll_of("worlds")))
    };
    let sel = app.world_sel.and_then(|i| app.worlds.get(i));
    col().grow(1.0).gap(8.0)
        .child(col().grow(1.0).pad(4.0).bg(t.role("console_bg")).border(1.0, t.role("border")).radius(t.num("radius_card").min(12.0)).clip().child(list))
        .child(row().gap(8.0).align(Align::Center)
            .child(label(if stopped { "Nether and End folders are counted with their world." } else { "Stop the server to change worlds." }).size(t.num("text_sm")).color(t.role("muted")))
            .child(spacer())
            .child(button(t, "wd:active", "Use this world", ButtonKind::Normal, hv(app, "wd:active"), stopped && sel.map_or(false, |s| !s.2)))
            .child(button(t, "wd:delete", "Delete", ButtonKind::Danger, hv(app, "wd:delete"), stopped && sel.is_some())))
}

fn network_page(app: &App) -> Node {
    let t = &app.theme;
    let n = &app.net;
    let text = |s: String| label(s).size(t.num("text_md")).color(t.role("text"));
    let small = |s: String| label(s).size(t.num("text_sm")).color(t.role("muted"));
    let mut lan = col().gap(3.0);
    if n.addresses.is_empty() {
        lan = lan.child(small("This computer does not seem to be on a network.".into()));
    }
    for (name, ip) in &n.addresses {
        lan = lan.child(row().gap(10.0).child(text(format!("{ip}:{}", n.port))).child(small(name.clone())));
    }
    let port_line = if n.running {
        format!("Port {} (the server is running)", n.port)
    } else if n.port_free {
        format!("Port {} (free)", n.port)
    } else {
        format!("Port {} is used by another program. Stop it or change server-port in Properties.", n.port)
    };
    let card = |title: &str, body: Node| col().gap(6.0).pad(12.0).radius(t.num("radius_card").min(12.0)).bg(t.role("console_bg")).border(1.0, t.role("border"))
        .child(label(title.to_string()).bold().size(t.num("text_md")).color(t.role("text"))).child(body);
    let internet = if n.upnp_open {
        let who = if n.external_ip.is_empty() { "your public address".to_string() } else { format!("{}:{}", n.external_ip, n.port) };
        col().gap(6.0)
            .child(text(format!("Open. Friends outside your house can join at {who}.")))
            .child(small("The port stays open on your router until you close it here.".into()))
            .child(row().child(button(t, "net:close", if n.busy { "Working..." } else { "Close the port" }, ButtonKind::Normal, hv(app, "net:close"), !n.busy)))
    } else {
        col().gap(6.0)
            .child(text("Ask your router to let the internet reach this server (UPnP).".into()))
            .child(small("Only does something when you press the button.".into()))
            .child(small("If your router has UPnP switched off, use the playit tunnel in Settings.".into()))
            .child(row().child(button(t, "net:open", if n.busy { "Working..." } else { "Open the port" }, ButtonKind::Primary, hv(app, "net:open"), !n.busy)))
    };
    let mut page = col().grow(1.0).gap(10.0).pad(4.0)
        .child(card("This server", col().gap(4.0).child(text(port_line))))
        .child(card("Friends on your home network", lan))
        .child(card("Friends over the internet", internet));
    if !n.message.is_empty() {
        page = page.child(small(n.message.clone()));
    }
    page.child(row().child(button(t, "net:refresh", "Refresh", ButtonKind::Normal, hv(app, "net:refresh"), true)))
}

fn disk_page(app: &App) -> Node {
    let t = &app.theme;
    let total = app.disk_total.max(1) as f32;
    let list = col().gap(2.0).children(app.disk.iter().enumerate().map(|(i, (name, size))| {
        let frac = (*size as f32 / total).clamp(0.0, 1.0);
        row().gap(10.0).pad_xy(10.0, 6.0).align(Align::Center)
            .child(col().w(240.0).child(label(short(name, 34)).size(t.num("text_md")).color(t.role("text"))))
            .child(col().w(220.0).h(8.0).radius(4.0).bg(t.role("raised")).clip().child(col().w(220.0 * frac).h(8.0).bg(t.role(if i == 0 { "accent" } else { "muted" }))))
            .child(spacer())
            .child(label(fmt_size(*size)).size(t.num("text_sm")).color(t.role("muted")))
    })).scroll_area("disk", app.scroll_of("disk"));
    col().grow(1.0).gap(8.0)
        .child(row().pad_xy(6.0, 2.0).child(label(format!("Total: {}", fmt_size(app.disk_total))).bold().size(t.num("text_md")).color(t.role("text"))))
        .child(col().grow(1.0).pad(4.0).bg(t.role("console_bg")).border(1.0, t.role("border")).radius(t.num("radius_card").min(12.0)).clip().child(list))
}

fn settings_page(app: &App) -> Node {
    let t = &app.theme;
    let field = |key: &str, title: &str, hint: &str, placeholder: &str, w: f32| {
        let id = format!("set:{key}");
        let focused = app.focus.as_deref() == Some(id.as_str());
        col().gap(3.0).pad_xy(6.0, 6.0)
            .child(label(title).size(t.num("text_md")).color(t.role("text")))
            .child(text_input(t, &format!("input:{id}"), app.input(&id), placeholder, focused).w(w))
            .child(label(hint).size(11.0).color(t.role("muted")))
    };
    let p = &app.playit;
    let tunnel: Node = {
        let mut c = col().gap(6.0).pad_xy(6.0, 10.0)
            .child(label("Let friends join from anywhere (playit.gg)").bold().size(t.num("text_md")).color(t.role("text")))
            .child(label("No port forwarding needed. The playit program runs only while this server runs, and only if you turn it on.").size(11.0).color(t.role("muted")));
        if !p.installed {
            c = c.child(row().gap(8.0).align(Align::Center).child(button(t, "pl:install", if p.busy { "Downloading..." } else { "Install playit" }, ButtonKind::Normal, hv(app, "pl:install"), !p.busy))
                .child(label("Downloads the official program from playit-cloud on GitHub.").size(11.0).color(t.role("muted"))));
        } else if !p.linked {
            c = c.child(row().gap(8.0).align(Align::Center).child(button(t, "pl:link", "Link your playit account", ButtonKind::Normal, hv(app, "pl:link"), p.state != "linking"))
                .child(label(if p.state == "linking" { format!("Waiting for you to approve: {}", p.claim_url) } else { "Opens playit.gg in your browser.".to_string() }).size(11.0).color(t.role("muted"))));
        } else {
            c = c.child(row().gap(10.0).align(Align::Center)
                .child(checkbox(t, "pl:toggle", app.pl_enabled, "Open this server to the internet with playit"))
                .child(spacer())
                .child(button(t, "pl:unlink", "Unlink account", ButtonKind::Normal, hv(app, "pl:unlink"), true)));
            let line = if !p.message.is_empty() { p.message.clone() } else if !app.pl_address.is_empty() { format!("Players join with: {}", app.pl_address) } else { "The address appears here once the server starts.".to_string() };
            if !p.tunnel_url.is_empty() {
                c = c.child(button(t, "pl:tunnel", "Create a tunnel on playit.gg", ButtonKind::Primary, hv(app, "pl:tunnel"), true));
            }
            c = c.child(label(if p.state == "running" && !app.pl_address.is_empty() { format!("Players join with: {}", app.pl_address) } else { line }).size(t.num("text_md")).color(if p.state == "error" { t.role("err") } else { t.role("muted") }));
        }
        c
    };
    col().grow(1.0).gap(8.0)
        .child(col().grow(1.0).pad(6.0).bg(t.role("console_bg")).border(1.0, t.role("border")).radius(t.num("radius_card").min(12.0)).clip()
            .child(col().gap(4.0)
                .child(tunnel)
                .child(field("max", "Maximum memory (MB)", "Leave empty for Java's default. 2048 is 2 GB.", "e.g. 4096", 220.0))
                .child(field("min", "Starting memory (MB)", "Usually the same as the maximum, or empty.", "e.g. 1024", 220.0))
                .child(field("args", "Extra Java arguments", "Added before -jar. Most servers don't need any.", "", 560.0))
                .child(field("java", "Java program", "Empty picks the right Java for this Minecraft version automatically.", "automatic", 560.0))))
        .child(row().gap(8.0).child(spacer()).child(button(t, "set:save", "Save changes", ButtonKind::Primary, hv(app, "set:save"), true)))
}

fn soon_page(app: &App, page: Page) -> Node {
    let t = &app.theme;
    col().grow(1.0).align(Align::Center).justify(turboui_core::Justify::Center).gap(8.0)
        .child(label(page.label()).bold().size(t.num("text_lg")).color(t.role("text")))
        .child(label("This page is not built yet.").size(t.num("text_md")).color(t.role("muted")))
}

fn server_screen(app: &App) -> Node {
    let t = &app.theme;
    let Screen::Server(sid, page) = &app.screen else { return col() };
    let Some(server) = app.open_server() else { return list_screen(app) };
    let pages = col().w(190.0).pad(6.0).gap(1.0).children(Page::ALL.iter().map(|p| {
        let id = format!("page:{}", p.key());
        let mut n = row().id(id.clone()).gap(8.0).pad_xy(10.0, 7.0).align(Align::Center).radius(t.num("radius_ctl"))
            .child(icon(p.icon(), 16.0, t.role("text")))
            .child(label(p.label()).size(t.num("text_md")).color(t.role("text")));
        if p == page {
            n = n.bg(t.role("selection"));
        } else if hv(app, &id) > 0.01 {
            n = n.bg(t.role("hover").faded(hv(app, &id)));
        }
        n
    }));
    let body = match page {
        Page::Console => console_page(app, sid),
        Page::Version => version_page(app),
        Page::Properties => properties_page(app),
        Page::Backups => backups_page(app),
        Page::Plugins => addons_page(app),
        Page::Notes => notes_page(app),
        Page::Worlds => worlds_page(app),
        Page::Network => network_page(app),
        Page::Disk => disk_page(app),
        Page::Settings => settings_page(app),
        other => soon_page(app, *other),
    };
    let running = server.running();
    let buttons = row().gap(8.0)
        .child(button(t, "back", "Back to servers", ButtonKind::Normal, hv(app, "back"), true))
        .child(spacer())
        .child(if running { button(t, "stop", "Stop", ButtonKind::Primary, hv(app, "stop"), server.state == "running") } else { button(t, "start", "Start", ButtonKind::Primary, hv(app, "start"), true) })
        .child(button(t, "kill", "Kill", ButtonKind::Danger, hv(app, "kill"), running));
    let title = row().gap(10.0).align(Align::Center).pad_xy(12.0, 8.0)
        .child(cube(26.0, t.role("accent")))
        .child(label(server.name.clone()).bold().size(t.num("text_lg")).color(t.role("text")))
        .child(label(format!("{} {}", server.software_name, server.version)).size(t.num("text_md")).color(t.role("muted")))
        .child(icon("dot", 9.0, state_color(t, &server.state)))
        .child(label(server.state.clone()).size(t.num("text_sm")).color(t.role("muted")));
    let pg = app.amount("page", 1.0);
    let body = col().grow(1.0).opacity(pg).translate(0.0, (1.0 - pg) * 10.0).child(body);
    let content = col().grow(1.0).pad(8.0).gap(8.0).clip().child(body).child(buttons);
    if t.glass().is_some() {
        let f = t.num("float");
        backdrop(t)
            .child(title)
            .child(row().grow(1.0).gap(f).child(surface(t, pages.pad(12.0), t.num("radius_bar"))).child(content))
    } else {
        col().bg(t.role("window")).child(title).child(hline(t)).child(row().grow(1.0).child(pages).child(vline(t)).child(content))
    }
}

// ---------------------------------------------------------------- dialogs

/// A dialog that pops open (and fades out when dismissed), driven by the "dlg" animation.
fn anim_dialog(app: &App, t: &Theme, title: &str, body: Node, buttons: Vec<Node>, width: f32) -> Node {
    dialog_at(t, title, body, buttons, width, app.amount("dlg", 0.0))
}

fn dialog_view(app: &App, d: &Dialog) -> Node {
    let t = &app.theme;
    let mono = |s: &str| label(s.to_string()).size(t.num("text_md")).color(t.role("text"));
    match d {
        Dialog::Message { title, text } => anim_dialog(app, t, title, mono(text), vec![button(t, "dlg:ok", "OK", ButtonKind::Primary, hv(app, "dlg:ok"), true)], 440.0),
        Dialog::LiveApply { commands, .. } => {
            let mut body = col().gap(6.0).child(mono("These settings can also be changed on the running server right now with console commands:"));
            for (what, cmd) in commands {
                body = body.child(label(format!("{what}   (/{cmd})")).size(t.num("text_md")).color(t.role("accent")));
            }
            body = body.child(mono("Run them now? Otherwise they apply at the next restart."));
            anim_dialog(app, t, "Apply to the running server?", body, vec![button(t, "dlg:no", "Next restart", ButtonKind::Normal, hv(app, "dlg:no"), true), button(t, "dlg:yes", "Run now", ButtonKind::Primary, hv(app, "dlg:yes"), true)], 480.0)
        }
        Dialog::Java { major, text, busy, .. } => {
            let body = if *busy { format!("Downloading Java {major}... this is about 50 MB.") } else { format!("{text}\n\nDownload Java {major} now? It is stored inside TurboMC Server's own folder and does not touch your system.") };
            let mut buttons = vec![button(t, "dlg:no", "Cancel", ButtonKind::Normal, hv(app, "dlg:no"), !*busy)];
            buttons.push(button(t, "dlg:yes", if *busy { "Downloading..." } else { "Download Java" }, ButtonKind::Primary, hv(app, "dlg:yes"), !*busy));
            anim_dialog(app, t, "Java needed", mono(&body), buttons, 480.0)
        }
        Dialog::Eula(_) => anim_dialog(
            app, t,
            "Minecraft EULA",
            col().gap(6.0)
                .child(mono("To run a Minecraft server you must accept the Minecraft End User License Agreement:"))
                .child(label("https://aka.ms/MinecraftEULA").size(t.num("text_md")).color(t.role("accent")))
                .child(mono("Do you accept it?")),
            vec![button(t, "dlg:no", "No", ButtonKind::Normal, hv(app, "dlg:no"), true), button(t, "dlg:yes", "I accept", ButtonKind::Primary, hv(app, "dlg:yes"), true)],
            460.0,
        ),
        Dialog::ConfirmDelete(sid) => {
            let name = app.servers.iter().find(|s| &s.id == sid).map(|s| s.name.clone()).unwrap_or_default();
            let imported = app.servers.iter().find(|s| &s.id == sid).map_or(false, |s| s.imported);
            anim_dialog(
            app,
                t,
                if imported { "Remove server" } else { "Delete server" },
                mono(&if imported { format!("Remove \"{name}\" from the list? Your server folder and its worlds are not touched.") } else { format!("Delete \"{name}\" and everything in its folder, including its worlds? This cannot be undone.") }),
                vec![button(t, "dlg:no", "Cancel", ButtonKind::Normal, hv(app, "dlg:no"), true), button(t, "dlg:yes", if imported { "Remove" } else { "Delete" }, ButtonKind::Danger, hv(app, "dlg:yes"), true)],
                460.0,
            )
        }
        Dialog::Updates => {
            let u = &app.upd;
            let busy = u.phase == "checking" || u.phase == "updating";
            let mut body = col().gap(6.0);
            let text = |s: String| label(s).size(t.num("text_md")).color(t.role("text"));
            let small = |s: String| label(s).size(t.num("text_sm")).color(t.role("muted"));
            match u.phase.as_str() {
                "checking" => body = body.child(text("Checking...".into())),
                "current" => body = body.child(text(format!("You are up to date (version {}).", u.version))),
                "available" => {
                    body = body.child(text(format!("{} new change{} since your version ({}):", u.behind.len(), if u.behind.len() == 1 { "" } else { "s" }, u.version)));
                    for line in u.behind.iter().take(8) {
                        body = body.child(small(if line.chars().count() > 62 { format!("- {}...", line.chars().take(62).collect::<String>()) } else { format!("- {line}") }));
                    }
                    if u.behind.len() > 8 {
                        body = body.child(small(format!("...and {} more", u.behind.len() - 8)));
                    }
                }
                "updating" => body = body.child(text("Updating. Your servers keep running; this takes a few minutes.".into())).child(small(u.line.chars().take(80).collect())),
                "done" => body = body.child(text("Updated. Close and reopen TurboMC Server to use it.".into())),
                "failed" => body = body.child(text("That did not work.".into())).child(small(u.error.chars().take(120).collect())),
                _ => body = body.child(text("Nothing is checked or installed unless you ask.".into())).child(small("Checking only looks at GitHub for newer changes.".into())),
            }
            let mut buttons = vec![button(t, "dlg:ok", "Close", ButtonKind::Normal, hv(app, "dlg:ok"), true)];
            if u.phase == "available" {
                buttons.push(button(t, "dlg:go", "Update now", ButtonKind::Primary, hv(app, "dlg:go"), true));
            } else if u.phase != "done" {
                buttons.push(button(t, "dlg:check", "Check for updates", ButtonKind::Primary, hv(app, "dlg:check"), !busy));
            }
            anim_dialog(app, t, "Updates", body, buttons, 520.0)
        }
        Dialog::ConfirmWorld { name, .. } => anim_dialog(
            app, t,
            "Delete world",
            mono(&format!("Delete the world \"{name}\" with its Nether and End? This cannot be undone. Make a backup first if you might want it back.")),
            vec![button(t, "dlg:no", "Cancel", ButtonKind::Normal, hv(app, "dlg:no"), true), button(t, "dlg:yes", "Delete", ButtonKind::Danger, hv(app, "dlg:yes"), true)],
            460.0,
        ),
        Dialog::ConfirmVersion { software, version, .. } => anim_dialog(
            app, t,
            "Change server version",
            mono(&format!("Install {software} {version} into this server? The world and settings are kept, but a world saved by a newer Minecraft version cannot be opened by an older one. A backup of the world is made first.")),
            vec![button(t, "dlg:no", "Cancel", ButtonKind::Normal, hv(app, "dlg:no"), true), button(t, "dlg:yes", "Install", ButtonKind::Primary, hv(app, "dlg:yes"), true)],
            480.0,
        ),
        Dialog::NewServer => new_server_dialog(app),
        Dialog::Import(found) => {
            let small = |s: String| label(s).size(t.num("text_sm")).color(t.role("muted"));
            let mut body = col().gap(8.0)
                .child(mono("Add a server folder you already have. Nothing is copied or changed."))
                .child(small("It runs from where it is, and removing it from the list leaves your files alone.".into()))
                .child(small("Folder".into()))
                .child(text_input(t, "input:import-path", app.input("import-path"), "/path/to/your/server (paste with Ctrl+V)", app.focus.as_deref() == Some("import-path")));
            let mut can = false;
            if let Some(f) = found {
                if !f.error.is_empty() {
                    body = body.child(label(f.error.clone()).size(t.num("text_md")).color(t.role("err")));
                } else {
                    can = true;
                    let row_ = |k: &str, v: String| row().gap(8.0).child(label(k.to_string()).size(t.num("text_sm")).color(t.role("muted")).w(90.0)).child(label(v).size(t.num("text_md")).color(t.role("text")));
                    let mem = match (f.min_mem, f.max_mem) { (0, 0) => "default".to_string(), (0, m) => format!("up to {m} MB"), (a, m) => format!("{a} to {m} MB") };
                    body = body
                        .child(row_("Name", f.name.clone()))
                        .child(row_("Software", if f.version.is_empty() { f.software.clone() } else { format!("{} {}", f.software, f.version) }))
                        .child(row_("Jar", f.jar.clone()))
                        .child(row_("Memory", mem))
                        .child(row_("Java", if f.java > 0 { format!("{} or newer", f.java) } else { "any installed".into() }))
                        .child(row_("EULA", if f.eula { "already accepted in that folder".into() } else { "not accepted yet (you will be asked when you start it)".into() }));
                    if !f.script.is_empty() {
                        body = body.child(small(format!("Settings were read from {}.", f.script)));
                    }
                }
            }
            anim_dialog(app, t, "Import a server", body, vec![
                button(t, "dlg:cancel", "Cancel", ButtonKind::Normal, hv(app, "dlg:cancel"), true),
                button(t, "dlg:check", "Look inside", ButtonKind::Normal, hv(app, "dlg:check"), true),
                button(t, "dlg:import", "Import", ButtonKind::Primary, hv(app, "dlg:import"), can),
            ], 520.0)
        }
    }
}

fn new_server_dialog(app: &App) -> Node {
    let t = &app.theme;
    let f = &app.form;
    let busy = app.task.is_some();
    let sw_buttons = row().gap(6.0).children(app.software.iter().enumerate().map(|(i, (_, name))| {
        let kind = if i == f.software { ButtonKind::Primary } else { ButtonKind::Normal };
        button(t, &format!("sw:{i}"), name, kind, hv(app, &format!("sw:{i}")), !busy)
    }));
    let versions: Node = if f.loading {
        col().pad(12.0).child(label("Loading versions...").size(t.num("text_md")).color(t.role("muted")))
    } else if f.versions.is_empty() {
        col().pad(12.0).child(label("No versions found.").size(t.num("text_md")).color(t.role("muted")))
    } else {
        col().gap(1.0).children(f.versions.iter().map(|(v, stable)| {
            let id = format!("ver:{v}");
            let mut r = row().id(id.clone()).gap(8.0).pad_xy(10.0, 5.0).align(Align::Center).radius(6.0)
                .child(label(v.clone()).size(t.num("text_md")).color(t.role("text")));
            if !stable {
                r = r.child(label("snapshot").size(t.num("text_sm")).color(t.role("warn")));
            }
            if f.version.as_deref() == Some(v.as_str()) {
                r = r.bg(t.role("selection"));
            } else if hv(app, &id) > 0.01 {
                r = r.bg(t.role("hover").faded(hv(app, &id)));
            }
            r
        }))
    };
    let list = col().h(170.0).pad(4.0).bg(t.role("input_bg")).border(1.0, t.role("border")).radius(10.0).clip()
        .child(col().child(versions).scroll_area("versions", app.scroll.get("versions").copied().unwrap_or(0.0)));
    let body = col().gap(10.0)
        .child(label("Name").size(t.num("text_sm")).color(t.role("muted")))
        .child(text_input(t, "input:new-name", app.input("new-name"), "Server name", app.focus.as_deref() == Some("new-name")))
        .child(label("Software").size(t.num("text_sm")).color(t.role("muted")))
        .child(sw_buttons)
        .child(row().align(Align::Center).child(label("Minecraft version").size(t.num("text_sm")).color(t.role("muted"))).child(spacer()).child(checkbox(t, "unstable", f.unstable, "Show snapshots")))
        .child(list)
        .child(match &app.task {
            Some(task) => col().gap(4.0).child(progress(t, app.amount("progress", 0.0), 420.0)).child(label(if task.status.is_empty() { "Working...".to_string() } else { task.status.clone() }).size(t.num("text_sm")).color(t.role("muted"))),
            None => col(),
        });
    anim_dialog(
        app,
        t,
        "New server",
        body,
        vec![
            button(t, "dlg:cancel", "Cancel", ButtonKind::Normal, hv(app, "dlg:cancel"), true),
            button(t, "dlg:create", "Create", ButtonKind::Primary, hv(app, "dlg:create"), !busy && f.version.is_some()),
        ],
        460.0,
    )
}
