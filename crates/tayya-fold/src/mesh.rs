use crate::bend::{bends, possible, Bend, Place};
use crate::math::{v3, Pose, V3};
use crate::sequence::Angles;
use crate::structure::{Hinge, Structure, Tree};
use std::collections::BTreeSet;
use tayya_geom::{poly, pt, P2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Front,
    Back,
    Edge,
    /// A product in the box.
    Goods,
}

#[derive(Clone, Copy, Debug)]
pub struct Tri {
    pub p: [V3; 3],
    pub n: [V3; 3],
    /// Place on the flat sheet. On cut edges: length along the edge and depth in the board.
    pub uv: [P2; 3],
    pub surface: Surface,
    pub panel: usize,
}

/// A line drawn over the surface.
#[derive(Clone, Copy, Debug)]
pub struct Wire {
    pub a: V3,
    pub b: V3,
    pub fold: bool,
    /// Panels it lies on: their own surface never hides it.
    pub on: [usize; 2],
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub tris: Vec<Tri>,
    pub wires: Vec<Wire>,
    /// Where each panel is, and how it curves.
    pub places: Vec<Place>,
    /// Colours of the products. Their panel numbers follow those of the box.
    pub goods: Vec<[u8; 3]>,
    pub min: V3,
    pub max: V3,
}

impl Mesh {
    /// Works out the space that everything takes up.
    pub fn measure(&mut self) {
        (self.min, self.max) = (v3(f64::MAX, f64::MAX, f64::MAX), v3(f64::MIN, f64::MIN, f64::MIN));
        for p in self.tris.iter().flat_map(|t| t.p) {
            self.min = v3(self.min.x.min(p.x), self.min.y.min(p.y), self.min.z.min(p.z));
            self.max = v3(self.max.x.max(p.x), self.max.y.max(p.y), self.max.z.max(p.z));
        }
        if self.tris.is_empty() {
            (self.min, self.max) = (v3(0.0, 0.0, 0.0), v3(1.0, 1.0, 1.0));
        }
    }
}

/// Which panels stay still and how each piece of board stands.
#[derive(Clone, Debug)]
pub struct Setup {
    pub trees: Vec<(Tree, Pose)>,
    /// Height order of each piece, when the pieces are shown one above the other.
    pub levels: Option<Vec<f64>>,
    /// How high each piece sits above its level.
    pub lifts: Vec<f64>,
}

impl Setup {
    pub fn new(s: &Structure, base: Option<u64>) -> Setup {
        let mut trees = Vec::new();
        for piece in 0..s.pieces {
            let chosen = base.and_then(|k| s.panel_by_key(k)).filter(|&i| s.panels[i].piece == piece);
            let Some(root) = chosen.or_else(|| s.best_root(piece)) else { continue };
            // Local axes: x and y on the sheet, z towards the printed side.
            let upright = s.stands_up(piece);
            let pose = if let Some((_, stand)) = s.stands.iter().find(|x| x.0 == root) {
                // Turn the sheet until `up` points up, then lean it back.
                let up = stand.up.unit();
                let (sin, cos) = stand.lean.to_radians().sin_cos();
                let (right, rise) = (v3(1.0, 0.0, 0.0), v3(0.0, sin, cos));
                let (x, y) = (right * up.y + rise * up.x, right * -up.x + rise * up.y);
                Pose { x, y, z: x.cross(y), o: v3(0.0, 0.0, 0.0) }
            } else if upright {
                Pose { x: v3(1.0, 0.0, 0.0), y: v3(0.0, 0.0, 1.0), z: v3(0.0, -1.0, 0.0), o: v3(0.0, 0.0, 0.0) }
            } else {
                Pose { x: v3(-1.0, 0.0, 0.0), y: v3(0.0, 1.0, 0.0), z: v3(0.0, 0.0, -1.0), o: v3(0.0, 0.0, 0.0) }
            };
            trees.push((s.tree(root), pose));
        }
        // Two trays of nearly the same size are a base and its lid.
        let known: Vec<f64> = trees.iter().filter_map(|(t, _)| s.stands.iter().find(|x| x.0 == t.root).map(|x| x.1.level)).collect();
        let stacked = known.iter().filter(|l| **l >= 0.0).count() > 1 && known.len() == trees.len();
        let mut levels = stacked.then_some(known);
        if levels.is_none() && trees.len() == 2 && (0..2).all(|i| !s.stands_up(i)) {
            let size = |i: usize| s.panels[trees[i].0.root].area;
            let (a, b) = (size(0), size(1));
            if a.min(b) / a.max(b) > 0.7 {
                let l = usize::from(b > a);
                levels = Some(if l == 1 { vec![0.0, 1.0] } else { vec![1.0, 0.0] });
                trees[l].1 = Pose { x: v3(1.0, 0.0, 0.0), y: v3(0.0, 1.0, 0.0), z: v3(0.0, 0.0, 1.0), o: v3(0.0, 0.0, 0.0) };
            }
        }
        let lifts = trees.iter().map(|(t, _)| s.stands.iter().find(|x| x.0 == t.root).map_or(0.0, |x| x.1.lift)).collect();
        Setup { trees, levels, lifts }
    }
}

/// Where each panel is for the given fold angles.
pub fn places(s: &Structure, setup: &Setup, angles: &Angles, t: f64) -> Vec<Place> {
    let (local, bends) = steps(s, setup, angles, t);
    let mut out: Vec<Place> = bends.into_iter().map(|bend| Place { pose: Pose::ID, bend }).collect();
    for (tree, start) in &setup.trees {
        out[tree.root].pose = *start;
        for &(child, _, parent) in &tree.links {
            out[child].pose = out[parent].pose.then_inner(&local[child]);
        }
    }
    out
}

/// Movement of every panel relative to the one it hangs on, and how each panel curves.
pub fn steps(s: &Structure, setup: &Setup, angles: &Angles, t: f64) -> (Vec<Pose>, Vec<Option<Bend>>) {
    let angle = |h: &Hinge| if h.bends { possible(h, angles.get(&h.key).copied().unwrap_or(0.0)) } else { 0.0 };
    let mut local = vec![Pose::ID; s.panels.len()];
    let mut curves = vec![None; s.panels.len()];
    for (tree, _) in &setup.trees {
        bends(s, tree.root, &tree.links, &angle, t, &mut curves);
        for &(child, h, parent) in &tree.links {
            let hinge = &s.hinges[h];
            let deg = angle(hinge);
            // A curved panel takes its fold lines along, away from where they are on the sheet.
            let z = if deg >= 0.0 { -t } else { 0.0 };
            let carry = |b: &Option<Bend>| b.as_ref().filter(|_| hinge.curve.is_empty()).map_or(Pose::ID, |b| b.carry(hinge, z));
            local[child] = carry(&curves[parent]).then_inner(&fold(hinge, child, deg, t)).then_inner(&carry(&curves[child]).inverse());
        }
    }
    (local, curves)
}

/// Turn of one panel around the fold line that carries it.
fn fold(h: &Hinge, child: usize, deg: f64, t: f64) -> Pose {
    // Board bends around its inner face, so the axis is there. Backward folds use the printed face.
    let z = if deg >= 0.0 { -t } else { 0.0 };
    let (p, q) = (v3(h.p.x, h.p.y, z), v3(h.q.x, h.q.y, z));
    let left = h.b == child;
    let turn = Pose::turn(p, q - p, if left { -deg } else { deg }.to_radians());
    let share = if h.info.angle.abs() > 0.01 { (deg / h.info.angle).clamp(0.0, 1.0) } else { 0.0 };
    turn.then_inner(&Pose::shift(v3(0.0, 0.0, -h.info.inset * t * share)))
}

/// Puts the pieces one above the other with a gap between them. Pieces of one level share a place.
/// Pieces without a level (-1) stand next to them.
fn stack(s: &Structure, m: &mut Mesh, extents: &[(V3, V3)], levels: &[f64], lifts: &[f64]) {
    let size = |i: usize| extents[i].1 - extents[i].0;
    // The gap follows the lower parts, or a tall display would fall apart.
    let (mut order, aside): (Vec<usize>, Vec<usize>) = (0..levels.len()).partition(|&i| levels[i] >= 0.0);
    let mut heights: Vec<f64> = order.iter().map(|&i| size(i).z).collect();
    heights.sort_by(f64::total_cmp);
    let gap = heights[heights.len() - 1].min(heights[0] * 2.5) * 0.35;
    order.sort_by(|a, b| levels[*a].total_cmp(&levels[*b]));
    let (mut floor, mut top, mut now) = (0.0_f64, 0.0_f64, f64::NAN);
    // Pieces were put side by side before, each starting where the last one ended.
    let mut starts = Vec::new();
    let mut right = 0.0;
    for i in 0..levels.len() {
        starts.push(right);
        right += size(i).x + size(i).x.max(size(i).y) * 0.25;
    }
    let mut place = |i: usize, x: f64, z: f64| {
        for (k, _) in s.panels.iter().enumerate().filter(|(_, p)| p.piece == i) {
            m.places[k].pose.o = m.places[k].pose.o + v3(x - starts[i], 0.0, z);
        }
    };
    let width = order.iter().map(|&i| size(i).x).fold(0.0, f64::max);
    for i in order {
        if levels[i] != now {
            floor = if now.is_nan() { 0.0 } else { top + gap };
            now = levels[i];
        }
        top = top.max(floor + lifts[i] + size(i).z);
        place(i, -size(i).x / 2.0, floor + lifts[i]);
    }
    let mut right = width * 0.75;
    for i in aside {
        place(i, right, 0.0);
        right += size(i).x * 1.25;
    }
}

/// Builds the solid board: both faces, cut edges and rounded folds.
pub fn build(s: &Structure, setup: &Setup, angles: &Angles, t: f64, hidden: &BTreeSet<u64>) -> Mesh {
    build_in_parts(s, setup, angles, t, hidden, None)
}

/// Like `build`. With `parts`, every fold is made of that many pieces at any angle, so that all
/// moments of the folding have the same triangles.
pub fn build_in_parts(s: &Structure, setup: &Setup, angles: &Angles, t: f64, hidden: &BTreeSet<u64>, parts: Option<usize>) -> Mesh {
    let t = t.max(0.05);
    let mut m = Mesh { places: places(s, setup, angles, t), ..Default::default() };
    // Pieces side by side: move each one next to the last.
    let mut right = 0.0;
    let mut extents: Vec<(V3, V3)> = Vec::new();
    for (piece, (_, _)) in setup.trees.iter().enumerate() {
        let (mut lo, mut hi) = (v3(f64::MAX, f64::MAX, f64::MAX), v3(f64::MIN, f64::MIN, f64::MIN));
        for (i, p) in s.panels.iter().enumerate().filter(|(_, p)| p.piece == piece) {
            for q in &p.region.outer {
                let w = m.places[i].at(*q, 0.0);
                lo = v3(lo.x.min(w.x), lo.y.min(w.y), lo.z.min(w.z));
                hi = v3(hi.x.max(w.x), hi.y.max(w.y), hi.z.max(w.z));
            }
        }
        extents.push((lo, hi));
        let move_by = v3(right - lo.x, -(lo.y + hi.y) / 2.0, -lo.z);
        for (i, _) in s.panels.iter().enumerate().filter(|(_, p)| p.piece == piece) {
            m.places[i].pose.o = m.places[i].pose.o + move_by;
        }
        right += hi.x - lo.x + (hi.x - lo.x).max(hi.y - lo.y) * 0.25;
    }
    if let Some(levels) = &setup.levels {
        stack(s, &mut m, &extents, levels, &setup.lifts);
    }

    for (i, panel) in s.panels.iter().enumerate() {
        if hidden.contains(&panel.key) {
            continue;
        }
        let place = m.places[i].clone();
        for (q, front) in faces(&place, &panel.region) {
            let (z, sign, surface) = if front { (0.0, 1.0, Surface::Front) } else { (-t, -1.0, Surface::Back) };
            m.tris.push(Tri { p: q.map(|p| place.at(p, z)), n: q.map(|p| place.normal(p) * sign), uv: q, surface, panel: i });
        }
        let mut run = 0.0;
        for &(a, b, joined) in &panel.border {
            let len = a.dist(b);
            for part in place.slice(&[a, b]).iter().filter(|_| !joined) {
                let (c, d) = (part[0], part[1]);
                // The inside is on the left of a→b, so the outward direction is on the right.
                let (fc, fd, bc, bd) = (place.at(c, 0.0), place.at(d, 0.0), place.at(c, -t), place.at(d, -t));
                let out = (fd - fc).cross(place.normal(c.lerp(d, 0.5))).unit();
                let (u0, u1) = (run + a.dist(c), run + a.dist(d));
                quad(&mut m.tris, [bc, bd, fd, fc], out, [pt(u0, t), pt(u1, t), pt(u1, 0.0), pt(u0, 0.0)], Surface::Edge, i);
                m.wires.push(Wire { a: fc, b: fd, fold: false, on: [i, i] });
                m.wires.push(Wire { a: bc, b: bd, fold: false, on: [i, i] });
            }
            run += len;
        }
    }
    for (i, a, b) in s.slits.iter().filter(|l| !hidden.contains(&s.panels[l.0].key)) {
        let place = &m.places[*i];
        for part in place.slice(&[*a, *b]) {
            for z in [0.02, -t - 0.02] {
                m.wires.push(Wire { a: place.at(part[0], z), b: place.at(part[1], z), fold: false, on: [*i, *i] });
            }
        }
    }
    for (i, a, b) in &s.surface_lines {
        if !hidden.contains(&s.panels[*i].key) {
            let place = &m.places[*i];
            for part in place.slice(&[*a, *b]) {
                m.wires.push(Wire { a: place.at(part[0], 0.02), b: place.at(part[1], 0.02), fold: true, on: [*i, *i] });
            }
        }
    }
    // Rounded outside of every fold.
    for h in &s.hinges {
        if hidden.contains(&s.panels[h.a].key) || hidden.contains(&s.panels[h.b].key) {
            continue;
        }
        let (a, b) = (m.places[h.a].clone(), m.places[h.b].clone());
        let line = if h.curve.is_empty() { vec![h.p, h.q] } else { h.curve.clone() };
        for w in line.windows(2) {
            for part in a.slice(w) {
                round_fold(&mut m, h, [&a, &b], [part[0], part[1]], t, parts);
            }
        }
    }
    m.measure();
    m
}

/// Triangles of the printed side (true) and of the back, each seen from its own side.
pub(crate) fn faces(place: &Place, region: &tayya_geom::poly::Region) -> Vec<([P2; 3], bool)> {
    let (pts, tris) = poly::triangulate(region);
    let mut out = Vec::new();
    for tri in tris {
        for part in place.slice(&tri.map(|k| pts[k])) {
            for k in 2..part.len() {
                let q = [part[0], part[k - 1], part[k]];
                let turn = (q[1] - q[0]).cross(q[2] - q[0]);
                if turn.abs() < 1e-9 {
                    continue;
                }
                let q = if turn > 0.0 { q } else { [q[0], q[2], q[1]] };
                out.push((q, true));
                out.push(([q[0], q[2], q[1]], false));
            }
        }
    }
    out
}

/// The outside of one straight part of a fold, between the panels at `places`.
fn round_fold(m: &mut Mesh, h: &Hinge, places: [&Place; 2], line: [P2; 2], t: f64, parts: Option<usize>) {
    let [pa, pb] = places;
    let mid = line[0].lerp(line[1], 0.5);
    // Outer edge lines on both panels: the printed face when folding inwards.
    for (z, sign, surface) in [(0.0, 1.0, Surface::Front), (-t, -1.0, Surface::Back)] {
        let (a0, a1, b0, b1) = (pa.at(line[0], z), pa.at(line[1], z), pb.at(line[0], z), pb.at(line[1], z));
        if surface == Surface::Front && h.bends {
            m.wires.push(Wire { a: a0, b: a1, fold: true, on: [h.a, h.b] });
        }
        let (na, nb) = (pa.normal(mid) * sign, pb.normal(mid) * sign);
        if parts.is_none() && (a0 - b0).len() < 1e-4 && (a1 - b1).len() < 1e-4 {
            continue;
        }
        // The axis is one board thickness below the outer face.
        let (c0, c1) = (a0 - na * t, a1 - na * t);
        let turn = na.dot(nb).clamp(-1.0, 1.0).acos();
        let n = parts.unwrap_or(((turn / 0.26).ceil() as usize).clamp(1, 12));
        let mut last = (a0, a1, na);
        for k in 1..=n {
            let f = k as f64 / n as f64;
            let dir = if turn < 1e-6 { na } else { (na * ((1.0 - f) * turn).sin() + nb * (f * turn).sin()) * (1.0 / turn.sin().max(1e-6)) };
            let dir = if turn > 3.1 { Pose::turn(v3(0.0, 0.0, 0.0), a1 - a0, turn * f * swing(na, a1 - a0, a0, b0)).dir(na) } else { dir.unit() };
            let slip0 = (b0 - (c0 + nb * t)) * f;
            let slip1 = (b1 - (c1 + nb * t)) * f;
            let now = if k == n { (b0, b1, nb) } else { (c0 + dir * t + slip0, c1 + dir * t + slip1, dir) };
            let q = [last.0, last.1, now.1, now.0];
            let facing = (q[1] - q[0]).cross(q[3] - q[0]).dot(last.2 + now.2) >= 0.0;
            let ns = [last.2, last.2, now.2, now.2];
            let us = [line[0], line[1], line[1], line[0]];
            for tri in [[0, 1, 2], [0, 2, 3]] {
                let tri = if facing { tri } else { [tri[0], tri[2], tri[1]] };
                m.tris.push(Tri { p: tri.map(|v| q[v]), n: tri.map(|v| ns[v]), uv: tri.map(|v| us[v]), surface, panel: h.a });
            }
            last = now;
        }
    }
}

/// For a fold that goes all the way back, which way round the outside runs.
fn swing(na: V3, axis: V3, a: V3, b: V3) -> f64 {
    // The far face ends up two thicknesses below, so turn towards it on the outer side.
    let out = axis.unit().cross(na);
    if (b - a).dot(out).abs() < 1e-9 {
        1.0
    } else {
        (b - a).dot(out).signum()
    }
}

fn quad(out: &mut Vec<Tri>, q: [V3; 4], n: V3, uv: [P2; 4], surface: Surface, panel: usize) {
    let facing = (q[1] - q[0]).cross(q[3] - q[0]).dot(n) >= 0.0;
    for tri in [[0, 1, 2], [0, 2, 3]] {
        let tri = if facing { tri } else { [tri[0], tri[2], tri[1]] };
        out.push(Tri { p: tri.map(|v| q[v]), n: [n; 3], uv: tri.map(|v| uv[v]), surface, panel });
    }
}
