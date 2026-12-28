//! What is on a printed page: its lines of text, its pictures and its inks. The print check reads it.

use crate::art::context_for;
use crate::pdf_file::{Dict, File, Lexer, Obj};
use crate::pdf_in::{first_page, inherited};
use hayro::{
    hayro_interpret::{
        font::{Glyph, GlyphRun},
        interpret_page, BlendMode, ClipPath, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache, SoftMask, TransformExt,
    },
    hayro_syntax, kurbo,
    kurbo::{Affine, Shape},
};
use std::collections::{BTreeSet, HashSet};
use tayya_geom::{pt, P2};

/// Everything is in the unit square of the page, with (0, 0) at its lower left corner.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageLook {
    pub text: Vec<TextLine>,
    pub photos: Vec<Photo>,
    /// Lines that are drawn thinner than a press can print: a point on each and its width in mm.
    pub thin: Vec<(P2, f64)>,
    pub inks: Inks,
    /// The corners of what looks like a barcode: many thin bars side by side.
    pub codes: Vec<[P2; 4]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextLine {
    pub text: String,
    /// The box around each letter.
    pub letters: Vec<[P2; 4]>,
    /// Size of the letters in points, as a design program shows it.
    pub size: f64,
    /// The way up of the letters.
    pub up: P2,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Photo {
    pub corners: [P2; 4],
    pub px: [u32; 2],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inks {
    /// Inks with a name of their own.
    pub spot: Vec<String>,
    pub cmyk: bool,
    pub rgb: bool,
}

/// Lines below this width in mm are too thin (0.25 pt).
const THIN: f64 = 0.088;

/// Reads the first page of a PDF. `size` is the size of the page in mm.
pub fn read(pdf: &[u8], size: P2) -> PageLook {
    // Files come from anywhere, and a broken one must not take the program down.
    let mut look = std::panic::catch_unwind(|| draw(pdf, size)).ok().flatten().unwrap_or_default();
    look.inks = std::panic::catch_unwind(|| inks(pdf)).ok().flatten().unwrap_or_default();
    look
}

fn draw(pdf: &[u8], size: P2) -> Option<PageLook> {
    let pdf = hayro_syntax::Pdf::new(pdf.to_vec()).ok()?;
    let page = pdf.pages().first()?;
    let (w, h) = page.render_dimensions();
    let turn = page.initial_transform(true).to_kurbo();
    let cache = InterpreterCache::new();
    let mut context = context_for(page, &cache, turn, f64::from(w), f64::from(h));
    let mut seen = Seen { w: f64::from(w), h: f64::from(h), mm: size.x / f64::from(w), look: PageLook::default(), last: None, bars: vec![] };
    interpret_page(page, &mut context, &mut seen);
    seen.find_codes();
    Some(seen.look)
}

struct Seen {
    w: f64,
    h: f64,
    /// Millimetres in one unit of the page.
    mm: f64,
    look: PageLook,
    /// Where the last run of letters ended, to put pieces of a line together again.
    last: Option<(kurbo::Point, kurbo::Vec2)>,
    /// Thin upright and level bars that are filled, on the page.
    bars: Vec<kurbo::Rect>,
}

/// Bars that a barcode has at the least. The shortest usual kind has 22.
const FEWEST_BARS: usize = 20;

impl Seen {
    fn unit(&self, p: kurbo::Point) -> P2 {
        pt(p.x / self.w, 1.0 - p.y / self.h)
    }

    fn bar(&mut self, r: kurbo::Rect) {
        let (thin, long) = (r.width().min(r.height()) * self.mm, r.width().max(r.height()) * self.mm);
        if thin < 2.5 && (4.0..80.0).contains(&long) && long > 4.0 * thin && self.bars.len() < 20_000 {
            self.bars.push(r);
        }
    }

    /// Puts bars that stand side by side together.
    fn find_codes(&mut self) {
        let most = 4.0 / self.mm;
        for upright in [true, false] {
            // Turned so that every bar is upright.
            let turn = |r: &kurbo::Rect| if upright { *r } else { kurbo::Rect::new(r.y0, r.x0, r.y1, r.x1) };
            let mut left: Vec<kurbo::Rect> = self.bars.iter().filter(|r| (r.height() > r.width()) == upright).map(turn).collect();
            left.sort_by(|a, b| a.x0.total_cmp(&b.x0));
            while let Some(first) = left.first().copied() {
                let (mut group, mut rest, mut end) = (vec![first], vec![], first.x1);
                for r in left.drain(1..) {
                    let shared = r.y1.min(first.y1) - r.y0.max(first.y0);
                    if shared > 0.7 * r.height().max(first.height()) && r.x0 - end < most {
                        end = end.max(r.x1);
                        group.push(r);
                    } else {
                        rest.push(r);
                    }
                }
                left = rest;
                if group.len() >= FEWEST_BARS {
                    let all = group.iter().fold(first, |a, b| a.union(*b));
                    let c = self.corners(Affine::IDENTITY, turn(&all));
                    self.look.codes.push(c);
                }
            }
        }
    }

    fn corners(&self, m: Affine, r: kurbo::Rect) -> [P2; 4] {
        [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)].map(|c| self.unit(m * kurbo::Point::from(c)))
    }
}

impl<'a> Device<'a> for Seen {
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, mode: &DrawMode) {
        if matches!(mode, DrawMode::Invisible) {
            return;
        }
        let (mut letters, mut text, mut size) = (vec![], String::new(), 0.0f64);
        let (mut start, mut end, mut up) = (None, kurbo::Point::ZERO, kurbo::Vec2::ZERO);
        for g in run.glyphs() {
            let Glyph::Outline(shape) = &**g else { continue };
            let m = props.transform * g.transform();
            let r = shape.outline().bounding_box();
            if let Some(c) = g.as_unicode() {
                match c {
                    hayro::hayro_interpret::hayro_cmap::BfString::Char(c) => text.push(c),
                    hayro::hayro_interpret::hayro_cmap::BfString::String(s) => text.push_str(&s),
                }
            }
            // Outlines have a thousand units in the size of the font.
            up = m * kurbo::Point::new(0.0, 1000.0) - m * kurbo::Point::ZERO;
            size = size.max(up.hypot() * self.mm / 25.4 * 72.0);
            start.get_or_insert(m * kurbo::Point::ZERO);
            if r.area() > 0.0 {
                letters.push(self.corners(m, r));
                end = m * kurbo::Point::new(r.x1, 0.0);
            }
        }
        let Some(start) = start.filter(|_| !letters.is_empty()) else { return };
        let high = up.hypot().max(1e-9);
        let way = P2 { x: up.x / high, y: -up.y / high };
        // Programs often write a line in many pieces. A piece that goes on where the last one ended belongs to it.
        let goes_on = self.last.is_some_and(|(at, was)| {
            let step = start - at;
            (was - up).hypot() < 0.05 * high && step.dot(up).abs() / high < 0.1 * high && step.hypot() < 0.8 * high
        });
        self.last = Some((end, up));
        match self.look.text.last_mut().filter(|_| goes_on) {
            Some(line) => {
                line.text += &text;
                line.letters.extend(letters);
            }
            None => self.look.text.push(TextLine { text, letters, size, up: way }),
        }
    }

    fn draw_image(&mut self, image: Image<'a, '_>, props: ImageDrawProps<'a>) {
        let px = [image.width(), image.height()];
        let corners = self.corners(props.transform, kurbo::Rect::new(0.0, 0.0, f64::from(px[0]), f64::from(px[1])));
        self.look.photos.push(Photo { corners, px });
    }

    fn draw_path(&mut self, path: &kurbo::BezPath, props: DrawProps<'a>, mode: &DrawMode) {
        let [a, b, c, d, ..] = props.transform.as_coeffs();
        let straight = (b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0);
        let line = match mode {
            // All bars of a code are often one path.
            DrawMode::Fill(_) if straight => {
                let mut part = kurbo::BezPath::new();
                for e in path.elements() {
                    if matches!(e, kurbo::PathEl::MoveTo(_)) && !part.is_empty() {
                        self.bar(props.transform.transform_rect_bbox(part.bounding_box()));
                        part = kurbo::BezPath::new();
                    }
                    part.push(*e);
                }
                if !part.is_empty() {
                    self.bar(props.transform.transform_rect_bbox(part.bounding_box()));
                }
                return;
            }
            DrawMode::Stroke(line) | DrawMode::FillAndStroke(_, line) => line,
            _ => return,
        };
        // A bar can be a thick line too.
        if let (true, [kurbo::PathEl::MoveTo(p), kurbo::PathEl::LineTo(q)]) = (straight, path.elements()) {
            let r = kurbo::Rect::from_points(*p, *q);
            let half = f64::from(line.line_width) / 2.0;
            let r = if r.width() < r.height() { r.inflate(half, 0.0) } else { r.inflate(0.0, half) };
            self.bar(props.transform.transform_rect_bbox(r));
        }
        let wide = f64::from(line.line_width) * (a * d - b * c).abs().sqrt() * self.mm;
        if wide < THIN && self.look.thin.len() < 500 {
            if let Some(p) = path.segments().next() {
                let at = self.unit(props.transform * kurbo::ParamCurve::eval(&p, 0.5));
                self.look.thin.push((at, wide));
            }
        }
    }
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode, _: bool, _: bool) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

// ---- Inks -------------------------------------------------------------------------------------

/// Things that are read before giving up on a page that never ends.
const MOST_THINGS: usize = 20_000;

fn inks(pdf: &[u8]) -> Option<Inks> {
    let mut file = File::open(pdf).ok()?;
    let root = file.root();
    let (page, _) = first_page(&mut file, &root)?;
    let mut all = Collect { file, seen: HashSet::new(), names: BTreeSet::new(), out: Inks::default(), left: MOST_THINGS };
    let resources = inherited(&mut all.file, &page, "Resources").dict();
    let contents = all.file.entry(&page, "Contents");
    for part in if let Obj::List(l) = &contents { l.clone() } else { vec![contents] } {
        let part = all.file.get(&part);
        all.code(&part);
    }
    all.resources(&resources);
    // The four colours of the press have names too.
    let usual = |n: &String| ["Cyan", "Magenta", "Yellow", "Black"].contains(&n.as_str());
    all.out.cmyk |= all.names.iter().any(usual);
    all.out.spot = all.names.into_iter().filter(|n| !usual(n) && n != "All" && n != "None").collect();
    Some(all.out)
}

struct Collect<'a> {
    file: File<'a>,
    seen: HashSet<u32>,
    names: BTreeSet<String>,
    out: Inks,
    left: usize,
}

impl Collect<'_> {
    fn resources(&mut self, d: &Dict) {
        for (kind, pictures) in [("ColorSpace", false), ("XObject", true), ("Pattern", true), ("Shading", true)] {
            let list = self.file.entry(d, kind).dict();
            for (_, o) in list.iter() {
                if self.left == 0 {
                    return;
                }
                self.left -= 1;
                if let Obj::Ref(n) = o {
                    if !self.seen.insert(*n) {
                        continue;
                    }
                }
                let o = self.file.get(o);
                if pictures {
                    self.thing(&o);
                } else {
                    self.space(&o, 0);
                }
            }
        }
    }

    /// A picture, a drawing inside the drawing, a pattern or a gradient.
    fn thing(&mut self, o: &Obj) {
        let d = o.dict();
        let space = self.file.entry(&d, "ColorSpace");
        if space != Obj::Null {
            self.space(&space, 0);
        }
        let shading = self.file.entry(&d, "Shading");
        if shading != Obj::Null {
            self.thing(&shading);
        }
        if self.file.entry(&d, "Subtype").name() == "Form" || self.file.entry(&d, "PatternType").num() == Some(1.0) {
            self.code(o);
            let own = self.file.entry(&d, "Resources").dict();
            self.resources(&own);
        }
    }

    /// Colours that are written right into the drawing.
    fn code(&mut self, o: &Obj) {
        let code = self.file.unpack(o);
        let mut x = Lexer::new(&code, 0);
        let mut last: Option<Obj> = None;
        while let Some(w) = x.next() {
            if let Obj::Word(op) = &w {
                match (op.as_str(), &last) {
                    ("rg" | "RG", _) => self.out.rgb = true,
                    ("k" | "K", _) => self.out.cmyk = true,
                    ("cs" | "CS", Some(Obj::Name(n))) if n == "DeviceRGB" => self.out.rgb = true,
                    ("cs" | "CS", Some(Obj::Name(n))) if n == "DeviceCMYK" => self.out.cmyk = true,
                    // The bytes of a small picture are no words.
                    ("BI", _) => crate::pdf_in::skip_inline_picture(&mut x),
                    _ => {}
                }
            }
            last = Some(w);
        }
    }

    fn space(&mut self, o: &Obj, depth: usize) {
        let o = self.file.get(o);
        let list = o.list().to_vec();
        let kind = list.first().map_or_else(|| o.name().to_string(), |k| self.file.get(k).name().to_string());
        match kind.as_str() {
            "DeviceRGB" | "CalRGB" | "Lab" => self.out.rgb = true,
            "DeviceCMYK" => self.out.cmyk = true,
            "ICCBased" if list.len() > 1 => {
                let d = self.file.get(&list[1]).dict();
                match self.file.entry(&d, "N").num() {
                    Some(3.0) => self.out.rgb = true,
                    Some(4.0) => self.out.cmyk = true,
                    _ => {}
                }
            }
            "Separation" | "DeviceN" if list.len() > 1 => {
                let names = self.file.get(&list[1]);
                let all: Vec<String> = if names.list().is_empty() { vec![names.name().into()] } else { names.list().iter().map(|n| n.name().into()).collect() };
                self.names.extend(all.into_iter().filter(|n| !n.is_empty()));
            }
            // Colours by number, and patterns with a colour of their own.
            "Indexed" | "Pattern" if list.len() > 1 && depth < 4 => self.space(&list[1], depth + 1),
            _ => {}
        }
    }
}
