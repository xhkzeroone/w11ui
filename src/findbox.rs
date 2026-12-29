//! FindBox: the floating find box of Notepad, at the top right of the area it searches,
//! instead of a bar across the whole window.
//!
//! One row: [› replace] [field (count at its right end)] [toggles] ↑ ↓ [⋯] ×, with an optional
//! replace row under it and a line for "not found" or an error. The app's options (match case,
//! regex, where to look…) are toggles shown on the box, next to the field; a ⋯ menu is only
//! for an app that has more than fits.
//!
//! ```ignore
//! let r = FindBox::new(id, &mut query, &mut focus)
//!     .count(label, false)
//!     .toggle(".*", "Regular expression", &mut regex)
//!     .toggle("Aa", "Match case", &mut case)
//!     .show(ctx, area);
//! if r.next { … } if r.close { … }
//! ```

use egui::{vec2, Align, Color32, Id, Key, Rect, RichText, TextEdit, Ui};
use rust_i18n::t;

use crate::icons::{self, Icon};
use crate::{ctxmenu, textinput, tokens};

/// Width of the box's content (the flyout inset comes on top); toggles make it wider.
pub const WIDTH: f32 = 380.0;

/// A compact toggle (24 high, text small): "on" is `subtle_selected` with no coloured stroke, as
/// every toggle (SegmentedControl). For a row of options such as the FindBox's.
pub fn chip(ui: &mut Ui, text: &str, on: bool, tip: &str) -> egui::Response {
    let font = egui::FontId::proportional(tokens::TEXT_SMALL);
    let g = ui.painter().layout_no_wrap(text.to_string(), font, ui.visuals().text_color());
    let w = chip_width(g.size().x);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, tokens::CONTROL_H_COMPACT), egui::Sense::click());
    if let Some(f) = icons::subtle_fill(ui, &resp, on) {
        ui.painter().rect_filled(rect, tokens::RADIUS_SM, f);
    }
    if resp.has_focus() {
        tokens::paint_focus(ui, rect, tokens::RADIUS_SM);
    }
    let col = if on { tokens::colors(ui.visuals()).text_strong } else { ui.visuals().text_color() };
    ui.painter().galley(rect.center() - g.size() / 2.0, g, col);
    resp.on_hover_text(tip)
}

fn chip_width(text_w: f32) -> f32 {
    (text_w + 16.0).max(tokens::CONTROL_H_COMPACT + 4.0)
}

type Menu<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

pub struct FindBox<'a> {
    id: Id,
    query: &'a mut String,
    focus: &'a mut bool,
    hint: Option<String>,
    count: Option<(String, bool)>,
    message: Option<(String, bool)>,
    replace: Option<(&'a mut bool, &'a mut String)>,
    toggles: Vec<(String, String, &'a mut bool)>,
    menu: Option<Menu<'a>>,
    width: f32,
}

/// What the user did in the box this frame.
#[derive(Default, Debug, Clone, Copy)]
pub struct FindResponse {
    /// The query changed.
    pub changed: bool,
    /// F3 / Enter / ↓.
    pub next: bool,
    /// Shift+F3 / Shift+Enter / ↑.
    pub prev: bool,
    /// × or Esc in the field.
    pub close: bool,
    pub replace_one: bool,
    pub replace_all: bool,
}

impl<'a> FindBox<'a> {
    /// `focus`: set it to put the cursor in the field (Ctrl+F); the box clears it.
    pub fn new(id: Id, query: &'a mut String, focus: &'a mut bool) -> Self {
        FindBox { id, query, focus, hint: None, count: None, message: None, replace: None, toggles: vec![], menu: None, width: WIDTH }
    }

    /// Hint in the empty field (default "Find").
    pub fn hint(mut self, s: impl Into<String>) -> Self {
        self.hint = Some(s.into());
        self
    }

    /// Small text at the right end of the field, such as "3/12"; `error` draws it in danger.
    pub fn count(mut self, s: impl Into<String>, error: bool) -> Self {
        let s = s.into();
        if !s.is_empty() {
            self.count = Some((s, error));
        }
        self
    }

    /// A line under the box: "not found", a bad pattern, "12 replaced"… `error` draws it in danger.
    pub fn message(mut self, s: impl Into<String>, error: bool) -> Self {
        self.message = Some((s.into(), error));
        self
    }

    /// Offer replace: the › toggle opens a second row with the replacement and two buttons.
    pub fn replace(mut self, open: &'a mut bool, with: &'a mut String) -> Self {
        self.replace = Some((open, with));
        self
    }

    /// An option shown on the box as a chip after the field (on = selected).
    pub fn toggle(mut self, label: impl Into<String>, tip: impl Into<String>, on: &'a mut bool) -> Self {
        self.toggles.push((label.into(), tip.into(), on));
        self
    }

    /// A ⋯ button with this menu (use `ctxmenu::check` items), for options that do not fit as toggles.
    pub fn menu(mut self, f: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.menu = Some(Box::new(f));
        self
    }

    /// Width of the content before toggles are added.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }

    /// Draws the box over the top right of `area` (12 from its right edge, 8 from its top).
    pub fn show(self, ctx: &egui::Context, area: Rect) -> FindResponse {
        let FindBox { id, query, focus, hint, count, message, mut replace, mut toggles, menu, width } = self;
        let mut r = FindResponse::default();
        let inset = tokens::INSET_FLYOUT as f32;
        // narrower when the area is narrow; the frame ends 12 from the area's right edge
        let font = egui::FontId::proportional(tokens::TEXT_SMALL);
        let text_w = |s: &str| ctx.fonts_mut(|f| f.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE).size().x);
        // toggles: chips 2 apart, 8 after the field
        let toggles_w = if toggles.is_empty() {
            0.0
        } else {
            toggles.iter().map(|(l, _, _)| chip_width(text_w(l))).sum::<f32>() + (toggles.len() - 1) as f32 * tokens::SPACE_2 + tokens::SPACE_8
        };
        let width = width + toggles_w;
        let w = width.min(area.width() - 2.0 * tokens::SPACE_12 - 2.0 * inset).max(200.0);
        let pos = egui::pos2(area.max.x - tokens::SPACE_12 - w - 2.0 * inset, area.min.y + tokens::SPACE_8);
        egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(pos).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(tokens::INSET_FLYOUT).show(ui, |ui| {
                ui.set_width(w);
                let c = tokens::colors(ui.visuals());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = tokens::SPACE_8;
                    let has_replace = replace.is_some();
                    if let Some((open, _)) = replace.as_mut() {
                        let arrow = if **open { Icon::ChevronDown } else { Icon::ChevronRight };
                        if icons::button(ui, arrow, &t!("w11ui.find.toggle_replace"), false).clicked() {
                            **open = !**open;
                        }
                    }
                    // the field takes what the toggles and the icon buttons (32, 2 apart) leave
                    let nb = if menu.is_some() { 4.0 } else { 3.0 };
                    let buttons = nb * tokens::ICON_BUTTON_W + (nb - 1.0) * tokens::SPACE_2 + tokens::SPACE_8 + toggles_w;
                    let toggle = if has_replace { tokens::ICON_BUTTON_W + tokens::SPACE_8 } else { 0.0 };
                    let field_w = (w - buttons - toggle).max(120.0);
                    let count_w = count.as_ref().map_or(0.0, |(s, _)| {
                        ui.fonts_mut(|f| f.layout_no_wrap(s.clone(), egui::FontId::proportional(tokens::TEXT_SMALL), Color32::WHITE).size().x)
                            + tokens::SPACE_8
                    });
                    let margin = egui::Margin { left: 8, right: (8.0 + count_w) as i8, top: 0, bottom: 0 };
                    let out = TextEdit::singleline(query)
                        .id(id.with("query"))
                        .hint_text(hint.unwrap_or_else(|| t!("w11ui.find.find").to_string()))
                        .margin(margin)
                        .desired_width(field_w - 8.0 - margin.right as f32)
                        .min_size(vec2(field_w, tokens::CONTROL_H))
                        .align(egui::Align2::LEFT_CENTER)
                        .show(ui);
                    textinput::field(ui, &out, query);
                    let q = out.response.response;
                    if let Some((s, err)) = &count {
                        let col = if *err { c.danger } else { c.text_secondary };
                        ui.painter().text(
                            egui::pos2(q.rect.max.x - tokens::SPACE_8, q.rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            s,
                            egui::FontId::proportional(tokens::TEXT_SMALL),
                            col,
                        );
                    }
                    if std::mem::take(focus) {
                        q.request_focus();
                    }
                    r.changed = q.changed();
                    if q.lost_focus() {
                        if ui.input(|i| i.key_pressed(Key::Enter)) {
                            if ui.input(|i| i.modifiers.shift) {
                                r.prev = true;
                            } else {
                                r.next = true;
                            }
                            *focus = true;
                        } else if ui.input(|i| i.key_pressed(Key::Escape)) {
                            r.close = true;
                        }
                    }
                    ui.spacing_mut().item_spacing.x = tokens::SPACE_2;
                    let n = toggles.len();
                    for (k, (label, tip, on)) in toggles.iter_mut().enumerate() {
                        if chip(ui, label, **on, tip).clicked() {
                            **on = !**on;
                            r.changed = true;
                        }
                        if k + 1 == n {
                            ui.add_space(tokens::SPACE_8 - tokens::SPACE_2);
                        }
                    }
                    if icons::button(ui, Icon::Up, &format!("{} (Shift+F3)", t!("w11ui.find.prev")), false).clicked() {
                        r.prev = true;
                    }
                    if icons::button(ui, Icon::Down, &format!("{} (F3)", t!("w11ui.find.next")), false).clicked() {
                        r.next = true;
                    }
                    if let Some(options) = menu {
                        let opt = icons::button(ui, Icon::More, &t!("w11ui.find.options"), false);
                        egui::Popup::menu(&opt).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                            ctxmenu::begin(ui);
                            options(ui);
                        });
                    }
                    if icons::button(ui, Icon::Close, &format!("{} (Esc)", t!("w11ui.find.close")), false).clicked() {
                        r.close = true;
                    }
                });
                if let Some((open, with)) = replace
                    && *open
                {
                    ui.horizontal(|ui| {
                        // under the field: the toggle (32) and the gap
                        ui.add_space(tokens::ICON_BUTTON_W);
                        // the buttons end on the same right edge as the row above
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = tokens::SPACE_8;
                            if ui.add(crate::button::standard(t!("w11ui.find.replace_all"))).clicked() {
                                r.replace_all = true;
                            }
                            if ui.add(crate::button::standard(t!("w11ui.find.replace_one"))).clicked() {
                                r.replace_one = true;
                            }
                            let out = TextEdit::singleline(with)
                                .id(id.with("with"))
                                .hint_text(t!("w11ui.find.replace_with").to_string())
                                .margin(egui::Margin::symmetric(8, 0))
                                .desired_width(ui.available_width() - 16.0)
                                .min_size(vec2(ui.available_width(), tokens::CONTROL_H))
                                .align(egui::Align2::LEFT_CENTER)
                                .show(ui);
                            textinput::field(ui, &out, with);
                        });
                    });
                }
                if let Some((s, err)) = message {
                    ui.add_space(tokens::SPACE_2);
                    let col = if err { c.danger } else { c.text_secondary };
                    ui.horizontal(|ui| {
                        ui.add_space(tokens::SPACE_4);
                        ui.add(egui::Label::new(RichText::new(s).size(tokens::TEXT_SMALL).color(col)).wrap());
                    });
                }
            });
        });
        r
    }
}
