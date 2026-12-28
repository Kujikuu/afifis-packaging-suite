//! SVG import: shapes, paths, text and embedded pictures, with their transforms and styles.

use crate::guess::Look;
use crate::sink::Sink;
use crate::text::{self, FONT_SIZE};
use crate::xml::{self, Node};
use crate::Imported;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;
use tayya_geom::{pt, Curve, Xf, P2};
use tayya_model::style::{ANNOTATION, CUTTING, PLOTTING};
use tayya_model::{Geom, Picture};

/// Inches are 96 pixels on the web, but Illustrator writes its own points without saying so.
const WEB_DPI: f64 = 96.0;
const ILLUSTRATOR_DPI: f64 = 72.0;
/// `use` can repeat a drawing; more shapes than this are surely a mistake.
const MAX_NODES: usize = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Paint {
    None,
    Color([u8; 3]),
    /// A gradient or a pattern.
    Other,
}

/// What a group passes on to everything inside it.
#[derive(Clone, Debug)]
struct State {
    m: Xf,
    /// Names of the groups around, inner ones first.
    names: Vec<String>,
    stroke: Paint,
    fill: Paint,
    dashed: bool,
    visible: bool,
    font_size: f64,
    anchor: String,
}

struct Reader<'a> {
    ids: HashMap<&'a str, &'a Node>,
    rules: Vec<(String, Vec<(String, String)>)>,
    sink: Sink,
    seen: usize,
}

pub fn read(data: &[u8], scale: Option<f64>) -> Result<Imported, String> {
    if data.starts_with(&[0x1F, 0x8B]) {
        return Err("This is a compressed SVG (SVGZ). Save it as a plain SVG and import that.".into());
    }
    let src = String::from_utf8_lossy(data);
    let root = xml::parse(src.trim_start_matches('\u{feff}'))?;
    let svg = root.children.iter().find(|n| n.name == "svg").ok_or("This isn't an SVG file")?;
    let mut r = Reader { ids: HashMap::new(), rules: Vec::new(), sink: Sink::default(), seen: 0 };
    r.collect(svg);
    let m = page(svg, src.contains("Adobe Illustrator"), scale, &mut r.sink);
    let start =
        State { m, names: vec![], stroke: Paint::None, fill: Paint::Color([0; 3]), dashed: false, visible: true, font_size: 16.0, anchor: String::new() };
    let state = r.state(svg, &start);
    for c in &svg.children {
        r.node(c, &state, 0);
    }
    r.sink.finish(&Xf::ID)
}

/// Takes drawing units to mm and turns Y the right way up.
fn page(svg: &Node, illustrator: bool, scale: Option<f64>, sink: &mut Sink) -> Xf {
    let view: Vec<f64> = svg.attr("viewBox").map(numbers).filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0).unwrap_or_default();
    let (w, h) = (svg.attr("width").and_then(length), svg.attr("height").and_then(length));
    // Illustrator's web export has a named layer and no size at all.
    let illustrator = illustrator || (svg.attrs.iter().any(|a| a.0 == "data-name") && w.is_none());
    let px = 25.4 / if illustrator { ILLUSTRATOR_DPI } else { WEB_DPI };
    let real_unit = |(v, mm): (f64, Option<f64>)| v * mm.unwrap_or(px);
    let k = scale.unwrap_or_else(|| {
        let has_unit = w.or(h).is_some_and(|l| l.1.is_some());
        if !has_unit {
            sink.note(format!("The file doesn't say its real size. {} units to the inch were assumed.", if illustrator { "72" } else { "96" }));
        }
        match (w, h, &view[..]) {
            (Some(w), Some(h), [_, _, vw, vh]) => (real_unit(w) / vw).min(real_unit(h) / vh),
            (Some(w), None, [_, _, vw, _]) => real_unit(w) / vw,
            (None, Some(h), [_, _, _, vh]) => real_unit(h) / vh,
            _ => px,
        }
    });
    let k = if k > 0.0 && k.is_finite() { k } else { px };
    let (left, bottom) = match view[..] {
        [x, y, _, vh] => (x, y + vh),
        _ => (0.0, h.map_or(0.0, |h| real_unit(h) / k)),
    };
    Xf { a: k, b: 0.0, c: 0.0, d: -k, e: -left * k, f: bottom * k }
}

/// A length and the size of its unit in mm. No unit gives `None`; percentages say nothing.
fn length(s: &str) -> Option<(f64, Option<f64>)> {
    let s = s.trim();
    let end = s.find(|c: char| c.is_ascii_alphabetic() && !matches!(c, 'e' | 'E') || c == '%').unwrap_or(s.len());
    let v: f64 = s[..end].trim().parse().ok()?;
    let unit = match s[end..].trim() {
        "mm" => 1.0,
        "cm" => 10.0,
        "in" => 25.4,
        "pt" => 25.4 / 72.0,
        "pc" => 25.4 / 6.0,
        "m" => return Some((v, Some(1000.0))),
        "%" => return None,
        _ => return Some((v, None)),
    };
    Some((v, Some(unit)))
}

/// A plain number for coordinates and sizes inside the drawing.
fn coord(n: &Node, name: &str) -> f64 {
    n.attr(name).and_then(length).map_or(0.0, |(v, unit)| v * unit.map_or(1.0, |mm| mm * WEB_DPI / 25.4))
}

impl<'a> Reader<'a> {
    fn collect(&mut self, n: &'a Node) {
        if let Some(id) = n.attr("id") {
            self.ids.entry(id).or_insert(n);
        }
        if n.name == "style" {
            self.rules.extend(css(&n.all_text()));
        }
        n.children.iter().for_each(|c| self.collect(c));
    }

    /// Everything the element says about its look: attributes, then style sheets, then its own style.
    fn props(&self, n: &Node) -> HashMap<String, String> {
        let mut out: HashMap<String, String> = n.attrs.iter().cloned().collect();
        let classes: Vec<&str> = n.attr("class").unwrap_or("").split_whitespace().collect();
        for (selector, body) in &self.rules {
            let hit = match selector.split_at_checked(1) {
                Some((".", class)) => classes.contains(&class),
                Some(("#", id)) => n.attr("id") == Some(id),
                _ => *selector == n.name || selector == "*",
            };
            if hit {
                out.extend(body.iter().cloned());
            }
        }
        out.extend(declarations(n.attr("style").unwrap_or("")));
        out
    }

    fn state(&self, n: &Node, up: &State) -> State {
        let p = self.props(n);
        let mut s = up.clone();
        if let Some(t) = p.get("transform").filter(|_| n.name != "svg") {
            s.m = transform(t).then(up.m);
        }
        let paint = |key: &str, old: Paint| match p.get(key).map(|v| v.trim()) {
            None | Some("inherit") => old,
            Some(v) => color(v),
        };
        s.stroke = paint("stroke", up.stroke);
        s.fill = paint("fill", up.fill);
        if let Some(d) = p.get("stroke-dasharray").filter(|d| *d != "inherit") {
            s.dashed = numbers(d).iter().any(|v| *v > 0.0);
        }
        if p.get("display").is_some_and(|v| v == "none") || p.get("visibility").is_some_and(|v| v != "visible" && v != "inherit") {
            s.visible = false;
        }
        if let Some((v, unit)) = p.get("font-size").and_then(|v| length(v)) {
            s.font_size = v * unit.map_or(1.0, |mm| mm * WEB_DPI / 25.4);
        }
        if let Some(a) = p.get("text-anchor") {
            s.anchor = a.clone();
        }
        // The readable name first, then the id.
        let mut names: Vec<String> = ["inkscape:label", "data-name", "id"].iter().filter_map(|k| p.get(*k)).map(|v| plain_id(v)).collect();
        names.append(&mut s.names);
        s.names = names;
        s
    }

    fn node(&mut self, n: &'a Node, up: &State, depth: usize) {
        self.seen += 1;
        if self.seen > MAX_NODES || depth > 200 {
            self.sink.full = true;
            return;
        }
        if n.name.is_empty()
            || matches!(n.name.as_str(), "defs" | "symbol" | "clipPath" | "mask" | "marker" | "pattern" | "style" | "title" | "desc" | "metadata")
        {
            return;
        }
        let mut s = self.state(n, up);
        if !s.visible {
            self.sink.skip("hidden object");
            return;
        }
        let x = |name: &str| coord(n, name);
        match n.name.as_str() {
            "g" | "a" | "switch" => n.children.iter().for_each(|c| self.node(c, &s, depth + 1)),
            "svg" => {
                s.m = inner_view(n).then(Xf::translate(pt(x("x"), x("y")))).then(s.m);
                n.children.iter().for_each(|c| self.node(c, &s, depth + 1));
            }
            "use" => {
                s.m = Xf::translate(pt(x("x"), x("y"))).then(s.m);
                let Some(target) = n.attr("href").and_then(|h| self.ids.get(h.trim_start_matches('#')).copied()) else {
                    self.sink.skip("missing copy");
                    return;
                };
                if target.name == "symbol" {
                    s = self.state(target, &s);
                    s.m = inner_view(target).then(s.m);
                    target.children.iter().for_each(|c| self.node(c, &s, depth + 1));
                } else {
                    self.node(target, &s, depth + 1);
                }
            }
            "path" => {
                let (curves, whole) = path(n.attr("d").unwrap_or(""));
                if !whole {
                    self.sink.skip("path that breaks off in the middle");
                }
                self.shape(&s, &curves);
            }
            "line" => self.shape(&s, &[Curve::line(pt(x("x1"), x("y1")), pt(x("x2"), x("y2")))]),
            "polyline" | "polygon" => {
                let v = numbers(n.attr("points").unwrap_or(""));
                let p: Vec<P2> = v.as_chunks::<2>().0.iter().map(|c| pt(c[0], c[1])).collect();
                let mut c: Vec<Curve> = p.windows(2).map(|w| Curve::line(w[0], w[1])).collect();
                if n.name == "polygon" && p.len() > 2 {
                    c.push(Curve::line(p[p.len() - 1], p[0]));
                }
                self.shape(&s, &c);
            }
            "rect" => {
                let (rx, ry) = (n.attr("rx").map(|_| x("rx")), n.attr("ry").map(|_| x("ry")));
                let (w, h) = (x("width"), x("height"));
                let rx1 = rx.or(ry).unwrap_or(0.0).clamp(0.0, w.max(0.0) / 2.0);
                let ry1 = ry.or(rx).unwrap_or(0.0).clamp(0.0, h.max(0.0) / 2.0);
                self.shape(&s, &rect(x("x"), x("y"), w, h, rx1, ry1));
            }
            "circle" => self.shape(&s, &[Curve::circle(pt(x("cx"), x("cy")), x("r").abs())]),
            "ellipse" => self.shape(&s, &Curve::ellipse(pt(x("cx"), x("cy")), x("rx"), x("ry"), 0.0)),
            "text" => self.text(n, &s),
            "image" => self.image(n, &s),
            other => self.sink.skip(&format!("\"{other}\" element")),
        }
    }

    fn shape(&mut self, s: &State, curves: &[Curve]) {
        let look = |p: Paint| Look { names: s.names.clone(), color: if let Paint::Color(c) = p { Some(c) } else { None }, dashed: s.dashed };
        let placed: Vec<Curve> = curves.iter().filter(|c| !c.is_empty()).flat_map(|c| c.transform_any(&s.m)).collect();
        if s.stroke != Paint::None {
            let look = look(s.stroke);
            placed.iter().for_each(|c| self.sink.curve(&look, *c));
        } else if s.fill != Paint::None {
            self.sink.fill(&look(s.fill), &placed);
        } else {
            self.sink.skip("invisible shape");
        }
    }

    fn text(&mut self, n: &Node, s: &State) {
        let at = pt(coord(n, "x"), coord(n, "y"));
        let mut line = String::new();
        for c in &n.children {
            // A piece with its own place is a line of its own.
            let own_place = c.name == "tspan" && (c.attr("x").is_some() || c.attr("y").is_some() || c.attr("dy").is_some());
            if own_place {
                let inner = self.state(c, s);
                let get = |k: &str, d: f64| if c.attr(k).is_some() { coord(c, k) } else { d };
                let dy = c.attr("dy").map_or(0.0, |v| {
                    if v.ends_with("em") {
                        v.trim_end_matches("em").parse::<f64>().unwrap_or(0.0) * inner.font_size
                    } else {
                        coord(c, "dy")
                    }
                });
                self.add_text(&inner, pt(get("x", at.x), get("y", at.y) + dy), &c.all_text());
            } else {
                line += &c.all_text();
            }
        }
        self.add_text(s, at, &line);
    }

    fn add_text(&mut self, s: &State, at: P2, words: &str) {
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        if words.is_empty() {
            return;
        }
        let height = s.font_size / FONT_SIZE;
        let w = text::width(&words, height);
        let back = match s.anchor.as_str() {
            "middle" => w / 2.0,
            "end" => w,
            _ => 0.0,
        };
        let look = Look { names: s.names.clone(), ..Default::default() };
        let style = look.style().filter(|s| *s != CUTTING).unwrap_or(ANNOTATION);
        let angle = s.m.apply_vec(pt(1.0, 0.0)).angle();
        self.sink.styled(style, Geom::Text { at: s.m.apply(at - pt(back, 0.0)), height: height * s.m.scale_factor(), angle, text: words });
    }

    fn image(&mut self, n: &Node, s: &State) {
        let data = n.attr("href").and_then(|h| h.strip_prefix("data:")).and_then(|h| h.split_once("base64,")).map(|h| h.1);
        let file = data.and_then(|d| STANDARD.decode(d.split_whitespace().collect::<String>()).ok());
        let Some((file, px)) = file.and_then(|f| {
            let px = image::ImageReader::new(std::io::Cursor::new(&f)).with_guessed_format().ok()?.into_dimensions().ok()?;
            Some((f, px))
        }) else {
            self.sink.skip("linked picture");
            return;
        };
        let size = |k: &str, d: u32| if n.attr(k).is_some() { coord(n, k) } else { f64::from(d) };
        let (w, h) = (size("width", px.0), size("height", px.1));
        // The unit square has its first corner at the bottom left of the picture.
        let mut place = Xf { a: w, b: 0.0, c: 0.0, d: -h, e: coord(n, "x"), f: coord(n, "y") + h };
        if n.attr("preserveAspectRatio") != Some("none") {
            let k = (w / f64::from(px.0)).min(h / f64::from(px.1));
            let (fw, fh) = (f64::from(px.0) * k, f64::from(px.1) * k);
            place = Xf { a: fw, d: -fh, e: place.e + (w - fw) / 2.0, f: place.f - (h - fh) / 2.0, ..place };
        }
        let p = Picture { name: "Picture".into(), file: Arc::new(file), px: [px.0, px.1], place: place.then(s.m), back_side: false, master: None };
        self.sink.styled(PLOTTING, Geom::Picture(p));
    }
}

/// Illustrator writes other letters in names as `_x20_`.
fn plain_id(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("_x") {
        out += &rest[..i];
        let code = rest[i + 2..]
            .split_once('_')
            .filter(|(h, _)| (2..=4).contains(&h.len()))
            .and_then(|(h, r)| Some((char::from_u32(u32::from_str_radix(h, 16).ok()?)?, r)));
        match code {
            Some((c, r)) => {
                out.push(c);
                rest = r;
            }
            None => {
                out += "_x";
                rest = &rest[i + 2..];
            }
        }
    }
    out + rest
}

/// The part of a drawing shown by an inner `svg` or a symbol.
fn inner_view(n: &Node) -> Xf {
    let v = n.attr("viewBox").map(numbers).unwrap_or_default();
    let [x, y, w, h] = v[..] else { return Xf::ID };
    let (kx, ky) = (coord(n, "width") / w, coord(n, "height") / h);
    let k = if kx > 0.0 && ky > 0.0 { kx.min(ky) } else { 1.0 };
    Xf::translate(pt(-x, -y)).then(Xf::scale(k, k))
}

fn declarations(s: &str) -> Vec<(String, String)> {
    s.split(';').filter_map(|d| d.split_once(':')).map(|(k, v)| (k.trim().to_string(), v.trim().trim_end_matches("!important").trim().to_string())).collect()
}

/// Simple style sheets: `.name`, `#name` or an element name, several with commas between.
fn css(text: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut clean = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("/*") {
        clean += &rest[..i];
        rest = rest[i..].find("*/").map_or("", |n| &rest[i + n + 2..]);
    }
    clean += rest;
    let mut out = Vec::new();
    for rule in clean.split('}') {
        let Some((heads, body)) = rule.split_once('{') else { continue };
        let body = declarations(body);
        for h in heads.split(',') {
            // "g.cut" and "svg .cut" are read as ".cut".
            let last = h.split_whitespace().last().unwrap_or("");
            let last = last.find(['.', '#']).map_or(last, |i| &last[i..]);
            if !last.is_empty() {
                out.push((last.to_string(), body.clone()));
            }
        }
    }
    out
}

fn color(s: &str) -> Paint {
    let s = s.trim().to_ascii_lowercase();
    if s == "none" || s == "transparent" {
        return Paint::None;
    }
    if let Some(h) = s.strip_prefix('#') {
        let d: Option<Vec<u8>> = h.chars().map(|c| c.to_digit(16).map(|v| v as u8)).collect();
        return match d.as_deref() {
            Some([r, g, b, ..]) if h.len() < 5 => Paint::Color([r * 17, g * 17, b * 17]),
            Some([a, b, c, d, e, f, ..]) => Paint::Color([a * 16 + b, c * 16 + d, e * 16 + f]),
            _ => Paint::Other,
        };
    }
    if let Some(body) = s.strip_prefix("rgb(").or(s.strip_prefix("rgba(")) {
        let k = if body.contains('%') { 2.55 } else { 1.0 };
        let v = numbers(&body.replace(['%', ')', '/'], " "));
        return if v.len() >= 3 { Paint::Color([v[0], v[1], v[2]].map(|c| (c * k).round() as u8)) } else { Paint::Other };
    }
    const NAMES: [(&str, [u8; 3]); 24] = [
        ("black", [0, 0, 0]),
        ("white", [255, 255, 255]),
        ("red", [255, 0, 0]),
        ("lime", [0, 255, 0]),
        ("green", [0, 128, 0]),
        ("blue", [0, 0, 255]),
        ("yellow", [255, 255, 0]),
        ("cyan", [0, 255, 255]),
        ("aqua", [0, 255, 255]),
        ("magenta", [255, 0, 255]),
        ("fuchsia", [255, 0, 255]),
        ("gray", [128, 128, 128]),
        ("grey", [128, 128, 128]),
        ("silver", [192, 192, 192]),
        ("maroon", [128, 0, 0]),
        ("navy", [0, 0, 128]),
        ("olive", [128, 128, 0]),
        ("purple", [128, 0, 128]),
        ("teal", [0, 128, 128]),
        ("orange", [255, 165, 0]),
        ("crimson", [220, 20, 60]),
        ("darkred", [139, 0, 0]),
        ("darkgreen", [0, 100, 0]),
        ("currentcolor", [0, 0, 0]),
    ];
    NAMES.iter().find(|n| n.0 == s).map_or(Paint::Other, |n| Paint::Color(n.1))
}

fn transform(s: &str) -> Xf {
    let mut m = Xf::ID;
    for part in s.split(')') {
        let Some((name, args)) = part.split_once('(') else { continue };
        let v = numbers(args);
        let get = |i: usize, d: f64| v.get(i).copied().unwrap_or(d);
        let t = match name.trim_matches(|c: char| c.is_whitespace() || c == ',') {
            "matrix" if v.len() == 6 => Xf { a: v[0], b: v[1], c: v[2], d: v[3], e: v[4], f: v[5] },
            "translate" => Xf::translate(pt(get(0, 0.0), get(1, 0.0))),
            "scale" => Xf::scale(get(0, 1.0), get(1, get(0, 1.0))),
            "rotate" => Xf::about(pt(get(1, 0.0), get(2, 0.0)), Xf::rotate(get(0, 0.0).to_radians())),
            "skewX" => Xf { c: get(0, 0.0).to_radians().tan(), ..Xf::ID },
            "skewY" => Xf { b: get(0, 0.0).to_radians().tan(), ..Xf::ID },
            _ => Xf::ID,
        };
        // The last one in the list is done first.
        m = t.then(m);
    }
    m
}

fn numbers(s: &str) -> Vec<f64> {
    let mut p = Scan { s: s.as_bytes(), i: 0 };
    let mut out = Vec::new();
    while p.i < p.s.len() {
        match p.number() {
            Some(v) => out.push(v),
            None => p.i += 1,
        }
    }
    out
}

struct Scan<'a> {
    s: &'a [u8],
    i: usize,
}

impl Scan<'_> {
    fn gap(&mut self) {
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_whitespace() || *c == b',') {
            self.i += 1;
        }
    }
    /// The next number, which may touch the one before it: `1.5.5-2`.
    fn number(&mut self) -> Option<f64> {
        self.gap();
        let start = self.i;
        let at = |i: usize| self.s.get(i).copied().unwrap_or(0);
        let mut i = start;
        if matches!(at(i), b'+' | b'-') {
            i += 1;
        }
        let mut dot = false;
        while at(i).is_ascii_digit() || (at(i) == b'.' && !dot) {
            dot |= at(i) == b'.';
            i += 1;
        }
        if matches!(at(i), b'e' | b'E') && (at(i + 1).is_ascii_digit() || (matches!(at(i + 1), b'+' | b'-') && at(i + 2).is_ascii_digit())) {
            i += 2;
            while at(i).is_ascii_digit() {
                i += 1;
            }
        }
        let v = std::str::from_utf8(&self.s[start..i]).ok()?.parse().ok()?;
        self.i = i;
        Some(v)
    }
    /// The two switches of an arc are single digits and may have nothing between them.
    fn flag(&mut self) -> Option<bool> {
        self.gap();
        let c = *self.s.get(self.i)?;
        self.i += 1;
        match c {
            b'0' => Some(false),
            b'1' => Some(true),
            _ => None,
        }
    }
    fn point(&mut self, base: P2) -> Option<P2> {
        Some(base + pt(self.number()?, self.number()?))
    }
}

/// Curves of a path, and whether it could be read to its end.
fn path(d: &str) -> (Vec<Curve>, bool) {
    let mut out = Vec::new();
    let mut p = Scan { s: d.as_bytes(), i: 0 };
    let (mut at, mut start) = (pt(0.0, 0.0), pt(0.0, 0.0));
    // Last control point, for the short forms S and T.
    let (mut last_cubic, mut last_quad) = (None, None);
    let mut command = 0u8;
    loop {
        p.gap();
        let Some(&c) = p.s.get(p.i) else { return (out, true) };
        if c.is_ascii_alphabetic() {
            command = c;
            p.i += 1;
        } else if matches!(command, 0 | b'z' | b'Z') {
            return (out, false);
        }
        let relative = command.is_ascii_lowercase();
        let base = if relative { at } else { pt(0.0, 0.0) };
        let mut step = || -> Option<()> {
            let (mut cubic, mut quad) = (None, None);
            match command.to_ascii_uppercase() {
                b'M' => {
                    at = p.point(base)?;
                    start = at;
                    // More points after a move are lines.
                    command = if relative { b'l' } else { b'L' };
                }
                b'Z' => {
                    if !at.near(start, 1e-9) {
                        out.push(Curve::line(at, start));
                    }
                    at = start;
                }
                b'L' => {
                    let q = p.point(base)?;
                    out.push(Curve::line(at, q));
                    at = q;
                }
                b'H' | b'V' => {
                    let v = p.number()?;
                    let q = if command.eq_ignore_ascii_case(&b'H') { pt(base.x + v, at.y) } else { pt(at.x, base.y + v) };
                    out.push(Curve::line(at, q));
                    at = q;
                }
                b'C' | b'S' => {
                    let a = if command.eq_ignore_ascii_case(&b'C') { p.point(base)? } else { last_cubic.map_or(at, |c: P2| at * 2.0 - c) };
                    let (b, q) = (p.point(base)?, p.point(base)?);
                    out.push(Curve::Bezier { p: [at, a, b, q] });
                    cubic = Some(b);
                    at = q;
                }
                b'Q' | b'T' => {
                    let a = if command.eq_ignore_ascii_case(&b'Q') { p.point(base)? } else { last_quad.map_or(at, |c: P2| at * 2.0 - c) };
                    let q = p.point(base)?;
                    out.push(text::quad(at, a, q));
                    quad = Some(a);
                    at = q;
                }
                b'A' => {
                    let (rx, ry, turn) = (p.number()?, p.number()?, p.number()?);
                    let (large, sweep) = (p.flag()?, p.flag()?);
                    let q = p.point(base)?;
                    out.extend(arc(at, q, rx.abs(), ry.abs(), turn.to_radians(), large, sweep));
                    at = q;
                }
                _ => return None,
            }
            (last_cubic, last_quad) = (cubic, quad);
            Some(())
        };
        if step().is_none() {
            return (out, false);
        }
    }
}

/// An arc given by its ends and radii. Half axes that are too short are made just long enough.
fn arc(a: P2, b: P2, rx: f64, ry: f64, turn: f64, large: bool, sweep: bool) -> Vec<Curve> {
    if a.near(b, 1e-12) {
        return vec![];
    }
    if rx < 1e-12 || ry < 1e-12 {
        return vec![Curve::line(a, b)];
    }
    // Work where the ellipse is a circle of radius 1.
    let to = Xf::rotate(-turn).then(Xf::scale(1.0 / rx, 1.0 / ry));
    let (u, v) = (to.apply(a), to.apply(b));
    let half = (v - u) * 0.5;
    let grow = half.len().max(1.0);
    let (u, v, half) = (u / grow, v / grow, half / grow);
    let h = (1.0 - half.dot(half)).max(0.0).sqrt();
    let c = u.lerp(v, 0.5) + half.unit().left() * if large == sweep { -h } else { h };
    let start = (u - c).angle();
    let mut angle = ((v - c).angle() - start).rem_euclid(TAU);
    if !sweep {
        angle -= TAU;
    }
    if half.len() > 1.0 - 1e-9 {
        angle = if sweep { PI } else { -PI };
    }
    let unit = Curve::Arc { c, r: 1.0, start, sweep: angle };
    unit.transform_any(&Xf::scale(rx * grow, ry * grow).then(Xf::rotate(turn)))
}

/// Starts like the format says: at the top left, going right.
fn rect(x: f64, y: f64, w: f64, h: f64, rx: f64, ry: f64) -> Vec<Curve> {
    let (r, b) = (x + w, y + h);
    if rx <= 0.0 || ry <= 0.0 {
        let p = [pt(x, y), pt(r, y), pt(r, b), pt(x, b)];
        return (0..4).map(|i| Curve::line(p[i], p[(i + 1) % 4])).collect();
    }
    let p = [pt(x + rx, y), pt(r - rx, y), pt(r, y + ry), pt(r, b - ry), pt(r - rx, b), pt(x + rx, b), pt(x, b - ry), pt(x, y + ry)];
    (0..8).flat_map(|i| if i % 2 == 0 { vec![Curve::line(p[i], p[i + 1])] } else { arc(p[i], p[(i + 1) % 8], rx, ry, 0.0, false, true) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_can_touch() {
        assert_eq!(numbers("1.5.5-2,3e1 -.5"), [1.5, 0.5, -2.0, 30.0, -0.5]);
    }

    #[test]
    fn arcs_go_the_right_way() {
        // From the left to the right of a circle, over the top (smaller y).
        let v = arc(pt(-5.0, 0.0), pt(5.0, 0.0), 5.0, 5.0, 0.0, false, true);
        assert_eq!(v.len(), 1);
        assert!(v[0].mid().near(pt(0.0, -5.0), 1e-9), "{:?}", v[0].mid());
        // A quarter and its three-quarter partner.
        let q = arc(pt(5.0, 0.0), pt(0.0, 5.0), 5.0, 5.0, 0.0, false, true);
        assert!(q[0].mid().near(P2::polar(5.0, PI / 4.0), 1e-9));
        let q = arc(pt(5.0, 0.0), pt(0.0, 5.0), 5.0, 5.0, 0.0, true, false);
        assert!(q[0].mid().near(P2::polar(5.0, PI * 1.25), 1e-9));
    }

    #[test]
    fn short_forms_and_stuck_flags() {
        let (v, whole) = path("m10 10h5v5l-5-5zM0 0a5 5 0 015 5C1 1 2 2 3 3S5 5 6 6Q7 7 8 8T9 9");
        assert!(whole);
        assert_eq!(v.len(), 8, "{v:?}");
        assert!(!path("M0 0L10").1);
        assert!(!path("L").1);
    }

    #[test]
    fn style_sheets() {
        let r = css("/* a */ .cut, .b {stroke:red;} g#x{fill:none}");
        assert_eq!(r.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), [".cut", ".b", "#x"]);
        assert_eq!(color("#f00"), Paint::Color([255, 0, 0]));
        assert_eq!(color("rgb(100%, 0%, 0%)"), Paint::Color([255, 0, 0]));
        assert_eq!(plain_id("Half_x20_Cutting"), "Half Cutting");
    }
}
