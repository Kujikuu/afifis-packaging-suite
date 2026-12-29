//! Where glue goes: on which side of a flap, how far from its edges, and where it sticks to.
//! The folded box shows both, because the flap lies on another panel there.

use crate::bend::Place;
use crate::math::{v3, V3};
use crate::mesh::{faces, places, Mesh, Setup, Surface, Tri};
use crate::sequence::Angles;
use crate::structure::Structure;
use std::collections::HashMap;
use tayya_geom::poly::{self, Region};
use tayya_geom::{pt, P2};

/// Glue on one side of one panel.
#[derive(Clone, Debug)]
pub struct Spot {
    pub panel: usize,
    /// On the printed side.
    pub front: bool,
    pub shape: Vec<Region>,
}

#[derive(Clone, Debug)]
pub struct Glued {
    /// Where the machine puts the glue.
    pub on: Spot,
    /// What it sticks to in the finished box. Empty when nothing lies against it.
    pub to: Vec<Spot>,
}

impl Glued {
    /// mm² of glue.
    pub fn area(&self) -> f64 {
        self.on.shape.iter().map(Region::area).sum()
    }
}

/// Finds the side and the partners of every glued place. `gap` keeps the glue away from the edges, so
/// that nothing is pressed out. `closed` are the angles of the finished box.
pub fn glued(s: &Structure, setup: &Setup, closed: &Angles, t: f64, marks: &[Region], gap: f64) -> Vec<Glued> {
    let at = places(s, setup, closed, t);
    let mut out = Vec::new();
    for (i, panel) in s.panels.iter().enumerate() {
        let mine: Vec<Region> = marks.iter().filter(|m| panel.region.contains(poly::inner_point(&m.outer))).cloned().collect();
        let mark = poly::intersection(&mine, std::slice::from_ref(&panel.region));
        if mark.is_empty() {
            continue;
        }
        let (front, partners) = partners(s, &at, i, &mark, t);
        let side = if front { 0.0 } else { -t };
        let mut left = mark.clone();
        let mut glue: Vec<Region> = Vec::new();
        let mut to = Vec::new();
        for j in partners {
            let (into, back) = (at[j].pose.inverse(), at[i].pose.inverse());
            let z = into.at(at[i].at(mark[0].outer[0], side)).z;
            let away = |p: P2| flat(into.at(at[i].at(p, side)));
            let home = |p: P2| flat(back.at(at[j].pose.at(v3(p.x, p.y, z))));
            // Only where the two really meet, and each place once.
            let met = poly::intersection(&moved(&left, &away), std::slice::from_ref(&s.panels[j].region));
            let met = poly::offset(&met, -gap.max(0.0));
            if met.is_empty() {
                continue;
            }
            let here = moved(&met, &home);
            left = poly::difference(&left, &here);
            glue.extend(here);
            to.push(Spot { panel: j, front: z.abs() < (z + t).abs(), shape: met });
        }
        if to.is_empty() {
            glue = poly::offset(&mark, -gap.max(0.0));
        }
        if !glue.is_empty() {
            out.push(Glued { on: Spot { panel: i, front, shape: glue }, to });
        }
    }
    out
}

/// The side of panel `i` that lies against others in the finished box, and those panels, nearest first.
fn partners(s: &Structure, at: &[Place], i: usize, mark: &[Region], t: f64) -> (bool, Vec<usize>) {
    let probes: Vec<P2> = mark.iter().flat_map(probes).collect();
    let mut sides = [true, false].map(|front| {
        let mut hits: HashMap<usize, usize> = HashMap::new();
        for p in probes.iter().map(|p| at[i].at(*p, if front { 0.0 } else { -t })) {
            let near = (0..s.panels.len()).filter(|j| *j != i && at[*j].bend.is_none()).filter_map(|j| {
                let turn = at[i].pose.z.dot(at[j].pose.z);
                let q = at[j].pose.inverse().at(p);
                // The other panel touches with its printed side at 0, or its inner side at -t.
                let far = q.z.abs().min((q.z + t).abs());
                let touches = turn.abs() > 0.97 && far < (t * 0.75).max(0.6) && facing(turn, front, q.z, t) && s.panels[j].region.contains(flat(q));
                touches.then_some((j, far))
            });
            if let Some((j, _)) = near.min_by(|a, b| a.1.total_cmp(&b.1)) {
                *hits.entry(j).or_default() += 1;
            }
        }
        let mut hits: Vec<(usize, usize)> = hits.into_iter().filter(|h| h.1 * 12 >= probes.len()).collect();
        hits.sort_unstable_by_key(|h| (std::cmp::Reverse(h.1), h.0));
        (front, hits)
    });
    if at[i].bend.is_some() {
        return (true, vec![]);
    }
    let all = |h: &[(usize, usize)]| h.iter().map(|h| h.1).sum::<usize>();
    sides.sort_by_key(|s| std::cmp::Reverse(all(&s.1)));
    let [(front, hits), _] = sides;
    (front, hits.into_iter().map(|h| h.0).collect())
}

fn flat(p: V3) -> P2 {
    pt(p.x, p.y)
}

/// Areas on another panel. They keep turning counter-clockwise when that turns them over.
fn moved(shape: &[Region], to: &dyn Fn(P2) -> P2) -> Vec<Region> {
    let ring = |r: &Vec<P2>, outer: bool| {
        let mut r: Vec<P2> = r.iter().map(|p| to(*p)).collect();
        if (poly::area(&r) > 0.0) != outer {
            r.reverse();
        }
        r
    };
    shape.iter().map(|r| Region { outer: ring(&r.outer, true), holes: r.holes.iter().map(|h| ring(h, false)).collect() }).collect()
}

const GLUE: [u8; 3] = [90, 90, 210];
const PARTNER: [u8; 3] = [168, 168, 232];

/// Shows the glue on a folded box: strong where it goes, light where it sticks to.
pub fn add(m: &mut Mesh, glue: &[Glued], t: f64) {
    for (spots, color) in [(glue.iter().map(|g| &g.on).collect::<Vec<_>>(), GLUE), (glue.iter().flat_map(|g| &g.to).collect(), PARTNER)] {
        let panel = m.places.len() + m.goods.len();
        m.goods.push(color);
        for spot in spots {
            let place = m.places[spot.panel].clone();
            // A little above the board, so that the board doesn't cover it.
            let z = if spot.front { 0.12 } else { -t - 0.12 };
            for (q, front) in spot.shape.iter().flat_map(|r| faces(&place, r)).filter(|f| f.1 == spot.front) {
                let n = place.normal(q[0]) * if front { 1.0 } else { -1.0 };
                m.tris.push(Tri { p: q.map(|p| place.at(p, z)), n: [n; 3], uv: q, surface: Surface::Goods, panel });
            }
        }
    }
}

/// Whether the glued side of the flap looks at the other panel, and doesn't lie behind it.
fn facing(turn: f64, front: bool, z: f64, t: f64) -> bool {
    let looks = turn * if front { 1.0 } else { -1.0 };
    // Above its printed side the flap has to look down, and below its inner side it has to look up.
    if z.abs() < (z + t).abs() {
        looks < 0.0
    } else {
        looks > 0.0
    }
}

/// Points spread over an area.
fn probes(r: &Region) -> Vec<P2> {
    let b = tayya_geom::BBox::of(r.outer.iter().copied());
    let n = 9;
    let grid = (0..n * n).map(|i| pt(b.min.x + b.w() * (f64::from(i % n) + 0.5) / f64::from(n), b.min.y + b.h() * (f64::from(i / n) + 0.5) / f64::from(n)));
    let mut out: Vec<P2> = grid.filter(|p| r.contains(*p)).collect();
    if out.is_empty() {
        out.push(poly::inner_point(&r.outer));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sequence::{auto_phases, state_at, total_time};
    use tayya_library::{board_for, designs, open_design};
    use tayya_model::project::DefCache;

    fn of(code: &str) -> (Structure, Vec<Glued>) {
        let d = designs().iter().find(|d| d.code == code).unwrap();
        let (p, id) = open_design(d, board_for(d.board));
        let ev = p.evaluate(id, &mut DefCache::default());
        let t = p.one_up(id).unwrap().material.real_thickness;
        let mut s = Structure::build(&p, &ev.objects, t);
        s.describe(&ev);
        let setup = Setup::new(&s, None);
        let phases = auto_phases(&s, &|_| String::new());
        let closed = state_at(&phases, total_time(&phases) + 1.0);
        let marks: Vec<Region> = s.panels.iter().filter(|p| p.name.to_lowercase().contains("glue")).map(|p| p.region.clone()).collect();
        assert!(!marks.is_empty(), "{code} has a glue flap");
        let g = glued(&s, &setup, &closed, t, &marks, 2.0);
        (s, g)
    }

    #[test]
    fn the_flap_of_a_carton_sticks_to_the_back_of_the_last_panel() {
        for code in ["A20.20.03.03", "FEFCO 0201", "A60.20.00.03"] {
            let (s, g) = of(code);
            let g = &g[0];
            assert!(g.on.front, "{code}: the printed side of the flap gets the glue");
            let [to] = &g.to[..] else { panic!("{code}: {:?}", g.to) };
            assert!(!to.front, "{code}: it sticks to the inner side");
            let flap = &s.panels[g.on.panel];
            let area: f64 = to.shape.iter().map(Region::area).sum();
            assert_ne!(to.panel, g.on.panel);
            assert!(g.area() < flap.area && (area - g.area()).abs() < g.area() * 0.1, "{code}: {area} and {}", g.area());
        }
    }
}
