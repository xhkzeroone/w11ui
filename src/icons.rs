//! Bộ icon vector tự vẽ — không phụ thuộc font emoji hay icon theme của hệ thống.
//! Icon file kiểu Windows 11 (folder vàng, trang giấy gấp góc + nhãn màu theo loại)
//! và icon nét (line icon) cho toolbar, sidebar, menu.

use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2};

/// Loại tệp, dùng để chọn icon và màu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileKind {
    Folder,
    Image,
    Video,
    Audio,
    Text,
    Code,
    Archive,
    Pdf,
    Document,
    Executable,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Icon {
    Back,
    Forward,
    Up,
    Down,
    Refresh,
    Plus,
    Close,
    Cut,
    Copy,
    Paste,
    Rename,
    Delete,
    Sort,
    ViewIcons,
    ViewDetails,
    ViewTree,
    More,
    PreviewPane,
    Home,
    Desktop,
    Documents,
    Downloads,
    Pictures,
    Music,
    Videos,
    Pc,
    /// Mạng: màn hình có dây mạng bên dưới (nhánh Network ở sidebar)
    Network,
    Drive,
    Trash,
    Search,
    Terminal,
    NewFolder,
    /// A folder (e.g. "Open containing folder").
    Folder,
    /// A gear: settings.
    Settings,
    /// A pane split side by side, the new half on the right.
    SplitRight,
    /// A pane split one above the other, the new half below.
    SplitDown,
    ChevronLeft,
    ChevronRight,
    ChevronDown,
    Open,
    Info,
    Eye,
    Minimize,
    Maximize,
    Restore,
    /// Đinh ghim (mục được ghim ở sidebar)
    Pin,
    /// Dấu tích (mục đang chọn trong menu)
    Check,
    /// Lưới 4 ô (Mở bằng ứng dụng)
    Apps,
    /// Ba ô vuông lồng nhau, xếp chéo: xem tất cả tab.
    TabStack,
    /// Tab mới
    NewTab,
    /// Mắt xích (sao chép đường dẫn)
    Link,
    /// Xuất ra tệp khác (HTML, PDF): trang giấy, mũi tên đi ra bên phải.
    Export,
    /// Khung nét đứt, ô đặc bên trong (Chọn tất cả)
    SelectAll,
    /// Khung nét đứt rỗng (Bỏ chọn)
    SelectNone,
    /// Khung nét đứt, nửa đặc (Đảo vùng chọn)
    InvertSelection,
    /// Bàn phím (phím tắt)
    Keyboard,
    /// Dấu hỏi trong vòng tròn (giới thiệu, trợ giúp)
    Help,
    /// Hộp nén, mũi tên đi ra (giải nén)
    Extract,
    /// Đồng hồ (ngày sửa đổi)
    Clock,
    /// Nhãn (loại tệp)
    Tag,
    /// Ba cột tăng dần (kích thước)
    Size,
    /// Màn hình có hai dòng chữ ở đáy (phụ đề)
    Subtitles,
    /// Đồng hồ đo có kim (tốc độ phát)
    Speed,
    /// Máy ảnh (chụp ảnh khung hình, chụp màn hình)
    Camera,
    /// Loa có sóng âm (âm thanh, rãnh âm thanh, âm lượng)
    Speaker,
}

/// Ánh xạ toạ độ chuẩn hoá [0,1]² vào rect.
struct M(Rect);
impl M {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.0.min.x + x * self.0.width(), self.0.min.y + y * self.0.height())
    }
    fn r(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(self.p(x0, y0), self.p(x1, y1))
    }
    fn s(&self, v: f32) -> f32 {
        v * self.0.width().min(self.0.height())
    }
}

fn poly(p: &Painter, pts: Vec<Pos2>, fill: Color32, stroke: Stroke) {
    p.add(Shape::convex_polygon(pts, fill, stroke));
}

fn line(p: &Painter, pts: Vec<Pos2>, s: Stroke) {
    p.add(Shape::line(pts, s));
}

/// The outline of a gear with 8 teeth, centred in the icon.
fn gear(m: &M) -> Vec<Pos2> {
    let n = 8;
    let mut v = vec![];
    for i in 0..n {
        let a = i as f32 * std::f32::consts::TAU / n as f32;
        let h = std::f32::consts::TAU / n as f32;
        for (da, r) in [(-0.3, 0.34), (-0.17, 0.46), (0.17, 0.46), (0.3, 0.34)] {
            let t = a + da * h;
            v.push(m.p(0.5 + r * t.cos(), 0.5 + r * t.sin()));
        }
    }
    v.push(v[0]);
    v
}

fn arc(m: &M, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let n = 24;
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            m.p(cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

/// Phụ đề: khung màn hình (nét chính), hai dòng chữ ở đáy (`text`), dòng dưới ngắn hơn.
fn subtitles(p: &Painter, m: &M, s: Stroke, text: Stroke) {
    p.rect_stroke(m.r(0.06, 0.18, 0.94, 0.82), m.s(0.12), s, egui::StrokeKind::Middle);
    for (a, b) in [((0.24, 0.5), (0.5, 0.5)), ((0.62, 0.5), (0.76, 0.5)), ((0.24, 0.66), (0.38, 0.66)), ((0.5, 0.66), (0.76, 0.66))] {
        line(p, vec![m.p(a.0, a.1), m.p(b.0, b.1)], text);
    }
}

/// Tốc độ: cung ba phần tư của đồng hồ đo (nét chính), kim và trục (`needle`).
fn speed(p: &Painter, m: &M, s: Stroke, needle: Color32) {
    use std::f32::consts::PI;
    line(p, arc(m, 0.5, 0.58, 0.42, PI * 0.82, PI * 2.18), s);
    let a = PI * 1.72;
    line(p, vec![m.p(0.5, 0.58), m.p(0.5 + 0.3 * a.cos(), 0.58 + 0.3 * a.sin())], Stroke::new(s.width, needle));
    p.circle_filled(m.p(0.5, 0.58), m.s(0.08), needle);
}

/// Máy ảnh: thân có bướu (nét chính), ống kính (`lens`).
fn camera(p: &Painter, m: &M, s: Stroke, lens: Stroke) {
    let body = [(0.06, 0.3), (0.3, 0.3), (0.38, 0.16), (0.62, 0.16), (0.7, 0.3), (0.94, 0.3), (0.94, 0.84), (0.06, 0.84), (0.06, 0.3)];
    line(p, body.iter().map(|&(x, y)| m.p(x, y)).collect(), s);
    p.circle_stroke(m.p(0.5, 0.56), m.s(0.17), lens);
}

/// Loa: thân loa (nét chính), hai sóng âm (`waves`).
fn speaker(p: &Painter, m: &M, s: Stroke, waves: Stroke) {
    let body = [(0.1, 0.36), (0.3, 0.36), (0.54, 0.14), (0.54, 0.86), (0.3, 0.64), (0.1, 0.64), (0.1, 0.36)];
    line(p, body.iter().map(|&(x, y)| m.p(x, y)).collect(), s);
    for r in [0.2, 0.38] {
        line(p, arc(m, 0.54, 0.5, r, -0.8, 0.8), waves);
    }
}

/// Khung vuông nét đứt: 4 góc và 4 gạch giữa cạnh.
fn dashed_square(p: &Painter, m: &M, s: Stroke) {
    let (a, b, d) = (0.1, 0.9, 0.16);
    for (x, y, dx, dy) in [(a, a, 1.0, 1.0), (b, a, -1.0, 1.0), (a, b, 1.0, -1.0), (b, b, -1.0, -1.0)] {
        line(p, vec![m.p(x + dx * d, y), m.p(x, y), m.p(x, y + dy * d)], s);
    }
    for (x0, y0, x1, y1) in [(0.4, a, 0.6, a), (0.4, b, 0.6, b), (a, 0.4, a, 0.6), (b, 0.4, b, 0.6)] {
        line(p, vec![m.p(x0, y0), m.p(x1, y1)], s);
    }
}

/// Hộp nén có khoá kéo, mũi tên đi xuống bên phải: (hộp, khoá kéo, mũi tên).
fn extract_shape(m: &M) -> [Vec<Pos2>; 3] {
    [
        vec![m.p(0.56, 0.9), m.p(0.1, 0.9), m.p(0.1, 0.1), m.p(0.66, 0.1), m.p(0.66, 0.42)],
        vec![m.p(0.38, 0.1), m.p(0.38, 0.22), m.p(0.32, 0.28), m.p(0.38, 0.34), m.p(0.32, 0.4), m.p(0.38, 0.46), m.p(0.38, 0.56)],
        vec![m.p(0.8, 0.52), m.p(0.8, 0.9), m.p(0.68, 0.78), m.p(0.8, 0.9), m.p(0.92, 0.78)],
    ]
}

fn clock(p: &Painter, m: &M, s: Stroke, hands: Stroke) {
    p.circle_stroke(m.p(0.5, 0.5), m.s(0.42), s);
    line(p, vec![m.p(0.5, 0.24), m.p(0.5, 0.5), m.p(0.68, 0.62)], hands);
}

/// Nhãn treo: thân ngũ giác nghiêng, lỗ xỏ dây.
fn tag(p: &Painter, m: &M, s: Stroke, hole: Color32) {
    line(p, vec![m.p(0.1, 0.1), m.p(0.48, 0.1), m.p(0.9, 0.52), m.p(0.52, 0.9), m.p(0.1, 0.48), m.p(0.1, 0.1)], s);
    p.circle_filled(m.p(0.3, 0.3), m.s(0.07), hole);
}

fn size_bars(p: &Painter, m: &M, s: Stroke, top: Stroke) {
    line(p, vec![m.p(0.22, 0.88), m.p(0.22, 0.62)], s);
    line(p, vec![m.p(0.5, 0.88), m.p(0.5, 0.4)], s);
    line(p, vec![m.p(0.78, 0.88), m.p(0.78, 0.14)], top);
}

/// Bàn phím: khung, hai hàng phím (màu `keys`), phím cách.
fn keyboard(p: &Painter, m: &M, s: Stroke, keys: Color32) {
    p.rect_stroke(m.r(0.06, 0.24, 0.94, 0.78), m.s(0.08), s, egui::StrokeKind::Middle);
    for y in [0.4, 0.52] {
        for x in [0.22, 0.36, 0.5, 0.64, 0.78] {
            p.circle_filled(m.p(x, y), m.s(0.04), keys);
        }
    }
    line(p, vec![m.p(0.3, 0.65), m.p(0.7, 0.65)], s);
}

/// Dấu hỏi trong vòng tròn: vòng nét `s`, dấu hỏi nét `mark`.
fn help(p: &Painter, m: &M, s: Stroke, mark: Stroke) {
    p.circle_stroke(m.p(0.5, 0.5), m.s(0.42), s);
    use std::f32::consts::PI;
    let mut q = arc(m, 0.5, 0.38, 0.14, PI, 2.4 * PI);
    q.push(m.p(0.5, 0.6));
    line(p, q, mark);
    p.circle_filled(m.p(0.5, 0.74), m.s(0.05), mark.color);
}

/// Làm mới: vòng tròn hở ở góc trên phải, chạy theo chiều kim đồng hồ, đầu mũi tên ở đỉnh chỉ
/// sang phải vào chỗ hở (như Fluent). Trả về (thân, đầu).
/// Export: trang giấy mở bên phải ([0]) và mũi tên đi ra ([1] thân, [2] đầu).
fn export_shape(m: &M) -> [Vec<egui::Pos2>; 3] {
    [
        vec![m.p(0.62, 0.34), m.p(0.62, 0.06), m.p(0.16, 0.06), m.p(0.16, 0.94), m.p(0.62, 0.94), m.p(0.62, 0.78)],
        vec![m.p(0.38, 0.56), m.p(0.92, 0.56)],
        vec![m.p(0.76, 0.40), m.p(0.92, 0.56), m.p(0.76, 0.72)],
    ]
}

fn refresh_shape(m: &M) -> (Vec<Pos2>, Vec<Pos2>) {
    use std::f32::consts::PI;
    let (cx, cy, r) = (0.5, 0.54, 0.36);
    let body = arc(m, cx, cy, r, -PI / 2.0 + 1.0, 1.5 * PI);
    // the head sits on the end of the arc (the top), pointing along it
    let tip = (cx + 0.05, cy - r);
    let head = vec![m.p(tip.0 - 0.13, tip.1 - 0.13), m.p(tip.0, tip.1), m.p(tip.0 - 0.13, tip.1 + 0.13)];
    (body, head)
}

/// Con mắt (như wmarkdown): hai mí hình hạnh nhân, tròng và con ngươi. Trả về (mí trên, mí dưới).
fn eye_lids(m: &M) -> (Vec<Pos2>, Vec<Pos2>) {
    let lid = |up: bool| -> Vec<Pos2> {
        (0..=16)
            .map(|i| {
                let t = i as f32 / 16.0;
                let h = 0.30 * (std::f32::consts::PI * t).sin();
                m.p(0.06 + 0.88 * t, if up { 0.5 - h } else { 0.5 + h })
            })
            .collect()
    };
    (lid(true), lid(false))
}

// ---------------------------------------------------------------------------------------------
// Icon nét cho giao diện

pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let m = M(rect);
    let w = (rect.width() / 12.0).clamp(1.2, 2.2);
    let s = Stroke::new(w, color);
    match icon {
        Icon::Back | Icon::Forward => {
            let (a, b) = if icon == Icon::Back { (0.85, 0.15) } else { (0.15, 0.85) };
            let h = if icon == Icon::Back { 0.45 } else { 0.55 };
            line(p, vec![m.p(a, 0.5), m.p(b, 0.5)], s);
            line(p, vec![m.p(h, 0.2), m.p(b, 0.5), m.p(h, 0.8)], s);
        }
        Icon::Up => {
            line(p, vec![m.p(0.5, 0.85), m.p(0.5, 0.15)], s);
            line(p, vec![m.p(0.2, 0.45), m.p(0.5, 0.15), m.p(0.8, 0.45)], s);
        }
        Icon::Down => {
            line(p, vec![m.p(0.5, 0.15), m.p(0.5, 0.85)], s);
            line(p, vec![m.p(0.2, 0.55), m.p(0.5, 0.85), m.p(0.8, 0.55)], s);
        }
        Icon::Refresh => {
            let (body, head) = refresh_shape(&m);
            line(p, body, s);
            line(p, head, s);
        }
        Icon::Plus => {
            line(p, vec![m.p(0.5, 0.15), m.p(0.5, 0.85)], s);
            line(p, vec![m.p(0.15, 0.5), m.p(0.85, 0.5)], s);
        }
        Icon::Close => {
            line(p, vec![m.p(0.22, 0.22), m.p(0.78, 0.78)], s);
            line(p, vec![m.p(0.78, 0.22), m.p(0.22, 0.78)], s);
        }
        Icon::Cut => {
            p.circle_stroke(m.p(0.3, 0.75), m.s(0.14), s);
            p.circle_stroke(m.p(0.7, 0.75), m.s(0.14), s);
            line(p, vec![m.p(0.38, 0.64), m.p(0.75, 0.1)], s);
            line(p, vec![m.p(0.62, 0.64), m.p(0.25, 0.1)], s);
        }
        Icon::Copy => {
            p.rect_stroke(m.r(0.32, 0.1, 0.88, 0.7), m.s(0.08), s, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.12, 0.32), m.p(0.12, 0.9), m.p(0.66, 0.9)], s);
        }
        Icon::Paste => {
            p.rect_stroke(m.r(0.15, 0.15, 0.85, 0.92), m.s(0.08), s, egui::StrokeKind::Middle);
            p.rect_filled(m.r(0.35, 0.06, 0.65, 0.24), m.s(0.05), color);
            line(p, vec![m.p(0.32, 0.5), m.p(0.68, 0.5)], s);
            line(p, vec![m.p(0.32, 0.7), m.p(0.6, 0.7)], s);
        }
        Icon::Rename => {
            p.rect_stroke(m.r(0.06, 0.3, 0.7, 0.7), m.s(0.06), s, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.84, 0.12), m.p(0.84, 0.88)], s);
            line(p, vec![m.p(0.74, 0.12), m.p(0.94, 0.12)], s);
            line(p, vec![m.p(0.74, 0.88), m.p(0.94, 0.88)], s);
        }
        Icon::Delete | Icon::Trash => {
            line(p, vec![m.p(0.12, 0.22), m.p(0.88, 0.22)], s);
            line(p, vec![m.p(0.38, 0.22), m.p(0.4, 0.1), m.p(0.6, 0.1), m.p(0.62, 0.22)], s);
            line(p, vec![m.p(0.2, 0.22), m.p(0.27, 0.92), m.p(0.73, 0.92), m.p(0.8, 0.22)], s);
            line(p, vec![m.p(0.42, 0.4), m.p(0.43, 0.75)], s);
            line(p, vec![m.p(0.58, 0.4), m.p(0.57, 0.75)], s);
        }
        Icon::Sort => {
            line(p, vec![m.p(0.3, 0.85), m.p(0.3, 0.15)], s);
            line(p, vec![m.p(0.12, 0.33), m.p(0.3, 0.15), m.p(0.48, 0.33)], s);
            line(p, vec![m.p(0.7, 0.15), m.p(0.7, 0.85)], s);
            line(p, vec![m.p(0.52, 0.67), m.p(0.7, 0.85), m.p(0.88, 0.67)], s);
        }
        Icon::ViewIcons => {
            for (x, y) in [(0.1, 0.1), (0.55, 0.1), (0.1, 0.55), (0.55, 0.55)] {
                p.rect_stroke(m.r(x, y, x + 0.35, y + 0.35), m.s(0.06), s, egui::StrokeKind::Middle);
            }
        }
        Icon::ViewDetails => {
            for y in [0.2, 0.5, 0.8] {
                p.circle_filled(m.p(0.14, y), m.s(0.07), color);
                line(p, vec![m.p(0.32, y), m.p(0.9, y)], s);
            }
        }
        Icon::ViewTree => {
            // cây: dòng gốc, hai dòng con thụt vào nối bằng nhánh
            p.circle_filled(m.p(0.14, 0.2), m.s(0.07), color);
            line(p, vec![m.p(0.32, 0.2), m.p(0.9, 0.2)], s);
            line(p, vec![m.p(0.14, 0.3), m.p(0.14, 0.8), m.p(0.3, 0.8)], s);
            line(p, vec![m.p(0.14, 0.5), m.p(0.3, 0.5)], s);
            line(p, vec![m.p(0.44, 0.5), m.p(0.9, 0.5)], s);
            line(p, vec![m.p(0.44, 0.8), m.p(0.9, 0.8)], s);
        }
        Icon::More => {
            for x in [0.2, 0.5, 0.8] {
                p.circle_filled(m.p(x, 0.5), m.s(0.08), color);
            }
        }
        Icon::PreviewPane => {
            p.rect_stroke(m.r(0.08, 0.15, 0.92, 0.85), m.s(0.08), s, egui::StrokeKind::Middle);
            p.rect_filled(m.r(0.6, 0.15, 0.92, 0.85), m.s(0.06), color.gamma_multiply(0.6));
        }
        Icon::Home => {
            line(p, vec![m.p(0.08, 0.5), m.p(0.5, 0.12), m.p(0.92, 0.5)], s);
            line(p, vec![m.p(0.2, 0.4), m.p(0.2, 0.9), m.p(0.8, 0.9), m.p(0.8, 0.4)], s);
            p.rect_stroke(m.r(0.42, 0.62, 0.58, 0.9), 0.0, s, egui::StrokeKind::Middle);
        }
        Icon::Desktop | Icon::Pc => {
            p.rect_stroke(m.r(0.06, 0.12, 0.94, 0.7), m.s(0.06), s, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.5, 0.7), m.p(0.5, 0.86)], s);
            line(p, vec![m.p(0.3, 0.88), m.p(0.7, 0.88)], s);
        }
        Icon::Network => {
            p.rect_stroke(m.r(0.2, 0.08, 0.8, 0.5), m.s(0.06), s, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.5, 0.5), m.p(0.5, 0.86)], s);
            line(p, vec![m.p(0.08, 0.86), m.p(0.92, 0.86)], s);
        }
        Icon::Documents | Icon::Open => {
            line(p, vec![m.p(0.62, 0.06), m.p(0.2, 0.06), m.p(0.2, 0.94), m.p(0.8, 0.94), m.p(0.8, 0.24), m.p(0.62, 0.06), m.p(0.62, 0.24), m.p(0.8, 0.24)], s);
            for y in [0.45, 0.6, 0.75] {
                line(p, vec![m.p(0.33, y), m.p(0.67, y)], Stroke::new(w * 0.8, color));
            }
        }
        Icon::Downloads => {
            line(p, vec![m.p(0.5, 0.08), m.p(0.5, 0.66)], s);
            line(p, vec![m.p(0.26, 0.42), m.p(0.5, 0.66), m.p(0.74, 0.42)], s);
            line(p, vec![m.p(0.12, 0.88), m.p(0.88, 0.88)], s);
        }
        Icon::Pictures => {
            p.rect_stroke(m.r(0.06, 0.15, 0.94, 0.85), m.s(0.08), s, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.14, 0.78), m.p(0.4, 0.45), m.p(0.58, 0.65), m.p(0.7, 0.52), m.p(0.86, 0.75)], s);
            p.circle_filled(m.p(0.7, 0.32), m.s(0.07), color);
        }
        Icon::Music => {
            p.circle_filled(m.p(0.28, 0.78), m.s(0.13), color);
            p.circle_filled(m.p(0.72, 0.68), m.s(0.13), color);
            line(p, vec![m.p(0.39, 0.78), m.p(0.39, 0.2), m.p(0.83, 0.1), m.p(0.83, 0.68)], s);
        }
        Icon::Videos => {
            p.rect_stroke(m.r(0.06, 0.2, 0.7, 0.8), m.s(0.08), s, egui::StrokeKind::Middle);
            poly(p, vec![m.p(0.72, 0.42), m.p(0.94, 0.26), m.p(0.94, 0.74), m.p(0.72, 0.58)], Color32::TRANSPARENT, s);
        }
        Icon::Drive => {
            p.rect_stroke(m.r(0.06, 0.28, 0.94, 0.72), m.s(0.1), s, egui::StrokeKind::Middle);
            p.circle_filled(m.p(0.78, 0.5), m.s(0.06), color);
            line(p, vec![m.p(0.18, 0.5), m.p(0.5, 0.5)], s);
        }
        Icon::Search => {
            p.circle_stroke(m.p(0.42, 0.42), m.s(0.28), s);
            line(p, vec![m.p(0.62, 0.62), m.p(0.9, 0.9)], s);
        }
        Icon::Terminal => {
            p.rect_stroke(m.r(0.06, 0.14, 0.94, 0.86), m.s(0.08), s, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.22, 0.36), m.p(0.4, 0.5), m.p(0.22, 0.64)], s);
            line(p, vec![m.p(0.48, 0.66), m.p(0.74, 0.66)], s);
        }
        Icon::Folder => {
            line(p, vec![m.p(0.08, 0.85), m.p(0.08, 0.15), m.p(0.38, 0.15), m.p(0.46, 0.27), m.p(0.92, 0.27), m.p(0.92, 0.85), m.p(0.08, 0.85)], s);
        }
        Icon::Settings => {
            line(p, gear(&m), s);
            p.circle_stroke(m.p(0.5, 0.5), m.s(0.13), s);
        }
        Icon::SplitRight => {
            p.rect_stroke(m.r(0.08, 0.15, 0.92, 0.85), m.s(0.08), s, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.5, 0.15), m.p(0.5, 0.85)], s);
            p.rect_filled(m.r(0.5, 0.15, 0.92, 0.85), m.s(0.06), color.gamma_multiply(0.6));
        }
        Icon::SplitDown => {
            p.rect_stroke(m.r(0.08, 0.15, 0.92, 0.85), m.s(0.08), s, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.08, 0.5), m.p(0.92, 0.5)], s);
            p.rect_filled(m.r(0.08, 0.5, 0.92, 0.85), m.s(0.06), color.gamma_multiply(0.6));
        }
        Icon::NewFolder => {
            line(p, vec![m.p(0.6, 0.85), m.p(0.08, 0.85), m.p(0.08, 0.15), m.p(0.38, 0.15), m.p(0.46, 0.27), m.p(0.92, 0.27), m.p(0.92, 0.5)], s);
            line(p, vec![m.p(0.8, 0.6), m.p(0.8, 0.98)], s);
            line(p, vec![m.p(0.61, 0.79), m.p(0.99, 0.79)], s);
        }
        Icon::ChevronLeft => line(p, vec![m.p(0.64, 0.2), m.p(0.34, 0.5), m.p(0.64, 0.8)], s),
        Icon::ChevronRight => line(p, vec![m.p(0.36, 0.2), m.p(0.66, 0.5), m.p(0.36, 0.8)], s),
        Icon::ChevronDown => line(p, vec![m.p(0.2, 0.36), m.p(0.5, 0.66), m.p(0.8, 0.36)], s),
        Icon::Info => {
            p.circle_stroke(m.p(0.5, 0.5), m.s(0.42), s);
            p.circle_filled(m.p(0.5, 0.3), m.s(0.06), color);
            line(p, vec![m.p(0.5, 0.45), m.p(0.5, 0.75)], s);
        }
        Icon::Minimize => line(p, vec![m.p(0.15, 0.5), m.p(0.85, 0.5)], Stroke::new(1.0, color)),
        Icon::Maximize => {
            p.rect_stroke(m.r(0.15, 0.15, 0.85, 0.85), m.s(0.1), Stroke::new(1.0, color), egui::StrokeKind::Middle);
        }
        Icon::Restore => {
            let s1 = Stroke::new(1.0, color);
            p.rect_stroke(m.r(0.12, 0.3, 0.7, 0.88), m.s(0.08), s1, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.3, 0.3), m.p(0.3, 0.12), m.p(0.88, 0.12), m.p(0.88, 0.7), m.p(0.7, 0.7)], s1);
        }
        Icon::Eye => {
            let (up, down) = eye_lids(&m);
            line(p, up, s);
            line(p, down, s);
            p.circle_stroke(m.p(0.5, 0.5), m.s(0.16), s);
            p.circle_filled(m.p(0.5, 0.5), m.s(0.06), color);
        }
        Icon::Check => {
            line(p, vec![m.p(0.15, 0.52), m.p(0.4, 0.76), m.p(0.86, 0.26)], s);
        }
        Icon::Apps => {
            for (x, y) in [(0.12, 0.12), (0.56, 0.12), (0.12, 0.56), (0.56, 0.56)] {
                p.rect_stroke(m.r(x, y, x + 0.32, y + 0.32), m.s(0.06), s, egui::StrokeKind::Middle);
            }
        }
        Icon::TabStack => {
            // ô trước vẽ đủ, hai ô sau chỉ phần lộ ra (trên, phải)
            p.rect_stroke(m.r(0.08, 0.4, 0.6, 0.92), m.s(0.08), s, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.24, 0.4), m.p(0.24, 0.24), m.p(0.76, 0.24), m.p(0.76, 0.76), m.p(0.6, 0.76)], s);
            line(p, vec![m.p(0.4, 0.24), m.p(0.4, 0.08), m.p(0.92, 0.08), m.p(0.92, 0.6), m.p(0.76, 0.6)], s);
        }
        Icon::NewTab => {
            p.rect_stroke(m.r(0.1, 0.18, 0.9, 0.84), m.s(0.1), s, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.1, 0.36), m.p(0.9, 0.36)], s);
            line(p, vec![m.p(0.5, 0.48), m.p(0.5, 0.74)], s);
            line(p, vec![m.p(0.37, 0.61), m.p(0.63, 0.61)], s);
        }
        Icon::Link => {
            p.rect_stroke(m.r(0.08, 0.36, 0.56, 0.64), m.s(0.14), s, egui::StrokeKind::Middle);
            p.rect_stroke(m.r(0.44, 0.36, 0.92, 0.64), m.s(0.14), s, egui::StrokeKind::Middle);
        }
        Icon::Export => {
            for l in export_shape(&m) {
                line(p, l, s);
            }
        }
        Icon::SelectAll => {
            dashed_square(p, &m, s);
            p.rect_filled(m.r(0.28, 0.28, 0.72, 0.72), m.s(0.04), color);
        }
        Icon::SelectNone => dashed_square(p, &m, s),
        Icon::InvertSelection => {
            dashed_square(p, &m, s);
            p.rect_stroke(m.r(0.28, 0.28, 0.72, 0.72), m.s(0.04), s, egui::StrokeKind::Middle);
            p.rect_filled(m.r(0.5, 0.28, 0.72, 0.72), m.s(0.02), color);
        }
        Icon::Keyboard => keyboard(p, &m, s, color),
        Icon::Clock => clock(p, &m, s, s),
        Icon::Tag => tag(p, &m, s, color),
        Icon::Size => size_bars(p, &m, s, s),
        Icon::Help => help(p, &m, s, s),
        Icon::Extract => {
            for l in extract_shape(&m) {
                line(p, l, s);
            }
        }
        Icon::Subtitles => subtitles(p, &m, s, s),
        Icon::Speed => speed(p, &m, s, color),
        Icon::Camera => camera(p, &m, s, s),
        Icon::Speaker => speaker(p, &m, s, s),
        Icon::Pin => {
            // đinh ghim nghiêng 45°: mũ, thân, mũi kim
            line(p, vec![m.p(0.55, 0.12), m.p(0.88, 0.45)], s);
            line(p, vec![m.p(0.62, 0.22), m.p(0.48, 0.4), m.p(0.3, 0.42), m.p(0.58, 0.7), m.p(0.6, 0.52), m.p(0.78, 0.38)], s);
            line(p, vec![m.p(0.44, 0.56), m.p(0.14, 0.86)], s);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Icon hai màu như thanh lệnh và menu chuột phải của Windows 11

/// Xanh của icon Fluent (cố định, không theo màu nhấn của app), sáng hơn trên nền tối.
pub fn tone_blue(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0x4C, 0xC2, 0xFF) } else { Color32::from_rgb(0x00, 0x67, 0xC0) }
}

/// Vàng nâu của bìa kẹp giấy (Dán) và thư mục.
const TONE_AMBER: Color32 = Color32::from_rgb(0xE0, 0xA3, 0x3A);

/// Icon hai màu như Windows 11: nét chính màu `fg`, phần nhấn màu xanh (hoặc vàng nâu).
/// Icon không có bản hai màu thì vẽ một màu như [`paint`]. Nút bị tắt nên vẽ bằng [`paint`].
pub fn paint_color(p: &Painter, rect: Rect, icon: Icon, fg: Color32, dark: bool) {
    let blue = tone_blue(dark);
    let m = M(rect);
    let w = (rect.width() / 12.0).clamp(1.2, 2.2);
    let s = Stroke::new(w, fg);
    let sb = Stroke::new(w, blue);
    let tint = |c: Color32| c.gamma_multiply(if dark { 0.22 } else { 0.16 });
    match icon {
        Icon::Cut => {
            line(p, vec![m.p(0.38, 0.64), m.p(0.75, 0.1)], s);
            line(p, vec![m.p(0.62, 0.64), m.p(0.25, 0.1)], s);
            for x in [0.3, 0.7] {
                p.circle_filled(m.p(x, 0.75), m.s(0.14), tint(blue));
                p.circle_stroke(m.p(x, 0.75), m.s(0.14), sb);
            }
        }
        Icon::Copy => {
            line(p, vec![m.p(0.12, 0.32), m.p(0.12, 0.9), m.p(0.66, 0.9)], s);
            let r = m.r(0.32, 0.1, 0.88, 0.7);
            p.rect_filled(r, m.s(0.08), tint(blue));
            p.rect_stroke(r, m.s(0.08), sb, egui::StrokeKind::Middle);
        }
        Icon::Paste => {
            let r = m.r(0.15, 0.15, 0.85, 0.92);
            p.rect_filled(r, m.s(0.08), tint(TONE_AMBER));
            p.rect_stroke(r, m.s(0.08), Stroke::new(w, TONE_AMBER), egui::StrokeKind::Middle);
            p.rect_filled(m.r(0.35, 0.06, 0.65, 0.24), m.s(0.05), fg);
            line(p, vec![m.p(0.32, 0.5), m.p(0.68, 0.5)], s);
            line(p, vec![m.p(0.32, 0.7), m.p(0.6, 0.7)], s);
        }
        Icon::Rename => {
            p.rect_stroke(m.r(0.06, 0.3, 0.7, 0.7), m.s(0.06), s, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.84, 0.12), m.p(0.84, 0.88)], sb);
            line(p, vec![m.p(0.74, 0.12), m.p(0.94, 0.12)], sb);
            line(p, vec![m.p(0.74, 0.88), m.p(0.94, 0.88)], sb);
        }
        Icon::Delete | Icon::Trash => {
            let body = vec![m.p(0.2, 0.22), m.p(0.27, 0.92), m.p(0.73, 0.92), m.p(0.8, 0.22)];
            poly(p, body.clone(), tint(blue), Stroke::NONE);
            line(p, body, s);
            line(p, vec![m.p(0.42, 0.4), m.p(0.43, 0.75)], s);
            line(p, vec![m.p(0.58, 0.4), m.p(0.57, 0.75)], s);
            line(p, vec![m.p(0.12, 0.22), m.p(0.88, 0.22)], sb);
            line(p, vec![m.p(0.38, 0.22), m.p(0.4, 0.1), m.p(0.6, 0.1), m.p(0.62, 0.22)], sb);
        }
        Icon::Open => {
            let page = vec![m.p(0.62, 0.06), m.p(0.2, 0.06), m.p(0.2, 0.94), m.p(0.8, 0.94), m.p(0.8, 0.24)];
            line(p, page, s);
            line(p, vec![m.p(0.62, 0.06), m.p(0.8, 0.24)], s);
            line(p, vec![m.p(0.62, 0.06), m.p(0.62, 0.24), m.p(0.8, 0.24)], s);
            for y in [0.45, 0.6, 0.75] {
                line(p, vec![m.p(0.33, y), m.p(0.67, y)], Stroke::new(w * 0.8, blue));
            }
        }
        Icon::Info => {
            p.circle_filled(m.p(0.5, 0.5), m.s(0.42), tint(blue));
            p.circle_stroke(m.p(0.5, 0.5), m.s(0.42), sb);
            p.circle_filled(m.p(0.5, 0.3), m.s(0.06), fg);
            line(p, vec![m.p(0.5, 0.45), m.p(0.5, 0.75)], s);
        }
        Icon::Terminal => {
            let r = m.r(0.06, 0.14, 0.94, 0.86);
            p.rect_filled(r, m.s(0.08), tint(fg));
            p.rect_stroke(r, m.s(0.08), s, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.22, 0.36), m.p(0.4, 0.5), m.p(0.22, 0.64)], sb);
            line(p, vec![m.p(0.48, 0.66), m.p(0.74, 0.66)], s);
        }
        // the iris looks: tinted blue, blue ring and pupil; the lids stay
        Icon::Eye => {
            let (up, down) = eye_lids(&m);
            line(p, up, s);
            line(p, down, s);
            p.circle_filled(m.p(0.5, 0.5), m.s(0.16), tint(blue));
            p.circle_stroke(m.p(0.5, 0.5), m.s(0.16), sb);
            p.circle_filled(m.p(0.5, 0.5), m.s(0.06), blue);
        }
        Icon::Apps => {
            for (i, (x, y)) in [(0.12, 0.12), (0.56, 0.12), (0.12, 0.56), (0.56, 0.56)].into_iter().enumerate() {
                let r = m.r(x, y, x + 0.32, y + 0.32);
                if i == 1 {
                    p.rect_filled(r, m.s(0.06), tint(blue));
                    p.rect_stroke(r, m.s(0.06), sb, egui::StrokeKind::Middle);
                } else {
                    p.rect_stroke(r, m.s(0.06), s, egui::StrokeKind::Middle);
                }
            }
        }
        Icon::NewTab => {
            p.rect_stroke(m.r(0.1, 0.18, 0.9, 0.84), m.s(0.1), s, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.1, 0.36), m.p(0.9, 0.36)], s);
            line(p, vec![m.p(0.5, 0.48), m.p(0.5, 0.74)], sb);
            line(p, vec![m.p(0.37, 0.61), m.p(0.63, 0.61)], sb);
        }
        Icon::Link => {
            p.rect_stroke(m.r(0.08, 0.36, 0.56, 0.64), m.s(0.14), s, egui::StrokeKind::Middle);
            p.rect_stroke(m.r(0.44, 0.36, 0.92, 0.64), m.s(0.14), sb, egui::StrokeKind::Middle);
        }
        Icon::SelectAll => {
            dashed_square(p, &m, s);
            let r = m.r(0.28, 0.28, 0.72, 0.72);
            p.rect_filled(r, m.s(0.04), tint(blue));
            p.rect_stroke(r, m.s(0.04), sb, egui::StrokeKind::Middle);
        }
        Icon::InvertSelection => {
            dashed_square(p, &m, s);
            p.rect_stroke(m.r(0.28, 0.28, 0.72, 0.72), m.s(0.04), s, egui::StrokeKind::Middle);
            p.rect_filled(m.r(0.5, 0.28, 0.72, 0.72), m.s(0.02), blue);
        }
        Icon::Keyboard => keyboard(p, &m, s, blue),
        Icon::Clock => clock(p, &m, s, sb),
        Icon::Tag => tag(p, &m, s, blue),
        Icon::Size => size_bars(p, &m, s, sb),
        Icon::Subtitles => subtitles(p, &m, s, sb),
        Icon::Speed => speed(p, &m, s, blue),
        Icon::Camera => camera(p, &m, s, sb),
        Icon::Speaker => speaker(p, &m, s, sb),
        Icon::Help => help(p, &m, sb, s),
        Icon::Extract => {
            let [boxl, zip, arrow] = extract_shape(&m);
            line(p, boxl, Stroke::new(w, TONE_AMBER));
            line(p, zip, s);
            line(p, arrow, sb);
        }
        Icon::Export => {
            let [page, shaft, head] = export_shape(&m);
            line(p, page, s);
            line(p, shaft, sb);
            line(p, head, sb);
        }
        Icon::Plus => {
            line(p, vec![m.p(0.5, 0.15), m.p(0.5, 0.85)], sb);
            line(p, vec![m.p(0.15, 0.5), m.p(0.85, 0.5)], sb);
        }
        Icon::Folder => {
            let f = vec![m.p(0.08, 0.85), m.p(0.08, 0.15), m.p(0.38, 0.15), m.p(0.46, 0.27), m.p(0.92, 0.27), m.p(0.92, 0.85), m.p(0.08, 0.85)];
            line(p, f, Stroke::new(w, TONE_AMBER));
        }
        Icon::Settings => {
            line(p, gear(&m), s);
            p.circle_filled(m.p(0.5, 0.5), m.s(0.13), tint(blue));
            p.circle_stroke(m.p(0.5, 0.5), m.s(0.13), sb);
        }
        Icon::SplitRight => {
            p.rect_filled(m.r(0.5, 0.15, 0.92, 0.85), m.s(0.06), tint(blue));
            p.rect_stroke(m.r(0.08, 0.15, 0.92, 0.85), m.s(0.08), s, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.5, 0.15), m.p(0.5, 0.85)], sb);
        }
        Icon::SplitDown => {
            p.rect_filled(m.r(0.08, 0.5, 0.92, 0.85), m.s(0.06), tint(blue));
            p.rect_stroke(m.r(0.08, 0.15, 0.92, 0.85), m.s(0.08), s, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.08, 0.5), m.p(0.92, 0.5)], sb);
        }
        Icon::NewFolder => {
            let f = vec![m.p(0.6, 0.85), m.p(0.08, 0.85), m.p(0.08, 0.15), m.p(0.38, 0.15), m.p(0.46, 0.27), m.p(0.92, 0.27), m.p(0.92, 0.5)];
            line(p, f, Stroke::new(w, TONE_AMBER));
            line(p, vec![m.p(0.8, 0.6), m.p(0.8, 0.98)], sb);
            line(p, vec![m.p(0.61, 0.79), m.p(0.99, 0.79)], sb);
        }
        Icon::Sort => {
            line(p, vec![m.p(0.3, 0.85), m.p(0.3, 0.15)], s);
            line(p, vec![m.p(0.12, 0.33), m.p(0.3, 0.15), m.p(0.48, 0.33)], s);
            line(p, vec![m.p(0.7, 0.15), m.p(0.7, 0.85)], sb);
            line(p, vec![m.p(0.52, 0.67), m.p(0.7, 0.85), m.p(0.88, 0.67)], sb);
        }
        Icon::PreviewPane => {
            p.rect_stroke(m.r(0.08, 0.15, 0.92, 0.85), m.s(0.08), s, egui::StrokeKind::Middle);
            p.rect_filled(m.r(0.6, 0.15, 0.92, 0.85), m.s(0.06), blue);
        }
        // the arrow of a move or reload: the head is what moves (the accent)
        Icon::Back | Icon::Forward => {
            let (a, b) = if icon == Icon::Back { (0.85, 0.15) } else { (0.15, 0.85) };
            let h = if icon == Icon::Back { 0.45 } else { 0.55 };
            line(p, vec![m.p(a, 0.5), m.p(b, 0.5)], s);
            line(p, vec![m.p(h, 0.2), m.p(b, 0.5), m.p(h, 0.8)], sb);
        }
        Icon::Up => {
            line(p, vec![m.p(0.5, 0.85), m.p(0.5, 0.15)], s);
            line(p, vec![m.p(0.2, 0.45), m.p(0.5, 0.15), m.p(0.8, 0.45)], sb);
        }
        Icon::Down => {
            line(p, vec![m.p(0.5, 0.15), m.p(0.5, 0.85)], s);
            line(p, vec![m.p(0.2, 0.55), m.p(0.5, 0.85), m.p(0.8, 0.55)], sb);
        }
        Icon::Refresh => {
            let (body, head) = refresh_shape(&m);
            line(p, body, s);
            line(p, head, sb);
        }
        // the lens is what looks
        Icon::Search => {
            p.circle_filled(m.p(0.42, 0.42), m.s(0.28), tint(blue));
            p.circle_stroke(m.p(0.42, 0.42), m.s(0.28), sb);
            line(p, vec![m.p(0.62, 0.62), m.p(0.9, 0.9)], s);
        }
        Icon::Check => {
            line(p, vec![m.p(0.15, 0.52), m.p(0.4, 0.76), m.p(0.86, 0.26)], sb);
        }
        // places (sidebar, This PC): the same two tones, never a colour of their own
        Icon::Home => {
            line(p, vec![m.p(0.08, 0.5), m.p(0.5, 0.12), m.p(0.92, 0.5)], s);
            line(p, vec![m.p(0.2, 0.4), m.p(0.2, 0.9), m.p(0.8, 0.9), m.p(0.8, 0.4)], s);
            let door = m.r(0.42, 0.62, 0.58, 0.9);
            p.rect_filled(door, 0.0, tint(blue));
            p.rect_stroke(door, 0.0, sb, egui::StrokeKind::Middle);
        }
        Icon::Desktop | Icon::Pc => {
            let screen = m.r(0.06, 0.12, 0.94, 0.7);
            p.rect_filled(screen, m.s(0.06), tint(blue));
            p.rect_stroke(screen, m.s(0.06), sb, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.5, 0.7), m.p(0.5, 0.86)], s);
            line(p, vec![m.p(0.3, 0.88), m.p(0.7, 0.88)], s);
        }
        Icon::Network => {
            let screen = m.r(0.2, 0.08, 0.8, 0.5);
            p.rect_filled(screen, m.s(0.06), tint(blue));
            p.rect_stroke(screen, m.s(0.06), sb, egui::StrokeKind::Middle);
            line(p, vec![m.p(0.5, 0.5), m.p(0.5, 0.86)], sb);
            line(p, vec![m.p(0.08, 0.86), m.p(0.92, 0.86)], s);
        }
        Icon::Documents => {
            line(p, vec![m.p(0.62, 0.06), m.p(0.2, 0.06), m.p(0.2, 0.94), m.p(0.8, 0.94), m.p(0.8, 0.24), m.p(0.62, 0.06), m.p(0.62, 0.24), m.p(0.8, 0.24)], s);
            for y in [0.45, 0.6, 0.75] {
                line(p, vec![m.p(0.33, y), m.p(0.67, y)], Stroke::new(w * 0.8, blue));
            }
        }
        Icon::Downloads => {
            line(p, vec![m.p(0.5, 0.08), m.p(0.5, 0.66)], sb);
            line(p, vec![m.p(0.26, 0.42), m.p(0.5, 0.66), m.p(0.74, 0.42)], sb);
            line(p, vec![m.p(0.12, 0.88), m.p(0.88, 0.88)], s);
        }
        Icon::Pictures => {
            let frame = m.r(0.06, 0.15, 0.94, 0.85);
            p.rect_stroke(frame, m.s(0.08), s, egui::StrokeKind::Middle);
            let hill = vec![m.p(0.14, 0.78), m.p(0.4, 0.45), m.p(0.58, 0.65), m.p(0.7, 0.52), m.p(0.86, 0.75)];
            line(p, hill, sb);
            p.circle_filled(m.p(0.7, 0.32), m.s(0.07), blue);
        }
        Icon::Music => {
            p.circle_filled(m.p(0.28, 0.78), m.s(0.13), blue);
            p.circle_filled(m.p(0.72, 0.68), m.s(0.13), blue);
            line(p, vec![m.p(0.39, 0.78), m.p(0.39, 0.2), m.p(0.83, 0.1), m.p(0.83, 0.68)], s);
        }
        Icon::Videos => {
            let body = m.r(0.06, 0.2, 0.7, 0.8);
            p.rect_filled(body, m.s(0.08), tint(blue));
            p.rect_stroke(body, m.s(0.08), s, egui::StrokeKind::Middle);
            poly(p, vec![m.p(0.72, 0.42), m.p(0.94, 0.26), m.p(0.94, 0.74), m.p(0.72, 0.58)], Color32::TRANSPARENT, sb);
        }
        Icon::Drive => {
            p.rect_stroke(m.r(0.06, 0.28, 0.94, 0.72), m.s(0.1), s, egui::StrokeKind::Middle);
            p.circle_filled(m.p(0.78, 0.5), m.s(0.07), blue);
            line(p, vec![m.p(0.18, 0.5), m.p(0.5, 0.5)], s);
        }
        // views: the selected tile / the bullets
        Icon::ViewIcons => {
            for (i, (x, y)) in [(0.1, 0.1), (0.55, 0.1), (0.1, 0.55), (0.55, 0.55)].into_iter().enumerate() {
                let r = m.r(x, y, x + 0.35, y + 0.35);
                if i == 0 {
                    p.rect_filled(r, m.s(0.06), tint(blue));
                    p.rect_stroke(r, m.s(0.06), sb, egui::StrokeKind::Middle);
                } else {
                    p.rect_stroke(r, m.s(0.06), s, egui::StrokeKind::Middle);
                }
            }
        }
        Icon::ViewDetails => {
            for y in [0.2, 0.5, 0.8] {
                p.circle_filled(m.p(0.14, y), m.s(0.07), blue);
                line(p, vec![m.p(0.32, y), m.p(0.9, y)], s);
            }
        }
        Icon::ViewTree => {
            p.circle_filled(m.p(0.14, 0.2), m.s(0.07), blue);
            line(p, vec![m.p(0.32, 0.2), m.p(0.9, 0.2)], s);
            line(p, vec![m.p(0.14, 0.3), m.p(0.14, 0.8), m.p(0.3, 0.8)], sb);
            line(p, vec![m.p(0.14, 0.5), m.p(0.3, 0.5)], sb);
            line(p, vec![m.p(0.44, 0.5), m.p(0.9, 0.5)], s);
            line(p, vec![m.p(0.44, 0.8), m.p(0.9, 0.8)], s);
        }
        _ => paint(p, rect, icon, fg),
    }
}

// ---------------------------------------------------------------------------------------------
// Icon file kiểu Windows 11

const FOLDER_BACK: Color32 = Color32::from_rgb(0xE0, 0xA8, 0x2E);
const FOLDER_FRONT: Color32 = Color32::from_rgb(0xFF, 0xCA, 0x4A);

pub fn paint_folder(p: &Painter, rect: Rect) {
    let rect = fit_square(rect);
    let m = M(rect);
    let r = m.s(0.06);
    poly(p, vec![m.p(0.06, 0.2), m.p(0.38, 0.2), m.p(0.46, 0.29), m.p(0.94, 0.29), m.p(0.94, 0.84), m.p(0.06, 0.84)], FOLDER_BACK, Stroke::NONE);
    p.rect_filled(m.r(0.06, 0.2, 0.38, 0.34), CornerRadius::same(r as u8), FOLDER_BACK);
    p.rect_filled(m.r(0.06, 0.36, 0.94, 0.86), CornerRadius::same(r as u8), FOLDER_FRONT);
    // vệt sáng mép trên
    p.line_segment([m.p(0.08, 0.375), m.p(0.92, 0.375)], Stroke::new(m.s(0.02).max(0.6), Color32::from_rgb(0xFF, 0xE0, 0x8A)));
}

/// Loại ổ đĩa cho [`paint_drive`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveKind {
    /// Ổ cứng / phân vùng thường
    Disk,
    /// Ổ chứa hệ điều hành (có dải màu nhấn)
    System,
    /// USB, thẻ nhớ
    Usb,
    /// iPhone, iPad cắm cáp (AFC): điện thoại viền tròn, đảo camera dạng viên thuốc
    Iphone,
    /// Điện thoại Android cắm cáp (MTP): camera đục lỗ, màn xanh lá
    Android,
    /// Ổ mạng (smb, sftp, nfs…): ổ đĩa có dây mạng bên dưới
    Network,
}

/// Tô `shape` (một hình tô đặc, không viền) bằng gradient tuyến tính: màu `a` ở `from`, `b` ở `to`.
fn grad(p: &Painter, shape: Shape, from: Pos2, a: Color32, to: Pos2, b: Color32) {
    use egui::epaint::{Mesh, TessellationOptions, Tessellator};
    let mut t = Tessellator::new(p.pixels_per_point(), TessellationOptions::default(), [1, 1], vec![]);
    let mut mesh = Mesh::default();
    t.tessellate_shape(shape, &mut mesh);
    let d = to - from;
    let len2 = d.length_sq().max(1e-6);
    for v in &mut mesh.vertices {
        let k = ((v.pos - from).dot(d) / len2).clamp(0.0, 1.0);
        // đỉnh viền khử răng cưa có alpha thấp: giữ độ phủ đó
        v.color = a.lerp_to_gamma(b, k).gamma_multiply(v.color.a() as f32 / 255.0);
    }
    p.add(Shape::mesh(mesh));
}

/// Hình chữ nhật bo góc tô gradient dọc (trên `top`, dưới `bottom`).
fn grad_rect(p: &Painter, r: Rect, cr: CornerRadius, top: Color32, bottom: Color32) {
    grad(p, Shape::Rect(egui::epaint::RectShape::filled(r, cr, Color32::WHITE)), r.center_top(), top, r.center_bottom(), bottom);
}

/// Icon ổ đĩa nhiều màu kiểu Windows 11 (tự vẽ, không theo icon theme): khối ổ nằm ngang nhìn
/// hơi từ trên xuống, mặt trên sáng, mặt trước tối hơn có khe và đèn xanh.
pub fn paint_drive(p: &Painter, rect: Rect, kind: DriveKind) {
    let rect = fit_square(rect);
    let m = M(rect);
    let cr = |v: f32| CornerRadius::same(m.s(v).round().max(1.0) as u8);
    let big = rect.width() >= 28.0;
    let thin = m.s(0.03).max(0.7);
    let rgb = Color32::from_rgb;
    match kind {
        DriveKind::Disk | DriveKind::System => {
            let body = m.r(0.04, 0.28, 0.96, 0.80);
            // bóng mềm dưới khối
            grad_rect(p, body.translate(vec2(0.0, m.s(0.03))), cr(0.12), Color32::from_black_alpha(0), Color32::from_black_alpha(45));
            // mặt trước (cả khối), rồi mặt trên phủ lên phần trên
            grad_rect(p, body, cr(0.12), rgb(0x9C, 0xA7, 0xB3), rgb(0x66, 0x71, 0x7D));
            let top = m.r(0.04, 0.28, 0.96, 0.62);
            grad_rect(p, top, CornerRadius { nw: cr(0.12).nw, ne: cr(0.12).ne, sw: cr(0.04).sw, se: cr(0.04).se }, rgb(0xF7, 0xF9, 0xFB), rgb(0xD3, 0xDA, 0xE1));
            // mép sáng trên cùng và nếp giữa hai mặt
            p.line_segment([m.p(0.12, 0.30), m.p(0.88, 0.30)], Stroke::new(thin, Color32::from_white_alpha(200)));
            p.line_segment([m.p(0.05, 0.62), m.p(0.95, 0.62)], Stroke::new(thin, rgb(0x7A, 0x85, 0x91)));
            // mặt trước: khe và đèn
            p.line_segment([m.p(0.13, 0.71), m.p(0.56, 0.71)], Stroke::new(m.s(0.04).max(0.9), rgb(0x48, 0x52, 0x5D)));
            let led = m.p(0.83, 0.71);
            let lr = m.s(0.05).max(1.2);
            grad(p, Shape::circle_filled(led, lr, Color32::WHITE), led - vec2(0.0, lr), rgb(0x8A, 0xF5, 0xB8), led + vec2(0.0, lr), rgb(0x18, 0xA5, 0x58));
            p.rect_stroke(body, cr(0.12), Stroke::new(thin, rgb(0x55, 0x5F, 0x6A)), egui::StrokeKind::Inside);
            if kind == DriveKind::System {
                // ổ hệ thống: nhãn xanh trên mặt trên
                let lab = m.r(0.13, 0.37, 0.43, 0.54);
                grad_rect(p, lab, cr(0.04), rgb(0x5C, 0xBA, 0xFF), rgb(0x0E, 0x62, 0xC6));
                if big {
                    p.line_segment([m.p(0.51, 0.455), m.p(0.80, 0.455)], Stroke::new(m.s(0.035), rgb(0xA9, 0xB4, 0xC0)));
                }
            }
        }
        DriveKind::Usb => {
            // USB nằm ngang: đầu cắm kim loại bên trái, thân xám đậm, đèn xanh
            let body = m.r(0.30, 0.30, 0.96, 0.74);
            grad_rect(p, m.r(0.06, 0.30, 0.96, 0.74).translate(vec2(0.0, m.s(0.03))), cr(0.10), Color32::from_black_alpha(0), Color32::from_black_alpha(45));
            let plug = m.r(0.05, 0.38, 0.33, 0.66);
            grad_rect(p, plug, cr(0.03), rgb(0xF0, 0xF3, 0xF6), rgb(0xA8, 0xB2, 0xBC));
            p.rect_stroke(plug, cr(0.03), Stroke::new(thin, rgb(0x7E, 0x88, 0x93)), egui::StrokeKind::Inside);
            for x in [0.11, 0.21] {
                p.rect_filled(m.r(x, 0.46, x + 0.06, 0.53), CornerRadius::ZERO, rgb(0x5A, 0x64, 0x6F));
            }
            grad_rect(p, body, cr(0.10), rgb(0x95, 0xA1, 0xAE), rgb(0x55, 0x60, 0x6C));
            p.line_segment([m.p(0.37, 0.33), m.p(0.90, 0.33)], Stroke::new(thin, Color32::from_white_alpha(120)));
            // nhãn sáng trên thân
            if big {
                p.rect_filled(m.r(0.42, 0.44, 0.72, 0.60), cr(0.03), Color32::from_white_alpha(46));
            }
            let led = m.p(0.84, 0.52);
            let lr = m.s(0.045).max(1.1);
            grad(p, Shape::circle_filled(led, lr, Color32::WHITE), led - vec2(0.0, lr), rgb(0x8A, 0xF5, 0xB8), led + vec2(0.0, lr), rgb(0x18, 0xA5, 0x58));
            p.rect_stroke(body, cr(0.10), Stroke::new(thin, rgb(0x40, 0x49, 0x53)), egui::StrokeKind::Inside);
        }
        DriveKind::Iphone | DriveKind::Android => {
            // điện thoại đứng: khung tối, màn gradient có vệt sáng chéo
            let apple = kind == DriveKind::Iphone;
            let body = m.r(0.22, 0.04, 0.78, 0.96);
            grad_rect(p, body.translate(vec2(0.0, m.s(0.03))), cr(0.14), Color32::from_black_alpha(0), Color32::from_black_alpha(45));
            grad_rect(p, body, cr(0.14), rgb(0x76, 0x80, 0x8B), rgb(0x3A, 0x42, 0x4B));
            let scr = body.shrink(m.s(0.045).max(1.0));
            let (hi, lo) = if apple {
                (rgb(0x7E, 0xC8, 0xFF), rgb(0x2B, 0x5B, 0xD6))
            } else {
                (rgb(0x8C, 0xE8, 0xA8), rgb(0x10, 0x8A, 0x6A))
            };
            grad(p, Shape::Rect(egui::epaint::RectShape::filled(scr, cr(0.10), Color32::WHITE)), scr.left_top(), hi, scr.right_bottom(), lo);
            poly(p, vec![scr.left_top() + vec2(m.s(0.02), m.s(0.06)), m.p(0.62, 0.11), m.p(0.29, 0.58)], Color32::from_white_alpha(46), Stroke::NONE);
            let dark = rgb(0x14, 0x18, 0x1D);
            if apple {
                // đảo camera dạng viên thuốc giữa mép trên
                let pill = Rect::from_center_size(m.p(0.5, 0.14), vec2(m.s(0.20), m.s(0.055).max(1.4)));
                p.rect_filled(pill, CornerRadius::same(255), dark);
            } else {
                // camera đục lỗ giữa mép trên
                p.circle_filled(m.p(0.5, 0.14), m.s(0.035).max(0.9), dark);
            }
            // thanh vuốt dưới màn
            if big {
                p.rect_filled(Rect::from_center_size(m.p(0.5, 0.86), vec2(m.s(0.18), m.s(0.025))), CornerRadius::same(255), Color32::from_white_alpha(170));
            }
            p.rect_stroke(body, cr(0.14), Stroke::new(thin, rgb(0x2A, 0x30, 0x37)), egui::StrokeKind::Inside);
        }
        DriveKind::Network => {
            // ổ đĩa đẩy lên trên, dưới là dây mạng: cuống, thanh ngang, nút nối
            paint_drive(p, rect.translate(vec2(0.0, -m.s(0.18))), DriveKind::Disk);
            let cable = rgb(0x3E, 0x8E, 0xDE);
            let w = m.s(0.06).max(1.2);
            p.line_segment([m.p(0.5, 0.62), m.p(0.5, 0.86)], Stroke::new(w, cable));
            p.line_segment([m.p(0.14, 0.86), m.p(0.86, 0.86)], Stroke::new(w, cable));
            let node = Rect::from_center_size(m.p(0.5, 0.86), vec2(m.s(0.20), m.s(0.14)));
            grad_rect(p, node, cr(0.03), rgb(0x5C, 0xBA, 0xFF), rgb(0x0E, 0x62, 0xC6));
        }
    }
}

/// Icon điều hướng (Home, Desktop, Downloads… This PC, Trash) kiểu File Explorer Windows 11:
/// khối màu đặc, mỗi chỗ một màu riêng, không theo màu chữ. Dùng cho danh sách điều hướng
/// (sidebar, breadcrumb, ô This PC), KHÔNG cho nút lệnh (nút dùng [`paint_color`]).
/// Trả về false nếu icon không có bản điều hướng.
pub fn paint_nav(p: &Painter, rect: Rect, icon: Icon, dark: bool) -> bool {
    let rect = fit_square(rect);
    let m = M(rect);
    let cr = |v: f32| CornerRadius::same(m.s(v).round().max(1.0) as u8);
    let hair = Stroke::new(m.s(0.05).max(0.8), if dark { Color32::from_rgb(0x6B, 0x75, 0x80) } else { Color32::from_rgb(0x8A, 0x93, 0x9C) });
    let paper = Color32::from_rgb(0xF7, 0xF9, 0xFC);
    match icon {
        Icon::Home => {
            // nhà: thân sáng, mái và cửa xanh
            p.rect_filled(m.r(0.2, 0.44, 0.8, 0.9), cr(0.06), paper);
            p.rect_stroke(m.r(0.2, 0.44, 0.8, 0.9), cr(0.06), hair, egui::StrokeKind::Inside);
            poly(p, vec![m.p(0.04, 0.5), m.p(0.5, 0.08), m.p(0.96, 0.5)], Color32::from_rgb(0x1E, 0x78, 0xD7), Stroke::NONE);
            poly(p, vec![m.p(0.2, 0.5), m.p(0.5, 0.22), m.p(0.8, 0.5)], Color32::from_rgb(0x4C, 0xA6, 0xF0), Stroke::NONE);
            p.rect_filled(m.r(0.41, 0.62, 0.59, 0.9), cr(0.03), Color32::from_rgb(0x1E, 0x78, 0xD7));
        }
        Icon::Desktop => {
            // màn nền: ô xanh bo góc có vệt sáng, thanh tác vụ tối ở đáy (không chân như This PC)
            let r = m.r(0.05, 0.14, 0.95, 0.86);
            p.rect_filled(r, cr(0.1), Color32::from_rgb(0x1E, 0x78, 0xD7));
            poly(p, vec![m.p(0.1, 0.18), m.p(0.66, 0.18), m.p(0.1, 0.62)], Color32::from_rgb(0x4C, 0xA6, 0xF0), Stroke::NONE);
            p.rect_filled(m.r(0.05, 0.72, 0.95, 0.86), CornerRadius { nw: 0, ne: 0, sw: cr(0.1).sw, se: cr(0.1).se }, Color32::from_rgb(0x2F, 0x35, 0x3C));
            p.rect_filled(m.r(0.44, 0.76, 0.56, 0.82), cr(0.02), Color32::from_rgb(0x4C, 0xA6, 0xF0));
        }
        Icon::Network => {
            // màn hình nhỏ (như This PC) trên dây mạng: cuống, thanh ngang, nút nối xanh
            let cable = Color32::from_rgb(0x3E, 0x8E, 0xDE);
            let w = m.s(0.08).max(1.2);
            p.line_segment([m.p(0.5, 0.56), m.p(0.5, 0.86)], Stroke::new(w, cable));
            p.line_segment([m.p(0.06, 0.86), m.p(0.94, 0.86)], Stroke::new(w, cable));
            p.rect_filled(Rect::from_center_size(m.p(0.5, 0.86), vec2(m.s(0.24), m.s(0.16))), cr(0.03), Color32::from_rgb(0x1E, 0x78, 0xD7));
            p.rect_filled(m.r(0.16, 0.06, 0.84, 0.58), cr(0.07), Color32::from_rgb(0x2F, 0x35, 0x3C));
            let scr = m.r(0.21, 0.11, 0.79, 0.53);
            p.rect_filled(scr, cr(0.04), Color32::from_rgb(0x1E, 0x78, 0xD7));
            poly(p, vec![scr.left_top(), m.p(0.6, 0.11), m.p(0.21, 0.42)], Color32::from_rgb(0x4C, 0xA6, 0xF0), Stroke::NONE);
        }
        Icon::Pc => {
            // màn hình: viền tối, màn xanh có vệt sáng, chân xám
            p.rect_filled(m.r(0.44, 0.7, 0.56, 0.86), CornerRadius::ZERO, Color32::from_rgb(0x8A, 0x93, 0x9C));
            p.rect_filled(m.r(0.26, 0.84, 0.74, 0.92), cr(0.03), Color32::from_rgb(0x8A, 0x93, 0x9C));
            p.rect_filled(m.r(0.04, 0.12, 0.96, 0.74), cr(0.08), Color32::from_rgb(0x2F, 0x35, 0x3C));
            let scr = m.r(0.09, 0.17, 0.91, 0.69);
            p.rect_filled(scr, cr(0.04), Color32::from_rgb(0x1E, 0x78, 0xD7));
            poly(p, vec![scr.left_top(), m.p(0.62, 0.17), m.p(0.09, 0.56)], Color32::from_rgb(0x4C, 0xA6, 0xF0), Stroke::NONE);
        }
        Icon::Downloads => {
            // mũi tên xuống xanh lá trên khay
            let g = Color32::from_rgb(0x1F, 0xA8, 0x55);
            p.rect_filled(m.r(0.41, 0.06, 0.59, 0.46), cr(0.03), g);
            poly(p, vec![m.p(0.18, 0.42), m.p(0.82, 0.42), m.p(0.5, 0.76)], g, Stroke::NONE);
            p.rect_filled(m.r(0.12, 0.84, 0.88, 0.94), cr(0.04), Color32::from_rgb(0x8A, 0x93, 0x9C));
        }
        Icon::Documents => {
            // trang giấy trắng góc gấp, dòng chữ xanh
            let page = vec![m.p(0.18, 0.05), m.p(0.62, 0.05), m.p(0.84, 0.27), m.p(0.84, 0.95), m.p(0.18, 0.95)];
            p.add(Shape::convex_polygon(page.clone(), paper, Stroke::NONE));
            p.add(Shape::closed_line(page, hair));
            poly(p, vec![m.p(0.62, 0.05), m.p(0.84, 0.27), m.p(0.62, 0.27)], Color32::from_rgb(0xC9, 0xD1, 0xDA), Stroke::NONE);
            let blue = Stroke::new(m.s(0.08).max(1.2), Color32::from_rgb(0x1E, 0x78, 0xD7));
            for (y, x1) in [(0.46, 0.72), (0.61, 0.72), (0.76, 0.58)] {
                p.line_segment([m.p(0.31, y), m.p(x1, y)], blue);
            }
        }
        Icon::Pictures => {
            // tranh: trời xanh nhạt, núi xanh, mặt trời vàng
            let r = m.r(0.05, 0.14, 0.95, 0.86);
            p.rect_filled(r, cr(0.1), Color32::from_rgb(0x7F, 0xC8, 0xF5));
            p.circle_filled(m.p(0.72, 0.34), m.s(0.09), Color32::from_rgb(0xFF, 0xC8, 0x3D));
            poly(p, vec![m.p(0.1, 0.86), m.p(0.38, 0.46), m.p(0.68, 0.86)], Color32::from_rgb(0x15, 0x6C, 0xC4), Stroke::NONE);
            poly(p, vec![m.p(0.44, 0.86), m.p(0.7, 0.58), m.p(0.92, 0.86)], Color32::from_rgb(0x2B, 0x88, 0xD8), Stroke::NONE);
            p.rect_filled(m.r(0.05, 0.8, 0.95, 0.86), CornerRadius { nw: 0, ne: 0, sw: cr(0.1).sw, se: cr(0.1).se }, Color32::from_rgb(0x15, 0x6C, 0xC4));
        }
        Icon::Music => {
            // tròn cam đỏ, nốt nhạc trắng
            p.circle_filled(m.p(0.5, 0.5), m.s(0.45), Color32::from_rgb(0xF0, 0x5A, 0x28));
            let w = Stroke::new(m.s(0.08).max(1.2), Color32::WHITE);
            p.line_segment([m.p(0.58, 0.24), m.p(0.58, 0.64)], w);
            p.line_segment([m.p(0.58, 0.25), m.p(0.72, 0.35)], w);
            p.circle_filled(m.p(0.48, 0.66), m.s(0.11), Color32::WHITE);
        }
        Icon::Videos => {
            // thước phim tím, nút phát trắng
            p.rect_filled(m.r(0.05, 0.18, 0.95, 0.82), cr(0.1), Color32::from_rgb(0x7B, 0x4F, 0xD1));
            poly(p, vec![m.p(0.4, 0.34), m.p(0.68, 0.5), m.p(0.4, 0.66)], Color32::WHITE, Stroke::NONE);
        }
        Icon::Drive => paint_drive(p, rect, DriveKind::Disk),
        Icon::Delete | Icon::Trash => {
            // thùng rác kính: thân xám xanh nhạt, nắp đậm hơn
            let body = vec![m.p(0.2, 0.26), m.p(0.8, 0.26), m.p(0.74, 0.94), m.p(0.26, 0.94)];
            p.add(Shape::convex_polygon(body.clone(), Color32::from_rgb(0xC5, 0xD3, 0xE0), Stroke::NONE));
            p.add(Shape::closed_line(body, hair));
            p.rect_filled(m.r(0.1, 0.13, 0.9, 0.26), cr(0.04), Color32::from_rgb(0x7A, 0x8A, 0x9A));
            p.rect_filled(m.r(0.38, 0.06, 0.62, 0.14), cr(0.03), Color32::from_rgb(0x7A, 0x8A, 0x9A));
            let rib = Stroke::new(m.s(0.05).max(0.8), Color32::from_rgb(0x7A, 0x8A, 0x9A));
            for x in [0.4, 0.6] {
                p.line_segment([m.p(x, 0.38), m.p(x, 0.82)], rib);
            }
        }
        _ => return false,
    }
    true
}

fn fit_square(rect: Rect) -> Rect {
    let s = rect.width().min(rect.height());
    Rect::from_center_size(rect.center(), vec2(s, s))
}

pub fn kind_color(kind: FileKind, ext: &str) -> Color32 {
    match kind {
        FileKind::Image => Color32::from_rgb(0x2E, 0xA0, 0x6B),
        FileKind::Video => Color32::from_rgb(0x8B, 0x5C, 0xD6),
        FileKind::Audio => Color32::from_rgb(0xE0, 0x6C, 0x4C),
        FileKind::Text => Color32::from_rgb(0x6E, 0x7B, 0x8B),
        FileKind::Code => Color32::from_rgb(0x1E, 0x7F, 0xD6),
        FileKind::Archive => Color32::from_rgb(0xB0, 0x7A, 0x3C),
        FileKind::Pdf => Color32::from_rgb(0xD6, 0x3B, 0x3B),
        FileKind::Document => match ext {
            "xls" | "xlsx" | "ods" | "csv" => Color32::from_rgb(0x1D, 0x8F, 0x4E),
            "ppt" | "pptx" | "odp" => Color32::from_rgb(0xD2, 0x5B, 0x2A),
            _ => Color32::from_rgb(0x2B, 0x5D, 0xC2),
        },
        FileKind::Executable => Color32::from_rgb(0x30, 0x8C, 0x99),
        FileKind::Folder => FOLDER_FRONT,
        FileKind::Other => Color32::from_rgb(0x8A, 0x94, 0xA0),
    }
}

/// Vẽ icon cho một mục (thư mục hoặc file) trong rect.
pub fn paint_file(p: &Painter, rect: Rect, kind: FileKind, ext: &str, dark: bool) {
    if kind == FileKind::Folder {
        return paint_folder(p, rect);
    }
    let rect = fit_square(rect);
    let m = M(rect);
    let paper = if dark { Color32::from_rgb(0xF2, 0xF2, 0xF2) } else { Color32::WHITE };
    let edge = Color32::from_rgb(0xA8, 0xB0, 0xBA);
    let fold = Color32::from_rgb(0xD5, 0xDA, 0xE0);
    let sw = m.s(0.025).max(0.8);
    poly(p, vec![m.p(0.18, 0.04), m.p(0.62, 0.04), m.p(0.84, 0.26), m.p(0.84, 0.96), m.p(0.18, 0.96)], paper, Stroke::new(sw, edge));
    poly(p, vec![m.p(0.62, 0.04), m.p(0.84, 0.26), m.p(0.62, 0.26)], fold, Stroke::new(sw, edge));

    let c = kind_color(kind, ext);
    let big = rect.width() >= 30.0;
    match kind {
        FileKind::Image => {
            p.circle_filled(m.p(0.62, 0.42), m.s(0.07), Color32::from_rgb(0xF5, 0xB7, 0x2E));
            poly(p, vec![m.p(0.24, 0.86), m.p(0.42, 0.52), m.p(0.6, 0.86)], c, Stroke::NONE);
            poly(p, vec![m.p(0.48, 0.86), m.p(0.62, 0.62), m.p(0.78, 0.86)], c.gamma_multiply(0.75), Stroke::NONE);
        }
        FileKind::Video => {
            p.rect_filled(m.r(0.26, 0.42, 0.76, 0.82), m.s(0.06), c);
            poly(p, vec![m.p(0.44, 0.52), m.p(0.62, 0.62), m.p(0.44, 0.72)], Color32::WHITE, Stroke::NONE);
        }
        FileKind::Audio => {
            let s = Stroke::new(m.s(0.05).max(1.0), c);
            p.circle_filled(m.p(0.38, 0.78), m.s(0.07), c);
            p.circle_filled(m.p(0.64, 0.72), m.s(0.07), c);
            line(p, vec![m.p(0.44, 0.78), m.p(0.44, 0.44), m.p(0.70, 0.38), m.p(0.70, 0.72)], s);
        }
        FileKind::Archive => {
            for i in 0..6 {
                let y = 0.1 + i as f32 * 0.1;
                let x = if i % 2 == 0 { 0.44 } else { 0.5 };
                p.rect_filled(m.r(x, y, x + 0.06, y + 0.06), 0.0, c);
            }
            p.rect_filled(m.r(0.42, 0.7, 0.58, 0.86), m.s(0.03), c);
        }
        FileKind::Text => {
            let s = Stroke::new(m.s(0.035).max(0.8), c);
            for (i, y) in [0.42, 0.54, 0.66, 0.78].iter().enumerate() {
                let x1 = if i == 3 { 0.56 } else { 0.72 };
                p.line_segment([m.p(0.3, *y), m.p(x1, *y)], s);
            }
        }
        FileKind::Code if !big => {
            let s = Stroke::new(m.s(0.05).max(1.0), c);
            line(p, vec![m.p(0.4, 0.48), m.p(0.28, 0.62), m.p(0.4, 0.76)], s);
            line(p, vec![m.p(0.6, 0.48), m.p(0.72, 0.62), m.p(0.6, 0.76)], s);
        }
        _ => {}
    }
    // Nhãn đuôi file (badge) cho icon lớn, hoặc dải màu cho icon nhỏ
    let badge_kinds = matches!(kind, FileKind::Pdf | FileKind::Document | FileKind::Code | FileKind::Executable | FileKind::Other);
    if badge_kinds {
        let label = if ext.is_empty() {
            if kind == FileKind::Executable { "APP".to_string() } else { String::new() }
        } else {
            ext.chars().take(4).collect::<String>().to_uppercase()
        };
        if big && !label.is_empty() {
            let r = m.r(0.08, 0.56, 0.74, 0.82);
            p.rect_filled(r, m.s(0.05), c);
            let fs = (r.height() * 0.62).min(r.width() / (label.chars().count() as f32 * 0.62));
            p.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(fs), Color32::WHITE);
        } else if kind != FileKind::Code {
            p.rect_filled(m.r(0.18, 0.62, 0.84, 0.8), 0.0, c);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Widget tiện dụng

/// Nút chỉ có icon (toolbar). `active` = đang bật (toggle).
pub fn button(ui: &mut Ui, icon: Icon, tip: &str, active: bool) -> Response {
    let size = vec2(crate::tokens::ICON_BUTTON_W, crate::tokens::CONTROL_H);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        // bật (pane đang mở, chế độ đang chọn): subtle_selected, như mọi app (không tô màu nhấn)
        if let Some(f) = subtle_fill(ui, &resp, active) {
            ui.painter().rect_filled(rect, crate::tokens::RADIUS_MD, f);
        }
        if resp.has_focus() {
            crate::tokens::paint_focus(ui, rect, crate::tokens::RADIUS_MD);
        }
        let ir = Rect::from_center_size(rect.center(), vec2(16.0, 16.0));
        if ui.is_enabled() {
            paint_color(ui.painter(), ir, icon, ui.visuals().text_color(), ui.visuals().dark_mode);
        } else {
            paint(ui.painter(), ir, icon, ui.visuals().weak_text_color().gamma_multiply(0.6));
        }
    }
    resp.on_hover_text(tip)
}

/// Nút icon trong thanh trạng thái: 28 × 24, icon 16, bo 4. Nền hover / bật cách mép thanh 4 trên dưới.
pub fn status_button(ui: &mut Ui, icon: Icon, tip: &str, active: bool) -> Response {
    let size = vec2(28.0, crate::tokens::CONTROL_H_COMPACT);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        if let Some(f) = subtle_fill(ui, &resp, active) {
            ui.painter().rect_filled(rect, crate::tokens::RADIUS_SM, f);
        }
        if resp.has_focus() {
            crate::tokens::paint_focus(ui, rect, crate::tokens::RADIUS_SM);
        }
        let ir = Rect::from_center_size(rect.center(), vec2(16.0, 16.0));
        if ui.is_enabled() {
            paint_color(ui.painter(), ir, icon, ui.visuals().text_color(), ui.visuals().dark_mode);
        } else {
            paint(ui.painter(), ir, icon, ui.visuals().weak_text_color().gamma_multiply(0.6));
        }
    }
    resp.on_hover_text(tip)
}

/// Nền của nút nhẹ (Subtle): rê `subtle_hover`, nhấn `subtle_pressed`, bật `subtle_selected`, còn lại không nền.
pub fn subtle_fill(ui: &Ui, resp: &Response, on: bool) -> Option<egui::Color32> {
    let c = crate::tokens::colors(ui.visuals());
    if !ui.is_enabled() {
        return on.then_some(c.subtle_selected);
    }
    if resp.is_pointer_button_down_on() {
        Some(c.subtle_pressed)
    } else if on {
        Some(c.subtle_selected)
    } else if resp.hovered() {
        Some(c.subtle_hover)
    } else {
        None
    }
}

/// Nút icon + chữ (thanh lệnh kiểu Win11), có thể kèm mũi tên thả xuống.
/// Lề 8 hai bên, icon 16, icon → chữ 8, chữ → chevron 6, chevron 10.
/// Lúc menu của nút đang mở (`Popup::menu(&resp)`), nút có nền `subtle_selected`.
pub fn text_button(ui: &mut Ui, icon: Icon, text: &str, dropdown: bool) -> Response {
    text_button_compact(ui, icon, text, dropdown, false)
}

/// Như [`text_button`]; `compact` (toolbar không đủ chỗ): chỉ icon (và chevron), chữ thành
/// tooltip. Không có chevron thì nút gọn là nút icon 32 × 30 như [`button`].
pub fn text_button_compact(ui: &mut Ui, icon: Icon, text: &str, dropdown: bool, compact: bool) -> Response {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let galley = (!compact).then(|| ui.painter().layout_no_wrap(text.to_string(), font, ui.visuals().text_color()));
    let w = match &galley {
        Some(g) => 8.0 + 16.0 + 8.0 + g.size().x + if dropdown { 6.0 + 10.0 } else { 0.0 } + 8.0,
        None if dropdown => 8.0 + 16.0 + 4.0 + 10.0 + 6.0,
        None => crate::tokens::ICON_BUTTON_W,
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, crate::tokens::CONTROL_H), Sense::click());
    if ui.is_rect_visible(rect) {
        let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
        if let Some(f) = subtle_fill(ui, &resp, open) {
            ui.painter().rect_filled(rect, crate::tokens::RADIUS_MD, f);
        }
        if resp.has_focus() {
            crate::tokens::paint_focus(ui, rect, crate::tokens::RADIUS_MD);
        }
        let col = if ui.is_enabled() { ui.visuals().text_color() } else { ui.visuals().weak_text_color().gamma_multiply(0.6) };
        let ix = if galley.is_none() && !dropdown { rect.center().x } else { rect.min.x + 16.0 };
        let ir = Rect::from_center_size(pos2(ix, rect.center().y), vec2(16.0, 16.0));
        if ui.is_enabled() {
            paint_color(ui.painter(), ir, icon, col, ui.visuals().dark_mode);
        } else {
            paint(ui.painter(), ir, icon, col);
        }
        let mut x = ir.max.x + 4.0;
        if let Some(g) = galley {
            let gw = g.size().x;
            ui.painter().galley(pos2(ir.max.x + 8.0, rect.center().y - g.size().y / 2.0), g, col);
            x = ir.max.x + 8.0 + gw + 6.0;
        }
        if dropdown {
            let cr = Rect::from_min_size(pos2(x, rect.center().y - 5.0), vec2(10.0, 10.0));
            paint(ui.painter(), cr, Icon::ChevronDown, col);
        }
    }
    if compact { resp.on_hover_text(text) } else { resp }
}

/// Dòng trong sidebar: icon màu + nhãn, toàn chiều rộng.
// ---------------------------------------------------------------------------------------------
// Icon từ icon theme của hệ thống (vd. Fluent, Breeze), icon tự vẽ ở trên chỉ dùng dự phòng.

/// Tên icon theme ứng với các icon địa điểm.
pub fn theme_names(icon: Icon) -> &'static [&'static str] {
    match icon {
        Icon::Home => &["user-home", "folder-home"],
        Icon::Desktop => &["user-desktop", "folder-desktop"],
        Icon::Documents => &["folder-documents"],
        Icon::Downloads => &["folder-download", "folder-downloads"],
        Icon::Pictures => &["folder-pictures", "folder-images"],
        Icon::Music => &["folder-music"],
        Icon::Videos => &["folder-videos", "folder-video"],
        Icon::Pc => &["computer", "user-desktop"],
        Icon::Network => &["network-workgroup", "folder-network"],
        Icon::Drive => &["drive-harddisk", "drive-harddisk-system"],
        Icon::Trash => &["user-trash", "trashcan_empty"],
        _ => &[],
    }
}

/// URI của icon đầu tiên có trong theme (không chờ: `None` nếu theme chưa quét xong).
pub fn theme_uri<S: AsRef<str>>(names: &[S]) -> Option<String> {
    names.iter().find_map(|n| crate::xdg::icon_uri_ready(n.as_ref()))
}

/// Thời gian ảnh hiện dần (icon theme, icon ứng dụng, thumbnail, ảnh xem trước).
pub const FADE_IN: f32 = 0.12;

/// Trạng thái nạp một ảnh, xem [`fade_in`].
pub enum Fade {
    /// Đang nạp: không vẽ gì (không vòng xoay), hoặc vẽ icon thay thế.
    Pending,
    /// Đã có: `alpha` 0→1 trong [`FADE_IN`] nếu từng phải chờ, 1 ngay nếu có sẵn từ đầu;
    /// `size` là cỡ thật của ảnh (điểm).
    Ready { alpha: f32, size: Vec2 },
    /// Không nạp được: chỗ gọi vẽ icon dự phòng.
    Failed,
}

/// Một cách dùng chung cho mọi ảnh nạp không đồng bộ: không vòng xoay, không đổi hình giữa
/// chừng; ảnh phải chờ thì hiện dần, ảnh có sẵn thì hiện ngay. Gọi mỗi khung hình với cùng `img`
/// và `size` (cỡ sẽ vẽ).
pub fn fade_in(ui: &Ui, img: &egui::Image<'_>, size: Vec2) -> Fade {
    let ctx = ui.ctx();
    let key = img.source(ctx).uri().map(str::to_owned);
    let id = egui::Id::unique("w11ui-fade-in").with((key, size.x as u32, size.y as u32));
    match img.load_for_size(ctx, size) {
        Ok(egui::load::TexturePoll::Ready { texture }) => {
            Fade::Ready { alpha: ctx.animate_bool_with_time(id, true, FADE_IN), size: texture.size }
        }
        Ok(egui::load::TexturePoll::Pending { .. }) => {
            ctx.animate_bool_with_time(id, false, FADE_IN);
            Fade::Pending
        }
        Err(_) => Fade::Failed,
    }
}

/// Màu tint cho độ mờ `alpha` (nhân với ảnh).
pub fn fade_tint(alpha: f32) -> Color32 {
    Color32::from_white_alpha((alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Vẽ ảnh `uri` (icon theme, icon ứng dụng…) vào `rect` theo [`fade_in`]; trả `false` nếu không
/// nạp được (chỗ gọi vẽ icon dự phòng). Đang nạp thì để trống.
pub fn paint_uri(ui: &Ui, rect: Rect, uri: impl Into<String>) -> bool {
    let img = egui::Image::new(uri.into()).show_loading_spinner(false);
    match fade_in(ui, &img, rect.size()) {
        Fade::Ready { alpha, .. } => {
            img.tint(fade_tint(alpha)).paint_at(ui, rect);
            true
        }
        Fade::Pending => true,
        Fade::Failed => false,
    }
}

/// Vẽ icon theme vào `rect`; trả `false` nếu theme không có icon này (hoặc chưa có chỉ mục icon,
/// hoặc ảnh lỗi): chỗ gọi vẽ icon tự vẽ thay. Đang nạp thì để trống rồi hiện dần ([`fade_in`]).
pub fn paint_theme<S: AsRef<str>>(ui: &Ui, rect: Rect, names: &[S]) -> bool {
    theme_uri(names).is_some_and(|uri| paint_uri(ui, rect, uri))
}

/// Icon thư mục: theo theme, dự phòng tự vẽ.
pub fn folder(ui: &Ui, rect: Rect) {
    if !paint_theme(ui, rect, &["folder"]) {
        paint_folder(ui.painter(), rect);
    }
}

/// Thumbnail của ảnh / video (`uri`, vd. `file:///…`) vừa trong `rect`, giữ tỉ lệ của ảnh
/// (không kéo giãn thành ô vuông), bo góc `radius`; video có nút play mờ ở giữa. Chưa nạp xong
/// (hoặc lỗi) thì `fallback` vẽ icon loại tệp; nạp xong thì thumbnail hiện dần đè lên icon đang mờ
/// đi ([`fade_in`]), không vòng xoay.
pub fn thumbnail(ui: &mut Ui, rect: Rect, uri: &str, video: bool, radius: u8, fallback: impl FnOnce(&Ui)) {
    let img = egui::Image::new(uri.to_string())
        .maintain_aspect_ratio(true)
        .fit_to_exact_size(rect.size())
        .corner_radius(radius)
        .show_loading_spinner(false);
    let (alpha, size) = match fade_in(ui, &img, rect.size()) {
        Fade::Ready { alpha, size } => (alpha, size),
        Fade::Pending | Fade::Failed => return fallback(ui),
    };
    if alpha < 1.0 {
        let mut under = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        under.multiply_opacity(1.0 - alpha);
        fallback(&under);
    }
    // `paint_at` lấp đầy đúng rect được đưa: tự tính khung vừa ô theo cỡ thật của ảnh
    let k = (rect.width() / size.x.max(1.0)).min(rect.height() / size.y.max(1.0));
    img.tint(fade_tint(alpha)).paint_at(ui, Rect::from_center_size(rect.center(), size * k));
    if video {
        let mut p = ui.painter().clone();
        p.multiply_opacity(alpha);
        play_badge(&p, rect.center(), (rect.width() * 0.2).clamp(8.0, 16.0));
    }
}

/// Nút "play" tròn mờ (bán kính `r`) vẽ lên thumbnail video.
fn play_badge(p: &Painter, c: Pos2, r: f32) {
    p.circle_filled(c, r, Color32::from_black_alpha(140));
    p.circle_stroke(c, r, Stroke::new(1.0, Color32::from_white_alpha(150)));
    let k = r / 13.0;
    let t = vec![pos2(c.x - 4.0 * k, c.y - 6.5 * k), pos2(c.x - 4.0 * k, c.y + 6.5 * k), pos2(c.x + 7.0 * k, c.y)];
    p.add(Shape::convex_polygon(t, Color32::WHITE, Stroke::NONE));
}

/// Icon một địa điểm (Home, Downloads, This PC…): theo theme, dự phòng icon nét.
pub fn place(ui: &Ui, rect: Rect, icon: Icon) {
    if !paint_nav(ui.painter(), rect, icon, ui.visuals().dark_mode) && !paint_theme(ui, rect, theme_names(icon)) {
        let fg = crate::tokens::colors(ui.visuals()).text_primary;
        paint_color(ui.painter(), rect, icon, fg, ui.visuals().dark_mode);
    }
}

/// Tên icon theme cho file theo đuôi (lưu tạm theo đuôi để không tra MIME mỗi khung hình).
fn file_icon_names(kind: FileKind, ext: &str) -> Vec<String> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static CACHE: Mutex<Option<HashMap<String, Vec<String>>>> = Mutex::new(None);
    let key = ext.to_ascii_lowercase();
    if !key.is_empty() {
        if let Some(v) = CACHE.lock().unwrap().get_or_insert_with(HashMap::new).get(&key) {
            return v.clone();
        }
    }
    let mut names = match crate::xdg::mime_from_name(&format!("x.{key}")) {
        Some(m) if !key.is_empty() => crate::xdg::mime_icon_names(&m),
        _ => vec![],
    };
    let fallback: &[&str] = match kind {
        FileKind::Folder => &["folder"],
        FileKind::Image => &["image-x-generic"],
        FileKind::Video => &["video-x-generic"],
        FileKind::Audio => &["audio-x-generic"],
        FileKind::Text | FileKind::Code => &["text-x-generic"],
        FileKind::Archive => &["package-x-generic", "application-x-archive"],
        FileKind::Pdf => &["application-pdf"],
        FileKind::Document => &["x-office-document"],
        FileKind::Executable => &["application-x-executable", "application-x-executable-script"],
        FileKind::Other => &["application-octet-stream", "text-x-generic"],
    };
    // "unknown" để cuối cùng
    names.retain(|n| n != "unknown");
    names.extend(fallback.iter().map(|s| s.to_string()));
    names.push("unknown".into());
    if !key.is_empty() {
        CACHE.lock().unwrap().get_or_insert_with(HashMap::new).insert(key, names.clone());
    }
    names
}

/// Icon file: theo theme (theo MIME của đuôi file), dự phòng tự vẽ.
pub fn file(ui: &Ui, rect: Rect, kind: FileKind, ext: &str) {
    if kind == FileKind::Folder {
        return folder(ui, rect);
    }
    if !paint_theme(ui, rect, &file_icon_names(kind, ext)) {
        paint_file(ui.painter(), rect, kind, ext, ui.visuals().dark_mode);
    }
}

pub fn side_row(ui: &mut Ui, icon: Icon, text: &str, selected: bool, indent: f32) -> Response {
    // danh sách điều hướng, không phải nút: icon khối màu như File Explorer Windows 11
    side_row_custom(ui, text, selected, indent, false, |ui, r| place(ui, r, icon))
}

/// Hàng sidebar với icon tuỳ ý (`paint_icon` vẽ vào ô 18×18); `pinned` vẽ đinh ghim mờ bên phải.
pub fn side_row_custom(ui: &mut Ui, text: &str, selected: bool, indent: f32, pinned: bool, paint_icon: impl FnOnce(&Ui, Rect)) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), crate::tokens::ROW_H), Sense::click_and_drag());
    if ui.is_rect_visible(rect) {
        if let Some(f) = subtle_fill(ui, &resp, selected) {
            ui.painter().rect_filled(rect, crate::tokens::RADIUS_MD, f);
        }
        if selected {
            crate::tokens::paint_selection_pill(ui, rect);
        }
        if resp.has_focus() {
            crate::tokens::paint_focus(ui, rect, crate::tokens::RADIUS_MD);
        }
        let ir = Rect::from_center_size(pos2(rect.min.x + 18.0 + indent, rect.center().y), vec2(18.0, 18.0));
        paint_icon(ui, ir);
        let right = if pinned { rect.max.x - 26.0 } else { rect.max.x - 6.0 };
        let text_rect = Rect::from_min_max(pos2(ir.max.x + 8.0, rect.min.y), pos2(right, rect.max.y));
        let galley = ui.painter().layout(
            text.to_string(),
            egui::TextStyle::Body.resolve(ui.style()),
            ui.visuals().text_color(),
            f32::INFINITY,
        );
        ui.painter().with_clip_rect(text_rect).galley(pos2(text_rect.min.x, rect.center().y - galley.size().y / 2.0), galley, ui.visuals().text_color());
        if pinned {
            let pr = Rect::from_center_size(pos2(rect.max.x - 14.0, rect.center().y), vec2(14.0, 14.0));
            paint(ui.painter(), pr, Icon::Pin, ui.visuals().weak_text_color());
        }
    }
    resp
}
