//! Checks the printed design against the box before it goes to the print shop: bleed, sharpness, texts and
//! barcodes on creases or near cuts, print where glue goes, and inks.

use crate::page_look::{self, PageLook};
use std::collections::BTreeSet;
use tayya_geom::{poly, poly::Poly, poly::Region, pt, BBox, Curve, Xf, P2};
use tayya_model::{Code, CodeKind, Geom, Marks, ObjId, Object, Picture, Process, Project};

/// Print goes this far past the cut when the drawing says nothing else, in mm.
pub const BLEED: f64 = 3.0;
/// Texts and codes stay this far from a cut.
const SAFE: f64 = 3.0;
/// Pixels in an inch: what a press needs, and what still looks fair.
const SHARP: f64 = 200.0;
const BLURRED: f64 = 130.0;
/// Letters below this size in points are hard to print and to read.
const SMALL: f64 = 5.0;
/// Texts that are listed one by one.
const MOST_LISTED: usize = 12;
/// A barcode gets no smaller than 80% of its usual width: 95 modules of 0.264 mm.
const EAN_NARROW: f64 = 25.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bleed,
    Blurred,
    TextCut,
    TextOnCrease,
    TextNearCut,
    TextSmall,
    TextUpsideDown,
    Code,
    Glue,
    Thin,
    Colors,
}

#[derive(Clone, Debug)]
pub struct Finding {
    pub kind: Kind,
    /// Something that will go wrong, not only something to look at.
    pub serious: bool,
    pub text: String,
    /// Where it is on the flat box. Areas are closed, a stretch of an edge is a line.
    pub places: Vec<Poly>,
    pub objects: BTreeSet<ObjId>,
}

/// A line of text on the box, for checks that need the folded box.
#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    pub letters: Vec<[P2; 4]>,
    /// Size in points.
    pub size: f64,
    pub up: P2,
    pub object: ObjId,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub findings: Vec<Finding>,
    pub lines: Vec<Line>,
    /// Names of the inks, the four colours of the press first.
    pub inks: Vec<String>,
}

/// What the check needs to know about the flat box.
pub struct Flat<'a> {
    pub project: &'a Project,
    pub objects: &'a [Object],
    pub outlines: &'a [Poly],
    pub glued: &'a [Region],
    pub bleed: f64,
}

pub fn check(flat: &Flat) -> Report {
    let mut out = Report::default();
    let shown = |o: &&Object| flat.project.is_shown(o);
    let of = |f: &dyn Fn(Process) -> bool| -> Vec<Curve> {
        let lines = flat.objects.iter().filter(shown).filter(|o| f(flat.project.style(o.style).process));
        lines.filter_map(|o| o.as_curve().copied()).collect()
    };
    let folds = of(&|p| matches!(p, Process::Crease | Process::CutCrease));
    let cuts = of(&|p| p.is_structural() && !matches!(p, Process::Crease | Process::CutCrease));
    let lines = Lines { folds, cuts, outlines: flat.outlines };
    let on_front = |o: &&Object| !matches!(&o.geom, Geom::Picture(p) if p.back_side);

    let (mut inks, mut looks) = (vec![], vec![]);
    let (mut rgb, mut cmyk, mut spot) = (false, false, BTreeSet::new());
    for o in flat.objects.iter().filter(shown) {
        match &o.geom {
            Geom::Picture(p) => match &p.master {
                Some(m) => {
                    let look = page_look::read(&m.file, m.size);
                    rgb |= look.inks.rgb;
                    cmyk |= look.inks.cmyk;
                    spot.extend(look.inks.spot.iter().cloned());
                    looks.push((o.id, p, m.place.then(p.place), look));
                }
                None => {
                    rgb = true;
                    photo(&mut out, &lines, o.id, [pt(0.0, 0.0), pt(1.0, 0.0), pt(1.0, 1.0), pt(0.0, 1.0)].map(|q| p.place.apply(q)), p.px, &p.name);
                }
            },
            Geom::Text { at, height, angle, text } => {
                cmyk = true;
                out.lines.extend(own_text(o.id, *at, *height, *angle, text));
            }
            Geom::Code(_) => cmyk = true,
            _ => {}
        }
    }
    for o in flat.objects.iter().filter(shown).filter(on_front) {
        if let Geom::Picture(p) = &o.geom {
            inks.extend(Ink::new(p));
        }
    }
    for (id, p, place, look) in &looks {
        page(&mut out, &lines, *id, p, place, look);
    }
    bleed(&mut out, flat, &inks);
    glue(&mut out, flat, &inks);
    texts(&mut out, &lines);
    for o in flat.objects.iter().filter(shown) {
        if let Geom::Code(k) = &o.geom {
            code(&mut out, &lines, o.id, k);
        }
    }
    if rgb {
        out.findings.push(Finding {
            kind: Kind::Colors,
            serious: false,
            text: "The design has RGB colours. The press turns them into CMYK and they get duller, so ask for a proof.".into(),
            places: vec![],
            objects: BTreeSet::new(),
        });
    }
    if cmyk || rgb {
        out.inks.extend(["Cyan", "Magenta", "Yellow", "Black"].map(String::from));
    }
    out.inks.extend(spot);
    out.findings.sort_by_key(|f| !f.serious);
    out
}

struct Lines<'a> {
    folds: Vec<Curve>,
    /// Cuts of every kind, with half cuts and perforations.
    cuts: Vec<Curve>,
    outlines: &'a [Poly],
}

impl Lines<'_> {
    fn on_box(&self, p: P2) -> bool {
        self.outlines.iter().any(|o| poly::contains(o, p))
    }
}

/// Whether a line goes through an area.
fn crosses(c: &Curve, area: &[P2]) -> bool {
    if !c.bbox().grow(0.01).touches(&BBox::of(area.iter().copied())) {
        return false;
    }
    let edges = || (0..area.len()).map(|i| Curve::line(area[i], area[(i + 1) % area.len()]));
    poly::contains(area, c.start()) || poly::contains(area, c.mid()) || edges().any(|e| !c.intersect(&e).is_empty())
}

/// How near a line comes to an area. Zero when it goes through it.
fn distance(c: &Curve, area: &[P2]) -> f64 {
    if crosses(c, area) {
        return 0.0;
    }
    let from_corners = area.iter().map(|p| c.nearest(*p).1);
    let edges = (0..area.len()).map(|i| Curve::line(area[i], area[(i + 1) % area.len()]));
    from_corners.chain(edges.flat_map(|e| [e.nearest(c.start()).1, e.nearest(c.end()).1])).fold(f64::INFINITY, f64::min)
}

fn nearest(lines: &[Curve], area: &[P2]) -> f64 {
    let b = BBox::of(area.iter().copied()).grow(SAFE + 1.0);
    lines.iter().filter(|c| c.bbox().grow(0.01).touches(&b)).map(|c| distance(c, area)).fold(f64::INFINITY, f64::min)
}

// ---- Bleed and glue -----------------------------------------------------------------------------

/// The colours of a picture, small enough to look up quickly.
struct Ink {
    px: image::RgbaImage,
    /// From the drawing to the unit square of the picture.
    back: Xf,
}

impl Ink {
    fn new(p: &Picture) -> Option<Ink> {
        let px = image::load_from_memory(&p.file).ok()?;
        // Four pixels in a millimetre show an edge well enough.
        let (w, h) = (p.place.apply_vec(pt(1.0, 0.0)).len() * 4.0, p.place.apply_vec(pt(0.0, 1.0)).len() * 4.0);
        let (w, h) = ((w as u32).clamp(1, px.width()), (h as u32).clamp(1, px.height()));
        Some(Ink { px: image::imageops::thumbnail(&px.to_rgba8(), w, h), back: p.place.inverse() })
    }

    /// Whether the picture prints something here. White is the board itself.
    fn at(&self, p: P2) -> Option<bool> {
        let q = self.back.apply(p);
        if !(0.0..1.0).contains(&q.x) || !(0.0..1.0).contains(&q.y) {
            return None;
        }
        let (w, h) = self.px.dimensions();
        let c = self.px.get_pixel(((q.x * f64::from(w)) as u32).min(w - 1), (((1.0 - q.y) * f64::from(h)) as u32).min(h - 1)).0;
        (c[3] > 40).then(|| c[..3].iter().any(|v| *v < 243))
    }
}

fn printed(inks: &[Ink], p: P2) -> bool {
    inks.iter().rev().find_map(|i| i.at(p)).unwrap_or(false)
}

fn bleed(out: &mut Report, flat: &Flat, inks: &[Ink]) {
    const STEP: f64 = 2.0;
    if inks.is_empty() {
        return;
    }
    let on_box = |p: P2| flat.outlines.iter().any(|o| poly::contains(o, p));
    // Nobody sees the edge of a glue flap.
    let hidden = |p: P2| flat.glued.iter().any(|g| g.contains(p));
    let (mut places, mut least): (Vec<Poly>, f64) = (vec![], f64::INFINITY);
    for o in flat.outlines {
        // Outlines go round against the clock, so what lies outside is on the right.
        let turn = if poly::area(o) >= 0.0 { 1.0 } else { -1.0 };
        let mut run: Poly = vec![];
        let mut close = |run: &mut Poly| {
            let long: f64 = run.windows(2).map(|w| w[0].dist(w[1])).sum();
            if long >= 6.0 {
                places.push(std::mem::take(run));
            }
            run.clear();
        };
        for i in 0..o.len() {
            let (a, b) = (o[i], o[(i + 1) % o.len()]);
            let len = a.dist(b);
            if len < 1e-6 {
                continue;
            }
            let along = (b - a) * (1.0 / len);
            let away = pt(along.y, -along.x) * turn;
            let n = (len / STEP).ceil().max(1.0) as usize;
            for k in 0..n {
                let p = a + along * (len * (k as f64 + 0.5) / n as f64);
                let far = flat.bleed - 0.3;
                let bad = printed(inks, p - away * 1.0) && !hidden(p - away * 1.0) && !on_box(p + away * far) && !printed(inks, p + away * far);
                if !bad {
                    close(&mut run);
                    continue;
                }
                let reach = (0..=(far * 10.0) as usize).map(|s| s as f64 / 10.0).take_while(|s| printed(inks, p + away * *s)).last().unwrap_or(0.0);
                least = least.min(reach);
                run.push(p);
            }
        }
        close(&mut run);
    }
    if places.is_empty() {
        return;
    }
    let need = flat.bleed;
    let text = if least < 0.6 {
        format!("The print stops at the cut line. It has to go {need} mm past it, or a white edge shows when the cut is a little off.")
    } else {
        format!("The print goes only {least:.1} mm past the cut line. It has to go {need} mm past it.")
    };
    out.findings.push(Finding { kind: Kind::Bleed, serious: true, text, places, objects: BTreeSet::new() });
}

/// Glue holds badly on ink and varnish.
fn glue(out: &mut Report, flat: &Flat, inks: &[Ink]) {
    let mut places = vec![];
    for g in flat.glued {
        let b = BBox::of(g.outer.iter().copied());
        let step = (b.w().max(b.h()) / 60.0).max(1.0);
        let (mut all, mut ink) = (0, 0);
        let mut y = b.min.y + step / 2.0;
        while y < b.max.y {
            let mut x = b.min.x + step / 2.0;
            while x < b.max.x {
                if g.contains(pt(x, y)) {
                    all += 1;
                    ink += usize::from(printed(inks, pt(x, y)));
                }
                x += step;
            }
            y += step;
        }
        // The design goes a little way onto the flap, so that no white shows at the corner.
        if all > 0 && ink * 2 > all {
            places.push(g.outer.clone());
        }
    }
    if !places.is_empty() {
        let text = "The glue flap is printed. Glue holds badly on ink, so leave it white, with only a few millimetres of print past the crease.".into();
        out.findings.push(Finding { kind: Kind::Glue, serious: false, text, places, objects: BTreeSet::new() });
    }
}

// ---- What is on the pages -----------------------------------------------------------------------

fn photo(out: &mut Report, lines: &Lines, id: ObjId, corners: [P2; 4], px: [u32; 2], name: &str) {
    let mid = (corners[0] + corners[2]) * 0.5;
    let (w, h) = (corners[0].dist(corners[1]), corners[1].dist(corners[2]));
    // Shades and patterns are often made of tiny pictures.
    if w < 5.0 || h < 5.0 || px[0] < 16 || px[1] < 16 || !(lines.on_box(mid) || corners.iter().any(|c| lines.on_box(*c))) {
        return;
    }
    let dpi = (f64::from(px[0]) / w).min(f64::from(px[1]) / h) * 25.4;
    if dpi >= SHARP {
        return;
    }
    let what = if name.is_empty() { "A picture in the design".to_string() } else { name.to_string() };
    let text = format!("{what} has {dpi:.0} pixels in an inch. A sharp print needs 300, and 200 at the least.");
    out.findings.push(Finding { kind: Kind::Blurred, serious: dpi < BLURRED, text, places: vec![corners.to_vec()], objects: [id].into() });
}

fn page(out: &mut Report, lines: &Lines, id: ObjId, p: &Picture, place: &Xf, look: &PageLook) {
    let clip: Vec<Poly> = p.master.iter().flat_map(|m| &m.clip).cloned().collect();
    let seen = |q: P2| clip.is_empty() || clip.iter().any(|c| poly::contains(c, q));
    for f in &look.photos {
        let mid = (f.corners[0] + f.corners[2]) * 0.5;
        if seen(mid) {
            photo(out, lines, id, f.corners.map(|q| place.apply(q)), f.px, "");
        }
    }
    let k = place.apply_vec(pt(0.0, 1.0)).len() / p.master.as_ref().map_or(1.0, |m| m.size.y).max(1e-9);
    for t in &look.text {
        let letters: Vec<[P2; 4]> = t.letters.iter().filter(|l| seen((l[0] + l[2]) * 0.5)).map(|l| l.map(|q| place.apply(q))).collect();
        // The page is not square, so its own directions need its size.
        let size = p.master.as_ref().map_or(pt(1.0, 1.0), |m| m.size);
        let up = place.apply_vec(pt(t.up.x / size.x, t.up.y / size.y));
        if !letters.is_empty() {
            out.lines.push(Line { text: t.text.trim().to_string(), letters, size: t.size * k, up: up * (1.0 / up.len().max(1e-9)), object: id });
        }
    }
    let codes = look.codes.iter().filter(|c| seen((c[0] + c[2]) * 0.5));
    for c in codes.map(|c| c.map(|q| place.apply(q))) {
        place_of_code(out, lines, id, &c, "barcode");
    }
    let thin: Vec<Poly> = look.thin.iter().map(|t| place.apply(t.0)).filter(|q| lines.on_box(*q)).map(|q| around(q, 2.0)).collect();
    if !thin.is_empty() {
        let n = thin.len();
        let text = if n == 1 {
            "1 line is thinner than 0.25 pt and may not print".to_string()
        } else {
            format!("{n} lines are thinner than 0.25 pt and may not print")
        };
        out.findings.push(Finding { kind: Kind::Thin, serious: false, text, places: thin, objects: [id].into() });
    }
}

fn around(q: P2, r: f64) -> Poly {
    vec![q + pt(-r, -r), q + pt(r, -r), q + pt(r, r), q + pt(-r, r)]
}

/// Text that was written in this program.
fn own_text(id: ObjId, at: P2, height: f64, angle: f64, text: &str) -> Vec<Line> {
    let turn = Xf::rotate(angle);
    let up = turn.apply_vec(pt(0.0, 1.0));
    // Letters are measured by their capitals, about 0.7 of the size of a font.
    let size = height / 0.7 / 25.4 * 72.0;
    let rows = text.lines().enumerate().filter(|(_, t)| !t.trim().is_empty());
    rows.filter_map(|(i, t)| {
        let shift = turn.apply_vec(pt(0.0, -(i as f64) * height * tayya_text::LINE_STEP));
        let curves = tayya_text::outlines(t, at + shift, height, angle, false);
        let letters = curves.iter().map(|l| l.iter().fold(BBox::EMPTY, |b, c| b.union(c.bbox()))).filter(|b| !b.is_empty());
        let letters: Vec<[P2; 4]> = letters.map(|b| [b.min, pt(b.max.x, b.min.y), b.max, pt(b.min.x, b.max.y)]).collect();
        (!letters.is_empty()).then(|| Line { text: t.trim().into(), letters, size, up, object: id })
    })
    .collect()
}

/// The box around a line of text, turned like the text.
fn around_line(t: &Line) -> Poly {
    let (up, along) = (t.up, pt(t.up.y, -t.up.x));
    let b = BBox::of(t.letters.iter().flatten().map(|q| pt(q.dot(along), q.dot(up)))).grow(0.8);
    [b.min, pt(b.max.x, b.min.y), b.max, pt(b.min.x, b.max.y)].iter().map(|q| along * q.x + up * q.y).collect()
}

impl Line {
    pub fn place(&self) -> Poly {
        around_line(self)
    }
}

fn short(text: &str) -> String {
    let words: String = text.chars().take(28).collect();
    if words.len() < text.len() {
        format!("{}…", words.trim_end())
    } else {
        words
    }
}

fn texts(out: &mut Report, lines: &Lines) {
    let mut found: Vec<Finding> = vec![];
    let (mut small, mut least) = (vec![], f64::INFINITY);
    let mut small_in = BTreeSet::new();
    let mut listed = [0usize; 3];
    for t in &out.lines {
        let (on, off): (Vec<&[P2; 4]>, Vec<&[P2; 4]>) = t.letters.iter().partition(|l| lines.on_box((l[0] + l[2]) * 0.5));
        // Notes beside the box are no part of the design.
        if on.is_empty() {
            continue;
        }
        let area = vec![around_line(t)];
        let mut say = |which: usize, kind: Kind, serious: bool, text: String, places: Vec<Poly>| {
            listed[which] += 1;
            if listed[which] <= MOST_LISTED {
                found.push(Finding { kind, serious, text, places, objects: [t.object].into() });
            }
        };
        let name = short(&t.text);
        let near = on.iter().map(|l| nearest(&lines.cuts, &l[..])).fold(f64::INFINITY, f64::min);
        let folded: Vec<Poly> =
            on.iter().filter(|l| nearest(&lines.folds, &l[..]) < 0.01).map(|l| around_line(&Line { letters: vec![**l], ..t.clone() })).collect();
        if !off.is_empty() || near < 0.01 {
            say(0, Kind::TextCut, true, format!("The cut goes through this text: {name}"), area.clone());
        } else if near < SAFE - 0.05 {
            say(1, Kind::TextNearCut, false, format!("This text is {near:.1} mm from a cut and needs {SAFE:.0} mm: {name}"), area.clone());
        }
        if !folded.is_empty() {
            say(2, Kind::TextOnCrease, false, format!("A crease goes through this text: {name}"), folded);
        }
        if t.size < SMALL - 0.05 {
            small.extend(area);
            small_in.insert(t.object);
            least = least.min(t.size);
        }
    }
    for (n, what) in listed.iter().zip(["The cut goes through {n} more texts", "{n} more texts are too near a cut", "A crease goes through {n} more texts"]) {
        if *n > MOST_LISTED {
            let kind = Kind::TextCut;
            let text = what.replace("{n}", &(n - MOST_LISTED).to_string());
            found.push(Finding { kind, serious: false, text, places: vec![], objects: BTreeSet::new() });
        }
    }
    if !small.is_empty() {
        let text = format!("Small text: the smallest letters have {least:.1} points. Below {SMALL:.0} points they are hard to print and to read.");
        found.push(Finding { kind: Kind::TextSmall, serious: false, text, places: small, objects: small_in });
    }
    out.findings.extend(found);
}

// ---- Codes ----------------------------------------------------------------------------------------

fn code(out: &mut Report, lines: &Lines, id: ObjId, k: &Code) {
    let Ok(Marks::Bars(bars)) = k.marks() else { return };
    let turn = Xf::rotate(-k.angle);
    let b = BBox::of(bars.iter().flatten().map(|p| turn.apply(*p)));
    let back = Xf::rotate(k.angle);
    let corners = [b.min, pt(b.max.x, b.min.y), b.max, pt(b.min.x, b.max.y)].map(|p| back.apply(p));
    let name = if k.kind == CodeKind::Qr { "QR code" } else { "barcode" };
    place_of_code(out, lines, id, &corners, name);
    if k.kind == CodeKind::Ean13 && b.w() < EAN_NARROW - 0.05 {
        let text = format!("The barcode is {:.1} mm wide. Below {EAN_NARROW:.0} mm many scanners can't read it.", b.w());
        out.findings.push(Finding { kind: Kind::Code, serious: false, text, places: vec![corners.to_vec()], objects: [id].into() });
    }
}

fn place_of_code(out: &mut Report, lines: &Lines, id: ObjId, corners: &[P2; 4], name: &str) {
    if !corners.iter().any(|c| lines.on_box(*c)) {
        return;
    }
    let mut say = |serious: bool, text: String| {
        out.findings.push(Finding { kind: Kind::Code, serious, text, places: vec![corners.to_vec()], objects: [id].into() });
    };
    let (fold, cut) = (nearest(&lines.folds, corners), nearest(&lines.cuts, corners));
    if fold < 0.01 {
        say(true, format!("A crease goes through the {name}, so it can't be scanned"));
    }
    if cut < 0.01 || !corners.iter().all(|c| lines.on_box(*c)) {
        say(true, format!("A cut goes through the {name}, so it can't be scanned"));
    } else if cut.min(fold) < SAFE - 0.05 && fold > 0.01 {
        say(false, format!("The {name} is {:.1} mm from the edge of its side and needs {SAFE:.0} mm of free room", cut.min(fold)));
    }
}
