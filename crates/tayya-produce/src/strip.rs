//! Stripping tools: an upper (male) set that pushes the waste down, and a lower (female)
//! board with openings that let the waste fall while the boxes stay on top.

use crate::parts::parts;
use crate::shape::{aux_box, box_poly, cover, number, on_layer, region_objects, sheet_box, solid, take_away};
use tayya_geom::poly::{self, Region};
use tayya_geom::{BBox, Curve};
use tayya_model::style;
use tayya_model::{Geom, Layer, Object, Project, StrippingDie};

#[derive(Clone, Debug, Default)]
pub struct StripWork {
    pub male: Vec<Object>,
    pub female: Vec<Object>,
    /// Places where waste is pushed out.
    pub waste_pieces: usize,
    pub problems: Vec<String>,
}

/// A wooden or steel pusher can't be thinner than this. Smaller waste gets a pin.
const THINNEST: f64 = 3.0;
const PIN: f64 = 2.0;

pub fn stripping(project: &Project, d: &StrippingDie, lines: &[Object]) -> StripWork {
    let mut out = StripWork::default();
    let found = parts(project, lines);
    if let Some(sheet) = sheet_box(lines) {
        out.male.extend(aux_box(style::SHEET, &sheet));
        out.female.extend(aux_box(style::SHEET, &sheet));
    }
    let (shrink, grow) = (d.male_offset.max(0.0), d.female_offset.max(0.0));
    let mut openings: Vec<Region> = Vec::new();
    let mut too_small = 0;
    for w in &found.waste {
        let pusher = smaller(std::slice::from_ref(w), shrink);
        if pusher.iter().any(is_solid) {
            out.waste_pieces += 1;
            out.male.extend(pusher.iter().filter(|r| is_solid(r)).flat_map(tool));
        } else if let Some(pin) = pin_in(w) {
            out.waste_pieces += 1;
            out.male.push(on_layer(style::STRIPPING, Layer::Structural, Geom::Curve(pin)));
        } else {
            too_small += 1;
            continue;
        }
        openings.extend(bigger(w, grow));
    }
    if too_small > 0 {
        out.problems.push(format!("{too_small} cut-outs are too narrow for a pusher or a pin. They need air or a nick"));
    }
    for w in pockets(&found.boxes.iter().map(|b| solid(b.region.outer.clone())).collect::<Vec<_>>(), &found.waste, shrink) {
        let pusher: Vec<Region> = smaller(std::slice::from_ref(&w), shrink).into_iter().filter(is_solid).collect();
        out.waste_pieces += pusher.len();
        out.male.extend(pusher.iter().flat_map(tool));
        openings.extend(bigger(&w, grow));
    }
    // Openings that run into each other are one opening in the board.
    out.female.extend(cover(&openings).iter().flat_map(tool));
    number(&mut out.male);
    number(&mut out.female);
    out
}

/// The wider places between the boxes and in the corners between their flaps. The narrow
/// gaps that join them are left out: no tool fits there, and they leave with the pockets.
fn pockets(boxes: &[Region], waste: &[Region], shrink: f64) -> Vec<Region> {
    let all = boxes.iter().fold(BBox::EMPTY, |b, r| b.union(poly::bbox(&r.outer)));
    if all.is_empty() {
        return vec![];
    }
    let taken: Vec<Region> = boxes.iter().chain(waste).cloned().collect();
    let open = take_away(&[solid(box_poly(&all))], &taken);
    let half = shrink + THINNEST * 0.5;
    poly::offset(&poly::offset(&open, -half), half).into_iter().filter(is_solid).collect()
}

fn smaller(r: &[Region], d: f64) -> Vec<Region> {
    if d > 0.0 {
        poly::offset(r, -d)
    } else {
        r.to_vec()
    }
}

fn bigger(r: &Region, d: f64) -> Vec<Region> {
    if d > 0.0 {
        poly::offset(std::slice::from_ref(r), d)
    } else {
        vec![r.clone()]
    }
}

/// Thick enough to be a tool of its own.
fn is_solid(r: &Region) -> bool {
    r.area() > THINNEST * THINNEST && !poly::offset(std::slice::from_ref(r), -THINNEST * 0.5 + 0.05).is_empty()
}

fn pin_in(r: &Region) -> Option<Curve> {
    let c = poly::inner_point(&r.outer);
    let n = r.outer.len();
    let room = (0..n).map(|i| Curve::line(r.outer[i], r.outer[(i + 1) % n]).nearest(c).1).fold(f64::INFINITY, f64::min);
    (room >= PIN * 0.5).then(|| Curve::circle(c, PIN * 0.5))
}

fn tool(r: &Region) -> Vec<Object> {
    region_objects(r, style::STRIPPING, Layer::Structural)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{cut_shape, design};
    use tayya_geom::region::rect_curves;
    use tayya_geom::{pt, region::Graph};

    fn area(o: &[Object]) -> f64 {
        let c: Vec<Curve> = o.iter().filter(|o| o.style == style::STRIPPING).filter_map(|o| o.as_curve().copied()).collect();
        Graph::build(&c, 0.01).faces.iter().map(|f| f.region.area()).sum()
    }
    fn cuts(c: Vec<Curve>) -> Vec<Object> {
        c.into_iter().map(|c| Object::curve(style::CUTTING, c)).collect()
    }
    const D: StrippingDie = StrippingDie { source: 1, male_offset: 1.0, female_offset: 0.5 };

    #[test]
    fn a_window_gets_a_pusher_and_an_opening() {
        let mut o = cut_shape(1, &[(0.0, 0.0), (200.0, 0.0), (200.0, 100.0), (0.0, 100.0)]).objects;
        o.extend(cuts(rect_curves(50.0, 30.0, 60.0, 40.0)));
        let w = stripping(&Project::default(), &D, &o);
        assert_eq!((w.waste_pieces, w.problems.len()), (1, 0));
        assert!((area(&w.male) - 58.0 * 38.0).abs() < 1e-3);
        // Grown by half a millimetre with round corners.
        assert!((area(&w.female) - (61.0 * 41.0 - (4.0 - std::f64::consts::PI) * 0.25)).abs() < 0.1, "{}", area(&w.female));
    }

    #[test]
    fn small_holes_get_a_pin_and_slits_are_reported() {
        let mut o = cut_shape(1, &[(0.0, 0.0), (200.0, 0.0), (200.0, 100.0), (0.0, 100.0)]).objects;
        o.push(Object::curve(style::CUTTING, Curve::circle(pt(50.0, 50.0), 2.0)));
        o.extend(cuts(rect_curves(100.0, 50.0, 20.0, 1.0)));
        let w = stripping(&Project::default(), &D, &o);
        assert_eq!((w.waste_pieces, w.problems.len()), (1, 1));
        assert!((area(&w.male) - std::f64::consts::PI).abs() < 0.25);
    }

    #[test]
    fn the_corner_between_two_l_shapes_is_a_pocket() {
        // An L leaves 70 x 70 mm open inside the box around it.
        let o = cut_shape(1, &[(0.0, 0.0), (100.0, 0.0), (100.0, 30.0), (30.0, 30.0), (30.0, 100.0), (0.0, 100.0)]).objects;
        let w = stripping(&Project::default(), &D, &o);
        assert_eq!(w.waste_pieces, 1);
        let a = area(&w.male);
        assert!(a > 4550.0 && a < 68.0 * 68.0, "{a}");
    }

    #[test]
    fn handles_and_flap_corners_of_a_real_box() {
        let (p, b) = design("A10.75.03.03");
        let w = stripping(&p, &D, &b.objects);
        // Two hand holes and at least the corners beside the bottom flaps.
        assert!(w.waste_pieces >= 4 && w.waste_pieces <= 12, "{}", w.waste_pieces);
        assert!(area(&w.female) > area(&w.male));
        assert!(w.male.iter().enumerate().all(|(i, o)| o.id == i as u64 + 1));
    }
}
