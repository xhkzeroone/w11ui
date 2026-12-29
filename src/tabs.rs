//! Thanh tab kiểu Windows 11 — đặt trong `chrome::title_bar`.

use egui::{pos2, vec2, Color32, CornerRadius, Rect, Sense, Stroke, Ui};
use rust_i18n::t;

use crate::chrome;
use crate::icons::{self, FileKind, Icon};

#[derive(Clone, Debug, PartialEq)]
pub enum TabIcon {
    None,
    Folder,
    /// Icon nét, kèm màu (None = màu chữ).
    Line(Icon, Option<Color32>),
    /// Nơi điều hướng (This PC, Home…): icon khối màu như sidebar ([`icons::place`]).
    Place(Icon),
    /// Ổ đĩa: icon như ở sidebar và This PC ([`icons::paint_drive`]).
    Drive(icons::DriveKind),
    File(FileKind, String),
}

pub struct Tab<'a> {
    pub title: &'a str,
    pub tooltip: Option<&'a str>,
    pub icon: TabIcon,
    /// Có thay đổi chưa lưu: vẽ dấu chấm thay cho nút đóng (rê chuột vào thì hiện nút đóng),
    /// như Notepad của Windows 11.
    pub modified: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabEvent {
    Select(usize),
    Close(usize),
    New,
    /// Kéo ngang để đổi chỗ: (từ, đến).
    Move(usize, usize),
    /// Tab vừa bị kéo ra khỏi thanh tab (chuột vẫn đang giữ) — lúc để bắt đầu kéo-thả
    /// giữa các cửa sổ, như Chrome (xem `dnd::Dnd::start_drag_data`).
    DragOut(usize),
}

/// Kết quả của [`tab_strip_ex`].
pub struct StripOut {
    pub events: Vec<TabEvent>,
    /// Vùng thanh tab (để khai báo vùng nhận tab thả vào).
    pub rect: Rect,
    /// Vị trí chèn ứng với `drop_x`.
    pub insert_at: Option<usize>,
}

/// Vẽ dãy tab + nút "+". `min_drag` = chừa tối thiểu bao nhiêu px cho vùng kéo cửa sổ.
pub fn tab_strip(ui: &mut Ui, tabs: &[Tab<'_>], active: usize, min_drag: f32) -> Vec<TabEvent> {
    tab_strip_ex(ui, tabs, active, min_drag, None).events
}

/// Như [`tab_strip`], thêm: `drop_x` = hoành độ của một tab đang được kéo tới từ cửa sổ khác;
/// thanh tab vẽ vạch chỗ chèn và trả về chỉ số chèn.
pub fn tab_strip_ex(ui: &mut Ui, tabs: &[Tab<'_>], active: usize, min_drag: f32, drop_x: Option<f32>) -> StripOut {
    let mut ev = vec![];
    let start = ui.cursor().min;
    let h = chrome::BAR_HEIGHT;
    let plus_w = 40.0;
    let room = ui.available_width() - chrome::controls_width() - min_drag - plus_w;
    let tab_w = (room / tabs.len().max(1) as f32).clamp(72.0, 240.0);
    let closable = tabs.len() > 1;
    let drag_id = egui::Id::unique("w11ui_tab_drag");
    // The drag is ours, not egui's: after a reorder the tab sits at another index, while egui keeps
    // the drag on the widget at the old index (ids follow the position). So "is this tab being
    // dragged" is `dragging == Some(i)` while the button is held, never `resp.dragged()`.
    let held = ui.input(|i| i.pointer.primary_down());
    let mut dragging: Option<usize> = ui.ctx().data(|d| d.get_temp(drag_id));
    if dragging.is_some() && !held {
        ui.ctx().data_mut(|d| d.remove::<usize>(drag_id));
        dragging = None;
    }
    let pointer = ui.ctx().input(|i| i.pointer.latest_pos());
    let mut rects = Vec::with_capacity(tabs.len());
    let mut ghost: Option<(usize, Rect)> = None;

    for (i, tab) in tabs.iter().enumerate() {
        let is_active = i == active;
        let (full, resp) = ui.allocate_exact_size(vec2(tab_w, h), Sense::click_and_drag());
        rects.push(full);
        if resp.drag_started_by(egui::PointerButton::Primary) {
            ui.ctx().data_mut(|d| d.insert_temp(drag_id, i));
        }
        // Kéo ra khỏi thanh tab (lên/xuống quá xa, hoặc ra ngoài cửa sổ) -> tách
        if dragging == Some(i) && held {
            if let Some(p) = pointer {
                let screen = ui.ctx().content_rect();
                if !screen.contains(p) || p.y > full.max.y + 28.0 || p.y < full.min.y - 20.0 {
                    ui.ctx().data_mut(|d| d.remove::<usize>(drag_id));
                    ev.push(TabEvent::DragOut(i));
                }
            }
        }
        if dragging == Some(i) && held {
            ghost = Some((i, full));
        }
        // while a tab is dragged (also once torn off) no tab lights up: egui still "hovers" the
        // widget in the old slot
        let hovered = resp.hovered() && dragging.is_none() && ui.ctx().dragged_id().is_none();
        let rect = Rect::from_min_max(pos2(full.min.x, full.min.y + 6.0), full.max);
        let painter = ui.painter();
        let r = CornerRadius { nw: crate::tokens::RADIUS_LG as u8, ne: crate::tokens::RADIUS_LG as u8, sw: 0, se: 0 };
        if is_active {
            painter.rect_filled(rect, r, ui.visuals().panel_fill);
            paint_feet(painter, rect, ui.visuals().panel_fill);
        } else if hovered {
            painter.rect_filled(rect.shrink2(vec2(2.0, 3.0)), crate::tokens::RADIUS_MD, crate::tokens::colors(ui.visuals()).subtle_hover);
        } else if i + 1 != active && i + 1 < tabs.len() {
            // vạch ngăn giữa các tab không hoạt động
            let x = rect.max.x - 0.5;
            painter.line_segment(
                [pos2(x, rect.min.y + 8.0), pos2(x, rect.max.y - 8.0)],
                Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
            );
        }

        let ir = Rect::from_center_size(pos2(rect.min.x + 18.0, rect.center().y), vec2(16.0, 16.0));
        let mut text_x = rect.min.x + 12.0;
        match &tab.icon {
            TabIcon::None => {}
            TabIcon::Folder => {
                icons::folder(ui, ir);
                text_x = ir.max.x + 8.0;
            }
            TabIcon::Place(icon) => {
                icons::place(ui, ir, *icon);
                text_x = ir.max.x + 8.0;
            }
            TabIcon::Drive(kind) => {
                icons::paint_drive(painter, ir, *kind);
                text_x = ir.max.x + 8.0;
            }
            TabIcon::Line(icon, c) => {
                if !icons::paint_theme(ui, ir, icons::theme_names(*icon)) {
                    match c {
                        Some(c) => icons::paint(painter, ir, *icon, *c),
                        None => {
                            let fg = crate::tokens::colors(ui.visuals()).text_primary;
                            icons::paint_color(painter, ir, *icon, fg, ui.visuals().dark_mode)
                        }
                    }
                }
                text_x = ir.max.x + 8.0;
            }
            TabIcon::File(k, ext) => {
                icons::file(ui, ir, *k, ext);
                text_x = ir.max.x + 8.0;
            }
        }
        // nút × gọn 24 × 24 bo 4 (IconButton bản gọn)
        let close_rect = Rect::from_center_size(pos2(rect.max.x - 18.0, rect.center().y), vec2(24.0, 24.0));
        let text_rect = Rect::from_min_max(pos2(text_x, rect.min.y), pos2(close_rect.min.x - 2.0, rect.max.y));
        let col = if is_active { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
        let galley = painter.layout_no_wrap(tab.title.to_string(), egui::TextStyle::Body.resolve(ui.style()), col);
        let gy = rect.center().y - galley.size().y / 2.0;
        // mờ dần ở cuối nếu tên quá dài
        painter.with_clip_rect(text_rect).galley(pos2(text_rect.min.x, gy), galley, col);

        let cresp = ui.interact(close_rect, ui.scope_id().with(("w11ui_tab_close", i)), Sense::click());
        let hot = hovered || (cresp.hovered() && ui.ctx().dragged_id().is_none());
        if tab.modified && !(closable && hot) {
            ui.painter().circle_filled(close_rect.center(), 3.5, ui.visuals().text_color());
        } else if closable && (is_active || hot) {
            if cresp.hovered() {
                ui.painter().rect_filled(close_rect, crate::tokens::RADIUS_SM, crate::tokens::colors(ui.visuals()).subtle_hover);
            }
            icons::paint(ui.painter(), Rect::from_center_size(close_rect.center(), vec2(10.0, 10.0)), Icon::Close, ui.visuals().text_color());
        }
        if closable && (cresp.clicked() || resp.middle_clicked()) {
            ev.push(TabEvent::Close(i));
        } else if resp.clicked() || resp.drag_started() {
            ev.push(TabEvent::Select(i));
        }
        if let Some(tip) = tab.tooltip {
            resp.on_hover_text(tip);
        }
        let _ = cresp.on_hover_text(t!("w11ui.close_tab").as_ref());
    }

    // Tab từ cửa sổ khác đang bay tới: vạch chỗ chèn
    let mut insert_at = None;
    if let Some(x) = drop_x {
        let idx = rects.iter().position(|r| x < r.center().x).unwrap_or(rects.len());
        let lx = if idx < rects.len() { rects[idx].min.x } else { rects.last().map_or(start.x, |r| r.max.x) };
        let top = rects.first().map_or(start.y, |r| r.min.y) + 8.0;
        let accent = ui.visuals().selection.stroke.color;
        ui.painter().line_segment([pos2(lx, top), pos2(lx, top + h - 12.0)], Stroke::new(3.0, accent));
        insert_at = Some(idx);
    }

    // Đổi chỗ khi kéo ngang qua tab khác
    if ev.iter().any(|e| matches!(e, TabEvent::DragOut(_))) {
        // đã tách ra, không đổi chỗ nữa
    } else if let (Some(from), Some(p)) = (dragging, pointer) {
        if p.y <= rects.first().map_or(0.0, |r| r.max.y) + 20.0 {
            if let Some(to) = rects.iter().position(|r| p.x >= r.min.x && p.x < r.max.x) {
                if to != from {
                    ev.push(TabEvent::Move(from, to));
                    ui.ctx().data_mut(|d| d.insert_temp(drag_id, to));
                }
            }
        }
    }
    // "Bóng" tab đi theo con trỏ khi kéo xuống dưới thanh tab
    if let (Some((i, full)), Some(p)) = (ghost, pointer) {
        if p.y > full.max.y + 8.0 {
            let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("w11ui_tab_ghost"));
            let painter = ui.ctx().layer_painter(layer);
            let r = Rect::from_min_size(p + vec2(-tab_w / 2.0, -14.0), vec2(tab_w, 30.0));
            painter.rect_filled(r, 6.0, ui.visuals().panel_fill.gamma_multiply(0.92));
            painter.rect_stroke(r, 6.0, Stroke::new(1.0, ui.visuals().selection.stroke.color), egui::StrokeKind::Inside);
            painter.text(
                r.left_center() + vec2(12.0, 0.0),
                egui::Align2::LEFT_CENTER,
                tabs[i].title,
                egui::TextStyle::Body.resolve(ui.style()),
                ui.visuals().text_color(),
            );
        }
    }

    // nút "+"
    let (full, resp) = ui.allocate_exact_size(vec2(plus_w, h), Sense::click());
    let rect = Rect::from_center_size(pos2(full.center().x, full.center().y + 3.0), vec2(30.0, 28.0));
    if resp.hovered() {
        ui.painter().rect_filled(rect, crate::tokens::RADIUS_MD, crate::tokens::colors(ui.visuals()).subtle_hover);
    }
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(14.0, 14.0)), Icon::Plus, ui.visuals().text_color());
    if resp.on_hover_text(t!("w11ui.new_tab").as_ref()).clicked() {
        ev.push(TabEvent::New);
    }
    let rect = Rect::from_min_max(start, pos2(full.max.x, start.y + h));
    StripOut { events: ev, rect, insert_at }
}

/// Hai "chân" bo cong ở góc dưới của tab đang chọn (như Windows 11 / Chrome): tab loe ra
/// nối mềm vào phần nội dung bên dưới.
fn paint_feet(painter: &egui::Painter, rect: Rect, fill: egui::Color32) {
    const R: f32 = crate::tokens::RADIUS_LG;
    const N: usize = 10;
    let y = rect.max.y;
    for (x, dir) in [(rect.min.x, -1.0f32), (rect.max.x, 1.0f32)] {
        // cung tròn tâm (x + dir*R, y - R), đi từ (x, y - R) xuống (x + dir*R, y)
        let c = pos2(x + dir * R, y - R);
        let arc: Vec<egui::Pos2> = (0..=N)
            .map(|k| {
                let a = std::f32::consts::FRAC_PI_2 * k as f32 / N as f32;
                pos2(c.x - dir * R * a.cos(), c.y + R * a.sin())
            })
            .collect();
        // quạt tam giác từ góc (x, y) tới các điểm trên cung
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(pos2(x, y), fill);
        for p in &arc {
            mesh.colored_vertex(*p, fill);
        }
        for k in 1..=N as u32 {
            mesh.add_triangle(0, k, k + 1);
        }
        painter.add(egui::Shape::mesh(mesh));
        // viền mảnh cùng màu dọc cung cho mịn (khử răng cưa)
        painter.add(egui::Shape::line(arc, Stroke::new(1.0, fill)));
    }
}
