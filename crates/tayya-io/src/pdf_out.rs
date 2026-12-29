//! PDF export: vector lines, one layer and one spot colour for each style, pictures inside.
//! Illustrator opens the same file, so it is used for AI too.

use crate::fit::{chains, is_loop};
use crate::flat::{bounds, cross, number, Group, Item};
use crate::{picture, text, Options};
use flate2::{write::ZlibEncoder, Compression};
use std::collections::HashMap;
use std::io::Write;
use std::sync::Arc;
use tayya_geom::{BBox, Curve, Xf, P2};
use tayya_model::Picture;

/// Points in a millimetre.
const PT: f64 = 72.0 / 25.4;
/// White border around a single drawing, in mm. The trim box still has the exact size of the drawing.
const MARGIN: f64 = 5.0;

/// A single drawing on a page of its own size.
pub fn write_drawing(groups: &[Group], o: &Options) -> Vec<u8> {
    let b = bounds(groups, false);
    let page = b.grow(MARGIN);
    let moved = Xf::translate(-page.min);
    let (w, h) = (page.w(), page.h());
    write(&[PageData { w, h, groups, m: moved, trim: Some(BBox { min: moved.apply(b.min), max: moved.apply(b.max) }) }], o)
}

/// Pages with their size in mm and everything already in place on them.
pub fn write_pages(pages: &[(f64, f64, Vec<Group>)], o: &Options) -> Vec<u8> {
    let list: Vec<PageData> = pages.iter().map(|(w, h, groups)| PageData { w: *w, h: *h, groups, m: Xf::ID, trim: None }).collect();
    write(&list, o)
}

struct PageData<'a> {
    w: f64,
    h: f64,
    groups: &'a [Group],
    m: Xf,
    trim: Option<BBox>,
}

/// Object numbers of the layer and the colour of one style.
#[derive(Clone, Copy)]
struct Ink {
    layer: usize,
    color: usize,
}

pub(crate) struct Pdf {
    out: Vec<u8>,
    /// Where each object starts. Number 1 is the first.
    at: Vec<usize>,
    inks: Vec<(String, [u8; 3], bool, Ink)>,
    pictures: HashMap<*const Vec<u8>, Option<usize>>,
    /// Layers that were switched off in pages that were put in.
    pub hidden: Vec<usize>,
}

fn write(pages: &[PageData], o: &Options) -> Vec<u8> {
    let mut p = Pdf::new();
    let (catalog, tree, info, overprint) = (p.reserve(), p.reserve(), p.reserve(), p.reserve());
    p.object(overprint, "<< /Type /ExtGState /OP true /op true /OPM 1 >>");
    let mut kids = Vec::new();
    for page in pages {
        kids.push(p.page(page, tree, overprint));
    }
    let kids: Vec<String> = kids.iter().map(|k| format!("{k} 0 R")).collect();
    p.object(tree, &format!("<< /Type /Pages /Count {} /Kids [{}] >>", kids.len(), kids.join(" ")));
    p.object(info, &format!("<< /Title {} /Producer (Afifi's Packaging Suite) >>", string(&o.title)));
    let own: Vec<usize> = p.inks.iter().map(|i| i.3.layer).collect();
    let off: Vec<usize> = p.inks.iter().filter(|i| i.2).map(|i| i.3.layer).chain(p.hidden.iter().copied()).collect();
    let layers = format!("<< /OCGs [{} {}] /D << /Order [{}] /OFF [{}] /ListMode /VisiblePages >> >>", refs(&own), refs(&p.hidden), refs(&own), refs(&off));
    p.object(catalog, &format!("<< /Type /Catalog /Pages {tree} 0 R /OCProperties {layers} /PageMode /UseOC >>"));
    p.finish(catalog, info)
}

pub(crate) fn refs(list: &[usize]) -> String {
    list.iter().map(|n| format!("{n} 0 R")).collect::<Vec<_>>().join(" ")
}

/// Text for titles and layer names; other letters than ASCII are written as UTF-16.
pub(crate) fn string(s: &str) -> String {
    if s.is_ascii() {
        let safe: String = s.chars().filter(|c| !c.is_control()).collect();
        format!("({})", safe.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)"))
    } else {
        format!("<FEFF{}>", s.encode_utf16().map(|u| format!("{u:04X}")).collect::<String>())
    }
}

/// A PDF name such as `/Half#20Cutting`.
pub(crate) fn name(s: &str) -> String {
    s.bytes().fold(
        String::from("/"),
        |n, b| if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' { n + &(b as char).to_string() } else { n + &format!("#{b:02X}") },
    )
}

pub(crate) fn deflate(d: &[u8]) -> Vec<u8> {
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    // Writing to memory can't fail.
    let _ = z.write_all(d);
    z.finish().unwrap_or_default()
}

impl Pdf {
    pub fn new() -> Pdf {
        Pdf { out: b"%PDF-1.6\n%\xE2\xE3\xCF\xD3\n".to_vec(), at: vec![], inks: vec![], pictures: HashMap::new(), hidden: vec![] }
    }
    pub fn reserve(&mut self) -> usize {
        self.at.push(0);
        self.at.len()
    }
    pub fn object(&mut self, id: usize, body: &str) {
        self.at[id - 1] = self.out.len();
        self.out.extend(format!("{id} 0 obj\n{body}\nendobj\n").bytes());
    }
    pub fn add(&mut self, body: &str) -> usize {
        let id = self.reserve();
        self.object(id, body);
        id
    }
    /// `dict` is what stands between the brackets, without the length.
    pub fn stream(&mut self, dict: &str, data: &[u8]) -> usize {
        let id = self.reserve();
        self.stream_at(id, dict, data);
        id
    }
    pub fn stream_at(&mut self, id: usize, dict: &str, data: &[u8]) {
        self.at[id - 1] = self.out.len();
        self.out.extend(format!("{id} 0 obj\n<< {dict} /Length {} >>\nstream\n", data.len()).bytes());
        self.out.extend_from_slice(data);
        self.out.extend_from_slice(b"\nendstream\nendobj\n");
    }

    pub fn finish(mut self, catalog: usize, info: usize) -> Vec<u8> {
        let start = self.out.len();
        let n = self.at.len() + 1;
        let _ = write!(self.out, "xref\n0 {n}\n0000000000 65535 f \n");
        for a in std::mem::take(&mut self.at) {
            let _ = writeln!(self.out, "{a:010} 00000 n ");
        }
        let _ = write!(self.out, "trailer\n<< /Size {n} /Root {catalog} 0 R /Info {info} 0 R >>\nstartxref\n{start}\n%%EOF\n");
        self.out
    }

    /// The same style on another page shares its layer and its ink.
    fn ink(&mut self, g: &Group) -> Ink {
        if let Some(i) = self.inks.iter().find(|i| i.0 == g.name && i.1 == g.color) {
            return i.3;
        }
        let layer = self.add(&format!("<< /Type /OCG /Name {} >>", string(&g.name)));
        let [r, gr, b] = g.color.map(|c| number(f64::from(c) / 255.0, 4));
        let color = self.add(&format!("[/Separation {} /DeviceRGB << /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [{r} {gr} {b}] /N 1 >>]", name(&g.name)));
        self.inks.push((g.name.clone(), g.color, g.is_back, Ink { layer, color }));
        Ink { layer, color }
    }

    fn page(&mut self, page: &PageData, tree: usize, overprint: usize) -> usize {
        let m = page.m.then(Xf::scale(PT, PT));
        let mut c = String::from("1 J 1 j\n");
        let (mut layers, mut colors, mut images) = (String::new(), String::new(), String::new());
        for (i, g) in page.groups.iter().enumerate() {
            let ink = self.ink(g);
            layers += &format!("/L{i} {} 0 R ", ink.layer);
            colors += &format!("/C{i} {} 0 R ", ink.color);
            c += &format!("/OC /L{i} BDC\nq\n");
            if !g.is_artwork {
                // Lines print on top of the artwork instead of leaving a white gap in it.
                c += "/Over gs\n";
            }
            // Codes are plain black, everything else is in the ink named after its style.
            c += &if g.is_artwork { "0 g 0 G\n".to_string() } else { format!("/C{i} CS 1 SCN /C{i} cs 1 scn\n") };
            c += &format!("{} w [{}] 0 d\n", number(g.width * PT, 4), g.dash.iter().map(|d| number(d * PT, 4)).collect::<Vec<_>>().join(" "));
            if !g.dash.is_empty() {
                c += "0 J\n";
            }
            for (k, item) in g.items.iter().enumerate() {
                match item {
                    Item::Line(_) => {}
                    Item::Point(p) => cross(*p).iter().for_each(|l| c += &(path(&[*l], &m) + "S\n")),
                    Item::Fill(loops) => c += &fill(loops, &m),
                    Item::Text { at, height, angle, text, centered } => c += &fill(&text::outlines(text, *at, *height, *angle, *centered), &m),
                    Item::Picture(p) => {
                        if let Some(id) = self.picture(p) {
                            images += &format!("/P{i}x{k} {id} 0 R ");
                            let part = p.master.as_ref().map_or(Xf::ID, |m| m.place);
                            let t = part.then(p.place).then(m);
                            let clip = p.master.iter().flat_map(|m| &m.clip).map(|a| outline(a, &t)).collect::<String>();
                            let clip = if clip.is_empty() { clip } else { clip + "W n " };
                            c += &format!("q {clip}{} {} {} {} {} {} cm /P{i}x{k} Do Q\n", num(t.a), num(t.b), num(t.c), num(t.d), num(t.e), num(t.f));
                        }
                    }
                }
            }
            let lines: Vec<Curve> = g.lines().copied().collect();
            for chain in chains(&lines, 1e-4) {
                c += &path(&chain, &m);
                c += if is_loop(&chain, 1e-4) { "s\n" } else { "S\n" };
            }
            c += "Q\nEMC\n";
        }
        let content = self.stream("/Filter /FlateDecode", &deflate(c.as_bytes()));
        let trim =
            page.trim.map_or(String::new(), |b| format!("/TrimBox [{} {} {} {}] ", num(b.min.x * PT), num(b.min.y * PT), num(b.max.x * PT), num(b.max.y * PT)));
        self.add(&format!(
            "<< /Type /Page /Parent {tree} 0 R /MediaBox [0 0 {} {}] {trim}/Contents {content} 0 R /Resources << /ExtGState << /Over {overprint} 0 R >> \
             /Properties << {layers}>> /ColorSpace << {colors}>> /XObject << {images}>> >> >>",
            num(page.w * PT),
            num(page.h * PT)
        ))
    }

    /// Puts a picture into the file once, however often it is used.
    fn picture(&mut self, p: &Picture) -> Option<usize> {
        let key = Arc::as_ptr(p.master.as_ref().map_or(&p.file, |m| &m.file));
        if let Some(id) = self.pictures.get(&key) {
            return *id;
        }
        let page = p.master.as_ref().and_then(|m| self.page_as_picture(&m.file));
        let id = page.or_else(|| self.new_picture(p));
        self.pictures.insert(key, id);
        id
    }
    fn new_picture(&mut self, p: &Picture) -> Option<usize> {
        if let Some(j) = picture::jpeg_info(&p.file) {
            let space = match j.channels {
                1 => "/DeviceGray",
                3 => "/DeviceRGB",
                _ => "/DeviceCMYK",
            };
            let turned = if j.inverted { " /Decode [1 0 1 0 1 0 1 0]" } else { "" };
            let dict =
                format!("/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace {space} /BitsPerComponent 8 /Filter /DCTDecode{turned}", j.w, j.h);
            return Some(self.stream(&dict, &p.file));
        }
        let img = picture::pixels(p)?;
        let (w, h) = img.dimensions();
        let head = format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /BitsPerComponent 8 /Filter /FlateDecode");
        let mut mask = String::new();
        if img.pixels().any(|c| c.0[3] < 255) {
            let alpha: Vec<u8> = img.pixels().map(|c| c.0[3]).collect();
            mask = format!(" /SMask {} 0 R", self.stream(&format!("{head} /ColorSpace /DeviceGray"), &deflate(&alpha)));
        }
        let rgb: Vec<u8> = img.pixels().flat_map(|c| [c.0[0], c.0[1], c.0[2]]).collect();
        Some(self.stream(&format!("{head} /ColorSpace /DeviceRGB{mask}"), &deflate(&rgb)))
    }
}

pub(crate) fn num(v: f64) -> String {
    number(v, 5)
}

fn outline(points: &[P2], m: &Xf) -> String {
    let list: Vec<String> = points.iter().map(|p| xy(*p, m)).collect();
    format!("{} m {} l h ", list[0], list[1..].join(" l "))
}

fn xy(p: P2, m: &Xf) -> String {
    let q = m.apply(p);
    format!("{} {}", num(q.x), num(q.y))
}

/// Path operators for curves that follow each other. PostScript uses the same letters in `eps_out`.
pub fn path(chain: &[Curve], m: &Xf) -> String {
    let mut s = format!("{} m\n", xy(chain[0].start(), m));
    for c in chain {
        match c {
            Curve::Line { b, .. } => s += &format!("{} l\n", xy(*b, m)),
            _ => {
                for b in c.to_beziers() {
                    if let Curve::Bezier { p } = b {
                        s += &format!("{} {} {} c\n", xy(p[1], m), xy(p[2], m), xy(p[3], m));
                    }
                }
            }
        }
    }
    s
}

/// Closed outlines filled in one go. Loops turning the other way are holes.
pub fn fill(loops: &[Vec<Curve>], m: &Xf) -> String {
    if loops.is_empty() {
        return String::new();
    }
    loops.iter().map(|l| path(l, m) + "h\n").collect::<String>() + "f\n"
}
