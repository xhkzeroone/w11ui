//! Hộp thoại chọn tệp kiểu Windows 11: **Mở**, **Lưu** và **Chọn thư mục**.
//!
//! Thanh địa chỉ dạng breadcrumb với Back / Forward / Up, ô tìm kiếm, khung trái (Home, các thư
//! mục người dùng, thư mục ghim của fexplorer và bookmark GTK, This PC và các ổ), danh sách tệp
//! (Details, Medium icons, Large icons có thumbnail), ô "File name", bộ lọc loại tệp và các nút.
//! Lưu đè thì hỏi lại trong một cửa sổ thật.
//!
//! Trong app egui (cửa sổ phụ thật có khung hệ thống, qua [`crate::chrome::dialog_window`]):
//! ```ignore
//! // mở:
//! self.dlg = Some(FileDialog::new(Mode::Open).multiple(true).filters(vec![Filter::globs("Images", &["*.png", "*.jpg"])]));
//! // mỗi khung hình:
//! if let Some(d) = &mut self.dlg {
//!     if let Some(out) = d.show(ctx) {
//!         if let Outcome::Accepted(sel) = out { /* sel.paths */ }
//!         self.dlg = None;
//!     }
//! }
//! ```
//! Hoặc vẽ vào cả một cửa sổ có sẵn bằng [`FileDialog::ui`] (backend portal `wfiledialog`).

pub(crate) mod fsys;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use egui::{pos2, vec2, Align, Align2, Color32, FontId, Id, Key, Layout, Modifiers, Rect, RichText, Sense, Stroke, TextEdit, Ui};
use egui_extras::{Column, TableBuilder};
use rust_i18n::t;

use crate::icons::{self, FileKind, Icon};
use crate::tokens as tk;
use crate::{chrome, ctxmenu, style, textinput};
use fsys::{Drive, Entry, SortKey};

/// Kiểu hộp thoại.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Chọn một (hoặc nhiều, với [`FileDialog::multiple`]) tệp có sẵn.
    Open,
    /// Chọn tên tệp để lưu; tệp đã có thì hỏi trước khi ghi đè.
    Save,
    /// Chọn một thư mục.
    Folder,
}

/// Một mẫu của bộ lọc: glob (`*.txt`, không phân biệt hoa thường) hoặc MIME (`image/*`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pattern {
    Glob(String),
    Mime(String),
}

/// Bộ lọc loại tệp, vd. "Text Documents" với `*.txt`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    pub name: String,
    pub patterns: Vec<Pattern>,
}

impl Filter {
    pub fn new(name: impl Into<String>, patterns: Vec<Pattern>) -> Self {
        Filter { name: name.into(), patterns }
    }
    pub fn globs(name: impl Into<String>, globs: &[&str]) -> Self {
        Filter::new(name, globs.iter().map(|g| Pattern::Glob(g.to_string())).collect())
    }
    pub fn mimes(name: impl Into<String>, mimes: &[&str]) -> Self {
        Filter::new(name, mimes.iter().map(|m| Pattern::Mime(m.to_string())).collect())
    }

    /// Nhãn trong ô chọn: "Text Documents (*.txt)" như Windows (chỉ thêm glob nếu tên chưa có).
    fn label(&self) -> String {
        let globs: Vec<&str> = self.patterns.iter().filter_map(|p| if let Pattern::Glob(g) = p { Some(g.as_str()) } else { None }).collect();
        if globs.is_empty() || self.name.contains('*') || globs.len() > 6 {
            self.name.clone()
        } else {
            let shown: Vec<String> = globs.iter().map(|g| simplify_glob(g)).collect();
            format!("{} ({})", self.name, shown.join(";"))
        }
    }

    /// Đuôi tệp của mẫu glob đầu tiên dạng `*.ext` (dùng khi lưu mà tên chưa có đuôi).
    fn simple_ext(&self) -> Option<String> {
        self.patterns.iter().find_map(|p| match p {
            Pattern::Glob(g) => {
                let s = simplify_glob(g);
                let ext = s.strip_prefix("*.")?;
                (!ext.is_empty() && !ext.contains(['*', '?', '[', ']', '/'])).then(|| ext.to_string())
            }
            Pattern::Mime(_) => None,
        })
    }

    fn matches(&self, e: &Entry) -> bool {
        self.patterns.iter().any(|p| match p {
            Pattern::Glob(g) => fsys::glob_match(g, &e.name),
            Pattern::Mime(m) => e.mime.as_deref().is_some_and(|have| fsys::mime_match(m, have)),
        })
    }

    fn needs_mime(&self) -> bool {
        self.patterns.iter().any(|p| matches!(p, Pattern::Mime(_)))
    }
}

/// `*.[tT][xX][tT]` (GTK gửi kiểu này để không phân biệt hoa thường) -> `*.txt`.
fn simplify_glob(g: &str) -> String {
    let c: Vec<char> = g.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '[' && i + 3 < c.len() && c[i + 3] == ']' && c[i + 1].to_lowercase().eq(c[i + 2].to_lowercase()) {
            out.extend(c[i + 1].to_lowercase());
            i += 4;
        } else {
            out.push(c[i]);
            i += 1;
        }
    }
    out
}

/// Tuỳ chọn thêm của app (như `choices` của portal): hộp chọn (`options` rỗng, giá trị
/// `"true"`/`"false"`) hoặc danh sách thả xuống (`options` = (id, nhãn)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: String,
    pub label: String,
    pub options: Vec<(String, String)>,
    pub value: String,
}

/// Kết quả khi người dùng bấm Open / Save / Select Folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    /// Tệp (hoặc thư mục) đã chọn, đường dẫn tuyệt đối.
    pub paths: Vec<PathBuf>,
    /// Chỉ số bộ lọc đang chọn trong danh sách đã đưa (nếu có bộ lọc).
    pub filter: Option<usize>,
    /// Giá trị các [`Choice`]: (id, giá trị).
    pub choices: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Accepted(Selection),
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Details,
    Medium,
    Large,
}

impl View {
    fn code(self) -> &'static str {
        match self {
            View::Details => "details",
            View::Medium => "medium",
            View::Large => "large",
        }
    }
    fn from_code(s: &str) -> Option<Self> {
        Some(match s {
            "details" => View::Details,
            "medium" => View::Medium,
            "large" => View::Large,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Loc {
    Dir(PathBuf),
    ThisPc,
}

enum Popup {
    /// Các tệp sẽ bị ghi đè, và kết quả chờ xác nhận.
    Overwrite(Vec<PathBuf>, Selection),
    Error(String),
}

struct NewFolder {
    path: PathBuf,
    text: String,
    focused: bool,
}

/// Sự kiện từ danh sách (ghi lại trong lúc vẽ, xử lý sau).
enum Ev {
    Click(usize, Modifiers),
    Double(usize),
    /// Ghim (true) / bỏ ghim thư mục ở Quick access.
    Pin(PathBuf, bool),
}

/// Hộp thoại chọn tệp. Tạo bằng [`FileDialog::new`] và các hàm builder, rồi gọi [`show`](Self::show)
/// (cửa sổ phụ) hoặc [`ui`](Self::ui) (vẽ vào `Ui` có sẵn) mỗi khung hình cho tới khi có kết quả.
pub struct FileDialog {
    id: Id,
    mode: Mode,
    title: Option<String>,
    accept_label: Option<String>,
    multiple: bool,
    filters: Vec<Filter>,
    filter: usize,
    choices: Vec<Choice>,
    save_files: Vec<String>,
    remember: Option<String>,
    start_dir: Option<PathBuf>,

    started: bool,
    loc: Loc,
    back: Vec<Loc>,
    fwd: Vec<Loc>,
    entries: Vec<Entry>,
    visible: Vec<usize>,
    load_error: Option<String>,
    dir_mtime: Option<std::time::SystemTime>,
    last_check: f64,
    selected: HashSet<PathBuf>,
    cursor: Option<PathBuf>,
    anchor: Option<PathBuf>,
    scroll_to: Option<usize>,
    icon_cols: usize,

    name: String,
    search: String,
    address: Option<String>,
    address_focus: bool,
    focus_name: bool,
    focus_search: bool,

    view: View,
    sort: SortKey,
    desc: bool,
    hidden: bool,
    /// Kiểu xem / sắp xếp / tệp ẩn đã ghi vào tệp tuỳ chọn (đổi là ghi ngay).
    saved_prefs: Option<(View, SortKey, bool, bool)>,

    drives: Vec<Drive>,
    pins: Vec<PathBuf>,
    specials: Vec<(PathBuf, Icon)>,
    type_cache: HashMap<String, String>,

    popup: Option<Popup>,
    new_folder: Option<NewFolder>,
    outcome: Option<Outcome>,
}

impl FileDialog {
    pub fn new(mode: Mode) -> Self {
        FileDialog {
            id: Id::unique(("w11ui_filedialog", std::time::SystemTime::now())),
            mode,
            title: None,
            accept_label: None,
            multiple: false,
            filters: vec![],
            filter: 0,
            choices: vec![],
            save_files: vec![],
            remember: None,
            start_dir: None,
            started: false,
            loc: Loc::ThisPc,
            back: vec![],
            fwd: vec![],
            entries: vec![],
            visible: vec![],
            load_error: None,
            dir_mtime: None,
            last_check: 0.0,
            selected: HashSet::new(),
            cursor: None,
            anchor: None,
            scroll_to: None,
            icon_cols: 1,
            name: String::new(),
            search: String::new(),
            address: None,
            address_focus: false,
            focus_name: true,
            focus_search: false,
            view: View::Details,
            sort: SortKey::Name,
            desc: false,
            hidden: false,
            saved_prefs: None,
            drives: vec![],
            pins: vec![],
            specials: vec![],
            type_cache: HashMap::new(),
            popup: None,
            new_folder: None,
            outcome: None,
        }
    }

    // --- builder -------------------------------------------------------------------------

    /// Tiêu đề cửa sổ (mặc định: Open / Save As / Select Folder).
    pub fn title(mut self, t: impl Into<String>) -> Self {
        self.title = Some(t.into());
        self
    }
    /// Chữ trên nút chấp nhận (mặc định: Open / Save / Select Folder).
    pub fn accept_label(mut self, t: impl Into<String>) -> Self {
        self.accept_label = Some(t.into());
        self
    }
    /// Cho chọn nhiều tệp (chế độ Open).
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
        self.filter = i;
        self
    }
    pub fn choices(mut self, c: Vec<Choice>) -> Self {
        self.choices = c;
        self
    }
    /// Thư mục gợi ý để mở đầu tiên. Như Windows, thư mục dùng lần trước với cùng khoá
    /// [`remember`](Self::remember) được ưu tiên hơn; không có cả hai thì thư mục nhà. Để mở đúng
    /// một chỗ (lưu lại tệp đã có), đưa đường dẫn đầy đủ vào [`file_name`](Self::file_name).
    pub fn directory(mut self, p: impl Into<PathBuf>) -> Self {
        self.start_dir = Some(p.into());
        self
    }
    /// Tên tệp điền sẵn (chế độ Save) hoặc tệp chọn sẵn. Đường dẫn đầy đủ: mở đúng thư mục đó.
    pub fn file_name(mut self, n: impl Into<String>) -> Self {
        self.name = n.into();
        self
    }
    /// Lưu nhiều tệp một lần: người dùng chọn thư mục, kết quả là `thư mục/tên` cho từng tên
    /// (hỏi trước khi ghi đè tệp đã có). Dùng với [`Mode::Folder`].
    pub fn save_files(mut self, names: Vec<String>) -> Self {
        self.save_files = names;
        self
    }
    /// Nhớ thư mục cuối cùng theo khoá này (vd. id của app) trong `~/.config/w11ui/filedialog`.
    pub fn remember(mut self, key: impl Into<String>) -> Self {
        let k: String = key.into();
        self.remember = (!k.is_empty()).then_some(k.replace(['=', '\n'], "_"));
        self
    }

    // --- điều khiển từ chương trình ------------------------------------------------------

    /// Tiêu đề sẽ hiện trên khung cửa sổ.
    pub fn window_title(&self) -> String {
        if let Some(t) = &self.title {
            return t.clone();
        }
        match (self.mode, self.save_files.is_empty()) {
            (Mode::Open, _) => t!("w11ui.fd.title_open").into_owned(),
            (Mode::Save, _) | (Mode::Folder, false) => t!("w11ui.fd.title_save").into_owned(),
            (Mode::Folder, true) => t!("w11ui.fd.title_folder").into_owned(),
        }
    }
    /// Thư mục đang mở (`None` khi đang ở This PC).
    pub fn current_dir(&self) -> Option<&Path> {
        match &self.loc {
            Loc::Dir(d) => Some(d),
            Loc::ThisPc => None,
        }
    }
    /// Ghim / bỏ ghim thư mục `p` ở khung trái (như menu chuột phải).
    pub fn set_pinned(&mut self, p: impl AsRef<Path>, on: bool) {
        self.ensure_started();
        self.set_pin(p.as_ref(), on);
    }
    /// Thư mục ghim đang hiện ở khung trái (không kể các thư mục đặc biệt).
    pub fn pinned_folders(&self) -> &[PathBuf] {
        &self.pins
    }
    /// Đổi kiểu xem: `details`, `medium` hoặc `large`.
    pub fn set_view(&mut self, code: &str) -> bool {
        match View::from_code(code) {
            Some(v) => {
                self.view = v;
                true
            }
            None => false,
        }
    }
    /// Mở thư mục `p`.
    pub fn navigate(&mut self, p: impl Into<PathBuf>) {
        self.ensure_started();
        self.go(Loc::Dir(p.into()), true);
    }
    /// Điền ô "File name".
    pub fn set_file_name(&mut self, n: impl Into<String>) {
        self.name = n.into();
    }
    pub fn file_name_text(&self) -> &str {
        &self.name
    }
    /// Chọn bộ lọc thứ `i`.
    pub fn set_filter(&mut self, i: usize) {
        if i < self.filters.len() {
            self.change_filter(i);
        }
    }
    /// Chọn mục có tên `name` trong thư mục đang mở (như bấm vào nó).
    pub fn select_name(&mut self, name: &str) -> bool {
        self.ensure_started();
        let Some(pos) = self.visible.iter().position(|&i| self.entries[i].name == name) else { return false };
        self.click(pos, Modifiers::NONE);
        true
    }
    /// Như bấm nút Open / Save.
    pub fn accept(&mut self) {
        self.ensure_started();
        self.try_accept();
    }
    /// Như bấm Cancel.
    pub fn cancel(&mut self) {
        self.finish(None);
    }
    /// Trả lời hộp hỏi đang mở (ghi đè: Yes/No; thông báo lỗi: OK). `false` nếu không có hộp hỏi.
    pub fn answer(&mut self, yes: bool) -> bool {
        match self.popup.take() {
            Some(Popup::Overwrite(_, sel)) => {
                if yes {
                    self.finish(Some(sel));
                } else {
                    self.focus_name = true;
                }
                true
            }
            Some(Popup::Error(_)) => {
                self.focus_name = true;
                true
            }
            None => false,
        }
    }
    /// Có hộp hỏi (ghi đè / lỗi) đang mở không; trả về nội dung của nó.
    pub fn pending_question(&self) -> Option<String> {
        match &self.popup {
            Some(Popup::Overwrite(paths, _)) => Some(overwrite_text(paths)),
            Some(Popup::Error(m)) => Some(m.clone()),
            None => None,
        }
    }

    /// Viewport của cửa sổ mà [`show`](Self::show) mở (vd. để gửi lệnh tới nó).
    pub fn viewport(&self) -> egui::ViewportId {
        egui::ViewportId::from_hash_of(("w11ui_dialog", format!("{:?}", self.id)))
    }

    /// Viewport của hộp hỏi (ghi đè / lỗi) đang mở, vd. để chụp ảnh nó khi thử tự động.
    pub fn popup_viewport(&self) -> Option<egui::ViewportId> {
        self.popup.as_ref().map(|_| egui::ViewportId::from_hash_of(("w11ui_dialog", format!("{:?}", self.id.with("popup")))))
    }

    // --- vẽ ------------------------------------------------------------------------------

    /// Hiện hộp thoại trong một cửa sổ phụ thật (khung hệ thống). Gọi mỗi khung hình; trả kết
    /// quả một lần, khi người dùng chấp nhận hoặc huỷ (nút X của khung, Esc, Cancel).
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Outcome> {
        let title = self.window_title();
        let id = format!("{:?}", self.id);
        let mut out = None;
        let open = chrome::dialog_window(ctx, &id, &title, [960.0, 620.0], |ui| {
            if out.is_none() {
                out = self.ui(ui);
            }
        });
        if out.is_none() && !open {
            self.ensure_started();
            self.cancel();
            out = self.outcome.take();
        }
        out
    }

    /// Vẽ toàn bộ hộp thoại vào `ui` (chiếm hết chỗ). Trả kết quả một lần khi xong.
    pub fn ui(&mut self, ui: &mut Ui) -> Option<Outcome> {
        self.ensure_started();
        let ctx = ui.ctx().clone();
        self.auto_refresh(&ctx);
        self.shortcuts(ui);
        if self.outcome.is_none() {
            let mut evs = vec![];
            self.bottom_bar(ui);
            self.nav_bar(ui);
            self.command_bar(ui);
            self.sidebar(ui);
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(ui.visuals().extreme_bg_color).inner_margin(tk::margin_pane()))
                .show(ui, |ui| self.content(ui, &mut evs));
            self.apply(evs);
            self.popups(&ctx);
        }
        if self.saved_prefs != Some(self.prefs()) {
            self.save_prefs(vec![]);
        }
        self.outcome.take()
    }

    fn prefs(&self) -> (View, SortKey, bool, bool) {
        (self.view, self.sort, self.desc, self.hidden)
    }

    /// Ghi kiểu xem, sắp xếp, tệp ẩn (và `more`) vào `~/.config/w11ui/filedialog`.
    fn save_prefs(&mut self, mut more: Vec<(String, String)>) {
        let mut ch = vec![
            ("view".to_string(), self.view.code().to_string()),
            ("sort".into(), self.sort.code().into()),
            ("desc".into(), if self.desc { "1" } else { "0" }.into()),
            ("hidden".into(), if self.hidden { "1" } else { "0" }.into()),
        ];
        ch.append(&mut more);
        fsys::save_settings(&ch);
        self.saved_prefs = Some(self.prefs());
    }

    // --- trạng thái ----------------------------------------------------------------------

    fn ensure_started(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        let s = fsys::load_settings();
        self.view = s.get("view").and_then(|v| View::from_code(v)).unwrap_or(View::Details);
        self.sort = s.get("sort").and_then(|v| SortKey::from_code(v)).unwrap_or(SortKey::Name);
        self.desc = s.get("desc").is_some_and(|v| v == "1");
        self.hidden = s.get("hidden").is_some_and(|v| v == "1");
        self.saved_prefs = Some(self.prefs());
        self.drives = fsys::drives(&t!("w11ui.fd.system_drive"));
        let home = crate::xdg::home_dir();
        let mut specials = vec![(home.clone(), Icon::Home)];
        for (k, i) in [
            ("DESKTOP", Icon::Desktop),
            ("DOCUMENTS", Icon::Documents),
            ("DOWNLOAD", Icon::Downloads),
            ("PICTURES", Icon::Pictures),
            ("MUSIC", Icon::Music),
            ("VIDEOS", Icon::Videos),
        ] {
            if let Some(p) = crate::xdg::user_dir(k).filter(|p| p.is_dir()) {
                specials.push((p, i));
            }
        }
        self.specials = specials;
        self.reload_pins();
        if self.filter >= self.filters.len() {
            self.filter = 0;
        }
        // tên điền sẵn là đường dẫn đầy đủ (lưu lại một tệp đã có): mở đúng thư mục của nó
        let mut exact = None;
        if self.name.contains('/') {
            let p = fsys::expand_tilde(&self.name);
            if let (Some(d), Some(n)) = (p.parent(), p.file_name()) {
                if d.is_dir() {
                    exact = Some(d.to_path_buf());
                }
                self.name = n.to_string_lossy().into_owned();
            }
        }
        // như Windows: thư mục dùng lần trước (cùng khoá `remember`) thắng thư mục app gợi ý;
        // thư mục đó đã mất thì lùi về thư mục cha gần nhất còn tồn tại
        let remembered = self.remember.as_ref().and_then(|k| s.get(&format!("dir.{k}"))).and_then(|d| nearest_dir(Path::new(d)));
        let suggested = self.start_dir.take().map(|d| fsys::normalize(&std::path::absolute(&d).unwrap_or(d))).filter(|d| d.is_dir());
        let dir = exact.or(remembered).or(suggested).unwrap_or(home);
        self.go(Loc::Dir(dir), false);
        // tên điền sẵn trùng một mục: chọn nó (không đổi chữ trong ô)
        if !self.name.is_empty() {
            if let Some(pos) = self.visible.iter().position(|&i| self.entries[i].name == self.name) {
                let p = self.entries[self.visible[pos]].path.clone();
                self.selected.insert(p.clone());
                self.cursor = Some(p.clone());
                self.anchor = Some(p);
                self.scroll_to = Some(pos);
            }
        }
        self.focus_name = true;
    }

    /// Chỉ chọn thư mục (chọn thư mục, lưu nhiều tệp).
    fn folders_only(&self) -> bool {
        self.mode == Mode::Folder
    }

    fn active_filter(&self) -> Option<&Filter> {
        if self.folders_only() { None } else { self.filters.get(self.filter) }
    }

    fn go(&mut self, loc: Loc, history: bool) {
        let loc = match loc {
            Loc::Dir(d) => Loc::Dir(fsys::normalize(&d)),
            l => l,
        };
        if history && loc != self.loc {
            self.back.push(self.loc.clone());
            self.fwd.clear();
        }
        self.loc = loc;
        self.selected.clear();
        self.cursor = None;
        self.anchor = None;
        self.search.clear();
        self.address = None;
        self.new_folder = None;
        self.scroll_to = Some(0);
        self.reload();
    }

    fn reload(&mut self) {
        self.load_error = None;
        match &self.loc {
            Loc::Dir(d) => {
                self.dir_mtime = std::fs::metadata(d).and_then(|m| m.modified()).ok();
                match fsys::list_dir(d) {
                    Ok(mut v) => {
                        fsys::sort_entries(&mut v, self.sort, self.desc);
                        self.entries = v;
                    }
                    Err(e) => {
                        self.entries.clear();
                        self.load_error = Some(t!("w11ui.fd.cant_open", err = e.to_string()).into_owned());
                    }
                }
            }
            Loc::ThisPc => {
                self.drives = fsys::drives(&t!("w11ui.fd.system_drive"));
                let mut v = vec![];
                for (p, _) in self.specials.iter().skip(1) {
                    v.push(dir_entry(p, &self.place_name(p)));
                }
                for d in &self.drives {
                    v.push(dir_entry(&d.mount, &d.label));
                }
                self.entries = v;
            }
        }
        self.refilter();
    }

    fn refilter(&mut self) {
        let needs_mime = self.active_filter().is_some_and(|f| f.needs_mime());
        if needs_mime {
            for e in self.entries.iter_mut().filter(|e| !e.is_dir && e.mime.is_none()) {
                e.mime = Some(match crate::xdg::mime_from_name(&e.name) {
                    Some(m) => crate::xdg::mime_with_parents(&m),
                    None => vec!["application/octet-stream".into()],
                });
            }
        }
        let q = self.search.trim().to_lowercase();
        let glob = q.contains(['*', '?']);
        let this_pc = self.loc == Loc::ThisPc;
        let flt = self.active_filter();
        let folders_only = self.folders_only();
        self.visible = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                if !q.is_empty() && !(if glob { fsys::glob_match(&q, &e.name) } else { e.lname.contains(&q) }) {
                    return false;
                }
                if this_pc {
                    return true;
                }
                if e.hidden && !self.hidden {
                    return false;
                }
                if e.is_dir {
                    return true;
                }
                !folders_only && flt.is_none_or(|f| f.matches(e))
            })
            .map(|(i, _)| i)
            .collect();
        let vis: HashSet<&PathBuf> = self.visible.iter().map(|&i| &self.entries[i].path).collect();
        self.selected.retain(|p| vis.contains(p));
    }

    fn resort(&mut self) {
        if self.loc != Loc::ThisPc {
            fsys::sort_entries(&mut self.entries, self.sort, self.desc);
            self.refilter();
        }
    }

    /// Thư mục đổi (tạo / xoá tệp từ app khác): đọc lại, giữ lựa chọn.
    fn auto_refresh(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if now - self.last_check < 1.5 {
            return;
        }
        self.last_check = now;
        ctx.request_repaint_after(std::time::Duration::from_millis(1600));
        // thư mục ghim bị xoá / bị gỡ ổ thì ẩn khỏi khung trái (vẫn giữ trong tệp ghim: có lại
        // thì hiện lại), thư mục mới ghim từ fexplorer thì hiện ra
        self.reload_pins();
        if let Loc::Dir(d) = &self.loc {
            if !d.is_dir() {
                // thư mục đang xem bị xoá: lùi về thư mục cha gần nhất còn tồn tại
                let up = nearest_dir(d).unwrap_or_else(crate::xdg::home_dir);
                self.new_folder = None;
                return self.go(Loc::Dir(up), false);
            }
            let m = std::fs::metadata(d).and_then(|m| m.modified()).ok();
            if m != self.dir_mtime && self.new_folder.is_none() {
                self.reload();
            }
        }
    }

    fn reload_pins(&mut self) {
        self.pins = fsys::pinned().into_iter().filter(|x| !self.specials.iter().any(|(s, _)| s == x)).collect();
    }

    fn pos_of(&self, p: &Path) -> Option<usize> {
        self.visible.iter().position(|&i| self.entries[i].path == p)
    }

    fn visible_entry(&self, pos: usize) -> Option<&Entry> {
        self.visible.get(pos).map(|&i| &self.entries[i])
    }

    fn selected_in_order(&self) -> Vec<&Entry> {
        self.visible.iter().map(|&i| &self.entries[i]).filter(|e| self.selected.contains(&e.path)).collect()
    }

    fn click(&mut self, pos: usize, m: Modifiers) {
        let Some(e) = self.visible_entry(pos) else { return };
        let p = e.path.clone();
        let multi = self.multiple && self.mode == Mode::Open;
        if multi && m.shift {
            let a = self.anchor.as_deref().and_then(|a| self.pos_of(a)).unwrap_or(pos);
            let (lo, hi) = (a.min(pos), a.max(pos));
            if !m.command {
                self.selected.clear();
            }
            for q in lo..=hi {
                let path = self.entries[self.visible[q]].path.clone();
                self.selected.insert(path);
            }
        } else if multi && m.command {
            if !self.selected.remove(&p) {
                self.selected.insert(p.clone());
            }
            self.anchor = Some(p.clone());
        } else {
            self.selected.clear();
            self.selected.insert(p.clone());
            self.anchor = Some(p.clone());
        }
        self.cursor = Some(p);
        self.name_from_selection();
    }

    /// Điền ô tên theo lựa chọn, như Windows.
    fn name_from_selection(&mut self) {
        if self.loc == Loc::ThisPc {
            return;
        }
        let sel = self.selected_in_order();
        let files: Vec<&Entry> = sel.iter().copied().filter(|e| !e.is_dir).collect();
        let dirs: Vec<&Entry> = sel.iter().copied().filter(|e| e.is_dir).collect();
        let name = match self.mode {
            Mode::Open if files.len() == 1 => Some(files[0].name.clone()),
            Mode::Open if files.len() > 1 => Some(files.iter().map(|e| format!("\"{}\"", e.name)).collect::<Vec<_>>().join(" ")),
            Mode::Save if files.len() == 1 => Some(files[0].name.clone()),
            Mode::Folder if dirs.len() == 1 && self.save_files.is_empty() => Some(dirs[0].name.clone()),
            _ => None,
        };
        if let Some(n) = name {
            self.name = n;
        }
    }

    /// Mở mục ở vị trí `pos` (nhấp đúp / Enter): vào thư mục, hoặc chấp nhận tệp.
    fn activate(&mut self, pos: usize) {
        let Some(e) = self.visible_entry(pos) else { return };
        if e.is_dir {
            let p = e.path.clone();
            self.go(Loc::Dir(p), true);
        } else {
            if !self.selected.contains(&e.path) {
                self.click(pos, Modifiers::NONE);
            }
            self.name_from_selection();
            self.try_accept();
        }
    }

    fn apply(&mut self, evs: Vec<Ev>) {
        for ev in evs {
            match ev {
                Ev::Click(pos, m) => self.click(pos, m),
                Ev::Double(pos) => self.activate(pos),
                Ev::Pin(p, on) => self.set_pin(&p, on),
            }
        }
    }

    fn up_loc(&self) -> Option<Loc> {
        match &self.loc {
            Loc::ThisPc => None,
            Loc::Dir(d) => Some(match d.parent() {
                Some(p) => Loc::Dir(p.to_path_buf()),
                None => Loc::ThisPc,
            }),
        }
    }

    fn go_back(&mut self) {
        if let Some(l) = self.back.pop() {
            self.fwd.push(self.loc.clone());
            self.go(l, false);
        }
    }

    fn go_forward(&mut self) {
        if let Some(l) = self.fwd.pop() {
            self.back.push(self.loc.clone());
            self.go(l, false);
        }
    }

    fn go_up(&mut self) {
        if let Some(l) = self.up_loc() {
            let from = self.current_dir().map(Path::to_path_buf);
            self.go(l, true);
            // chọn sẵn thư mục vừa rời, như Explorer
            if let Some(f) = from {
                if let Some(pos) = self.pos_of(&f) {
                    self.selected.insert(f.clone());
                    self.cursor = Some(f.clone());
                    self.anchor = Some(f);
                    self.scroll_to = Some(pos);
                }
            }
        }
    }

    fn change_filter(&mut self, i: usize) {
        let old_ext = self.filters.get(self.filter).and_then(|f| f.simple_ext());
        self.filter = i;
        // Lưu: đổi đuôi của tên đang gõ theo bộ lọc mới (như KDE / Windows)
        if self.mode == Mode::Save {
            if let (Some(new), Some((stem, cur))) = (self.filters[i].simple_ext(), self.name.rsplit_once('.')) {
                if !stem.is_empty() && old_ext.as_deref().is_none_or(|o| o.eq_ignore_ascii_case(cur)) {
                    self.name = format!("{stem}.{new}");
                }
            }
        }
        self.refilter();
    }

    fn place_name(&self, p: &Path) -> String {
        match self.specials.iter().find(|(s, _)| s == p).map(|(_, i)| *i) {
            Some(Icon::Home) => t!("w11ui.fd.home").into_owned(),
            Some(Icon::Desktop) => t!("w11ui.fd.desktop").into_owned(),
            Some(Icon::Documents) => t!("w11ui.fd.documents").into_owned(),
            Some(Icon::Downloads) => t!("w11ui.fd.downloads").into_owned(),
            Some(Icon::Pictures) => t!("w11ui.fd.pictures").into_owned(),
            Some(Icon::Music) => t!("w11ui.fd.music").into_owned(),
            Some(Icon::Videos) => t!("w11ui.fd.videos").into_owned(),
            _ => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string()),
        }
    }

    fn loc_title(&self) -> String {
        match &self.loc {
            Loc::ThisPc => t!("w11ui.fd.this_pc").into_owned(),
            Loc::Dir(d) => match self.drives.iter().find(|x| &x.mount == d) {
                Some(x) => x.label.clone(),
                None if d == Path::new("/") => "/".into(),
                None => self.place_name(d),
            },
        }
    }

    fn type_label(&mut self, e: &Entry) -> String {
        if e.is_dir {
            return t!("w11ui.fd.type_folder").into_owned();
        }
        if e.ext.is_empty() {
            return t!("w11ui.fd.type_file").into_owned();
        }
        if let Some(s) = self.type_cache.get(&e.ext) {
            return s.clone();
        }
        let s = crate::xdg::mime_from_name(&format!("x.{}", e.ext))
            .and_then(|m| crate::xdg::mime_comment(&m))
            .map(|c| capitalize(&c))
            .unwrap_or_else(|| t!("w11ui.fd.type_ext", ext = e.ext.to_uppercase()).into_owned());
        self.type_cache.insert(e.ext.clone(), s.clone());
        s
    }

    // --- chấp nhận -----------------------------------------------------------------------

    fn resolve(&self, base: &Path, typed: &str) -> PathBuf {
        let p = fsys::expand_tilde(typed);
        fsys::normalize(&if p.is_absolute() { p } else { base.join(p) })
    }

    fn try_accept(&mut self) {
        if self.popup.is_some() || self.outcome.is_some() {
            return;
        }
        let typed = self.name.trim().to_string();
        let sel_dirs: Vec<PathBuf> = self.selected_in_order().iter().filter(|e| e.is_dir).map(|e| e.path.clone()).collect();
        let Some(dir) = self.current_dir().map(Path::to_path_buf) else {
            // This PC: chỉ có thư mục và ổ
            if typed.is_empty() || self.mode != Mode::Folder {
                if let [d] = sel_dirs.as_slice() {
                    if self.mode == Mode::Folder && typed.is_empty() {
                        return self.finish_folder(d.clone());
                    }
                    let d = d.clone();
                    self.go(Loc::Dir(d), true);
                } else if !typed.is_empty() {
                    let p = self.resolve(Path::new("/"), &typed);
                    if p.is_dir() {
                        self.name.clear();
                        self.go(Loc::Dir(p), true);
                    }
                }
                return;
            }
            return;
        };
        match self.mode {
            Mode::Folder => {
                let target = if typed.is_empty() {
                    match sel_dirs.as_slice() {
                        [d] => d.clone(),
                        _ => dir,
                    }
                } else {
                    self.resolve(&dir, &typed)
                };
                if target.is_dir() {
                    self.finish_folder(target);
                } else if target.exists() {
                    self.error(t!("w11ui.fd.not_a_folder", name = typed).into_owned());
                } else {
                    self.error(t!("w11ui.fd.folder_not_found", name = typed).into_owned());
                }
            }
            Mode::Open => {
                let names = parse_names(&typed);
                if names.is_empty() {
                    if let [d] = sel_dirs.as_slice() {
                        let d = d.clone();
                        self.go(Loc::Dir(d), true);
                    }
                    return;
                }
                if names.len() == 1 && names[0].contains(['*', '?']) {
                    // gõ mẫu (vd. *.txt): lọc danh sách như Windows
                    self.search = names[0].clone();
                    self.name.clear();
                    self.refilter();
                    return;
                }
                let paths: Vec<PathBuf> = names.iter().map(|n| self.resolve(&dir, n)).collect();
                if paths.len() == 1 && paths[0].is_dir() {
                    let p = paths[0].clone();
                    self.name.clear();
                    self.go(Loc::Dir(p), true);
                    return;
                }
                if let Some(i) = paths.iter().position(|p| !p.exists()) {
                    return self.error(t!("w11ui.fd.not_found", name = names[i]).into_owned());
                }
                let mut files: Vec<PathBuf> = paths.into_iter().filter(|p| !p.is_dir()).collect();
                if !self.multiple {
                    files.truncate(1);
                }
                if !files.is_empty() {
                    self.finish(Some(self.selection(files)));
                }
            }
            Mode::Save => {
                if typed.is_empty() {
                    if let [d] = sel_dirs.as_slice() {
                        let d = d.clone();
                        self.go(Loc::Dir(d), true);
                    }
                    return;
                }
                let mut p = self.resolve(&dir, &typed);
                if p.is_dir() {
                    self.name.clear();
                    self.go(Loc::Dir(p), true);
                    return;
                }
                if typed.ends_with('/') {
                    return self.error(t!("w11ui.fd.path_not_found", path = p.display().to_string()).into_owned());
                }
                let fname = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if fname.is_empty() || fname == "." || fname == ".." {
                    return self.error(t!("w11ui.fd.invalid_name", name = typed).into_owned());
                }
                if fsys::ext_of(&fname).is_empty() {
                    if let Some(ext) = self.active_filter().and_then(|f| f.simple_ext()) {
                        p.set_file_name(format!("{fname}.{ext}"));
                    }
                }
                let parent_ok = p.parent().is_some_and(|d| d.is_dir());
                if !parent_ok {
                    let d = p.parent().map(|d| d.display().to_string()).unwrap_or_default();
                    return self.error(t!("w11ui.fd.path_not_found", path = d).into_owned());
                }
                let sel = self.selection(vec![p.clone()]);
                if p.exists() {
                    self.popup = Some(Popup::Overwrite(vec![p], sel));
                } else {
                    self.finish(Some(sel));
                }
            }
        }
    }

    fn finish_folder(&mut self, target: PathBuf) {
        if self.save_files.is_empty() {
            return self.finish(Some(self.selection(vec![target])));
        }
        let dests: Vec<PathBuf> = self.save_files.iter().map(|n| target.join(n)).collect();
        let existing: Vec<PathBuf> = dests.iter().filter(|p| p.exists()).cloned().collect();
        let sel = self.selection(dests);
        if existing.is_empty() {
            self.finish(Some(sel));
        } else {
            self.popup = Some(Popup::Overwrite(existing, sel));
        }
    }

    fn selection(&self, paths: Vec<PathBuf>) -> Selection {
        Selection {
            paths,
            filter: (!self.filters.is_empty() && !self.folders_only()).then_some(self.filter),
            choices: self.choices.iter().map(|c| (c.id.clone(), c.value.clone())).collect(),
        }
    }

    fn error(&mut self, msg: String) {
        self.popup = Some(Popup::Error(msg));
    }

    fn finish(&mut self, sel: Option<Selection>) {
        let mut ch = vec![];
        if let Some(k) = &self.remember {
            let dir = match sel.as_ref().and_then(|s| s.paths.first()) {
                // chọn thư mục A: lần sau mở thẳng A
                Some(p) if self.mode == Mode::Folder && self.save_files.is_empty() => Some(p.clone()),
                Some(p) => p.parent().map(Path::to_path_buf),
                // huỷ: nhớ thư mục đang xem
                None => self.current_dir().map(Path::to_path_buf),
            };
            if let Some(d) = dir {
                ch.push((format!("dir.{k}"), d.display().to_string()));
            }
        }
        self.save_prefs(ch);
        self.popup = None;
        self.outcome = Some(match sel {
            Some(s) => Outcome::Accepted(s),
            None => Outcome::Cancelled,
        });
    }

    fn create_folder(&mut self) {
        let Some(dir) = self.current_dir().map(Path::to_path_buf) else { return };
        let p = fsys::unique_name(&dir, &t!("w11ui.fd.new_folder_name"));
        match std::fs::create_dir(&p) {
            Ok(()) => {
                self.search.clear();
                self.reload();
                let text = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if let Some(pos) = self.pos_of(&p) {
                    self.selected.clear();
                    self.selected.insert(p.clone());
                    self.cursor = Some(p.clone());
                    self.scroll_to = Some(pos);
                }
                self.new_folder = Some(NewFolder { path: p, text, focused: false });
            }
            Err(e) => self.error(t!("w11ui.fd.cant_create", err = e.to_string()).into_owned()),
        }
    }

    /// Kết thúc đặt tên thư mục mới (Enter / bấm ra ngoài).
    fn finish_new_folder(&mut self) {
        let Some(nf) = self.new_folder.take() else { return };
        let name = nf.text.trim();
        let cur = nf.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name.is_empty() || name == cur {
            return;
        }
        if name.contains('/') || name == "." || name == ".." {
            return self.error(t!("w11ui.fd.invalid_name", name = name).into_owned());
        }
        let to = nf.path.with_file_name(name);
        if to.exists() {
            return self.error(t!("w11ui.fd.exists", name = name).into_owned());
        }
        match std::fs::rename(&nf.path, &to) {
            Ok(()) => {
                self.reload();
                if let Some(pos) = self.pos_of(&to) {
                    self.selected.clear();
                    self.selected.insert(to.clone());
                    self.cursor = Some(to);
                    self.scroll_to = Some(pos);
                }
            }
            Err(e) => self.error(t!("w11ui.fd.cant_rename", err = e.to_string()).into_owned()),
        }
    }

    // --- bàn phím ------------------------------------------------------------------------

    fn text_ids(&self) -> [Id; 4] {
        [self.id.with("name"), self.id.with("search"), self.id.with("address"), self.id.with("rename")]
    }

    fn shortcuts(&mut self, ui: &mut Ui) {
        if self.popup.is_some() {
            return;
        }
        let focused = ui.memory(|m| m.focused());
        let ids = self.text_ids();
        let typing = focused.is_some_and(|f| ids.contains(&f));
        let in_search = focused == Some(ids[1]);
        let k = |ui: &mut Ui, m: Modifiers, key: Key| ui.input_mut(|i| i.consume_key(m, key));
        if k(ui, Modifiers::NONE, Key::Escape) {
            if self.address.is_some() {
                self.address = None;
            } else if self.new_folder.is_some() {
                self.new_folder = None; // giữ tên mặc định
            } else if in_search && !self.search.is_empty() {
                self.search.clear();
                self.refilter();
            } else {
                self.finish(None);
            }
            return;
        }
        if k(ui, Modifiers::ALT, Key::ArrowLeft) {
            self.go_back();
        }
        if k(ui, Modifiers::ALT, Key::ArrowRight) {
            self.go_forward();
        }
        if k(ui, Modifiers::ALT, Key::ArrowUp) || (!typing && k(ui, Modifiers::NONE, Key::Backspace)) {
            self.go_up();
        }
        if k(ui, Modifiers::NONE, Key::F5) {
            self.reload();
        }
        if k(ui, Modifiers::COMMAND, Key::L) || k(ui, Modifiers::ALT, Key::D) {
            self.address = Some(self.current_dir().map(|d| d.display().to_string()).unwrap_or_default());
            self.address_focus = true;
        }
        if k(ui, Modifiers::COMMAND, Key::F) || k(ui, Modifiers::NONE, Key::F3) {
            self.focus_search = true;
        }
        if k(ui, Modifiers::COMMAND, Key::H) {
            self.hidden = !self.hidden;
            self.refilter();
        }
        if k(ui, Modifiers::COMMAND | Modifiers::SHIFT, Key::N) {
            self.create_folder();
        }
        if typing {
            return;
        }
        // điều hướng trong danh sách
        let n = self.visible.len();
        if n == 0 {
            return;
        }
        let step_v = if self.view == View::Details && self.loc != Loc::ThisPc { 1 } else { self.icon_cols.max(1) };
        let cur = self.cursor.as_deref().and_then(|c| self.pos_of(c));
        let mods = ui.input(|i| i.modifiers);
        let mut target: Option<usize> = None;
        let pressed = |ui: &Ui, key: Key| ui.input(|i| i.key_pressed(key));
        if pressed(ui, Key::ArrowDown) {
            target = Some(cur.map_or(0, |c| (c + step_v).min(n - 1)));
        } else if pressed(ui, Key::ArrowUp) {
            target = Some(cur.map_or(0, |c| c.saturating_sub(step_v)));
        } else if pressed(ui, Key::ArrowRight) && step_v > 1 {
            target = Some(cur.map_or(0, |c| (c + 1).min(n - 1)));
        } else if pressed(ui, Key::ArrowLeft) && step_v > 1 {
            target = Some(cur.map_or(0, |c| c.saturating_sub(1)));
        } else if pressed(ui, Key::Home) {
            target = Some(0);
        } else if pressed(ui, Key::End) {
            target = Some(n - 1);
        } else if pressed(ui, Key::PageDown) {
            target = Some(cur.map_or(0, |c| (c + 10 * step_v).min(n - 1)));
        } else if pressed(ui, Key::PageUp) {
            target = Some(cur.map_or(0, |c| c.saturating_sub(10 * step_v)));
        }
        if let Some(t) = target {
            self.click(t, Modifiers { shift: mods.shift, ..Modifiers::NONE });
            self.scroll_to = Some(t);
        }
        if self.multiple && self.mode == Mode::Open && k(ui, Modifiers::COMMAND, Key::A) {
            for &i in &self.visible {
                self.selected.insert(self.entries[i].path.clone());
            }
            self.name_from_selection();
        }
        if k(ui, Modifiers::NONE, Key::Enter) {
            match cur {
                Some(c) if self.visible_entry(c).is_some_and(|e| e.is_dir) && self.selected.len() <= 1 => self.activate(c),
                _ => self.try_accept(),
            }
        }
    }

    // --- các phần của giao diện ----------------------------------------------------------

    fn nav_bar(&mut self, ui: &mut Ui) {
        let mut nav: Option<Loc> = None;
        let focus_search = std::mem::take(&mut self.focus_search);
        // Toolbar: 36 high, 8 left / 12 right; icon buttons 2 apart (as fexplorer)
        egui::Panel::top(self.id.with("nav")).exact_size(tk::TOOLBAR_H).frame(egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(tk::margin_bar())).show_separator_line(false).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = tk::SPACE_2;
                ui.add_enabled_ui(!self.back.is_empty(), |ui| {
                    if icons::button(ui, Icon::Back, &format!("{} (Alt+←)", t!("w11ui.fd.back")), false).clicked() {
                        self.go_back();
                    }
                });
                ui.add_enabled_ui(!self.fwd.is_empty(), |ui| {
                    if icons::button(ui, Icon::Forward, &format!("{} (Alt+→)", t!("w11ui.fd.forward")), false).clicked() {
                        self.go_forward();
                    }
                });
                ui.add_enabled_ui(self.up_loc().is_some(), |ui| {
                    if icons::button(ui, Icon::Up, &format!("{} (Alt+↑)", t!("w11ui.fd.up")), false).clicked() {
                        self.go_up();
                    }
                });
                if icons::button(ui, Icon::Refresh, &format!("{} (F5)", t!("w11ui.fd.refresh")), false).clicked() {
                    self.reload();
                }
                // 8 to the address, 8 between it and the search box (SearchBox 240)
                ui.add_space(tk::SPACE_6);
                ui.spacing_mut().item_spacing.x = tk::SPACE_8;
                let search_w = 240.0f32.min(ui.available_width() * 0.4);
                let addr_w = (ui.available_width() - search_w - tk::SPACE_8).max(120.0);
                let h = tk::CONTROL_H;
                if let Some(text) = &mut self.address {
                    let aid = self.id.with("address");
                    let resp = ui.add_sized([addr_w, h], |ui: &mut Ui| {
                        let o = TextEdit::singleline(text).id(aid).align(Align2::LEFT_CENTER).show(ui);
                        textinput::field(ui, &o, text);
                        o.response.response
                    });
                    if self.address_focus {
                        resp.request_focus();
                        if let Some(mut st) = TextEdit::load_state(ui.ctx(), aid) {
                            let n = text.chars().count();
                            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
                            st.store(ui.ctx(), aid);
                        }
                        self.address_focus = false;
                    }
                    if resp.lost_focus() {
                        if ui.input(|i| i.key_pressed(Key::Enter)) {
                            let t = text.trim().to_string();
                            if t.is_empty() {
                                nav = Some(Loc::ThisPc);
                            } else {
                                let base = self.current_dir().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("/"));
                                let p = self.resolve(&base, &t);
                                if p.is_dir() {
                                    nav = Some(Loc::Dir(p));
                                } else {
                                    self.popup = Some(Popup::Error(t!("w11ui.fd.path_not_found", path = t).into_owned()));
                                }
                            }
                        }
                        self.address = None;
                    }
                } else {
                    let frame = egui::Frame::new()
                        .fill(ui.visuals().extreme_bg_color)
                        .stroke(ui.visuals().widgets.inactive.bg_stroke)
                        .corner_radius(tk::radius_md())
                        .inner_margin(egui::Margin::symmetric(6, 0));
                    let mut edit = false;
                    frame.show(ui, |ui| {
                        ui.set_width(addr_w - 14.0);
                        ui.set_height(h - 2.0);
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            let crumbs = self.breadcrumbs();
                            // không đủ chỗ: bỏ bớt các mục đầu, hiện "…"
                            let font = egui::TextStyle::Button.resolve(ui.style());
                            let widths: Vec<f32> = crumbs.iter().map(|(l, _)| ui.painter().layout_no_wrap(l.clone(), font.clone(), Color32::WHITE).size().x + 20.0 + 16.0).collect();
                            let room = ui.available_width() - 60.0;
                            let mut start = 0;
                            while start + 1 < crumbs.len() && widths[start..].iter().sum::<f32>() > room {
                                start += 1;
                            }
                            let muted = tk::colors(ui.visuals()).text_secondary;
                            let (r, _) = ui.allocate_exact_size(vec2(22.0, 16.0), Sense::hover());
                            let ir = Rect::from_center_size(r.center(), vec2(16.0, 16.0));
                            match &self.loc {
                                Loc::ThisPc => icons::place(ui, ir, Icon::Pc),
                                Loc::Dir(d) => match self.specials.iter().find(|(s, _)| s == d) {
                                    Some((_, i)) => icons::place(ui, ir, *i),
                                    None => match self.drives.iter().find(|x| &x.mount == d) {
                                        Some(x) => drive_icon(ui, ir, x),
                                        None => icons::folder(ui, ir),
                                    },
                                },
                            }
                            if start > 0 {
                                ui.label(RichText::new("…").color(muted));
                            }
                            for (i, (label, loc)) in crumbs.iter().enumerate().skip(start) {
                                if i > start || start > 0 {
                                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                                    // chevron 10 between the crumbs
                                    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(tk::ICON_XS, tk::ICON_XS)), Icon::ChevronRight, muted);
                                }
                                if ui.add(crate::button::subtle(label.as_str()).compact()).clicked() {
                                    nav = Some(loc.clone());
                                }
                            }
                            let rest = ui.allocate_response(vec2(ui.available_width(), h - 4.0), Sense::click());
                            if rest.clicked() {
                                edit = true;
                            }
                        });
                    });
                    if edit {
                        self.address = Some(self.current_dir().map(|d| d.display().to_string()).unwrap_or_default());
                        self.address_focus = true;
                    }
                }
                let hint = t!("w11ui.fd.search_in", name = self.loc_title()).into_owned();
                let sid = self.id.with("search");
                let search = &mut self.search;
                let resp = ui.add_sized([search_w, h], |ui: &mut Ui| {
                    // SearchBox: the search icon 14 at 8 from the left, the text from 28
                    let o = TextEdit::singleline(search).id(sid).hint_text(hint).align(Align2::LEFT_CENTER).margin(egui::Margin { left: 28, right: 8, top: 0, bottom: 0 }).show(ui);
                    textinput::field(ui, &o, search);
                    o.response.response
                });
                let r = Rect::from_min_size(pos2(resp.rect.min.x + 8.0, resp.rect.center().y - tk::ICON_SM / 2.0), vec2(tk::ICON_SM, tk::ICON_SM));
                icons::paint(ui.painter(), r, Icon::Search, tk::colors(ui.visuals()).text_secondary);
                if focus_search {
                    resp.request_focus();
                }
                if resp.changed() {
                    self.refilter();
                }
            });
        });
        if let Some(l) = nav {
            self.go(l, true);
        }
    }

    fn breadcrumbs(&self) -> Vec<(String, Loc)> {
        match &self.loc {
            Loc::ThisPc => vec![(t!("w11ui.fd.this_pc").into_owned(), Loc::ThisPc)],
            Loc::Dir(p) => {
                let home = crate::xdg::home_dir();
                // gốc: thư mục nhà, ổ đã mount (dài nhất chứa p), hoặc "/"
                let drive = self.drives.iter().filter(|d| d.mount != Path::new("/") && p.starts_with(&d.mount)).max_by_key(|d| d.mount.as_os_str().len());
                let (mut acc, mut out) = if p.starts_with(&home) && drive.is_none_or(|d| home.starts_with(&d.mount)) {
                    (home.clone(), vec![(self.place_name(&home), Loc::Dir(home.clone()))])
                } else if let Some(d) = drive {
                    (d.mount.clone(), vec![(d.label.clone(), Loc::Dir(d.mount.clone()))])
                } else {
                    let label = self.drives.iter().find(|d| d.mount == Path::new("/")).map(|d| d.label.clone()).unwrap_or_else(|| "/".into());
                    (PathBuf::from("/"), vec![(label, Loc::Dir("/".into()))])
                };
                let rest = p.strip_prefix(&acc).map(Path::to_path_buf).unwrap_or_default();
                for c in rest.components() {
                    acc.push(c);
                    out.push((c.as_os_str().to_string_lossy().into_owned(), Loc::Dir(acc.clone())));
                }
                out
            }
        }
    }

    fn command_bar(&mut self, ui: &mut Ui) {
        // Command bar: 36 high, the toolbar's insets; buttons 2 apart
        egui::Panel::top(self.id.with("cmd")).exact_size(tk::TOOLBAR_H).frame(egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(tk::margin_bar())).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = tk::SPACE_2;
                ui.add_enabled_ui(self.current_dir().is_some(), |ui| {
                    if icons::text_button(ui, Icon::NewFolder, &t!("w11ui.fd.new_folder"), false).on_hover_text("Ctrl+Shift+N").clicked() {
                        self.create_folder();
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let vi = match self.view {
                        View::Details => Icon::ViewDetails,
                        _ => Icon::ViewIcons,
                    };
                    let r = icons::text_button(ui, vi, &t!("w11ui.fd.view"), true);
                    let mut changed = false;
                    egui::Popup::menu(&r).show(|ui| {
                        ctxmenu::begin(ui);
                        for (v, key) in [(View::Large, "w11ui.fd.large_icons"), (View::Medium, "w11ui.fd.medium_icons"), (View::Details, "w11ui.fd.details")] {
                            if ctxmenu::check(ui, self.view == v, &t!(key)).clicked() {
                                self.view = v;
                                ui.close();
                            }
                        }
                        ctxmenu::separator(ui);
                        for k in [SortKey::Name, SortKey::Modified, SortKey::Type, SortKey::Size] {
                            if ctxmenu::check(ui, self.sort == k, &format!("{}: {}", t!("w11ui.fd.sort_by"), sort_label(k))).clicked() {
                                if self.sort == k {
                                    self.desc = !self.desc;
                                } else {
                                    self.sort = k;
                                    self.desc = false;
                                }
                                changed = true;
                                ui.close();
                            }
                        }
                        ctxmenu::separator(ui);
                        if ctxmenu::check(ui, self.hidden, &t!("w11ui.fd.show_hidden")).clicked() {
                            self.hidden = !self.hidden;
                            changed = true;
                            ui.close();
                        }
                    });
                    if changed {
                        self.resort();
                    }
                });
            });
        });
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        let mut go: Option<Loc> = None;
        let mut pin: Option<(PathBuf, bool)> = None;
        let cur = self.loc.clone();
        egui::Panel::left(self.id.with("side"))
            .resizable(true)
            .default_size(210.0)
            .size_range(150.0..=360.0)
            .frame(egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(egui::Margin::symmetric(tk::INSET_SIDEBAR, 0)))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    // 6 above the first row, so it never touches the command bar (as fexplorer)
                    ui.add_space(tk::SPACE_6);
                    let home = crate::xdg::home_dir();
                    if icons::side_row(ui, Icon::Home, &t!("w11ui.fd.home"), cur == Loc::Dir(home.clone()), 0.0).clicked() {
                        go = Some(Loc::Dir(home.clone()));
                    }
                    ui.separator();
                    for (p, icon) in self.specials.iter().skip(1) {
                        let name = self.place_name(p);
                        let resp = icons::side_row_custom(ui, &name, cur == Loc::Dir(p.clone()), 0.0, true, |ui, r| icons::place(ui, r, *icon));
                        if resp.on_hover_text(p.display().to_string()).clicked() {
                            go = Some(Loc::Dir(p.clone()));
                        }
                    }
                    for p in &self.pins {
                        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
                        let resp = icons::side_row_custom(ui, &name, cur == Loc::Dir(p.clone()), 0.0, true, |ui, r| icons::folder(ui, r));
                        resp.context_menu(|ui| {
                            if let Some(Ev::Pin(p, on)) = pin_menu(ui, p, true) {
                                pin = Some((p, on));
                            }
                        });
                        if resp.on_hover_text(p.display().to_string()).clicked() {
                            go = Some(Loc::Dir(p.clone()));
                        }
                    }
                    ui.separator();
                    if icons::side_row(ui, Icon::Pc, &t!("w11ui.fd.this_pc"), cur == Loc::ThisPc, 0.0).clicked() {
                        go = Some(Loc::ThisPc);
                    }
                    for d in &self.drives {
                        let resp = icons::side_row_custom(ui, &d.label, cur == Loc::Dir(d.mount.clone()), 14.0, false, |ui, r| drive_icon(ui, r, d));
                        if resp.on_hover_text(d.mount.display().to_string()).clicked() {
                            go = Some(Loc::Dir(d.mount.clone()));
                        }
                    }
                });
            });
        if let Some((p, on)) = pin {
            self.set_pin(&p, on);
        }
        if let Some(l) = go {
            self.go(l, true);
        }
    }

    /// Ghim / bỏ ghim một thư mục ở Quick access (dùng chung với fexplorer).
    fn set_pin(&mut self, p: &Path, on: bool) {
        if let Err(e) = if on { fsys::pin(p) } else { fsys::unpin(p) } {
            return self.error(t!("w11ui.fd.cant_pin", err = e.to_string()).into_owned());
        }
        self.reload_pins();
    }

    fn bottom_bar(&mut self, ui: &mut Ui) {
        let fill = style::title_fill(ui.visuals());
        let mut accept = false;
        let mut cancel = false;
        let mut new_filter = None;
        egui::Panel::bottom(self.id.with("bottom"))
            // the dialog's foot: inset 16 all round, rows 30 high, 8 apart, 16 above the buttons
            .frame(egui::Frame::new().fill(fill).inner_margin(tk::margin_dialog()))
            .show(ui, |ui| {
                // nút và ô chọn nổi trên nền xám của chân hộp thoại (nền trắng, viền mảnh như Windows)
                let field = ui.visuals().extreme_bg_color;
                let edge = ui.visuals().widgets.noninteractive.bg_stroke.color;
                let w = &mut ui.visuals_mut().widgets.inactive;
                w.weak_bg_fill = field;
                w.bg_stroke = Stroke::new(1.0, edge);
                let label_w = 92.0;
                let nid = self.id.with("name");
                let focus_name = std::mem::take(&mut self.focus_name) && self.popup.is_none();
                let name_label = match self.mode {
                    Mode::Folder => t!("w11ui.fd.folder"),
                    _ => t!("w11ui.fd.file_name"),
                };
                let show_filter = !self.filters.is_empty() && !self.folders_only();
                let filter_w = 250.0f32.min(ui.available_width() * 0.35);
                // hàng 1: tên tệp (Mở: kèm bộ lọc bên phải)
                let mut name_row = |ui: &mut Ui, me: &mut Self, w: f32| {
                    let o = TextEdit::singleline(&mut me.name).id(nid).desired_width(w).align(Align2::LEFT_CENTER).min_size(vec2(w, tk::CONTROL_H)).show(ui);
                    textinput::field(ui, &o, &me.name);
                    let resp = o.response.response;
                    if focus_name {
                        resp.request_focus();
                        // chọn sẵn phần tên, bỏ đuôi (như Windows khi lưu)
                        let n = me.name.chars().count();
                        let stem = match me.name.rfind('.') {
                            Some(i) if i > 0 && me.mode == Mode::Save => me.name[..i].chars().count(),
                            _ => n,
                        };
                        if let Some(mut st) = TextEdit::load_state(ui.ctx(), nid) {
                            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(stem))));
                            st.store(ui.ctx(), nid);
                        }
                    }
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        accept = true;
                    }
                };
                let filter_combo = |ui: &mut Ui, me: &Self, w: f32, out: &mut Option<usize>| {
                    let cur = me.filters.get(me.filter).map(|f| f.label()).unwrap_or_default();
                    egui::ComboBox::from_id_salt(me.id.with("filter")).width(w).height(400.0).selected_text(cur).truncate().icon(combo_chevron).show_ui(ui, |ui| {
                        for (i, f) in me.filters.iter().enumerate() {
                            if crate::check::option(ui, i == me.filter, f.label()).clicked() {
                                *out = Some(i);
                            }
                        }
                    });
                };
                if self.mode == Mode::Save {
                    ui.horizontal(|ui| {
                        ui.add_sized([label_w, tk::CONTROL_H], egui::Label::new(name_label.as_ref()).halign(Align::Max));
                        let w = ui.available_width();
                        name_row(ui, self, w);
                    });
                    if show_filter {
                        ui.add_space(tk::SPACE_8 - ui.spacing().item_spacing.y);
                        ui.horizontal(|ui| {
                            ui.add_sized([label_w, tk::CONTROL_H], egui::Label::new(t!("w11ui.fd.save_as_type").as_ref()).halign(Align::Max));
                            let w = ui.available_width();
                            filter_combo(ui, self, w, &mut new_filter);
                        });
                    }
                } else {
                    ui.horizontal(|ui| {
                        ui.add_sized([label_w, tk::CONTROL_H], egui::Label::new(name_label.as_ref()).halign(Align::Max));
                        // the filter box ends on the buttons' right edge
                        let w = ui.available_width() - if show_filter { filter_w + ui.spacing().item_spacing.x } else { 0.0 };
                        name_row(ui, self, w);
                        if show_filter {
                            filter_combo(ui, self, ui.available_width(), &mut new_filter);
                        }
                    });
                }
                ui.add_space(tk::SPACE_16 - ui.spacing().item_spacing.y);
                // hàng 2: tuỳ chọn của app bên trái, nút bên phải
                ui.horizontal(|ui| {
                    ui.add_space(label_w - 4.0);
                    let choices = std::mem::take(&mut self.choices);
                    let mut choices = choices;
                    for c in &mut choices {
                        if c.options.is_empty() {
                            let mut b = c.value == "true";
                            if crate::check::checkbox(ui, &mut b, c.label.as_str()).changed() {
                                c.value = b.to_string();
                            }
                        } else {
                            ui.label(c.label.as_str());
                            let cur = c.options.iter().find(|(id, _)| *id == c.value).map(|(_, l)| l.clone()).unwrap_or_default();
                            egui::ComboBox::from_id_salt(self.id.with(("choice", c.id.as_str()))).selected_text(cur).icon(combo_chevron).show_ui(ui, |ui| {
                                for (id, l) in &c.options {
                                    if crate::check::option(ui, *id == c.value, l.as_str()).clicked() {
                                        c.value = id.clone();
                                    }
                                }
                            });
                        }
                        ui.add_space(tk::SPACE_12);
                    }
                    self.choices = choices;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = tk::SPACE_8;
                        if ui.add(crate::button::standard(t!("w11ui.fd.cancel").as_ref()).dialog()).clicked() {
                            cancel = true;
                        }
                        let label = self.accept_text();
                        if primary_button(ui, &label).clicked() {
                            accept = true;
                        }
                    });
                });
            });
        if let Some(i) = new_filter {
            self.change_filter(i);
        }
        if cancel {
            self.finish(None);
        } else if accept {
            self.try_accept();
        }
    }

    fn accept_text(&self) -> String {
        if let Some(l) = &self.accept_label {
            return l.clone();
        }
        match (self.mode, self.save_files.is_empty()) {
            (Mode::Open, _) => t!("w11ui.fd.open").into_owned(),
            (Mode::Save, _) | (Mode::Folder, false) => t!("w11ui.fd.save").into_owned(),
            (Mode::Folder, true) => t!("w11ui.fd.select_folder").into_owned(),
        }
    }

    fn content(&mut self, ui: &mut Ui, evs: &mut Vec<Ev>) {
        if let Some(err) = self.load_error.clone() {
            return empty_state(ui, Icon::Info, true, &err, None);
        }
        if self.loc == Loc::ThisPc {
            return self.this_pc(ui, evs);
        }
        match self.view {
            View::Details => self.details(ui, evs),
            View::Medium => self.icon_grid(ui, evs, vec2(96.0, 100.0), 48.0),
            View::Large => self.icon_grid(ui, evs, vec2(132.0, 148.0), 96.0),
        }
        if self.visible.is_empty() {
            let searching = !self.search.trim().is_empty();
            let msg = if searching { t!("w11ui.fd.no_match") } else { t!("w11ui.fd.empty") };
            // EmptyState over the (empty) list: icon 32, 40 from the top, title 15 bold
            let r = ui.max_rect();
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.min.x, r.min.y + 28.0), r.max)));
            empty_state(&mut child, if searching { Icon::Search } else { Icon::Folder }, false, &msg, None);
        }
    }

    fn details(&mut self, ui: &mut Ui, evs: &mut Vec<Ev>) {
        let avail = ui.available_width();
        let show_type = avail >= 560.0;
        let show_date = avail >= 400.0;
        let mut keys = vec![SortKey::Name];
        if show_date {
            keys.push(SortKey::Modified);
        }
        if show_type {
            keys.push(SortKey::Type);
        }
        keys.push(SortKey::Size);
        // nhãn kiểu tính trước (cần &mut self cho bộ nhớ đệm)
        let types: Vec<String> = if show_type {
            let v: Vec<Entry> = self.visible.iter().map(|&i| self.entries[i].clone()).collect();
            v.iter().map(|e| self.type_label(e)).collect()
        } else {
            vec![]
        };
        let mut table = TableBuilder::new(ui)
            .id_salt((self.id, "details", show_date, show_type))
            .striped(false)
            .resizable(true)
            .sense(Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .auto_shrink([false, false])
            .column(Column::remainder().at_least(160.0).clip(true).resizable(false));
        if show_date {
            table = table.column(Column::initial(140.0).at_least(80.0).clip(true).resizable(true));
        }
        if show_type {
            table = table.column(Column::initial(150.0).at_least(80.0).clip(true).resizable(true));
        }
        table = table.column(Column::initial(86.0).at_least(60.0).clip(true).resizable(true));
        if let Some(r) = self.scroll_to.take() {
            if r < self.visible.len() {
                table = table.scroll_to_row(r, None);
            }
        }
        let mut sort_click = None;
        let mut rename_done = None;
        let (sort, desc) = (self.sort, self.desc);
        let rid = self.id.with("rename");
        let specials = &self.specials;
        let pins = &self.pins;
        let entries = &self.entries;
        let visible = &self.visible;
        let selected = &self.selected;
        let new_folder = &mut self.new_folder;
        table
            // Table: header 22, small 12 text_secondary; the sorted column has a chevron 10
            .header(22.0, |mut h| {
                for &k in &keys {
                    h.col(|ui| {
                        let c = tk::colors(ui.visuals());
                        let g = ui.painter().layout_no_wrap(sort_label(k).to_string(), FontId::proportional(tk::TEXT_SMALL), c.text_secondary);
                        let chev = if sort == k { 6.0 + tk::ICON_XS } else { 0.0 };
                        let size = vec2(g.size().x + chev + 8.0, 22.0);
                        let (r, resp) = if k == SortKey::Size {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.allocate_exact_size(size, Sense::click())).inner
                        } else {
                            ui.allocate_exact_size(size, Sense::click())
                        };
                        if let Some(f) = icons::subtle_fill(ui, &resp, false) {
                            ui.painter().rect_filled(r, tk::RADIUS_SM, f);
                        }
                        let gw = g.size().x;
                        ui.painter().galley(pos2(r.min.x + 4.0, r.center().y - g.size().y / 2.0), g, c.text_secondary);
                        if sort == k {
                            let cr = Rect::from_center_size(pos2(r.min.x + 4.0 + gw + 6.0 + tk::ICON_XS / 2.0, r.center().y), vec2(tk::ICON_XS, tk::ICON_XS));
                            if desc {
                                icons::paint(ui.painter(), cr, Icon::ChevronDown, c.text_secondary);
                            } else {
                                // up: the down chevron turned over
                                let m = |x: f32, y: f32| pos2(cr.min.x + x * cr.width(), cr.min.y + y * cr.height());
                                ui.painter().line(vec![m(0.2, 0.64), m(0.5, 0.34), m(0.8, 0.64)], Stroke::new(tk::icon_stroke(cr.width()), c.text_secondary));
                            }
                        }
                        if resp.clicked() {
                            sort_click = Some(k);
                        }
                    });
                }
            })
            .body(|body| {
                body.rows(tk::ROW_H, visible.len(), |mut row| {
                    let pos = row.index();
                    let e = &entries[visible[pos]];
                    row.set_selected(selected.contains(&e.path));
                    row.col(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                        entry_icon(ui, r, e, specials);
                        ui.add_space(6.0);
                        if let Some(nf) = new_folder.as_mut().filter(|nf| nf.path == e.path) {
                            if let Some(done) = rename_field(ui, nf, rid, f32::INFINITY) {
                                rename_done = Some(done);
                            }
                        } else {
                            let mut txt = RichText::new(&e.name);
                            if e.hidden {
                                txt = txt.color(tk::colors(ui.visuals()).text_secondary);
                            }
                            ui.add(egui::Label::new(txt).selectable(false).truncate());
                        }
                    });
                    if show_date {
                        row.col(|ui| {
                            ui.add(egui::Label::new(RichText::new(fsys::fmt_time(e.modified)).color(tk::colors(ui.visuals()).text_secondary)).selectable(false).truncate());
                        });
                    }
                    if show_type {
                        row.col(|ui| {
                            ui.add(egui::Label::new(RichText::new(&types[pos]).color(tk::colors(ui.visuals()).text_secondary)).selectable(false).truncate());
                        });
                    }
                    row.col(|ui| {
                        if !e.is_dir {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.add_space(4.0);
                                ui.add(egui::Label::new(RichText::new(fsys::human_size(e.size)).color(tk::colors(ui.visuals()).text_secondary)).selectable(false));
                            });
                        }
                    });
                    item_events(&row.response(), pos, evs, e.is_dir.then(|| (e.path.as_path(), pins.contains(&e.path))));
                });
            });
        if let Some(k) = sort_click {
            if self.sort == k {
                self.desc = !self.desc;
            } else {
                self.sort = k;
                self.desc = false;
            }
            self.resort();
        }
        if let Some(commit) = rename_done {
            if commit {
                self.finish_new_folder();
            } else {
                self.new_folder = None;
            }
        }
    }

    fn icon_grid(&mut self, ui: &mut Ui, evs: &mut Vec<Ev>, tile: egui::Vec2, icon: f32) {
        let gap = 4.0;
        let cols = (((ui.available_width() - 8.0 + gap) / (tile.x + gap)).floor() as usize).max(1);
        self.icon_cols = cols;
        let scroll_to = self.scroll_to.take();
        let mut rename_done = None;
        let rid = self.id.with("rename");
        let (entries, visible, selected, specials, pins) = (&self.entries, &self.visible, &self.selected, &self.specials, &self.pins);
        let new_folder = &mut self.new_folder;
        let resp = egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            ui.add_space(4.0);
            for (r, chunk) in visible.chunks(cols).enumerate() {
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    for (c, &idx) in chunk.iter().enumerate() {
                        let pos = r * cols + c;
                        let e = &entries[idx];
                        let (rect, resp) = ui.allocate_exact_size(tile, Sense::click());
                        if scroll_to == Some(pos) {
                            ui.scroll_to_rect(rect, None);
                        }
                        if ui.is_rect_visible(rect) {
                            let sel = selected.contains(&e.path);
                            let p = ui.painter();
                            // content selection: accent_tint; hover: subtle_hover (radius 6)
                            let c = tk::colors(ui.visuals());
                            if sel {
                                p.rect_filled(rect, tk::RADIUS_MD, c.accent_tint);
                            } else if resp.hovered() {
                                p.rect_filled(rect, tk::RADIUS_MD, c.subtle_hover);
                            }
                            let icon_rect = Rect::from_center_size(pos2(rect.center().x, rect.min.y + 6.0 + icon / 2.0), vec2(icon, icon));
                            let thumb = (e.kind == FileKind::Image && e.size < 40 * 1024 * 1024 && e.ext != "svg") || e.kind == FileKind::Video;
                            // thumbnail chưa có: hiện icon loại tệp, không hiện vòng xoay
                            let img = thumb.then(|| {
                                egui::Image::new(crate::xdg::file_uri(&e.path))
                                    .maintain_aspect_ratio(true)
                                    .fit_to_exact_size(icon_rect.size())
                                    .corner_radius(tk::RADIUS_SM)
                                    .show_loading_spinner(false)
                            });
                            let ready = img.as_ref().is_some_and(|i| matches!(i.load_for_size(ui.ctx(), icon_rect.size()), Ok(egui::load::TexturePoll::Ready { .. })));
                            match img {
                                Some(img) if ready => img.paint_at(ui, icon_rect),
                                _ => entry_icon(ui, icon_rect, e, specials),
                            }
                            let name_rect = Rect::from_min_max(pos2(rect.min.x + 4.0, icon_rect.max.y + 6.0), pos2(rect.max.x - 4.0, rect.max.y - 2.0));
                            if let Some(nf) = new_folder.as_mut().filter(|nf| nf.path == e.path) {
                                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(name_rect));
                                if let Some(d) = rename_field(&mut child, nf, rid, name_rect.width()) {
                                    rename_done = Some(d);
                                }
                            } else {
                                let mut job = egui::text::LayoutJob::simple(
                                    e.name.clone(),
                                    FontId::proportional(tk::TEXT_SMALL),
                                    if e.hidden { tk::colors(ui.visuals()).text_secondary } else { ui.visuals().text_color() },
                                    name_rect.width(),
                                );
                                job.wrap.max_rows = 2;
                                job.wrap.break_anywhere = true;
                                job.halign = Align::Center;
                                let galley = ui.painter().layout_job(job);
                                ui.painter().galley(pos2(name_rect.center().x, name_rect.min.y), galley, ui.visuals().text_color());
                            }
                        }
                        let resp = resp.on_hover_text_at_pointer(&e.name);
                        item_events(&resp, pos, evs, e.is_dir.then(|| (e.path.as_path(), pins.contains(&e.path))));
                    }
                });
            }
            ui.add_space(8.0);
        });
        let _ = resp;
        if let Some(commit) = rename_done {
            if commit {
                self.finish_new_folder();
            } else {
                self.new_folder = None;
            }
        }
    }

    fn this_pc(&mut self, ui: &mut Ui, evs: &mut Vec<Ev>) {
        let tile = vec2(250.0, 58.0);
        let gap = 6.0;
        let cols = (((ui.available_width() - 16.0 + gap) / (tile.x + gap)).floor() as usize).max(1);
        self.icon_cols = cols;
        let scroll_to = self.scroll_to.take();
        let nfolders = self.visible.iter().filter(|&&i| !self.drives.iter().any(|d| d.mount == self.entries[i].path)).count();
        let (entries, visible, selected, specials, drives) = (&self.entries, &self.visible, &self.selected, &self.specials, &self.drives);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            let sections = [(t!("w11ui.fd.folders"), 0..nfolders), (t!("w11ui.fd.drives"), nfolders..visible.len())];
            for (title, range) in sections {
                if range.is_empty() {
                    continue;
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new(title.as_ref()).strong().size(tk::TEXT_SUBTITLE));
                });
                ui.add_space(2.0);
                let idxs: Vec<usize> = range.collect();
                for chunk in idxs.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        for &pos in chunk {
                            let e = &entries[visible[pos]];
                            let (rect, resp) = ui.allocate_exact_size(tile, Sense::click());
                            if scroll_to == Some(pos) {
                                ui.scroll_to_rect(rect, None);
                            }
                            let p = ui.painter();
                            let tc = tk::colors(ui.visuals());
                            if selected.contains(&e.path) {
                                p.rect_filled(rect, tk::RADIUS_MD, tc.accent_tint);
                            } else if resp.hovered() {
                                p.rect_filled(rect, tk::RADIUS_MD, tc.subtle_hover);
                            }
                            let ir = Rect::from_center_size(pos2(rect.min.x + 28.0, rect.center().y), vec2(36.0, 36.0));
                            let drive = drives.iter().find(|d| d.mount == e.path);
                            match drive {
                                Some(d) => drive_icon(ui, ir, d),
                                None => entry_icon(ui, ir, e, specials),
                            }
                            let x = ir.max.x + 10.0;
                            let text_w = rect.max.x - x - 8.0;
                            let col = ui.visuals().text_color();
                            match drive {
                                Some(d) => {
                                    let g = ui.painter().layout_no_wrap(e.name.clone(), FontId::proportional(tk::TEXT_BODY), col);
                                    ui.painter().with_clip_rect(rect).galley(pos2(x, rect.min.y + 6.0), g, col);
                                    let bar = Rect::from_min_size(pos2(x, rect.min.y + 26.0), vec2(text_w, 6.0));
                                    ui.painter().rect_filled(bar, 2.0, ui.visuals().widgets.inactive.bg_fill);
                                    if d.total > 0 {
                                        let used = 1.0 - d.free as f32 / d.total as f32;
                                        let full = used > 0.9;
                                        let c = if full { tc.danger } else { tc.accent };
                                        ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * used, bar.height())), 2.0, c);
                                        let s = t!("w11ui.fd.free_of", free = fsys::human_size(d.free), total = fsys::human_size(d.total));
                                        ui.painter().text(pos2(x, rect.min.y + 36.0), Align2::LEFT_TOP, s, FontId::proportional(tk::TEXT_CAPTION), tc.text_secondary);
                                    }
                                }
                                None => {
                                    ui.painter().text(pos2(x, rect.center().y), Align2::LEFT_CENTER, &e.name, FontId::proportional(tk::TEXT_BODY), col);
                                }
                            }
                            item_events(&resp.on_hover_text(e.path.display().to_string()), pos, evs, None);
                        }
                    });
                }
            }
        });
    }

    fn popups(&mut self, ctx: &egui::Context) {
        let Some(p) = &self.popup else { return };
        let title = self.window_title();
        let (text, question) = match p {
            Popup::Overwrite(paths, _) => (overwrite_text(paths), true),
            Popup::Error(m) => (m.clone(), false),
        };
        let mut answer: Option<bool> = None;
        let lines = text.lines().count().max(1) as f32;
        let h = 110.0 + lines * 18.0;
        let open = chrome::dialog_window(ctx, &format!("{:?}", self.id.with("popup")), &title, [460.0, h.min(420.0)], |ui| {
            let c = tk::colors(ui.visuals());
            chrome::dialog_body(
                ui,
                |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = tk::SPACE_12;
                        let (r, _) = ui.allocate_exact_size(vec2(tk::ICON_XL, tk::ICON_XL), Sense::hover());
                        ui.painter().circle_filled(r.center(), 15.0, if question { c.accent } else { c.danger });
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, if question { "?" } else { "!" }, FontId::proportional(tk::TEXT_TITLE), c.on_accent);
                        ui.vertical(|ui| {
                            ui.add_space(tk::SPACE_4);
                            ui.label(&text);
                        });
                    });
                },
                |ui| {
                    if question {
                        // mặc định là "No" như Windows: Enter không ghi đè nhầm
                        if ui.add(crate::button::standard(t!("w11ui.fd.no").as_ref()).dialog()).clicked() {
                            answer = Some(false);
                        }
                        if ui.add(crate::button::standard(t!("w11ui.fd.yes").as_ref()).dialog()).clicked() {
                            answer = Some(true);
                        }
                        if ui.input(|i| i.key_pressed(Key::Y)) {
                            answer = Some(true);
                        }
                        if ui.input(|i| i.key_pressed(Key::N) || i.key_pressed(Key::Enter)) {
                            answer = Some(false);
                        }
                    } else if primary_button(ui, &t!("w11ui.fd.ok")).clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                        answer = Some(true);
                    }
                },
            );
        });
        if !open && answer.is_none() {
            answer = Some(false);
        }
        if let Some(a) = answer {
            self.answer(a);
        }
    }
}

fn dir_entry(p: &Path, name: &str) -> Entry {
    Entry {
        name: name.to_string(),
        lname: name.to_lowercase(),
        path: p.to_path_buf(),
        is_dir: true,
        size: 0,
        modified: None,
        hidden: false,
        kind: FileKind::Folder,
        ext: String::new(),
        mime: None,
    }
}

fn overwrite_text(paths: &[PathBuf]) -> String {
    let name = |p: &PathBuf| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if let [p] = paths {
        t!("w11ui.fd.replace_one", name = name(p)).into_owned()
    } else {
        let mut list: Vec<String> = paths.iter().take(8).map(name).collect();
        if paths.len() > 8 {
            list.push("…".into());
        }
        t!("w11ui.fd.replace_many", names = list.join("\n")).into_owned()
    }
}

/// `"a.txt" "b.txt"` -> [a.txt, b.txt]; không có ngoặc kép thì cả chuỗi là một tên.
fn parse_names(s: &str) -> Vec<String> {
    let s = s.trim();
    if s.is_empty() {
        return vec![];
    }
    if !s.starts_with('"') {
        return vec![s.to_string()];
    }
    let mut out = vec![];
    let mut cur = String::new();
    let mut inq = false;
    for c in s.chars() {
        match c {
            '"' if inq => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                inq = false;
            }
            '"' => inq = true,
            c if inq => cur.push(c),
            _ => {}
        }
    }
    if inq && !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

fn sort_label(k: SortKey) -> String {
    match k {
        SortKey::Name => t!("w11ui.fd.col_name"),
        SortKey::Modified => t!("w11ui.fd.col_modified"),
        SortKey::Type => t!("w11ui.fd.col_type"),
        SortKey::Size => t!("w11ui.fd.col_size"),
    }
    .into_owned()
}

/// `p` nếu còn là thư mục, không thì thư mục cha gần nhất còn tồn tại (trừ `/`).
fn nearest_dir(p: &Path) -> Option<PathBuf> {
    p.ancestors().find(|a| a.is_dir()).filter(|a| a.parent().is_some() || p == Path::new("/")).map(Path::to_path_buf)
}

/// Nút chính (màu nhấn) như nút Open / Save của Windows 11.
/// EmptyState: icon 32 (`text_secondary`, or `danger` for an error) 40 from the top, 12 to the
/// title (15 bold), then the line in `text_secondary` (as fexplorer).
fn empty_state(ui: &mut Ui, icon: Icon, error: bool, title: &str, line: Option<&str>) {
    ui.add_space(tk::SPACE_32 + tk::SPACE_8 - tk::INSET_PANE as f32);
    ui.vertical_centered(|ui| {
        let c = tk::colors(ui.visuals());
        let (r, _) = ui.allocate_exact_size(vec2(tk::ICON_XL, tk::ICON_XL), Sense::hover());
        icons::paint(ui.painter(), r, icon, if error { c.danger } else { c.text_secondary });
        ui.add_space(tk::SPACE_12 - ui.spacing().item_spacing.y);
        ui.label(RichText::new(title).strong().size(tk::TEXT_SUBTITLE));
        if let Some(l) = line {
            ui.label(RichText::new(l).color(c.text_secondary));
        }
    });
}

/// Dropdown arrow: chevron 10 in text_secondary (as the env / view buttons), not egui's triangle.
fn combo_chevron(ui: &Ui, rect: Rect, _v: &egui::style::WidgetVisuals, _open: bool) {
    let r = Rect::from_center_size(rect.center(), vec2(tk::ICON_XS, tk::ICON_XS));
    icons::paint(ui.painter(), r, Icon::ChevronDown, tk::colors(ui.visuals()).text_secondary);
}

fn primary_button(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(crate::button::accent(text).dialog())
}

/// Bấm / bấm đúp một mục; `dir`: mục là thư mục (đường dẫn, đang ghim) thì chuột phải có menu ghim.
fn item_events(resp: &egui::Response, pos: usize, evs: &mut Vec<Ev>, dir: Option<(&Path, bool)>) {
    if resp.double_clicked() {
        evs.push(Ev::Double(pos));
    } else if resp.clicked() {
        evs.push(Ev::Click(pos, resp.ctx.input(|i| i.modifiers)));
    }
    if let Some((p, pinned)) = dir {
        if resp.secondary_clicked() && !resp.ctx.input(|i| i.modifiers.any()) {
            evs.push(Ev::Click(pos, Modifiers::NONE));
        }
        resp.context_menu(|ui| {
            if let Some(ev) = pin_menu(ui, p, pinned) {
                evs.push(ev);
            }
        });
    }
}

/// Menu chuột phải của một thư mục: ghim / bỏ ghim ở Quick access.
fn pin_menu(ui: &mut Ui, p: &Path, pinned: bool) -> Option<Ev> {
    ctxmenu::begin(ui);
    let key = if pinned { "w11ui.fd.unpin" } else { "w11ui.fd.pin" };
    if ctxmenu::item(ui, Some(Icon::Pin), &t!(key), "", true).clicked() {
        ui.close();
        return Some(Ev::Pin(p.to_path_buf(), !pinned));
    }
    None
}

fn entry_icon(ui: &Ui, r: Rect, e: &Entry, specials: &[(PathBuf, Icon)]) {
    if e.is_dir {
        match specials.iter().find(|(p, _)| *p == e.path) {
            Some((_, i)) => icons::place(ui, r, *i),
            None => icons::folder(ui, r),
        }
    } else {
        icons::file(ui, r, e.kind, &e.ext);
    }
}

fn drive_icon(ui: &Ui, r: Rect, d: &Drive) {
    let kind = if d.removable {
        icons::DriveKind::Usb
    } else if d.system {
        icons::DriveKind::System
    } else {
        icons::DriveKind::Disk
    };
    icons::paint_drive(ui.painter(), r, kind);
}

/// Ô đổi tên thư mục mới; `Some(true)` = xong (Enter / bấm ra ngoài), `Some(false)` = bỏ.
fn rename_field(ui: &mut Ui, nf: &mut NewFolder, id: Id, width: f32) -> Option<bool> {
    let o = TextEdit::singleline(&mut nf.text).id(id).desired_width(width).show(ui);
    textinput::field(ui, &o, &nf.text);
    let resp = o.response.response;
    if !nf.focused {
        nf.focused = true;
        resp.request_focus();
        let n = nf.text.chars().count();
        if let Some(mut st) = TextEdit::load_state(ui.ctx(), id) {
            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
            st.store(ui.ctx(), id);
        }
        None
    } else if resp.lost_focus() {
        Some(true)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(parse_names("\"a b.txt\" \"c.txt\""), vec!["a b.txt", "c.txt"]);
        assert_eq!(parse_names(" one.txt "), vec!["one.txt"]);
        assert!(parse_names("  ").is_empty());
    }

    #[test]
    fn filters() {
        let f = Filter::globs("Text", &["*.[tT][xX][tT]"]);
        assert_eq!(f.simple_ext().as_deref(), Some("txt"));
        assert_eq!(f.label(), "Text (*.txt)");
        assert_eq!(Filter::globs("All", &["*"]).simple_ext(), None);
    }
}
