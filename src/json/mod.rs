//! Tài liệu JSON cho trình xem và trình sửa: parse một lần thành mảng nút phẳng (thứ tự trước,
//! mỗi nút nhớ vị trí byte của nó trong văn bản gốc), nên cây, văn bản và đường dẫn luôn khớp
//! nhau mà không cần chép giá trị ra.
//!
//! - [`Doc::parse`]: JSON chuẩn, thêm JSONC / JSON5 (comment, dấu phẩy cuối, chuỗi nháy đơn, key
//!   không nháy, số hex…) và JSON Lines / NDJSON (mỗi dòng một giá trị, gom dưới một gốc ảo).
//!   Lỗi cú pháp có dòng, cột và lý do ([`ParseError`]). Có tiến độ và huỷ cho luồng nền.
//! - [`path`]: JSON Pointer và JSONPath (`$.users[3].address.city`) của một nút.
//! - [`write`]: định dạng đẹp / rút gọn / sắp xếp key.
//! - [`highlight`]: tô màu văn bản JSON. [`diff`]: so sánh hai tài liệu theo cấu trúc.
//! - [`view`]: cây thu / mở ảo hoá (chỉ dựng các hàng đang hiện).

use std::borrow::Cow;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

pub mod diff;
pub mod highlight;
pub mod path;
pub mod view;
pub mod write;

/// Không có (key của phần tử mảng, cha của gốc).
pub const NONE: u32 = u32::MAX;
/// Sâu hơn thế này là lỗi (các hàm duyệt cây đệ quy).
pub const MAX_DEPTH: usize = 1000;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum Kind {
    Null,
    Bool,
    Num,
    Str,
    Arr,
    Obj,
}

impl Kind {
    pub fn is_container(self) -> bool {
        matches!(self, Kind::Arr | Kind::Obj)
    }

    /// Tên kiểu như trong JSON Schema.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Null => "null",
            Kind::Bool => "boolean",
            Kind::Num => "number",
            Kind::Str => "string",
            Kind::Arr => "array",
            Kind::Obj => "object",
        }
    }
}

/// Một giá trị trong tài liệu. Con của nút `i` là `i + 1 .. next`, anh em kế tiếp ở `next`.
#[derive(Clone, Copy, Debug)]
pub struct Node {
    /// Byte đầu và sau cuối của giá trị.
    pub start: u32,
    pub end: u32,
    /// Byte đầu của key (thành viên object), [`NONE`] nếu không có.
    pub key: u32,
    pub parent: u32,
    /// Nút đầu tiên sau cây con này.
    pub next: u32,
    /// Số con.
    pub len: u32,
    /// Thứ tự trong cha.
    pub idx: u32,
    pub depth: u16,
    pub kind: Kind,
}

/// Cú pháp ngoài JSON chuẩn đã gặp (để báo khi file là `.json`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ext {
    Comment,
    TrailingComma,
    SingleQuote,
    BareKey,
    Json5Number,
    Json5Escape,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ErrorKind {
    UnexpectedEnd,
    UnexpectedChar(char),
    ExpectedValue,
    ExpectedKey,
    ExpectedColon,
    /// Thiếu `,` hoặc dấu đóng này.
    ExpectedCommaOr(char),
    ExpectedNewline,
    InvalidNumber,
    InvalidEscape,
    ControlChar,
    UnterminatedString,
    UnterminatedComment,
    TrailingData,
    TooDeep,
    TooLarge,
    Cancelled,
}

impl ErrorKind {
    /// Lý do, đã dịch (khoá `w11ui.json.err.*`).
    pub fn message(&self) -> String {
        use rust_i18n::t;
        match self {
            ErrorKind::UnexpectedEnd => t!("w11ui.json.err.end").into_owned(),
            ErrorKind::UnexpectedChar(c) => {
                t!("w11ui.json.err.char", c = show_char(*c)).into_owned()
            }
            ErrorKind::ExpectedValue => t!("w11ui.json.err.value").into_owned(),
            ErrorKind::ExpectedKey => t!("w11ui.json.err.key").into_owned(),
            ErrorKind::ExpectedColon => t!("w11ui.json.err.colon").into_owned(),
            ErrorKind::ExpectedCommaOr(c) => t!("w11ui.json.err.comma", c = c).into_owned(),
            ErrorKind::ExpectedNewline => t!("w11ui.json.err.newline").into_owned(),
            ErrorKind::InvalidNumber => t!("w11ui.json.err.number").into_owned(),
            ErrorKind::InvalidEscape => t!("w11ui.json.err.escape").into_owned(),
            ErrorKind::ControlChar => t!("w11ui.json.err.control").into_owned(),
            ErrorKind::UnterminatedString => t!("w11ui.json.err.string").into_owned(),
            ErrorKind::UnterminatedComment => t!("w11ui.json.err.comment").into_owned(),
            ErrorKind::TrailingData => t!("w11ui.json.err.trailing").into_owned(),
            ErrorKind::TooDeep => t!("w11ui.json.err.deep", n = MAX_DEPTH).into_owned(),
            ErrorKind::TooLarge => t!("w11ui.json.err.large").into_owned(),
            ErrorKind::Cancelled => t!("w11ui.json.err.cancelled").into_owned(),
        }
    }
}

fn show_char(c: char) -> String {
    match c {
        '\n' => "\\n".into(),
        '\t' => "\\t".into(),
        '\r' => "\\r".into(),
        c if (c as u32) < 0x20 => format!("U+{:04X}", c as u32),
        c => format!("'{c}'"),
    }
}

/// Lỗi cú pháp: vị trí (byte, dòng và cột từ 1, cột tính theo ký tự) và lý do.
#[derive(Clone, Debug, PartialEq)]
pub struct ParseError {
    pub offset: usize,
    pub line: usize,
    pub col: usize,
    pub kind: ErrorKind,
}

impl ParseError {
    pub fn message(&self) -> String {
        self.kind.message()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lines {
    /// Một giá trị; nhiều giá trị, mỗi cái bắt đầu ở dòng mới, thì đọc như JSON Lines.
    #[default]
    Auto,
    /// Luôn là một giá trị.
    Off,
    /// Luôn là JSON Lines (gốc ảo là một mảng các dòng).
    On,
}

#[derive(Default)]
pub struct Options<'a> {
    /// Chỉ JSON chuẩn: comment, dấu phẩy cuối, cú pháp JSON5 là lỗi.
    pub strict: bool,
    pub lines: Lines,
    /// Số byte đã đọc (cập nhật mỗi ~1 MB).
    pub progress: Option<&'a AtomicUsize>,
    pub cancel: Option<&'a AtomicBool>,
}

/// Tài liệu đã parse. `text` là văn bản nó được parse từ.
#[derive(Clone, Debug)]
pub struct Doc {
    pub text: std::sync::Arc<String>,
    pub nodes: Vec<Node>,
    /// Comment: khoảng byte.
    pub comments: Vec<(u32, u32)>,
    /// Cú pháp ngoài JSON chuẩn: (byte, loại), tối đa 1000 chỗ.
    pub exts: Vec<(u32, Ext)>,
    /// JSON Lines: nút 0 là gốc ảo, con của nó là từng dòng.
    pub lines: bool,
    /// Byte đầu mỗi dòng.
    pub line_starts: Vec<u32>,
}

/// Byte đầu từng dòng của `text`.
pub fn line_starts(text: &str) -> Vec<u32> {
    let mut v = Vec::with_capacity(text.len() / 32 + 1);
    v.push(0);
    for (i, b) in text.bytes().enumerate() {
        if b == b'\n' {
            v.push(i as u32 + 1);
        }
    }
    v
}

/// Dòng (từ 0) chứa byte `off`.
pub fn line_of(starts: &[u32], off: usize) -> usize {
    match starts.binary_search(&(off as u32)) {
        Ok(l) => l,
        Err(l) => l.saturating_sub(1),
    }
}

struct P<'a> {
    b: &'a [u8],
    i: usize,
    nodes: Vec<Node>,
    stack: Vec<u32>,
    comments: Vec<(u32, u32)>,
    exts: Vec<(u32, Ext)>,
    strict: bool,
    lines: bool,
    progress: Option<&'a AtomicUsize>,
    cancel: Option<&'a AtomicBool>,
    next_report: usize,
}

type R<T> = Result<T, (usize, ErrorKind)>;

impl<'a> P<'a> {
    fn ext(&mut self, at: usize, e: Ext) -> R<()> {
        if self.strict {
            return Err((at, ErrorKind::UnexpectedChar(self.char_at(at))));
        }
        if self.exts.len() < 1000 {
            self.exts.push((at as u32, e));
        }
        Ok(())
    }

    fn char_at(&self, at: usize) -> char {
        std::str::from_utf8(&self.b[at..self.b.len().min(at + 4)])
            .ok()
            .or_else(|| {
                (1..4)
                    .rev()
                    .find_map(|n| std::str::from_utf8(self.b.get(at..at + n)?).ok())
            })
            .and_then(|s| s.chars().next())
            .unwrap_or('\u{fffd}')
    }

    /// Bỏ qua khoảng trắng và comment. Trả `true` nếu đã qua một dấu xuống dòng.
    fn ws(&mut self) -> R<bool> {
        let mut nl = false;
        loop {
            while self.i < self.b.len() {
                match self.b[self.i] {
                    b' ' | b'\t' | b'\r' => self.i += 1,
                    b'\n' => {
                        nl = true;
                        self.i += 1
                    }
                    _ => break,
                }
            }
            if self.i + 1 < self.b.len() && self.b[self.i] == b'/' {
                let s = self.i;
                match self.b[self.i + 1] {
                    b'/' => {
                        self.ext(s, Ext::Comment)?;
                        while self.i < self.b.len() && self.b[self.i] != b'\n' {
                            self.i += 1;
                        }
                        self.comments.push((s as u32, self.i as u32));
                        continue;
                    }
                    b'*' => {
                        self.ext(s, Ext::Comment)?;
                        self.i += 2;
                        loop {
                            if self.i + 1 >= self.b.len() {
                                return Err((s, ErrorKind::UnterminatedComment));
                            }
                            if self.b[self.i] == b'*' && self.b[self.i + 1] == b'/' {
                                self.i += 2;
                                break;
                            }
                            if self.b[self.i] == b'\n' {
                                nl = true;
                            }
                            self.i += 1;
                        }
                        self.comments.push((s as u32, self.i as u32));
                        continue;
                    }
                    _ => {}
                }
            }
            // BOM ở đầu
            if self.i == 0 && self.b.starts_with(&[0xEF, 0xBB, 0xBF]) {
                self.i = 3;
                continue;
            }
            return Ok(nl);
        }
    }

    fn report(&mut self) -> R<()> {
        if self.i >= self.next_report {
            self.next_report = self.i + (1 << 20);
            if let Some(p) = self.progress {
                p.store(self.i, Ordering::Relaxed);
            }
            if self.cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                return Err((self.i, ErrorKind::Cancelled));
            }
        }
        Ok(())
    }

    fn push(&mut self, kind: Kind, key: u32) -> R<u32> {
        let parent = self.stack.last().copied().unwrap_or(NONE);
        let (depth, idx) = if parent == NONE {
            (0, 0)
        } else {
            let p = &mut self.nodes[parent as usize];
            p.len += 1;
            (p.depth as usize + 1, p.len - 1)
        };
        if depth > MAX_DEPTH {
            return Err((self.i, ErrorKind::TooDeep));
        }
        let n = self.nodes.len() as u32;
        self.nodes.push(Node {
            start: self.i as u32,
            end: self.i as u32,
            key,
            parent,
            next: n + 1,
            len: 0,
            idx,
            depth: depth as u16,
            kind,
        });
        Ok(n)
    }

    fn close(&mut self) {
        let n = self.stack.pop().unwrap();
        let next = self.nodes.len() as u32;
        let node = &mut self.nodes[n as usize];
        node.end = self.i as u32;
        node.next = next;
    }

    /// Chuỗi bắt đầu ở `self.i` (dấu nháy), tới sau dấu nháy đóng.
    fn string(&mut self) -> R<()> {
        let s = self.i;
        let q = self.b[s];
        if q == b'\'' {
            self.ext(s, Ext::SingleQuote)?;
        }
        self.i += 1;
        loop {
            // vòng chặt: phần lớn byte là chữ thường
            while self.i < self.b.len() {
                let c = self.b[self.i];
                if c == q || c == b'\\' || c < 0x20 {
                    break;
                }
                self.i += 1;
            }
            if self.i >= self.b.len() {
                return Err((s, ErrorKind::UnterminatedString));
            }
            let c = self.b[self.i];
            if c == q {
                self.i += 1;
                return Ok(());
            }
            if c < 0x20 {
                if c == b'\n' {
                    return Err((s, ErrorKind::UnterminatedString));
                }
                if !(c == b'\t' && !self.strict) {
                    return Err((self.i, ErrorKind::ControlChar));
                }
                self.i += 1;
                continue;
            }
            // c == '\\'
            let e = self.i;
            self.i += 1;
            let Some(&x) = self.b.get(self.i) else {
                return Err((s, ErrorKind::UnterminatedString));
            };
            match x {
                b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => self.i += 1,
                b'u' => {
                    let h = self.b.get(self.i + 1..self.i + 5);
                    if !h.is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit)) {
                        return Err((e, ErrorKind::InvalidEscape));
                    }
                    self.i += 5;
                }
                b'\'' | b'v' | b'0' | b'\n' | b'\r' => {
                    self.ext(e, Ext::Json5Escape)?;
                    self.i += 1;
                }
                b'x' => {
                    self.ext(e, Ext::Json5Escape)?;
                    let h = self.b.get(self.i + 1..self.i + 3);
                    if !h.is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit)) {
                        return Err((e, ErrorKind::InvalidEscape));
                    }
                    self.i += 3;
                }
                _ => return Err((e, ErrorKind::InvalidEscape)),
            }
        }
    }

    fn number(&mut self) -> R<()> {
        let s = self.i;
        let b = self.b;
        let digits = |i: &mut usize| {
            let st = *i;
            while *i < b.len() && b[*i].is_ascii_digit() {
                *i += 1;
            }
            *i - st
        };
        let mut i = self.i;
        let mut json5 = false;
        if b[i] == b'+' {
            json5 = true;
            i += 1;
        } else if b[i] == b'-' {
            i += 1;
        }
        // Infinity / NaN / hex
        if b[i..].starts_with(b"Infinity") || b[i..].starts_with(b"NaN") {
            i += if b[i] == b'I' { 8 } else { 3 };
            self.ext(s, Ext::Json5Number)?;
            self.i = i;
            return self.end_of_token(s);
        }
        if b[i..].starts_with(b"0x") || b[i..].starts_with(b"0X") {
            i += 2;
            let st = i;
            while i < b.len() && b[i].is_ascii_hexdigit() {
                i += 1;
            }
            if i == st {
                return Err((s, ErrorKind::InvalidNumber));
            }
            self.ext(s, Ext::Json5Number)?;
            self.i = i;
            return self.end_of_token(s);
        }
        let int = digits(&mut i);
        if int > 1 && b[i - int] == b'0' {
            return Err((s, ErrorKind::InvalidNumber));
        }
        if i < b.len() && b[i] == b'.' {
            i += 1;
            let frac = digits(&mut i);
            if frac == 0 {
                if int == 0 {
                    return Err((s, ErrorKind::InvalidNumber));
                }
                json5 = true;
            }
            if int == 0 {
                json5 = true;
            }
        } else if int == 0 {
            return Err((s, ErrorKind::InvalidNumber));
        }
        if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
            i += 1;
            if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
                i += 1;
            }
            if digits(&mut i) == 0 {
                return Err((s, ErrorKind::InvalidNumber));
            }
        }
        if json5 {
            self.ext(s, Ext::Json5Number)?;
        }
        self.i = i;
        self.end_of_token(s)
    }

    /// Sau số / true / false / null không được dính chữ.
    fn end_of_token(&self, s: usize) -> R<()> {
        match self.b.get(self.i) {
            Some(c) if c.is_ascii_alphanumeric() || *c == b'_' || *c == b'.' => {
                Err((s, ErrorKind::InvalidNumber))
            }
            _ => Ok(()),
        }
    }

    fn word(&mut self, w: &[u8]) -> R<()> {
        if self.b[self.i..].starts_with(w) {
            self.i += w.len();
            match self.b.get(self.i) {
                Some(c) if c.is_ascii_alphanumeric() || *c == b'_' => {
                    Err((self.i, ErrorKind::UnexpectedChar(self.char_at(self.i))))
                }
                _ => Ok(()),
            }
        } else {
            Err((self.i, ErrorKind::UnexpectedChar(self.char_at(self.i))))
        }
    }

    /// Key của thành viên object: chuỗi, hoặc tên không nháy (JSON5). Trả byte đầu.
    fn key(&mut self) -> R<u32> {
        let s = self.i;
        match self.b.get(s) {
            None => Err((s, ErrorKind::UnexpectedEnd)),
            Some(b'"') | Some(b'\'') => {
                self.string()?;
                Ok(s as u32)
            }
            Some(c) if is_ident_start(*c) => {
                self.ext(s, Ext::BareKey)?;
                while self.i < self.b.len() && is_ident(self.b[self.i]) {
                    self.i += 1;
                }
                Ok(s as u32)
            }
            Some(_) => Err((s, ErrorKind::ExpectedKey)),
        }
    }

    fn run(&mut self) -> R<()> {
        if self.lines {
            // gốc ảo: mảng các dòng
            self.push(Kind::Arr, NONE)?;
            self.stack.push(0);
            self.ws()?;
            if self.i >= self.b.len() {
                self.close();
                return Ok(());
            }
        } else {
            self.ws()?;
        }
        'value: loop {
            self.report()?;
            // một giá trị (sau key nếu cha là object)
            let parent = self.stack.last().copied();
            let mut key = NONE;
            if let Some(p) = parent
                && self.nodes[p as usize].kind == Kind::Obj {
                    key = self.key()?;
                    self.ws()?;
                    if self.b.get(self.i) != Some(&b':') {
                        return Err(self.err_here(ErrorKind::ExpectedColon));
                    }
                    self.i += 1;
                    self.ws()?;
                }
            let Some(&c) = self.b.get(self.i) else {
                return Err((self.i, ErrorKind::UnexpectedEnd));
            };
            match c {
                b'{' | b'[' => {
                    let kind = if c == b'{' { Kind::Obj } else { Kind::Arr };
                    let n = self.push(kind, key)?;
                    self.stack.push(n);
                    self.i += 1;
                    self.ws()?;
                    let close = if c == b'{' { b'}' } else { b']' };
                    if self.b.get(self.i) == Some(&close) {
                        self.i += 1;
                        self.close();
                    } else {
                        continue 'value;
                    }
                }
                b'"' | b'\'' => {
                    let n = self.push(Kind::Str, key)?;
                    self.string()?;
                    self.nodes[n as usize].end = self.i as u32;
                }
                b'-' | b'+' | b'.' | b'0'..=b'9' | b'I' | b'N' => {
                    let n = self.push(Kind::Num, key)?;
                    self.number()?;
                    self.nodes[n as usize].end = self.i as u32;
                }
                b't' | b'f' | b'n' => {
                    let (kind, w): (Kind, &[u8]) = match c {
                        b't' => (Kind::Bool, b"true"),
                        b'f' => (Kind::Bool, b"false"),
                        _ => (Kind::Null, b"null"),
                    };
                    let n = self.push(kind, key)?;
                    self.word(w)?;
                    self.nodes[n as usize].end = self.i as u32;
                }
                b']' | b'}' | b',' | b':' => {
                    return Err(self.err_here(ErrorKind::ExpectedValue));
                }
                _ => return Err(self.err_here(ErrorKind::UnexpectedChar(self.char_at(self.i)))),
            }
            // sau một giá trị: dấu phẩy, dấu đóng, hoặc hết
            loop {
                let Some(&p) = self.stack.last() else {
                    return Ok(());
                };
                let nl = self.ws()?;
                if self.lines && p == 0 {
                    if self.i >= self.b.len() {
                        self.close();
                        return Ok(());
                    }
                    if !nl {
                        return Err(self.err_here(ErrorKind::ExpectedNewline));
                    }
                    continue 'value;
                }
                let close = if self.nodes[p as usize].kind == Kind::Obj { b'}' } else { b']' };
                match self.b.get(self.i) {
                    None => return Err((self.i, ErrorKind::UnexpectedEnd)),
                    Some(&b',') => {
                        let comma = self.i;
                        self.i += 1;
                        self.ws()?;
                        if self.b.get(self.i) == Some(&close) {
                            self.ext(comma, Ext::TrailingComma)?;
                            self.i += 1;
                            self.close();
                            continue;
                        }
                        continue 'value;
                    }
                    Some(&c) if c == close => {
                        self.i += 1;
                        self.close();
                    }
                    Some(_) => return Err(self.err_here(ErrorKind::ExpectedCommaOr(close as char))),
                }
            }
        }
    }

    fn err_here(&self, k: ErrorKind) -> (usize, ErrorKind) {
        if self.i >= self.b.len() {
            (self.i, ErrorKind::UnexpectedEnd)
        } else {
            (self.i, k)
        }
    }
}

fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c == b'$' || c >= 0x80
}

fn is_ident(c: u8) -> bool {
    is_ident_start(c) || c.is_ascii_digit()
}

/// Dòng và cột (từ 1, cột theo ký tự) của byte `off`.
pub fn line_col(text: &str, off: usize) -> (usize, usize) {
    let off = off.min(text.len());
    let before = &text.as_bytes()[..off];
    let line = before.iter().filter(|b| **b == b'\n').count();
    let ls = before.iter().rposition(|b| *b == b'\n').map_or(0, |p| p + 1);
    let col = String::from_utf8_lossy(&before[ls..]).chars().count();
    (line + 1, col + 1)
}

impl Doc {
    /// Parse `text`. Lỗi đầu tiên dừng việc parse.
    pub fn parse(text: impl Into<std::sync::Arc<String>>, opts: &Options) -> Result<Doc, ParseError> {
        let text: std::sync::Arc<String> = text.into();
        if text.len() >= u32::MAX as usize {
            return Err(ParseError { offset: 0, line: 1, col: 1, kind: ErrorKind::TooLarge });
        }
        let mut lines = opts.lines == Lines::On;
        loop {
            let mut p = P {
                b: text.as_bytes(),
                i: 0,
                nodes: Vec::with_capacity(text.len() / 16 + 4),
                stack: vec![],
                comments: vec![],
                exts: vec![],
                strict: opts.strict,
                lines,
                progress: opts.progress,
                cancel: opts.cancel,
                next_report: 0,
            };
            let r = p.run().and_then(|()| {
                if !lines {
                    p.ws()?;
                    if p.i < p.b.len() {
                        return Err((p.i, ErrorKind::TrailingData));
                    }
                }
                Ok(())
            });
            match r {
                Ok(()) => {
                    if let Some(pr) = opts.progress {
                        pr.store(text.len(), Ordering::Relaxed);
                    }
                    let mut nodes = p.nodes;
                    nodes.shrink_to_fit();
                    let comments = p.comments;
                    let exts = p.exts;
                    let starts = line_starts(&text);
                    return Ok(Doc { text, nodes, comments, exts, lines, line_starts: starts });
                }
                Err((off, kind)) => {
                    // giá trị thứ hai ở dòng mới, sau một object / mảng: JSON Lines
                    if kind == ErrorKind::TrailingData && opts.lines == Lines::Auto && !lines {
                        let b = text.as_bytes();
                        let first = p.nodes.first().map(|n| n.kind);
                        let nl_before = b[..off].iter().rev().take_while(|c| c.is_ascii_whitespace()).any(|c| *c == b'\n');
                        if nl_before && matches!(first, Some(Kind::Obj | Kind::Arr)) && matches!(b[off], b'{' | b'[') {
                            lines = true;
                            continue;
                        }
                    }
                    let (line, col) = line_col(&text, off);
                    return Err(ParseError { offset: off, line, col, kind });
                }
            }
        }
    }

    /// Parse với tuỳ chọn mặc định (JSONC / JSON5 được, tự nhận JSON Lines).
    pub fn parse_str(text: &str) -> Result<Doc, ParseError> {
        Doc::parse(text.to_string(), &Options::default())
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn node(&self, i: u32) -> &Node {
        &self.nodes[i as usize]
    }

    pub fn kind(&self, i: u32) -> Kind {
        self.nodes[i as usize].kind
    }

    /// Con của `i`, theo thứ tự.
    pub fn children(&self, i: u32) -> Children<'_> {
        let n = &self.nodes[i as usize];
        Children { doc: self, at: i + 1, end: n.next }
    }

    /// Con thứ `k` của `i` (duyệt anh em: O(k)).
    pub fn child(&self, i: u32, k: usize) -> Option<u32> {
        self.children(i).nth(k)
    }

    /// Con của object `i` có key `key`.
    pub fn member(&self, i: u32, key: &str) -> Option<u32> {
        if self.kind(i) != Kind::Obj {
            return None;
        }
        self.children(i).find(|&c| self.key(c).as_deref() == Some(key))
    }

    pub fn parent(&self, i: u32) -> Option<u32> {
        let p = self.nodes[i as usize].parent;
        (p != NONE).then_some(p)
    }

    /// Văn bản gốc của giá trị.
    pub fn raw(&self, i: u32) -> &str {
        let n = &self.nodes[i as usize];
        &self.text[n.start as usize..n.end as usize]
    }

    /// Khoảng byte của key (cả dấu nháy).
    pub fn key_span(&self, i: u32) -> Option<Range<usize>> {
        let k = self.nodes[i as usize].key;
        if k == NONE {
            return None;
        }
        let b = self.text.as_bytes();
        let s = k as usize;
        let e = match b[s] {
            q @ (b'"' | b'\'') => {
                let mut j = s + 1;
                while j < b.len() && b[j] != q {
                    if b[j] == b'\\' {
                        j += 1;
                    }
                    j += 1;
                }
                (j + 1).min(b.len())
            }
            _ => {
                let mut j = s;
                while j < b.len() && is_ident(b[j]) {
                    j += 1;
                }
                j
            }
        };
        Some(s..e)
    }

    /// Key (đã giải mã) của thành viên object.
    pub fn key(&self, i: u32) -> Option<Cow<'_, str>> {
        let r = self.key_span(i)?;
        let t = &self.text[r];
        Some(if t.starts_with('"') || t.starts_with('\'') { unescape(t) } else { Cow::Borrowed(t) })
    }

    /// Nhãn của nút trong cây: key, hoặc số thứ tự trong mảng, hoặc dòng (JSON Lines).
    pub fn label(&self, i: u32) -> Cow<'_, str> {
        if let Some(k) = self.key(i) {
            return k;
        }
        let n = &self.nodes[i as usize];
        if n.parent == NONE {
            return Cow::Borrowed("$");
        }
        Cow::Owned(n.idx.to_string())
    }

    /// Giá trị chuỗi đã giải mã (nút `Str`); nút khác: văn bản gốc.
    pub fn str_value(&self, i: u32) -> Cow<'_, str> {
        let t = self.raw(i);
        if self.kind(i) == Kind::Str { unescape(t) } else { Cow::Borrowed(t) }
    }

    pub fn num(&self, i: u32) -> Option<f64> {
        (self.kind(i) == Kind::Num).then(|| parse_number(self.raw(i))).flatten()
    }

    /// Bắt đầu của thành viên: key nếu có, không thì giá trị.
    pub fn member_start(&self, i: u32) -> usize {
        let n = &self.nodes[i as usize];
        if n.key != NONE { n.key as usize } else { n.start as usize }
    }

    pub fn line_of(&self, off: usize) -> usize {
        line_of(&self.line_starts, off)
    }

    /// Dòng (từ 0) nơi nút bắt đầu (dòng của key nếu có).
    pub fn line_of_node(&self, i: u32) -> usize {
        self.line_of(self.member_start(i))
    }

    /// Nút sâu nhất chứa byte `off` (giá trị hoặc key của nó).
    pub fn node_at(&self, off: usize) -> u32 {
        if self.nodes.is_empty() {
            return 0;
        }
        let off = off as u32;
        // nút cuối cùng bắt đầu (kể cả key) trước off
        let k = self.nodes.partition_point(|n| n.key.min(n.start) <= off);
        let mut i = k.saturating_sub(1) as u32;
        loop {
            let n = &self.nodes[i as usize];
            if n.key.min(n.start) <= off && off < n.end.max(n.start + 1) {
                return i;
            }
            if n.parent == NONE {
                return i;
            }
            i = n.parent;
        }
    }

    /// Nút đầu tiên bắt đầu trên dòng `line`, không thì nút chứa đầu dòng.
    pub fn node_at_line(&self, line: usize) -> u32 {
        let Some(&s) = self.line_starts.get(line) else {
            return 0;
        };
        let e = self.line_starts.get(line + 1).copied().unwrap_or(self.text.len() as u32);
        let k = self.nodes.partition_point(|n| n.key.min(n.start) < s);
        if let Some(n) = self.nodes.get(k)
            && n.key.min(n.start) < e {
                return k as u32;
            }
        self.node_at(s as usize)
    }

    /// Các tổ tiên của `i`, từ cha lên gốc.
    pub fn ancestors(&self, i: u32) -> impl Iterator<Item = u32> + '_ {
        let mut cur = self.nodes[i as usize].parent;
        std::iter::from_fn(move || {
            if cur == NONE {
                return None;
            }
            let r = cur;
            cur = self.nodes[cur as usize].parent;
            Some(r)
        })
    }

    /// `i` nằm trong cây con của `a` (hoặc là `a`)?
    pub fn is_within(&self, i: u32, a: u32) -> bool {
        i >= a && i < self.nodes[a as usize].next
    }
}

pub struct Children<'a> {
    doc: &'a Doc,
    at: u32,
    end: u32,
}

impl Iterator for Children<'_> {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        if self.at >= self.end {
            return None;
        }
        let r = self.at;
        self.at = self.doc.nodes[r as usize].next;
        Some(r)
    }
}

/// Giá trị của một số JSON (cả dạng JSON5: hex, `+`, `.5`, Infinity, NaN).
pub fn parse_number(t: &str) -> Option<f64> {
    if let Ok(v) = t.parse::<f64>() {
        return Some(v);
    }
    let (neg, body) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let v = if let Some(h) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        u64::from_str_radix(h, 16).ok()? as f64
    } else if body == "Infinity" {
        f64::INFINITY
    } else if body == "NaN" {
        f64::NAN
    } else {
        body.parse::<f64>().ok()?
    };
    Some(if neg { -v } else { v })
}

/// Giải mã một chuỗi JSON / JSON5 có dấu nháy.
pub fn unescape(t: &str) -> Cow<'_, str> {
    if t.len() < 2 {
        return Cow::Borrowed(t);
    }
    let inner = &t[1..t.len() - 1];
    if !inner.contains('\\') {
        return Cow::Borrowed(inner);
    }
    let mut out = String::with_capacity(inner.len());
    let mut it = inner.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('b') => out.push('\u{8}'),
            Some('f') => out.push('\u{c}'),
            Some('v') => out.push('\u{b}'),
            Some('0') => out.push('\0'),
            Some('\n') => {}
            Some('\r') => {
                if it.peek() == Some(&'\n') {
                    it.next();
                }
            }
            Some('x') => {
                let h: String = it.by_ref().take(2).collect();
                if let Some(c) = u32::from_str_radix(&h, 16).ok().and_then(char::from_u32) {
                    out.push(c);
                }
            }
            Some('u') => {
                let h: String = it.by_ref().take(4).collect();
                let Ok(u) = u32::from_str_radix(&h, 16) else {
                    continue;
                };
                if (0xD800..0xDC00).contains(&u) {
                    // cặp surrogate
                    let mut look = it.clone();
                    if look.next() == Some('\\') && look.next() == Some('u') {
                        let h2: String = look.by_ref().take(4).collect();
                        if let Ok(l) = u32::from_str_radix(&h2, 16)
                            && (0xDC00..0xE000).contains(&l) {
                                let c = 0x10000 + ((u - 0xD800) << 10) + (l - 0xDC00);
                                out.push(char::from_u32(c).unwrap_or('\u{fffd}'));
                                it = look;
                                continue;
                            }
                    }
                    out.push('\u{fffd}');
                } else {
                    out.push(char::from_u32(u).unwrap_or('\u{fffd}'));
                }
            }
            Some(c) => out.push(c),
            None => {}
        }
    }
    Cow::Owned(out)
}

/// Chuỗi JSON có dấu nháy kép của `s`.
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    quote_into(&mut out, s);
    out
}

pub fn quote_into(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Doc {
        Doc::parse_str(s).unwrap_or_else(|e| panic!("{s}: {e:?}"))
    }

    fn err(s: &str) -> ParseError {
        Doc::parse_str(s).unwrap_err()
    }

    #[test]
    fn structure() {
        let d = p(r#"{"a": 1, "b": [true, null, "x\"y"], "c": {}}"#);
        assert_eq!(d.len(), 7);
        let root = 0;
        assert_eq!(d.kind(root), Kind::Obj);
        assert_eq!(d.node(root).len, 3);
        let kids: Vec<_> = d.children(root).map(|c| d.key(c).unwrap().into_owned()).collect();
        assert_eq!(kids, ["a", "b", "c"]);
        let b = d.member(root, "b").unwrap();
        assert_eq!(d.node(b).len, 3);
        let s = d.child(b, 2).unwrap();
        assert_eq!(d.str_value(s), "x\"y");
        assert_eq!(d.raw(b), r#"[true, null, "x\"y"]"#);
        assert_eq!(d.node(s).idx, 2);
        assert_eq!(d.num(d.member(root, "a").unwrap()), Some(1.0));
        assert!(d.is_within(s, b));
        assert_eq!(d.ancestors(s).collect::<Vec<_>>(), vec![b, root]);
    }

    #[test]
    fn scalars_and_numbers() {
        for s in ["0", "-0", "1.5e10", "-2E-3", "\"\"", "true", "null", "123456789012345678901234"] {
            p(s);
        }
        for s in ["01", "1.", "-", ".5", "1e", "+1", "tru", "nul l"] {
            assert!(Doc::parse(s.to_string(), &Options { strict: true, ..Default::default() }).is_err(), "{s}");
        }
        assert_eq!(parse_number("0x1F"), Some(31.0));
        assert_eq!(parse_number("-Infinity"), Some(f64::NEG_INFINITY));
    }

    #[test]
    fn errors_have_position_and_reason() {
        let e = err("{\n  \"a\": 1\n  \"b\": 2\n}");
        assert_eq!((e.line, e.col), (3, 3));
        assert_eq!(e.kind, ErrorKind::ExpectedCommaOr('}'));
        let e = err("[1, 2");
        assert_eq!(e.kind, ErrorKind::UnexpectedEnd);
        let e = err("{\"a\" 1}");
        assert_eq!(e.kind, ErrorKind::ExpectedColon);
        assert_eq!(e.col, 6);
        let e = err("[\"abc]");
        assert_eq!(e.kind, ErrorKind::UnterminatedString);
        let e = err("[\"a\\qb\"]");
        assert_eq!(e.kind, ErrorKind::InvalidEscape);
        let e = err("{} x");
        assert_eq!(e.kind, ErrorKind::TrailingData);
        let e = err("[1,]x");
        assert_eq!(e.kind, ErrorKind::TrailingData);
        let e = err("[\"đ\", @]");
        assert_eq!((e.line, e.col), (1, 7));
        assert_eq!(e.kind, ErrorKind::UnexpectedChar('@'));
        assert_eq!(err("").kind, ErrorKind::UnexpectedEnd);
    }

    #[test]
    fn jsonc_and_json5() {
        let d = p("// c\n{\n  /* x */ \"a\": 1, // y\n  b: 'q\\'z',\n  c: [1, 2,],\n  d: +.5, e: 0x10,\n}");
        assert_eq!(d.comments.len(), 3);
        assert!(d.exts.iter().any(|e| e.1 == Ext::TrailingComma));
        assert!(d.exts.iter().any(|e| e.1 == Ext::BareKey));
        let b = d.member(0, "b").unwrap();
        assert_eq!(d.str_value(b), "q'z");
        assert_eq!(d.node(d.member(0, "c").unwrap()).len, 2);
        assert_eq!(d.num(d.member(0, "e").unwrap()), Some(16.0));
        let strict = Doc::parse("[1,]".to_string(), &Options { strict: true, ..Default::default() });
        assert!(strict.is_err());
    }

    #[test]
    fn json_lines() {
        let d = p("{\"a\":1}\n{\"a\":2}\n\n[3]\n");
        assert!(d.lines);
        assert_eq!(d.node(0).len, 3);
        let third = d.child(0, 2).unwrap();
        assert_eq!(d.kind(third), Kind::Arr);
        let e = Doc::parse("{\"a\":1} {\"a\":2}".to_string(), &Options { lines: Lines::On, ..Default::default() }).unwrap_err();
        assert_eq!(e.kind, ErrorKind::ExpectedNewline);
        // hai số trên hai dòng: không đoán là JSON Lines
        assert_eq!(err("1\n2").kind, ErrorKind::TrailingData);
    }

    #[test]
    fn positions() {
        let t = "{\n  \"users\": [\n    {\"name\": \"Lan\"}\n  ]\n}";
        let d = p(t);
        let users = d.member(0, "users").unwrap();
        assert_eq!(d.line_of_node(users), 1);
        let name = d.member(d.child(users, 0).unwrap(), "name").unwrap();
        assert_eq!(d.line_of_node(name), 2);
        let off = t.find("Lan").unwrap();
        assert_eq!(d.node_at(off), name);
        assert_eq!(d.node_at(t.find("\"name\"").unwrap() + 1), name);
        assert_eq!(d.node_at_line(2), d.child(users, 0).unwrap());
        assert_eq!(d.node_at_line(3), users);
    }

    #[test]
    fn unescape_and_quote() {
        assert_eq!(unescape(r#""a\u00e9\n\ud83d\ude00""#), "aé\n😀");
        assert_eq!(quote("a\"b\\\n\u{1}"), r#""a\"b\\\n\u0001""#);
        assert_eq!(unescape(&quote("xin chào \"bạn\"\t")), "xin chào \"bạn\"\t");
    }

    #[test]
    fn deep_nesting_is_an_error_not_a_crash() {
        let s = "[".repeat(5000) + &"]".repeat(5000);
        assert_eq!(err(&s).kind, ErrorKind::TooDeep);
    }
}
