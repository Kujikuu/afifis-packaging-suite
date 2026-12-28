//! PDF and Illustrator import: the vector lines of the first page. Layers and spot colours give
//! the styles. Text and pictures are left out and mentioned in the notes.

use crate::guess::Look;
use crate::pdf_file::{Dict, File, Lexer, Obj};
use crate::sink::Sink;
use crate::Imported;
use std::collections::HashSet;
use std::rc::Rc;
use tayya_geom::{pt, Curve, Xf, P2};

const MAX_DEPTH: usize = 24;
const MAX_STEPS: usize = 60_000_000;

/// What the numbers of a colour mean.
#[derive(Clone, Debug)]
enum Space {
    Gray,
    Rgb,
    Cmyk,
    /// A named ink and how it looks on screen when it is solid.
    Ink(String, Option<[u8; 3]>),
    Other,
}

#[derive(Clone, Debug)]
struct Color {
    space: Space,
    rgb: Option<[u8; 3]>,
}

#[derive(Clone, Debug)]
struct State {
    m: Xf,
    stroke: Color,
    fill: Color,
    dashed: bool,
}

struct Layer {
    name: Option<String>,
    hidden: bool,
}

struct Reader<'a> {
    file: File<'a>,
    sink: Sink,
    state: State,
    saved: Vec<State>,
    layers: Vec<Layer>,
    hidden_layers: HashSet<u32>,
    /// The path being drawn, already in mm.
    path: Vec<Curve>,
    at: P2,
    start: P2,
    steps: usize,
}

pub fn read(data: &[u8], scale: Option<f64>) -> Result<Imported, String> {
    let mut file = File::open(data)?;
    let mut sink = Sink::default();
    let root = file.root();
    let (page, count) = match first_page(&mut file, &root) {
        Some(p) => p,
        None => {
            let n = file.loose_page().ok_or("This PDF has no pages")?;
            sink.note("The file is damaged. What could still be read was imported.");
            (file.get(&Obj::Ref(n)).dict(), 1)
        }
    };
    if count > 1 {
        sink.note(format!("The file has {count} pages. Only the first one was imported."));
    }
    let hidden_layers = hidden(&mut file, &root);
    let m = page_transform(&mut file, &page, scale);
    let black = Color { space: Space::Gray, rgb: Some([0; 3]) };
    let mut r = Reader {
        file,
        sink,
        state: State { m, stroke: black.clone(), fill: black, dashed: false },
        saved: vec![],
        layers: vec![],
        hidden_layers,
        path: vec![],
        at: pt(0.0, 0.0),
        start: pt(0.0, 0.0),
        steps: 0,
    };
    let contents = r.file.entry(&page, "Contents");
    let parts = if let Obj::List(l) = &contents { l.clone() } else { vec![contents] };
    // A page can be cut into pieces anywhere between two words.
    let mut code = Vec::new();
    for p in &parts {
        let p = r.file.get(p);
        code.extend(r.file.unpack(&p));
        code.push(b'\n');
    }
    let resources = inherited(&mut r.file, &page, "Resources").dict();
    r.run(&code, &resources, 0);
    r.sink.finish(&Xf::ID)
}

/// The first page of the tree and how many there are.
pub(crate) fn first_page(file: &mut File, root: &Dict) -> Option<(Rc<Dict>, usize)> {
    let mut node = file.entry(root, "Pages").dict();
    let count = file.entry(&node, "Count").num().map_or(1, |n| n.max(1.0) as usize);
    for _ in 0..64 {
        let kids = file.entry(&node, "Kids");
        if kids.list().is_empty() {
            let is_page = *node.raw("MediaBox") != Obj::Null || *node.raw("Contents") != Obj::Null;
            return is_page.then_some((node, count));
        }
        let kids: Vec<Rc<Dict>> = kids.list().iter().map(|k| file.get(k).dict()).collect();
        node = kids.into_iter().find(|k| *k.raw("Kids") == Obj::Null || !file.entry(k, "Kids").list().is_empty())?;
    }
    None
}

/// Pages take some entries from the group they are in.
pub(crate) fn inherited(file: &mut File, page: &Rc<Dict>, key: &str) -> Obj {
    let mut node = page.clone();
    for _ in 0..64 {
        let v = file.entry(&node, key);
        if v != Obj::Null {
            return v;
        }
        node = file.entry(&node, "Parent").dict();
    }
    Obj::Null
}

/// From page units to mm, with the lower left corner of the page as it is seen at (0, 0).
pub(crate) fn page_transform(file: &mut File, page: &Rc<Dict>, scale: Option<f64>) -> Xf {
    let b = inherited(file, page, "MediaBox");
    let b: Vec<f64> = b.list().iter().filter_map(|v| file.get(v).num()).collect();
    let [x0, y0, x1, y1] = b[..] else { return Xf::scale(25.4 / 72.0, 25.4 / 72.0) };
    let (w, h) = ((x1 - x0).abs(), (y1 - y0).abs());
    let turn = inherited(file, page, "Rotate").num().unwrap_or(0.0).rem_euclid(360.0);
    let shifted = Xf::translate(-pt(x0.min(x1), y0.min(y1)));
    // The page is turned clockwise and then pushed back into view.
    let turned = match turn as i32 {
        90 => Xf { a: 0.0, b: -1.0, c: 1.0, d: 0.0, e: 0.0, f: w },
        180 => Xf { a: -1.0, b: 0.0, c: 0.0, d: -1.0, e: w, f: h },
        270 => Xf { a: 0.0, b: 1.0, c: -1.0, d: 0.0, e: h, f: 0.0 },
        _ => Xf::ID,
    };
    let unit = file.entry(page, "UserUnit").num().filter(|u| *u > 0.0).unwrap_or(1.0);
    let k = scale.unwrap_or(25.4 / 72.0 * unit);
    shifted.then(turned).then(Xf::scale(k, k))
}

/// Object numbers of the layers that are switched off.
pub(crate) fn hidden(file: &mut File, root: &Dict) -> HashSet<u32> {
    let all = file.entry(root, "OCProperties").dict();
    let d = file.entry(&all, "D").dict();
    let refs = |o: Obj| o.list().iter().filter_map(|r| if let Obj::Ref(n) = r { Some(*n) } else { None }).collect::<HashSet<u32>>();
    let off = refs(file.entry(&d, "OFF"));
    if file.entry(&d, "BaseState").name() != "OFF" {
        return off;
    }
    let on = refs(file.entry(&d, "ON"));
    refs(file.entry(&all, "OCGs")).into_iter().filter(|n| !on.contains(n)).collect()
}

fn byte(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Plain mixing of print colours, good enough to tell red from green.
pub fn cmyk(c: f64, m: f64, y: f64, k: f64) -> [u8; 3] {
    [c, m, y].map(|v| byte((1.0 - v.clamp(0.0, 1.0)) * (1.0 - k.clamp(0.0, 1.0))))
}

fn mix(v: &[f64]) -> Option<[u8; 3]> {
    match v[..] {
        [g] => Some([byte(g); 3]),
        [r, g, b] => Some([r, g, b].map(byte)),
        [c, m, y, k] => Some(cmyk(c, m, y, k)),
        _ => None,
    }
}

impl Reader<'_> {
    fn run(&mut self, code: &[u8], resources: &Rc<Dict>, depth: usize) {
        let mut x = Lexer::new(code, 0);
        let mut args: Vec<Obj> = Vec::new();
        let saved_here = self.saved.len();
        let layers_here = self.layers.len();
        while let Some(o) = x.next() {
            self.steps += 1;
            if self.steps > MAX_STEPS || self.sink.full {
                self.sink.full = true;
                return;
            }
            let Obj::Word(op) = o else {
                // More than any operator takes: something is broken, so start over.
                if args.len() > 200 {
                    args.clear();
                }
                args.push(o);
                continue;
            };
            if op == "BI" {
                self.sink.skip("picture");
                skip_inline_picture(&mut x);
            } else {
                self.operator(&op, &args, resources, depth, (saved_here, layers_here));
            }
            args.clear();
        }
        // What was left open here must not reach the drawing around it.
        if self.saved.len() > saved_here {
            self.state = self.saved.swap_remove(saved_here);
            self.saved.truncate(saved_here);
        }
        self.layers.truncate(layers_here);
    }

    fn operator(&mut self, op: &str, args: &[Obj], resources: &Rc<Dict>, depth: usize, floor: (usize, usize)) {
        let v: Vec<f64> = args.iter().filter_map(Obj::num).collect();
        let name = args.last().map_or("", Obj::name);
        match (op, v.len()) {
            ("q", _) => {
                if self.saved.len() < 10_000 {
                    self.saved.push(self.state.clone());
                }
            }
            ("Q", _) => {
                if self.saved.len() > floor.0 {
                    self.state = self.saved.pop().unwrap_or(self.state.clone());
                }
            }
            ("cm", 6) => self.state.m = Xf { a: v[0], b: v[1], c: v[2], d: v[3], e: v[4], f: v[5] }.then(self.state.m),
            ("m", 2) => {
                self.at = self.state.m.apply(pt(v[0], v[1]));
                self.start = self.at;
            }
            ("l", 2) => self.line_to(pt(v[0], v[1])),
            ("c", 6) => self.curve_to(self.point(&v, 0), self.point(&v, 2), self.point(&v, 4)),
            ("v", 4) => self.curve_to(self.at, self.point(&v, 0), self.point(&v, 2)),
            ("y", 4) => self.curve_to(self.point(&v, 0), self.point(&v, 2), self.point(&v, 2)),
            ("h", _) => self.close(),
            ("re", 4) => {
                let (x, y, w, h) = (v[0], v[1], v[2], v[3]);
                self.at = self.state.m.apply(pt(x, y));
                self.start = self.at;
                for p in [pt(x + w, y), pt(x + w, y + h), pt(x, y + h)] {
                    self.line_to(p);
                }
                self.close();
            }
            ("S" | "B" | "B*", _) => self.paint(true),
            ("s" | "b" | "b*", _) => {
                self.close();
                self.paint(true);
            }
            ("f" | "F" | "f*", _) => self.paint(false),
            ("n", _) => self.path.clear(),
            ("d", _) => self.state.dashed = args.first().is_some_and(|a| a.list().iter().any(|d| d.num().unwrap_or(0.0) > 0.0)),
            ("G", 1) | ("RG", 3) | ("K", 4) => self.state.stroke = plain(op, &v),
            ("g", 1) | ("rg", 3) | ("k", 4) => self.state.fill = plain(op, &v),
            ("CS", _) => self.state.stroke = self.color_space(name, resources),
            ("cs", _) => self.state.fill = self.color_space(name, resources),
            ("SC" | "SCN", _) => set_color(&mut self.state.stroke, &v),
            ("sc" | "scn", _) => set_color(&mut self.state.fill, &v),
            ("gs", _) => self.settings(name, resources),
            ("Do", _) => self.external(name, resources, depth),
            ("sh", _) => self.sink.skip("shaded area"),
            ("Tj" | "TJ" | "'" | "\"", _) => self.sink.skip("text"),
            ("BMC", _) => self.layers.push(Layer { name: None, hidden: false }),
            ("BDC", _) => {
                let layer = self.layer(args, resources);
                self.layers.push(layer);
            }
            ("EMC", _) if self.layers.len() > floor.1 => {
                self.layers.pop();
            }
            _ => {}
        }
    }

    fn point(&self, v: &[f64], i: usize) -> P2 {
        self.state.m.apply(pt(v[i], v[i + 1]))
    }
    fn line_to(&mut self, p: P2) {
        let q = self.state.m.apply(p);
        self.path.push(Curve::line(self.at, q));
        self.at = q;
    }
    fn curve_to(&mut self, a: P2, b: P2, q: P2) {
        self.path.push(Curve::Bezier { p: [self.at, a, b, q] });
        self.at = q;
    }
    fn close(&mut self) {
        if !self.at.near(self.start, 1e-6) {
            self.path.push(Curve::line(self.at, self.start));
        }
        self.at = self.start;
    }

    fn paint(&mut self, stroked: bool) {
        let path = std::mem::take(&mut self.path);
        if self.layers.iter().any(|l| l.hidden) {
            return self.sink.skip("shape on a hidden layer");
        }
        let color = if stroked { &self.state.stroke } else { &self.state.fill };
        let ink = if let Space::Ink(n, _) = &color.space { Some(n.clone()) } else { None };
        let names = ink.into_iter().chain(self.layers.iter().rev().filter_map(|l| l.name.clone())).collect();
        let look = Look { names, color: color.rgb, dashed: self.state.dashed };
        let curves: Vec<Curve> = path.into_iter().filter(|c| !c.is_empty()).collect();
        if stroked {
            curves.iter().for_each(|c| self.sink.curve(&look, *c));
        } else if !curves.is_empty() {
            self.sink.fill(&look, &curves);
        }
    }

    fn resource(&mut self, resources: &Dict, kind: &str, name: &str) -> Obj {
        let list = self.file.entry(resources, kind).dict();
        self.file.entry(&list, name)
    }

    fn color_space(&mut self, name: &str, resources: &Rc<Dict>) -> Color {
        let space = match name {
            "DeviceGray" | "DeviceRGB" | "DeviceCMYK" => self.space(&Obj::Name(name.into()), 0),
            _ => {
                let o = self.resource(resources, "ColorSpace", name);
                self.space(&o, 0)
            }
        };
        let rgb = match &space {
            Space::Ink(_, c) => *c,
            Space::Other => None,
            _ => Some([0; 3]),
        };
        Color { space, rgb }
    }

    fn space(&mut self, o: &Obj, depth: usize) -> Space {
        let o = self.file.get(o);
        let kind = o.list().first().map_or_else(|| o.name().to_string(), |k| self.file.get(k).name().to_string());
        match kind.as_str() {
            "DeviceGray" | "CalGray" | "G" => Space::Gray,
            "DeviceRGB" | "CalRGB" | "RGB" => Space::Rgb,
            "DeviceCMYK" | "CMYK" => Space::Cmyk,
            "ICCBased" if o.list().len() > 1 => {
                let d = self.file.get(&o.list()[1]).dict();
                match self.file.entry(&d, "N").num() {
                    Some(1.0) => Space::Gray,
                    Some(3.0) => Space::Rgb,
                    Some(4.0) => Space::Cmyk,
                    _ => Space::Other,
                }
            }
            "Separation" | "DeviceN" if o.list().len() > 3 && depth < 4 => {
                let names = self.file.get(&o.list()[1]);
                let name = names.list().first().map_or_else(|| names.name().to_string(), |n| n.name().to_string());
                let base = self.space(&o.list()[2], depth + 1);
                // Simple inks say how they look when solid.
                let f = self.file.get(&o.list()[3]).dict();
                let solid: Vec<f64> = self.file.entry(&f, "C1").list().iter().filter_map(Obj::num).collect();
                let rgb = if matches!(base, Space::Gray | Space::Rgb | Space::Cmyk) { mix(&solid) } else { None };
                Space::Ink(name, rgb)
            }
            _ => Space::Other,
        }
    }

    /// A named bundle of settings. Only its dash pattern matters here.
    fn settings(&mut self, name: &str, resources: &Rc<Dict>) {
        let d = self.resource(resources, "ExtGState", name).dict();
        let dash = self.file.entry(&d, "D");
        if let Some(p) = dash.list().first() {
            self.state.dashed = p.list().iter().any(|v| v.num().unwrap_or(0.0) > 0.0);
        }
    }

    /// A drawing inside the drawing, or a picture.
    fn external(&mut self, name: &str, resources: &Rc<Dict>, depth: usize) {
        let o = self.resource(resources, "XObject", name);
        let d = o.dict();
        if self.file.entry(&d, "Subtype").name() != "Form" {
            return self.sink.skip("picture");
        }
        if depth >= MAX_DEPTH {
            return;
        }
        let code = self.file.unpack(&o);
        let m: Vec<f64> = self.file.entry(&d, "Matrix").list().iter().filter_map(Obj::num).collect();
        let own = self.file.entry(&d, "Resources");
        let own = if own == Obj::Null { resources.clone() } else { own.dict() };
        let before = self.state.clone();
        if let [a, b, c, d, e, f] = m[..] {
            self.state.m = Xf { a, b, c, d, e, f }.then(self.state.m);
        }
        let layer = if *d.raw("OC") == Obj::Null { Layer { name: None, hidden: false } } else { self.describe(d.raw("OC")) };
        self.layers.push(layer);
        self.run(&code, &own, depth + 1);
        self.layers.pop();
        self.state = before;
    }

    /// `/OC /Name BDC` starts a layer; the name is looked up in the page's own list.
    fn layer(&mut self, args: &[Obj], resources: &Rc<Dict>) -> Layer {
        let plain = Layer { name: None, hidden: false };
        let [kind, what] = args else { return plain };
        if kind.name() != "OC" {
            return plain;
        }
        let list = self.file.entry(resources, "Properties").dict();
        let o = list.raw(what.name()).clone();
        self.describe(&o)
    }
    fn describe(&mut self, o: &Obj) -> Layer {
        let mut hidden = matches!(o, Obj::Ref(n) if self.hidden_layers.contains(n));
        let mut d = self.file.get(o).dict();
        if self.file.entry(&d, "Type").name() == "OCMD" {
            // A group of layers: it is seen when any of them is.
            let list = d.raw("OCGs").clone();
            let list = if matches!(list, Obj::Ref(_)) {
                let l = self.file.get(&list);
                if l.list().is_empty() {
                    vec![list]
                } else {
                    l.list().to_vec()
                }
            } else {
                list.list().to_vec()
            };
            hidden = !list.is_empty() && list.iter().all(|r| matches!(r, Obj::Ref(n) if self.hidden_layers.contains(n)));
            if let Some(first) = list.first() {
                d = self.file.get(first).dict();
            }
        }
        let name = self.file.entry(&d, "Name").text();
        Layer { name: (!name.is_empty()).then_some(name), hidden }
    }
}

fn plain(op: &str, v: &[f64]) -> Color {
    let space = match op {
        "G" | "g" => Space::Gray,
        "RG" | "rg" => Space::Rgb,
        _ => Space::Cmyk,
    };
    Color { space, rgb: mix(v) }
}

fn set_color(c: &mut Color, v: &[f64]) {
    c.rgb = match (&c.space, v.len()) {
        (Space::Gray, 1) | (Space::Rgb, 3) | (Space::Cmyk, 4) => mix(v),
        // A thin ink is a lighter colour of the same kind, so the solid one says it best.
        (Space::Ink(_, rgb), _) => *rgb,
        _ => None,
    };
}

/// Jumps over the bytes of a small picture written right into the page.
pub(crate) fn skip_inline_picture(x: &mut Lexer) {
    while let Some(o) = x.next() {
        if o == Obj::Word("ID".into()) {
            break;
        }
    }
    let space = |i: usize| x.d.get(i).is_none_or(|c| c.is_ascii_whitespace());
    let mut i = x.i + 1;
    while i + 1 < x.d.len() {
        if &x.d[i..i + 2] == b"EI" && space(i - 1) && space(i + 2) {
            break;
        }
        i += 1;
    }
    x.i = (i + 2).min(x.d.len());
}
