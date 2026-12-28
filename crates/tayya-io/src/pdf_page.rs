//! Takes a page out of a PDF file and puts it into another one, with its text, inks and pictures
//! as they are.

use crate::pdf_file::{Dict, File, Obj};
use crate::pdf_in::{first_page, hidden, inherited, page_transform};
use crate::pdf_out::{deflate, name, num, refs, Pdf};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use tayya_geom::{pt, BBox, Xf};

/// Points in a millimetre.
const PT: f64 = 72.0 / 25.4;
/// Entries that lead away from what is seen on the page, to other pages or to private data of the
/// program that made it.
const LEFT_OUT: &[&str] = &["Parent", "StructParent", "StructParents", "PieceInfo", "Metadata", "LastModified", "OPI"];

/// One page as a file of its own.
pub struct Page {
    pub file: Vec<u8>,
    /// Size in mm, with the bleed.
    pub w: f64,
    pub h: f64,
    /// Where the page is cut after printing, from its lower left corner.
    pub trim: BBox,
    /// Pages in the file that it comes from.
    pub pages: usize,
}

/// The first page of a PDF or Illustrator file, up to its bleed. `scale` is the size of a page
/// unit in mm, when it is not the usual one.
pub fn first(data: &[u8], scale: Option<f64>) -> Result<Page, String> {
    let mut file = File::open(data)?;
    let root = file.root();
    let (page, pages) = first_page(&mut file, &root).ok_or("This PDF has no pages")?;
    let whole = area(&mut file, &page, "MediaBox").ok_or("This PDF has a page without a size")?;
    let crop = area(&mut file, &page, "CropBox").unwrap_or(whole);
    let bleed = area(&mut file, &page, "BleedBox").unwrap_or(crop);
    let shown = both(bleed, whole).unwrap_or(whole);
    let trim = area(&mut file, &page, "TrimBox").and_then(|t| both(t, shown)).unwrap_or(shown);

    let to_mm = page_transform(&mut file, &page, scale);
    let on_page = |b: BBox| BBox::of([to_mm.apply(b.min), to_mm.apply(b.max)]);
    let (seen, trim) = (on_page(shown), on_page(trim));
    let to_corner = to_mm.then(Xf::translate(-seen.min));

    let mut out = Pdf::new();
    let (catalog, tree, info) = (out.reserve(), out.reserve(), out.reserve());
    let form = out.form(&mut file, &root, &page, shown, to_corner.then(Xf::scale(PT, PT)));
    let content = out.stream("", b"/Page Do");
    let only = out.add(&format!(
        "<< /Type /Page /Parent {tree} 0 R /MediaBox [0 0 {} {}] /Contents {content} 0 R /Resources << /XObject << /Page {form} 0 R >> >> >>",
        num(seen.w() * PT),
        num(seen.h() * PT)
    ));
    out.object(tree, &format!("<< /Type /Pages /Count 1 /Kids [{only} 0 R] >>"));
    out.object(info, "<< >>");
    let off = refs(&out.hidden);
    out.object(catalog, &format!("<< /Type /Catalog /Pages {tree} 0 R /OCProperties << /OCGs [{off}] /D << /OFF [{off}] >> >> >>"));
    let trim = BBox { min: trim.min - seen.min, max: trim.max - seen.min };
    Ok(Page { file: out.finish(catalog, info), w: seen.w(), h: seen.h(), trim, pages })
}

fn area(file: &mut File, page: &Rc<Dict>, key: &str) -> Option<BBox> {
    let b = inherited(file, page, key);
    let b: Vec<f64> = b.list().iter().filter_map(|v| file.get(v).num()).collect();
    let [x0, y0, x1, y1] = b[..] else { return None };
    let b = BBox::of([pt(x0, y0), pt(x1, y1)]);
    (b.w() > 1.0 && b.h() > 1.0).then_some(b)
}

fn both(a: BBox, b: BBox) -> Option<BBox> {
    let c = BBox { min: pt(a.min.x.max(b.min.x), a.min.y.max(b.min.y)), max: pt(a.max.x.min(b.max.x), a.max.y.min(b.max.y)) };
    (c.max.x - c.min.x > 1.0 && c.max.y - c.min.y > 1.0).then_some(c)
}

impl Pdf {
    /// A page from another file, squeezed into the unit square as pictures are.
    pub fn page_as_picture(&mut self, data: &[u8]) -> Option<usize> {
        let mut file = File::open(data).ok()?;
        let root = file.root();
        let (page, _) = first_page(&mut file, &root)?;
        let b = area(&mut file, &page, "MediaBox")?;
        let unit = Xf::translate(-b.min).then(Xf::scale(1.0 / b.w(), 1.0 / b.h()));
        Some(self.form(&mut file, &root, &page, b, unit))
    }

    /// What is on a page, as one thing that can be placed. `m` takes page units to its own.
    fn form(&mut self, file: &mut File, root: &Dict, page: &Rc<Dict>, area: BBox, m: Xf) -> usize {
        let contents = file.entry(page, "Contents");
        let parts = if let Obj::List(l) = &contents { l.clone() } else { vec![contents] };
        let mut code = Vec::new();
        for p in &parts {
            let p = file.get(p);
            code.extend(file.unpack(&p));
            code.push(b'\n');
        }
        let resources = inherited(file, page, "Resources");
        let mut copy = Copy { hidden: hidden(file, root), file, done: HashMap::new(), waiting: vec![] };
        let resources = copy.text(self, &resources);
        let group = match page.raw("Group") {
            Obj::Null => String::new(),
            g => format!("/Group {} ", copy.text(self, g)),
        };
        copy.finish(self);
        let [a, b, c, d, e, f] = [m.a, m.b, m.c, m.d, m.e, m.f].map(|v| format!("{v:.12}"));
        let [x0, y0, x1, y1] = [area.min.x, area.min.y, area.max.x, area.max.y].map(num);
        let head = format!(
            "/Type /XObject /Subtype /Form /BBox [{x0} {y0} {x1} {y1}] /Matrix [{a} {b} {c} {d} {e} {f}] {group}/Resources {resources} /Filter /FlateDecode"
        );
        self.stream(&head, &deflate(&code))
    }
}

/// Copies objects and everything that they point to.
struct Copy<'a, 'b> {
    file: &'b mut File<'a>,
    /// Layers that are switched off, by their old numbers.
    hidden: HashSet<u32>,
    /// New number of every object that was met.
    done: HashMap<u32, usize>,
    waiting: Vec<(u32, usize)>,
}

impl Copy<'_, '_> {
    /// An object as it is written, with new numbers for what it points to.
    fn text(&mut self, out: &mut Pdf, o: &Obj) -> String {
        match o {
            Obj::Null => "null".into(),
            Obj::Bool(b) => b.to_string(),
            Obj::Num(v) => v.to_string(),
            Obj::Text(b) => format!("<{}>", b.iter().map(|b| format!("{b:02X}")).collect::<String>()),
            Obj::Name(n) => name(n),
            Obj::List(l) => format!("[{}]", l.iter().map(|o| self.text(out, o)).collect::<Vec<_>>().join(" ")),
            Obj::Dict(d) => format!("<< {}>>", self.entries(out, d, &[])),
            Obj::Ref(n) => {
                let id = *self.done.entry(*n).or_insert_with(|| {
                    let id = out.reserve();
                    self.waiting.push((*n, id));
                    id
                });
                format!("{id} 0 R")
            }
            Obj::Stream(..) | Obj::Word(_) => "null".into(),
        }
    }

    fn entries(&mut self, out: &mut Pdf, d: &Dict, without: &[&str]) -> String {
        let mut list: Vec<(&String, &Obj)> = d.iter().filter(|(k, _)| !LEFT_OUT.contains(&k.as_str()) && !without.contains(&k.as_str())).collect();
        list.sort_by_key(|e| e.0);
        list.into_iter().map(|(k, v)| format!("{} {} ", name(k), self.text(out, v))).collect()
    }

    /// Writes everything that was pointed to.
    fn finish(mut self, out: &mut Pdf) {
        while let Some((old, id)) = self.waiting.pop() {
            let o = self.file.get(&Obj::Ref(old));
            if self.hidden.contains(&old) {
                out.hidden.push(id);
            }
            if let Obj::Stream(d, ..) = &o {
                let head = self.entries(out, d, &["Length"]);
                out.stream_at(id, &head, self.file.packed(&o));
            } else {
                let body = self.text(out, &o);
                out.object(id, &body);
            }
        }
    }
}
