//! Small time-based animations, driven by the window clock (`Event::Tick`, every 16 ms).
//! The toolkit has no animation system yet, so the app computes a 0..1 value per effect and the views use it.

use std::mem::Discriminant;
use std::time::{Duration, Instant};

use crate::app::{Dialog, Screen};

const DIALOG: Duration = Duration::from_millis(200);
const SCREEN: Duration = Duration::from_millis(180);

#[derive(Debug)]
pub struct Anim {
    dialog: Option<Discriminant<Dialog>>,
    dialog_since: Instant,
    screen: String,
    screen_since: Instant,
    /// the progress bar's displayed fraction, easing toward the real one
    pub shown_progress: f32,
}

pub fn ease_out(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    1.0 - (1.0 - k).powi(3)
}

/// `TURBOMC_ANIM_FREEZE_MS=80` pins every animation at 80 ms in, so screenshots can show a frame mid-way (for testing).
fn elapsed(since: Instant) -> Duration {
    static FREEZE: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    match FREEZE.get_or_init(|| std::env::var("TURBOMC_ANIM_FREEZE_MS").ok().and_then(|v| v.parse().ok())) {
        Some(ms) => Duration::from_millis(*ms),
        None => since.elapsed(),
    }
}

fn frac(since: Instant, length: Duration) -> f32 {
    (elapsed(since).as_secs_f32() / length.as_secs_f32()).clamp(0.0, 1.0)
}

impl Anim {
    pub fn new() -> Self {
        Anim { dialog: None, dialog_since: Instant::now(), screen: String::new(), screen_since: Instant::now(), shown_progress: 0.0 }
    }

    /// Looks at what is on screen and restarts the effects that changed. Returns whether anything is still moving.
    pub fn step(&mut self, dialog: Option<&Dialog>, screen: &Screen, progress: Option<f32>, toast_age: Option<Duration>) -> bool {
        let d = dialog.map(std::mem::discriminant);
        if d != self.dialog {
            self.dialog = d;
            self.dialog_since = Instant::now();
        }
        let key = format!("{screen:?}");
        if key != self.screen {
            // the very first screen does not fade in
            if !self.screen.is_empty() {
                self.screen_since = Instant::now();
            }
            self.screen = key;
        }
        let mut moving = (dialog.is_some() && self.dialog_k() < 1.0) || self.screen_k() < 1.0;
        let target = progress.unwrap_or(0.0).clamp(0.0, 1.0);
        if (self.shown_progress - target).abs() > 0.002 {
            // a task that starts over (or ends) jumps; otherwise ease toward the real value
            self.shown_progress = if target < self.shown_progress { target } else { self.shown_progress + (target - self.shown_progress) * 0.2 };
            moving = true;
        } else {
            self.shown_progress = target;
        }
        if let Some(age) = toast_age {
            if age < Duration::from_millis(250) || age > Duration::from_millis(4750) {
                moving = true;
            }
        }
        moving
    }

    /// 0 -> 1 as the current dialog opens.
    pub fn dialog_k(&self) -> f32 {
        ease_out(frac(self.dialog_since, DIALOG))
    }

    /// 0 -> 1 after the screen or page changed (1 when nothing changed lately).
    pub fn screen_k(&self) -> f32 {
        ease_out(frac(self.screen_since, SCREEN))
    }
}

/// A toast's position: 0 hidden, 1 shown; slides in over 250 ms and out over its last 250 ms of 5 s.
pub fn toast_k(age: Duration) -> f32 {
    let a = age.as_secs_f32();
    ease_out((a / 0.25).min((5.0 - a) / 0.25))
}
