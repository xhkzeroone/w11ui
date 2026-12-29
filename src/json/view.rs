//! Cây JSON thu / mở, ảo hoá: chỉ các hàng đang hiện được dựng mỗi khung hình, nên tài liệu hàng
//! triệu nút vẫn cuộn mượt. Mỗi hàng: mũi tên, key (hoặc số thứ tự), giá trị có màu, số phần tử
//! (`{12}`, `[128]`), khi thu thì có thêm bản xem trước.
//!
//! App giữ một [`TreeState`] cho mỗi tab (nút mở, nút chọn, ô đang sửa) và gọi [`show`]; widget
//! trả các [`Event`] (chọn, sửa xong, kéo thả, xoá, mở liên kết). Menu chuột phải do app vẽ qua
//! tham số `menu`. Gợi ý theo giá trị (ô màu, ngày giờ, liên kết) do app cho qua [`Look::hint`].

use std::collections::HashMap;

use egui::text::LayoutJob;
use egui::{Color32, FontId, Id, Key, Rect, Sense, Stroke, TextFormat, Ui, pos2, vec2};

use super::highlight::Palette;
use super::{Doc, Kind};

/// Các nút đang mở (bitset theo chỉ số nút) và hàng đang hiện.
#[derive(Clone, Default)]
pub struct TreeState {
    open: Vec<u64>,
    rows: Vec<u32>,
    dirty: bool,
    pub selected: Option<u32>,
    /// Cuộn tới nút này (đã mở các cha) ở khung hình sau.
    pub reveal: Option<u32>,
    pub editing: Option<Editing>,
    /// Bề rộng nội dung lớn nhất đã thấy (cho thanh cuộn ngang).
    width: f32,
    /// Lấy focus bàn phím ở khung hình sau.
    pub focus: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Key,
    Value,
}

#[derive(Clone, Debug)]
pub struct Editing {
    pub node: u32,
    pub part: Part,
    pub text: String,
    started: bool,
}

impl Editing {
    pub fn new(node: u32, part: Part, text: String) -> Editing {
        Editing { node, part, text, started: false }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Before,
    After,
    Into,
}

#[derive(Clone, Debug)]
pub enum Event {
    Selected(u32),
    /// Enter / nhấp đúp vào nút (sau khi đã bắt đầu sửa thì là [`Event::Commit`]).
    Commit { node: u32, part: Part, text: String },
    /// Kéo `node` thả vào cạnh / trong `target`.
    Move { node: u32, target: u32, place: Place },
    /// Phím Delete trên nút đang chọn.
    Delete(u32),
    /// Phím Insert / Ctrl+Enter: thêm phần tử sau nút đang chọn.
    Insert(u32),
    /// Ctrl+bấm vào liên kết.
    Link(String),
    /// F2 / Enter / nhấp đúp: app quyết định có cho sửa không (đặt [`TreeState::editing`]).
    StartEdit(u32, Part),
}

/// Gợi ý cạnh giá trị.
#[derive(Clone, Debug, Default)]
pub struct Hint {
    /// Ô màu trước giá trị.
    pub color: Option<Color32>,
    /// Chữ phụ sau giá trị (vd. ngày giờ của timestamp).
    pub note: Option<String>,
    /// Giá trị là liên kết (Ctrl+bấm để mở).
    pub link: Option<String>,
}

/// Một vấn đề gắn với nút (lỗi schema…): gạch chân và tooltip.
#[derive(Clone, Debug)]
pub struct Mark {
    pub message: String,
    pub on_key: bool,
    pub warning: bool,
}

/// Gợi ý theo giá trị của một nút (app cho).
pub type HintFn<'a> = &'a dyn Fn(&Doc, u32) -> Option<Hint>;

pub struct Look<'a> {
    pub font: FontId,
    pub pal: Palette,
    /// Kết quả tìm (đã sắp xếp tăng dần) và kết quả đang chọn.
    pub hits: &'a [u32],
    pub current_hit: Option<u32>,
    pub marks: Option<&'a HashMap<u32, Vec<Mark>>>,
    pub editable: bool,
    pub hint: Option<HintFn<'a>>,
    /// Chữ "Liên kết: Ctrl+bấm để mở" (đã dịch).
    pub link_tip: &'a str,
}

impl<'a> Look<'a> {
    pub fn new(font: FontId, dark: bool) -> Look<'a> {
        Look {
            font,
            pal: Palette::new(dark),
            hits: &[],
            current_hit: None,
            marks: None,
            editable: false,
            hint: None,
            link_tip: "",
        }
    }
}

impl TreeState {
    /// Mở sẵn tới độ sâu `depth` (tài liệu rất lớn: chỉ gốc).
    pub fn new(doc: &Doc, depth: usize) -> TreeState {
        let mut s = TreeState { dirty: true, ..Default::default() };
        let depth = if doc.len() > 200_000 { depth.min(1) } else { depth };
        s.expand_to_depth(doc, depth);
        if !doc.is_empty() {
            s.selected = Some(0);
        }
        s
    }

    fn ensure(&mut self, doc: &Doc) {
        let words = doc.len().div_ceil(64);
        if self.open.len() != words {
            self.open.resize(words, 0);
        }
    }

    pub fn is_open(&self, i: u32) -> bool {
        self.open.get(i as usize / 64).is_some_and(|w| w & (1 << (i % 64)) != 0)
    }

    pub fn set_open(&mut self, i: u32, on: bool) {
        let w = i as usize / 64;
        if w >= self.open.len() {
            self.open.resize(w + 1, 0);
        }
        if on {
            self.open[w] |= 1 << (i % 64);
        } else {
            self.open[w] &= !(1 << (i % 64));
        }
        self.dirty = true;
    }

    pub fn toggle(&mut self, i: u32) {
        let o = self.is_open(i);
        self.set_open(i, !o);
    }

    pub fn expand_all(&mut self, doc: &Doc) {
        self.open = vec![u64::MAX; doc.len().div_ceil(64)];
        self.dirty = true;
    }

    /// Thu hết, chỉ gốc mở.
    pub fn collapse_all(&mut self, doc: &Doc) {
        self.open = vec![0; doc.len().div_ceil(64)];
        if !doc.is_empty() {
            self.set_open(0, true);
        }
        if let Some(s) = self.selected
            && s != 0 && doc.parent(s).is_some_and(|p| p != 0) {
                // lên tới con của gốc
                let top = doc.ancestors(s).filter(|&a| a != 0).last().unwrap_or(s);
                self.selected = Some(top);
            }
        self.dirty = true;
    }

    /// Mở các nút có độ sâu nhỏ hơn `depth`, thu phần còn lại.
    pub fn expand_to_depth(&mut self, doc: &Doc, depth: usize) {
        self.open = vec![0; doc.len().div_ceil(64)];
        for (i, n) in doc.nodes.iter().enumerate() {
            if (n.depth as usize) < depth.max(1) && n.kind.is_container() {
                self.open[i / 64] |= 1 << (i % 64);
            }
        }
        self.dirty = true;
    }

    /// Mở các cha của `i`, chọn nó và cuộn tới.
    pub fn reveal(&mut self, doc: &Doc, i: u32) {
        if i as usize >= doc.len() {
            return;
        }
        let anc: Vec<u32> = doc.ancestors(i).collect();
        for a in anc {
            if !self.is_open(a) {
                self.set_open(a, true);
            }
        }
        self.selected = Some(i);
        self.reveal = Some(i);
    }

    /// Sau khi parse lại: giữ nút mở và nút chọn theo đường dẫn (JSON Pointer).
    pub fn remap(&mut self, old: &Doc, new: &Doc) {
        let mut opened = vec![];
        let mut all = true;
        for (i, n) in old.nodes.iter().enumerate() {
            if n.kind.is_container() {
                if self.is_open(i as u32) {
                    opened.push(i as u32);
                } else {
                    all = false;
                }
            }
        }
        let sel = self.selected.filter(|s| (*s as usize) < old.len()).map(|s| old.pointer(s));
        let edit = self.editing.take();
        if all && !opened.is_empty() {
            self.expand_all(new);
        } else {
            self.open = vec![0; new.len().div_ceil(64)];
            if opened.len() > 50_000 {
                // nhiều quá: theo độ sâu và vị trí
                for &o in &opened {
                    if (o as usize) < new.len() && new.nodes[o as usize].kind.is_container() {
                        self.set_open(o, true);
                    }
                }
            } else {
                for &o in &opened {
                    if let Some(n) = new.resolve_pointer(&old.pointer(o)) {
                        self.set_open(n, true);
                    }
                }
            }
            if !new.is_empty() {
                self.set_open(0, true);
            }
        }
        self.selected = sel.and_then(|p| {
            // nút đã xoá: lên cha gần nhất còn lại
            let mut p = p;
            loop {
                if let Some(n) = new.resolve_pointer(&p) {
                    return Some(n);
                }
                match p.rfind('/') {
                    Some(k) => p.truncate(k),
                    None => return (!new.is_empty()).then_some(0),
                }
            }
        });
        let _ = edit;
        self.dirty = true;
    }

    /// Các hàng đang hiện (chỉ số nút, tăng dần).
    pub fn rows(&mut self, doc: &Doc) -> &[u32] {
        self.ensure(doc);
        if self.dirty {
            self.dirty = false;
            self.rows.clear();
            let mut i = 0u32;
            let n = doc.len() as u32;
            // JSON Lines: không hiện gốc ảo
            if doc.lines && n > 0 {
                i = 1;
            }
            while i < n {
                self.rows.push(i);
                let node = &doc.nodes[i as usize];
                if node.kind.is_container() && !self.is_open(i) {
                    i = node.next;
                } else {
                    i += 1;
                }
            }
            self.width = 0.0;
        }
        &self.rows
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }
}

fn fmt(font: &FontId, color: Color32) -> TextFormat {
    TextFormat { font_id: font.clone(), color, ..Default::default() }
}

/// Chữ giá trị lá để hiện trên một dòng (chuỗi dài bị cắt, xuống dòng thành ↵).
pub fn short_value(doc: &Doc, i: u32, max: usize) -> String {
    let raw = doc.raw(i);
    let mut s = String::with_capacity(raw.len().min(max + 8));
    for (n, c) in raw.chars().enumerate() {
        if n >= max {
            s.push('…');
            break;
        }
        match c {
            '\n' => s.push('↵'),
            '\r' | '\t' => s.push(' '),
            c => s.push(c),
        }
    }
    s
}

/// Bản xem trước của object / mảng đang thu: `{ id: 1, name: "Lan", … }`.
pub fn preview(doc: &Doc, i: u32, max: usize) -> String {
    let obj = doc.kind(i) == Kind::Obj;
    if doc.node(i).len == 0 {
        return (if obj { "{}" } else { "[]" }).to_string();
    }
    let mut s = String::from(if obj { "{ " } else { "[ " });
    let mut first = true;
    for c in doc.children(i) {
        if s.chars().count() > max {
            s.push_str(", …");
            break;
        }
        if !first {
            s.push_str(", ");
        }
        first = false;
        if obj
            && let Some(k) = doc.key(c) {
                s.push_str(&k);
                s.push_str(": ");
            }
        match doc.kind(c) {
            Kind::Obj => s.push_str(if doc.node(c).len == 0 { "{}" } else { "{…}" }),
            Kind::Arr => s.push_str(if doc.node(c).len == 0 { "[]" } else { "[…]" }),
            _ => s.push_str(&short_value(doc, c, 24)),
        }
    }
    s.push_str(if obj { " }" } else { " ]" });
    s
}

#[derive(Clone, Copy)]
struct DragNode(u32);

/// Vẽ cây. `menu`: nội dung menu chuột phải của một nút (dùng `ctxmenu`).
pub fn show(
    ui: &mut Ui,
    id: Id,
    doc: &Doc,
    st: &mut TreeState,
    look: &Look,
    menu: &mut dyn FnMut(&mut Ui, u32),
) -> Vec<Event> {
    let mut ev = vec![];
    if doc.is_empty() {
        return ev;
    }
    let font = look.font.clone();
    let row_h = (ui.fonts_mut(|f| f.row_height(&font)) + 6.0).max(crate::tokens::CONTROL_H_COMPACT).round();
    let char_w = ui.fonts_mut(|f| f.glyph_width(&font, '0'));
    let indent = crate::tokens::INDENT_TREE;
    let c = crate::tokens::colors(ui.visuals());

    // phím: khi cây có focus
    let has_focus = ui.memory(|m| m.has_focus(id));
    if st.focus {
        st.focus = false;
        ui.memory_mut(|m| m.request_focus(id));
    }
    if has_focus && st.editing.is_none() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                id,
                egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: false },
            )
        });
        keys(ui, doc, st, &mut ev, (ui.available_height() / row_h).max(1.0) as usize);
    }

    // cuộn tới nút cần hiện
    let mut scroll_to: Option<f32> = None;
    let view_h = ui.available_height();
    if let Some(r) = st.reveal.take() {
        let rows = st.rows(doc);
        let target = rows.binary_search(&r).ok();
        if let Some(k) = target {
            scroll_to = Some(k as f32 * row_h);
        }
    }
    let mut area = egui::ScrollArea::both().auto_shrink(false).id_salt(id.with("scroll"));
    if let Some(y) = scroll_to {
        // hàng nằm trong khung đang thấy thì không cuộn
        let cur = egui::scroll_area::State::load(ui.ctx(), ui.make_persistent_id(id.with("scroll")))
            .map(|s| s.clamped_offset().y);
        let visible = cur.is_some_and(|o| y >= o && y + row_h <= o + view_h - row_h);
        if !visible {
            area = area.vertical_scroll_offset((y - view_h / 3.0).max(0.0));
        }
    }
    // hàng đang hiện: mượn ra khỏi st (không chép, có thể hàng triệu)
    st.rows(doc);
    let rows = std::mem::take(&mut st.rows);
    let outer = ui.available_rect_before_wrap();
    let width_seen = st.width;
    let mut max_w: f32 = width_seen;
    let mut bg_resp: Option<egui::Response> = None;
    let rows_len = rows.len();
    area.show_rows(ui, row_h, rows_len, |ui, range| {
        let full_w = ui.available_width().max(width_seen);
        ui.set_min_width(full_w);
        let left = ui.min_rect().left();
        for ri in range {
            let i = rows[ri];
            let n = *doc.node(i);
            let (rect, resp) = ui.allocate_exact_size(vec2(full_w, row_h), Sense::click_and_drag());
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let selected = st.selected == Some(i);
            let fill_r = crate::tokens::row_fill_rect(rect);
            let is_hit = look.hits.binary_search(&i).is_ok();
            if selected {
                ui.painter().rect_filled(fill_r, crate::tokens::RADIUS_SM, c.accent_tint);
            } else if resp.hovered() && !ui.ctx().dragged_id().is_some_and(|d| d != resp.id) {
                ui.painter().rect_filled(fill_r, crate::tokens::RADIUS_SM, c.subtle_hover);
            }
            // search hits: a light warning tint; the selected row keeps only the selection fill
            // (going to a hit selects it), so the accent_tint stays readable
            if is_hit && !selected {
                let strong = look.current_hit == Some(i);
                let w = c.warning.gamma_multiply(if strong { 0.32 } else { 0.18 });
                ui.painter().rect_filled(fill_r, crate::tokens::RADIUS_SM, w);
            }
            let depth = if doc.lines { n.depth.saturating_sub(1) } else { n.depth } as f32;
            let x0 = left + 8.0 + depth * indent;
            let cy = rect.center().y;
            let container = n.kind.is_container() && n.len > 0;
            let open = container && st.is_open(i);
            // mũi tên 10, cách chữ 6
            let chev = Rect::from_center_size(pos2(x0 + 5.0, cy), vec2(10.0, 10.0));
            if container {
                let ic = if open { crate::icons::Icon::ChevronDown } else { crate::icons::Icon::ChevronRight };
                crate::icons::paint(ui.painter(), chev, ic, c.text_secondary);
            }
            let tx = x0 + 16.0;
            // key / số thứ tự
            let mut job = LayoutJob::default();
            let key = doc.key(i);
            let key_len_chars;
            match &key {
                Some(k) => {
                    job.append(k, 0.0, fmt(&font, look.pal.key));
                    key_len_chars = k.chars().count();
                }
                None => {
                    let t = if doc.lines {
                        format!("{}", n.idx + 1)
                    } else if n.parent == super::NONE {
                        "$".to_string()
                    } else {
                        n.idx.to_string()
                    };
                    key_len_chars = t.chars().count();
                    job.append(&t, 0.0, fmt(&font, look.pal.meta));
                }
            }
            job.append(": ", 0.0, fmt(&font, look.pal.punct));
            let value_x = tx + (key_len_chars + 2) as f32 * char_w;
            let hint = if n.kind.is_container() { None } else { look.hint.and_then(|h| h(doc, i)) };
            let swatch = hint.as_ref().and_then(|h| h.color);
            if swatch.is_some() {
                job.append("   ", 0.0, fmt(&font, look.pal.punct));
            }
            let value_start_chars = key_len_chars + 2 + if swatch.is_some() { 3 } else { 0 };
            let mut value_chars = 0;
            match n.kind {
                Kind::Obj | Kind::Arr => {
                    let (o, cl) = if n.kind == Kind::Obj { ('{', '}') } else { ('[', ']') };
                    let t = format!("{o}{}{cl}", n.len);
                    job.append(&t, 0.0, fmt(&font, look.pal.meta));
                    if !open && n.len > 0 {
                        job.append("  ", 0.0, fmt(&font, look.pal.meta));
                        job.append(&preview(doc, i, 80), 0.0, fmt(&font, look.pal.meta));
                    }
                }
                k => {
                    let col = match k {
                        Kind::Str => look.pal.str,
                        Kind::Num => look.pal.num,
                        Kind::Bool => look.pal.bool,
                        _ => look.pal.null,
                    };
                    let t = short_value(doc, i, 400);
                    value_chars = t.chars().count();
                    let mut f = fmt(&font, col);
                    if hint.as_ref().is_some_and(|h| h.link.is_some()) && resp.hovered() && ui.input(|i| i.modifiers.command) {
                        f.underline = Stroke::new(1.0, col);
                    }
                    job.append(&t, 0.0, f);
                    if let Some(note) = hint.as_ref().and_then(|h| h.note.as_ref()) {
                        job.append("   ", 0.0, fmt(&font, look.pal.meta));
                        job.append(note, 0.0, fmt(&font, look.pal.meta));
                    }
                }
            }
            let galley = ui.fonts_mut(|f| f.layout_job(job));
            let gw = galley.size().x;
            let ty = cy - galley.size().y / 2.0;
            ui.painter().galley(pos2(tx, ty), galley, Color32::WHITE);
            max_w = max_w.max(tx - left + gw + 24.0);
            if let Some(col) = swatch {
                let r = Rect::from_center_size(pos2(value_x + char_w * 1.0, cy), vec2(12.0, 12.0));
                ui.painter().rect_filled(r, 2.0, col);
                ui.painter().rect_stroke(r, 2.0, Stroke::new(1.0, c.stroke_divider), egui::StrokeKind::Inside);
            }
            // vấn đề: gạch chân lượn sóng
            if let Some(ms) = look.marks.and_then(|m| m.get(&i)) {
                let on_key = ms.iter().all(|m| m.on_key);
                let warn = ms.iter().all(|m| m.warning);
                let col = if warn { c.warning } else { c.danger };
                let (a, b) = if on_key {
                    (tx, tx + key_len_chars as f32 * char_w)
                } else {
                    let vs = tx + value_start_chars as f32 * char_w;
                    let vl = if n.kind.is_container() { 4 } else { value_chars.max(1) };
                    (vs, vs + vl as f32 * char_w)
                };
                squiggle(ui.painter(), a, b, ty + galley_h(&font, ui) - 1.0, col);
                let tip = ms.iter().map(|m| m.message.as_str()).collect::<Vec<_>>().join("\n");
                resp.clone().on_hover_text(tip);
            }
            // liên kết
            if let Some(link) = hint.as_ref().and_then(|h| h.link.clone()) {
                let vs = tx + value_start_chars as f32 * char_w;
                let vr = Rect::from_min_max(pos2(vs, rect.top()), pos2(vs + value_chars as f32 * char_w, rect.bottom()));
                if resp.hovered() && ui.rect_contains_pointer(vr) {
                    let cmd = ui.input(|i| i.modifiers.command);
                    if cmd {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if !look.link_tip.is_empty() {
                        resp.clone().on_hover_text(look.link_tip);
                    }
                    if resp.clicked() && cmd {
                        ev.push(Event::Link(link));
                        continue;
                    }
                }
            }

            // ô đang sửa
            if let Some(ed) = st.editing.as_mut().filter(|e| e.node == i) {
                let x = match ed.part {
                    Part::Key => tx,
                    Part::Value => value_x,
                };
                let er = Rect::from_min_max(pos2(x - 4.0, rect.top() + 1.0), pos2(rect.right().max(x + 200.0) - 8.0, rect.bottom() - 1.0));
                let te_id = id.with(("edit", i, ed.part == Part::Key));
                let out = ui.put(
                    er,
                    egui::TextEdit::singleline(&mut ed.text).id(te_id).font(font.clone()).margin(vec2(3.0, 2.0)),
                );
                if !ed.started {
                    ed.started = true;
                    out.request_focus();
                    // chọn hết chữ
                    if let Some(mut s) = egui::TextEdit::load_state(ui.ctx(), te_id) {
                        let all = egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(ed.text.chars().count()),
                        );
                        s.cursor.set_char_range(Some(all));
                        s.store(ui.ctx(), te_id);
                    }
                } else if ui.input(|i| i.key_pressed(Key::Escape)) {
                    st.editing = None;
                    st.focus = true;
                    continue;
                } else if out.lost_focus() {
                    let e = st.editing.take().unwrap();
                    ev.push(Event::Commit { node: e.node, part: e.part, text: e.text });
                    st.focus = true;
                    continue;
                }
                continue;
            }

            // chuột
            if resp.clicked() || resp.secondary_clicked() || resp.drag_started() {
                ui.memory_mut(|m| m.request_focus(id));
            }
            if resp.clicked() {
                let p = resp.interact_pointer_pos().unwrap_or_default();
                if container && p.x < chev.right() + 4.0 && p.x > chev.left() - 6.0 {
                    st.toggle(i);
                } else if st.selected != Some(i) {
                    st.selected = Some(i);
                    ev.push(Event::Selected(i));
                }
            }
            if resp.double_clicked() {
                let p = resp.interact_pointer_pos().unwrap_or_default();
                if p.x >= tx && p.x < value_x - char_w && key.is_some() {
                    ev.push(Event::StartEdit(i, Part::Key));
                } else if !n.kind.is_container() {
                    ev.push(Event::StartEdit(i, Part::Value));
                } else if container {
                    st.toggle(i);
                }
            }
            if resp.secondary_clicked() && st.selected != Some(i) {
                st.selected = Some(i);
                ev.push(Event::Selected(i));
            }
            resp.context_menu(|ui| menu(ui, i));

            // kéo thả
            if look.editable && n.parent != super::NONE {
                resp.dnd_set_drag_payload(DragNode(i));
            }
            if look.editable {
                if let Some(p) = resp.dnd_hover_payload::<DragNode>() {
                    let ok = !doc.is_within(i, p.0);
                    if ok {
                        let place = drop_place(doc, i, rect, ui.ctx().pointer_hover_pos().unwrap_or_default().y);
                        let stroke = Stroke::new(2.0, c.accent);
                        match place {
                            Place::Before => {
                                ui.painter().hline(tx..=rect.right() - 8.0, rect.top() + 1.0, stroke);
                            }
                            Place::After => {
                                ui.painter().hline(tx..=rect.right() - 8.0, rect.bottom() - 1.0, stroke);
                            }
                            Place::Into => {
                                ui.painter().rect_stroke(
                                    fill_r,
                                    crate::tokens::RADIUS_SM,
                                    stroke,
                                    egui::StrokeKind::Inside,
                                );
                            }
                        }
                    }
                }
                if let Some(p) = resp.dnd_release_payload::<DragNode>()
                    && !doc.is_within(i, p.0) {
                        let y = ui.ctx().pointer_interact_pos().unwrap_or_default().y;
                        let place = drop_place(doc, i, rect, y);
                        ev.push(Event::Move { node: p.0, target: i, place });
                    }
            }
        }
        // chỗ trống dưới các hàng: bấm vào để lấy focus
        let rest = ui.available_rect_before_wrap();
        if rest.height() > 0.0 {
            bg_resp = Some(ui.allocate_rect(rest, Sense::click()));
        }
    });
    if bg_resp.is_some_and(|r| r.clicked()) {
        ui.memory_mut(|m| m.request_focus(id));
    }
    st.width = max_w;
    if st.rows.is_empty() {
        st.rows = rows;
    }
    // để egui coi cây là một widget nhận focus
    let _ = ui.interact(outer, id, Sense::focusable_noninteractive());
    ev
}

fn galley_h(font: &FontId, ui: &Ui) -> f32 {
    ui.fonts_mut(|f| f.row_height(font))
}

fn drop_place(doc: &Doc, target: u32, rect: Rect, y: f32) -> Place {
    let f = ((y - rect.top()) / rect.height()).clamp(0.0, 1.0);
    let container = doc.kind(target).is_container();
    if doc.parent(target).is_none() {
        return Place::Into;
    }
    if container {
        if f < 0.25 {
            Place::Before
        } else if f > 0.75 {
            Place::After
        } else {
            Place::Into
        }
    } else if f < 0.5 {
        Place::Before
    } else {
        Place::After
    }
}

/// Gạch chân lượn sóng từ `a` tới `b` ở độ cao `y`.
pub fn squiggle(p: &egui::Painter, a: f32, b: f32, y: f32, col: Color32) {
    let mut pts = vec![];
    let mut x = a;
    let mut up = false;
    while x <= b {
        pts.push(pos2(x, if up { y - 1.5 } else { y + 0.5 }));
        x += 2.0;
        up = !up;
    }
    if pts.len() > 1 {
        p.add(egui::Shape::line(pts, Stroke::new(1.0, col)));
    }
}

fn keys(ui: &Ui, doc: &Doc, st: &mut TreeState, ev: &mut Vec<Event>, page: usize) {
    let (up, down, left, right, home, end, pgup, pgdn, enter, f2, del, space, ins, cmd) = ui.input(|i| {
        (
            i.key_pressed(Key::ArrowUp),
            i.key_pressed(Key::ArrowDown),
            i.key_pressed(Key::ArrowLeft),
            i.key_pressed(Key::ArrowRight),
            i.key_pressed(Key::Home),
            i.key_pressed(Key::End),
            i.key_pressed(Key::PageUp),
            i.key_pressed(Key::PageDown),
            i.key_pressed(Key::Enter),
            i.key_pressed(Key::F2),
            i.key_pressed(Key::Delete),
            i.key_pressed(Key::Space),
            i.key_pressed(Key::Insert),
            i.modifiers.command,
        )
    });
    st.rows(doc);
    let rows = std::mem::take(&mut st.rows);
    keys_on(doc, st, ev, page, &rows, (up, down, left, right, home, end, pgup, pgdn, enter, f2, del, space, ins, cmd));
    if st.rows.is_empty() && !st.dirty {
        st.rows = rows;
    }
}

type Keys = (bool, bool, bool, bool, bool, bool, bool, bool, bool, bool, bool, bool, bool, bool);

fn keys_on(doc: &Doc, st: &mut TreeState, ev: &mut Vec<Event>, page: usize, rows: &[u32], k: Keys) {
    let (up, down, left, right, home, end, pgup, pgdn, enter, f2, del, space, ins, cmd) = k;
    if rows.is_empty() {
        return;
    }
    let cur = st.selected.and_then(|s| rows.binary_search(&s).ok());
    let go = |k: usize, st: &mut TreeState, ev: &mut Vec<Event>| {
        let k = k.min(rows.len() - 1);
        st.selected = Some(rows[k]);
        st.reveal = Some(rows[k]);
        ev.push(Event::Selected(rows[k]));
    };
    let Some(k) = cur else {
        if up || down || home || end || pgup || pgdn {
            go(0, st, ev);
        }
        return;
    };
    let i = rows[k];
    let n = *doc.node(i);
    let container = n.kind.is_container() && n.len > 0;
    if up && k > 0 {
        go(k - 1, st, ev);
    } else if down {
        go(k + 1, st, ev);
    } else if home {
        go(0, st, ev);
    } else if end {
        go(rows.len() - 1, st, ev);
    } else if pgup {
        go(k.saturating_sub(page), st, ev);
    } else if pgdn {
        go(k + page, st, ev);
    } else if left {
        if container && st.is_open(i) {
            st.set_open(i, false);
        } else if let Some(p) = doc.parent(i).filter(|p| !(doc.lines && *p == 0)) {
            st.selected = Some(p);
            st.reveal = Some(p);
            ev.push(Event::Selected(p));
        }
    } else if right {
        if container && !st.is_open(i) {
            st.set_open(i, true);
        } else if container {
            go(k + 1, st, ev);
        }
    } else if space && container {
        st.toggle(i);
    } else if (enter && cmd) || ins {
        ev.push(Event::Insert(i));
    } else if enter || f2 {
        if n.kind.is_container() && !f2 {
            if container {
                st.toggle(i);
            }
        } else if f2 && n.kind.is_container() && n.key != super::NONE {
            ev.push(Event::StartEdit(i, Part::Key));
        } else if !n.kind.is_container() {
            ev.push(Event::StartEdit(i, Part::Value));
        }
    } else if del && n.parent != super::NONE {
        ev.push(Event::Delete(i));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_follow_open_state() {
        let d = Doc::parse_str(r#"{"a": {"x": 1, "y": [1, 2]}, "b": 2}"#).unwrap();
        let mut st = TreeState::new(&d, 1);
        assert_eq!(st.rows(&d).len(), 3); // gốc, a, b
        st.expand_all(&d);
        assert_eq!(st.rows(&d).len(), d.len());
        st.collapse_all(&d);
        assert_eq!(st.rows(&d).len(), 3);
        let y = d.member(d.member(0, "a").unwrap(), "y").unwrap();
        st.reveal(&d, d.child(y, 1).unwrap());
        assert_eq!(st.rows(&d).len(), d.len());
        // parse lại sau khi sửa: vẫn mở, vẫn chọn
        let d2 = Doc::parse_str(r#"{"a": {"x": 1, "y": [1, 2, 3]}, "b": 2}"#).unwrap();
        st.remap(&d, &d2);
        assert_eq!(st.rows(&d2).len(), d2.len());
        assert_eq!(st.selected.map(|s| d2.path(s)), Some("$.a.y[1]".into()));
        assert_eq!(preview(&d, d.member(0, "a").unwrap(), 80), "{ x: 1, y: […] }");
    }

    #[test]
    fn json_lines_hide_the_virtual_root() {
        let d = Doc::parse_str("{\"a\":1}\n{\"a\":2}\n").unwrap();
        let mut st = TreeState::new(&d, 1);
        assert_eq!(st.rows(&d), &[1, 3]);
    }
}
