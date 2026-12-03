//! Wires the toolkit's [`Animator`] to this app's state: what is hovered, which dialog is open, which page is showing,
//! the toast and the progress bar. Called once per window tick (16 ms); views only read values back with `App::amount`.

use std::time::{Duration, Instant};

use turboui_core::{Animator, Easing};

use crate::app::App;

/// Everything animation-related that the app keeps between frames.
pub struct Motion {
    pub animator: Animator,
    started: Instant,
    /// With `TURBOMC_ANIM_STEP=1` each tick is exactly 16 ms of animation time, so screenshots are repeatable.
    stepped: Option<u32>,
    prev_hover: Option<String>,
    screen_key: String,
    kind_key: String,
}

impl Motion {
    pub fn new() -> Self {
        let stepped = std::env::var("TURBOMC_ANIM_STEP").ok().map(|_| 0);
        Motion { animator: Animator::new(), started: Instant::now(), stepped, prev_hover: None, screen_key: String::new(), kind_key: String::new() }
    }

    fn now(&mut self) -> f32 {
        match &mut self.stepped {
            Some(n) => {
                *n += 1;
                *n as f32 * 0.016
            }
            None => self.started.elapsed().as_secs_f32(),
        }
    }
}

impl App {
    /// A named animated value (0 when it never started). Views use this for hover, dialog and page amounts.
    pub fn amount(&self, key: &str, default: f32) -> f32 {
        self.motion.animator.get(key, default)
    }

    /// Hover amount of the clickable element `id`, 0 to 1.
    pub fn hover_amount(&self, id: &str) -> f32 {
        self.motion.animator.get(&format!("hv:{id}"), 0.0)
    }

    /// Moves every animation to the current time. Returns whether anything is still moving (so the screen needs redrawing).
    pub fn step_animations(&mut self) -> bool {
        let now = self.motion.now();
        self.motion.animator.advance(now);

        // hover: the element under the pointer eases in, the one it left eases out
        let hovered = self.hovered.clone();
        if self.motion.prev_hover != hovered {
            if let Some(prev) = self.motion.prev_hover.take() {
                self.motion.animator.animate(&format!("hv:{prev}"), 0.0, 0.0, 0.18, Easing::OutCubic);
            }
            self.motion.prev_hover = hovered.clone();
        }
        if let Some(h) = &hovered {
            self.motion.animator.animate(&format!("hv:{h}"), 0.0, 1.0, 0.12, Easing::OutCubic);
        }

        // dialogs pop open with a little overshoot and fade quickly on the way out (the last one stays drawn while it fades)
        if self.dialog.is_some() {
            self.last_dialog = self.dialog.clone();
        }
        let open = self.dialog.is_some();
        let k = self.motion.animator.animate("dlg", 0.0, if open { 1.0 } else { 0.0 }, if open { 0.34 } else { 0.14 }, if open { Easing::OutBack } else { Easing::OutCubic });
        if !open && k <= 0.001 {
            self.last_dialog = None;
        }

        // list <-> server: the whole window fades in; a page change inside a server only fades the page
        let kind = match &self.screen {
            crate::app::Screen::List => "list".to_string(),
            crate::app::Screen::Server(id, _) => format!("server:{id}"),
        };
        if kind != self.motion.kind_key {
            let first = self.motion.kind_key.is_empty();
            self.motion.kind_key = kind;
            self.motion.animator.set("screen", if first { 1.0 } else { 0.0 });
        }
        self.motion.animator.animate("screen", 0.0, 1.0, 0.28, Easing::OutCubic);
        let key = format!("{:?}", self.screen);
        if key != self.motion.screen_key {
            let first = self.motion.screen_key.is_empty();
            self.motion.screen_key = key;
            self.motion.animator.set("page", if first { 1.0 } else { 0.0 });
        }
        self.motion.animator.animate("page", 0.0, 1.0, 0.26, Easing::OutCubic);

        // the toast slides in, and out for its last quarter-second
        let toast_age = self.toast.as_ref().map(|(_, since)| since.elapsed());
        let want = toast_age.map_or(0.0, |a| if a < Duration::from_millis(4750) { 1.0 } else { 0.0 });
        self.motion.animator.animate("toast", 0.0, want, if want > 0.0 { 0.28 } else { 0.25 }, Easing::OutCubic);

        // the progress bar glides instead of jumping
        let progress = self.task.as_ref().map(|t| t.progress as f32).unwrap_or(0.0).clamp(0.0, 1.0);
        self.motion.animator.animate("progress", progress, progress, 0.3, Easing::OutCubic);

        self.motion.animator.forget_resting(0.0);
        self.motion.animator.active()
    }
}
