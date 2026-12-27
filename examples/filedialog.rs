//! Thử `w11ui::filedialog` trong một app egui: `cargo run --example filedialog [open|save|folder]`.
//! `FILEDIALOG_SHOT=tệp.png`: chụp cửa sổ hộp thoại sau 1,5 s rồi huỷ (để thử tự động).

use w11ui::filedialog::{FileDialog, Filter, Mode, Outcome};

struct App {
    dlg: Option<FileDialog>,
    last: String,
    shot: Option<String>,
    shot_sent: bool,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Open…").clicked() {
                    self.dlg = Some(FileDialog::new(Mode::Open).multiple(true).filters(vec![
                        Filter::globs("Text documents", &["*.txt", "*.md"]),
                        Filter::mimes("Images", &["image/*"]),
                        Filter::globs("All files", &["*"]),
                    ]));
                }
                if ui.button("Save As…").clicked() {
                    self.dlg = Some(FileDialog::new(Mode::Save).file_name("untitled.txt").filters(vec![Filter::globs("Text documents", &["*.txt"])]));
                }
                if ui.button("Select folder…").clicked() {
                    self.dlg = Some(FileDialog::new(Mode::Folder));
                }
            });
            ui.label(&self.last);
        });
        if let Some(d) = &mut self.dlg {
            if let (Some(path), false) = (&self.shot, self.shot_sent) {
                if ctx.input(|i| i.time) > 1.5 {
                    self.shot_sent = true;
                    let path = path.clone();
                    let c = ctx.clone();
                    ctx.send_viewport_cmd_to(
                        d.viewport(),
                        egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                            let [w, h] = img.resolution();
                            let px: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                            let _ = image::RgbaImage::from_raw(w as u32, h as u32, px).map(|b| b.save(&path));
                            eprintln!("saved {path}");
                            c.send_viewport_cmd(egui::ViewportCommand::Close);
                        })),
                    );
                }
                ctx.request_repaint();
            }
            if let Some(out) = d.show(&ctx) {
                self.last = match out {
                    Outcome::Accepted(s) => format!("{:?}", s.paths),
                    Outcome::Cancelled => "Cancelled".into(),
                };
                println!("{}", self.last);
                self.dlg = None;
            }
        }
    }
}

fn main() -> eframe::Result {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "open".into());
    w11ui::i18n::set(&w11ui::i18n::detect(&["en", "vi"]));
    let opts = w11ui::chrome::native_options("File dialog demo", "w11ui-filedialog-demo", [520.0, 360.0]);
    eframe::run_native(
        "w11ui-filedialog-demo",
        opts,
        Box::new(move |cc| {
            w11ui::style::install(&cc.egui_ctx, &w11ui::style::Options::default());
            let dlg = match mode.as_str() {
                "save" => FileDialog::new(Mode::Save).file_name("untitled.txt"),
                "folder" => FileDialog::new(Mode::Folder),
                _ => FileDialog::new(Mode::Open),
            };
            Ok(Box::new(App { dlg: Some(dlg), last: String::new(), shot: std::env::var("FILEDIALOG_SHOT").ok(), shot_sent: false }))
        }),
    )
}
