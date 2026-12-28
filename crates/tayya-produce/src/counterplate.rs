//! Counterplates (matrix plates): one for each box, with a channel below every crease that
//! the creasing rule presses the board into.

use crate::lines::{join, Rule};
use crate::parts::{parts, Part};
use crate::shape::{around, note, number, on_layer, region_objects, sheet_box, take_away};
use rayon::prelude::*;
use tayya_geom::poly::{self, Region};
use tayya_geom::{pt, BBox, Curve, P2};
use tayya_model::style;
use tayya_model::{Counterplate, Geom, Layer, Material, Object, Process, Project, StyleId};

#[derive(Clone, Debug, Default)]
pub struct PlateWork {
    pub objects: Vec<Object>,
    pub channels: usize,
    pub channel_width: f64,
    pub problems: Vec<String>,
}

const MM_PER_PT: f64 = 0.352_778;
/// Pins hold the plate in place while its glue sets.
const PIN_HOLE: f64 = 3.0;
/// The rib between two channels breaks when it is thinner than this.
const THIN_RIB: f64 = 0.8;

pub fn counterplate(project: &Project, d: &Counterplate, material: &Material, lines: &[Object]) -> PlateWork {
    let boxes = parts(project, lines).boxes;
    let mut out = PlateWork { channel_width: channel_width(project, d, material, lines), ..Default::default() };
    if boxes.is_empty() {
        out.problems.push("There is no closed box to make a counterplate for".into());
        return out;
    }
    let plates: Vec<Plate> = boxes.par_iter().map(|b| Plate::new(project, d, out.channel_width, b, lines)).collect();
    let mut thin = 0;
    let mut no_pins = 0;
    let mut reverse = 0;
    for p in &plates {
        out.channels += p.channels.len();
        thin += p.thin_ribs(out.channel_width);
        no_pins += usize::from(p.pins.len() < 2);
        reverse += p.reverse;
        out.objects.extend(p.regions.iter().flat_map(|r| region_objects(r, style::COUNTERPLATE, Layer::Structural)));
        let curves = p.channels.iter().flat_map(|c| channel(c, out.channel_width)).chain(p.pins.iter().map(|c| Curve::circle(*c, PIN_HOLE * 0.5)));
        out.objects.extend(curves.map(|c| on_layer(style::COUNTERPLATE, Layer::Structural, Geom::Curve(c))));
    }
    if d.thickness > 0.0 && out.channel_width > 0.0 && d.thickness < material.real_thickness * 0.8 {
        let board = material.real_thickness;
        out.problems.push(format!("A {} mm plate is too thin for {board} mm board. The channel should be about as deep as the board is thick", d.thickness));
    }
    if thin > 0 {
        out.problems.push(format!("{thin} pairs of channels leave a rib of less than {THIN_RIB} mm between them"));
    }
    if reverse > 0 {
        out.problems.push(format!("{reverse} reverse creases get no channel: they need a raised rule in the plate"));
    }
    if no_pins > 0 {
        out.problems.push(format!("{no_pins} plates have no room for two pin holes"));
    }
    let all = out.objects.iter().fold(BBox::EMPTY, |b, o| b.union(o.bbox())).union(sheet_box(lines).unwrap_or_default());
    let text = format!("Plate {} mm, edges chamfered {} mm x 45°, channels {:.2} mm", d.thickness, d.chamfer, out.channel_width);
    out.objects.push(note(pt(all.min.x, all.min.y - 10.0), 5.0, &text));
    number(&mut out.objects);
    out
}

/// The usual rule for carton: 1.5 times the board's thickness, because the board lies on both
/// sides of the rule and gets pressed together there, plus the thickness of the rule.
fn channel_width(project: &Project, d: &Counterplate, material: &Material, lines: &[Object]) -> f64 {
    if d.channel_width > 0.0 {
        return d.channel_width;
    }
    let folds = lines.iter().map(|o| project.style(o.style)).filter(|s| s.process.is_fold());
    let pt = folds.map(|s| s.rule_pt).fold(0.0, f64::max);
    let pt = if pt > 0.0 { pt } else { project.style(style::CREASING).rule_pt };
    1.5 * material.real_thickness + pt * MM_PER_PT
}

/// Everything about the plate of one box.
struct Plate {
    /// More than one when a cut runs right through the plate.
    regions: Vec<Region>,
    /// Middle lines of the channels.
    channels: Vec<Curve>,
    pins: Vec<P2>,
    reverse: usize,
}

impl Plate {
    fn new(project: &Project, d: &Counterplate, width: f64, b: &Part, lines: &[Object]) -> Plate {
        let room = poly::bbox(&b.region.outer).grow(0.1);
        let on_box = |c: &Curve| room.contains_box(&c.bbox()) && (b.region.contains(c.mid()) || distance(&b.region, c.mid()) < 0.05);
        let mine: Vec<Object> = lines.iter().filter(|o| o.as_curve().is_some_and(on_box)).cloned().collect();
        let rules = join(project, &mine, Process::is_structural);
        let process = |r: &Rule| project.style(r.style).process;

        // The knives have to miss the plate, so it stays away from every cut.
        let gap = d.edge_distance.max(0.0);
        let mut regions = if gap > 0.0 { poly::offset(std::slice::from_ref(&b.region), -gap) } else { vec![b.region.clone()] };
        let inner = |r: &&Rule| matches!(process(r), Process::Cut | Process::Perforate) && distance(&b.region, r.curve.mid()) > 0.05;
        let knives: Vec<Region> = rules.iter().filter(inner).flat_map(|r| around(&r.curve.flatten(0.05), gap.max(0.1))).collect();
        regions = take_away(&regions, &knives);
        regions.retain(|r| r.area() > 100.0);

        let (reverse, folds): (Vec<&Rule>, Vec<&Rule>) = rules.iter().filter(|r| process(r).is_fold()).partition(|r| is_reverse(project, r.style));
        let channels: Vec<Curve> = folds.iter().flat_map(|r| inside(&r.curve, &regions)).filter(|c| c.len() > 2.0 * width).collect();
        let pins = pin_holes(&regions, &channels, width);
        Plate { regions, channels, pins, reverse: reverse.len() }
    }
    /// Pairs of parallel channels that nearly run into each other.
    fn thin_ribs(&self, width: f64) -> usize {
        let mut n = 0;
        for (i, a) in self.channels.iter().enumerate() {
            for b in &self.channels[i + 1..] {
                let alike = a.tangent(0.5).cross(b.tangent(0.5)).abs() < 0.02;
                n += usize::from(alike && a.nearest(b.mid()).1.min(b.nearest(a.mid()).1) < width + THIN_RIB);
            }
        }
        n
    }
}

/// Reverse creases, and styles that were made from that one.
fn is_reverse(project: &Project, id: StyleId) -> bool {
    id == style::REVERSE_CREASING || project.style(id).parent == Some(style::REVERSE_CREASING)
}

/// Distance to the border of an area, from either side.
fn distance(r: &Region, q: P2) -> f64 {
    let rings = std::iter::once(&r.outer).chain(&r.holes);
    let side = |p: &Vec<P2>, i: usize| Curve::line(p[i], p[(i + 1) % p.len()]).nearest(q).1;
    rings.flat_map(|p| (0..p.len()).map(move |i| side(p, i))).fold(f64::INFINITY, f64::min)
}

/// The stretches of a curve that lie on the plate.
fn inside(c: &Curve, regions: &[Region]) -> Vec<Curve> {
    let rings = regions.iter().flat_map(|r| std::iter::once(&r.outer).chain(&r.holes));
    let sides = rings.flat_map(|p| (0..p.len()).map(move |i| Curve::line(p[i], p[(i + 1) % p.len()])));
    let cuts: Vec<f64> = sides.flat_map(|s| c.intersect(&s)).map(|h| h.0).collect();
    c.split_at(&cuts).into_iter().filter(|p| regions.iter().any(|r| r.contains(p.mid()))).collect()
}

/// Two parallels, closed at both ends.
fn channel(c: &Curve, width: f64) -> Vec<Curve> {
    let (Some(a), Some(b)) = (c.offset(width * 0.5), c.offset(-width * 0.5)) else {
        return vec![];
    };
    vec![a, Curve::line(a.end(), b.end()), b.reversed(), Curve::line(b.start(), a.start())]
}

/// Two places far apart, clear of the edges and the channels.
fn pin_holes(regions: &[Region], channels: &[Curve], width: f64) -> Vec<P2> {
    let clear = PIN_HOLE * 0.5 + 2.5;
    let biggest = regions.iter().max_by(|a, b| a.area().total_cmp(&b.area()));
    let Some(r) = biggest else { return vec![] };
    let b = poly::bbox(&r.outer);
    let step = (b.w().max(b.h()) / 40.0).max(2.0);
    let (nx, ny) = ((b.w() / step) as usize, (b.h() / step) as usize);
    let spots: Vec<P2> = (0..=nx)
        .flat_map(|i| (0..=ny).map(move |j| b.min + pt(i as f64, j as f64) * step))
        .filter(|q| r.contains(*q) && distance(r, *q) > clear && channels.iter().all(|c| c.nearest(*q).1 > clear + width * 0.5))
        .collect();
    let farthest = |from: P2| spots.iter().copied().max_by(|a, b| a.dist(from).total_cmp(&b.dist(from)));
    let Some(first) = farthest(b.center()) else {
        return vec![];
    };
    let second = farthest(first).filter(|p| p.dist(first) > 3.0 * PIN_HOLE);
    std::iter::once(first).chain(second).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{automatic, layout_objects};
    use crate::testing::{cut_shape, design};
    use tayya_library::sheets;
    use tayya_model::{Layout, Method};

    const D: Counterplate = Counterplate { source: 1, thickness: 0.5, channel_width: 0.0, edge_distance: 1.5, chamfer: 0.3 };

    #[test]
    fn one_crease_gives_one_channel_on_a_smaller_plate() {
        let mut o = cut_shape(1, &[(0.0, 0.0), (200.0, 0.0), (200.0, 100.0), (0.0, 100.0)]).objects;
        o.push(Object::curve(style::CREASING, Curve::line(pt(80.0, 0.0), pt(80.0, 100.0))));
        let w = counterplate(&Project::default(), &D, &Material::default(), &o);
        // 1.5 x 0.5 mm of board and a 2 pt rule of 0.706 mm.
        assert!((w.channel_width - 1.455_556).abs() < 1e-5, "{}", w.channel_width);
        assert_eq!((w.channels, w.problems.len()), (1, 0));
        let b = w.objects.iter().filter(|o| o.as_curve().is_some()).fold(BBox::EMPTY, |b, o| b.union(o.bbox()));
        assert!(b.min.near(pt(1.5, 1.5), 1e-5) && b.max.near(pt(198.5, 98.5), 1e-5));
        let long: Vec<f64> =
            w.objects.iter().filter_map(Object::as_curve).filter(|c| (c.mid().x - 80.0).abs() < 1.0 && c.len() > 50.0).map(Curve::len).collect();
        assert_eq!(long.len(), 2);
        assert!((long[0] - 97.0).abs() < 1e-3);
        // Pins sit at opposite corners.
        let pins: Vec<P2> = w
            .objects
            .iter()
            .filter_map(Object::as_curve)
            .filter(|c| c.is_closed())
            .map(|c| if let Curve::Arc { c, .. } = c { *c } else { pt(0.0, 0.0) })
            .collect();
        assert_eq!(pins.len(), 2);
        assert!(pins[0].dist(pins[1]) > 170.0);
    }

    #[test]
    fn a_full_sheet_gets_a_plate_for_every_box() {
        let (p, b) = design("A20.20.03.01");
        let c = automatic(&b, &sheets()[4..5], (0.0, 0.0), true).remove(0);
        let ups = c.placed.len();
        let l = Layout { sheet: c.sheet, gap_x: 0.0, gap_y: 0.0, method: Method::Manual, source: 1, placed: c.placed, run: 1, marks: false };
        let one = counterplate(&p, &D, &Material::default(), &b.objects);
        let all = counterplate(&p, &D, &Material::default(), &layout_objects(&l, std::slice::from_ref(&b)).0);
        assert!(one.channels >= 9, "{}", one.channels);
        assert_eq!(all.channels, ups * one.channels);
        assert!(all.problems.is_empty(), "{:?}", all.problems);
    }

    #[test]
    fn the_plate_keeps_off_a_slot_and_creases_too_near_are_reported() {
        let mut o = cut_shape(1, &[(0.0, 0.0), (200.0, 0.0), (200.0, 100.0), (0.0, 100.0)]).objects;
        o.extend([100.0, 101.5].map(|x| Object::curve(style::CREASING, Curve::line(pt(x, 0.0), pt(x, 100.0)))));
        o.push(Object::curve(style::CUTTING, Curve::line(pt(20.0, 50.0), pt(60.0, 50.0))));
        let w = counterplate(&Project::default(), &D, &Material::default(), &o);
        assert_eq!(w.problems.len(), 1);
        assert!(w.problems[0].contains("rib"));
        // The hole around the slit is 3 mm wide with round ends.
        let near: f64 = w.objects.iter().filter_map(Object::as_curve).map(|c| c.nearest(pt(40.0, 50.0)).1).fold(f64::INFINITY, f64::min);
        assert!((near - 1.5).abs() < 1e-3, "{near}");
    }
}
