//! So sánh hai tài liệu JSON theo cấu trúc: object so theo key (đổi thứ tự key không tính là
//! khác), mảng so theo dãy con chung dài nhất của các phần tử (chèn một phần tử ở đầu chỉ là một
//! chỗ thêm), số so theo giá trị (`1` = `1.0`), chuỗi so sau khi giải mã.
//!
//! [`compare`] trả danh sách khác biệt (thêm / xoá / đổi, có đường dẫn) và các hàng của hai cột
//! song song: mỗi hàng là một dòng của bên trái và / hoặc bên phải, key cùng tên nằm cùng hàng.

use std::collections::HashMap;

use super::{Doc, Kind};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChangeKind {
    Added,
    Removed,
    Changed,
}

#[derive(Clone, Debug)]
pub struct Change {
    pub kind: ChangeKind,
    /// JSONPath (bên phải với chỗ thêm, bên trái với chỗ khác).
    pub path: String,
    pub a: Option<u32>,
    pub b: Option<u32>,
    /// Hàng đầu tiên của chỗ khác trong [`Comparison::rows`].
    pub row: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Same,
    Added,
    Removed,
    Changed,
    /// Object / mảng có khác biệt bên trong (hàng mở / đóng).
    Inner,
}

#[derive(Clone, Debug)]
pub struct Side {
    pub node: u32,
    /// Chữ của dòng (không thụt): `"key": 1`, `"key": {`, `}`; dòng gộp: `"key": { … 3 }`.
    pub text: String,
    /// Độ dài phần key (`"key": `) đầu `text`, để tô màu.
    pub key_len: usize,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub depth: u16,
    pub a: Option<Side>,
    pub b: Option<Side>,
    pub status: Status,
    /// Chỉ số trong [`Comparison::changes`] nếu hàng thuộc một chỗ khác.
    pub change: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Comparison {
    pub changes: Vec<Change>,
    pub rows: Vec<Row>,
}

impl Comparison {
    pub fn count(&self, k: ChangeKind) -> usize {
        self.changes.iter().filter(|c| c.kind == k).count()
    }

    pub fn is_equal(&self) -> bool {
        self.changes.is_empty()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DiffOptions {
    /// Object / mảng giống nhau thu thành một hàng.
    pub fold_same: bool,
}

impl Default for DiffOptions {
    fn default() -> Self {
        DiffOptions { fold_same: true }
    }
}

// ---------------------------------------------------------------------------------------------
// Băm theo cấu trúc

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

fn mix(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Băm của mọi nút: hai cây con bằng nhau theo cấu trúc thì cùng băm.
pub fn hashes(d: &Doc) -> Vec<u64> {
    let mut h = vec![0u64; d.nodes.len()];
    for i in (0..d.nodes.len()).rev() {
        let n = &d.nodes[i];
        let i32_ = i as u32;
        h[i] = match n.kind {
            Kind::Null => 0x6e75_6c6c,
            Kind::Bool => {
                if d.raw(i32_) == "true" {
                    0x7472_7565
                } else {
                    0x6661_6c73
                }
            }
            Kind::Num => match d.num(i32_) {
                Some(v) if v.is_finite() => mix((if v == 0.0 { 0.0 } else { v }).to_bits() ^ 0x4e55_4d00),
                _ => mix(fnv(d.raw(i32_).as_bytes())),
            },
            Kind::Str => mix(fnv(d.str_value(i32_).as_bytes()) ^ 0x5354_5200),
            Kind::Arr => {
                let mut x: u64 = 0x4152_5200;
                for c in d.children(i32_) {
                    x = mix(x ^ h[c as usize]).wrapping_add(1);
                }
                mix(x ^ n.len as u64)
            }
            Kind::Obj => {
                // tổng: không phụ thuộc thứ tự
                let mut x: u64 = 0x4f42_4a00;
                for c in d.children(i32_) {
                    let k = d.key(c).map(|k| fnv(k.as_bytes())).unwrap_or(0);
                    x = x.wrapping_add(mix(k.wrapping_mul(31) ^ h[c as usize]));
                }
                mix(x ^ n.len as u64)
            }
        };
    }
    h
}

// ---------------------------------------------------------------------------------------------

struct Ctx<'a> {
    a: &'a Doc,
    b: &'a Doc,
    ha: Vec<u64>,
    hb: Vec<u64>,
    opts: DiffOptions,
    out: Comparison,
}

/// Chữ của một dòng mở / lá: (chữ, độ dài phần key).
fn head(d: &Doc, i: u32, key: bool, fold: bool) -> (String, usize) {
    let mut s = String::new();
    if key
        && let Some(k) = d.key(i) {
            s.push_str(&super::quote(&k));
            s.push_str(": ");
        }
    let key_len = s.len();
    let n = d.node(i);
    match n.kind {
        Kind::Obj | Kind::Arr => {
            let (o, c) = if n.kind == Kind::Obj { ('{', '}') } else { ('[', ']') };
            if n.len == 0 {
                s.push(o);
                s.push(c);
            } else if fold {
                s.push_str(&format!("{o} … {} {c}", n.len));
            } else {
                s.push(o);
            }
        }
        _ => {
            let mut v = super::write::write_node(d, i, super::write::Format::minify(), 0);
            if v.len() > 4000 {
                let mut cut = 4000;
                while !v.is_char_boundary(cut) {
                    cut -= 1;
                }
                v.truncate(cut);
                v.push('…');
            }
            s.push_str(&v);
        }
    }
    (s, key_len)
}

fn close_text(d: &Doc, i: u32) -> String {
    if d.kind(i) == Kind::Obj { "}".into() } else { "]".into() }
}

#[derive(Clone, Copy)]
enum Which {
    A,
    B,
}

impl Ctx<'_> {
    fn doc(&self, w: Which) -> &Doc {
        match w {
            Which::A => self.a,
            Which::B => self.b,
        }
    }

    /// Các dòng của cây con `i` (một bên).
    fn lines(&self, w: Which, i: u32, key: bool, depth: u16, fold: bool, out: &mut Vec<(u16, Side)>) {
        let d = self.doc(w);
        let n = d.node(i);
        let container = n.kind.is_container() && n.len > 0;
        let (text, key_len) = head(d, i, key, fold && container);
        out.push((depth, Side { node: i, text, key_len }));
        if container && !fold {
            let obj = n.kind == Kind::Obj;
            for c in d.children(i) {
                self.lines(w, c, obj, depth + 1, false, out);
            }
            out.push((depth, Side { node: i, text: close_text(d, i), key_len: 0 }));
        }
    }

    fn change(&mut self, kind: ChangeKind, a: Option<u32>, b: Option<u32>) -> usize {
        let path = match (kind, a, b) {
            (ChangeKind::Added, _, Some(b)) => self.b.path(b),
            (_, Some(a), _) => self.a.path(a),
            (_, _, Some(b)) => self.b.path(b),
            _ => "$".into(),
        };
        self.out.changes.push(Change { kind, path, a, b, row: self.out.rows.len() });
        self.out.changes.len() - 1
    }

    fn one_side(&mut self, w: Which, i: u32, key: bool, depth: u16) {
        let kind = if matches!(w, Which::A) { ChangeKind::Removed } else { ChangeKind::Added };
        let (a, b) = if matches!(w, Which::A) { (Some(i), None) } else { (None, Some(i)) };
        let ch = self.change(kind, a, b);
        let mut ls = vec![];
        self.lines(w, i, key, depth, false, &mut ls);
        let status = if matches!(w, Which::A) { Status::Removed } else { Status::Added };
        for (dp, s) in ls {
            let (a, b) = if matches!(w, Which::A) { (Some(s), None) } else { (None, Some(s)) };
            self.out.rows.push(Row { depth: dp, a, b, status, change: Some(ch) });
        }
    }

    fn pair(&mut self, a: u32, b: u32, key: bool, depth: u16) {
        let (ka, kb) = (self.a.kind(a), self.b.kind(b));
        if self.ha[a as usize] == self.hb[b as usize] {
            let fold = self.opts.fold_same;
            let mut la = vec![];
            let mut lb = vec![];
            self.lines(Which::A, a, key, depth, fold, &mut la);
            self.lines(Which::B, b, key, depth, fold, &mut lb);
            // cùng cấu trúc nhưng thứ tự key có thể khác: ghép theo thứ tự dòng
            let n = la.len().max(lb.len());
            let mut ia = la.into_iter();
            let mut ib = lb.into_iter();
            for _ in 0..n {
                let x = ia.next();
                let y = ib.next();
                let dp = x.as_ref().or(y.as_ref()).map_or(depth, |t| t.0);
                self.out.rows.push(Row { depth: dp, a: x.map(|t| t.1), b: y.map(|t| t.1), status: Status::Same, change: None });
            }
            return;
        }
        if ka == kb && ka.is_container() && self.a.node(a).len > 0 && self.b.node(b).len > 0 {
            let (ta, kla) = head(self.a, a, key, false);
            let (tb, klb) = head(self.b, b, key, false);
            self.out.rows.push(Row {
                depth,
                a: Some(Side { node: a, text: ta, key_len: kla }),
                b: Some(Side { node: b, text: tb, key_len: klb }),
                status: Status::Inner,
                change: None,
            });
            if ka == Kind::Obj {
                self.objects(a, b, depth + 1);
            } else {
                self.arrays(a, b, depth + 1);
            }
            self.out.rows.push(Row {
                depth,
                a: Some(Side { node: a, text: close_text(self.a, a), key_len: 0 }),
                b: Some(Side { node: b, text: close_text(self.b, b), key_len: 0 }),
                status: Status::Inner,
                change: None,
            });
            return;
        }
        // giá trị khác (hoặc khác kiểu): hai bên cạnh nhau
        let ch = self.change(ChangeKind::Changed, Some(a), Some(b));
        let mut la = vec![];
        let mut lb = vec![];
        self.lines(Which::A, a, key, depth, false, &mut la);
        self.lines(Which::B, b, key, depth, false, &mut lb);
        let n = la.len().max(lb.len());
        let mut ia = la.into_iter();
        let mut ib = lb.into_iter();
        for _ in 0..n {
            let x = ia.next();
            let y = ib.next();
            let dp = x.as_ref().or(y.as_ref()).map_or(depth, |t| t.0);
            self.out.rows.push(Row { depth: dp, a: x.map(|t| t.1), b: y.map(|t| t.1), status: Status::Changed, change: Some(ch) });
        }
    }

    fn objects(&mut self, a: u32, b: u32, depth: u16) {
        let mut bkeys: HashMap<String, u32> = HashMap::new();
        let bkids: Vec<u32> = self.b.children(b).collect();
        for &c in &bkids {
            bkeys.insert(self.b.key(c).map(|k| k.into_owned()).unwrap_or_default(), c);
        }
        let mut seen = std::collections::HashSet::new();
        let akids: Vec<u32> = self.a.children(a).collect();
        for c in akids {
            let k = self.a.key(c).map(|k| k.into_owned()).unwrap_or_default();
            match bkeys.get(&k) {
                Some(&bc) => {
                    seen.insert(bc);
                    self.pair(c, bc, true, depth);
                }
                None => self.one_side(Which::A, c, true, depth),
            }
        }
        for c in bkids {
            if !seen.contains(&c) {
                self.one_side(Which::B, c, true, depth);
            }
        }
    }

    fn arrays(&mut self, a: u32, b: u32, depth: u16) {
        let ak: Vec<u32> = self.a.children(a).collect();
        let bk: Vec<u32> = self.b.children(b).collect();
        let matches = lcs(
            &ak.iter().map(|&c| self.ha[c as usize]).collect::<Vec<_>>(),
            &bk.iter().map(|&c| self.hb[c as usize]).collect::<Vec<_>>(),
        );
        let (mut i, mut j) = (0, 0);
        let gap = |me: &mut Self, i0: usize, i1: usize, j0: usize, j1: usize| {
            let n = (i1 - i0).min(j1 - j0);
            for k in 0..n {
                me.pair(ak[i0 + k], bk[j0 + k], false, depth);
            }
            for &c in &ak[i0 + n..i1] {
                me.one_side(Which::A, c, false, depth);
            }
            for &c in &bk[j0 + n..j1] {
                me.one_side(Which::B, c, false, depth);
            }
        };
        for (mi, mj) in matches {
            gap(self, i, mi, j, mj);
            self.pair(ak[mi], bk[mj], false, depth);
            i = mi + 1;
            j = mj + 1;
        }
        gap(self, i, ak.len(), j, bk.len());
    }
}

/// Các cặp chỉ số bằng nhau của dãy con chung dài nhất. Mảng quá lớn: so theo vị trí.
fn lcs(a: &[u64], b: &[u64]) -> Vec<(usize, usize)> {
    // phần đầu và cuối giống nhau: bỏ ra trước
    let mut pre = 0;
    while pre < a.len() && pre < b.len() && a[pre] == b[pre] {
        pre += 1;
    }
    let mut suf = 0;
    while suf < a.len() - pre && suf < b.len() - pre && a[a.len() - 1 - suf] == b[b.len() - 1 - suf] {
        suf += 1;
    }
    let ma = &a[pre..a.len() - suf];
    let mb = &b[pre..b.len() - suf];
    let mut out: Vec<(usize, usize)> = (0..pre).map(|k| (k, k)).collect();
    let (n, m) = (ma.len(), mb.len());
    if n > 0 && m > 0 {
        if n * m <= 4_000_000 {
            let w = m + 1;
            let mut t = vec![0u32; (n + 1) * w];
            for x in (0..n).rev() {
                for y in (0..m).rev() {
                    t[x * w + y] = if ma[x] == mb[y] {
                        t[(x + 1) * w + y + 1] + 1
                    } else {
                        t[(x + 1) * w + y].max(t[x * w + y + 1])
                    };
                }
            }
            let (mut x, mut y) = (0, 0);
            while x < n && y < m {
                if ma[x] == mb[y] {
                    out.push((pre + x, pre + y));
                    x += 1;
                    y += 1;
                } else if t[(x + 1) * w + y] >= t[x * w + y + 1] {
                    x += 1;
                } else {
                    y += 1;
                }
            }
        } else {
            for k in 0..n.min(m) {
                if ma[k] == mb[k] {
                    out.push((pre + k, pre + k));
                }
            }
        }
    }
    for k in 0..suf {
        out.push((a.len() - suf + k, b.len() - suf + k));
    }
    out
}

/// So sánh `a` (trái) với `b` (phải).
pub fn compare(a: &Doc, b: &Doc, opts: DiffOptions) -> Comparison {
    let mut c = Ctx { a, b, ha: hashes(a), hb: hashes(b), opts, out: Comparison::default() };
    if a.nodes.is_empty() || b.nodes.is_empty() {
        return c.out;
    }
    c.pair(0, 0, false, 0);
    c.out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmp(a: &str, b: &str) -> Comparison {
        compare(&Doc::parse_str(a).unwrap(), &Doc::parse_str(b).unwrap(), DiffOptions { fold_same: false })
    }

    fn summary(c: &Comparison) -> Vec<(ChangeKind, String)> {
        c.changes.iter().map(|x| (x.kind, x.path.clone())).collect()
    }

    #[test]
    fn key_order_is_not_a_difference() {
        let c = cmp(r#"{"a": 1, "b": {"x": [1, 2], "y": "s"}}"#, r#"{"b": {"y": "s", "x": [1, 2]}, "a": 1.0}"#);
        assert!(c.is_equal(), "{:?}", summary(&c));
        assert!(c.rows.iter().all(|r| r.status == Status::Same));
    }

    #[test]
    fn added_removed_changed() {
        let c = cmp(
            r#"{"name": "Lan", "age": 30, "tags": ["a", "b"], "old": true}"#,
            r#"{"name": "Lan", "age": 31, "tags": ["a", "b", "c"], "new": null}"#,
        );
        assert_eq!(
            summary(&c),
            vec![
                (ChangeKind::Changed, "$.age".to_string()),
                (ChangeKind::Added, "$.tags[2]".to_string()),
                (ChangeKind::Removed, "$.old".to_string()),
                (ChangeKind::Added, "$.new".to_string()),
            ]
        );
        assert_eq!(c.count(ChangeKind::Added), 2);
        // hàng của chỗ đổi có cả hai bên
        let r = &c.rows[c.changes[0].row];
        assert_eq!(r.a.as_ref().unwrap().text, "\"age\": 30");
        assert_eq!(r.b.as_ref().unwrap().text, "\"age\": 31");
        assert_eq!(r.status, Status::Changed);
    }

    #[test]
    fn insert_at_front_of_array_is_one_change() {
        let c = cmp(r#"[{"id":1},{"id":2},{"id":3}]"#, r#"[{"id":0},{"id":1},{"id":2},{"id":3}]"#);
        assert_eq!(summary(&c), vec![(ChangeKind::Added, "$[0]".to_string())]);
        // một trường đổi trong phần tử: chỉ trường đó
        let c = cmp(r#"[{"id":1,"v":"a"},{"id":2,"v":"b"}]"#, r#"[{"id":1,"v":"a"},{"id":2,"v":"B"}]"#);
        assert_eq!(summary(&c), vec![(ChangeKind::Changed, "$[1].v".to_string())]);
    }

    #[test]
    fn type_change_and_fold() {
        let c = cmp(r#"{"a": [1, 2]}"#, r#"{"a": {"x": 1}}"#);
        assert_eq!(summary(&c), vec![(ChangeKind::Changed, "$.a".to_string())]);
        let f = compare(
            &Doc::parse_str(r#"{"same": {"x": [1, 2, 3]}, "d": 1}"#).unwrap(),
            &Doc::parse_str(r#"{"same": {"x": [1, 2, 3]}, "d": 2}"#).unwrap(),
            DiffOptions { fold_same: true },
        );
        assert_eq!(f.rows[1].a.as_ref().unwrap().text, "\"same\": { … 1 }");
        assert_eq!(f.rows.len(), 4);
    }

    #[test]
    fn lcs_pairs() {
        assert_eq!(lcs(&[1, 2, 3], &[1, 3]), vec![(0, 0), (2, 1)]);
        assert_eq!(lcs(&[], &[1]), vec![]);
        assert_eq!(lcs(&[5, 1, 2], &[1, 2, 6]), vec![(1, 0), (2, 1)]);
    }
}
