//! CF2 (Common File Format, version 2), the usual file for die makers.
//!
//! Lines are `L,pointage,type,aux,x1,y1,x2,y2,bridges,width` and arcs are
//! `A,pointage,type,aux,x1,y1,x2,y2,xc,yc,direction,bridges,width`. A text is
//! `T,pointage,type,aux,x,y,angle,height,width` with its words on the next line.
//! `C,name,x,y,angle,sx,sy` puts a sub drawing in place.

use crate::fit;
use crate::flat::{as_curves, bounds, Group, Item};
use crate::sink::{count, Sink};
use crate::text::CAPITAL;
use crate::{Imported, Options};
use std::collections::HashMap;
use std::fmt::Write;
use tayya_geom::{pt, Curve, Xf, P2};
use tayya_model::style::*;
use tayya_model::{Geom, Process, StyleId};

const CUT: u32 = 1;
const CREASE: u32 = 2;
const PERF: u32 = 3;
const PARTIAL_CUT: u32 = 4;
const CUT_AND_CREASE: u32 = 42;
/// Shown on the drawing, never made.
const DRAW_ONLY: u32 = 43;
const DIMENSION: u32 = 46;

fn line_type(g: &Group) -> u32 {
    if g.is_artwork {
        return DRAW_ONLY;
    }
    match g.process {
        Process::Cut => CUT,
        Process::Crease => CREASE,
        Process::Perforate => PERF,
        Process::HalfCut => PARTIAL_CUT,
        Process::CutCrease => CUT_AND_CREASE,
        Process::Auxiliary if g.style == DIMENSIONS => DIMENSION,
        _ => DRAW_ONLY,
    }
}

fn style_of(line_type: u32) -> Option<StyleId> {
    Some(match line_type {
        CUT | 99 => CUTTING,
        CREASE => CREASING,
        PERF | 41 => PERFORATING,
        PARTIAL_CUT => HALF_CUTTING,
        40 => COUNTERPLATE,
        CUT_AND_CREASE => CUT_CREASE,
        DRAW_ONLY | 44 => PLOTTING,
        45 => ANNOTATION,
        DIMENSION => DIMENSIONS,
        _ => return None,
    })
}

pub fn write(groups: &[Group], o: &Options) -> Vec<u8> {
    let k = if o.inches { 1.0 / 25.4 } else { 1.0 };
    let b = bounds(groups, false);
    let xy = |p: P2| format!("{:.6},{:.6}", p.x * k, p.y * k);
    let name: String = o.title.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).take(40).collect();
    let name = if name.is_empty() { "DRAWING".to_string() } else { name };
    let mut s = format!(
        "$BOF\r\nV2\r\nORDER\r\nEND\r\nMAIN,{name}\r\n{}\r\nLL,{}\r\nUR,{}\r\nSCALE,1.0,1.0\r\n",
        if o.inches { "UI" } else { "UM" },
        xy(b.min),
        xy(b.max)
    );
    for g in groups {
        let kind = format!("{},{},0", (g.rule_pt.round() as i64).max(1), line_type(g));
        for i in &g.items {
            if let Item::Text { at, height, angle, text, centered } = i {
                for (row, line) in text.lines().enumerate() {
                    let dir = P2::polar(1.0, *angle);
                    let back = if *centered { crate::text::width(line, *height) / 2.0 } else { 0.0 };
                    let at = *at - dir * back - dir.left() * (row as f64 * height * crate::text::LINE_STEP);
                    let h = height * CAPITAL * k;
                    let _ = write!(s, "T,{kind},{},{:.4},{h:.6},{:.6}\r\n{line}\r\n", xy(at), angle.to_degrees(), h * 0.7);
                }
                continue;
            }
            for c in as_curves(std::slice::from_ref(i)).iter().flat_map(fit::arcs) {
                // Some programs read an arc that ends where it starts as nothing, so circles are two halves.
                let parts = if c.is_closed() { vec![c.sub(0.0, 0.5), c.sub(0.5, 1.0)] } else { vec![c] };
                for c in parts {
                    let ends = format!("{},{}", xy(c.start()), xy(c.end()));
                    let _ = match c {
                        Curve::Arc { c, sweep, .. } => write!(s, "A,{kind},{ends},{},{},0,0.0\r\n", xy(c), if sweep > 0.0 { 1 } else { -1 }),
                        _ => write!(s, "L,{kind},{ends},0,0.0\r\n"),
                    };
                }
            }
        }
    }
    s.push_str("END\r\n$EOF\r\n");
    s.into_bytes()
}

/// One drawing in the file: the main one or a sub drawing.
#[derive(Default)]
struct Part {
    lines: Vec<String>,
    inches: Option<bool>,
}

pub fn read(data: &[u8], scale: Option<f64>) -> Result<Imported, String> {
    let text = match std::str::from_utf8(data) {
        Ok(t) => t.to_string(),
        Err(_) => data.iter().map(|b| *b as char).collect(),
    };
    if !text.lines().take(20).any(|l| l.trim().eq_ignore_ascii_case("$BOF")) {
        return Err("This isn't a readable CF2 file: it doesn't begin with $BOF".into());
    }
    let (main, subs) = split(&text);
    let mut r = Reader { subs, sink: Sink::default(), bridged: 0, odd_types: vec![], calls: 0 };
    let mains: Vec<Part> = if main.is_empty() { r.subs.drain().map(|s| s.1).collect() } else { main };
    if mains.is_empty() {
        return Err("This CF2 file has no drawing in it".into());
    }
    let inches = mains.iter().chain(r.subs.values()).find_map(|p| p.inches);
    if inches.is_none() && scale.is_none() {
        r.sink.note("The file doesn't say its unit. Millimetres were assumed.");
    }
    let k = scale.unwrap_or(if inches == Some(true) { 25.4 } else { 1.0 });
    for p in &mains {
        r.draw(p, &Xf::ID, 0);
    }
    if r.bridged > 0 {
        let text = format!("{} had bridges marked; the lines were imported without them", count(r.bridged, "line"));
        r.sink.note(text);
    }
    if !r.odd_types.is_empty() {
        r.odd_types.sort_unstable();
        let list: Vec<String> = r.odd_types.iter().map(u32::to_string).collect();
        r.sink.note(format!("Unknown line types became Plotting: {}", list.join(", ")));
    }
    r.sink.finish(&Xf::scale(k, k))
}

fn split(text: &str) -> (Vec<Part>, HashMap<String, Part>) {
    let (mut main, mut subs) = (Vec::new(), HashMap::new());
    let mut now: Option<(String, bool, Part)> = None;
    for line in text.lines().map(str::trim) {
        let upper = line.to_ascii_uppercase();
        let (word, rest) = upper.split_once(',').unwrap_or((&upper, ""));
        let open = now.is_some();
        match word.trim() {
            "MAIN" | "SUB" if !open => now = Some((rest.trim().to_string(), word.trim() == "MAIN", Part::default())),
            "END" | "$EOF" => {
                if let Some((name, is_main, part)) = now.take() {
                    if is_main {
                        main.push(part)
                    } else {
                        subs.insert(name, part);
                    }
                }
            }
            "UM" | "UI" => {
                if let Some(n) = &mut now {
                    n.2.inches = Some(word.trim() == "UI")
                }
            }
            _ => {
                if let Some(n) = &mut now {
                    n.2.lines.push(line.to_string())
                }
            }
        }
    }
    // A file that was cut off still has something to show.
    if let Some((name, is_main, part)) = now {
        if is_main {
            main.push(part)
        } else {
            subs.insert(name, part);
        }
    }
    (main, subs)
}

struct Reader {
    subs: HashMap<String, Part>,
    sink: Sink,
    bridged: usize,
    odd_types: Vec<u32>,
    calls: usize,
}

impl Reader {
    fn draw(&mut self, p: &Part, m: &Xf, depth: usize) {
        self.calls += 1;
        if self.calls > 200_000 {
            self.sink.full = true;
        }
        let mut lines = p.lines.iter();
        while let Some(line) = lines.next() {
            if self.sink.full {
                return;
            }
            let f: Vec<&str> = line.split(',').map(str::trim).collect();
            let v: Vec<f64> = f.iter().map(|s| s.parse().unwrap_or(0.0)).collect();
            let at = |i: usize| pt(v[i], v[i + 1]);
            match (f[0].to_ascii_uppercase().as_str(), f.len()) {
                ("L", 8..) => {
                    self.bridges(&v, 8);
                    self.curve(v[2], m, Curve::line(at(4), at(6)));
                }
                ("A", 11..) => {
                    self.bridges(&v, 11);
                    self.curve(v[2], m, arc(at(4), at(6), at(8), v[10] >= 0.0));
                }
                ("T", 8..) => {
                    // The words follow on the next line. A few programs put them at the end of this one.
                    let own = f.last().filter(|s| f.len() > 9 && s.parse::<f64>().is_err()).map(|s| s.to_string());
                    let text = own.or_else(|| lines.next().cloned()).unwrap_or_default();
                    let style = self.style(v[2]).filter(|s| *s == DIMENSIONS).unwrap_or(ANNOTATION);
                    let dir = m.apply_vec(P2::polar(1.0, v[6].to_radians()));
                    let height = v[7].abs() / CAPITAL * m.scale_factor();
                    self.sink.styled(style, Geom::Text { at: m.apply(at(4)), height, angle: dir.angle(), text });
                }
                ("C", 4..) => {
                    let get = |i: usize, d: f64| f.get(i).and_then(|s| s.parse::<f64>().ok()).unwrap_or(d);
                    let place = Xf::scale(get(5, 1.0), get(6, 1.0)).then(Xf::rotate(get(4, 0.0).to_radians())).then(Xf::translate(at(2))).then(*m);
                    let name = f[1].to_ascii_uppercase();
                    match self.subs.remove(&name) {
                        Some(_) if depth > 32 => self.sink.full = true,
                        Some(sub) => {
                            self.draw(&sub, &place, depth + 1);
                            self.subs.insert(name, sub);
                        }
                        None => self.sink.skip("missing sub drawing"),
                    }
                }
                ("L" | "A" | "T" | "C", _) => self.sink.skip("broken record"),
                _ => {}
            }
        }
    }

    fn style(&mut self, line_type: f64) -> Option<StyleId> {
        let t = line_type.max(0.0) as u32;
        let s = style_of(t);
        if s.is_none() && !self.odd_types.contains(&t) && self.odd_types.len() < 50 {
            self.odd_types.push(t);
        }
        s
    }
    fn curve(&mut self, line_type: f64, m: &Xf, c: Curve) {
        let style = self.style(line_type).unwrap_or(PLOTTING);
        for c in c.transform_any(m) {
            self.sink.styled(style, Geom::Curve(c));
        }
    }
    fn bridges(&mut self, v: &[f64], i: usize) {
        if v.get(i).is_some_and(|n| *n > 0.0) {
            self.bridged += 1;
        }
    }
}

/// The centre in the file is rounded, so both ends are kept exact and the arc is laid between them.
fn arc(a: P2, b: P2, c: P2, ccw: bool) -> Curve {
    if a.near(b, 1e-6) {
        return if ccw { Curve::circle(c, a.dist(c)) } else { Curve::circle(c, a.dist(c)).reversed() };
    }
    let rough = Curve::arc_center(c, a, b, ccw);
    if a.dist(c) < 1e-9 {
        return Curve::line(a, b);
    }
    // For half circles the way it turns can't be seen from three points alone, but the middle tells.
    tayya_geom::arc_from_three_points(a, rough.mid(), b).unwrap_or(rough)
}
