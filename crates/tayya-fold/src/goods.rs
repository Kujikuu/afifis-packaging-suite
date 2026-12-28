//! Puts products into the folded box.

use crate::math::{v3, V3};
use crate::mesh::{Mesh, Setup, Surface, Tri};
use crate::sequence::{state_at, total_time, Angles};
use crate::structure::Structure;
use std::collections::HashMap;
use tayya_geom::pt;
use tayya_model::{Goods, Phase};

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

/// Adds the products to the picture of the box at `time`.
#[allow(clippy::too_many_arguments)]
pub fn add(m: &mut Mesh, s: &Structure, setup: &Setup, phases: &[Phase], goods: &[Goods], time: f64, t: f64) {
    let shown: Vec<&Goods> = goods.iter().filter(|g| !g.hidden).collect();
    if shown.is_empty() || setup.trees.is_empty() || time + 1e-6 < from(phases) {
        return;
    }
    // The lowest piece holds the products. Its middle is known once it is folded.
    let levels = setup.levels.as_ref();
    let low = (0..setup.trees.len()).min_by(|&a, &b| levels.map_or(0.0, |l| l[a].abs()).total_cmp(&levels.map_or(0.0, |l| l[b].abs()))).unwrap_or(0);
    let root = setup.trees[low].0.root;
    let middle = middle_of(s, setup, &state_at(phases, total_time(phases) + 1.0), low, t);
    let spot = m.places[root].pose.o + middle;
    for g in shown {
        let panel = s.panels.len() + m.goods.len();
        m.goods.push(g.color);
        let one = rounded(&g.one());
        for at in g.places() {
            let at = spot + v3(at[0], at[1], at[2]);
            m.tris.extend(one.iter().map(|(p, n)| Tri { p: p.map(|p| p + at), n: *n, uv: [pt(0.0, 0.0); 3], surface: Surface::Goods, panel }));
        }
    }
    m.measure();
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
