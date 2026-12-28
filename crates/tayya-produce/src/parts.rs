//! Tells boxes and waste apart in a drawing full of lines.
//!
//! Panels that share a crease belong to the same box. An area with cuts all around it that
//! no crease ties to anything is waste: a window, a slot, or a pocket between two boxes.

use tayya_geom::poly::{self, Region};
use tayya_geom::region::Graph;
use tayya_geom::Curve;
use tayya_model::{Object, Project};

/// One box as it lies flat.
#[derive(Clone, Debug)]
pub struct Part {
    pub region: Region,
    pub area: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Parts {
    pub boxes: Vec<Part>,
    /// Closed areas that fall out: windows, slots and pockets between boxes that touch.
    pub waste: Vec<Region>,
}

/// Faces that hang together, named by their first face.
struct Groups(Vec<usize>);

impl Groups {
    fn top(&self, mut i: usize) -> usize {
        while self.0[i] != i {
            i = self.0[i];
        }
        i
    }
    fn tie(&mut self, a: usize, b: usize) {
        let (a, b) = (self.top(a), self.top(b));
        self.0[a.max(b)] = a.min(b);
    }
}

pub fn parts(project: &Project, objects: &[Object]) -> Parts {
    let mut lines: Vec<(Curve, bool)> = objects
        .iter()
        .filter(|o| !o.hidden && project.style(o.style).process.is_structural())
        .filter_map(|o| Some((*o.as_curve()?, project.style(o.style).process.is_cut())))
        .collect();
    // Where lines cover each other the later one counts, and a cut must win.
    lines.sort_by_key(|l| l.1);
    let curves: Vec<Curve> = lines.iter().map(|l| l.0).collect();
    let g = Graph::build(&curves, 0.02);
    let n = g.faces.len();

    // The faces on the sides of every edge.
    let mut beside: Vec<Vec<usize>> = vec![Vec::new(); g.edges.len()];
    for (i, f) in g.faces.iter().enumerate() {
        for s in f.sides.iter().chain(f.hole_sides.iter().flatten()) {
            beside[s.edge].push(i);
        }
    }
    let is_cut = |e: usize| lines[g.edges[e].source].1;
    let mut boxes = Groups((0..n).collect());
    let mut islands = Groups((0..n).collect());
    let mut folds = vec![false; n];
    for (e, faces) in beside.iter().enumerate() {
        if let [a, b] = faces[..] {
            islands.tie(a, b);
            if !is_cut(e) {
                boxes.tie(a, b);
            }
        }
        if is_cut(e) {
            continue;
        }
        // A crease that stops short of the edge still shows that this is board.
        let mid = g.nodes[g.edges[e].a].lerp(g.nodes[g.edges[e].b], 0.5);
        let home = faces.first().copied().or_else(|| g.faces.iter().position(|f| f.region.contains(mid)));
        if let Some(i) = home {
            folds[i] = true;
        }
    }
    let inside: Vec<bool> = {
        let mut v = vec![false; n];
        for (i, f) in g.faces.iter().enumerate() {
            for s in f.hole_sides.iter().flatten() {
                beside[s.edge].iter().filter(|&&j| j != i).for_each(|&j| v[j] = true);
            }
        }
        v
    };
    let mut out = Parts::default();
    for b in (0..n).filter(|&i| boxes.top(i) == i) {
        let mine: Vec<usize> = (0..n).filter(|&i| boxes.top(i) == b).collect();
        let island = islands.top(b);
        let island_folds = (0..n).any(|i| folds[i] && islands.top(i) == island);
        let folded = mine.iter().any(|&i| folds[i]);
        // Without any crease around it, a plain sheet such as a pad is a box too.
        if folded || !(island_folds || mine.iter().any(|&i| inside[i])) {
            let area = mine.iter().map(|&i| g.faces[i].region.area()).sum();
            // The border runs where only one side belongs to this box.
            let border: Vec<Curve> = (0..g.edges.len())
                .filter(|&e| beside[e].iter().filter(|&&f| boxes.top(f) == b).count() == 1)
                .map(|e| Curve::line(g.nodes[g.edges[e].a], g.nodes[g.edges[e].b]))
                .collect();
            let faces = Graph::build(&border, 1e-3).faces.into_iter().map(|f| f.region);
            let whole = faces.max_by(|a, b| poly::area(&a.outer).total_cmp(&poly::area(&b.outer)));
            out.boxes.extend(whole.map(|region| Part { region, area }));
        } else {
            out.waste.extend(mine.iter().map(|&i| g.faces[i].region.clone()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tayya_geom::pt;
    use tayya_geom::region::rect_curves;
    use tayya_model::style::{CREASING, CUTTING};

    fn cuts(c: Vec<Curve>) -> Vec<Object> {
        c.into_iter().map(|c| Object::curve(CUTTING, c)).collect()
    }

    #[test]
    fn a_window_and_a_pocket_are_waste() {
        // Two creased boxes that touch at x = 100 below and above a pocket.
        let mut v = cuts(rect_curves(0.0, 0.0, 100.0, 60.0));
        v.extend(cuts(rect_curves(100.0, 0.0, 100.0, 60.0)));
        v.extend(cuts(rect_curves(95.0, 20.0, 10.0, 20.0)));
        v.extend(cuts(rect_curves(10.0, 10.0, 20.0, 10.0)));
        // The stretch of the shared side inside the pocket isn't there.
        v.retain(|o| o.as_curve().map(|c| c.start().x != 100.0 || c.end().x != 100.0).unwrap_or(false));
        v.extend([(0.0, 20.0), (40.0, 60.0)].map(|(a, b)| Object::curve(CUTTING, Curve::line(pt(100.0, a), pt(100.0, b)))));
        v.extend([50.0, 150.0].map(|x| Object::curve(CREASING, Curve::line(pt(x, 0.0), pt(x, 60.0)))));
        let p = parts(&Project::default(), &v);
        assert_eq!((p.boxes.len(), p.waste.len()), (2, 2));
        let mut waste: Vec<f64> = p.waste.iter().map(Region::area).collect();
        waste.sort_by(f64::total_cmp);
        assert!((waste[0] - 200.0).abs() < 1e-3 && (waste[1] - 200.0).abs() < 1e-3);
        assert!(p.boxes.iter().all(|b| (b.region.area() - b.area).abs() < 1e-3));
        // 6000 minus half of the pocket, and the left one minus its window.
        let mut area: Vec<f64> = p.boxes.iter().map(|b| b.area).collect();
        area.sort_by(f64::total_cmp);
        assert!((area[0] - 5700.0).abs() < 1e-3 && (area[1] - 5900.0).abs() < 1e-3, "{area:?}");
    }

    #[test]
    fn the_outline_of_every_library_box_is_whole() {
        for d in tayya_library::designs() {
            let (p, b) = crate::testing::design(&d.code);
            let found = parts(&p, &b.objects);
            assert_eq!(found.boxes.len(), d.pieces, "{}", d.code);
            for x in &found.boxes {
                assert!((x.region.area() - x.area).abs() < 0.1, "{}: {} {}", d.code, x.region.area(), x.area);
            }
        }
    }

    #[test]
    fn pads_without_creases_are_boxes_but_their_holes_are_not() {
        let mut v = cuts(rect_curves(0.0, 0.0, 100.0, 60.0));
        v.extend(cuts(rect_curves(100.0, 0.0, 100.0, 60.0)));
        v.push(Object::curve(CUTTING, Curve::circle(pt(50.0, 30.0), 10.0)));
        let p = parts(&Project::default(), &v);
        assert_eq!((p.boxes.len(), p.waste.len()), (2, 1));
    }
}
