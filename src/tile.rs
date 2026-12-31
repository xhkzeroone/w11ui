//! Live tile: app gửi nội dung cho tile của nó trên Start screen (wdock), dock vẽ theo mẫu.
//!
//! App không tự vẽ tile và không cần đang chạy. Nó (hoặc lệnh `--tile` của nó, dock chạy theo
//! lịch) ghi một [`Tile`] vào `$XDG_CACHE_HOME/w11ui/tiles/<desktop-id>.json` bằng [`publish`];
//! dock theo dõi thư mục đó ([`watch`]), đọc lại bằng [`read`] và vẽ theo [`Template`] của
//! từng [`Frame`]. Luật vẽ: `docs/design/6-tiles.md`.
//!
//! ```ignore
//! // trong app, hoặc `myapp --tile` (không mở cửa sổ: lấy dữ liệu, ghi, thoát)
//! use w11ui::tile::{Frame, Template, Tile};
//! let t = Tile {
//!     frames: vec![Frame { template: Template::BigText, title: "Hà Nội".into(), big: "24°".into(),
//!                          lines: vec!["Mây rải rác".into()], ..Default::default() }],
//!     expires: Some(w11ui::tile::now() + 3 * 3600),
//!     ..Default::default()
//! };
//! w11ui::tile::publish("io.github.xhkzeroone.wweather", &t)?;
//! ```
//!
//! Để dock tự cập nhật khi app không chạy, thêm vào `[Desktop Entry]` của app:
//!
//! ```text
//! X-W11-Tile=wweather --tile
//! X-W11-Tile-Interval=1800
//! ```

use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// File tile lớn hơn thế này thì bỏ (tile chỉ có vài dòng chữ và đường dẫn ảnh).
pub const MAX_BYTES: u64 = 256 * 1024;
/// Số frame tối đa dock lật qua; thừa thì bỏ.
pub const MAX_FRAMES: usize = 8;
/// Số dòng tối đa của một frame.
pub const MAX_LINES: usize = 6;

/// Key trong `[Desktop Entry]`: lệnh cập nhật tile (dòng `Exec` không có `%f`/`%u`).
pub const KEY_EXEC: &str = "X-W11-Tile";
/// Key trong `[Desktop Entry]`: chu kỳ chạy lệnh cập nhật, giây.
pub const KEY_INTERVAL: &str = "X-W11-Tile-Interval";
/// Chu kỳ khi không ghi [`KEY_INTERVAL`].
pub const DEFAULT_INTERVAL: Duration = Duration::from_secs(30 * 60);
/// Chu kỳ ngắn nhất / dài nhất dock chấp nhận.
pub const MIN_INTERVAL: Duration = Duration::from_secs(5 * 60);
pub const MAX_INTERVAL: Duration = Duration::from_secs(24 * 3600);

/// Cỡ tile trên lưới của Start screen; một ô (small) là 1 × 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    Small,
    Medium,
    Wide,
    Large,
}

impl Size {
    pub const ALL: [Size; 4] = [Size::Small, Size::Medium, Size::Wide, Size::Large];

    /// (cột, hàng) trên lưới.
    pub fn cells(self) -> (u8, u8) {
        match self {
            Size::Small => (1, 1),
            Size::Medium => (2, 2),
            Size::Wide => (4, 2),
            Size::Large => (4, 4),
        }
    }
}

/// Cách dock vẽ một frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Template {
    /// Icon của app ở giữa (như tile tĩnh); `title` nếu có thay tên app.
    Icon,
    /// `title` đậm rồi `lines`.
    #[default]
    Text,
    /// `big` cỡ to (nhiệt độ, ngày), `title` và `lines` bên cạnh / bên dưới.
    BigText,
    /// `image` phủ kín tile, `title` trên dải mờ ở đáy.
    Image,
    /// `image` phủ kín, rồi trượt lên lộ `title` và `lines` (một frame, hai nửa).
    Peek,
    /// Mỗi dòng của `lines` là một mục (lịch, hộp thư), `title` là đầu đề.
    List,
    /// Mẫu mà bản dock này chưa biết: frame bị bỏ, không làm hỏng cả tile.
    #[serde(other)]
    Unknown,
}

/// Một mặt của tile; dock lật lần lượt qua các frame.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Frame {
    pub template: Template,
    /// Chỉ hiện ở các cỡ này; rỗng = mọi cỡ.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sizes: Vec<Size>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub big: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
    /// Đường dẫn tuyệt đối tới ảnh (PNG, JPEG, SVG…); dock không tải từ mạng.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<PathBuf>,
}

impl Frame {
    pub fn fits(&self, size: Size) -> bool {
        self.sizes.is_empty() || self.sizes.contains(&size)
    }
}

/// Nội dung live của tile một app.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tile {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<Frame>,
    /// Số ở góc (thư chưa đọc, việc hôm nay); 0 hay không có thì không hiện.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub badge: Option<u32>,
    /// `#rrggbb`: màu nhấn của tile (Fluent: pha vào nền glass, không phải ô màu đặc).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    /// Giây Unix: sau lúc này nội dung đã cũ, dock quay về tile tĩnh.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires: Option<u64>,
}

impl Tile {
    /// Các frame hiện được ở cỡ `size`, theo thứ tự.
    pub fn frames_for(&self, size: Size) -> impl Iterator<Item = &Frame> {
        self.frames.iter().filter(move |f| f.fits(size))
    }

    /// [`Tile::accent`] đã đọc; sai cú pháp thì `None`.
    pub fn accent_color(&self) -> Option<egui::Color32> {
        let h = self.accent.as_deref()?.strip_prefix('#')?;
        if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
        Some(egui::Color32::from_rgb(c(0)?, c(2)?, c(4)?))
    }

    /// Đã hết hạn lúc `now` (giây Unix)?
    pub fn expired(&self, now: u64) -> bool {
        self.expires.is_some_and(|e| e <= now)
    }

    /// Bỏ những gì dock không vẽ được hoặc quá giới hạn; `None` nếu không còn gì để hiện.
    fn clean(mut self, now: u64) -> Option<Tile> {
        if self.expired(now) {
            return None;
        }
        self.frames.retain(|f| f.template != Template::Unknown);
        self.frames.truncate(MAX_FRAMES);
        for f in &mut self.frames {
            f.lines.truncate(MAX_LINES);
            if f.image.as_deref().is_some_and(|p| !p.is_absolute()) {
                f.image = None;
            }
        }
        if self.badge == Some(0) {
            self.badge = None;
        }
        if self.accent.is_some() && self.accent_color().is_none() {
            self.accent = None;
        }
        (!self.frames.is_empty() || self.badge.is_some()).then_some(self)
    }
}

/// Giây Unix hiện tại.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Thư mục chứa file tile của mọi app.
pub fn dir() -> PathBuf {
    let base = match std::env::var_os("XDG_CACHE_HOME") {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => crate::xdg::home().join(".cache"),
    };
    base.join("w11ui").join("tiles")
}

/// Desktop file ID (có hay không có `.desktop`) → tên dùng trong thư mục tile.
fn id(app_id: &str) -> Option<&str> {
    let id = app_id.strip_suffix(".desktop").unwrap_or(app_id);
    let ok = !id.is_empty()
        && id.len() <= 200
        && !id.starts_with('.')
        && !id.contains(['/', '\0']);
    ok.then_some(id)
}

/// File tile của `app_id` (desktop file ID); `None` nếu ID không hợp lệ.
pub fn path(app_id: &str) -> Option<PathBuf> {
    Some(dir().join(format!("{}.json", id(app_id)?)))
}

fn bad_id() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "tile: desktop file ID không hợp lệ")
}

/// Ghi tile của `app_id` (ghi file tạm rồi đổi tên: dock không bao giờ đọc phải file ghi dở).
pub fn publish(app_id: &str, tile: &Tile) -> io::Result<()> {
    publish_in(&dir(), app_id, tile)
}

fn publish_in(d: &Path, app_id: &str, tile: &Tile) -> io::Result<()> {
    let id = id(app_id).ok_or_else(bad_id)?;
    std::fs::create_dir_all(d)?;
    let json = serde_json::to_vec(tile).map_err(io::Error::other)?;
    let tmp = d.join(format!(".{id}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, d.join(format!("{id}.json"))).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Xoá tile của `app_id`: dock quay về tile tĩnh (vd. người dùng tắt live tile trong app).
pub fn clear(app_id: &str) -> io::Result<()> {
    clear_in(&dir(), app_id)
}

fn clear_in(d: &Path, app_id: &str) -> io::Result<()> {
    let id = id(app_id).ok_or_else(bad_id)?;
    match std::fs::remove_file(d.join(format!("{id}.json"))) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Tile hiện tại của `app_id`; `None` nếu chưa có, hỏng, quá lớn, hết hạn hoặc rỗng.
pub fn read(app_id: &str) -> Option<Tile> {
    read_path(&path(app_id)?)
}

/// Như [`read`], từ một file cụ thể.
pub fn read_path(p: &Path) -> Option<Tile> {
    use std::io::Read;
    let f = std::fs::File::open(p).ok()?;
    if f.metadata().ok()?.len() > MAX_BYTES {
        return None;
    }
    let mut buf = Vec::new();
    f.take(MAX_BYTES).read_to_end(&mut buf).ok()?;
    serde_json::from_slice::<Tile>(&buf).ok()?.clean(now())
}

/// Lệnh cập nhật tile của một app, đọc từ desktop entry của nó.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Updater {
    /// Dòng lệnh như `Exec=` (tách bằng luật desktop entry).
    pub exec: String,
    pub interval: Duration,
}

/// Đọc [`KEY_EXEC`] / [`KEY_INTERVAL`] trong nhóm `[Desktop Entry]` của nội dung một file
/// `.desktop`. `None` nếu app không có lệnh cập nhật tile.
pub fn updater(desktop_entry: &str) -> Option<Updater> {
    let mut group = "";
    let (mut exec, mut secs) = (None, None);
    for line in desktop_entry.lines().map(str::trim) {
        if let Some(g) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            group = g;
            continue;
        }
        if group != "Desktop Entry" {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        match k.trim() {
            KEY_EXEC => exec = Some(v.trim().to_string()).filter(|s| !s.is_empty()),
            KEY_INTERVAL => secs = v.trim().parse::<u64>().ok(),
            _ => {}
        }
    }
    let interval = secs
        .map(Duration::from_secs)
        .unwrap_or(DEFAULT_INTERVAL)
        .clamp(MIN_INTERVAL, MAX_INTERVAL);
    Some(Updater { exec: exec?, interval })
}

/// Theo dõi thư mục tile (inotify, một luồng nền): gọi `on_change(desktop_id)` mỗi khi tile
/// của một app được ghi hoặc xoá; luồng đọc lại bằng [`read`]. Tạo thư mục nếu chưa có.
pub fn watch(on_change: impl Fn(&str) + Send + 'static) -> io::Result<()> {
    watch_in(&dir(), on_change)
}

fn watch_in(d: &Path, on_change: impl Fn(&str) + Send + 'static) -> io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    std::fs::create_dir_all(d)?;
    let cpath = CString::new(d.as_os_str().as_bytes()).map_err(io::Error::other)?;
    // SAFETY: lời gọi hệ thống thuần, kiểm tra kết quả ngay sau.
    let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let mask = libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_DELETE | libc::IN_MOVED_FROM;
    // SAFETY: fd vừa mở, cpath là chuỗi kết thúc bằng NUL.
    if unsafe { libc::inotify_add_watch(fd, cpath.as_ptr(), mask) } < 0 {
        let e = io::Error::last_os_error();
        // SAFETY: fd của ta, chưa dùng ở đâu khác.
        unsafe { libc::close(fd) };
        return Err(e);
    }
    std::thread::Builder::new().name("w11ui-tile-watch".into()).spawn(move || {
        let mut buf = [0u8; 8192];
        let head = std::mem::size_of::<libc::inotify_event>();
        loop {
            // SAFETY: buf đủ chỗ cho n byte, fd còn mở suốt vòng đời luồng.
            let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
            if n < 0 {
                if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                break;
            }
            let n = n as usize;
            let mut off = 0;
            while off + head <= n {
                // SAFETY: còn ít nhất `head` byte; đọc không cần căn lề.
                let ev: libc::inotify_event =
                    unsafe { std::ptr::read_unaligned(buf.as_ptr().add(off).cast()) };
                let name_end = (off + head + ev.len as usize).min(n);
                let raw = &buf[off + head..name_end];
                let name = &raw[..raw.iter().position(|&b| b == 0).unwrap_or(raw.len())];
                if let Some(id) = std::str::from_utf8(name)
                    .ok()
                    .and_then(|s| s.strip_suffix(".json"))
                    .filter(|s| !s.starts_with('.'))
                {
                    on_change(id);
                }
                off = name_end;
            }
        }
        // SAFETY: fd của luồng này, không ai khác đóng.
        unsafe { libc::close(fd) };
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weather() -> Tile {
        Tile {
            frames: vec![
                Frame {
                    template: Template::BigText,
                    title: "Hà Nội".into(),
                    big: "24°".into(),
                    lines: vec!["Mây rải rác".into()],
                    ..Default::default()
                },
                Frame { template: Template::Text, sizes: vec![Size::Wide, Size::Large],
                        lines: vec!["Mai: mưa nhỏ".into()], ..Default::default() },
            ],
            accent: Some("#2d7d9a".into()),
            ..Default::default()
        }
    }

    #[test]
    fn json_round_trip_and_unknown_fields() {
        let t = weather();
        let s = serde_json::to_string(&t).unwrap();
        assert!(!s.contains("\"image\""), "trường rỗng không được ghi: {s}");
        let back: Tile = serde_json::from_str(&s).unwrap();
        assert_eq!(back, t);
        // trường và mẫu của bản mới hơn không làm hỏng tile
        let newer = r#"{"frames":[{"template":"hologram","title":"x"},{"title":"ok"}],"glow":true}"#;
        let t = serde_json::from_str::<Tile>(newer).unwrap().clean(0).unwrap();
        assert_eq!(t.frames.len(), 1);
        assert_eq!(t.frames[0].template, Template::Text);
    }

    #[test]
    fn clean_limits() {
        let mut t = weather();
        t.expires = Some(100);
        assert!(t.clone().clean(100).is_none());
        let t = t.clean(99).unwrap();
        assert_eq!(t.accent_color(), Some(egui::Color32::from_rgb(0x2d, 0x7d, 0x9a)));
        let bad = Tile {
            frames: vec![Frame { image: Some("rel/a.png".into()), lines: vec!["l".into(); 20],
                                 ..Default::default() }; 20],
            badge: Some(0),
            accent: Some("blue".into()),
            ..Default::default()
        }
        .clean(0)
        .unwrap();
        assert_eq!(bad.frames.len(), MAX_FRAMES);
        assert_eq!(bad.frames[0].lines.len(), MAX_LINES);
        assert_eq!((bad.frames[0].image.clone(), bad.badge, bad.accent), (None, None, None));
        assert!(Tile::default().clean(0).is_none());
        assert!(Tile { badge: Some(3), ..Default::default() }.clean(0).is_some());
    }

    #[test]
    fn frames_per_size() {
        let t = weather();
        assert_eq!(t.frames_for(Size::Medium).count(), 1);
        assert_eq!(t.frames_for(Size::Wide).count(), 2);
    }

    #[test]
    fn ids() {
        assert_eq!(id("org.kde.kate.desktop"), Some("org.kde.kate"));
        assert_eq!(id("wweather"), Some("wweather"));
        for bad in ["", ".desktop", "../x", "a/b", ".hidden"] {
            assert_eq!(id(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn updater_from_desktop_entry() {
        let e = "[Desktop Entry]\nName=Weather\nX-W11-Tile=wweather --tile\nX-W11-Tile-Interval=60\n\
                 [Desktop Action x]\nX-W11-Tile=other\n";
        let u = updater(e).unwrap();
        assert_eq!(u.exec, "wweather --tile");
        assert_eq!(u.interval, MIN_INTERVAL);
        let u = updater("[Desktop Entry]\nX-W11-Tile = a --tile\n").unwrap();
        assert_eq!((u.exec.as_str(), u.interval), ("a --tile", DEFAULT_INTERVAL));
        assert!(updater("[Desktop Entry]\nName=x\n[Desktop Action y]\nX-W11-Tile=z\n").is_none());
    }

    #[test]
    fn publish_read_clear_watch() {
        let tmp = std::env::temp_dir().join(format!("w11ui-tile-test-{}", std::process::id()));
        let file = tmp.join("io.test.app.json");
        let (tx, rx) = std::sync::mpsc::channel();
        watch_in(&tmp, move |id| { let _ = tx.send(id.to_string()); }).unwrap();
        let t = weather();
        publish_in(&tmp, "io.test.app.desktop", &t).unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), "io.test.app");
        assert_eq!(read_path(&file), Some(t));
        let names: Vec<_> = std::fs::read_dir(&tmp).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(names, vec![std::ffi::OsString::from("io.test.app.json")], "không còn file tạm");
        clear_in(&tmp, "io.test.app").unwrap();
        clear_in(&tmp, "io.test.app").unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), "io.test.app");
        assert_eq!(read_path(&file), None);
        assert!(publish_in(&tmp, "../evil", &Tile::default()).is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
