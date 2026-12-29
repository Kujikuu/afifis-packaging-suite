//! Print drawings: the drawing on a sheet of paper with a frame, a title block,
//! the parameter table and the line legend.

use std::sync::{Arc, OnceLock};
use tayya_geom::{pt, region::rect_curves, BBox, Curve, Xf, P2};
use tayya_model::{expr::show, style, Evaluated, Geom, Layer, Material, Object, Picture, Print, Project, StyleId};

pub const PAPERS: &[(&str, f64, f64)] = &[
    ("A4", 210.0, 297.0),
    ("A3", 297.0, 420.0),
    ("A2", 420.0, 594.0),
    ("A1", 594.0, 841.0),
    ("A0", 841.0, 1189.0),
    ("Letter", 215.9, 279.4),
    ("Tabloid", 279.4, 431.8),
];

pub struct Made {
    pub w: f64,
    pub h: f64,
    pub objects: Vec<Object>,
}

pub const EDGE: f64 = 8.0;
const ROW: f64 = 6.0;
const BLOCK: (f64, f64) = (178.0, 30.0);

/// Width of the place for the logo in the title block, and of the logo itself.
const MAKER: f64 = 30.0;
const LOGO_W: f64 = 22.0;
const LOGO_PX: [u32; 2] = [1200, 822];

fn logo(place: Xf) -> Picture {
    static FILE: OnceLock<Arc<Vec<u8>>> = OnceLock::new();
    let file = FILE.get_or_init(|| Arc::new(include_bytes!("../assets/logo/afifi-icon-black.png").to_vec())).clone();
    Picture { name: "logo".into(), file, px: LOGO_PX, place, back_side: false, master: None }
}

pub struct Sheet {
    pub out: Vec<Object>,
}

impl Sheet {
    pub fn new() -> Sheet {
        Sheet { out: vec![] }
    }
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        for c in rect_curves(x, y, w, h) {
            self.add(style::ANNOTATION, Geom::Curve(c));
        }
    }
    pub fn text(&mut self, at: P2, height: f64, text: &str) {
        if !text.trim().is_empty() {
            self.add(style::ANNOTATION, Geom::Text { at, height, angle: 0.0, text: text.into() });
        }
    }
    fn add(&mut self, style: StyleId, geom: Geom) {
        self.out.push(Object { id: 0, style, layer: Layer::Annotation, geom, fold: None, hidden: false });
    }
    /// A small label with its value below, as in the title block.
    fn cell(&mut self, x: f64, y: f64, w: f64, h: f64, label: &str, value: &str) {
        self.rect(x, y, w, h);
        self.text(pt(x + 1.5, y + h - 3.2), 2.2, label);
        let size = fitting(value, w - 3.0, 3.6);
        self.text(pt(x + 1.5, y + 2.0), size, value);
    }
}

fn width(text: &str, size: f64) -> f64 {
    tayya_text::width(text, size)
}

/// The biggest size up to `size` at which the text still fits.
fn fitting(text: &str, room: f64, size: f64) -> f64 {
    let w = width(text, 10.0) / 10.0;
    if w * size > room && w > 0.0 {
        (room / w).max(1.2)
    } else {
        size
    }
}

pub fn paper_size(p: &Print) -> (f64, f64) {
    let (_, w, h) = PAPERS.iter().find(|x| x.0 == p.paper).unwrap_or(&PAPERS[0]);
    if p.landscape {
        (*h, *w)
    } else {
        (*w, *h)
    }
}

/// Border of a page that is glued to its neighbours. Most printers can't print closer to the edge.
const GLUED: f64 = 12.0;

/// A big drawing in its real size on many small pages. Lines run on into the border, so that the
/// pages can be laid on each other, and thin lines show where to cut.
pub fn tiles(objects: &[Object], paper: &str, scale: f64) -> Vec<Made> {
    let b = objects.iter().fold(BBox::EMPTY, |b, o| b.union(o.bbox()));
    if b.is_empty() {
        return vec![];
    }
    let (_, w, h) = *PAPERS.iter().find(|x| x.0 == paper).unwrap_or(&PAPERS[0]);
    let count = |w: f64, h: f64| {
        let n = |size: f64, page: f64| ((size * scale - 0.01) / (page - 2.0 * GLUED)).ceil().max(1.0) as usize;
        (n(b.w(), w), n(b.h(), h))
    };
    // Upright or sideways, whichever needs less paper.
    let (up, side) = (count(w, h), count(h, w));
    let ((w, h), (cols, rows)) = if side.0 * side.1 < up.0 * up.1 { ((h, w), side) } else { ((w, h), up) };
    let (sw, sh) = (w - 2.0 * GLUED, h - 2.0 * GLUED);
    let big: Vec<Object> = objects.iter().flat_map(|o| o.transformed(&Xf::scale(scale, scale))).collect();
    let mut out = Vec::new();
    for row in 0..rows {
        for col in 0..cols {
            let low = pt(b.min.x * scale + sw * col as f64 - GLUED, b.max.y * scale - sh * (row + 1) as f64 - GLUED);
            let page = BBox { min: low, max: low + pt(w, h) };
            let mut s = Sheet::new();
            s.rect(GLUED, GLUED, sw, sh);
            let name = format!("{}{}", char::from(b'A' + (row % 26) as u8), col + 1);
            s.text(pt(GLUED, GLUED * 0.45), 3.0, &format!("{name}, page {} of {}", row * cols + col + 1, rows * cols));
            let shift = Xf::translate(pt(-low.x, -low.y));
            s.out.extend(big.iter().filter(|o| o.bbox().touches(&page)).flat_map(|o| o.transformed(&shift)));
            out.push(Made { w, h, objects: s.out });
        }
    }
    out
}

pub fn compose(project: &Project, p: &Print, objects: &[Object], material: Option<&Material>, values: Option<&Evaluated>) -> Made {
    let (w, h) = paper_size(p);
    let mut s = Sheet::new();
    s.rect(EDGE, EDGE, w - 2.0 * EDGE, h - 2.0 * EDGE);

    let shown: Vec<&Object> = objects.iter().filter(|o| project.is_shown(o) && (p.show_dims || !matches!(o.geom, Geom::Dim(_)))).collect();
    let mut area = shown.iter().fold(BBox::EMPTY, |b, o| b.union(o.bbox()));
    if area.is_empty() {
        area = BBox::of([pt(0.0, 0.0), pt(100.0, 100.0)]);
    }

    // Tables stand in a column on the right.
    let rows: Vec<(String, String)> = match (p.show_table, values) {
        (true, Some(ev)) => project
            .table(p.source)
            .rows
            .iter()
            .zip(&ev.rows)
            .filter(|(r, _)| !r.hidden && r.group == "Main")
            .map(|(r, v)| {
                (
                    r.name.clone(),
                    v.as_ref().map_or("?".into(), |v| {
                        if r.yes_no {
                            if *v != 0.0 {
                                "Yes".into()
                            } else {
                                "No".into()
                            }
                        } else {
                            show(*v, 2)
                        }
                    }),
                )
            })
            .collect(),
        _ => vec![],
    };
    let used: Vec<StyleId> = if p.show_legend {
        project.styles.iter().map(|x| x.id).filter(|id| *id != style::ANNOTATION && shown.iter().any(|o| o.style == *id && o.as_curve().is_some())).collect()
    } else {
        vec![]
    };
    let column = if rows.is_empty() && used.is_empty() { 0.0 } else { 46.0 };
    let block_w = BLOCK.0.min(w - 2.0 * EDGE);

    // The drawing goes in what is left.
    let room = pt(w - 2.0 * EDGE - column - 12.0, h - 2.0 * EDGE - BLOCK.1 - 12.0);
    let scale =
        if p.scale > 0.0 { p.scale } else { nice_scale((room.x / area.w().max(1e-6)).min(room.y / area.h().max(1e-6)) * if p.show_dims { 0.9 } else { 1.0 }) };
    let mid = pt(EDGE + 6.0 + room.x / 2.0, EDGE + BLOCK.1 + 6.0 + room.y / 2.0);
    let place = Xf::translate(-area.center()).then(Xf::scale(scale, scale)).then(Xf::translate(mid));
    for o in shown {
        match &o.geom {
            Geom::Dim(d) => dimension(&mut s, project, d, &place, scale, o.style),
            _ => s.out.extend(o.transformed(&place)),
        }
    }

    let right = w - EDGE;
    let mut y = h - EDGE;
    if !rows.is_empty() {
        for (n, v) in &rows {
            y -= ROW;
            s.rect(right - column, y, column * 0.5, ROW);
            s.rect(right - column * 0.5, y, column * 0.5, ROW);
            s.text(pt(right - column + 1.5, y + 1.8), 3.0, n);
            s.text(pt(right - column * 0.5 + 1.5, y + 1.8), 3.0, v);
        }
        y -= 4.0;
    }
    for id in used {
        y -= ROW;
        s.add(id, Geom::Curve(Curve::line(pt(right - column + 1.5, y + 2.8), pt(right - column + 14.0, y + 2.8))));
        s.text(pt(right - column + 16.5, y + 1.8), 3.0, &project.style(id).name);
    }

    // Title block at the bottom right, with the logo and the name of the program on its left.
    let (y, half) = (EDGE, BLOCK.1 / 3.0);
    s.rect(right - block_w, y, MAKER, BLOCK.1);
    let high = LOGO_W * f64::from(LOGO_PX[1]) / f64::from(LOGO_PX[0]);
    let at = pt(right - block_w + (MAKER - LOGO_W) / 2.0, y + 11.0);
    s.add(style::ANNOTATION, Geom::Picture(logo(Xf::scale(LOGO_W, high).then(Xf::translate(at)))));
    let size = fitting(crate::brand::NAME, MAKER - 3.0, 2.4);
    s.text(pt(right - block_w + (MAKER - width(crate::brand::NAME, size)) / 2.0, y + 5.6), size, crate::brand::NAME);
    let day = today();
    s.text(pt(right - block_w + (MAKER - width(&day, size)) / 2.0, y + 2.0), size, &day);
    let x = right - block_w + MAKER;
    let third = (block_w - MAKER) / 3.0;
    let title = if project.info.title.is_empty() { &project.name } else { &project.info.title };
    let size = area_text(area);
    let board = material.map_or(String::new(), |m| format!("{}, {} mm", m.name, show(m.real_thickness, 2)));
    s.cell(x, y + 2.0 * half, third * 2.0, half, "Title", title);
    s.cell(x + 2.0 * third, y + 2.0 * half, third, half, "Scale", &scale_text(scale));
    s.cell(x, y + half, third, half, "Customer", if p.customer.is_empty() { &project.info.customer } else { &p.customer });
    s.cell(x + third, y + half, third, half, "Material", &board);
    s.cell(x + 2.0 * third, y + half, third, half, "Flat size", &size);
    s.cell(x, y, third, half, "Company", if p.company.is_empty() { &project.info.company } else { &p.company });
    s.cell(x + third, y, third, half, "Job", &p.job);
    s.cell(x + 2.0 * third, y, third, half, "Remarks", &p.remarks);
    Made { w, h, objects: s.out }
}

/// The date as 2026-12-28.
fn today() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs() / 86_400) as i64;
    let (y, m, d) = date(days);
    format!("{y}-{m:02}-{d:02}")
}

/// Year, month and day from the days since 1 January 1970.
fn date(mut days: i64) -> (i64, usize, i64) {
    let leap = |y: i64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let mut y = 1970;
    while days >= 365 + i64::from(leap(y)) {
        days -= 365 + i64::from(leap(y));
        y += 1;
    }
    let months = [31, 28 + i64::from(leap(y)), 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut m = 0;
    while days >= months[m] {
        days -= months[m];
        m += 1;
    }
    (y, m + 1, days + 1)
}

fn area_text(b: BBox) -> String {
    format!("{} × {} mm", show(b.w(), 1), show(b.h(), 1))
}

/// Usual drawing scales, going down from the biggest one that fits.
fn nice_scale(k: f64) -> f64 {
    const S: &[f64] = &[5.0, 2.0, 1.0, 0.5, 0.4, 0.25, 0.2, 0.125, 0.1, 0.05, 0.04, 0.02];
    S.iter().copied().find(|s| *s <= k).unwrap_or(k)
}

pub fn scale_text(k: f64) -> String {
    if k >= 1.0 {
        format!("{} : 1", show(k, 2))
    } else {
        format!("1 : {}", show(1.0 / k, 2))
    }
}

/// Dimensions are drawn as lines and text here, so that they show the true size at any scale.
fn dimension(s: &mut Sheet, project: &Project, d: &tayya_model::Dim, place: &Xf, k: f64, style: StyleId) {
    const TEXT: f64 = 3.0;
    let h = TEXT / k;
    let mut f = d.shape(h);
    let label = tayya_io::dim_text(project, d);
    f.fit_text(width(&label, TEXT) / k, h);
    for (a, b) in &f.lines {
        s.add(style, Geom::Curve(Curve::line(place.apply(*a), place.apply(*b))));
    }
    for c in &f.arcs {
        s.add(style, Geom::Curve(c.transform(place)));
    }
    for (tip, dir) in &f.arrows {
        let (back, side) = (*tip - *dir * (h * 0.8), dir.left() * (h * 0.18));
        let p = [*tip, back + side, back - side].map(|q| place.apply(q));
        for i in 0..3 {
            s.add(style, Geom::Curve(Curve::line(p[i], p[(i + 1) % 3])));
        }
    }
    let start = place.apply(f.text_at) - P2::polar(width(&label, TEXT) / 2.0, f.text_angle);
    s.add(style, Geom::Text { at: start, height: TEXT, angle: f.text_angle, text: label });
}

pub fn new_print(source: u32, wide: bool) -> Print {
    Print {
        source,
        paper: "A4".into(),
        landscape: wide,
        scale: 0.0,
        show_dims: true,
        show_table: true,
        show_legend: true,
        company: String::new(),
        customer: String::new(),
        job: String::new(),
        remarks: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_right() {
        assert_eq!(date(0), (1970, 1, 1));
        assert_eq!(date(11_016), (2000, 2, 29));
        assert_eq!(date(20_815), (2026, 12, 28));
    }

    #[test]
    fn everything_stays_on_the_paper_and_sizes_stay_true() {
        let d = tayya_library::designs().iter().find(|d| d.code == "A20.20.03.01").unwrap();
        let (p, id) = tayya_library::open_design(d, Material::default());
        let ev = p.evaluate(id, &mut Default::default());
        let mut all = ev.objects.clone();
        all.extend(ev.component_dims.iter().cloned());
        for (paper, landscape) in [("A4", false), ("A3", true)] {
            let print = Print { paper: paper.into(), landscape, ..new_print(id, false) };
            let m = compose(&p, &print, &all, Some(&Material::default()), Some(&ev));
            let sheet = BBox::of([pt(0.0, 0.0), pt(m.w, m.h)]);
            assert!(m.objects.iter().all(|o| sheet.contains_box(&o.bbox())), "{paper}");
            let height = p.params.get("H").unwrap().expr.clone();
            assert!(m.objects.iter().any(|o| matches!(&o.geom, Geom::Text { text, .. } if *text == format!("H = {height}"))));
        }
    }

    #[test]
    fn small_pages_together_show_the_whole_drawing() {
        let line = |a: P2, b: P2| Object::curve(style::CUTTING, Curve::line(a, b));
        let box_ = [line(pt(0.0, 0.0), pt(500.0, 0.0)), line(pt(500.0, 0.0), pt(500.0, 300.0))];
        let pages = tiles(&box_, "A4", 1.0);
        // Sideways an A4 page shows 273 x 186 mm, upright 186 x 273 mm.
        assert_eq!((pages.len(), pages[0].w), (4, 297.0));
        // Inside the thin lines every millimetre is on exactly one page.
        let inside = |m: &Made| -> f64 {
            let clip = BBox { min: pt(GLUED, GLUED), max: pt(m.w - GLUED, m.h - GLUED) };
            let lines = m.objects.iter().filter(|o| o.style == style::CUTTING).filter_map(Object::as_curve);
            lines.map(|c| (0..500).filter(|i| clip.contains(c.at((*i as f64 + 0.5) / 500.0))).count() as f64 / 500.0 * c.len()).sum()
        };
        let all: f64 = pages.iter().map(inside).sum();
        assert!((all - 800.0).abs() < 3.0, "{all}");
    }
}
