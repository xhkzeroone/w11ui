//! Thử `w11ui::filechooser` (qua portal): `cargo run --example filechooser [open|save|folder]`.
//! Mở hộp thoại ngay, in kết quả ra stdout rồi thoát. `W11UI_NO_PORTAL=1`: dùng hộp thoại trong app.

use w11ui::filechooser::{FileChooser, Outcome, Pending, WindowRef};
use w11ui::filedialog::Filter;

struct App {
    mode: String,
    pending: Option<Pending>,
    started: bool,
    window: Option<WindowRef>,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.window = WindowRef::from_frame(frame);
        egui::CentralPanel::default().show(ui, |ui| {
            ui.label(format!("filechooser: {}", self.mode));
        });
        if !self.started && ctx.input(|i| i.time) > 0.3 {
            self.started = true;
            let fc = match self.mode.as_str() {
                "save" => FileChooser::save().title("Save As").path(&w11ui::xdg::home_dir().join("untitled.txt")).filters(vec![
                    Filter::globs("Text documents", &["*.txt"]),
                    Filter::globs("All files", &["*"]),
                ]),
                "folder" => FileChooser::folder().title("Select folder"),
                _ => FileChooser::open().title("Open").multiple(true).filters(vec![
                    Filter::globs("Text documents", &["*.txt", "*.md"]),
                    Filter::mimes("Images", &["image/*"]),
                    Filter::globs("All files", &["*"]),
                ]),
            };
            self.pending = Some(fc.spawn(&ctx, self.window));
        }
        if let Some(p) = &mut self.pending {
            if let Some(out) = p.poll(&ctx) {
                match out {
                    Outcome::Accepted(s) => println!("accepted {:?} filter {:?}", s.paths, s.filter),
                    Outcome::Cancelled => println!("cancelled"),
                }
                self.pending = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if !self.started {
            ctx.request_repaint();
        }
    }
}

fn main() -> eframe::Result {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "open".into());
    w11ui::i18n::set(&w11ui::i18n::detect(&["en", "vi"]));
    let opts = w11ui::chrome::native_options("File chooser demo", "w11ui-filechooser-demo", [520.0, 360.0]);
    eframe::run_native(
        "w11ui-filechooser-demo",
        opts,
        Box::new(move |cc| {
            w11ui::style::install(&cc.egui_ctx, &w11ui::style::Options::default());
            Ok(Box::new(App { mode, pending: None, started: false, window: None }))
        }),
    )
}
