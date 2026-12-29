//! Tô màu văn bản JSON / JSONC / JSON5: tách token theo từng đoạn (một dòng, hoặc một khúc của
//! dòng rất dài), có trạng thái đầu đoạn (đang trong chuỗi / comment khối), và bảng màu sáng / tối
//! dùng chung cho cây, văn bản và so sánh.

use std::ops::Range;

use egui::text::LayoutJob;
use egui::{Color32, FontId, TextFormat};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tok {
    Punct,
    Key,
    Str,
    Num,
    Bool,
    Null,
    Comment,
    /// Chữ không thuộc JSON.
    Other,
    Space,
}

/// Trạng thái ở đầu đoạn.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum State {
    #[default]
    Normal,
    /// Trong chuỗi mở bằng dấu nháy này; `key` nếu là key.
    Str { quote: u8, key: bool },
    BlockComment,
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub punct: Color32,
    pub key: Color32,
    pub str: Color32,
    pub num: Color32,
    pub bool: Color32,
    pub null: Color32,
    pub comment: Color32,
    pub other: Color32,
    /// Số phần tử, gợi ý (chữ phụ).
    pub meta: Color32,
}

impl Palette {
    pub fn new(dark: bool) -> Palette {
        if dark {
            Palette {
                punct: Color32::from_gray(0xc8),
                key: Color32::from_rgb(0x7c, 0xb7, 0xf5),
                str: Color32::from_rgb(0x8f, 0xd1, 0x7a),
                num: Color32::from_rgb(0xf0, 0xb3, 0x6b),
                bool: Color32::from_rgb(0xd0, 0x9a, 0xf5),
                null: Color32::from_gray(0x90),
                comment: Color32::from_rgb(0x7f, 0x8c, 0x7f),
                other: Color32::from_rgb(0xf8, 0x71, 0x71),
                meta: Color32::from_gray(0x9a),
            }
        } else {
            Palette {
                punct: Color32::from_gray(0x40),
                key: Color32::from_rgb(0x00, 0x55, 0xa8),
                str: Color32::from_rgb(0x1a, 0x7f, 0x37),
                num: Color32::from_rgb(0xa8, 0x50, 0x00),
                bool: Color32::from_rgb(0x82, 0x2d, 0xb8),
                null: Color32::from_gray(0x70),
                comment: Color32::from_rgb(0x6a, 0x73, 0x6a),
                other: Color32::from_rgb(0xc4, 0x2b, 0x1c),
                meta: Color32::from_gray(0x70),
            }
        }
    }

    /// Bảng màu cho nền `bg` (màu nền tự chọn): sáng hay tối theo nền.
    pub fn for_bg(bg: Color32) -> Palette {
        Palette::new(crate::colortheme::is_dark(bg))
    }

    pub fn of(&self, t: Tok) -> Color32 {
        match t {
            Tok::Punct | Tok::Space => self.punct,
            Tok::Key => self.key,
            Tok::Str => self.str,
            Tok::Num => self.num,
            Tok::Bool => self.bool,
            Tok::Null => self.null,
            Tok::Comment => self.comment,
            Tok::Other => self.other,
        }
    }
}

/// Token của `s` (khoảng byte trong `s`), bắt đầu ở trạng thái `st`. Trả trạng thái cuối đoạn.
/// Key được nhận khi sau chuỗi (trong cùng đoạn) là dấu `:`.
pub fn tokens(s: &str, st: State, out: &mut Vec<(Range<usize>, Tok)>) -> State {
    let b = s.as_bytes();
    let mut i = 0;
    let mut st = st;
    while i < b.len() {
        match st {
            State::BlockComment => {
                let start = i;
                let mut end = None;
                while i < b.len() {
                    if b[i] == b'*' && b.get(i + 1) == Some(&b'/') {
                        i += 2;
                        end = Some(i);
                        break;
                    }
                    i += 1;
                }
                out.push((start..i, Tok::Comment));
                if end.is_some() {
                    st = State::Normal;
                }
                continue;
            }
            State::Str { quote, key } => {
                let start = i;
                let mut closed = false;
                while i < b.len() {
                    if b[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if b[i] == quote {
                        i += 1;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                let i2 = i.min(b.len());
                i = i2;
                out.push((start..i, if key || followed_by_colon(b, i) { Tok::Key } else { Tok::Str }));
                if closed {
                    st = State::Normal;
                }
                continue;
            }
            State::Normal => {}
        }
        let c = b[i];
        let start = i;
        match c {
            b' ' | b'\t' | b'\r' | b'\n' => {
                while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\r' | b'\n') {
                    i += 1;
                }
                out.push((start..i, Tok::Space));
            }
            b'"' | b'\'' => {
                i += 1;
                let mut closed = false;
                while i < b.len() {
                    if b[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if b[i] == c {
                        i += 1;
                        closed = true;
                        break;
                    }
                    if b[i] == b'\n' {
                        break;
                    }
                    i += 1;
                }
                i = i.min(b.len());
                let key = followed_by_colon(b, i);
                out.push((start..i, if key { Tok::Key } else { Tok::Str }));
                if !closed && i >= b.len() {
                    st = State::Str { quote: c, key: false };
                }
            }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
                out.push((start..i, Tok::Comment));
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                st = State::BlockComment;
                i += 2;
                while i < b.len() {
                    if b[i] == b'*' && b.get(i + 1) == Some(&b'/') {
                        i += 2;
                        st = State::Normal;
                        break;
                    }
                    i += 1;
                }
                out.push((start..i, Tok::Comment));
            }
            b'{' | b'}' | b'[' | b']' | b',' | b':' => {
                i += 1;
                out.push((start..i, Tok::Punct));
            }
            b'-' | b'+' | b'.' | b'0'..=b'9' => {
                i += 1;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || matches!(b[i], b'+' | b'-' | b'.')) {
                    i += 1;
                }
                out.push((start..i, Tok::Num));
            }
            _ if c.is_ascii_alphabetic() || c == b'_' || c == b'$' || c >= 0x80 => {
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'$' || b[i] >= 0x80) {
                    i += 1;
                }
                // ký tự nhiều byte: cắt đúng biên
                while i < b.len() && !s.is_char_boundary(i) {
                    i += 1;
                }
                let t = match &s[start..i] {
                    "true" | "false" => Tok::Bool,
                    "null" => Tok::Null,
                    "Infinity" | "NaN" => Tok::Num,
                    _ if followed_by_colon(b, i) => Tok::Key,
                    _ => Tok::Other,
                };
                out.push((start..i, t));
            }
            _ => {
                i += 1;
                while i < b.len() && !s.is_char_boundary(i) {
                    i += 1;
                }
                out.push((start..i, Tok::Other));
            }
        }
    }
    st
}

fn followed_by_colon(b: &[u8], mut i: usize) -> bool {
    while i < b.len() && matches!(b[i], b' ' | b'\t') {
        i += 1;
    }
    b.get(i) == Some(&b':')
}

/// Cả đoạn văn bản thành một `LayoutJob` có màu (cho ô soạn ngắn, như body của request).
pub fn layout_job(text: &str, font: FontId, pal: &Palette) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut toks = vec![];
    tokens(text, State::Normal, &mut toks);
    for (r, t) in toks {
        job.append(&text[r], 0.0, TextFormat { font_id: font.clone(), color: pal.of(t), ..Default::default() });
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(s: &str) -> Vec<(String, Tok)> {
        let mut v = vec![];
        tokens(s, State::Normal, &mut v);
        v.into_iter().filter(|t| t.1 != Tok::Space).map(|(r, t)| (s[r].to_string(), t)).collect()
    }

    #[test]
    fn basic() {
        let k = kinds(r#"{"a": "b", c: 1.5e3, "d" : [true, null]} // x"#);
        let want = [
            ("{", Tok::Punct),
            ("\"a\"", Tok::Key),
            (":", Tok::Punct),
            ("\"b\"", Tok::Str),
            (",", Tok::Punct),
            ("c", Tok::Key),
            (":", Tok::Punct),
            ("1.5e3", Tok::Num),
            (",", Tok::Punct),
            ("\"d\"", Tok::Key),
            (":", Tok::Punct),
            ("[", Tok::Punct),
            ("true", Tok::Bool),
            (",", Tok::Punct),
            ("null", Tok::Null),
            ("]", Tok::Punct),
            ("}", Tok::Punct),
            ("// x", Tok::Comment),
        ];
        assert_eq!(k, want.iter().map(|(a, b)| (a.to_string(), *b)).collect::<Vec<_>>());
    }

    #[test]
    fn state_across_pieces() {
        let mut v = vec![];
        let st = tokens("[1, /* a", State::Normal, &mut v);
        assert_eq!(st, State::BlockComment);
        v.clear();
        let st = tokens("b */ 2]", st, &mut v);
        assert_eq!(st, State::Normal);
        assert_eq!(v[0].1, Tok::Comment);
        v.clear();
        // một khúc giữa chuỗi của dòng dài
        let st = tokens("lo world\", 3", State::Str { quote: b'"', key: false }, &mut v);
        assert_eq!(st, State::Normal);
        assert_eq!(v[0], (0..9, Tok::Str));
        // ký tự nhiều byte
        assert_eq!(kinds("[đ]")[1], ("đ".to_string(), Tok::Other));
    }
}
