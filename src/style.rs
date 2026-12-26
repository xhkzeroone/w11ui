//! Style kiểu Windows 11 cho egui: bo góc, khoảng cách, font hệ thống,
//! màu nhấn (accent) lấy từ theme KDE nếu có.

use std::fs;

use egui::{vec2, Color32, CornerRadius, FontId, Stroke, Visuals};

/// Màu nhấn mặc định kiểu Windows 11.
pub const WIN_BLUE_LIGHT: Color32 = Color32::from_rgb(0x00, 0x5F, 0xB8);
pub const WIN_BLUE_DARK: Color32 = Color32::from_rgb(0x4C, 0xC2, 0xFF);

#[derive(Clone, Debug)]
pub struct Options {
    /// `None` = lấy theo KDE (kdeglobals), không có thì dùng xanh Windows 11.
    pub accent: Option<Color32>,
    /// Dùng font sans/mono của hệ thống (qua fontconfig).
    pub system_fonts: bool,
    pub body_size: f32,
}

impl Default for Options {
    fn default() -> Self {
        Options { accent: None, system_fonts: true, body_size: 13.5 }
    }
}

/// Áp dụng font + style. Gọi một lần trong hàm tạo app.
pub fn install(ctx: &egui::Context, opts: &Options) {
    // icon theme (SVG/PNG từ file://) cần bộ nạp ảnh; ảnh lớn được thu nhỏ trước khi lên GPU
    egui_extras::install_image_loaders(ctx);
    crate::imgload::install(ctx);
    // quét icon theme + MIME ở nền; xong thì vẽ lại để icon theme hiện ra ngay
    let c = ctx.clone();
    std::thread::spawn(move || {
        crate::xdg::warm_up_icons_now();
        c.request_repaint();
    });
    if opts.system_fonts {
        install_system_fonts(ctx);
    } else {
        let mut fonts = egui::FontDefinitions::default();
        add_bold_fallback(&mut fonts);
        ctx.set_fonts(fonts);
    }
    let accent = opts.accent.or_else(kde_accent);
    let body = opts.body_size;
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(6.0, 4.0);
        s.spacing.button_padding = vec2(10.0, 5.0);
        s.spacing.menu_margin = egui::Margin::same(6);
        s.spacing.interact_size.y = 26.0;
        let r = CornerRadius::same(5);
        let w = &mut s.visuals.widgets;
        for wv in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            wv.corner_radius = r;
        }
        s.visuals.window_corner_radius = CornerRadius::same(8);
        s.visuals.menu_corner_radius = CornerRadius::same(8);
        set_accent(&mut s.visuals, accent);
        use egui::TextStyle::*;
        s.text_styles.insert(Body, FontId::proportional(body));
        s.text_styles.insert(Button, FontId::proportional(body));
        s.text_styles.insert(Small, FontId::proportional(body - 2.0));
        s.text_styles.insert(Heading, FontId::proportional(body + 6.5));
        s.text_styles.insert(Monospace, FontId::monospace(body - 1.0));
    });
}

fn set_accent(v: &mut Visuals, accent: Option<Color32>) {
    let dark = v.dark_mode;
    let a = accent.unwrap_or(if dark { WIN_BLUE_DARK } else { WIN_BLUE_LIGHT });
    v.selection.bg_fill = a.gamma_multiply(if dark { 0.32 } else { 0.22 });
    v.selection.stroke = Stroke::new(1.0, a);
    v.hyperlink_color = a;
}

/// Đổi màu nhấn khi app đang chạy (vd. người dùng đổi Accent color trong KDE).
pub fn apply_accent(ctx: &egui::Context, accent: Option<Color32>) {
    ctx.all_styles_mut(|s| set_accent(&mut s.visuals, accent));
}

/// Nền cửa sổ của bảng màu KDE là tối hay sáng (`None` nếu không đọc được).
pub fn kde_is_dark() -> Option<bool> {
    let txt = fs::read_to_string(dirs_config()?.join("kdeglobals")).ok()?;
    let mut section = "";
    for line in txt.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            section = line;
            continue;
        }
        if section == "[Colors:Window]" {
            if let Some(c) = line.strip_prefix("BackgroundNormal=").and_then(parse_rgb) {
                let l = 0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32;
                return Some(l < 128.0);
            }
        }
    }
    None
}

/// Màu nhấn hiện tại (từ style đã cài).
pub fn accent(v: &Visuals) -> Color32 {
    v.selection.stroke.color
}

/// Nền thanh tiêu đề / thanh tab: tối hơn nền panel một chút, giống Windows 11 (Mica).
pub fn title_fill(v: &Visuals) -> Color32 {
    let p = v.panel_fill;
    if v.dark_mode {
        Color32::from_rgb((p.r() as f32 * 0.72) as u8, (p.g() as f32 * 0.72) as u8, (p.b() as f32 * 0.72) as u8)
    } else {
        Color32::from_rgb(p.r().saturating_sub(18), p.g().saturating_sub(16), p.b().saturating_sub(12))
    }
}

/// Đọc màu nhấn của KDE Plasma từ `~/.config/kdeglobals`.
pub fn kde_accent() -> Option<Color32> {
    let path = dirs_config()?.join("kdeglobals");
    let txt = fs::read_to_string(path).ok()?;
    let mut section = "";
    let (mut accent, mut selection) = (None, None);
    for line in txt.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            section = line;
            continue;
        }
        if let Some(v) = line.strip_prefix("AccentColor=") {
            if section == "[General]" {
                accent = parse_rgb(v);
            }
        }
        if let Some(v) = line.strip_prefix("BackgroundNormal=") {
            if section == "[Colors:Selection]" {
                selection = parse_rgb(v);
            }
        }
    }
    accent.or(selection)
}

fn dirs_config() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(Into::into)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
}

fn parse_rgb(v: &str) -> Option<Color32> {
    let p: Vec<u8> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (p.len() >= 3).then(|| Color32::from_rgb(p[0], p[1], p[2]))
}

fn install_system_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let find = |pat: &str| {
        std::process::Command::new("fc-match")
            .args(["-f", "%{file}", pat])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .filter(|s| !s.is_empty())
    };
    for (name, pat, fam) in [
        ("sys-sans", "sans-serif", egui::FontFamily::Proportional),
        ("sys-mono", "monospace", egui::FontFamily::Monospace),
        ("sys-sans-bold", "sans-serif:bold", bold()),
    ] {
        if let Some(bytes) = find(pat).and_then(|p| fs::read(p).ok()) {
            fonts.font_data.insert(name.into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
            fonts.families.entry(fam).or_default().insert(0, name.into());
        }
    }
    add_bold_fallback(&mut fonts);
    ctx.set_fonts(fonts);
}

/// Họ font đậm (`FontFamily::Name("bold")`), luôn có sau [`install`]: font sans đậm của hệ thống,
/// rơi về font thường nếu không tìm thấy.
pub fn bold() -> egui::FontFamily {
    egui::FontFamily::Name("bold".into())
}

fn add_bold_fallback(fonts: &mut egui::FontDefinitions) {
    let prop = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    let fam = fonts.families.entry(bold()).or_default();
    for f in prop {
        if !fam.contains(&f) {
            fam.push(f);
        }
    }
}
