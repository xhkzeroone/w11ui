//! Hộp thoại Mở / Lưu / Chọn thư mục không gắn với desktop nào.
//!
//! Hỏi qua xdg-desktop-portal (`org.freedesktop.portal.FileChooser`), nên dùng đúng hộp thoại
//! mà máy đang cấu hình: wfiledialog, KDE, GNOME, … Máy không có portal (hoặc portal không có
//! FileChooser) thì hiện [`crate::filedialog`] ngay trong app. Không gọi `kdialog`/`zenity`.
//!
//! ```ignore
//! // mở:
//! self.pending = Some(FileChooser::open().title("Open").multiple(true)
//!     .filters(vec![Filter::globs("Text documents", &["*.txt"]), Filter::globs("All files", &["*"])])
//!     .directory(dir).spawn(ctx, self.window));
//! // trong update(): self.window = WindowRef::from_frame(frame);
//! // mỗi khung hình:
//! if let Some(p) = &mut self.pending {
//!     if let Some(out) = p.poll(ctx) {
//!         self.pending = None;
//!         if let Outcome::Accepted(sel) = out { /* sel.paths */ }
//!     }
//! }
//! ```

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use zbus::zvariant::{OwnedValue, Value};

use crate::filedialog::{FileDialog, Filter, Mode, Pattern};
pub use crate::filedialog::{Outcome, Selection};
use crate::foreign::{self, Exported};
pub use crate::foreign::WindowRef;

const DEST: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";

/// Mô tả một lần hỏi tệp; [`spawn`](Self::spawn) để mở.
#[derive(Clone, Debug)]
pub struct FileChooser {
    mode: Mode,
    title: String,
    accept_label: String,
    multiple: bool,
    filters: Vec<Filter>,
    filter: Option<usize>,
    directory: Option<PathBuf>,
    file_name: String,
    remember: String,
}

impl FileChooser {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            title: String::new(),
            accept_label: String::new(),
            multiple: false,
            filters: vec![],
            filter: None,
            directory: None,
            file_name: String::new(),
            remember: String::new(),
        }
    }
    pub fn open() -> Self {
        Self::new(Mode::Open)
    }
    pub fn save() -> Self {
        Self::new(Mode::Save)
    }
    pub fn folder() -> Self {
        Self::new(Mode::Folder)
    }
    pub fn title(mut self, t: impl Into<String>) -> Self {
        self.title = t.into();
        self
    }
    pub fn accept_label(mut self, t: impl Into<String>) -> Self {
        self.accept_label = t.into();
        self
    }
    pub fn multiple(mut self, on: bool) -> Self {
        self.multiple = on;
        self
    }
    pub fn filters(mut self, f: Vec<Filter>) -> Self {
        self.filters = f;
        self
    }
    /// Bộ lọc chọn sẵn (chỉ số trong [`filters`](Self::filters)).
    pub fn filter(mut self, i: usize) -> Self {
        self.filter = Some(i);
        self
    }
    /// Thư mục mở đầu tiên.
    pub fn directory(mut self, p: impl Into<PathBuf>) -> Self {
        self.directory = Some(p.into());
        self
    }
    /// Tên tệp điền sẵn khi lưu.
    pub fn file_name(mut self, n: impl Into<String>) -> Self {
        self.file_name = n.into();
        self
    }
    /// Đường dẫn đầy đủ điền sẵn khi lưu: thư mục + tên tệp.
    pub fn path(self, p: &Path) -> Self {
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let s = match p.parent().filter(|d| d.is_dir()) {
            Some(d) => self.directory(d),
            None => self,
        };
        s.file_name(name)
    }
    /// Khoá nhớ thư mục cuối (chỉ dùng cho hộp thoại dự phòng trong app).
    pub fn remember(mut self, key: impl Into<String>) -> Self {
        self.remember = key.into();
        self
    }

    /// Mở hộp thoại. Đưa cửa sổ của app ([`WindowRef::from_frame`]) để hộp thoại của portal
    /// là cửa sổ con của nó (nổi trên, căn giữa).
    pub fn spawn(self, ctx: &egui::Context, window: Option<WindowRef>) -> Pending {
        let (parent, export) = match &window {
            Some(w) => foreign::portal_parent(w),
            None => (String::new(), None),
        };
        let (tx, rx) = channel();
        let ctx2 = ctx.clone();
        let spec = self.clone();
        let disabled = std::env::var_os("W11UI_NO_PORTAL").is_some();
        std::thread::spawn(move || {
            let msg = if disabled {
                Msg::Fallback
            } else {
                match portal(&spec, &parent, &tx) {
                    Ok(Some(out)) => Msg::Done(out),
                    Ok(None) | Err(_) => Msg::Fallback,
                }
            };
            let _ = tx.send(msg);
            ctx2.request_repaint();
        });
        Pending { spec: self, rx, fallback: None, request: None, _export: export, done: false }
    }

    fn dialog(&self) -> FileDialog {
        let mut d = FileDialog::new(self.mode).multiple(self.multiple).filters(self.filters.clone());
        if !self.title.is_empty() {
            d = d.title(&self.title);
        }
        if !self.accept_label.is_empty() {
            d = d.accept_label(&self.accept_label);
        }
        if let Some(i) = self.filter {
            d = d.filter(i);
        }
        if let Some(p) = &self.directory {
            d = d.directory(p);
        }
        if !self.file_name.is_empty() {
            // lưu lại một tệp đã có: mở đúng thư mục của nó (như current_file của portal)
            let full = self.directory.as_ref().map(|dir| dir.join(&self.file_name)).filter(|f| self.mode == Mode::Save && f.exists());
            d = match full {
                Some(f) => d.file_name(f.to_string_lossy()),
                None => d.file_name(&self.file_name),
            };
        }
        if !self.remember.is_empty() {
            d = d.remember(&self.remember);
        }
        d
    }
}

enum Msg {
    /// Portal đã nhận yêu cầu (để huỷ được bằng `Request.Close`).
    Started(zbus::blocking::Connection, String),
    Done(Outcome),
    /// Không có portal dùng được: hiện hộp thoại trong app.
    Fallback,
}

/// Hộp thoại đang mở. Bỏ đi (drop) thì hộp thoại đóng.
pub struct Pending {
    spec: FileChooser,
    rx: Receiver<Msg>,
    fallback: Option<FileDialog>,
    request: Option<(zbus::blocking::Connection, String)>,
    _export: Option<Exported>,
    done: bool,
}

impl Pending {
    /// Gọi mỗi khung hình. `Some(..)` một lần, khi người dùng chấp nhận hoặc huỷ.
    pub fn poll(&mut self, ctx: &egui::Context) -> Option<Outcome> {
        if self.done {
            return None;
        }
        loop {
            match self.rx.try_recv() {
                Ok(Msg::Started(c, p)) => self.request = Some((c, p)),
                Ok(Msg::Done(o)) => {
                    self.done = true;
                    self.request = None;
                    return Some(o);
                }
                Ok(Msg::Fallback) => {
                    self.request = None;
                    self.fallback = Some(self.spec.dialog());
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        let out = self.fallback.as_mut()?.show(ctx);
        if out.is_some() {
            self.done = true;
            self.fallback = None;
        }
        out
    }

    /// Đang dùng hộp thoại dự phòng trong app (không qua portal).
    pub fn is_fallback(&self) -> bool {
        self.fallback.is_some()
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Some((conn, path)) = self.request.take() {
            std::thread::spawn(move || {
                let _ = conn.call_method(Some(DEST), path.as_str(), Some("org.freedesktop.portal.Request"), "Close", &());
            });
        }
    }
}

fn pattern_value(f: &Filter) -> (String, Vec<(u32, String)>) {
    let pats = f
        .patterns
        .iter()
        .map(|p| match p {
            Pattern::Glob(g) => (0u32, g.clone()),
            Pattern::Mime(m) => (1u32, m.clone()),
        })
        .collect();
    (f.name.clone(), pats)
}

fn path_bytes(p: &Path) -> Vec<u8> {
    let mut b = p.as_os_str().as_encoded_bytes().to_vec();
    b.push(0);
    b
}

/// Hỏi portal. `Ok(None)`/`Err` = không dùng được portal (gọi lỗi, hoặc backend báo lỗi).
fn portal(spec: &FileChooser, parent: &str, tx: &std::sync::mpsc::Sender<Msg>) -> zbus::Result<Option<Outcome>> {
    static SEQ: AtomicU32 = AtomicU32::new(0);
    let conn = zbus::blocking::Connection::session()?;
    let token = format!("w11ui{}_{}", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed));
    let sender = conn.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    let req_path = format!("{PATH}/request/{sender}/{token}");
    // Đăng ký nhận Response trước khi gọi, để không lỡ tín hiệu.
    let proxy = zbus::blocking::Proxy::new(&conn, DEST, req_path.as_str(), "org.freedesktop.portal.Request")?;
    let mut responses = proxy.receive_signal("Response")?;

    let mut opts: HashMap<&str, Value> = HashMap::new();
    opts.insert("handle_token", Value::from(token.clone()));
    opts.insert("modal", Value::from(true));
    if !spec.accept_label.is_empty() {
        opts.insert("accept_label", Value::from(spec.accept_label.clone()));
    }
    if !spec.filters.is_empty() {
        let fs: Vec<(String, Vec<(u32, String)>)> = spec.filters.iter().map(pattern_value).collect();
        if let Some(cur) = spec.filter.and_then(|i| fs.get(i)) {
            opts.insert("current_filter", Value::from(cur.clone()));
        }
        opts.insert("filters", Value::from(fs));
    }
    if let Some(d) = &spec.directory {
        opts.insert("current_folder", Value::from(path_bytes(d)));
    }
    let method = match spec.mode {
        Mode::Save => {
            if !spec.file_name.is_empty() {
                opts.insert("current_name", Value::from(spec.file_name.clone()));
                if let Some(d) = &spec.directory {
                    let f = d.join(&spec.file_name);
                    if f.exists() {
                        opts.insert("current_file", Value::from(path_bytes(&f)));
                    }
                }
            }
            "SaveFile"
        }
        Mode::Open => {
            opts.insert("multiple", Value::from(spec.multiple));
            "OpenFile"
        }
        Mode::Folder => {
            opts.insert("multiple", Value::from(spec.multiple));
            opts.insert("directory", Value::from(true));
            "OpenFile"
        }
    };
    let reply = conn.call_method(Some(DEST), PATH, Some("org.freedesktop.portal.FileChooser"), method, &(parent, spec.title.as_str(), opts))?;
    let handle: zbus::zvariant::OwnedObjectPath = reply.body().deserialize()?;
    if handle.as_str() != req_path {
        // Portal cũ không theo handle_token: nghe trên đường dẫn nó trả về.
        let proxy = zbus::blocking::Proxy::new(&conn, DEST, handle.as_str().to_owned(), "org.freedesktop.portal.Request")?;
        responses = proxy.receive_signal("Response")?;
    }
    let _ = tx.send(Msg::Started(conn.clone(), handle.as_str().to_owned()));
    let Some(msg) = responses.next() else { return Ok(None) };
    let (code, results): (u32, HashMap<String, OwnedValue>) = msg.body().deserialize()?;
    match code {
        0 => {}
        1 => return Ok(Some(Outcome::Cancelled)),
        _ => return Ok(None),
    }
    let uris: Vec<String> = results.get("uris").and_then(|v| v.try_clone().ok()).and_then(|v| v.try_into().ok()).unwrap_or_default();
    let paths: Vec<PathBuf> = uris.iter().filter_map(|u| uri_path(u)).collect();
    if paths.is_empty() {
        return Ok(Some(Outcome::Cancelled));
    }
    let filter = results
        .get("current_filter")
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| <(String, Vec<(u32, String)>)>::try_from(v).ok())
        .and_then(|(name, _)| spec.filters.iter().position(|f| f.name == name));
    Ok(Some(Outcome::Accepted(Selection { paths, filter, choices: vec![] })))
}

fn uri_path(u: &str) -> Option<PathBuf> {
    let rest = u.strip_prefix("file://")?;
    let rest = rest.find('/').map(|i| &rest[i..])?; // bỏ host (thường rỗng)
    Some(PathBuf::from(crate::filedialog::fsys::percent_decode(rest)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uris() {
        assert_eq!(uri_path("file:///home/a/b%20c.txt"), Some(PathBuf::from("/home/a/b c.txt")));
        assert_eq!(uri_path("file://localhost/tmp/x"), Some(PathBuf::from("/tmp/x")));
        assert_eq!(uri_path("https://x/y"), None);
    }
}
