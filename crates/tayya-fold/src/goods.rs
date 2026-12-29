//! Puts products into the folded box.

use crate::math::{v3, V3};
use crate::mesh::{Mesh, Setup, Surface, Tri, Wire};
use crate::sequence::{state_at, total_time, Angles};
use crate::structure::Structure;
use std::collections::HashMap;
use tayya_geom::pt;
use tayya_model::goods::{size_of, Goods, Shape, Spot};
use tayya_model::project::DrawingId;
use tayya_model::Phase;

/// Edges sharper than this stay sharp. Flatter ones look round.
const SMOOTH: f64 = 0.8;

/// The moment at which products appear: after the box is set up, before it is closed.
fn from(phases: &[Phase]) -> f64 {
    if phases.len() > 1 {
        total_time(&phases[..1])
    } else {
        0.0
    }
}

/// Another box of the project, folded, to stand in or on this one.
#[derive(Clone, Debug)]
pub struct Part {
    pub id: DrawingId,
    /// Its artwork stands beside that of the main box, and the triangles point there.
    pub body: Mesh,
}

impl Part {
    /// Length, width and height when it is turned like that.
    pub fn size(&self, g: &Goods) -> [f64; 3] {
        size_of(&self.stood(g))
    }
    fn stood(&self, g: &Goods) -> Vec<[[f64; 3]; 3]> {
        g.stood(self.body.tris.iter().map(|t| t.p.map(list)))
    }
}

/// Panels of other boxes have numbers from here on, so that nobody takes them for one of the main box.
pub const OTHERS: usize = 1 << 20;

fn list(p: V3) -> [f64; 3] {
    [p.x, p.y, p.z]
}
fn point(p: [f64; 3]) -> V3 {
    v3(p[0], p[1], p[2])
}

/// Length, width and height of one product, also when it is a part.
pub fn size(g: &Goods, parts: &[Part]) -> [f64; 3] {
    match g.shape {
        Shape::Part(id) => parts.iter().find(|p| p.id == id).map_or([0.0; 3], |p| p.size(g)),
        _ => size_of(&g.one()),
    }
}

/// Room that is left between two boxes side by side.
const APART: f64 = 20.0;

/// How far a group of that size stands from the middle of the inner floor.
fn stand(spot: Spot, (lo, hi): (V3, V3), group: [f64; 3]) -> V3 {
    let middle = (lo + hi) * 0.5;
    match spot {
        Spot::Inside => v3(0.0, 0.0, 0.0),
        Spot::OnTop => v3(middle.x, middle.y, hi.z),
        Spot::Beside => v3(hi.x + APART + group[0] / 2.0, middle.y, lo.z),
    }
}

/// Adds the products to the picture of the box at `time`.
#[allow(clippy::too_many_arguments)]
pub fn add(m: &mut Mesh, s: &Structure, setup: &Setup, phases: &[Phase], goods: &[Goods], parts: &[Part], time: f64, t: f64) {
    let shown: Vec<&Goods> = goods.iter().filter(|g| !g.hidden).collect();
    if shown.is_empty() || setup.trees.is_empty() || time + 1e-6 < from(phases) {
        return;
    }
    // The lowest piece holds the products. Its middle is known once it is folded.
    let Some(low) = lowest(setup) else { return };
    let root = setup.trees[low].0.root;
    let middle = middle_of(s, setup, &state_at(phases, total_time(phases) + 1.0), low, t);
    let spot = m.places[root].pose.o + middle;
    let mut others = OTHERS;
    let around = if shown.iter().any(|g| g.spot != Spot::Inside) { space(s, setup, phases, t) } else { None }.unwrap_or_default();
    for g in shown {
        if let Shape::Part(id) = g.shape {
            let Some(part) = parts.iter().find(|p| p.id == id) else { continue };
            let one = part.stood(g);
            let spot = spot + stand(g.spot, around, g.group_size(size_of(&one)));
            for at in g.places(size_of(&one)) {
                place(m, part, g, &one, spot + point(at), others);
                others += part.body.tris.iter().map(|t| t.panel + 1).max().unwrap_or(0);
            }
            continue;
        }
        let panel = s.panels.len() + m.goods.len();
        m.goods.push(g.color);
        let one = g.one();
        let places = g.places(size_of(&one));
        let spot = spot + stand(g.spot, around, g.group_size(size_of(&one)));
        let one = rounded(&one);
        for at in places {
            let at = spot + point(at);
            m.tris.extend(one.iter().map(|(p, n)| Tri { p: p.map(|p| p + at), n: *n, uv: [pt(0.0, 0.0); 3], surface: Surface::Goods, panel }));
        }
    }
    m.measure();
}

/// The space that the finished box takes up, from the middle of its inner floor.
pub fn space(s: &Structure, setup: &Setup, phases: &[Phase], t: f64) -> Option<(V3, V3)> {
    let low = lowest(setup)?;
    let closed = state_at(phases, total_time(phases) + 1.0);
    let places = crate::mesh::places(s, setup, &closed, t);
    let spot = places[setup.trees[low].0.root].pose.o + middle_of(s, setup, &closed, low, t);
    let (mut lo, mut hi) = (v3(f64::MAX, f64::MAX, f64::MAX), v3(f64::MIN, f64::MIN, f64::MIN));
    for (p, place) in s.panels.iter().zip(&places) {
        for w in p.region.outer.iter().flat_map(|q| [place.at(*q, 0.0), place.at(*q, -t)]) {
            lo = v3(lo.x.min(w.x), lo.y.min(w.y), lo.z.min(w.z));
            hi = v3(hi.x.max(w.x), hi.y.max(w.y), hi.z.max(w.z));
        }
    }
    Some((lo - spot, hi - spot))
}

/// The piece of board that holds the products.
fn lowest(setup: &Setup) -> Option<usize> {
    let level = |i: usize| setup.levels.as_ref().map_or(0.0, |l| l[i].abs());
    (0..setup.trees.len()).min_by(|&a, &b| level(a).total_cmp(&level(b)))
}

/// Puts one part at its place. `one` are its triangles as they stand, and `from` its first panel number.
fn place(m: &mut Mesh, part: &Part, g: &Goods, one: &[[[f64; 3]; 3]], at: V3, from: usize) {
    let turn = g.turned();
    let turn = |v: V3| point(turn(list(v)));
    let Some((first, stood)) = part.body.tris.first().zip(one.first()) else { return };
    // How far everything moved when it was put on the floor.
    let shift = point(stood[0]) - turn(first.p[0] * g.scale) + at;
    m.tris.extend(part.body.tris.iter().zip(one).map(|(t, p)| Tri { p: p.map(|p| point(p) + at), n: t.n.map(turn), panel: from + t.panel, ..*t }));
    let to = |p: V3| turn(p * g.scale) + shift;
    m.wires.extend(part.body.wires.iter().map(|w| Wire { a: to(w.a), b: to(w.b), on: w.on.map(|p| from + p), ..*w }));
}

/// Middle of the closed piece on its inner floor, from the origin of the panel that stays still.
fn middle_of(s: &Structure, setup: &Setup, closed: &Angles, piece: usize, t: f64) -> V3 {
    let places = crate::mesh::places(s, setup, closed, t);
    let root = setup.trees[piece].0.root;
    let piece = s.panels[root].piece;
    let (mut lo, mut hi) = (v3(f64::MAX, f64::MAX, f64::MAX), v3(f64::MIN, f64::MIN, f64::MIN));
    for (p, place) in s.panels.iter().zip(&places).filter(|x| x.0.piece == piece) {
        for q in &p.region.outer {
            let w = place.at(*q, -t);
            lo = v3(lo.x.min(w.x), lo.y.min(w.y), lo.z.min(w.z));
            hi = v3(hi.x.max(w.x), hi.y.max(w.y), hi.z.max(w.z));
        }
    }
    v3((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0, lo.z) - places[root].pose.o
}

/// Triangles with a direction for each corner, so that round parts look round.
fn rounded(tris: &[[[f64; 3]; 3]]) -> Vec<([V3; 3], [V3; 3])> {
    let key = |p: V3| [p.x, p.y, p.z].map(|v| (v * 100.0).round() as i64);
    let list: Vec<([V3; 3], V3)> =
        tris.iter().map(|t| t.map(|p| v3(p[0], p[1], p[2]))).map(|p| (p, (p[1] - p[0]).cross(p[2] - p[0]))).filter(|x| x.1.len() > 1e-9).collect();
    let mut around: HashMap<[i64; 3], Vec<V3>> = HashMap::new();
    for (p, n) in &list {
        p.iter().for_each(|p| around.entry(key(*p)).or_default().push(*n));
    }
    list.iter()
        .map(|(p, n)| {
            let flat = n.unit();
            let soft = |p: V3| around[&key(p)].iter().filter(|o| o.unit().dot(flat) > SMOOTH).fold(v3(0.0, 0.0, 0.0), |a, b| a + *b).unit();
            (*p, p.map(soft))
        })
        .collect()
}
