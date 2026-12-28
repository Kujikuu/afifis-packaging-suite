//! The varnish plate: where varnish goes on a sheet. Glue doesn't hold on varnish, so the
//! places that are glued stay free of it.

use crate::shape::{aux_box, cover, move_poly, number, on_layer, region_objects, take_away};
use crate::Blank;
use tayya_geom::poly::{self, Region};
use tayya_geom::{pt, BBox};
use tayya_model::style;
use tayya_model::{Geom, Layer, Object, Placed, Sheet, VarnishPlate};

#[derive(Clone, Debug, Default)]
pub struct VarnishWork {
    pub objects: Vec<Object>,
    /// mm² that get varnish, and mm² that are kept free for glue.
    pub area: f64,
    pub free: f64,
    pub problems: Vec<String>,
}

/// Smaller spots can't be cut out of a plate.
const SMALLEST: f64 = 9.0;

pub fn varnish(d: &VarnishPlate, sheet: Option<&Sheet>, placed: &[Placed], blanks: &[Blank]) -> VarnishWork {
    let mut out = VarnishWork::default();
    let (mut boxes, mut glue) = (Vec::new(), Vec::new());
    for p in placed {
        let Some(b) = blanks.iter().find(|b| b.id == p.source) else { continue };
        let put = |r: &Region| Region { outer: move_poly(&r.outer, &p.place), holes: r.holes.iter().map(|h| move_poly(h, &p.place)).collect() };
        boxes.extend(b.outlines.iter().map(|o| crate::shape::solid(move_poly(o, &p.place))));
        glue.extend(b.glued.iter().map(put));
    }
    let grow = |r: &[Region], by: f64| if by == 0.0 || r.is_empty() { r.to_vec() } else { poly::offset(r, by) };
    let mut on = cover(&grow(&boxes, d.over));
    let off = cover(&grow(&glue, d.glue_gap.max(0.0)));
    if let Some(s) = sheet {
        let page = BBox { min: pt(0.0, 0.0), max: pt(s.w, s.h) };
        out.objects.extend(aux_box(style::SHEET, &page));
        on = poly::intersection(&on, &[crate::shape::solid(crate::shape::box_poly(&page))]);
    }
    let before: f64 = on.iter().map(Region::area).sum();
    let on: Vec<Region> = take_away(&on, &off).into_iter().filter(|r| r.area() > SMALLEST).collect();
    out.area = on.iter().map(Region::area).sum();
    out.free = before - out.area;
    if glue.is_empty() {
        out.problems.push("No glued places were found, so all of the box gets varnish".into());
    }
    for r in &on {
        out.objects.extend(region_objects(r, style::VARNISH, Layer::Structural));
        if d.fill {
            let hatch = |r: Region| Geom::Hatch { outline: r.outer, angle_deg: 45.0, spacing: 4.0 };
            out.objects.extend(crate::shape::without_holes(r.clone()).into_iter().map(|r| on_layer(style::VARNISH, Layer::Auxiliary, hatch(r))));
        }
    }
    number(&mut out.objects);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::design;
    use tayya_geom::Xf;

    #[test]
    fn the_glue_flap_stays_free() {
        let (_, b) = design("A20.20.03.01");
        assert_eq!(b.glued.len(), 1, "{:?}", b.glued.len());
        let one = [Placed { source: b.id, place: Xf::ID }];
        let d = VarnishPlate { source: b.id, over: 0.0, glue_gap: 0.0, fill: true };
        let w = varnish(&d, None, &one, std::slice::from_ref(&b));
        let flap = b.glued[0].area();
        assert!((w.free - flap).abs() < 1.0 && flap > 500.0, "{} and {flap}", w.free);
        let whole: f64 = b.outlines.iter().map(|o| poly::area(o).abs()).sum();
        assert!((w.area - (whole - flap)).abs() < 1.0);
        // More room for the glue, and varnish past the edge.
        let more = varnish(&VarnishPlate { glue_gap: 2.0, over: 1.0, ..d }, None, &one, std::slice::from_ref(&b));
        assert!(more.free > w.free && more.area > w.area - 1000.0);
        assert!(w.problems.is_empty());
    }
}
