//! Phần hệ thống tệp của hộp thoại: đọc thư mục, ổ đĩa, khớp bộ lọc, sắp xếp, định dạng.

use std::collections::HashMap;
use std::ffi::CString;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::icons::FileKind;

#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub name: String,
    /// Tên viết thường (tìm kiếm, sắp xếp theo kiểu)
    pub lname: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub hidden: bool,
    pub kind: FileKind,
    pub ext: String,
    /// MIME theo tên kèm các kiểu cha (tính khi cần, cho bộ lọc theo MIME)
    pub mime: Option<Vec<String>>,
}

pub(super) fn list_dir(dir: &Path) -> io::Result<Vec<Entry>> {
    let mut out = Vec::new();
    for item in fs::read_dir(dir)? {
        let Ok(item) = item else { continue };
        let name = item.file_name().to_string_lossy().to_string();
        let path = item.path();
        let lmeta = item.metadata().ok();
        let is_symlink = lmeta.as_ref().is_some_and(|m| m.file_type().is_symlink());
        // theo symlink để biết đích là thư mục hay tệp
        let meta = if is_symlink { fs::metadata(&path).ok().or(lmeta) } else { lmeta };
        let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
        let mode = meta.as_ref().map(|m| m.permissions().mode()).unwrap_or(0);
        let ext = if is_dir { String::new() } else { ext_of(&name) };
        out.push(Entry {
            kind: kind_of(&ext, is_dir, mode),
            ext,
            size: if is_dir { 0 } else { meta.as_ref().map(|m| m.len()).unwrap_or(0) },
            modified: meta.as_ref().and_then(|m| m.modified().ok()),
            hidden: name.starts_with('.'),
            lname: name.to_lowercase(),
            name,
            path,
            is_dir,
            mime: None,
        });
    }
    Ok(out)
}

pub(super) fn ext_of(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, e)) if !stem.is_empty() => e.to_lowercase(),
        _ => String::new(),
    }
}

pub(super) fn kind_of(ext: &str, is_dir: bool, mode: u32) -> FileKind {
    use FileKind as K;
    if is_dir {
        return K::Folder;
    }
    match ext {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "svg" | "tif" | "tiff" | "avif" | "heic" | "jxl" => K::Image,
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "wmv" | "flv" | "m4v" => K::Video,
        "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" | "aac" | "wma" => K::Audio,
        "txt" | "md" | "log" | "ini" | "cfg" | "conf" | "csv" | "nfo" | "rst" => K::Text,
        "rs" | "c" | "h" | "cpp" | "hpp" | "cc" | "py" | "js" | "ts" | "tsx" | "jsx" | "json" | "toml" | "yaml" | "yml" | "sh" | "bash" | "zsh" | "fish"
        | "html" | "htm" | "css" | "scss" | "xml" | "java" | "kt" | "go" | "rb" | "php" | "lua" | "sql" | "cs" | "swift" | "zig" | "nix" | "vue"
        | "svelte" => K::Code,
        "zip" | "tar" | "gz" | "xz" | "zst" | "bz2" | "7z" | "rar" | "tgz" | "deb" | "rpm" | "pkg" | "iso" => K::Archive,
        "pdf" => K::Pdf,
        "doc" | "docx" | "odt" | "xls" | "xlsx" | "ods" | "ppt" | "pptx" | "odp" | "rtf" | "epub" => K::Document,
        "exe" | "appimage" | "bin" | "run" => K::Executable,
        _ if mode & 0o111 != 0 && ext.is_empty() => K::Executable,
        _ => K::Other,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SortKey {
    Name,
    Modified,
    Type,
    Size,
}

impl SortKey {
    pub fn code(self) -> &'static str {
        match self {
            SortKey::Name => "name",
            SortKey::Modified => "modified",
            SortKey::Type => "type",
            SortKey::Size => "size",
        }
    }
    pub fn from_code(s: &str) -> Option<Self> {
        Some(match s {
            "name" => SortKey::Name,
            "modified" => SortKey::Modified,
            "type" => SortKey::Type,
            "size" => SortKey::Size,
            _ => return None,
        })
    }
}

pub(super) fn sort_entries(v: &mut [Entry], key: SortKey, desc: bool) {
    v.sort_by(|a, b| {
        // thư mục luôn đứng trước, như Explorer
        b.is_dir.cmp(&a.is_dir).then_with(|| {
            let o = match key {
                SortKey::Name => natord(&a.name, &b.name),
                SortKey::Modified => a.modified.cmp(&b.modified),
                SortKey::Type => a.ext.cmp(&b.ext).then_with(|| natord(&a.name, &b.name)),
                SortKey::Size => a.size.cmp(&b.size),
            };
            if desc { o.reverse() } else { o }
        })
    });
}

/// So sánh "tự nhiên": file2 < file10, không phân biệt hoa thường.
pub(super) fn natord(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = ai.peek().copied().filter(|c| c.is_ascii_digit()) {
                    na.push(c);
                    ai.next();
                }
                let mut nb = String::new();
                while let Some(c) = bi.peek().copied().filter(|c| c.is_ascii_digit()) {
                    nb.push(c);
                    bi.next();
                }
                let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
                let o = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                let o = x.to_lowercase().cmp(y.to_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                ai.next();
                bi.next();
            }
        }
    }
}

/// Khớp glob kiểu shell (`*`, `?`, `[abc]`, `[a-z]`, `[!x]`), không phân biệt hoa thường.
pub(super) fn glob_match(pat: &str, name: &str) -> bool {
    let p: Vec<char> = pat.to_lowercase().chars().collect();
    let n: Vec<char> = name.to_lowercase().chars().collect();
    fn class(p: &[char], mut i: usize, c: char) -> Option<(bool, usize)> {
        // p[i] == '['; trả (khớp, chỉ số sau ']')
        i += 1;
        let neg = matches!(p.get(i), Some('!') | Some('^'));
        if neg {
            i += 1;
        }
        let mut hit = false;
        let mut first = true;
        while i < p.len() && (first || p[i] != ']') {
            first = false;
            if i + 2 < p.len() && p[i + 1] == '-' && p[i + 2] != ']' {
                if p[i] <= c && c <= p[i + 2] {
                    hit = true;
                }
                i += 3;
            } else {
                if p[i] == c {
                    hit = true;
                }
                i += 1;
            }
        }
        if i >= p.len() {
            return None; // không có ']' đóng: coi '[' là ký tự thường
        }
        Some((hit != neg, i + 1))
    }
    // quay lui cho '*' (lặp, không đệ quy)
    let (mut pi, mut ni) = (0usize, 0usize);
    let mut star: Option<(usize, usize)> = None;
    while ni < n.len() {
        if pi < p.len() {
            match p[pi] {
                '*' => {
                    star = Some((pi, ni));
                    pi += 1;
                    continue;
                }
                '?' => {
                    pi += 1;
                    ni += 1;
                    continue;
                }
                '[' => {
                    if let Some((ok, next)) = class(&p, pi, n[ni]) {
                        if ok {
                            pi = next;
                            ni += 1;
                            continue;
                        }
                    } else if n[ni] == '[' {
                        pi += 1;
                        ni += 1;
                        continue;
                    }
                }
                c if c == n[ni] => {
                    pi += 1;
                    ni += 1;
                    continue;
                }
                _ => {}
            }
        }
        match star {
            Some((sp, sn)) => {
                pi = sp + 1;
                ni = sn + 1;
                star = Some((sp, sn + 1));
            }
            None => return false,
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// MIME `have` (đã kèm các kiểu cha) có khớp mẫu `want` (vd. `image/*`, `text/plain`) không.
pub(super) fn mime_match(want: &str, have: &[String]) -> bool {
    if want == "*" || want == "*/*" || want == "application/octet-stream" {
        return true;
    }
    match want.strip_suffix("/*") {
        Some(top) => have.iter().any(|m| m.split('/').next() == Some(top)),
        None => have.iter().any(|m| m == want),
    }
}

pub(super) fn human_size(bytes: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if v >= 100.0 { format!("{v:.0} {}", U[i]) } else { format!("{v:.1} {}", U[i]) }
}

/// `dd/mm/yyyy HH:MM` theo giờ địa phương (như fexplorer).
pub(super) fn fmt_time(t: Option<SystemTime>) -> String {
    let Some(t) = t else { return String::new() };
    let secs = match t.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => d.as_secs() as libc::time_t,
        Err(_) => return String::new(),
    };
    // SAFETY: struct tm khởi tạo zero, localtime_r chỉ ghi vào nó.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&secs, &mut tm).is_null() {
            return String::new();
        }
        format!("{:02}/{:02}/{} {:02}:{:02}", tm.tm_mday, tm.tm_mon + 1, tm.tm_year + 1900, tm.tm_hour, tm.tm_min)
    }
}

/// Mở rộng `~` đầu chuỗi.
pub(super) fn expand_tilde(s: &str) -> PathBuf {
    if s == "~" {
        return crate::xdg::home_dir();
    }
    match s.strip_prefix("~/") {
        Some(rest) => crate::xdg::home_dir().join(rest),
        None => PathBuf::from(s),
    }
}

/// Đường dẫn chuẩn hoá về mặt chữ (bỏ `.` và xử lý `..`), không theo symlink.
pub(super) fn normalize(p: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c.as_os_str()),
        }
    }
    if out.as_os_str().is_empty() { PathBuf::from("/") } else { out }
}

/// Tên chưa có trong `dir`: "New folder", "New folder (2)"…
pub(super) fn unique_name(dir: &Path, base: &str) -> PathBuf {
    let p = dir.join(base);
    if !p.exists() {
        return p;
    }
    (2..).map(|i| dir.join(format!("{base} ({i})"))).find(|p| !p.exists()).unwrap()
}

// ---------------------------------------------------------------------------------------------
// Ổ đĩa (chỉ những ổ đã mount; hộp thoại không mount ổ)

#[derive(Clone, Debug)]
pub(super) struct Drive {
    pub label: String,
    pub mount: PathBuf,
    pub total: u64,
    pub free: u64,
    pub removable: bool,
    pub system: bool,
}

fn statvfs(p: &Path) -> Option<(u64, u64)> {
    let c = CString::new(p.as_os_str().as_encoded_bytes()).ok()?;
    // SAFETY: struct statvfs được khởi tạo zero và chỉ đọc sau khi gọi thành công.
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c.as_ptr(), &mut s) != 0 {
            return None;
        }
        let bs = s.f_frsize as u64;
        Some((s.f_blocks as u64 * bs, s.f_bavail as u64 * bs))
    }
}

/// `\040` (dấu cách)… trong /proc/mounts, `\x20` trong tên ở /dev/disk/by-label.
fn unescape_octal(s: &str) -> String {
    let b = s.as_bytes();
    let digit = |c: u8, radix: u32| (c as char).to_digit(radix);
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() {
            if b[i + 1] == b'x' {
                if let (Some(h), Some(l)) = (digit(b[i + 2], 16), digit(b[i + 3], 16)) {
                    out.push((h * 16 + l) as u8);
                    i += 4;
                    continue;
                }
            } else if let (Some(a), Some(m), Some(l)) = (digit(b[i + 1], 8), digit(b[i + 2], 8), digit(b[i + 3], 8)) {
                out.push((a * 64 + m * 8 + l) as u8);
                i += 4;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(super) fn drives(system_label: &str) -> Vec<Drive> {
    let txt = fs::read_to_string("/proc/mounts").unwrap_or_default();
    // nhãn ổ: /dev/disk/by-label/<nhãn> -> ../../sdb1
    let mut labels: HashMap<PathBuf, String> = HashMap::new();
    if let Ok(rd) = fs::read_dir("/dev/disk/by-label") {
        for e in rd.flatten() {
            if let Ok(dev) = fs::canonicalize(e.path()) {
                labels.insert(dev, unescape_octal(&e.file_name().to_string_lossy()));
            }
        }
    }
    let rank = |m: &str| -> Option<u8> {
        if m == "/" {
            Some(0)
        } else if m == "/home" {
            Some(1)
        } else if m.starts_with("/run/media/") || m.starts_with("/media/") {
            Some(2)
        } else if m.starts_with("/mnt/") || m == "/mnt" {
            Some(3)
        } else {
            None
        }
    };
    // thiết bị -> điểm mount tốt nhất (btrfs: / và /home cùng một thiết bị thì chỉ hiện /)
    let mut best: HashMap<PathBuf, (u8, String)> = HashMap::new();
    for line in txt.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 3 || !f[0].starts_with("/dev/") {
            continue;
        }
        let m = unescape_octal(f[1]);
        let Some(k) = rank(&m) else { continue };
        let dev = fs::canonicalize(f[0]).unwrap_or_else(|_| PathBuf::from(f[0]));
        if dev.to_string_lossy().contains("loop") {
            continue;
        }
        let e = best.entry(dev).or_insert((k, m.clone()));
        if k < e.0 {
            *e = (k, m);
        }
    }
    let mut out: Vec<Drive> = best
        .into_iter()
        .map(|(dev, (k, m))| {
            let mount = PathBuf::from(&m);
            let (total, free) = statvfs(&mount).unwrap_or((0, 0));
            let label = if k == 0 {
                system_label.to_string()
            } else if let Some(l) = labels.get(&dev) {
                l.clone()
            } else {
                mount.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(m.clone())
            };
            Drive { label, mount, total, free, removable: k == 2, system: k == 0 }
        })
        .collect();
    out.sort_by_key(|d| (!d.system, d.removable, d.label.to_lowercase()));
    out
}

// ---------------------------------------------------------------------------------------------
// Thư mục ghim (dùng chung với fexplorer) và bookmark GTK

pub(super) fn pinned() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = vec![];
    let cfg = crate::xdg::config_home();
    if let Ok(t) = fs::read_to_string(cfg.join("fexplorer/pinned")) {
        v.extend(t.lines().filter(|l| !l.trim().is_empty()).map(PathBuf::from));
    }
    // bookmark GTK: "file:///đường/dẫn Tên"
    if let Ok(t) = fs::read_to_string(cfg.join("gtk-3.0/bookmarks")) {
        for l in t.lines() {
            let uri = l.split(' ').next().unwrap_or("");
            if let Some(p) = uri.strip_prefix("file://") {
                v.push(PathBuf::from(percent_decode(p)));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    v.retain(|p| p.is_dir() && seen.insert(p.clone()));
    v
}

/// Ghi tệp qua tệp tạm rồi đổi tên (app khác không bao giờ đọc phải tệp dở).
fn write_atomic(f: &Path, text: &str) -> io::Result<()> {
    if let Some(d) = f.parent() {
        fs::create_dir_all(d)?;
    }
    let tmp = f.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, f)
}

fn pins_file() -> PathBuf {
    crate::xdg::config_home().join("fexplorer/pinned")
}

/// Ghim thư mục vào Quick access (cuối danh sách của fexplorer).
pub(super) fn pin(p: &Path) -> io::Result<()> {
    let f = pins_file();
    let mut lines: Vec<String> = fs::read_to_string(&f).unwrap_or_default().lines().filter(|l| !l.trim().is_empty()).map(String::from).collect();
    let s = p.display().to_string();
    if !lines.contains(&s) {
        lines.push(s);
    }
    write_atomic(&f, &lines.iter().map(|l| format!("{l}\n")).collect::<String>())
}

/// Bỏ ghim: khỏi danh sách của fexplorer và khỏi bookmark GTK (nếu có ở đó).
pub(super) fn unpin(p: &Path) -> io::Result<()> {
    let f = pins_file();
    if let Ok(t) = fs::read_to_string(&f) {
        let keep: String = t.lines().filter(|l| !l.trim().is_empty() && Path::new(l) != p).map(|l| format!("{l}\n")).collect();
        write_atomic(&f, &keep)?;
    }
    let b = crate::xdg::config_home().join("gtk-3.0/bookmarks");
    if let Ok(t) = fs::read_to_string(&b) {
        let is_p = |l: &str| l.split(' ').next().and_then(|u| u.strip_prefix("file://")).is_some_and(|u| Path::new(&percent_decode(u)) == p);
        if t.lines().any(is_p) {
            let keep: String = t.lines().filter(|l| !is_p(l)).map(|l| format!("{l}\n")).collect();
            write_atomic(&b, &keep)?;
        }
    }
    Ok(())
}

pub(crate) fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let digit = |c: u8| (c as char).to_digit(16);
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (digit(b[i + 1]), digit(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ---------------------------------------------------------------------------------------------
// Tuỳ chọn nhớ giữa các lần mở: ~/.config/w11ui/filedialog (khoá=giá trị)

pub(super) fn settings_path() -> PathBuf {
    crate::xdg::config_home().join("w11ui/filedialog")
}

pub(super) fn load_settings() -> HashMap<String, String> {
    fs::read_to_string(settings_path())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('=').map(|(k, v)| (k.trim().to_string(), v.trim().to_string())))
        .collect()
}

pub(super) fn save_settings(changes: &[(String, String)]) {
    let mut m = load_settings();
    for (k, v) in changes {
        m.insert(k.clone(), v.clone());
    }
    let mut keys: Vec<&String> = m.keys().collect();
    keys.sort();
    let text: String = keys.iter().map(|k| format!("{k}={}\n", m[*k])).collect();
    let _ = write_atomic(&settings_path(), &text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs() {
        assert!(glob_match("*.txt", "a.TXT"));
        assert!(glob_match("*.[tT][xX][tT]", "notes.txt"));
        assert!(!glob_match("*.txt", "a.txt.bak"));
        assert!(glob_match("*", "anything"));
        assert!(glob_match("a?c", "abc"));
        assert!(glob_match("[!a]*", "bcd"));
        assert!(!glob_match("[!a]*", "abc"));
        assert!(glob_match("*.tar.*", "x.tar.gz"));
        assert!(glob_match("Makefile", "makefile"));
    }

    #[test]
    fn mimes() {
        let have = vec!["image/png".to_string(), "application/octet-stream".to_string()];
        assert!(mime_match("image/*", &have));
        assert!(mime_match("image/png", &have));
        assert!(!mime_match("text/plain", &have));
    }

    #[test]
    fn decode() {
        assert_eq!(percent_decode("/a%20b/%C3%A1"), "/a b/á");
        assert_eq!(unescape_octal("/run/media/x/My\\040Disk"), "/run/media/x/My Disk");
        assert_eq!(normalize(Path::new("/a/b/../c/./d")), PathBuf::from("/a/c/d"));
    }
}
