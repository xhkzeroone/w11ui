//! Viết lại tài liệu: định dạng đẹp (thụt 2, 4 hoặc tab), rút gọn, sắp xếp key. Kết quả luôn là
//! JSON chuẩn: comment bỏ đi, chuỗi nháy đơn / key không nháy / số JSON5 đổi về dạng chuẩn.
//! JSON Lines vẫn là mỗi dòng một giá trị (rút gọn).

use super::{Doc, Kind, quote_into};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub enum Indent {
    #[default]
    Two,
    Four,
    Tab,
}

impl Indent {
    pub fn unit(self) -> &'static str {
        match self {
            Indent::Two => "  ",
            Indent::Four => "    ",
            Indent::Tab => "\t",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    /// `None`: rút gọn (không khoảng trắng).
    pub indent: Option<Indent>,
    pub sort_keys: bool,
}

impl Format {
    pub fn pretty(indent: Indent) -> Format {
        Format { indent: Some(indent), sort_keys: false }
    }

    pub fn minify() -> Format {
        Format { indent: None, sort_keys: false }
    }
}

/// Cả tài liệu theo `f`.
pub fn write(doc: &Doc, f: Format) -> String {
    let mut out = String::with_capacity(doc.text.len() + doc.text.len() / 4);
    if doc.nodes.is_empty() {
        return out;
    }
    if doc.lines {
        let one = Format { indent: None, ..f };
        for c in doc.children(0) {
            write_value(doc, c, one, 0, &mut out);
            out.push('\n');
        }
        return out;
    }
    write_value(doc, 0, f, 0, &mut out);
    if f.indent.is_some() {
        out.push('\n');
    }
    out
}

/// Một nút (cây con) theo `f`, thụt từ cấp `level`.
pub fn write_node(doc: &Doc, i: u32, f: Format, level: usize) -> String {
    let mut out = String::new();
    write_value(doc, i, f, level, &mut out);
    out
}

fn newline(out: &mut String, f: Format, level: usize) {
    if let Some(ind) = f.indent {
        out.push('\n');
        for _ in 0..level {
            out.push_str(ind.unit());
        }
    }
}

fn write_value(doc: &Doc, i: u32, f: Format, level: usize, out: &mut String) {
    let n = doc.node(i);
    match n.kind {
        Kind::Obj | Kind::Arr => {
            let (open, close) = if n.kind == Kind::Obj { ('{', '}') } else { ('[', ']') };
            out.push(open);
            if n.len == 0 {
                out.push(close);
                return;
            }
            let mut kids: Vec<u32> = doc.children(i).collect();
            if f.sort_keys && n.kind == Kind::Obj {
                kids.sort_by_cached_key(|&c| doc.key(c).map(|k| k.into_owned()).unwrap_or_default());
            }
            for (k, c) in kids.iter().enumerate() {
                if k > 0 {
                    out.push(',');
                }
                newline(out, f, level + 1);
                if n.kind == Kind::Obj {
                    write_key(doc, *c, out);
                    out.push(':');
                    if f.indent.is_some() {
                        out.push(' ');
                    }
                }
                write_value(doc, *c, f, level + 1, out);
            }
            newline(out, f, level);
            out.push(close);
        }
        Kind::Str => write_string(doc.raw(i), out),
        Kind::Num => write_number(doc.raw(i), out),
        Kind::Bool | Kind::Null => out.push_str(doc.raw(i)),
    }
}

fn write_key(doc: &Doc, i: u32, out: &mut String) {
    let Some(r) = doc.key_span(i) else {
        return;
    };
    let t = &doc.text[r];
    if t.starts_with('"') || t.starts_with('\'') {
        write_string(t, out);
    } else {
        quote_into(out, t);
    }
}

/// Chuỗi đã là JSON chuẩn thì chép nguyên; không thì giải mã rồi viết lại.
fn write_string(raw: &str, out: &mut String) {
    let b = raw.as_bytes();
    let mut standard = b.first() == Some(&b'"');
    if standard {
        let mut j = 1;
        while j + 1 < b.len() {
            match b[j] {
                b'\\' => {
                    if !matches!(b[j + 1], b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' | b'u') {
                        standard = false;
                        break;
                    }
                    j += 2;
                }
                c if c < 0x20 => {
                    standard = false;
                    break;
                }
                _ => j += 1,
            }
        }
    }
    if standard {
        out.push_str(raw);
    } else {
        quote_into(out, &super::unescape(raw));
    }
}

fn is_standard_number(t: &str) -> bool {
    let b = t.as_bytes();
    let mut i = 0;
    if b.first() == Some(&b'-') {
        i = 1;
    }
    let d0 = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == d0 || (i - d0 > 1 && b[d0] == b'0') {
        return false;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let f0 = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == f0 {
            return false;
        }
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let e0 = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == e0 {
            return false;
        }
    }
    i == b.len()
}

fn write_number(raw: &str, out: &mut String) {
    if is_standard_number(raw) {
        out.push_str(raw);
        return;
    }
    match super::parse_number(raw) {
        Some(v) if v.is_finite() => out.push_str(&format_f64(v)),
        // Infinity / NaN không có trong JSON
        _ => out.push_str("null"),
    }
}

/// Số dạng ngắn nhất: số nguyên thì không có `.0`.
pub fn format_f64(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 9.007_199_254_740_992e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// Thụt lề tài liệu đang dùng (đoán từ dòng thụt đầu tiên); không đoán được thì `None`.
pub fn detect_indent(text: &str) -> Option<Indent> {
    for line in text.lines().skip(1).take(200) {
        if line.starts_with('\t') {
            return Some(Indent::Tab);
        }
        let n = line.len() - line.trim_start_matches(' ').len();
        if n > 0 && n < line.len() {
            return Some(if n == 4 { Indent::Four } else { Indent::Two });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Doc {
        Doc::parse_str(s).unwrap()
    }

    #[test]
    fn pretty_and_minify() {
        let doc = d(r#"{"b":[1,2,{}],"a":{"x":null,"y":"s"},"e":[]}"#);
        assert_eq!(
            write(&doc, Format::pretty(Indent::Two)),
            "{\n  \"b\": [\n    1,\n    2,\n    {}\n  ],\n  \"a\": {\n    \"x\": null,\n    \"y\": \"s\"\n  },\n  \"e\": []\n}\n"
        );
        let four = write(&doc, Format::pretty(Indent::Four));
        assert!(four.contains("\n        1,"));
        assert!(write(&doc, Format::pretty(Indent::Tab)).contains("\n\t\t1,"));
        let min = write(&d(&four), Format::minify());
        assert_eq!(min, r#"{"b":[1,2,{}],"a":{"x":null,"y":"s"},"e":[]}"#);
    }

    #[test]
    fn sort_keys() {
        let doc = d(r#"{"b":1,"a":{"d":1,"c":2}}"#);
        let f = Format { indent: None, sort_keys: true };
        assert_eq!(write(&doc, f), r#"{"a":{"c":2,"d":1},"b":1}"#);
    }

    #[test]
    fn json5_becomes_json() {
        let doc = d("// x\n{a: 'it\\'s', b: 0x10, c: +.5, d: Infinity, e: [1,],}");
        assert_eq!(write(&doc, Format::minify()), r#"{"a":"it's","b":16,"c":0.5,"d":null,"e":[1]}"#);
    }

    #[test]
    fn json_lines_stay_lines() {
        let doc = d("{\"a\": 1}\n{\"a\":   2}\n");
        assert_eq!(write(&doc, Format::pretty(Indent::Two)), "{\"a\":1}\n{\"a\":2}\n");
    }

    #[test]
    fn indent_detection() {
        assert_eq!(detect_indent("{\n    \"a\": 1\n}"), Some(Indent::Four));
        assert_eq!(detect_indent("{\n  \"a\": 1\n}"), Some(Indent::Two));
        assert_eq!(detect_indent("{\n\t\"a\": 1\n}"), Some(Indent::Tab));
        assert_eq!(detect_indent("{}"), None);
    }
}
