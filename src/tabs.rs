//! Thanh tab kiểu Windows 11 — đặt trong `chrome::title_bar`.

use egui::{pos2, vec2, Color32, CornerRadius, Rect, Sense, Stroke, Ui};
use rust_i18n::t;

use crate::chrome;
use crate::icons::{self, FileKind, Icon};

pub enum TabIcon {
    None,
    Folder,
    /// Icon nét, kèm màu (None = màu chữ).
    Line(Icon, Option<Color32>),
    File(FileKind, String),
}

pub struct Tab<'a> {
    pub title: &'a str,
    pub tooltip: Option<&'a str>,
    pub icon: TabIcon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabEvent {
    Select(usize),
    Close(usize),
    New,
    /// Kéo ngang để đổi chỗ: (từ, đến).
    Move(usize, usize),
    /// Tab được thả ra ngoài cửa sổ (hoặc kéo xa xuống dưới thanh tab).
    DragOut(usize),
}

/// Vẽ dãy tab + nút "+". `min_drag` = chừa tối thiểu bao nhiêu px cho vùng kéo cửa sổ.
pub fn tab_strip(ui: &mut Ui, tabs: &[Tab<'_>], active: usize, min_drag: f32) -> Vec<TabEvent> {
    let mut ev = vec![];
    let h = chrome::BAR_HEIGHT;
    let plus_w = 40.0;
    let room = ui.available_width() - chrome::CONTROLS_WIDTH - min_drag - plus_w;
    let tab_w = (room / tabs.len().max(1) as f32).clamp(72.0, 240.0);
    let closable = tabs.len() > 1;
    let dark = ui.visuals().dark_mode;
    let drag_id = egui::Id::unique("w11ui_tab_drag");
    let dragging: Option<usize> = ui.ctx().data(|d| d.get_temp(drag_id));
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
        if resp.drag_stopped() {
            ui.ctx().data_mut(|d| d.remove::<usize>(drag_id));
            let screen = ui.ctx().content_rect();
            if let Some(p) = pointer {
                if !screen.contains(p) || p.y > full.max.y + 60.0 {
                    ev.push(TabEvent::DragOut(dragging.unwrap_or(i)));
                }
            }
        }
        if dragging == Some(i) && resp.dragged() {
            ghost = Some((i, full));
        }
        let rect = Rect::from_min_max(pos2(full.min.x, full.min.y + 6.0), full.max);
        let painter = ui.painter();
        let r = CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 };
        if is_active {
            painter.rect_filled(rect, r, ui.visuals().panel_fill);
        } else if resp.hovered() {
            painter.rect_filled(rect.shrink2(vec2(2.0, 3.0)), 6.0, ui.visuals().widgets.hovered.weak_bg_fill);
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
                icons::paint_folder(painter, ir);
                text_x = ir.max.x + 8.0;
            }
            TabIcon::Line(icon, c) => {
                icons::paint(painter, ir, *icon, c.unwrap_or(ui.visuals().text_color()));
                text_x = ir.max.x + 8.0;
            }
            TabIcon::File(k, ext) => {
                icons::paint_file(painter, ir, *k, ext, dark);
                text_x = ir.max.x + 8.0;
            }
        }
        let close_rect = Rect::from_center_size(pos2(rect.max.x - 16.0, rect.center().y), vec2(22.0, 22.0));
        let text_rect = Rect::from_min_max(pos2(text_x, rect.min.y), pos2(close_rect.min.x - 2.0, rect.max.y));
        let col = if is_active { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
        let galley = painter.layout_no_wrap(tab.title.to_string(), egui::TextStyle::Body.resolve(ui.style()), col);
        let gy = rect.center().y - galley.size().y / 2.0;
        // mờ dần ở cuối nếu tên quá dài
        painter.with_clip_rect(text_rect).galley(pos2(text_rect.min.x, gy), galley, col);

        let cresp = ui.interact(close_rect, ui.scope_id().with(("w11ui_tab_close", i)), Sense::click());
        if closable && (is_active || resp.hovered() || cresp.hovered()) {
            if cresp.hovered() {
                ui.painter().rect_filled(close_rect, 4.0, ui.visuals().widgets.hovered.weak_bg_fill);
            }
            icons::paint(ui.painter(), close_rect.shrink(6.0), Icon::Close, ui.visuals().text_color());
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

    // Đổi chỗ khi kéo ngang qua tab khác
    if let (Some(from), Some(p)) = (dragging, pointer) {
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
        ui.painter().rect_filled(rect, 5.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(14.0, 14.0)), Icon::Plus, ui.visuals().text_color());
    if resp.on_hover_text(t!("w11ui.new_tab").as_ref()).clicked() {
        ev.push(TabEvent::New);
    }
    ev
}
