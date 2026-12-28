//! DXF export (AutoCAD 2000 text format, which every CAD program since then opens).

use crate::flat::{bounds, unique, Group, Item};
use crate::text::CAPITAL;
use crate::Options;
use std::fmt::Write;
use tayya_geom::{pt, Curve, P2};
use tayya_model::Style;

/// Fixed handles. Everything else is numbered from `FIRST_FREE` on.
const MODEL: u32 = 0x1F;
const PAPER: u32 = 0x1B;
const ROOT: u32 = 0xC;
const FIRST_FREE: u32 = 0x100;

struct Dxf {
    out: String,
    next: u32,
    /// From mm to the unit of the file.
    k: f64,
}

pub fn write(groups: &[Group], o: &Options) -> Vec<u8> {
    // Layer "0" is always there, so no style may be called that.
    let names = unique(std::iter::once("0".to_string()).chain(groups.iter().map(|g| layer_name(&g.name)))).split_off(1);
    let groups: Vec<Group> = groups.iter().cloned().zip(names).map(|(g, name)| Group { name, ..g }).collect();
    let groups = &groups[..];
    let mut d = Dxf { out: String::new(), next: FIRST_FREE, k: if o.inches { 1.0 / 25.4 } else { 1.0 } };
    // Handles are only known at the end, so the header is written last and put in front.
    d.tables(groups);
    d.blocks();
    d.pairs(&[(0, "SECTION"), (2, "ENTITIES")]);
    for g in groups {
        for i in &g.items {
            d.item(&g.name, i);
        }
    }
    d.pair(0, "ENDSEC");
    d.objects();
    d.pair(0, "EOF");
    let mut head = Dxf { out: String::new(), next: 0, k: d.k };
    head.header(groups, o, d.next);
    head.out.push_str(&d.out);
    head.out.into_bytes()
}

/// A name AutoCAD accepts for a layer.
fn layer_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_control() || "<>/\\\":;?*|=`,".contains(c) { '_' } else { c }).collect();
    ascii(s.trim())
}

/// Files of this version are plain ASCII; other letters are written as `\U+0639`.
fn ascii(s: &str) -> String {
    let mut out = String::new();
    for u in s.encode_utf16() {
        match u8::try_from(u) {
            Ok(b) if (32..127).contains(&b) => out.push(b as char),
            _ => {
                let _ = write!(out, "\\U+{u:04X}");
            }
        }
    }
    out
}

/// The nearest of the plain AutoCAD colours, and a few of the finer ones.
fn aci(c: [u8; 3]) -> i32 {
    const TABLE: [(i32, [i32; 3]); 18] = [
        (1, [255, 0, 0]),
        (2, [255, 255, 0]),
        (3, [0, 255, 0]),
        (4, [0, 255, 255]),
        (5, [0, 0, 255]),
        (6, [255, 0, 255]),
        (7, [0, 0, 0]),
        (8, [128, 128, 128]),
        (30, [255, 127, 0]),
        (94, [0, 129, 0]),
        (134, [0, 129, 129]),
        (54, [129, 129, 0]),
        (150, [0, 127, 255]),
        (14, [129, 0, 0]),
        (174, [0, 0, 129]),
        (214, [129, 0, 129]),
        (250, [51, 51, 51]),
        (252, [105, 105, 105]),
    ];
    let far = |t: &[i32; 3]| (0..3).map(|i| (t[i] - i32::from(c[i])).pow(2)).sum::<i32>();
    TABLE.iter().min_by_key(|t| far(&t.1)).map_or(7, |t| t.0)
}

/// Colours of the usual styles are fixed, so red stays cutting and green stays creasing in other programs.
fn layer_color(g: &Group) -> i32 {
    use tayya_model::Process as P;
    let usual = tayya_model::style::system_styles().iter().any(|s: &Style| s.id == g.style && s.color == g.color);
    match g.process {
        P::Cut if usual => 1,
        P::Crease if usual => 3,
        P::Perforate if usual => 2,
        P::CutCrease if usual => 4,
        _ => aci(g.color),
    }
}

fn line_type(g: &Group) -> String {
    if g.dash.is_empty() {
        "Continuous".into()
    } else {
        format!("{} dash", g.name)
    }
}

impl Dxf {
    fn pair(&mut self, code: i32, v: &str) {
        let _ = write!(self.out, "{code:>3}\r\n{v}\r\n");
    }
    fn pairs(&mut self, list: &[(i32, &str)]) {
        for (c, v) in list {
            self.pair(*c, v);
        }
    }
    fn int(&mut self, code: i32, v: i32) {
        self.pair(code, &v.to_string());
    }
    fn num(&mut self, code: i32, v: f64) {
        self.pair(code, &format!("{v:.9}"));
    }
    fn hex(&mut self, code: i32, v: u32) {
        self.pair(code, &format!("{v:X}"));
    }
    /// A point in mm, written with codes `code`, `code + 10` and `code + 20`.
    fn point(&mut self, code: i32, p: P2) {
        self.num(code, p.x * self.k);
        self.num(code + 10, p.y * self.k);
        self.num(code + 20, 0.0);
    }
    fn handle(&mut self) -> u32 {
        self.next += 1;
        self.next - 1
    }

    fn header(&mut self, groups: &[Group], o: &Options, next: u32) {
        let b = bounds(groups, false);
        self.pairs(&[(0, "SECTION"), (2, "HEADER"), (9, "$ACADVER"), (1, "AC1015"), (9, "$DWGCODEPAGE"), (3, "ANSI_1252"), (9, "$INSBASE")]);
        self.point(10, pt(0.0, 0.0));
        self.pair(9, "$EXTMIN");
        self.point(10, b.min);
        self.pair(9, "$EXTMAX");
        self.point(10, b.max);
        self.pair(9, "$INSUNITS");
        self.int(70, if o.inches { 1 } else { 4 });
        self.pair(9, "$MEASUREMENT");
        self.int(70, i32::from(!o.inches));
        self.pair(9, "$LTSCALE");
        self.num(40, 1.0);
        self.pair(9, "$HANDSEED");
        self.hex(5, next);
        self.pairs(&[(0, "ENDSEC"), (0, "SECTION"), (2, "CLASSES"), (0, "ENDSEC")]);
    }

    fn table(&mut self, name: &str, handle: u32, count: usize) {
        self.pairs(&[(0, "TABLE"), (2, name)]);
        self.hex(5, handle);
        self.pairs(&[(330, "0"), (100, "AcDbSymbolTable")]);
        self.int(70, count as i32);
    }
    /// Start of a table row. Dimension styles keep their handle under another code.
    fn row(&mut self, kind: &str, table: u32, handle: u32, class: &str, name: &str) {
        self.pair(0, kind);
        self.hex(if kind == "DIMSTYLE" { 105 } else { 5 }, handle);
        self.hex(330, table);
        self.pairs(&[(100, "AcDbSymbolTableRecord"), (100, class), (2, name)]);
        if kind != "BLOCK_RECORD" {
            self.int(70, 0);
        }
    }

    fn tables(&mut self, groups: &[Group]) {
        self.pairs(&[(0, "SECTION"), (2, "TABLES")]);
        self.table("VPORT", 0x8, 1);
        let b = bounds(groups, false);
        let h = self.handle();
        self.row("VPORT", 0x8, h, "AcDbViewportTableRecord", "*Active");
        for (code, x, y) in
            [(10, 0.0, 0.0), (11, 1.0, 1.0), (12, b.center().x * self.k, b.center().y * self.k), (13, 0.0, 0.0), (14, 10.0, 10.0), (15, 10.0, 10.0)]
        {
            self.num(code, x);
            self.num(code + 10, y);
        }
        for (code, z) in [(16, 1.0), (17, 0.0)] {
            self.num(code, 0.0);
            self.num(code + 10, 0.0);
            self.num(code + 20, z);
        }
        self.num(40, (b.h().max(b.w() / 1.6) * 1.1 * self.k).max(1.0));
        self.num(41, 1.6);
        self.num(42, 50.0);
        self.pair(0, "ENDTAB");

        let dashed: Vec<&Group> = groups.iter().filter(|g| !g.dash.is_empty()).collect();
        self.table("LTYPE", 0x5, 3 + dashed.len());
        for (h, name) in [(0x14, "ByBlock"), (0x15, "ByLayer"), (0x16, "Continuous")] {
            self.row("LTYPE", 0x5, h, "AcDbLinetypeTableRecord", name);
            self.pairs(&[(3, ""), (72, "65"), (73, "0"), (40, "0.0")]);
        }
        for g in dashed {
            let h = self.handle();
            self.row("LTYPE", 0x5, h, "AcDbLinetypeTableRecord", &line_type(g));
            self.pairs(&[(3, ""), (72, "65")]);
            self.int(73, g.dash.len() as i32);
            self.num(40, g.dash.iter().sum::<f64>() * self.k);
            for (i, d) in g.dash.iter().enumerate() {
                self.num(49, if i % 2 == 0 { *d } else { -d } * self.k);
                self.int(74, 0);
            }
        }
        self.pair(0, "ENDTAB");

        self.table("LAYER", 0x2, 1 + groups.len());
        self.row("LAYER", 0x2, 0x10, "AcDbLayerTableRecord", "0");
        self.pairs(&[(62, "7"), (6, "Continuous")]);
        for g in groups {
            let h = self.handle();
            self.row("LAYER", 0x2, h, "AcDbLayerTableRecord", &g.name);
            self.int(62, layer_color(g));
            self.pair(6, &line_type(g));
        }
        self.pair(0, "ENDTAB");

        self.table("STYLE", 0x3, 1);
        self.row("STYLE", 0x3, 0x11, "AcDbTextStyleTableRecord", "Standard");
        self.pairs(&[(40, "0.0"), (41, "1.0"), (50, "0.0"), (71, "0"), (42, "2.5"), (3, "arial.ttf"), (4, "")]);
        self.pair(0, "ENDTAB");
        for (name, h) in [("VIEW", 0x6), ("UCS", 0x7)] {
            self.table(name, h, 0);
            self.pair(0, "ENDTAB");
        }
        self.table("APPID", 0x9, 1);
        self.row("APPID", 0x9, 0x12, "AcDbRegAppTableRecord", "ACAD");
        self.pair(0, "ENDTAB");
        self.table("DIMSTYLE", 0xA, 1);
        self.pair(100, "AcDbDimStyleTable");
        self.int(71, 1);
        self.row("DIMSTYLE", 0xA, 0x27, "AcDbDimStyleTableRecord", "Standard");
        self.pair(0, "ENDTAB");
        self.table("BLOCK_RECORD", 0x1, 2);
        self.row("BLOCK_RECORD", 0x1, MODEL, "AcDbBlockTableRecord", "*Model_Space");
        self.row("BLOCK_RECORD", 0x1, PAPER, "AcDbBlockTableRecord", "*Paper_Space");
        self.pairs(&[(0, "ENDTAB"), (0, "ENDSEC")]);
    }

    fn blocks(&mut self) {
        self.pairs(&[(0, "SECTION"), (2, "BLOCKS")]);
        for (owner, name) in [(MODEL, "*Model_Space"), (PAPER, "*Paper_Space")] {
            let (begin, end) = (self.handle(), self.handle());
            self.entity_head("BLOCK", begin, owner, "0", "AcDbBlockBegin", owner == PAPER);
            self.pair(2, name);
            self.int(70, 0);
            self.point(10, pt(0.0, 0.0));
            self.pairs(&[(3, name), (1, "")]);
            self.entity_head("ENDBLK", end, owner, "0", "AcDbBlockEnd", owner == PAPER);
        }
        self.pair(0, "ENDSEC");
    }

    fn objects(&mut self) {
        self.pairs(&[(0, "SECTION"), (2, "OBJECTS"), (0, "DICTIONARY")]);
        self.hex(5, ROOT);
        self.pairs(&[(330, "0"), (100, "AcDbDictionary"), (281, "1"), (3, "ACAD_GROUP"), (350, "D"), (0, "DICTIONARY"), (5, "D")]);
        self.hex(330, ROOT);
        self.pairs(&[(100, "AcDbDictionary"), (281, "1"), (0, "ENDSEC")]);
    }

    fn entity_head(&mut self, kind: &str, handle: u32, owner: u32, layer: &str, class: &str, paper: bool) {
        self.pair(0, kind);
        self.hex(5, handle);
        self.hex(330, owner);
        self.pair(100, "AcDbEntity");
        if paper {
            self.int(67, 1);
        }
        self.pairs(&[(8, layer), (100, class)]);
    }
    fn entity(&mut self, kind: &str, layer: &str, class: &str) {
        let h = self.handle();
        self.entity_head(kind, h, MODEL, layer, class, false);
    }

    fn item(&mut self, layer: &str, i: &Item) {
        match i {
            Item::Line(c) => self.curve(layer, c),
            Item::Point(p) => {
                self.entity("POINT", layer, "AcDbPoint");
                self.point(10, *p);
            }
            Item::Fill(loops) => loops.iter().for_each(|l| self.solid(layer, l)),
            Item::Text { at, height, angle, text, centered } => {
                for (row, line) in text.lines().enumerate().filter(|l| !l.1.trim().is_empty()) {
                    let at = *at - P2::polar(1.0, *angle).left() * (row as f64 * height * crate::text::LINE_STEP);
                    self.text(layer, at, *height, *angle, line, *centered);
                }
            }
            // A DXF can only point to a picture file, not hold one.
            Item::Picture(_) => {}
        }
    }

    fn curve(&mut self, layer: &str, c: &Curve) {
        match *c {
            Curve::Line { a, b } => {
                self.entity("LINE", layer, "AcDbLine");
                self.point(10, a);
                self.point(11, b);
            }
            Curve::Arc { c: center, r, start, sweep } => {
                self.entity(if c.is_closed() { "CIRCLE" } else { "ARC" }, layer, "AcDbCircle");
                self.point(10, center);
                self.num(40, r * self.k);
                if !c.is_closed() {
                    // Arcs always run counter-clockwise here.
                    let (from, to) = if sweep > 0.0 { (start, start + sweep) } else { (start + sweep, start) };
                    self.pair(100, "AcDbArc");
                    self.num(50, from.to_degrees().rem_euclid(360.0));
                    self.num(51, to.to_degrees().rem_euclid(360.0));
                }
            }
            Curve::Bezier { p } => {
                self.entity("SPLINE", layer, "AcDbSpline");
                self.pairs(&[
                    (210, "0.0"),
                    (220, "0.0"),
                    (230, "1.0"),
                    (70, "8"),
                    (71, "3"),
                    (72, "8"),
                    (73, "4"),
                    (74, "0"),
                    (42, "0.0000001"),
                    (43, "0.0000001"),
                ]);
                for knot in [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0] {
                    self.num(40, knot);
                }
                p.iter().for_each(|q| self.point(10, *q));
            }
        }
    }

    /// Filled triangles and rectangles: arrow heads and the bars of codes.
    fn solid(&mut self, layer: &str, outline: &[Curve]) {
        let p: Vec<P2> = outline.iter().map(Curve::start).collect();
        if !(3..=4).contains(&p.len()) {
            return outline.iter().for_each(|c| self.curve(layer, c));
        }
        self.entity("SOLID", layer, "AcDbTrace");
        // The third and fourth corner are swapped in this format.
        let last = p[p.len() - 1];
        for (i, q) in [p[0], p[1], last, p[2]].into_iter().enumerate() {
            self.point(10 + i as i32, q);
        }
    }

    fn text(&mut self, layer: &str, at: P2, height: f64, angle: f64, line: &str, centered: bool) {
        self.entity("TEXT", layer, "AcDbText");
        self.point(10, at);
        self.num(40, height * CAPITAL * self.k);
        let line = line.replace('°', "%%d").replace('Ø', "%%c");
        self.pair(1, &ascii(&line));
        self.num(50, angle.to_degrees());
        self.pair(7, "Standard");
        if centered {
            self.int(72, 1);
            self.point(11, at);
        }
        self.pair(100, "AcDbText");
    }
}
