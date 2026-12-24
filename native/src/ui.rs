//! Draws the model with egui and passes on what was done. No rules about servers live here.

use crate::model::{Dialog, Model, Phase, Server};
use eframe::egui::{self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Layout, Margin, Pos2, Rect, Stroke, Vec2, text::LayoutJob};
use std::collections::HashMap;

/// Turbo's purple, dark and light.
pub struct Palette {
    dark: bool,
    bg: Color32,
    surface: Color32,
    raised: Color32,
    line: Color32,
    hover: Color32,
    fg: Color32,
    muted: Color32,
    accent: Color32,
    accent_ink: Color32,
    good: Color32,
    bad: Color32,
    warn: Color32,
}

const fn hex(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}

pub const DARK: Palette = Palette { dark: true, bg: hex(0x120e15), surface: hex(0x1d1723), raised: hex(0x2b2334), line: hex(0x2e2537), hover: hex(0x382d43), fg: hex(0xf2f0f5), muted: hex(0xada0ba), accent: hex(0xa855f7), accent_ink: hex(0x1a0f24), good: hex(0x4ade80), bad: hex(0xf87272), warn: hex(0xf6bb31) };
pub const LIGHT: Palette = Palette { dark: false, bg: hex(0xf7f5fa), surface: hex(0xffffff), raised: hex(0xece6f2), line: hex(0xe0d7ea), hover: hex(0xe0d7ea), fg: hex(0x0f1729), muted: hex(0x61536e), accent: hex(0x8a26e8), accent_ink: hex(0xffffff), good: hex(0x16833e), bad: hex(0xc52020), warn: hex(0xc27e0a) };

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn fonts(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    for (name, data) in [("inter", &include_bytes!("../fonts/Inter-Regular.ttf")[..]), ("bold", include_bytes!("../fonts/Inter-SemiBold.ttf"))] {
        f.font_data.insert(name.into(), egui::FontData::from_static(data).into());
    }
    let fallbacks = f.families[&FontFamily::Proportional].clone();
    f.families.get_mut(&FontFamily::Proportional).expect("proportional").insert(0, "inter".into());
    f.families.insert(FontFamily::Name("bold".into()), [vec!["bold".to_string()], fallbacks].concat());
    ctx.set_fonts(f);
}

fn style(ctx: &egui::Context, p: &Palette) {
    let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.override_text_color = Some(p.fg);
    (v.panel_fill, v.window_fill, v.extreme_bg_color) = (p.bg, p.surface, p.surface);
    v.window_stroke = Stroke::new(1.0, p.line);
    v.selection.bg_fill = p.accent.gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.text_cursor.stroke = Stroke::new(2.0, p.accent);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
        (w.corner_radius, w.bg_stroke) = (CornerRadius::same(10), Stroke::new(1.0, p.line));
    }
    (v.widgets.inactive.weak_bg_fill, v.widgets.hovered.weak_bg_fill, v.widgets.active.weak_bg_fill) = (p.raised, p.hover, p.hover);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(8.0, 6.0);
        for (kind, font) in s.text_styles.iter_mut() {
            if *kind != egui::TextStyle::Monospace {
                font.size = 14.0;
            }
        }
    });
}

/// A button that squeezes when held.
fn button(ui: &mut egui::Ui, p: &Palette, label: &str, accent: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), bold(13.5), Color32::PLACEHOLDER);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + 28.0, 32.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    let on = ui.is_enabled();
    let down = ui.ctx().animate_bool_with_time(resp.id, resp.is_pointer_button_down_on(), 0.09);
    let shown = Rect::from_center_size(rect.center(), rect.size() * (1.0 - 0.06 * down));
    let fill = match (accent, resp.hovered() && on) {
        (true, false) => p.accent,
        (true, true) => p.accent.lerp_to_gamma(p.fg, 0.14),
        (false, false) => p.raised,
        (false, true) => p.hover,
    };
    let fade = if on { 1.0 } else { 0.45 };
    ui.painter().rect_filled(shown, CornerRadius::same(10), fill.gamma_multiply(fade));
    if resp.has_focus() {
        ui.painter().rect_stroke(shown, CornerRadius::same(10), Stroke::new(2.0, p.fg), egui::StrokeKind::Outside);
    }
    ui.painter().galley(shown.center() - galley.size() / 2.0, galley, if accent { p.accent_ink } else { p.fg }.gamma_multiply(fade));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn state_words(state: &str) -> &'static str {
    match state {
        "running" => "Running",
        "starting" => "Starting",
        "stopping" => "Stopping",
        _ => "Stopped",
    }
}

fn dot(ui: &egui::Ui, p: &Palette, at: Pos2, state: &str) {
    let colour = match state {
        "running" => p.good,
        "starting" | "stopping" => {
            // pulse while busy; an idle window draws nothing
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
            p.warn.gamma_multiply(0.65 + 0.35 * (ui.input(|i| i.time) * std::f64::consts::TAU).cos() as f32)
        }
        _ => p.muted,
    };
    ui.painter().circle_filled(at, 4.5, colour);
}

/// What the painter itself remembers: typing, history, and the console laid out.
#[derive(Default)]
pub struct View {
    pub light: bool,
    command: HashMap<String, String>,
    history: HashMap<String, Vec<String>>,
    at: Option<usize>,
    /// (server, revision, dark) the text below was made from
    made: (String, u64, bool),
    text: String,
    job: LayoutJob,
    /// the last selection made in the console, kept through a right-click
    selection: Option<egui::text::CCursorRange>,
}

impl View {
    pub fn draw(&mut self, ui: &mut egui::Ui, m: &mut Model, retry: &mut bool) {
        let p = if self.light { &LIGHT } else { &DARK };
        style(ui.ctx(), p);
        egui::Panel::left("servers").exact_size(240.0).resizable(false).frame(egui::Frame::new().fill(p.surface).inner_margin(Margin::same(12))).show(ui, |ui| self.sidebar(ui, p, m));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.bg)).show(ui, |ui| match (&m.phase, m.server().cloned()) {
            (Phase::Ready, Some(server)) => self.server(ui, p, m, &server),
            (Phase::Ready, None) => middle(ui, p, if m.loaded { "No servers yet" } else { "Loading…" }, if m.loaded { "Import or create one in the main TurboMC Server window." } else { "" }),
            (Phase::Failed(why), _) => {
                let why = why.clone();
                middle(ui, p, "The server manager is not connected", &why);
                ui.vertical_centered(|ui| *retry |= button(ui, p, "Try again", true).clicked());
            }
            (Phase::Starting, _) => middle(ui, p, "Starting the server manager…", ""),
            (Phase::Connecting, _) => middle(ui, p, "Connecting…", ""),
        });
        self.dialog(ui.ctx(), p, m);
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, p: &Palette, m: &mut Model) {
        ui.label(egui::RichText::new("TurboMC Server").font(bold(16.0)));
        ui.add_space(8.0);
        egui::Panel::bottom("look").frame(egui::Frame::new()).show_separator_line(false).show(ui, |ui| {
            if button(ui, p, if self.light { "Dark" } else { "Light" }, false).clicked() {
                self.light = !self.light;
                ui.ctx().request_repaint();
            }
        });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            // the highlight is drawn first, under the rows, and slides to the chosen one
            let mark = ui.painter().add(egui::Shape::Noop);
            let top = ui.cursor().top();
            let mut group = String::new();
            let mut chosen = None;
            let mut pick = None;
            for s in &m.servers {
                if s.group != group {
                    group = s.group.clone();
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(group.to_uppercase()).font(bold(11.0)).color(p.muted));
                }
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), egui::Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, m.selected.as_ref() == Some(&s.id), &s.name));
                if m.selected.as_ref() == Some(&s.id) {
                    chosen = Some(rect.top() - top);
                } else if resp.hovered() || resp.has_focus() {
                    ui.painter().rect_filled(rect, CornerRadius::same(10), p.raised);
                }
                dot(ui, p, rect.left_center() + Vec2::new(13.0, 0.0), &s.state);
                let clip = ui.painter().with_clip_rect(rect.shrink2(Vec2::new(6.0, 0.0)).intersect(ui.clip_rect()));
                clip.text(rect.left_top() + Vec2::new(28.0, 13.0), Align2::LEFT_CENTER, &s.name, bold(13.5), p.fg);
                clip.text(rect.left_top() + Vec2::new(28.0, 31.0), Align2::LEFT_CENTER, format!("{} {}", s.software, s.version), FontId::proportional(12.0), p.muted);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    pick = Some(s.id.clone());
                }
            }
            if let Some(y) = chosen {
                let y = top + ui.ctx().animate_value_with_time(egui::Id::unique("chosen server"), y, 0.18);
                let rect = Rect::from_min_size(Pos2::new(ui.min_rect().left(), y), Vec2::new(ui.min_rect().width(), 44.0));
                let shape = egui::epaint::RectShape::new(rect, CornerRadius::same(10), p.accent.gamma_multiply(0.25), Stroke::NONE, egui::StrokeKind::Inside);
                ui.painter().set(mark, shape);
            }
            if let Some(id) = pick {
                self.at = None;
                m.select(&id);
            }
        });
    }

    fn server(&mut self, ui: &mut egui::Ui, p: &Palette, m: &mut Model, s: &Server) {
        egui::Panel::top("header").frame(egui::Frame::new().inner_margin(Margin::symmetric(20, 12))).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(&s.name).font(bold(20.0)));
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(10.0, 16.0), egui::Sense::hover());
                        dot(ui, p, r.center(), &s.state);
                        ui.label(egui::RichText::new(format!("{}  ·  {} {}", state_words(&s.state), s.software, s.version)).color(p.muted));
                    });
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, p, "Folder", false).on_hover_text("Open the server's folder").clicked() {
                        let _ = std::process::Command::new("xdg-open").arg(&s.path).spawn().map(|mut c| std::thread::spawn(move || c.wait()));
                    }
                    match s.state.as_str() {
                        "stopped" => {
                            if button(ui, p, "Start", true).clicked() {
                                m.start(&s.id);
                            }
                        }
                        "stopping" => {
                            if button(ui, p, "Force stop", false).on_hover_text("Ends the server at once, without saving").clicked() {
                                m.kill(&s.id);
                            }
                        }
                        state => {
                            if button(ui, p, "Stop", false).clicked() {
                                m.stop(&s.id);
                            }
                            if state == "running" && button(ui, p, "Restart", false).clicked() {
                                m.restart(&s.id);
                            }
                        }
                    }
                });
            });
            if let Some(code) = m.crashed.get(&s.id).filter(|_| s.state == "stopped") {
                ui.colored_label(p.bad, format!("The server stopped unexpectedly (exit code {code}). The last lines of the console usually say why."));
            }
        });
        egui::Panel::bottom("command").frame(egui::Frame::new().inner_margin(Margin::same(12))).show(ui, |ui| self.command_line(ui, p, m, s));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.surface).inner_margin(Margin::symmetric(12, 6))).show(ui, |ui| self.console(ui, p, m, s));
    }

    fn command_line(&mut self, ui: &mut egui::Ui, p: &Palette, m: &mut Model, s: &Server) {
        let running = s.state == "running" || s.state == "starting";
        let history = self.history.entry(s.id.clone()).or_default();
        let text = self.command.entry(s.id.clone()).or_default();
        ui.horizontal(|ui| {
            ui.add_enabled_ui(running, |ui| {
                let id = egui::Id::unique(("command", &s.id));
                // up and down walk back through what was sent; taken before the field can use them
                if ui.memory(|mem| mem.has_focus(id)) && !history.is_empty() {
                    let up = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));
                    let down = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
                    if up {
                        self.at = Some(self.at.map_or(0, |a| (a + 1).min(history.len() - 1)));
                    } else if down {
                        self.at = self.at.and_then(|a| a.checked_sub(1));
                    }
                    if up || down {
                        *text = self.at.and_then(|a| history.get(a).cloned()).unwrap_or_default();
                        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
                            let end = egui::text::CCursor::new(text.chars().count());
                            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
                            state.store(ui.ctx(), id);
                        }
                    }
                }
                let hint = if running { "Type a command, like list or say hello" } else { "Start the server to type commands" };
                let field = ui.add(egui::TextEdit::singleline(text).id(id).hint_text(hint).font(egui::TextStyle::Monospace).desired_width(ui.available_width() - 80.0).margin(Margin::symmetric(10, 8)));
                let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (button(ui, p, "Send", true).clicked() || entered)
                    && let Some(sent) = m.command(&s.id, text)
                {
                    history.retain(|h| *h != sent);
                    history.insert(0, sent);
                    history.truncate(50);
                    self.at = None;
                    text.clear();
                }
                if entered {
                    field.request_focus();
                }
            });
        });
    }

    fn console(&mut self, ui: &mut egui::Ui, p: &Palette, m: &Model, s: &Server) {
        let Some(console) = m.consoles.get(&s.id) else { return };
        let made = (s.id.clone(), console.rev, p.dark);
        if self.made != made {
            if self.made.0 != made.0 {
                self.selection = None;
            }
            self.made = made;
            (self.text, self.job) = (String::new(), LayoutJob::default());
            for (i, line) in console.lines.iter().enumerate() {
                let colour = match line.level.as_str() {
                    "warning" => p.warn,
                    "error" | "fatal" => p.bad,
                    "launcher" => p.accent,
                    "debug" => p.muted,
                    _ => p.fg,
                };
                let piece = if i == 0 { line.text.clone() } else { format!("\n{}", line.text) };
                self.job.append(&piece, 0.0, egui::TextFormat { font_id: FontId::monospace(12.0), color: colour, ..Default::default() });
                self.text.push_str(&piece);
            }
        }
        if console.lines.is_empty() {
            ui.label(egui::RichText::new("Nothing yet. Press Start, and the server's output appears here.").color(p.muted));
            return;
        }
        // one scroll position per server, staying at the bottom unless scrolled up
        egui::ScrollArea::vertical().id_salt(&s.id).auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            let job = &self.job;
            let mut layouter = |ui: &egui::Ui, _: &dyn egui::TextBuffer, wrap: f32| {
                let mut job = job.clone();
                job.wrap.max_width = wrap;
                ui.fonts_mut(|f| f.layout_job(job))
            };
            // a text field that cannot be typed in: selecting across lines and Ctrl+C come with it
            let mut shown = self.text.as_str();
            let out = egui::TextEdit::multiline(&mut shown).frame(egui::Frame::NONE).desired_width(f32::INFINITY).desired_rows(1).layouter(&mut layouter).show(ui);
            // egui moves the cursor on a right-click, which would leave the menu nothing to copy
            let right = ui.input(|i| i.pointer.secondary_down() || i.pointer.secondary_released());
            if right && out.response.contains_pointer() {
                let mut state = out.state.clone();
                state.cursor.set_char_range(self.selection);
                state.store(ui.ctx(), out.response.id);
            } else if !out.response.context_menu_opened() {
                self.selection = out.cursor_range.filter(|c| !c.is_empty());
            }
            let selected = self.selection.map(|c| c.slice_str(&self.text).to_string());
            out.response.context_menu(|ui| {
                if ui.add_enabled(selected.is_some(), egui::Button::new("Copy")).clicked() {
                    ui.ctx().copy_text(selected.clone().unwrap_or_default());
                    ui.close();
                }
                if ui.button("Copy all").clicked() {
                    ui.ctx().copy_text(self.text.clone());
                    ui.close();
                }
            });
        });
    }

    fn dialog(&mut self, ctx: &egui::Context, p: &Palette, m: &mut Model) {
        let Some(dialog) = m.dialog.clone() else { return };
        let name = m.server().map(|s| s.name.clone()).unwrap_or_default();
        let shown = egui::Modal::new(egui::Id::unique("dialog")).show(ctx, |ui| {
            ui.set_width(420.0);
            let mut close = false;
            let title = |ui: &mut egui::Ui, text: &str| ui.label(egui::RichText::new(text).font(bold(17.0)));
            match &dialog {
                Dialog::Eula { id } => {
                    title(ui, "Minecraft's EULA");
                    ui.label("Every Minecraft server has to agree to Mojang's End User License Agreement before it runs the first time. Agreeing writes eula=true into this server's folder.");
                    ui.hyperlink_to("Read it at aka.ms/MinecraftEULA", "https://aka.ms/MinecraftEULA");
                    ui.horizontal(|ui| {
                        if button(ui, p, &format!("I agree, start {name}"), true).clicked() {
                            m.agree_to_eula(id);
                        }
                        close = button(ui, p, "Not now", false).clicked();
                    });
                }
                Dialog::Java { major, text, downloading, error, .. } => {
                    title(ui, &format!("{name} needs Java {major}"));
                    ui.label(text);
                    ui.label(egui::RichText::new("The download is Eclipse Temurin, a free build of Java. It goes in this app's own folder and changes nothing else on the computer.").color(p.muted));
                    if let Some(error) = error {
                        ui.colored_label(p.bad, error);
                    }
                    ui.horizontal(|ui| {
                        if *downloading {
                            ui.spinner();
                            ui.label("Downloading Java…");
                        } else {
                            if *major > 0 && button(ui, p, &format!("Download Java {major}"), true).clicked() {
                                m.download_java();
                            }
                            close = button(ui, p, "Not now", false).clicked();
                        }
                    });
                }
                Dialog::Error { title: heading, text } => {
                    title(ui, heading);
                    ui.label(text);
                    close = button(ui, p, "OK", true).clicked();
                }
            }
            close
        });
        let busy = matches!(dialog, Dialog::Java { downloading: true, .. });
        if shown.inner || (shown.should_close() && !busy) {
            m.dialog = None;
        }
    }
}

fn middle(ui: &mut egui::Ui, p: &Palette, title: &str, text: &str) {
    ui.add_space(ui.available_height() * 0.35);
    ui.vertical_centered(|ui| {
        ui.label(egui::RichText::new(title).font(bold(18.0)));
        ui.label(egui::RichText::new(text).color(p.muted));
    });
}
