//! Reads IGES files (up to 5.3): solids, and the loose trimmed surfaces that most programs write.
//! Loose surfaces don't tell which side is outside, so that is worked out at the end.

use super::curve::*;
use super::face::Face;
use super::surface::*;
use super::vec::*;
use super::{share, tolerance, Tris};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::OnceLock;

struct Entry {
    kind: i32,
    form: i32,
    /// Another entry that says where this one stands.
    place: usize,
    hidden: bool,
    /// The values after the type number. Texts count as 0.
    n: Vec<f64>,
}

struct File {
    all: HashMap<usize, Entry>,
    tol: f64,
    edges: HashMap<(usize, usize), OnceLock<Vec<V>>>,
}

/// What can be seen by itself.
const SHOWN: &[i32] = &[186, 144, 143, 514, 510, 408, 128, 122, 120, 118, 114, 140, 190, 192, 194, 196, 198];

pub fn read(text: &str) -> Result<Tris, String> {
    let (all, unit) = parse(text)?;
    let mut edges = HashMap::new();
    for (id, e) in all.iter().filter(|(_, e)| e.kind == 504) {
        (1..=e.count(0)).for_each(|i| drop(edges.insert((*id, i), OnceLock::new())));
    }
    let mut f = File { all, tol: 0.0, edges };
    // A ball or a ring may have no other point than its middle.
    let wide = f.all.values().filter_map(|e| match e.kind {
        196 => e.num(1),
        198 => Some(e.num(2)? + e.num(3)?),
        _ => None,
    });
    f.tol = tolerance(wide.map(|r| r * 2.0).fold(extent(f.points().into_iter()), f64::max));
    let mut out = f.build();
    out.iter_mut().flatten().flatten().for_each(|x| *x *= unit as f32);
    Ok(out)
}

/// The entries of the file by number, and the millimetres in its unit.
fn parse(text: &str) -> Result<(HashMap<usize, Entry>, f64), String> {
    let mut parts: HashMap<char, Vec<&str>> = HashMap::new();
    for l in text.lines().filter(|l| l.is_ascii()) {
        if let Some(c) = l.as_bytes().get(72) {
            parts.entry(*c as char).or_default().push(l);
        }
    }
    let get = |c: char| parts.get(&c).map_or(&[][..], |v| &v[..]);
    if get('D').is_empty() {
        let small = if text.lines().any(|l| l.as_bytes().get(72) == Some(&b'C')) {
            "This IGES file is saved in the short form. Save it in the normal text form and try again."
        } else {
            "This IGES file has no shapes in it"
        };
        return Err(small.into());
    }
    let global: String = get('G').iter().map(|l| &l[..72]).collect();
    // The file may choose its own signs for "next value" and "end", with 1H, and 1H; in front.
    let (mut comma, mut end) = (b',', b';');
    let g = global.as_bytes();
    let mut at = 0;
    for sign in 0..2 {
        if g[at.min(g.len())..].starts_with(b"1H") && g.len() > at + 2 {
            *(if sign == 0 { &mut comma } else { &mut end }) = g[at + 2];
            at += 3;
        }
        if g.get(at) == Some(&comma) {
            at += 1;
        }
    }
    let global = values(&global[at.min(global.len())..], comma, end);
    let num = |i: usize| global.get(i - 3).and_then(|v| v.as_ref().ok()).copied().unwrap_or(0.0);
    let named = global.get(15 - 3).and_then(|v| v.as_ref().err()).map_or("", |s| s.trim());
    let unit = match (num(14) as i32, named.to_uppercase().as_str()) {
        (1, _) | (3, "IN" | "INCH") => 25.4,
        (4, _) | (3, "FT") => 304.8,
        (5, _) | (3, "MI") => 1_609_344.0,
        (6, _) | (3, "M") => 1000.0,
        (7, _) | (3, "KM") => 1e6,
        (8, _) | (3, "MIL") => 0.0254,
        (9, _) | (3, "UM") => 0.001,
        (10, _) | (3, "CM") => 10.0,
        (11, _) | (3, "UIN") => 0.0000254,
        _ => 1.0,
    };
    let unit = if num(13) > 0.0 { unit / num(13) } else { unit };

    let mut rows: HashMap<usize, String> = HashMap::new();
    for l in get('P') {
        if let Ok(id) = l[64..72].trim().parse() {
            rows.entry(id).or_default().push_str(&l[..64]);
        }
    }
    let mut all = HashMap::new();
    for (i, pair) in get('D').chunks_exact(2).enumerate() {
        let field = |line: usize, k: usize| pair[line][k * 8..k * 8 + 8].trim();
        let id = 2 * i + 1;
        let row = rows.get(&id).map_or("", |s| s);
        let n = values(row, comma, end).into_iter().skip(1).map(|v| v.unwrap_or(0.0)).collect();
        let whole = |line: usize, k: usize| field(line, k).parse::<i32>().unwrap_or(0);
        let hidden = pair[0][64..72].trim_start().len() == 8 && pair[0][64..66] == *"01";
        all.insert(id, Entry { kind: whole(0, 0), form: whole(1, 4), place: whole(0, 6).max(0) as usize, hidden, n });
    }
    Ok((all, unit))
}

/// The values of one entry: numbers, or texts as an error.
fn values(s: &str, comma: u8, end: u8) -> Vec<Result<f64, String>> {
    let b = s.as_bytes();
    let (mut out, mut at) = (Vec::new(), 0);
    while at < b.len() {
        let from = at;
        while at < b.len() && b[at] != comma && b[at] != end {
            // A text says its own length first: 5HTitle.
            if b[at] == b'H' {
                if let Ok(n) = s[from..at].trim().parse::<usize>() {
                    let to = (at + 1 + n).min(b.len());
                    out.push(Err(s[at + 1..to].to_string()));
                    at = to;
                    while at < b.len() && b[at] != comma && b[at] != end {
                        at += 1;
                    }
                    break;
                }
            }
            at += 1;
        }
        if at >= b.len() || !s[from..at].contains('H') || s[from..at].trim().parse::<f64>().is_ok() {
            out.push(Ok(s[from..at].trim().replace(['D', 'd'], "E").parse().unwrap_or(0.0)));
        }
        if at < b.len() && b[at] == end {
            break;
        }
        at += 1;
    }
    out
}

impl Entry {
    fn num(&self, i: usize) -> Option<f64> {
        self.n.get(i).copied()
    }
    /// A number that points to another entry, or counts something.
    fn count(&self, i: usize) -> usize {
        self.num(i).map_or(0, |x| x.abs() as usize).min(5_000_000)
    }
    fn point(&self, i: usize) -> Option<V> {
        Some(v(self.num(i)?, self.num(i + 1)?, self.num(i + 2)?))
    }
}

/// A curve and the values it runs between.
type Bit = (Curve, [f64; 2]);

impl File {
    /// Curves that are given in the values of a surface, as angles for example, and not in space.
    fn flat_curves(&self) -> HashSet<usize> {
        let mut next: Vec<usize> = Vec::new();
        for e in self.all.values() {
            match e.kind {
                142 => next.push(e.count(2)),
                508 | 141 => {
                    // Every piece of the loop says how many such curves follow it, and in a loop of a
                    // solid each of them has a flag in front.
                    let (pieces, mut at, head, each) = if e.kind == 508 { (e.count(0), 1, 4, 2) } else { (e.count(3), 4, 2, 1) };
                    for _ in 0..pieces.min(e.n.len()) {
                        let n = e.count(at + head).min(e.n.len());
                        next.extend((1..=n).map(|i| e.count(at + head + i * each)));
                        at += head + 1 + n * each;
                    }
                }
                _ => {}
            }
        }
        let mut out = HashSet::new();
        while let Some(id) = next.pop() {
            if id > 0 && out.insert(id) {
                if let Some(e) = self.all.get(&id).filter(|e| e.kind == 102) {
                    next.extend((1..=e.count(0).min(e.n.len())).map(|i| e.count(i)));
                }
            }
        }
        out
    }

    /// All the points that tell how large the model is.
    fn points(&self) -> Vec<V> {
        let flat = self.flat_curves();
        let mut out = Vec::new();
        for (_, e) in self.all.iter().filter(|(id, _)| !flat.contains(id)) {
            match e.kind {
                116 | 110 => out.extend((0..e.n.len() / 3).take(2).filter_map(|i| e.point(i * 3))),
                502 => out.extend((0..e.count(0)).filter_map(|i| e.point(1 + i * 3))),
                126 => {
                    let (k, m) = (e.count(0), e.count(1));
                    out.extend((0..=k).filter_map(|i| e.point(6 + k + m + 2 + k + 1 + i * 3)));
                }
                100 => out.extend([1, 3, 5].into_iter().filter_map(|i| Some(v(e.num(i)?, e.num(i + 1)?, e.num(0)?)))),
                _ => {}
            }
        }
        out
    }

    fn place(&self, id: usize) -> Move {
        let (mut m, mut next) = (Move::NONE, self.all.get(&id).map_or(0, |e| e.place));
        for _ in 0..10 {
            let Some(e) = self.all.get(&next).filter(|e| e.kind == 124 && e.n.len() >= 12) else { break };
            let row = |r: usize| v(e.n[r * 4], e.n[r * 4 + 1], e.n[r * 4 + 2]);
            m = m.then(&Move { m: [row(0), row(1), row(2)], t: v(e.n[3], e.n[7], e.n[11]) });
            next = e.place;
        }
        m
    }

    fn curve(&self, id: usize, deep: u32) -> Option<Bit> {
        let e = self.all.get(&id).filter(|_| deep < 10)?;
        let (c, range) = match e.kind {
            100 => {
                let at = |i: usize| Some(v(e.num(i)?, e.num(i + 1)?, e.num(0)?));
                let (c, from, to) = (at(1)?, at(3)?, at(5)?);
                let r = from.dist(c);
                let c = Curve::Conic { c, x: v(r, 0.0, 0.0), y: v(0.0, r, 0.0) };
                let range = swept(&c, from, to);
                (c, range)
            }
            104 => self.conic(e)?,
            110 => (Curve::Line { p: e.point(0)?, d: e.point(3)? - e.point(0)? }, [0.0, 1.0]),
            102 => {
                let mut out: Vec<V> = Vec::new();
                for i in 1..=e.count(0) {
                    let p = self.row(e.count(i), deep + 1)?;
                    out.extend(p.into_iter().skip(usize::from(!out.is_empty())));
                }
                whole(Curve::Points(out))?
            }
            106 => {
                let (kind, n) = (e.count(0), e.count(1));
                let p = match kind {
                    1 => (0..n).filter_map(|i| Some(v(e.num(3 + i * 2)?, e.num(4 + i * 2)?, e.num(2)?))).collect(),
                    2 => (0..n).filter_map(|i| e.point(2 + i * 3)).collect(),
                    _ => (0..n).filter_map(|i| e.point(2 + i * 6)).collect(),
                };
                whole(Curve::Points(p))?
            }
            112 => {
                let n = e.count(3);
                let mut out = Vec::new();
                for i in 0..n {
                    let (a, b) = (e.num(4 + i)?, e.num(5 + i)?);
                    let c = |k: usize| e.num(5 + n + i * 12 + k);
                    for j in usize::from(i > 0)..=12 {
                        let s = (b - a) * j as f64 / 12.0;
                        let axis = |k: usize| Some(c(k)? + s * (c(k + 1)? + s * (c(k + 2)? + s * c(k + 3)?)));
                        out.push(v(axis(0)?, axis(4)?, axis(8)?));
                    }
                }
                whole(Curve::Points(out))?
            }
            126 => {
                let (k, m) = (e.count(0), e.count(1));
                let knots = e.n.get(6..6 + k + m + 2)?.to_vec();
                let at = 6 + k + m + 2;
                let points = (0..=k).map(|i| weighted(e, at + i, at + k + 1 + i * 3)).collect::<Option<_>>()?;
                let c = Nurbs::new(m, knots, points)?;
                let own = c.domain();
                let end = at + (k + 1) * 4;
                let range = e.num(end).zip(e.num(end + 1)).filter(|r| r.0 < r.1).map_or(own, |r| [r.0.max(own[0]), r.1.min(own[1])]);
                (Curve::Nurbs(c), range)
            }
            _ => return None,
        };
        Some((c.moved(&self.place(id)), range))
    }

    /// Ellipses, hyperbolas and parabolas, given by the numbers of their equation.
    fn conic(&self, e: &Entry) -> Option<Bit> {
        let [a, _, c, d, ee, f] = [0, 1, 2, 3, 4, 5].map(|i| e.num(i).unwrap_or(0.0));
        let z = e.num(6)?;
        let (from, to) = (v(e.num(7)?, e.num(8)?, z), v(e.num(9)?, e.num(10)?, z));
        let (o, x, y) = (v(0.0, 0.0, z), v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0));
        let curve = if a * c > 0.0 {
            let c = Curve::Conic { c: o, x: x * (-f / a).sqrt(), y: y * (-f / c).sqrt() };
            let range = swept(&c, from, to);
            return Some((c, range));
        } else if a * c < 0.0 {
            let (rx, ry) = ((f / a).abs().sqrt(), (f / c).abs().sqrt());
            if f * a < 0.0 {
                Curve::Hyperbola { c: o, x: x * (rx * from.0[0].signum()), y: y * ry }
            } else {
                Curve::Hyperbola { c: o, x: y * (ry * from.0[1].signum()), y: x * rx }
            }
        } else if a != 0.0 {
            Curve::Parabola { c: o, x: y * (-a / ee), y: x }
        } else {
            Curve::Parabola { c: o, x: x * (-c / d), y }
        };
        let range = [curve.nearest(from), curve.nearest(to)];
        Some((curve, range))
    }

    /// The points along a curve, in its own direction.
    fn row(&self, id: usize, deep: u32) -> Option<Vec<V>> {
        let (c, [a, b]) = self.curve(id, deep)?;
        Some(c.sample(a, b, self.tol))
    }

    /// A curve whose own ends are where the file ends it.
    fn bounded(&self, id: usize) -> Option<Curve> {
        let (c, [a, b]) = self.curve(id, 0)?;
        let own = c.domain().is_some_and(|d| (d[0] - a).abs() + (d[1] - b).abs() < 1e-9 * (1.0 + (b - a).abs()));
        Some(match &c {
            Curve::Conic { c, x, y } => Curve::Nurbs(Nurbs::arc(*c, *x, *y, a, b)?),
            Curve::Nurbs(_) | Curve::Points(_) if own => c,
            Curve::Line { .. } => Curve::Points(vec![c.at(a), c.at(b)]),
            _ => Curve::Points(c.sample(a, b, self.tol / 4.0)),
        })
    }

    /// A surface, whether its outside is the other way around than the file's, and its limits.
    fn surface(&self, id: usize, deep: u32) -> Option<(Surface, bool, Option<[[f64; 2]; 2]>)> {
        let e = self.all.get(&id).filter(|_| deep < 6)?;
        let at = |i: usize| self.all.get(&e.count(i)).filter(|p| p.kind == 116 || p.kind == 123).and_then(|p| Some(self.place(e.count(i)).apply(p.point(0)?)));
        let up = v(0.0, 0.0, 1.0);
        let mut limits = None;
        let mut flip = false;
        let s = match e.kind {
            108 => {
                let n = e.point(0)?;
                Surface::Plane(Frame::new(n * (e.num(3)? / n.dot(n).max(1e-300)), n, None))
            }
            190 => Surface::Plane(Frame::new(at(0)?, at(1)?, at(2))),
            192 => Surface::Cone { f: Frame::new(at(0)?, at(1).unwrap_or(up), at(3)), r: e.num(2)?, slope: 0.0 },
            194 => Surface::Cone { f: Frame::new(at(0)?, at(1).unwrap_or(up), at(4)), r: e.num(2)?, slope: e.num(3)?.to_radians().tan() },
            196 => Surface::Sphere { f: Frame::new(at(0)?, at(2).unwrap_or(up), at(3)), r: e.num(1)? },
            198 => Surface::Torus { f: Frame::new(at(0)?, at(1).unwrap_or(up), at(4)), big: e.num(2)?, small: e.num(3)? },
            120 => {
                let (axis, [a, b]) = self.curve(e.count(0), 0)?;
                let (o, z) = (axis.at(a), axis.at(b) - axis.at(a));
                let curve = self.bounded(e.count(1))?;
                limits = Some([[e.num(2)?, e.num(3)?], curve.domain()?]);
                flip = true;
                Surface::Turn { curve, f: Frame::new(o, z, None) }
            }
            122 => {
                let curve = self.bounded(e.count(0))?;
                let own = curve.domain()?;
                limits = Some([own, [0.0, 1.0]]);
                let dir = e.point(1)? - curve.at(own[0]);
                Surface::push(curve, dir)
            }
            118 => {
                let (a, b) = (self.bounded(e.count(0))?, self.bounded(e.count(1))?);
                Surface::Nurbs(Box::new(between(&a, &b, e.count(2) == 1, e.form == 0)?))
            }
            128 => {
                let (k1, k2, m1, m2) = (e.count(0), e.count(1), e.count(2), e.count(3));
                let s = 9;
                let t = s + k1 + m1 + 2;
                let w = t + k2 + m2 + 2;
                let count = (k1 + 1).checked_mul(k2 + 1).filter(|c| w + c * 4 <= e.n.len())?;
                let points = (0..=k1)
                    .map(|i| (0..=k2).map(|j| i + j * (k1 + 1)).map(|n| weighted(e, w + n, w + count + n * 3)).collect::<Option<Vec<_>>>())
                    .collect::<Option<Vec<_>>>()?;
                let end = w + count * 4;
                limits = e.num(end + 3).map(|_| [[e.n[end], e.n[end + 1]], [e.n[end + 2], e.n[end + 3]]]).filter(|l| l.iter().all(|r| r[0] < r[1]));
                Surface::Nurbs(Box::new(Patch::new([m1, m2], [e.n[s..t].to_vec(), e.n[t..w].to_vec()], points)?))
            }
            114 => Surface::Nurbs(Box::new(cubic(e)?)),
            140 => {
                let (s, f, l) = self.surface(e.count(4), deep + 1)?;
                limits = l;
                flip = f;
                Surface::Offset(Box::new(s), e.num(3)? * if f { -1.0 } else { 1.0 })
            }
            _ => return None,
        };
        let m = self.place(id);
        Some((if self.all.contains_key(&e.place) && e.place > 0 { s.moved(&m) } else { s }, flip, limits))
    }

    /// The points of an edge of a solid, the same ones for both faces that meet there.
    fn edge(&self, list: usize, i: usize) -> &[V] {
        let Some(slot) = self.edges.get(&(list, i)) else { return &[] };
        slot.get_or_init(|| {
            let e = &self.all[&list];
            let at = 1 + (i - 1) * 5;
            let corner = |k: usize| self.all.get(&e.count(k)).filter(|p| p.kind == 502)?.point(1 + (e.count(k + 1).checked_sub(1)?) * 3);
            let mut row = self.row(e.count(at), 0).unwrap_or_default();
            if let (Some(a), Some(b)) = (corner(at + 1), corner(at + 3)) {
                match row.len() {
                    0 | 1 => row = vec![a, b],
                    n => (row[0], row[n - 1]) = (a, b),
                }
            }
            row
        })
    }

    /// A loop of a solid's face.
    fn edge_loop(&self, id: usize) -> Vec<V> {
        let Some(e) = self.all.get(&id).filter(|e| e.kind == 508) else { return vec![] };
        let (mut at, mut out) = (1, Vec::new());
        for _ in 0..e.count(0) {
            let row = if e.count(at) == 0 { self.edge(e.count(at + 1), e.count(at + 2)) } else { &[] };
            let n = row.len().saturating_sub(1);
            if e.count(at + 3) == 1 {
                out.extend(&row[..n])
            } else {
                out.extend(row.iter().skip(1).rev())
            }
            at += 5 + 2 * e.count(at + 4);
        }
        out.dedup();
        out
    }

    /// A loop that trims a loose surface.
    fn trim(&self, id: usize, s: &Surface) -> Option<Vec<V>> {
        let e = self.all.get(&id)?;
        // Some files only give the curve in the values of the surface.
        let lifted = |row: Vec<V>| matches!(s, Surface::Nurbs(_)).then(|| row.iter().map(|p| s.at([p.0[0], p.0[1]])).collect::<Vec<V>>());
        let mut out = match e.kind {
            142 => self.row(e.count(3), 0).or_else(|| lifted(self.row(e.count(2), 0)?))?,
            141 => {
                let (mut at, mut out) = (4, Vec::new());
                for _ in 0..e.count(3) {
                    let mut row = self.row(e.count(at), 0)?;
                    if e.count(at + 1) == 2 {
                        row.reverse();
                    }
                    out.extend(row);
                    at += 3 + e.count(at + 2);
                }
                out
            }
            _ => self.row(id, 0)?,
        };
        // Pieces meet only roughly in some files.
        let near = self.tol * 1e-3;
        out.dedup_by(|a, b| a.dist(*b) < near);
        while out.len() > 1 && out[0].dist(out[out.len() - 1]) < near {
            out.pop();
        }
        (out.len() > 1).then_some(out)
    }

    /// Collects the faces of an entry.
    fn faces(&self, id: usize, flip: bool, m: Move, deep: u32, out: &mut Vec<(Face, Move)>) -> Option<()> {
        let e = self.all.get(&id).filter(|_| deep < 12)?;
        let m = if matches!(e.kind, 186 | 514 | 510 | 144 | 143 | 408) { self.place(id).then(&m) } else { m };
        match e.kind {
            186 => {
                self.faces(e.count(0), flip != (e.count(1) == 0), m, deep + 1, out);
                (0..e.count(2)).for_each(|i| {
                    self.faces(e.count(3 + i * 2), flip != (e.count(4 + i * 2) == 0), m, deep + 1, out);
                });
            }
            514 => (0..e.count(0)).for_each(|i| {
                self.faces(e.count(1 + i * 2), flip != (e.count(2 + i * 2) == 0), m, deep + 1, out);
            }),
            510 => {
                let (surface, other, _) = self.surface(e.count(0), 0)?;
                let mut loops: Vec<Vec<V>> = (0..e.count(1)).map(|i| self.edge_loop(e.count(3 + i))).filter(|l| l.len() > 1).collect();
                if flip {
                    loops.iter_mut().for_each(|l| l.reverse());
                }
                out.push((Face { surface, same: other == flip, sure: true, loops, whole: None }, m));
            }
            144 => {
                let (surface, _, limits) = self.surface(e.count(0), 0)?;
                let outer = if e.count(1) == 1 { self.trim(e.count(3), &surface) } else { None };
                let whole = if outer.is_none() { limits } else { None };
                let holes = (0..e.count(2)).filter_map(|i| self.trim(e.count(4 + i), &surface));
                let loops = outer.into_iter().chain(holes).collect();
                out.push((Face { surface, same: true, sure: false, loops, whole }, m));
            }
            143 => {
                let (surface, ..) = self.surface(e.count(1), 0)?;
                let loops = (0..e.count(2)).filter_map(|i| self.trim(e.count(3 + i), &surface)).collect();
                out.push((Face { surface, same: true, sure: false, loops, whole: None }, m));
            }
            408 => {
                let group = self.all.get(&e.count(0)).filter(|g| g.kind == 308)?;
                let by = e.num(4).filter(|s| *s > 0.0).unwrap_or(1.0);
                let own = Move { m: Move::NONE.m.map(|r| r * by), t: e.point(1)? };
                for i in 0..group.count(2) {
                    self.faces(group.count(3 + i), flip, own.then(&m), deep + 1, out);
                }
            }
            _ => {
                let (surface, _, whole) = self.surface(id, 0)?;
                // A surface that never ends and has no edges is only a help line for others.
                if whole.is_some() || matches!(surface, Surface::Sphere { .. } | Surface::Torus { .. } | Surface::Nurbs(_)) {
                    out.push((Face { surface, same: true, sure: false, loops: vec![], whole }, m));
                }
            }
        }
        Some(())
    }

    fn build(&self) -> Tris {
        // Entries that are part of another one are not shown again by themselves.
        let mut inner: HashSet<usize> = HashSet::new();
        for e in self.all.values() {
            let all = |from: usize, n: usize, step: usize| (0..n).map(move |i| e.count(from + i * step));
            match e.kind {
                186 => inner.extend(all(0, 1, 1).chain(all(3, e.count(2), 2))),
                514 => inner.extend(all(1, e.count(0), 2)),
                510 | 144 => inner.insert(e.count(0)).then_some(()).unwrap_or_default(),
                143 => inner.insert(e.count(1)).then_some(()).unwrap_or_default(),
                140 => inner.insert(e.count(4)).then_some(()).unwrap_or_default(),
                308 => inner.extend(all(3, e.count(2), 1)),
                _ => {}
            }
        }
        let mut ids: Vec<usize> = self.all.iter().filter(|(i, e)| SHOWN.contains(&e.kind) && !e.hidden && !inner.contains(i)).map(|(i, _)| *i).collect();
        ids.sort_unstable();
        let mut faces = Vec::new();
        for id in ids {
            self.faces(id, false, Move::NONE, 0, &mut faces);
        }
        let done = share(&faces, |(f, m)| {
            let mut t = Tris::new();
            f.mesh(self.tol, &mut t);
            t.iter_mut().flatten().for_each(|p| *p = m.apply(V(p.map(f64::from))).0.map(|x| x as f32));
            t
        });
        let (sure, loose): (Vec<_>, Vec<_>) = done.into_iter().zip(&faces).partition(|(_, f)| f.0.sure);
        let mut out: Tris = sure.into_iter().flat_map(|t| t.0).collect();
        let mut loose: Vec<Tris> = loose.into_iter().map(|t| t.0).collect();
        outside_out(&mut loose, self.tol);
        out.extend(loose.into_iter().flatten());
        out
    }
}

/// The values between two points of a circle, counterclockwise. The same point twice is all of it.
fn swept(c: &Curve, from: V, to: V) -> [f64; 2] {
    let (a, b) = (c.nearest(from), c.nearest(to));
    let turn = std::f64::consts::TAU;
    if from.dist(to) < 1e-9 || b <= a + 1e-9 {
        [a, b.max(a - turn) + if b <= a + 1e-9 { turn } else { 0.0 }]
    } else {
        [a, b]
    }
}

fn whole(c: Curve) -> Option<Bit> {
    let d = c.domain().filter(|d| d[1] > d[0])?;
    Some((c, d))
}

fn weighted(e: &Entry, w: usize, p: usize) -> Option<[f64; 4]> {
    let (w, p) = (e.num(w)?, e.point(p)?);
    Some([p.0[0] * w, p.0[1] * w, p.0[2] * w, w])
}

/// Straight lines from one curve to another, at equal lengths along both or at equal values.
fn between(a: &Curve, b: &Curve, back: bool, by_length: bool) -> Option<Patch> {
    const N: usize = 160;
    let row = |c: &Curve| -> Option<Vec<V>> {
        let [lo, hi] = c.domain()?;
        let fine: Vec<V> = (0..=N * 4).map(|i| c.at(lo + (hi - lo) * i as f64 / (N * 4) as f64)).collect();
        if !by_length {
            return Some(fine.into_iter().step_by(4).collect());
        }
        let mut far = vec![0.0];
        fine.windows(2).for_each(|w| far.push(far[far.len() - 1] + w[0].dist(w[1])));
        let all = far[far.len() - 1];
        let at = |d: f64| {
            let i = far.partition_point(|x| *x < d).clamp(1, fine.len() - 1);
            let w = if far[i] > far[i - 1] { (d - far[i - 1]) / (far[i] - far[i - 1]) } else { 0.0 };
            fine[i - 1] + (fine[i] - fine[i - 1]) * w
        };
        Some((0..=N).map(|i| at(all * i as f64 / N as f64)).collect())
    };
    let (a, mut b) = (row(a)?, row(b)?);
    if back {
        b.reverse();
    }
    let knots = (0..N + 3).map(|i| i.clamp(1, N + 1) as f64 - 1.0).collect();
    let h = |p: V| [p.0[0], p.0[1], p.0[2], 1.0];
    Patch::new([1, 1], [knots, vec![0.0, 0.0, 1.0, 1.0]], a.into_iter().zip(b).map(|(a, b)| vec![h(a), h(b)]).collect())
}

/// A surface made of cubic pieces, each given by the 16 numbers of its equation.
fn cubic(e: &Entry) -> Option<Patch> {
    let (m, n) = (e.count(2), e.count(3));
    if m == 0 || n == 0 || m > 2000 || n > 2000 {
        return None;
    }
    let (tu, tv) = (e.n.get(4..5 + m)?, e.n.get(5 + m..6 + m + n)?);
    let start = 6 + m + n;
    let mut points = vec![vec![[0.0, 0.0, 0.0, 1.0]; 3 * n + 1]; 3 * m + 1];
    // From powers of a value to the four points that shape a piece.
    let shape = |c: [f64; 4], w: f64| {
        let [a, b, c, d] = [c[0], c[1] * w, c[2] * w * w, c[3] * w * w * w];
        [a, a + b / 3.0, a + b * 2.0 / 3.0 + c / 3.0, a + b + c + d]
    };
    for i in 0..m {
        for j in 0..n {
            let at = start + (i * (n + 1) + j) * 48;
            for axis in 0..3 {
                let c = e.n.get(at + axis * 16..at + axis * 16 + 16)?;
                let rows: [[f64; 4]; 4] = std::array::from_fn(|t| shape([c[t * 4], c[t * 4 + 1], c[t * 4 + 2], c[t * 4 + 3]], tu[i + 1] - tu[i]));
                for (s, row) in points[i * 3..i * 3 + 4].iter_mut().enumerate() {
                    let along = shape(std::array::from_fn(|t| rows[t][s]), tv[j + 1] - tv[j]);
                    (0..4).for_each(|t| row[j * 3 + t][axis] = along[t]);
                }
            }
        }
    }
    let knots = |t: &[f64]| {
        let ends = [t[0], t[t.len() - 1]];
        std::iter::once(ends[0]).chain(t.iter().flat_map(|k| [*k; 3])).chain([ends[1]]).collect()
    };
    Patch::new([3, 3], [knots(tu), knots(tv)], points)
}

/// Turns loose faces so that neighbours agree on their outside and closed shapes face outwards.
fn outside_out(faces: &mut [Tris], tol: f64) {
    let grid = 1.0 / (tol * 0.2).max(1e-6);
    let key = |p: [f32; 3]| p.map(|x| (f64::from(x) * grid).round() as i64);
    let mut rims: HashMap<[[i64; 3]; 2], Vec<(usize, bool)>> = HashMap::new();
    for (i, f) in faces.iter().enumerate() {
        for t in f {
            for k in 0..3 {
                let (a, b) = (key(t[k]), key(t[(k + 1) % 3]));
                if a != b {
                    rims.entry(if a < b { [a, b] } else { [b, a] }).or_default().push((i, a < b));
                }
            }
        }
    }
    // How often two faces run along a shared edge in opposite directions, as they should.
    let mut agree: HashMap<(usize, usize), i32> = HashMap::new();
    for r in rims.values().filter(|r| r.len() == 2 && r[0].0 != r[1].0) {
        let by = if r[0].1 == r[1].1 { -1 } else { 1 };
        *agree.entry((r[0].0, r[1].0)).or_default() += by;
        *agree.entry((r[1].0, r[0].0)).or_default() += by;
    }
    let mut next_to: Vec<Vec<(usize, bool)>> = vec![vec![]; faces.len()];
    agree.iter().filter(|(_, n)| **n != 0).for_each(|((a, b), n)| next_to[*a].push((*b, *n < 0)));
    let size = |t: &[[f32; 3]; 3]| {
        let [a, b, c] = t.map(|p| V(p.map(f64::from)));
        a.dot(b.cross(c)) / 6.0
    };
    let volume: Vec<f64> = faces.iter().map(|f| f.iter().map(size).sum()).collect();
    let mut turned: Vec<Option<bool>> = vec![None; faces.len()];
    for first in 0..faces.len() {
        if turned[first].is_some() {
            continue;
        }
        turned[first] = Some(false);
        let (mut group, mut work) = (vec![first], VecDeque::from([first]));
        while let Some(i) = work.pop_front() {
            for (j, other) in &next_to[i] {
                if turned[*j].is_none() {
                    turned[*j] = turned[i].map(|t| t != *other);
                    group.push(*j);
                    work.push_back(*j);
                }
            }
        }
        let all: f64 = group.iter().map(|i| if turned[*i] == Some(true) { -volume[*i] } else { volume[*i] }).sum();
        if all < 0.0 {
            group.iter().for_each(|i| turned[*i] = turned[*i].map(|t| !t));
        }
    }
    for (f, t) in faces.iter_mut().zip(turned) {
        if t == Some(true) {
            f.iter_mut().for_each(|t| t.swap(1, 2));
        }
    }
}
