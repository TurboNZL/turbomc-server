//! TurboMC Server's window, natively: a try-out beside the Electron one, talking to the same core.

mod client;
mod model;
mod ui;

use eframe::egui;
use model::{Model, Phase};

struct Window {
    client: client::Client,
    model: Model,
    view: ui::View,
}

fn connect(ctx: &egui::Context) -> client::Client {
    let ctx = ctx.clone();
    client::connect(move || ctx.request_repaint())
}

impl Window {
    /// Takes in what the core said, and sends what the model has to say.
    fn exchange(&mut self) {
        while let Ok(message) = self.client.from.try_recv() {
            match message {
                client::FromCore::Phase(p) => self.model.set_phase(p),
                client::FromCore::Line(l) => self.model.receive(&l),
            }
        }
        for line in self.model.out.drain(..) {
            self.client.send(line);
        }
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.exchange();
        let mut retry = false;
        self.view.draw(ui, &mut self.model, &mut retry);
        if retry {
            self.model.set_phase(Phase::Connecting);
            self.client = connect(ui.ctx());
        }
        self.exchange();
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_title("TurboMC Server (native)").with_app_id("turbomc-window").with_inner_size([1000.0, 680.0]).with_min_inner_size([720.0, 420.0]), centered: true, ..Default::default() };
    eframe::run_native(
        "turbomc-window",
        options,
        Box::new(|cc| {
            ui::fonts(&cc.egui_ctx);
            Ok(Box::new(Window { client: connect(&cc.egui_ctx), model: Model::default(), view: ui::View::default() }))
        }),
    )
}
