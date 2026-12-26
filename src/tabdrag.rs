//! Kéo tab giữa các cửa sổ như Chrome: kéo tab ra khỏi thanh tab thì ảnh thu nhỏ của cửa sổ
//! đi theo con trỏ; thả vào thanh tab của cửa sổ khác (cùng app) thì tab gộp vào đó; thả ra
//! chỗ khác thì tab tách thành cửa sổ mới.
//!
//! App chỉ cần:
//! 1. Giữ một [`TabDrag`] (mỗi app một kiểu MIME riêng) và một [`Dnd`].
//! 2. Mỗi khung hình: gọi [`TabDrag::accept`], đưa từng sự kiện của [`Dnd::poll`] qua
//!    [`TabDrag::event`], gọi [`TabDrag::tick`].
//! 3. Vẽ thanh tab bằng [`crate::tabs::tab_strip_ex`] với `drop_x` = [`TabDrag::drop_x`],
//!    rồi gọi [`TabDrag::after_strip`]; `TabEvent::DragOut(i)` → [`TabDrag::begin`].
//! 4. Làm theo các [`Outcome`] trả về (nhận tab, bỏ tab, tách thành cửa sổ mới, đổi chỗ).
//!
//! Dữ liệu tab (`payload`) là chuỗi do app tự định nghĩa (đường dẫn thư mục, thư mục chứa
//! nội dung chưa lưu…). Không có Wayland DnD thì kéo ra luôn là tách cửa sổ mới.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{Context, Pos2, Rect};

use crate::dnd::{DragImage, Dnd, DndEvent};
use crate::tabs::StripOut;

type Shot = Arc<Mutex<Option<Arc<egui::ColorImage>>>>;

/// Việc app cần làm sau một bước kéo tab.
#[derive(Debug)]
pub enum Outcome {
    /// Một tab từ cửa sổ khác được thả vào đây: chèn tab dựng từ `payload` vào vị trí `at`.
    Received { at: usize, payload: String },
    /// Tab `id` được thả lại vào chính thanh tab của cửa sổ này: chuyển nó tới vị trí `to`
    /// (vị trí chèn tính trước khi bỏ tab ra; app tự trừ 1 nếu tab đứng trước `to`).
    Reorder { id: String, to: usize },
    /// Cửa sổ khác đã nhận tab `id`: bỏ nó khỏi cửa sổ này (hết tab thì đóng cửa sổ).
    Gone { id: String },
    /// Thả ra chỗ không nhận tab (hoặc không kéo được): mở tab `id` trong cửa sổ mới.
    /// `payload` là dữ liệu đã tạo lúc bắt đầu kéo, nếu có.
    Detach { id: String, payload: Option<String> },
}

pub struct TabDrag {
    mime: String,
    /// Tab đang được kéo (id, payload).
    dragging: Option<(String, String)>,
    dropped_on_self: bool,
    /// Chờ ảnh chụp cửa sổ trước khi bắt đầu kéo.
    wait: Option<(String, Shot, Instant)>,
    /// Ảnh chụp sẵn lúc vừa nhấn chuột lên thanh tab.
    shot: Option<Shot>,
    drop_x: Option<f32>,
    insert_at: Option<usize>,
    strip: Rect,
}

impl TabDrag {
    /// `mime`: kiểu riêng của app, ví dụ `application/x-fexplorer-tab`.
    pub fn new(mime: &str) -> Self {
        TabDrag {
            mime: mime.to_owned(),
            dragging: None,
            dropped_on_self: false,
            wait: None,
            shot: None,
            drop_x: None,
            insert_at: None,
            strip: Rect::NOTHING,
        }
    }

    /// Hoành độ (điểm egui) của tab từ cửa sổ khác đang lướt qua thanh tab: đưa cho `tab_strip_ex`.
    pub fn drop_x(&self) -> Option<f32> {
        self.drop_x
    }

    /// Có lần kéo tab nào đang diễn ra (do cửa sổ này khởi động) không.
    pub fn is_dragging(&self) -> bool {
        self.dragging.is_some() || self.wait.is_some()
    }

    /// Khai báo vùng nhận tab: cả thanh tiêu đề trừ các nút điều khiển. Gọi mỗi khung hình,
    /// trước khi đưa sự kiện qua [`TabDrag::event`].
    pub fn accept(&self, ctx: &Context, dnd: &Dnd) {
        if !self.strip.is_positive() {
            return;
        }
        let zoom = ctx.zoom_factor();
        let bar = Rect::from_min_max(
            egui::pos2(0.0, 0.0),
            egui::pos2(ctx.content_rect().width() - crate::chrome::controls_width(), bar_bottom()),
        );
        dnd.set_accept(&self.mime, Some(Rect::from_min_max(bar.min * zoom, bar.max * zoom)));
    }

    /// Gọi ngay sau khi vẽ thanh tab: nhớ vùng thanh tab, vị trí chèn, và chụp sẵn cửa sổ khi
    /// người dùng vừa nhấn chuột lên thanh tab (để ảnh kéo hiện ra ngay).
    pub fn after_strip(&mut self, ctx: &Context, out: &StripOut, dnd_ready: bool) {
        self.strip = out.rect;
        self.insert_at = out.insert_at;
        if dnd_ready
            && ctx.input(|i| i.pointer.primary_pressed())
            && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| self.strip.contains(p))
        {
            self.shot = Some(request_shot(ctx));
        }
    }

    /// Tab `id` vừa bị kéo ra khỏi thanh tab (`TabEvent::DragOut`). Không có Wayland DnD thì
    /// trả về [`Outcome::Detach`] ngay.
    pub fn begin(&mut self, ctx: &Context, dnd: Option<&Dnd>, id: String) -> Option<Outcome> {
        if dnd.is_none() {
            return Some(Outcome::Detach { id, payload: None });
        }
        let shot = self.shot.take().unwrap_or_else(|| request_shot(ctx));
        self.wait = Some((id, shot, Instant::now()));
        ctx.request_repaint();
        None
    }

    /// Gọi mỗi khung hình. Có ảnh chụp rồi (hoặc chờ quá lâu) thì bắt đầu kéo; `payload(id)`
    /// tạo dữ liệu của tab (`None` = tab không còn nữa).
    pub fn tick(&mut self, ctx: &Context, dnd: Option<&mut Dnd>, payload: impl FnOnce(&str) -> Option<String>) -> Option<Outcome> {
        // Đã thả chuột mà compositor chưa báo xong: không bắt người dùng chờ.
        // Không ai nhận -> tách ngay; có cửa sổ nhận (cửa sổ khác của app) -> chờ tối đa 7 giây.
        if self.dragging.is_some() {
            if let Some((t, accepted)) = dnd.as_ref().and_then(|d| d.drop_released()) {
                let limit = if accepted { Duration::from_secs(7) } else { Duration::from_millis(60) };
                if t >= limit && !self.dropped_on_self {
                    let (id, payload) = self.dragging.take().unwrap_or_default();
                    return Some(Outcome::Detach { id, payload: Some(payload) });
                }
                ctx.request_repaint_after(Duration::from_millis(30));
            }
            return None;
        }
        let (_, shot, since) = self.wait.as_ref()?;
        let img = shot.lock().unwrap().clone();
        if img.is_none() && since.elapsed() < Duration::from_millis(250) {
            ctx.request_repaint();
            return None;
        }
        let (id, _, _) = self.wait.take()?;
        let data = payload(&id)?;
        let Some(dnd) = dnd else { return Some(Outcome::Detach { id, payload: Some(data) }) };
        let ppp = ctx.pixels_per_point();
        let origin = ctx.input(|i| i.pointer.press_origin()).unwrap_or_default();
        let image = img.map(|i| drag_thumbnail(&i, origin, ppp));
        let wire = format!("{}\n{}\n{}", std::process::id(), id, data);
        if dnd.start_drag_data(&self.mime, wire, image) {
            self.dragging = Some((id, data));
            self.dropped_on_self = false;
            None
        } else {
            Some(Outcome::Detach { id, payload: Some(data) })
        }
    }

    /// Đưa một sự kiện của [`Dnd::poll`] vào. `Ok` = sự kiện thuộc về việc kéo tab (kèm việc
    /// app cần làm, nếu có); `Err(ev)` = không phải, app tự xử lý tiếp (file, …).
    /// `Leave` luôn trả lại cho app (sau khi đã xoá chỉ báo chèn tab).
    pub fn event(&mut self, ctx: &Context, ev: DndEvent) -> Result<Option<Outcome>, DndEvent> {
        match ev {
            DndEvent::Hover { pos, mime, .. } if mime.as_deref() == Some(self.mime.as_str()) => {
                let p = pos / ctx.zoom_factor();
                self.drop_x = (p.y <= bar_bottom()).then_some(p.x);
                Ok(None)
            }
            DndEvent::Hover { .. } => {
                self.drop_x = None;
                Err(ev)
            }
            DndEvent::Leave => {
                self.drop_x = None;
                Err(ev)
            }
            DndEvent::DropData { mime, data, from_self, .. } if mime == self.mime => {
                self.drop_x = None;
                let at = self.insert_at.unwrap_or(usize::MAX);
                let mut parts = data.splitn(3, '\n');
                let (_pid, id, payload) = (parts.next(), parts.next().unwrap_or_default().to_owned(), parts.next().unwrap_or_default());
                if from_self {
                    self.dropped_on_self = true;
                    return Ok(Some(Outcome::Reorder { id, to: at }));
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                Ok(Some(Outcome::Received { at, payload: payload.to_owned() }))
            }
            DndEvent::DragFinished(res) if self.dragging.is_some() => {
                let (id, payload) = self.dragging.take().unwrap_or_default();
                if std::mem::take(&mut self.dropped_on_self) {
                    return Ok(None);
                }
                Ok(Some(match res {
                    Some(_) => Outcome::Gone { id },
                    None => Outcome::Detach { id, payload: Some(payload) },
                }))
            }
            other => Err(other),
        }
    }
}

fn bar_bottom() -> f32 {
    crate::chrome::BAR_HEIGHT + 6.0
}

/// Vị trí chèn của [`Outcome::Reorder`] đổi thành chỉ số sau khi bỏ tab ở `from` ra.
pub fn reorder_target(from: usize, to: usize, len: usize) -> usize {
    let to = to.min(len);
    if from < to { to - 1 } else { to }
}

/// Xin egui chụp cửa sổ; ảnh có ở khung hình sau.
fn request_shot(ctx: &Context) -> Shot {
    let shot: Shot = Arc::new(Mutex::new(None));
    let (s, c) = (shot.clone(), ctx.clone());
    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
        *s.lock().unwrap() = Some(img);
        c.request_repaint();
    })));
    shot
}

/// Ảnh thu nhỏ của cửa sổ đi theo con trỏ, con trỏ nằm đúng chỗ tab đang kéo.
fn drag_thumbnail(img: &egui::ColorImage, grab: Pos2, ppp: f32) -> DragImage {
    let [w, h] = img.resolution();
    let src: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
    let buf = image::RgbaImage::from_raw(w as u32, h as u32, src).unwrap_or_default();
    let tw = ((360.0 * ppp) as u32).min(w as u32).max(1);
    let th = ((h as f32 * tw as f32 / w.max(1) as f32) as u32).max(1);
    let mut t = image::imageops::resize(&buf, tw, th, image::imageops::FilterType::Triangle);
    // Bo góc (10 px, ảnh đã thu nhỏ nên to hơn góc cửa sổ một chút), viền mảnh theo đường bo, khử răng cưa
    let r = 10.0 * ppp;
    let (fw, fh) = (tw as f32, th as f32);
    for (x, y, p) in t.enumerate_pixels_mut() {
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        // khoảng cách có dấu tới mép hình chữ nhật bo góc (âm = bên trong)
        let qx = (cx - fw / 2.0).abs() - (fw / 2.0 - r);
        let qy = (cy - fh / 2.0).abs() - (fh / 2.0 - r);
        let d = (qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0)) - r;
        let cover = (0.5 - d).clamp(0.0, 1.0);
        let border = (1.0 - (d + 1.0).abs()).clamp(0.0, 1.0) * ppp.min(1.5);
        let mix = |c: u8| (c as f32 * (1.0 - border) + 120.0 * border) as u8;
        p.0 = [mix(p.0[0]), mix(p.0[1]), mix(p.0[2]), (cover * (225.0 + 30.0 * border)) as u8];
    }
    let k = tw as f32 / w.max(1) as f32;
    let hx = (grab.x * ppp * k) as i32;
    let hy = (grab.y * ppp * k) as i32;
    DragImage { size: [tw as usize, th as usize], rgba: t.into_raw(), hotspot: [hx, hy], scale: ppp.round().max(1.0) as i32 }
}
