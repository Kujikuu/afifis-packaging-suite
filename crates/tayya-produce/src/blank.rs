//! A finished flat box, measured and ready to be put on sheets.

use crate::parts::parts;
use crate::shape::{box_poly, shape_box};
use tayya_geom::poly::{Poly, Region};
use tayya_geom::region::Graph;
use tayya_geom::{BBox, Curve, P2};
use tayya_model::project::outline;
use tayya_model::{DrawingId, Geom, Object, Process, Project};

#[derive(Clone, Debug)]
pub struct Blank {
    pub id: DrawingId,
    /// The lines of the box, and nicks that were drawn on it. No texts, pictures or dimensions.
    pub objects: Vec<Object>,
    /// One outline for each separate piece, for example a base and its lid.
    pub outlines: Vec<Poly>,
    /// Board that stays in the box, in mm². Windows and slots are taken out.
    pub area: f64,
    pub bbox: BBox,
    /// Lengths of full cuts and half cuts, of creases and cut-creases, and of perforations.
    pub cut_len: f64,
    pub crease_len: f64,
    pub perf_len: f64,
    /// Places where glue goes on the printed side, or that are glued behind another panel.
    pub glued: Vec<Region>,
    /// What is printed on it. Only sheets that show the design have it.
    pub artwork: Vec<Object>,
}

/// `panels` are the names of the panels, each with a point on it.
pub fn blank(project: &Project, id: DrawingId, objects: &[Object], panels: &[(String, P2)]) -> Blank {
    let glued = glued(project, objects, panels, &|name| name.contains("glue"));
    let process = |o: &Object| project.style(o.style).process;
    let travels = |o: &&Object| !o.hidden && (process(o).is_structural() || process(o) == Process::Nick);
    let objects: Vec<Object> = objects.iter().filter(travels).cloned().collect();
    let mut outlines = outline(project, &objects);
    let mut area: f64 = parts(project, &objects).boxes.iter().map(|b| b.area).sum();
    if outlines.is_empty() {
        // An outline with a gap in it isn't closed. Its box still shows where it would lie.
        let b = objects.iter().fold(BBox::EMPTY, |b, o| b.union(o.bbox()));
        if b.w() > 0.0 && b.h() > 0.0 {
            outlines = vec![box_poly(&b)];
            area = b.w() * b.h();
        }
    }
    let [cut_len, crease_len, perf_len] = lengths(project, &objects);
    let bbox = shape_box(&outlines);
    Blank { id, objects, outlines, area, bbox, cut_len, crease_len, perf_len, glued, artwork: vec![] }
}

/// Everything that gets glue on one of its sides. The folded box shows on which one.
pub fn glue_marks(project: &Project, objects: &[Object], panels: &[(String, P2)]) -> Vec<Region> {
    glued(project, objects, panels, &|name| name.contains("glue") || name.contains("seal flap"))
}

/// Panels with a name that is `wanted`, and areas that were drawn with the glue style.
fn glued(project: &Project, objects: &[Object], panels: &[(String, P2)], wanted: &dyn Fn(&str) -> bool) -> Vec<Region> {
    let of = |wanted: &dyn Fn(Process) -> bool| -> Vec<Curve> {
        objects.iter().filter(|o| !o.hidden && wanted(project.style(o.style).process)).filter_map(|o| o.as_curve().copied()).collect()
    };
    let names: Vec<P2> = panels.iter().filter(|p| wanted(&p.0.to_lowercase())).map(|p| p.1).collect();
    let mut out: Vec<Region> = Vec::new();
    if !names.is_empty() {
        let faces = Graph::build(&of(&Process::is_structural), 0.02).faces;
        out.extend(faces.into_iter().map(|f| f.region).filter(|r| names.iter().any(|p| r.contains(*p))));
    }
    out.extend(Graph::build(&of(&|p| p == Process::Glue), 0.02).faces.into_iter().map(|f| f.region));
    out.extend(objects.iter().filter_map(|o| match &o.geom {
        Geom::Hatch { outline, .. } if project.style(o.style).process == Process::Glue => Some(crate::shape::solid(outline.clone())),
        _ => None,
    }));
    out
}

/// Length of cuts, creases and perforations. A line that is drawn twice counts once.
pub fn lengths(project: &Project, objects: &[Object]) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for r in crate::lines::join(project, objects, Process::is_structural) {
        let i = match project.style(r.style).process {
            Process::Crease | Process::CutCrease => 1,
            Process::Perforate => 2,
            _ => 0,
        };
        sum[i] += r.curve.len();
    }
    sum
}

#[cfg(test)]
mod tests {
    use crate::testing::design;
    use tayya_geom::poly;

    #[test]
    fn a_sleeve_has_the_area_of_its_panels() {
        // Four panels and a slanted glue flap.
        let (_, b) = design("A01.01.00.00");
        assert_eq!(b.outlines.len(), 1);
        let outline = poly::area(&b.outlines[0]);
        assert!((b.area - outline).abs() < 1.0, "{} {outline}", b.area);
        let (w, h) = (b.bbox.w(), b.bbox.h());
        assert!(b.area > (w - 20.0) * h && b.area < w * h, "{} {w} {h}", b.area);
        // Four creases, one for the glue flap and three between panels.
        assert!((b.crease_len - 4.0 * h).abs() < 1.0, "{}", b.crease_len);
        assert!((b.cut_len - poly::perimeter(&b.outlines[0])).abs() < 1.0);
    }

    #[test]
    fn a_handle_hole_is_taken_out() {
        let (_, b) = design("A10.75.03.03");
        let outline: f64 = b.outlines.iter().map(|o| poly::area(o)).sum();
        // Two hand holes.
        assert!(outline - b.area > 500.0, "{outline} {}", b.area);
        assert!(outline - b.area < 0.1 * outline);
    }

    #[test]
    fn a_base_and_its_lid_are_two_outlines() {
        let (_, b) = design("FEFCO 0300");
        assert_eq!(b.outlines.len(), 2);
        let sum: f64 = b.outlines.iter().map(|o| poly::area(o)).sum();
        assert!((sum - b.area).abs() < 1.0);
    }
}
