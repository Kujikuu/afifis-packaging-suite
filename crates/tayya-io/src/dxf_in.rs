//! DXF import: every text version from R9 on.

use crate::fit::circle_through;
use crate::guess::{from_aci, from_color, from_linetype, from_name, Look};
use crate::sink::Sink;
use crate::text::{self, CAPITAL, LINE_STEP};
use crate::Imported;
use std::collections::{BTreeSet, HashMap};
use std::f64::consts::TAU;
use tayya_geom::{pt, Curve, Xf, P2};
use tayya_model::style::{ANNOTATION, CUTTING, DIMENSIONS, PLOTTING};
use tayya_model::{Geom, StyleId};

/// Limits for files that are broken on purpose or by accident.
const MAX_DEPTH: usize = 32;
const MAX_BLOCKS: usize = 200_000;

type Pair<'a> = (i32, &'a str);

/// One entity, table row or block header: its kind and the pairs that belong to it.
struct Record<'a> {
    kind: &'a str,
    pairs: Vec<Pair<'a>>,
}

impl<'a> Record<'a> {
    fn text(&self, code: i32) -> Option<&'a str> {
        self.pairs.iter().find(|p| p.0 == code).map(|p| p.1)
    }
    fn num(&self, code: i32) -> Option<f64> {
        self.text(code)?.trim().parse().ok()
    }
    fn or(&self, code: i32, default: f64) -> f64 {
        self.num(code).unwrap_or(default)
    }
    fn int(&self, code: i32) -> i32 {
        self.or(code, 0.0) as i32
    }
    fn point(&self, code: i32) -> P2 {
        pt(self.or(code, 0.0), self.or(code + 10, 0.0))
    }
    fn has(&self, code: i32) -> bool {
        self.text(code).is_some()
    }
    /// Entities drawn from behind have their X turned round.
    fn flip(&self) -> Xf {
        if self.or(230, 1.0) < 0.0 {
            Xf::scale(-1.0, 1.0)
        } else {
            Xf::ID
        }
    }
    /// All points that start with `code`.
    fn points(&self, code: i32) -> Vec<P2> {
        let mut out: Vec<P2> = Vec::new();
        for (c, v) in &self.pairs {
            let v: f64 = v.trim().parse().unwrap_or(0.0);
            if *c == code {
                out.push(pt(v, 0.0));
            } else if *c == code + 10 {
                if let Some(p) = out.last_mut() {
                    p.y = v;
                }
            }
        }
        out
    }
    fn nums(&self, code: i32) -> Vec<f64> {
        self.pairs.iter().filter(|p| p.0 == code).filter_map(|p| p.1.trim().parse().ok()).collect()
    }
}

#[derive(Default)]
struct LayerInfo {
    color: i32,
    line_type: String,
    hidden: bool,
}

struct Block<'a> {
    base: P2,
    records: Vec<Record<'a>>,
}

struct Reader<'a> {
    layers: HashMap<String, LayerInfo>,
    blocks: HashMap<String, Block<'a>>,
    sink: Sink,
    hidden: BTreeSet<String>,
    /// Blocks drawn so far. A small file can ask for billions of them.
    drawn: usize,
}

pub fn read(data: &[u8], scale: Option<f64>) -> Result<Imported, String> {
    if data.starts_with(b"AutoCAD Binary DXF") {
        return Err("This is a binary DXF. Save it as a text (ASCII) DXF in the other program and import that.".into());
    }
    if data.starts_with(b"AC10") {
        return Err("This is a DWG file with a DXF name. Save it as DXF in the other program and import that.".into());
    }
    let text = decode(data);
    let pairs = pairs(&text)?;
    let mut header: HashMap<&str, &str> = HashMap::new();
    let mut r = Reader { layers: HashMap::new(), blocks: HashMap::new(), sink: Sink::default(), hidden: BTreeSet::new(), drawn: 0 };
    let mut entities = Vec::new();
    for (name, body) in sections(&pairs) {
        match name {
            "HEADER" => {
                let mut var = "";
                for (c, v) in body {
                    if *c == 9 {
                        var = v.trim()
                    } else {
                        header.entry(var).or_insert(v.trim());
                    }
                }
            }
            "TABLES" => r.read_layers(body),
            "BLOCKS" => r.read_blocks(body),
            "ENTITIES" => entities.extend(records(body)),
            _ => {}
        }
    }
    let k = scale.unwrap_or_else(|| unit(&header, &mut r.sink));
    r.draw(&entities, &Xf::ID, None, 0);
    if !r.hidden.is_empty() {
        let names: Vec<_> = r.hidden.iter().cloned().collect();
        r.sink.note(format!("Left out hidden layers: {}", names.join(", ")));
    }
    r.sink.finish(&Xf::scale(k, k))
}

/// Size of a drawing unit in mm.
fn unit(header: &HashMap<&str, &str>, sink: &mut Sink) -> f64 {
    let code: i32 = header.get("$INSUNITS").and_then(|v| v.parse().ok()).unwrap_or(0);
    match code {
        1 => 25.4,
        2 => 304.8,
        4 => 1.0,
        5 => 10.0,
        6 => 1000.0,
        8 => 25.4e-6,
        9 => 0.0254,
        10 => 914.4,
        13 => 0.001,
        14 => 100.0,
        0 => {
            sink.note("The file doesn't say its unit. Millimetres were assumed.");
            1.0
        }
        _ => {
            sink.note("The file uses an unusual unit. Millimetres were assumed.");
            1.0
        }
    }
}

/// New files are UTF-8. Older ones use the Windows letters of their country.
fn decode(data: &[u8]) -> String {
    let data = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data);
    if let Ok(s) = std::str::from_utf8(data) {
        return s.into();
    }
    let arabic = data[..data.len().min(4000)].windows(9).any(|w| w.eq_ignore_ascii_case(b"ANSI_1256"));
    data.iter().map(|b| if arabic { arabic_letter(*b) } else { *b as char }).collect()
}

/// Upper half of the Windows-1256 letter table.
fn arabic_letter(b: u8) -> char {
    const HIGH: &str = "€پ‚ƒ„…†‡ˆ‰ٹ‹Œچژڈگ‘’“”•–—ک™ڑ›œ\u{200c}\u{200d}ں\u{a0}،¢£¤¥¦§¨©ھ«¬\u{ad}®¯°±²³´µ¶·¸¹؛»¼½¾؟ہءآأؤإئابةتثجحخدذرزسشصض×طظعغـفقكàلâمنهوçèéêëىيîï\u{64b}\u{64c}\u{64d}\u{64e}ô\u{64f}\u{650}÷\u{651}ù\u{652}ûü\u{200e}\u{200f}ے";
    if b < 128 {
        b as char
    } else {
        HIGH.chars().nth(usize::from(b) - 128).unwrap_or('?')
    }
}

fn pairs(text: &str) -> Result<Vec<Pair<'_>>, String> {
    let mut out = Vec::new();
    let mut lines = text.split('\n').map(|l| l.trim_end_matches('\r'));
    let bad = "This isn't a readable DXF file";
    while let Some(code) = lines.next() {
        let code = code.trim();
        if code.is_empty() {
            continue;
        }
        let Some(value) = lines.next() else { break };
        let Ok(code) = code.parse::<i32>() else {
            // Something went wrong in the middle: keep what was good so far.
            if out.len() < 4 {
                return Err(bad.into());
            } else {
                break;
            }
        };
        if code != 999 {
            out.push((code, value));
        }
    }
    if out.iter().any(|p| p.0 == 0 && p.1.trim() == "SECTION") {
        Ok(out)
    } else {
        Err(bad.into())
    }
}

fn sections<'p, 'a>(pairs: &'p [Pair<'a>]) -> Vec<(&'a str, &'p [Pair<'a>])> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < pairs.len() {
        if pairs[i].0 == 0 && pairs[i].1.trim() == "SECTION" && pairs[i + 1].0 == 2 {
            let start = i + 2;
            let end = pairs[start..].iter().position(|p| p.0 == 0 && p.1.trim() == "ENDSEC").map_or(pairs.len(), |n| start + n);
            out.push((pairs[i + 1].1.trim(), &pairs[start..end]));
            i = end;
        }
        i += 1;
    }
    out
}

fn records<'a>(pairs: &[Pair<'a>]) -> Vec<Record<'a>> {
    let mut out: Vec<Record> = Vec::new();
    for (c, v) in pairs {
        if *c == 0 {
            out.push(Record { kind: v.trim(), pairs: vec![] });
        } else if let Some(r) = out.last_mut() {
            r.pairs.push((*c, v));
        }
    }
    out
}

impl<'a> Reader<'a> {
    fn read_layers(&mut self, body: &[Pair<'a>]) {
        for r in records(body).iter().filter(|r| r.kind == "LAYER") {
            let color = r.int(62);
            let info = LayerInfo { color: color.abs(), line_type: r.text(6).unwrap_or("").trim().into(), hidden: color < 0 || r.int(70) & 1 != 0 };
            self.layers.insert(r.text(2).unwrap_or("").trim().to_uppercase(), info);
        }
    }

    fn read_blocks(&mut self, body: &[Pair<'a>]) {
        let mut name = None;
        for r in records(body) {
            match r.kind {
                "BLOCK" => {
                    let n = r.text(2).unwrap_or("").trim().to_uppercase();
                    self.blocks.insert(n.clone(), Block { base: r.point(10), records: vec![] });
                    name = Some(n);
                }
                "ENDBLK" => name = None,
                _ => {
                    if let Some(b) = name.as_ref().and_then(|n| self.blocks.get_mut(n)) {
                        b.records.push(r);
                    }
                }
            }
        }
    }

    /// `parent` is the insert that the entities belong to; layer "0" takes its look from there.
    fn draw(&mut self, list: &[Record<'a>], m: &Xf, parent: Option<&Parent>, depth: usize) {
        let mut i = 0;
        while i < list.len() && !self.sink.full {
            let r = &list[i];
            i += 1;
            // Paper space only holds title blocks and views.
            if r.int(67) == 1 || self.is_hidden(r) {
                continue;
            }
            let who = self.look(r, parent);
            // Flat entities have their own plane, which can be seen from behind. Lines, points, splines
            // and ellipses are always given in world coordinates.
            let world = *m;
            let m = r.flip().then(world);
            match r.kind {
                "LINE" => self.add(&who, &world, Curve::line(r.point(10), r.point(11))),
                "CIRCLE" => self.add(&who, &m, Curve::circle(r.point(10), r.or(40, 0.0).abs())),
                "ARC" => {
                    let (a, b) = (r.or(50, 0.0).to_radians(), r.or(51, 0.0).to_radians());
                    let sweep = (b - a).rem_euclid(TAU);
                    let sweep = if sweep < 1e-9 { TAU } else { sweep };
                    self.add(&who, &m, Curve::Arc { c: r.point(10), r: r.or(40, 0.0).abs(), start: a, sweep });
                }
                "ELLIPSE" => ellipse(r).iter().for_each(|c| self.add(&who, &world, *c)),
                "LWPOLYLINE" => self.polyline(&who, &m, &light_vertices(r), r.int(70) & 1 != 0),
                "POLYLINE" => {
                    let start = i;
                    while i < list.len() && list[i].kind == "VERTEX" {
                        i += 1;
                    }
                    let vertices = &list[start..i];
                    if r.int(70) & (16 | 64) != 0 {
                        self.sink.skip("3D mesh");
                    } else {
                        // 16 marks the control points of a smoothed line, which aren't on it.
                        let v: Vec<_> = vertices.iter().filter(|v| v.int(70) & 16 == 0).map(|v| (v.point(10), v.or(42, 0.0))).collect();
                        self.polyline(&who, &m, &v, r.int(70) & 1 != 0);
                    }
                }
                "SPLINE" => self.spline(r, &who, &world),
                "POINT" => self.sink.styled(who.style().unwrap_or(PLOTTING), Geom::Point(world.apply(r.point(10)))),
                "TEXT" | "ATTRIB" => self.text(r, &who, &m),
                "MTEXT" => self.mtext(r, &who, &world),
                "INSERT" => self.insert(r, &m, parent, depth),
                "DIMENSION" => {
                    let name = r.text(2).unwrap_or("").trim().to_uppercase();
                    let inner = Parent { style: Some(DIMENSIONS), layer: r.text(8).unwrap_or("0").trim().to_uppercase() };
                    if !self.block(&name, &world, Some(&inner), depth) {
                        self.sink.skip("dimension without its picture");
                    }
                }
                "VERTEX" | "SEQEND" | "ATTDEF" | "VIEWPORT" => {}
                "SOLID" | "TRACE" | "HATCH" => self.sink.skip("solid fill"),
                "IMAGE" => self.sink.skip("linked picture"),
                other => self.sink.skip(&format!("{other} object")),
            }
        }
    }

    fn is_hidden(&mut self, r: &Record) -> bool {
        let name = r.text(8).unwrap_or("0").trim();
        let hidden = r.int(60) == 1 || self.layers.get(&name.to_uppercase()).is_some_and(|l| l.hidden);
        if hidden && r.int(60) != 1 {
            self.hidden.insert(name.to_string());
        }
        hidden
    }

    /// The layer name counts first, then the line type, then the colour.
    fn look(&self, r: &Record, parent: Option<&Parent>) -> Known {
        if let Some(Parent { style: Some(s), .. }) = parent {
            return Known(Some(*s));
        }
        let mut layer = r.text(8).unwrap_or("0").trim().to_uppercase();
        if layer == "0" {
            if let Some(p) = parent {
                layer = p.layer.clone();
            }
        }
        let name = unescape(&layer);
        let info = self.layers.get(&layer);
        let own_type = r.text(6).map(str::trim).filter(|t| !t.eq_ignore_ascii_case("BYLAYER") && !t.eq_ignore_ascii_case("BYBLOCK"));
        let line_type = own_type.or(info.map(|l| l.line_type.as_str())).unwrap_or("");
        let own_color = r.num(62).map(|c| c as i32).filter(|c| (1..256).contains(c));
        let true_color = r.num(420).map(|c| c as u32).map(|c| [(c >> 16) as u8, (c >> 8) as u8, c as u8]);
        let by_color = true_color.and_then(|c| from_color(c, false)).or_else(|| from_aci(own_color.or(info.map(|l| l.color))?));
        Known(from_name(&name).or_else(|| from_linetype(line_type)).or(by_color))
    }

    fn add(&mut self, who: &Known, m: &Xf, c: Curve) {
        for c in c.transform_any(m) {
            match who.0 {
                Some(s) => self.sink.styled(s, Geom::Curve(c)),
                None => self.sink.curve(&Look::default(), c),
            }
        }
    }

    fn polyline(&mut self, who: &Known, m: &Xf, v: &[(P2, f64)], closed: bool) {
        let n = v.len();
        for i in 0..if closed { n } else { n.saturating_sub(1) } {
            let ((a, bulge), (b, _)) = (v[i], v[(i + 1) % n]);
            if !a.near(b, 1e-12) {
                self.add(who, m, bulged(a, b, bulge));
            }
        }
    }

    fn insert(&mut self, r: &Record<'a>, m: &Xf, parent: Option<&Parent>, depth: usize) {
        let name = r.text(2).unwrap_or("").trim().to_uppercase();
        let mut layer = r.text(8).unwrap_or("0").trim().to_uppercase();
        if layer == "0" {
            if let Some(p) = parent {
                layer = p.layer.clone();
            }
        }
        let inner = Parent { style: parent.and_then(|p| p.style), layer };
        self.drawn += 1;
        let Some(base) = self.blocks.get(&name).map(|b| b.base) else {
            self.sink.skip("missing block");
            return;
        };
        let angle = r.or(50, 0.0).to_radians();
        let (columns, rows) = (r.or(70, 1.0).clamp(1.0, 1000.0) as usize, r.or(71, 1.0).clamp(1.0, 1000.0) as usize);
        for row in 0..rows {
            for column in 0..columns {
                let step = pt(column as f64 * r.or(44, 0.0), row as f64 * r.or(45, 0.0)).rotated(angle);
                let place = Xf::translate(-base)
                    .then(Xf::scale(nonzero(r.or(41, 1.0)), nonzero(r.or(42, 1.0))))
                    .then(Xf::rotate(angle))
                    .then(Xf::translate(r.point(10) + step))
                    .then(*m);
                self.block(&name, &place, Some(&inner), depth);
            }
        }
    }

    /// Draws a block. False when there is no such block.
    fn block(&mut self, name: &str, m: &Xf, parent: Option<&Parent>, depth: usize) -> bool {
        self.drawn += 1;
        if depth >= MAX_DEPTH || self.drawn > MAX_BLOCKS {
            self.sink.full = true;
            return true;
        }
        // Taken out while it is drawn, so a block can't contain itself without end.
        let Some(b) = self.blocks.remove(name) else { return false };
        self.draw(&b.records, m, parent, depth + 1);
        self.blocks.insert(name.into(), b);
        true
    }

    fn spline(&mut self, r: &Record, who: &Known, m: &Xf) {
        let degree = r.or(71, 3.0) as usize;
        let (ctrl, knots, weights) = (r.points(10), r.nums(40), r.nums(41));
        if ctrl.is_empty() {
            let fit = r.points(11);
            if fit.len() > 1 {
                self.sink.note("Some curves were stored only as points; the shape between the points is a close guess");
            }
            let closed = r.int(70) & 1 != 0;
            return smooth_through(&fit, closed).iter().for_each(|c| self.add(who, m, *c));
        }
        match nurbs(degree, &ctrl, &knots, &weights) {
            Some(v) => v.iter().for_each(|c| self.add(who, m, *c)),
            None => self.sink.skip("broken spline"),
        }
    }

    fn text(&mut self, r: &Record, who: &Known, m: &Xf) {
        let s = plain_text(r.text(1).unwrap_or(""));
        let height = r.or(40, 2.5).abs() / CAPITAL;
        let angle = r.or(50, 0.0).to_radians();
        let (across, up) = (r.int(72), r.int(73));
        let mut at = r.point(10);
        if (across != 0 || up != 0) && r.has(11) && across != 3 && across != 5 {
            let w = text::width(&s, height) * r.or(41, 1.0);
            let dx = match across {
                1 | 4 => -w / 2.0,
                2 => -w,
                _ => 0.0,
            };
            let dy = match (across, up) {
                (4, _) | (_, 2) => -height * CAPITAL / 2.0,
                (_, 3) => -height * CAPITAL,
                (_, 1) => height * 0.2,
                _ => 0.0,
            };
            at = r.point(11) + pt(dx, dy).rotated(angle);
        }
        self.add_text(who, m, at, height, angle, s);
    }

    fn mtext(&mut self, r: &Record, who: &Known, m: &Xf) {
        let raw: String = r.pairs.iter().filter(|p| p.0 == 3).chain(r.pairs.iter().filter(|p| p.0 == 1)).map(|p| p.1).collect();
        let lines = mtext_lines(&raw);
        let height = r.or(40, 2.5).abs() / CAPITAL;
        let angle = if r.has(11) { r.point(11).angle() } else { r.or(50, 0.0).to_radians() };
        let place = (r.or(71, 1.0) as i32 - 1).clamp(0, 8);
        let block = height * (CAPITAL + LINE_STEP * (lines.len() as f64 - 1.0));
        let top = match place / 3 {
            0 => 0.0,
            1 => block / 2.0,
            _ => block,
        };
        for (i, s) in lines.into_iter().enumerate() {
            let w = text::width(&s, height);
            let x = match place % 3 {
                0 => 0.0,
                1 => -w / 2.0,
                _ => -w,
            };
            let y = top - height * (CAPITAL + LINE_STEP * i as f64);
            self.add_text(who, m, r.point(10) + pt(x, y).rotated(angle), height, angle, s);
        }
    }

    fn add_text(&mut self, who: &Known, m: &Xf, at: P2, height: f64, angle: f64, text: String) {
        let dir = m.apply_vec(P2::polar(1.0, angle));
        let style = who.style().unwrap_or(ANNOTATION);
        // Text on a cutting layer is a remark, not something to cut.
        let style = if style == CUTTING { ANNOTATION } else { style };
        self.sink.styled(style, Geom::Text { at: m.apply(at), height: height * m.scale_factor(), angle: dir.angle(), text });
    }
}

/// The block insert or dimension that entities are drawn for.
struct Parent {
    style: Option<StyleId>,
    layer: String,
}

/// The style of an entity, when the file gives it away.
struct Known(Option<StyleId>);

impl Known {
    fn style(&self) -> Option<StyleId> {
        self.0
    }
}

fn nonzero(v: f64) -> f64 {
    if v.abs() < 1e-12 {
        1.0
    } else {
        v
    }
}

/// A polyline side. `bulge` is the tangent of a quarter of the arc's angle.
fn bulged(a: P2, b: P2, bulge: f64) -> Curve {
    if bulge.abs() < 1e-9 {
        return Curve::line(a, b);
    }
    let v = b - a;
    let sweep = 4.0 * bulge.atan();
    let r = v.len() / (2.0 * (sweep / 2.0).sin().abs());
    let c = a + v * 0.5 + v.left() * ((1.0 - bulge * bulge) / (4.0 * bulge));
    Curve::Arc { c, r, start: (a - c).angle(), sweep }
}

fn light_vertices(r: &Record) -> Vec<(P2, f64)> {
    let mut out: Vec<(P2, f64)> = Vec::new();
    for (c, v) in &r.pairs {
        let v: f64 = v.trim().parse().unwrap_or(0.0);
        match c {
            10 => out.push((pt(v, 0.0), 0.0)),
            20 => {
                if let Some(p) = out.last_mut() {
                    p.0.y = v
                }
            }
            42 => {
                if let Some(p) = out.last_mut() {
                    p.1 = v
                }
            }
            _ => {}
        }
    }
    out
}

fn ellipse(r: &Record) -> Vec<Curve> {
    let (c, major, ratio) = (r.point(10), r.point(11), r.or(40, 1.0));
    let (a, b) = (r.or(41, 0.0), r.or(42, TAU));
    let sweep = (b - a).rem_euclid(TAU);
    let sweep = if sweep < 1e-9 { TAU } else { sweep };
    let minor = major.left() * (ratio * if r.or(230, 1.0) < 0.0 { -1.0 } else { 1.0 });
    let m = Xf { a: major.x, b: major.y, c: minor.x, d: minor.y, e: c.x, f: c.y };
    if m.det().abs() < 1e-18 {
        return vec![];
    }
    Curve::Arc { c: pt(0.0, 0.0), r: 1.0, start: a, sweep }.transform_any(&m)
}

/// Turns a spline of any degree into cubic Bezier curves.
fn nurbs(p: usize, ctrl: &[P2], knots: &[f64], weights: &[f64]) -> Option<Vec<Curve>> {
    let n = ctrl.len();
    if p == 0 || p > 25 || n <= p || knots.len() != n + p + 1 || knots.windows(2).any(|w| w[1] < w[0]) {
        return None;
    }
    let even = weights.len() != n || weights.iter().all(|w| (w - weights[0]).abs() < 1e-9);
    // With weights, points live in three dimensions: x*w, y*w and w.
    let h: Vec<[f64; 3]> = (0..n)
        .map(|i| {
            let w = if even { 1.0 } else { weights[i] };
            [ctrl[i].x * w, ctrl[i].y * w, w]
        })
        .collect();
    let mut out = Vec::new();
    for k in p..n {
        let (u0, u1) = (knots[k], knots[k + 1]);
        if u1 - u0 <= 1e-12 * (1.0 + u1.abs()) {
            continue;
        }
        // The i-th Bezier point takes i parameters from the end of the span and the rest from its start.
        let b: Vec<[f64; 3]> = (0..=p).map(|i| blossom(p, k, &h, knots, |j| if j < i { u1 } else { u0 })).collect();
        let q: Vec<P2> = b.iter().map(|v| pt(v[0] / v[2], v[1] / v[2])).collect();
        match (even, p) {
            (true, 1) => out.push(Curve::line(q[0], q[1])),
            (true, 2) => out.push(text::quad(q[0], q[1], q[2])),
            (true, 3) => out.push(Curve::Bezier { p: [q[0], q[1], q[2], q[3]] }),
            _ => out.extend(rational(&b)),
        }
    }
    Some(out)
}

/// Knot insertion in one go: the value of the spline's blossom on span `k`.
fn blossom(p: usize, k: usize, ctrl: &[[f64; 3]], knots: &[f64], arg: impl Fn(usize) -> f64) -> [f64; 3] {
    let mut d: Vec<[f64; 3]> = (0..=p).map(|j| ctrl[k - p + j]).collect();
    for level in 1..=p {
        let u = arg(level - 1);
        for j in (level..=p).rev() {
            let (lo, hi) = (knots[k - p + j], knots[k + 1 + j - level]);
            let a = if hi - lo > 0.0 { (u - lo) / (hi - lo) } else { 0.0 };
            d[j] = std::array::from_fn(|c| d[j - 1][c] * (1.0 - a) + d[j][c] * a);
        }
    }
    d[p]
}

/// One weighted Bezier piece of any degree: an arc when it is one, or short cubic pieces.
fn rational(b: &[[f64; 3]]) -> Vec<Curve> {
    let at = |t: f64| {
        let mut d = b.to_vec();
        for level in 1..d.len() {
            for j in 0..d.len() - level {
                d[j] = std::array::from_fn(|c| d[j][c] * (1.0 - t) + d[j + 1][c] * t);
            }
        }
        pt(d[0][0] / d[0][2], d[0][1] / d[0][2])
    };
    let (s, m, e) = (at(0.0), at(0.5), at(1.0));
    if let Some((c, r)) = circle_through(s, m, e) {
        if (1..16).all(|i| (at(f64::from(i) / 16.0).dist(c) - r).abs() < 1e-6 * r.max(1.0)) {
            return tayya_geom::arc_from_three_points(s, m, e).into_iter().collect();
        }
    }
    const N: usize = 8;
    let slope = |t: f64| {
        let (lo, hi) = ((t - 1e-5).max(0.0), (t + 1e-5).min(1.0));
        (at(hi) - at(lo)) / (hi - lo)
    };
    (0..N)
        .map(|i| {
            let (t0, t1) = (i as f64 / N as f64, (i + 1) as f64 / N as f64);
            let third = 1.0 / (3.0 * N as f64);
            let (p, q) = (at(t0), at(t1));
            Curve::Bezier { p: [p, p + slope(t0) * third, q - slope(t1) * third, q] }
        })
        .collect()
}

/// A smooth curve through points, for splines saved without their control points.
fn smooth_through(p: &[P2], closed: bool) -> Vec<Curve> {
    let n = p.len();
    if n < 2 {
        return vec![];
    }
    let get = |i: isize| if closed { p[i.rem_euclid(n as isize) as usize] } else { p[i.clamp(0, n as isize - 1) as usize] };
    let count = if closed { n } else { n - 1 } as isize;
    (0..count)
        .map(|i| {
            let (a, b, c, d) = (get(i - 1), get(i), get(i + 1), get(i + 2));
            Curve::Bezier { p: [b, b + (c - a) / 6.0, c - (d - b) / 6.0, c] }
        })
        .collect()
}

/// `\U+0639` back to a letter.
fn unescape(s: &str) -> String {
    let mut units: Vec<u16> = Vec::new();
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let code = rest.strip_prefix("\\U+").or(rest.strip_prefix("\\u+")).and_then(|r| r.get(..4)).and_then(|h| u16::from_str_radix(h, 16).ok());
        if let Some(u) = code {
            units.push(u);
            rest = &rest[7..];
        } else {
            units.extend(c.encode_utf16(&mut [0; 2]).iter());
            rest = &rest[c.len_utf8()..];
        }
    }
    String::from_utf16_lossy(&units)
}

/// Text of a TEXT entity: `%%d` is a degree sign, and so on.
fn plain_text(s: &str) -> String {
    let mut s = unescape(s);
    for (code, sign) in
        [("%%d", "°"), ("%%D", "°"), ("%%c", "Ø"), ("%%C", "Ø"), ("%%p", "±"), ("%%P", "±"), ("%%u", ""), ("%%U", ""), ("%%o", ""), ("%%O", ""), ("%%%", "%")]
    {
        s = s.replace(code, sign);
    }
    s
}

/// Lines of an MTEXT without its formatting codes.
fn mtext_lines(s: &str) -> Vec<String> {
    let s = plain_text(s);
    let mut lines = vec![String::new()];
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        let line = lines.len() - 1;
        match c {
            '{' | '}' => {}
            '^' => match it.next() {
                Some('J') => lines.push(String::new()),
                Some('I') => lines[line].push(' '),
                _ => {}
            },
            '\\' => match it.next() {
                Some('P' | 'X' | 'N') => lines.push(String::new()),
                Some('~') => lines[line].push(' '),
                Some(c @ ('\\' | '{' | '}')) => lines[line].push(c),
                Some('S') => {
                    // A fraction: "1^2;" or "1/2;".
                    for c in it.by_ref().take_while(|c| *c != ';') {
                        lines[line].push(if c == '^' || c == '#' { '/' } else { c });
                    }
                }
                Some('A' | 'C' | 'c' | 'F' | 'f' | 'H' | 'Q' | 'T' | 'W' | 'p') => while it.next().is_some_and(|c| c != ';') {},
                _ => {}
            },
            c => lines[line].push(c),
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weighted_quarter_circle_is_an_arc() {
        let w = std::f64::consts::FRAC_1_SQRT_2;
        let v = nurbs(2, &[pt(10.0, 0.0), pt(10.0, 10.0), pt(0.0, 10.0)], &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0], &[1.0, w, 1.0]).unwrap();
        assert!(matches!(v[..], [Curve::Arc { r, .. }] if (r - 10.0).abs() < 1e-6));
    }

    #[test]
    fn uneven_knots_give_joined_smooth_pieces() {
        let c = [pt(0.0, 0.0), pt(10.0, 20.0), pt(30.0, 20.0), pt(40.0, 0.0), pt(60.0, -10.0)];
        let v = nurbs(3, &c, &[0.0, 0.0, 0.0, 0.0, 0.3, 1.0, 1.0, 1.0, 1.0], &[]).unwrap();
        assert_eq!(v.len(), 2);
        assert!(v[0].start().near(c[0], 1e-9) && v[1].end().near(c[4], 1e-9) && v[0].end().near(v[1].start(), 1e-9));
        assert!(v[0].tangent(1.0).near(v[1].tangent(0.0), 1e-6));
        // Knots without repeats at the ends, as closed splines have.
        assert_eq!(nurbs(3, &c, &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0], &[]).unwrap().len(), 2);
        assert!(nurbs(3, &c, &[0.0, 1.0], &[]).is_none());
    }

    #[test]
    fn a_weighted_cubic_stays_on_its_curve() {
        let c = [pt(0.0, 0.0), pt(0.0, 30.0), pt(40.0, 30.0), pt(40.0, 0.0)];
        let v = nurbs(3, &c, &[0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], &[1.0, 3.0, 0.5, 1.0]).unwrap();
        // The point at 0.25 worked out by hand from the definition.
        let (t, w) = (0.25f64, [1.0, 3.0, 0.5, 1.0]);
        let b = [(1.0 - t).powi(3), 3.0 * t * (1.0 - t).powi(2), 3.0 * t * t * (1.0 - t), t.powi(3)];
        let sum: f64 = (0..4).map(|i| b[i] * w[i]).sum();
        let p = (0..4).fold(pt(0.0, 0.0), |p, i| p + c[i] * (b[i] * w[i] / sum));
        assert!(v.iter().map(|c| c.nearest(p).1).fold(1.0, f64::min) < 1e-4);
    }

    #[test]
    fn formatting_codes_go_away() {
        assert_eq!(mtext_lines("{\\fArial|b0;Hello} \\H2.5x;World\\P2nd%%d line"), ["Hello World", "2nd° line"]);
        assert_eq!(unescape("\\U+0639\\U+0644\\U+0628\\U+0629"), "علبة");
        assert_eq!((arabic_letter(0xDA), arabic_letter(0xC7), arabic_letter(0xED)), ('ع', 'ا', 'ي'));
    }
}
