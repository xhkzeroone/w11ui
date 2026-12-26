//! Theo dõi cài đặt hệ thống (KDE) khi app đang chạy: đổi window decoration, thứ tự nút,
//! màu nhấn, sáng/tối hay icon theme trong System Settings là app đổi theo ngay.
//!
//! Gọi [`poll`] mỗi khung hình; nó chỉ xem thời điểm sửa file, tối đa mỗi giây một lần.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

struct Watch {
    last_check: Option<Instant>,
    kwinrc: Option<SystemTime>,
    kdeglobals: Option<SystemTime>,
    icon_theme: String,
    started: bool,
}

static W: Mutex<Watch> = Mutex::new(Watch { last_check: None, kwinrc: None, kdeglobals: None, icon_theme: String::new(), started: false });

fn mtime(name: &str) -> Option<SystemTime> {
    let p: PathBuf = crate::xdg::config_home().join(name);
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

fn apply_theme(ctx: &egui::Context) {
    if let Some(dark) = crate::style::kde_is_dark() {
        ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    }
    crate::style::apply_accent(ctx, crate::style::kde_accent());
}

/// Kiểm tra cài đặt hệ thống đã đổi chưa và áp dụng. Rẻ: gọi mỗi khung hình được.
pub fn poll(ctx: &egui::Context) {
    let mut w = W.lock().unwrap();
    if w.last_check.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
        return;
    }
    w.last_check = Some(Instant::now());
    let (kw, kg) = (mtime("kwinrc"), mtime("kdeglobals"));
    if !w.started {
        w.started = true;
        w.kwinrc = kw;
        w.kdeglobals = kg;
        w.icon_theme = crate::xdg::icon_theme_name();
        drop(w);
        apply_theme(ctx);
        return;
    }
    let mut changed = false;
    if kw != w.kwinrc {
        w.kwinrc = kw;
        crate::chrome::reload_decoration();
        changed = true;
    }
    if kg != w.kdeglobals {
        w.kdeglobals = kg;
        let theme = crate::xdg::icon_theme_name();
        if theme != w.icon_theme {
            w.icon_theme = theme;
            crate::xdg::reload_icon_theme();
            // icon cũ đã nạp thành texture: bỏ để nạp lại theo theme mới
            ctx.forget_all_images();
        }
        apply_theme(ctx);
        changed = true;
    }
    if changed {
        ctx.request_repaint();
    }
}
