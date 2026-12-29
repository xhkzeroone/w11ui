//! Đường dẫn của một nút: JSONPath (`$.users[3].address.city`) để hiện và chép, JSON Pointer
//! (`/users/3/address/city`) để tìm lại nút sau khi parse lại.

use super::{Doc, Kind, NONE};

/// Key viết được sau dấu chấm (`$.name`) không?
pub fn is_plain_key(k: &str) -> bool {
    let mut cs = k.chars();
    match cs.next() {
        Some(c) if c.is_alphabetic() || c == '_' || c == '$' => {}
        _ => return false,
    }
    cs.all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

/// Một đoạn JSONPath cho key `k`: `.k` hoặc `['k']`.
pub fn push_key(out: &mut String, k: &str) {
    if is_plain_key(k) {
        out.push('.');
        out.push_str(k);
    } else {
        out.push_str("['");
        for c in k.chars() {
            match c {
                '\'' => out.push_str("\\'"),
                '\\' => out.push_str("\\\\"),
                c => out.push(c),
            }
        }
        out.push_str("']");
    }
}

impl Doc {
    /// Các nút từ gốc (không tính) xuống `i`.
    fn chain(&self, i: u32) -> Vec<u32> {
        let mut v = vec![];
        let mut cur = i;
        while self.nodes[cur as usize].parent != NONE {
            v.push(cur);
            cur = self.nodes[cur as usize].parent;
        }
        v.reverse();
        v
    }

    /// JSONPath của nút: `$`, `$.a.b[2]`, `$['tên có dấu cách']`.
    pub fn path(&self, i: u32) -> String {
        let mut out = String::from("$");
        for c in self.chain(i) {
            match self.key(c) {
                Some(k) => push_key(&mut out, &k),
                None => {
                    out.push('[');
                    out.push_str(&self.nodes[c as usize].idx.to_string());
                    out.push(']');
                }
            }
        }
        out
    }

    /// JSON Pointer (RFC 6901) của nút; gốc là chuỗi rỗng.
    pub fn pointer(&self, i: u32) -> String {
        let mut out = String::new();
        for c in self.chain(i) {
            out.push('/');
            match self.key(c) {
                Some(k) => out.push_str(&k.replace('~', "~0").replace('/', "~1")),
                None => out.push_str(&self.nodes[c as usize].idx.to_string()),
            }
        }
        out
    }

    /// Nút của một JSON Pointer.
    pub fn resolve_pointer(&self, ptr: &str) -> Option<u32> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut cur = 0u32;
        if ptr.is_empty() {
            return Some(0);
        }
        for part in ptr.strip_prefix('/')?.split('/') {
            let key = part.replace("~1", "/").replace("~0", "~");
            cur = match self.kind(cur) {
                Kind::Obj => {
                    // key trùng: lấy cái cuối, như JSON.parse
                    self.children(cur).filter(|&c| self.key(c).as_deref() == Some(key.as_str())).last()?
                }
                Kind::Arr => self.child(cur, key.parse().ok()?)?,
                _ => return None,
            };
        }
        Some(cur)
    }

    /// Nút của một JSONPath đơn giản (chỉ `.key`, `['key']`, `[n]`), như [`Doc::path`] viết ra.
    pub fn resolve_path(&self, path: &str) -> Option<u32> {
        let segs = parse_simple(path)?;
        let mut cur = 0u32;
        if self.nodes.is_empty() {
            return None;
        }
        for s in segs {
            cur = match s {
                Seg::Key(k) => self.member(cur, &k)?,
                Seg::Index(n) => {
                    if self.kind(cur) != Kind::Arr {
                        return None;
                    }
                    let len = self.nodes[cur as usize].len as i64;
                    let n = if n < 0 { len + n } else { n };
                    self.child(cur, usize::try_from(n).ok()?)?
                }
            };
        }
        Some(cur)
    }
}

enum Seg {
    Key(String),
    Index(i64),
}

fn parse_simple(p: &str) -> Option<Vec<Seg>> {
    let p = p.trim();
    let mut s = p.strip_prefix('$').unwrap_or(p);
    let mut out = vec![];
    while !s.is_empty() {
        if let Some(r) = s.strip_prefix('.') {
            let end = r.find(['.', '[']).unwrap_or(r.len());
            if end == 0 {
                return None;
            }
            out.push(Seg::Key(r[..end].to_string()));
            s = &r[end..];
        } else {
            let r = s.strip_prefix('[')?;
            let r = r.trim_start();
            if let Some(q) = r.chars().next().filter(|c| *c == '\'' || *c == '"') {
                let mut key = String::new();
                let mut it = r[1..].char_indices();
                let mut end = None;
                while let Some((i, c)) = it.next() {
                    if c == '\\' {
                        if let Some((_, n)) = it.next() {
                            key.push(n);
                        }
                    } else if c == q {
                        end = Some(i + 2);
                        break;
                    } else {
                        key.push(c);
                    }
                }
                let rest = r[end?..].trim_start().strip_prefix(']')?;
                out.push(Seg::Key(key));
                s = rest;
            } else {
                let close = r.find(']')?;
                out.push(Seg::Index(r[..close].trim().parse().ok()?));
                s = &r[close + 1..];
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::super::Doc;

    #[test]
    fn paths() {
        let d = Doc::parse_str(r#"{"users": [{"address": {"city": "Huế"}}, {"a b": 1, "x/y~": 2}]}"#).unwrap();
        let users = d.member(0, "users").unwrap();
        let city = d.member(d.member(d.child(users, 0).unwrap(), "address").unwrap(), "city").unwrap();
        assert_eq!(d.path(city), "$.users[0].address.city");
        assert_eq!(d.pointer(city), "/users/0/address/city");
        let second = d.child(users, 1).unwrap();
        let ab = d.member(second, "a b").unwrap();
        assert_eq!(d.path(ab), "$.users[1]['a b']");
        let xy = d.member(second, "x/y~").unwrap();
        assert_eq!(d.pointer(xy), "/users/1/x~1y~0");
        assert_eq!(d.resolve_pointer("/users/1/x~1y~0"), Some(xy));
        assert_eq!(d.resolve_pointer(""), Some(0));
        assert_eq!(d.resolve_path("$.users[0].address.city"), Some(city));
        assert_eq!(d.resolve_path("$.users[-1]['a b']"), Some(ab));
        assert_eq!(d.resolve_path("$.nope"), None);
        assert_eq!(d.path(0), "$");
    }
}
