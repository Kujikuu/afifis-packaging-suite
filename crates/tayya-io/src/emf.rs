//! Windows pictures made of lines (EMF), for Word, PowerPoint and older programs.

use crate::fit::{chains, is_loop};
use crate::flat::{bounds, cross, Group, Item};
use crate::guess::Look;
use crate::sink::Sink;
use crate::{text, Imported};
use std::collections::HashMap;
use tayya_geom::{pt, Curve, Xf, P2};

/// Steps in a millimetre. The picture itself says how big it is.
const UNITS: f64 = 100.0;
/// The screen that the picture pretends to be made for: pixels and millimetres.
const SCREEN: ([u32; 2], [u32; 2]) = ([12800, 8000], [1280, 800]);

struct Out {
    data: Vec<u8>,
    count: u32,
    low: P2,
    top: f64,
}

impl Out {
    fn record(&mut self, kind: u32, body: &[u32]) {
        self.count += 1;
        self.data.extend(kind.to_le_bytes());
        self.data.extend((8 + body.len() as u32 * 4).to_le_bytes());
        body.iter().for_each(|v| self.data.extend(v.to_le_bytes()));
    }
    /// Upwards on the drawing is downwards here.
    fn place(&self, p: P2) -> [u32; 2] {
        [((p.x - self.low.x) * UNITS).round() as i32 as u32, ((self.top - p.y) * UNITS).round() as i32 as u32]
    }
    fn chain(&mut self, chain: &[Curve]) {
        let start = self.place(chain[0].start());
        self.record(27, &start);
        for c in chain {
            if let Curve::Line { b, .. } = c {
                let to = self.place(*b);
                self.record(54, &to);
                continue;
            }
            let mut points = Vec::new();
            for b in c.to_beziers() {
                if let Curve::Bezier { p } = b {
                    points.extend(p[1..].iter().flat_map(|q| self.place(*q)));
                }
            }
            let mut body = vec![0, 0, u32::MAX, u32::MAX, points.len() as u32 / 2];
            body.extend(points);
            self.record(5, &body);
        }
        if is_loop(chain, 0.01) {
            self.record(61, &[]);
        }
    }
}

pub fn write(groups: &[Group]) -> Vec<u8> {
    let b = bounds(groups, true);
    let mut out = Out { data: vec![], count: 1, low: b.min, top: b.max.y };
    let pixels = [(b.w() * 10.0).ceil() as u32, (b.h() * 10.0).ceil() as u32];
    let size = pixels.map(|p| p * (UNITS / 10.0) as u32);
    let whole = [0, 0, u32::MAX, u32::MAX];
    out.record(17, &[8]);
    out.record(10, &[0, 0]);
    out.record(9, &size);
    out.record(12, &[0, 0]);
    out.record(11, &pixels);
    for g in groups {
        let color = u32::from(g.color[0]) | u32::from(g.color[1]) << 8 | u32::from(g.color[2]) << 16;
        // A round pen with this width, and a brush, as things number 1 and 2.
        let style = 0x1_0000 | if g.dash.is_empty() { 0 } else { 7 };
        let dash: Vec<u32> = g.dash.iter().map(|d| (d * UNITS).round().max(1.0) as u32).collect();
        let mut pen = vec![1, 0, 0, 0, 0, style, (g.width * UNITS).round().max(1.0) as u32, 0, color, 0, dash.len() as u32];
        pen.extend(dash);
        out.record(95, &pen);
        out.record(39, &[2, 0, color, 0]);
        out.record(37, &[1]);
        out.record(37, &[2]);
        let mut lines = Vec::new();
        for i in &g.items {
            let fills = match i {
                Item::Line(c) => {
                    lines.push(*c);
                    continue;
                }
                Item::Point(p) => {
                    lines.extend(cross(*p));
                    continue;
                }
                Item::Fill(loops) => loops.clone(),
                Item::Text { at, height, angle, text: words, centered } => text::outlines(words, *at, *height, *angle, *centered),
                Item::Picture(_) => continue,
            };
            out.record(59, &[]);
            for l in fills.iter().filter(|l| !l.is_empty()) {
                out.chain(l);
            }
            out.record(60, &[]);
            out.record(62, &whole);
        }
        for chain in chains(&lines, 0.01) {
            out.record(59, &[]);
            out.chain(&chain);
            out.record(60, &[]);
            out.record(64, &whole);
        }
        // Back to the pen and brush that are always there, and drop these two.
        out.record(37, &[0x8000_0007]);
        out.record(37, &[0x8000_0005]);
        out.record(40, &[1]);
        out.record(40, &[2]);
    }
    out.record(14, &[0, 16, 20]);
    let mut head: Vec<u32> = vec![1, 108, 0, 0, pixels[0], pixels[1], 0, 0, size[0], size[1], 0x464d_4520, 0x1_0000];
    head.extend([108 + out.data.len() as u32, out.count, 3, 0, 0, 0]);
    head.extend(SCREEN.0);
    head.extend(SCREEN.1);
    head.extend([0, 0, 0, SCREEN.1[0] * 1000, SCREEN.1[1] * 1000]);
    let mut file: Vec<u8> = head.into_iter().flat_map(u32::to_le_bytes).collect();
    file.extend(out.data);
    file
}

// Shapes that both kinds of Windows picture have. `sides` are left, top, right and bottom.

pub(crate) fn joined(p: &[P2]) -> Vec<Curve> {
    p.windows(2).map(|w| Curve::line(w[0], w[1])).collect()
}
pub(crate) fn around(p: &[P2]) -> Vec<Curve> {
    let mut v = joined(p);
    if let (Some(a), Some(z)) = (p.first(), p.last()) {
        v.push(Curve::line(*z, *a));
    }
    v
}
pub(crate) fn middle(sides: &[f64; 4]) -> P2 {
    pt((sides[0] + sides[2]) / 2.0, (sides[1] + sides[3]) / 2.0)
}
pub(crate) fn round(sides: &[f64; 4]) -> Vec<Curve> {
    Curve::ellipse(middle(sides), (sides[2] - sides[0]).abs() / 2.0, (sides[3] - sides[1]).abs() / 2.0, 0.0)
}
/// Part of an ellipse, counter-clockwise on the screen. `up` says that Y goes up there.
pub(crate) fn arc(sides: &[f64; 4], from: P2, to: P2, up: bool) -> Vec<Curve> {
    let e = middle(sides);
    let r = pt((sides[2] - sides[0]).abs() / 2.0, (sides[3] - sides[1]).abs() / 2.0);
    let angle = |p: P2| ((p.y - e.y) / r.y.max(1e-9)).atan2((p.x - e.x) / r.x.max(1e-9));
    let whole = std::f64::consts::TAU;
    let way = if up { 1.0 } else { -1.0 };
    let turn = ((angle(to) - angle(from)) * way).rem_euclid(whole);
    let unit = Curve::Arc { c: pt(0.0, 0.0), r: 1.0, start: angle(from), sweep: way * if turn == 0.0 { whole } else { turn } };
    unit.transform_any(&Xf { a: r.x, b: 0.0, c: 0.0, d: r.y, e: e.x, f: e.y })
}

/// What the picture is drawn with at one moment.
#[derive(Clone)]
struct State {
    look: Look,
    /// Lines, and areas, are painted at all.
    pen: bool,
    brush: bool,
    world: Xf,
    window: [f64; 4],
    port: [f64; 4],
    fixed: bool,
    at: P2,
}

impl State {
    fn new() -> State {
        State {
            look: Look::default(),
            pen: true,
            brush: true,
            world: Xf::ID,
            window: [0.0, 0.0, 1.0, 1.0],
            port: [0.0, 0.0, 1.0, 1.0],
            fixed: true,
            at: pt(0.0, 0.0),
        }
    }
    /// From the numbers in the file to pixels.
    fn place(&self) -> Xf {
        let [wx, wy, ww, wh] = self.window;
        let [px, py, pw, ph] = self.port;
        let (kx, ky) = if self.fixed || ww == 0.0 || wh == 0.0 { (1.0, 1.0) } else { (pw / ww, ph / wh) };
        let w = self.world;
        let m = Xf { a: kx, b: 0.0, c: 0.0, d: ky, e: px - wx * kx, f: py - wy * ky };
        let (o, x, y) = (m.apply(w.apply(pt(0.0, 0.0))), m.apply(w.apply(pt(1.0, 0.0))), m.apply(w.apply(pt(0.0, 1.0))));
        Xf { a: x.x - o.x, b: x.y - o.y, c: y.x - o.x, d: y.y - o.y, e: o.x, f: o.y }
    }
}

pub fn read(data: &[u8], scale: Option<f64>) -> Result<Imported, String> {
    let long = |at: usize| data.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let int = |at: usize| f64::from(long(at) as i32);
    let small = |at: usize| data.get(at..at + 2).map_or(0.0, |b| f64::from(i16::from_le_bytes([b[0], b[1]])));
    let real = |at: usize| f64::from(f32::from_bits(long(at)));
    if crate::wmf::is_wmf(data) {
        return crate::wmf::read(data, scale);
    }
    if long(0) != 1 || long(40) != 0x464d_4520 {
        return Err("This isn't an EMF picture".into());
    }
    let mm = int(80).max(1.0) / int(72).max(1.0);
    let mut sink = Sink::default();
    let mut s = State::new();
    let mut saved: Vec<State> = Vec::new();
    // Pens (true) and brushes with their colour. `None` paints nothing.
    let mut things: HashMap<u32, (bool, Option<([u8; 3], bool)>)> = HashMap::new();
    let mut path: Option<Vec<Vec<Curve>>> = None;
    let mut done: Vec<Vec<Curve>> = Vec::new();
    let mut at = 0;
    while at + 8 <= data.len() {
        let (kind, len) = (long(at), long(at + 4) as usize);
        if len < 8 || kind == 14 || sink.full {
            break;
        }
        let end = (at + len).min(data.len());
        let b = at + 8;
        // Points of a record, in whole or half numbers.
        let points = |from: usize, n: usize, half: bool| -> Vec<P2> {
            let step = if half { 4 } else { 8 };
            (0..n)
                .map(|i| from + i * step)
                .take_while(|p| p + step <= end)
                .map(|p| if half { pt(small(p), small(p + 2)) } else { pt(int(p), int(p + 4)) })
                .collect()
        };
        let mut shapes: Vec<Vec<Curve>> = Vec::new();
        let mut area = false;
        let bent = |p: &[P2]| p.windows(4).step_by(3).map(|w| Curve::Bezier { p: [w[0], w[1], w[2], w[3]] }).collect::<Vec<_>>();
        let sides = [int(b), int(b + 4), int(b + 8), int(b + 12)];
        match kind {
            2 | 85 => shapes.push(bent(&points(b + 20, long(b + 16) as usize, kind == 85))),
            3 | 86 => (shapes, area) = (vec![around(&points(b + 20, long(b + 16) as usize, kind == 86))], true),
            4 | 87 => shapes.push(joined(&points(b + 20, long(b + 16) as usize, kind == 87))),
            5 | 6 | 88 | 89 => {
                let mut p = vec![s.at];
                p.extend(points(b + 20, long(b + 16) as usize, kind > 80));
                s.at = p[p.len() - 1];
                shapes.push(if matches!(kind, 5 | 88) { bent(&p) } else { joined(&p) });
            }
            7 | 8 | 90 | 91 => {
                let n = (long(b + 16) as usize).min(len / 4);
                let mut from = b + 24 + n * 4;
                area = matches!(kind, 8 | 91);
                for i in 0..n {
                    let k = long(b + 24 + i * 4) as usize;
                    let p = points(from, k, kind > 80);
                    from += k * if kind > 80 { 4 } else { 8 };
                    shapes.push(if area { around(&p) } else { joined(&p) });
                }
            }
            9 => (s.window[2], s.window[3]) = (int(b), int(b + 4)),
            10 => (s.window[0], s.window[1]) = (int(b), int(b + 4)),
            11 => (s.port[2], s.port[3]) = (int(b), int(b + 4)),
            12 => (s.port[0], s.port[1]) = (int(b), int(b + 4)),
            17 => s.fixed = long(b) == 1,
            27 => s.at = pt(int(b), int(b + 4)),
            33 => saved.push(s.clone()),
            34 => {
                // A number below nothing counts back from the newest one.
                let back = (-(int(b) as i64)).clamp(1, saved.len().max(1) as i64);
                for _ in 0..back {
                    if let Some(old) = saved.pop() {
                        s = old;
                    }
                }
            }
            35 | 36 => {
                let m = Xf { a: real(b), b: real(b + 4), c: real(b + 8), d: real(b + 12), e: real(b + 16), f: real(b + 20) };
                let after = |first: &Xf, then: &Xf| {
                    let (o, x, y) = (then.apply(first.apply(pt(0.0, 0.0))), then.apply(first.apply(pt(1.0, 0.0))), then.apply(first.apply(pt(0.0, 1.0))));
                    Xf { a: x.x - o.x, b: x.y - o.y, c: y.x - o.x, d: y.y - o.y, e: o.x, f: o.y }
                };
                s.world = match (kind, long(b + 24)) {
                    (36, 1) => Xf::ID,
                    (36, 2) => after(&m, &s.world),
                    (36, 3) => after(&s.world, &m),
                    _ => m,
                };
            }
            37 => {
                let id = long(b);
                let thing = match id {
                    0x8000_0005 => Some((false, None)),
                    0x8000_0008 => Some((true, None)),
                    0x8000_0006 | 0x8000_0007 => Some((true, Some(([0; 3], false)))),
                    0x8000_0000..=0x8000_0004 => Some((false, Some(([255; 3], false)))),
                    _ => things.get(&id).copied(),
                };
                match thing {
                    Some((true, look)) => {
                        s.pen = look.is_some();
                        if let Some((color, dashed)) = look {
                            (s.look.color, s.look.dashed) = (Some(color), dashed);
                        }
                    }
                    Some((false, look)) => s.brush = look.is_some(),
                    None => {}
                }
            }
            38 | 95 => {
                let (style, color) = if kind == 38 { (long(b + 4), long(b + 16)) } else { (long(b + 20), long(b + 32)) };
                let look = (style & 15 != 5).then_some((color.to_le_bytes(), style & 15 != 0 && style & 15 != 6));
                things.insert(long(b), (true, look.map(|(c, d)| ([c[0], c[1], c[2]], d))));
            }
            39 => {
                let c = long(b + 8).to_le_bytes();
                things.insert(long(b), (false, (long(b + 4) != 1).then_some(([c[0], c[1], c[2]], false))));
            }
            40 => drop(things.remove(&long(b))),
            42 => (shapes, area) = (vec![round(&sides)], true),
            43 | 44 => {
                let [l, t, r, d] = sides;
                (shapes, area) = (vec![around(&[pt(l, t), pt(r, t), pt(r, d), pt(l, d)])], true);
            }
            45..=47 | 55 => {
                let mut v = arc(&sides, pt(int(b + 16), int(b + 20)), pt(int(b + 24), int(b + 28)), false);
                match (kind, v.first().map(Curve::start), v.last().map(Curve::end)) {
                    (46, Some(a), Some(z)) => v.push(Curve::line(z, a)),
                    (47, Some(a), Some(z)) => v.extend([Curve::line(z, middle(&sides)), Curve::line(middle(&sides), a)]),
                    (55, Some(a), Some(z)) => {
                        v.insert(0, Curve::line(s.at, a));
                        s.at = z;
                    }
                    _ => {}
                }
                (shapes, area) = (vec![v], matches!(kind, 46 | 47));
            }
            54 => {
                let to = pt(int(b), int(b + 4));
                shapes.push(vec![Curve::line(s.at, to)]);
                s.at = to;
            }
            59 => path = Some(vec![]),
            60 => done = path.take().unwrap_or_default(),
            61 => {
                if let Some(last) = path.as_mut().and_then(|p| p.last_mut()) {
                    // Lines that follow each other are one figure.
                    if let (Some(a), Some(z)) = (last.first().map(Curve::start), last.last().map(Curve::end)) {
                        if a.dist(z) > 1e-6 {
                            last.push(Curve::line(z, a));
                        }
                    }
                }
            }
            62..=64 => {
                let curves: Vec<Curve> = std::mem::take(&mut done).into_iter().flatten().collect();
                if kind > 62 && s.pen {
                    curves.iter().for_each(|c| sink.curve(&s.look, *c));
                } else if kind < 64 && s.brush {
                    sink.fill(&s.look, &curves);
                }
            }
            76 | 80 | 81 => sink.skip("picture"),
            83 | 84 | 96 | 97 => sink.skip("text"),
            _ => {}
        }
        let m = s.place();
        for shape in shapes.into_iter().filter(|x| !x.is_empty()) {
            let placed: Vec<Curve> = shape.iter().flat_map(|c| c.transform_any(&m)).collect();
            if let Some(p) = &mut path {
                match p.last_mut().filter(|l| l.last().zip(placed.first()).is_some_and(|(a, b)| a.end().dist(b.start()) < 1e-6)) {
                    Some(l) => l.extend(placed),
                    None => p.push(placed),
                }
            } else if s.pen {
                placed.iter().for_each(|c| sink.curve(&s.look, *c));
            } else if area && s.brush {
                sink.fill(&s.look, &placed);
            }
        }
        at = end;
    }
    let k = scale.unwrap_or(mm);
    sink.finish(&Xf { a: k, b: 0.0, c: 0.0, d: -k, e: 0.0, f: 0.0 })
}
