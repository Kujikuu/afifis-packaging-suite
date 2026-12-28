//! Turns every kind of object into a few simple things that all formats can write,
//! sorted into one group for each style.

use crate::{text, Options};
use tayya_geom::{poly, pt, Curve, Xf, P2};
use tayya_model::{style, Code, Dim, Geom, Layer, Marks, Object, Picture, Process, Project, StyleId};

/// Height of dimension text on paper, in mm.
pub const DIM_TEXT: f64 = 3.0;
/// Width on paper of a line that is one screen pixel wide, in mm.
const PX: f64 = 0.25;

#[derive(Clone, Debug)]
pub enum Item {
    Line(Curve),
    Point(P2),
    /// Closed outlines painted together, with holes where they overlap.
    Fill(Vec<Vec<Curve>>),
    Text {
        at: P2,
        height: f64,
        angle: f64,
        text: String,
        centered: bool,
    },
    Picture(Picture),
}

/// Everything drawn with one style.
#[derive(Clone, Debug)]
pub struct Group {
    pub name: String,
    pub style: StyleId,
    pub process: Process,
    pub color: [u8; 3],
    /// Line width in mm.
    pub width: f64,
    /// Lengths of dashes and gaps in mm. Empty means solid.
    pub dash: Vec<f64>,
    /// Pictures and codes. They lie under all lines.
    pub is_artwork: bool,
    /// Pictures on the inside of the box. They are there, but not shown from the start.
    pub is_back: bool,
    pub rule_pt: f64,
    pub items: Vec<Item>,
}

impl Group {
    pub fn lines(&self) -> impl Iterator<Item = &Curve> {
        self.items.iter().filter_map(|i| if let Item::Line(c) = i { Some(c) } else { None })
    }
}

/// `place` is applied to everything. `value_k` turns measured lengths into real ones.
pub fn groups(project: &Project, objects: &[Object], o: &Options, place: Xf, value_k: f64) -> Vec<Group> {
    let mut art = artwork_group("Artwork", false);
    let mut back = artwork_group("Artwork back side", true);
    let mut styled: Vec<Group> = Vec::new();
    for obj in objects.iter().filter(|x| wanted(project, x, o)) {
        let list = match &obj.geom {
            Geom::Picture(p) if p.back_side => &mut back.items,
            Geom::Picture(_) => &mut art.items,
            Geom::Code(c) if !c.is_braille() => &mut art.items,
            _ => {
                let s = project.style(obj.style);
                let i = styled.iter().position(|g| g.style == s.id).unwrap_or_else(|| {
                    styled.push(Group {
                        name: s.name.clone(),
                        style: s.id,
                        process: s.process,
                        color: s.color,
                        width: f64::from(s.weight).max(0.1) * PX,
                        dash: s.pattern.iter().map(|v| f64::from(*v).max(0.0) * PX).collect(),
                        is_artwork: false,
                        is_back: false,
                        rule_pt: s.rule_pt,
                        items: vec![],
                    });
                    styled.len() - 1
                });
                &mut styled[i].items
            }
        };
        flatten(project, &obj.geom, &place, value_k, list);
    }
    // The first styles are helper lines; cutting and creasing lines go on top of them.
    let order = |g: &Group| project.styles.iter().position(|s| s.id == g.style);
    styled.sort_by_key(order);
    [back, art].into_iter().chain(styled).filter(|g| !g.items.is_empty()).collect()
}

fn artwork_group(name: &str, is_back: bool) -> Group {
    Group {
        name: name.into(),
        style: tayya_model::style::PLOTTING,
        process: Process::Auxiliary,
        color: [0, 0, 0],
        width: PX,
        dash: vec![],
        is_artwork: true,
        is_back,
        rule_pt: 1.0,
        items: vec![],
    }
}

fn wanted(project: &Project, x: &Object, o: &Options) -> bool {
    let is_dim = matches!(x.geom, Geom::Dim(_)) || x.layer == Layer::Dimensions;
    if matches!(&x.geom, Geom::Code(c) if c.is_braille()) {
        return project.is_shown(x) && (o.artwork || o.braille);
    }
    let is_art = matches!(x.geom, Geom::Picture(_) | Geom::Code(_)) || x.layer == Layer::Artwork;
    project.is_shown(x) && (o.dims || !is_dim) && (o.artwork || !is_art)
}

fn flatten(project: &Project, g: &Geom, m: &Xf, value_k: f64, out: &mut Vec<Item>) {
    let size = m.scale_factor();
    match g {
        Geom::Curve(c) if !c.is_empty() => out.extend(c.transform_any(m).into_iter().map(Item::Line)),
        Geom::Curve(_) => {}
        Geom::Point(p) => out.push(Item::Point(m.apply(*p))),
        Geom::Text { at, height, angle, text } => {
            out.push(Item::Text { at: m.apply(*at), height: height * size, angle: angle + m.angle(), text: text.clone(), centered: false });
        }
        Geom::Dim(d) => dimension(project, d, m, value_k, out),
        Geom::Picture(p) => out.push(Item::Picture(Picture { place: p.place.then(*m), ..p.clone() })),
        Geom::Code(c) => code(c, m, out),
        Geom::Hatch { outline, angle_deg, spacing } => out.extend(hatch(outline, *angle_deg, *spacing).iter().map(|c| Item::Line(c.transform(m)))),
    }
}

/// What a dimension says: the measured value, the user's own text, or both when the label is
/// the name of a parameter.
pub fn dim_text(project: &Project, d: &Dim) -> String {
    dim_text_scaled(project, d, 1.0)
}

fn dim_text_scaled(project: &Project, d: &Dim, value_k: f64) -> String {
    let s = d.shape(DIM_TEXT);
    let value = if s.is_angle { format!("{}°", number(s.value, 1)) } else { format!("{}{}", s.prefix, number(s.value * value_k, 2)) };
    let label = d.label.trim();
    if label.is_empty() {
        value
    } else if project.params.rows.iter().any(|p| p.name == label) {
        format!("{label} = {value}")
    } else {
        label.into()
    }
}

/// A number with at most `places` decimals and no zeros at the end.
pub fn number(v: f64, places: usize) -> String {
    let s = format!("{v:.places$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
    if s == "-0" || s.is_empty() {
        "0".into()
    } else {
        s.into()
    }
}

fn dimension(project: &Project, d: &Dim, m: &Xf, value_k: f64, out: &mut Vec<Item>) {
    // Text and arrows keep their size on paper whatever the scale is.
    let h = DIM_TEXT / m.scale_factor();
    let mut s = d.shape(h);
    let label = dim_text_scaled(project, d, value_k);
    s.fit_text(text::width(&label, h), h);
    for (a, b) in &s.lines {
        out.push(Item::Line(Curve::line(m.apply(*a), m.apply(*b))));
    }
    out.extend(s.arcs.iter().map(|c| Item::Line(c.transform(m))));
    for (tip, dir) in &s.arrows {
        let (back, side) = (*tip - *dir * (h * 0.8), dir.left() * (h * 0.16));
        out.push(Item::Fill(vec![polygon(&[*tip, back + side, back - side].map(|p| m.apply(p)))]));
    }
    let mut at = s.text_at;
    if s.is_angle {
        // Text stays level here, so push it out until its box is clear of the arc.
        let u = (at - d_center(d)).unit();
        at = at + pt(u.x * text::width(&label, h) / 2.0, (u.y - 1.0) * h * text::CAPITAL / 2.0);
    }
    let angle = s.text_angle + if m.flips() { 0.0 } else { m.angle() };
    out.push(Item::Text { at: m.apply(at), height: DIM_TEXT, angle, text: label, centered: true });
}

fn d_center(d: &Dim) -> P2 {
    match d.kind {
        tayya_model::DimKind::Angle { center, .. } => center,
        _ => d.place,
    }
}

fn polygon(p: &[P2]) -> Vec<Curve> {
    (0..p.len()).map(|i| Curve::line(p[i], p[(i + 1) % p.len()])).collect()
}

/// A code whose text is wrong shows an empty frame, so the mistake can be seen.
fn code(c: &Code, m: &Xf, out: &mut Vec<Item>) {
    match c.marks() {
        Ok(Marks::Bars(bars)) => out.push(Item::Fill(bars.iter().map(|b| polygon(&b.map(|p| m.apply(p)))).collect())),
        Ok(Marks::Dots(dots, r)) => out.push(Item::Fill(dots.iter().map(|p| vec![Curve::circle(m.apply(*p), r * m.scale_factor())]).collect())),
        Err(_) => out.extend(polygon(&c.corners().map(|p| m.apply(p))).into_iter().map(Item::Line)),
    }
}

/// Machines and drawing programs need the dots of braille as circles, not as painted areas.
pub fn dots_as_circles(groups: &mut [Group]) {
    for g in groups.iter_mut().filter(|g| g.style == style::BRAILLE) {
        let items = std::mem::take(&mut g.items);
        g.items = items
            .into_iter()
            .flat_map(|i| match i {
                Item::Fill(loops) => loops.into_iter().flatten().map(Item::Line).collect(),
                other => vec![other],
            })
            .collect();
    }
}

/// Slanted lines inside an outline.
pub fn hatch(outline: &[P2], angle_deg: f64, spacing: f64) -> Vec<Curve> {
    let a = angle_deg.to_radians();
    // Turn the outline so that the hatch lines are level.
    let p: Vec<P2> = outline.iter().map(|q| q.rotated(-a)).collect();
    let b = poly::bbox(&p);
    if p.len() < 3 || b.h() <= 0.0 || !b.h().is_finite() {
        return vec![];
    }
    let step = spacing.max(b.h() / 5000.0).max(0.01);
    let mut out = Vec::new();
    for row in (b.min.y / step).floor() as i64 + 1..=(b.max.y / step).floor() as i64 {
        let y = row as f64 * step;
        let mut xs: Vec<f64> = (0..p.len())
            .map(|i| (p[i], p[(i + 1) % p.len()]))
            .filter(|(u, v)| (u.y > y) != (v.y > y))
            .map(|(u, v)| u.x + (v.x - u.x) * (y - u.y) / (v.y - u.y))
            .collect();
        xs.sort_by(f64::total_cmp);
        out.extend(xs.as_chunks::<2>().0.iter().filter(|x| x[1] - x[0] > 0.01).map(|x| Curve::line(pt(x[0], y).rotated(a), pt(x[1], y).rotated(a))));
    }
    out
}

/// Adds " 2", " 3"... to names that were used before. Big and small letters count as the same.
pub fn unique(names: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in names {
        let taken = |x: &str| out.iter().any(|o| o.to_lowercase() == x.to_lowercase());
        let free = if taken(&n) { (2..).map(|i| format!("{n} {i}")).find(|x| !taken(x)).unwrap_or_default() } else { n };
        out.push(free);
    }
    out
}

/// How the bars, letters and lines of a group can be drawn when only curves are possible.
pub fn as_curves(items: &[Item]) -> Vec<Curve> {
    let mut out = Vec::new();
    for i in items {
        match i {
            Item::Line(c) => out.push(*c),
            Item::Point(p) => out.extend(cross(*p)),
            Item::Fill(loops) => out.extend(loops.iter().flatten()),
            Item::Text { at, height, angle, text, centered } => out.extend(text::outlines(text, *at, *height, *angle, *centered).iter().flatten()),
            Item::Picture(_) => {}
        }
    }
    out
}

/// A point is shown as a small cross.
pub fn cross(p: P2) -> [Curve; 2] {
    [Curve::line(p - pt(1.0, 0.0), p + pt(1.0, 0.0)), Curve::line(p - pt(0.0, 1.0), p + pt(0.0, 1.0))]
}

/// The area everything covers. Lines count with half their width when `ink` is set.
pub fn bounds(groups: &[Group], ink: bool) -> tayya_geom::BBox {
    let mut all = tayya_geom::BBox::EMPTY;
    for g in groups {
        let mut b = tayya_geom::BBox::EMPTY;
        for i in &g.items {
            if let Item::Picture(p) = i {
                b = b.union(tayya_geom::BBox::of([pt(0.0, 0.0), pt(1.0, 0.0), pt(1.0, 1.0), pt(0.0, 1.0)].map(|q| p.place.apply(q))));
            }
        }
        for c in as_curves(&g.items) {
            b = b.union(c.bbox());
        }
        all = all.union(if ink && !g.is_artwork && !b.is_empty() { b.grow(g.width / 2.0) } else { b });
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use tayya_model::{Anchor, DimKind};

    #[test]
    fn numbers_are_short() {
        assert_eq!(number(120.0, 2), "120");
        assert_eq!(number(12.504, 2), "12.5");
        assert_eq!(number(-0.0001, 2), "0");
    }

    #[test]
    fn names_are_never_the_same_twice() {
        assert_eq!(unique(["Cut", "cut", "Cut"].map(String::from).into_iter()), ["Cut", "cut 2", "Cut 3"]);
    }

    #[test]
    fn hatch_stays_inside() {
        let lines = hatch(&[pt(0.0, 0.0), pt(20.0, 0.0), pt(20.0, 10.0), pt(0.0, 10.0)], 45.0, 2.0);
        assert!(lines.len() > 8);
        assert!(lines.iter().all(|c| tayya_geom::BBox::of([pt(-1e-6, -1e-6), pt(20.000001, 10.000001)]).contains_box(&c.bbox())));
    }

    #[test]
    fn dimensions_keep_the_real_value_at_any_scale() {
        let p = Project::default();
        let d = Dim { kind: DimKind::Aligned { a: Anchor::at(pt(0.0, 0.0)), b: Anchor::at(pt(80.0, 0.0)) }, place: pt(0.0, 10.0), label: String::new() };
        let mut out = vec![];
        dimension(&p, &d, &Xf::scale(0.5, 0.5), 1.0, &mut out);
        let Some(Item::Text { text, at, height, .. }) = out.last() else { panic!() };
        assert_eq!((text.as_str(), *height), ("80", DIM_TEXT));
        assert!((at.x - 20.0).abs() < 1e-9 && at.y > 5.0 && at.y < 8.0, "{at:?}");
    }
}
