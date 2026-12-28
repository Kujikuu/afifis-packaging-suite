//! Turns a trimmed surface into triangles. The edges are laid out flat in the values (u, v) of the
//! surface, filled there, and lifted back. Points on the edges stay exactly where the edges have
//! them, so faces that share an edge meet without a gap.

use super::surface::Surface;
use super::vec::*;
use super::Tris;
use spade::{ConstrainedDelaunayTriangulation, HasPosition, Point2, Triangulation};

type Uv = [f64; 2];

/// A corner in the flat layout and its place in space.
#[derive(Clone, Copy, Debug)]
struct Corner {
    q: Uv,
    p: V,
}

#[derive(Clone)]
pub struct Face {
    pub surface: Surface,
    /// Whether the outside is the side the surface itself calls outside.
    pub same: bool,
    /// Whether the file is to be trusted on `same` and on the direction of the loops.
    pub sure: bool,
    /// Closed rows of points, without repeating the first one. Material is on their left.
    pub loops: Vec<Vec<V>>,
    /// The values to fill where no edge is the outer one. Loops are then holes.
    pub whole: Option<[[f64; 2]; 2]>,
}

struct Point {
    at: Point2<f64>,
    c: Corner,
}
impl HasPosition for Point {
    type Scalar = f64;
    fn position(&self) -> Point2<f64> {
        self.at
    }
}

fn swap(q: Uv) -> Uv {
    [q[1], q[0]]
}

fn area(l: &[Corner]) -> f64 {
    (0..l.len()).map(|i| (l[i].q, l[(i + 1) % l.len()].q)).map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum::<f64>() / 2.0
}

fn inside(l: &[Corner], q: Uv) -> bool {
    let mut odd = false;
    for i in 0..l.len() {
        let (a, b) = (l[i].q, l[(i + 1) % l.len()].q);
        if (a[1] > q[1]) != (b[1] > q[1]) && q[0] < a[0] + (q[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]) {
            odd = !odd;
        }
    }
    odd
}

fn shifted(l: &[Corner], by: Uv) -> Vec<Corner> {
    l.iter().map(|c| Corner { q: [c.q[0] + by[0], c.q[1] + by[1]], p: c.p }).collect()
}

/// An edge loop laid out flat. `turns` says how often it goes around the surface.
#[derive(Clone)]
struct Flat {
    corners: Vec<Corner>,
    turns: [i32; 2],
}

impl Face {
    /// Works out the direction of the loops where the file doesn't tell it.
    fn settled(mut self, tol: f64) -> Face {
        let mut turns = [0; 2];
        for (k, same) in [true, false].into_iter().enumerate() {
            self.same = same;
            let flats: Vec<Flat> = self.loops.iter().filter_map(|l| self.lay_flat(l, tol)).collect();
            turns[k] = flats.iter().map(|f| f.turns[0].abs() + f.turns[1].abs()).sum::<i32>();
            let big = flats.iter().map(|f| area(&f.corners)).max_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(1.0);
            if turns[k] == 0 && (big > 0.0) == same {
                return self;
            }
        }
        self.same = turns[0] <= turns[1];
        self
    }

    /// Adds the triangles of this face to `out`.
    pub fn mesh(&self, tol: f64, out: &mut Tris) {
        if self.sure {
            self.lay_out(tol, out);
        } else {
            self.clone().settled(tol).lay_out(tol, out);
        }
    }

    fn lay_out(&self, tol: f64, out: &mut Tris) {
        let mut flats: Vec<Flat> = self.loops.iter().filter_map(|l| self.lay_flat(l, tol)).collect();
        let (mut around, mut rings): (Vec<Flat>, Vec<Flat>) = flats.drain(..).partition(|f| f.turns != [0, 0]);
        let holes: Vec<Vec<Corner>> = rings.drain(..).map(|f| f.corners).filter(|l| l.len() > 2).collect();
        let mut fill: Vec<Vec<Corner>> = Vec::new();
        for axis in 0..2 {
            let (now, later): (Vec<Flat>, Vec<Flat>) = around.drain(..).partition(|f| f.turns[axis] != 0 && f.turns[1 - axis] == 0);
            around = later;
            fill.extend(self.bands(now, axis, &holes, tol));
        }
        if (holes.is_empty() || self.whole.is_some()) && fill.is_empty() {
            fill.extend(self.all_of_it(tol));
        }
        // Holes can be laid out one turn away from the shape they belong in.
        let mut rest = holes;
        if fill.is_empty() && !rest.is_empty() {
            let big = (0..rest.len()).max_by(|a, b| area(&rest[*a]).abs().total_cmp(&area(&rest[*b]).abs())).unwrap_or(0);
            // On a surface that closes on itself a lone hole means everything but the hole.
            let against = (area(&rest[big]) > 0.0) != self.same;
            if against && self.surface.period(0).is_some() && (self.surface.period(1).is_some() || self.surface.tips().len() == 2) {
                fill.extend(self.all_of_it(tol));
            } else {
                fill.push(rest.swap_remove(big));
            }
        }
        let turn = [self.surface.period(0), self.surface.period(1)];
        for hole in rest {
            let steps = |p: Option<f64>| -> &[f64] {
                if p.is_some() {
                    &[0.0, 1.0, -1.0, 2.0, -2.0]
                } else {
                    &[0.0]
                }
            };
            let tries = steps(turn[0]).iter().flat_map(|a| steps(turn[1]).iter().map(move |b| [*a, *b]));
            let moves = tries.map(|[a, b]| [a * turn[0].unwrap_or(0.0), b * turn[1].unwrap_or(0.0)]);
            let place = moves.map(|m| shifted(&hole, m)).max_by_key(|h| h.iter().filter(|c| fill.iter().any(|f| inside(f, c.q))).count());
            fill.push(place.unwrap_or(hole));
        }
        self.fill(&fill, tol, out);
    }

    /// Finds the values of every point of a loop. They run on over the seam instead of jumping
    /// back, and at a tip they follow the edge of the values.
    fn lay_flat(&self, l: &[V], tol: f64) -> Option<Flat> {
        let s = &self.surface;
        let turn = [s.period(0), s.period(1)];
        let tips = s.tips();
        let tip = |p: V| tips.iter().find(|t| t.2.dist(p) < tol * 0.02).copied();
        let start = l.iter().position(|p| tip(*p).is_none())?;
        let near = |mut q: Uv, to: Uv| {
            for i in 0..2 {
                if let Some(t) = turn[i] {
                    q[i] += ((to[i] - q[i]) / t).round() * t;
                }
            }
            q
        };
        let first = s.find(l[start], None);
        let mut out = vec![Corner { q: first, p: l[start] }];
        let (mut last, mut at_tip) = (first, None);
        for k in 1..=l.len() {
            let p = l[(start + k) % l.len()];
            if k < l.len() {
                if let Some((axis, value, place)) = tip(p) {
                    let mut q = last;
                    q[axis] = value;
                    q = near(q, last);
                    out.push(Corner { q, p: place });
                    at_tip = Some((axis, last));
                    last = q;
                    continue;
                }
            }
            let mut q = near(s.find(p, Some(last)), last);
            if let Some((axis, before)) = at_tip.take() {
                // Leaving a tip: the material has to stay on the left of the way along it.
                let free = 1 - axis;
                if let Some(t) = turn[free] {
                    let below = before[axis] < last[axis];
                    let forward = (below == (axis == 0)) == self.same;
                    let gap = q[free] - last[free];
                    if forward && gap < t * 1e-4 {
                        q[free] += t;
                    } else if !forward && gap > -t * 1e-4 {
                        q[free] -= t;
                    }
                }
                let mut along = q;
                along[axis] = last[axis];
                let (a, b) = (last, along);
                let p = out[out.len() - 1].p;
                let steps = turn[free].map_or(8, |t| ((b[free] - a[free]).abs() / t * 24.0).ceil() as usize).max(1);
                out.extend((1..=steps).map(|i| i as f64 / steps as f64).map(|w| Corner { q: [a[0] + (b[0] - a[0]) * w, a[1] + (b[1] - a[1]) * w], p }));
            }
            out.push(Corner { q, p });
            last = q;
        }
        let end = out.pop()?.q;
        let turns = std::array::from_fn(|i| turn[i].map_or(0, |t| ((end[i] - first[i]) / t).round() as i32));
        Some(Flat { corners: out, turns })
    }

    /// Points on the surface along a straight line in its values, ends left out.
    fn along(&self, a: Corner, b: Corner, tol: f64, deep: u32, out: &mut Vec<Corner>) {
        let q = [(a.q[0] + b.q[0]) / 2.0, (a.q[1] + b.q[1]) / 2.0];
        let m = Corner { q, p: self.surface.at(q) };
        if deep > 9 || (deep > 1 && off(a.p, b.p, m.p) < tol) {
            return;
        }
        self.along(a, m, tol, deep + 1, out);
        out.push(m);
        self.along(m, b, tol, deep + 1, out);
    }

    /// Shapes for loops that go all the way around, like the rims of a pipe. Two rims are joined
    /// by a seam, and a lone rim is joined to the tip it surrounds.
    fn bands(&self, rims: Vec<Flat>, axis: usize, holes: &[Vec<Corner>], tol: f64) -> Vec<Vec<Corner>> {
        if rims.is_empty() {
            return vec![];
        }
        let (across, turn) = (1 - axis, self.surface.period(axis).unwrap_or(1.0));
        let height = |f: &Flat| f.corners.iter().map(|c| c.q[across]).sum::<f64>() / f.corners.len() as f64;
        // Rims with their material above them, and those with it below.
        let up = |f: &Flat| ((f.turns[axis] > 0) == (axis == 0)) == self.same;
        let (mut low, mut high): (Vec<Flat>, Vec<Flat>) = rims.into_iter().partition(up);
        let both = low.len() + high.len() == 2;
        if both && (low.len() != 1 || !self.sure && height(&low[0]) > height(&high[0])) {
            // The direction of one of them is wrong.
            let mut all = [low, high].concat();
            all.sort_by(|a, b| height(a).total_cmp(&height(b)));
            high = all.split_off(1);
            low = all;
        }
        low.sort_by(|a, b| height(a).total_cmp(&height(b)));
        let mut out = Vec::new();
        let ends: Vec<(f64, Option<V>)> = {
            let tips: Vec<_> = self.surface.tips().into_iter().filter(|t| t.0 == across).map(|t| (t.1, Some(t.2))).collect();
            let edges = self.surface.range(across).filter(|_| self.surface.period(across).is_none());
            let edges = edges.into_iter().flatten().filter(|e| !tips.iter().any(|t| (t.0 - e).abs() < 1e-9)).map(|e| (e, None)).collect::<Vec<_>>();
            [tips, edges].concat()
        };
        let mut close = |a: Flat, b: Option<Flat>, upwards: bool| {
            let level = height(&a);
            let a = forward(a, axis);
            let seam = self.cut(&a, axis, turn, holes);
            let mut a: Vec<Corner> = a[seam..].iter().copied().chain(shifted(&a[..seam], step(axis, turn))).collect();
            let end = shifted(&a[..1], step(axis, turn))[0];
            a.push(end);
            let b: Vec<Corner> = match b {
                Some(b) => {
                    let b = forward(b, axis);
                    let gap = |c: &Corner| ((a[0].q[axis] - c.q[axis]) / turn).round() * turn + c.q[axis] - a[0].q[axis];
                    let k = (0..b.len()).min_by(|i, j| gap(&b[*i]).abs().total_cmp(&gap(&b[*j]).abs())).unwrap_or(0);
                    let mut b: Vec<Corner> = b[k..].iter().copied().chain(shifted(&b[..k], step(axis, turn))).collect();
                    b.push(shifted(&b[..1], step(axis, turn))[0]);
                    let by = a[0].q[axis] + gap(&b[0]) - b[0].q[axis];
                    let mut m = step(axis, by);
                    if let Some(t) = self.surface.period(across) {
                        // Around a ring the second rim lies less than a turn further on.
                        let d = b[0].q[across] - a[0].q[across];
                        m[across] = d.rem_euclid(t) - d;
                    }
                    shifted(&b, m)
                }
                None => {
                    let side = ends.iter().filter(|e| (e.0 > level) == upwards).min_by(|x, y| (x.0 - level).abs().total_cmp(&(y.0 - level).abs()));
                    let Some((value, tip)) = side else { return };
                    let n = 24;
                    (0..=n)
                        .map(|i| {
                            let mut q = a[0].q;
                            q[axis] += turn * i as f64 / n as f64;
                            q[across] = *value;
                            Corner { q, p: tip.unwrap_or_else(|| self.surface.at(q)) }
                        })
                        .collect()
                }
            };
            let mut seam = Vec::new();
            self.along(a[0], b[0], tol, 0, &mut seam);
            let far = shifted(&seam, step(axis, turn));
            out.push(a.into_iter().chain(far).chain(b.into_iter().rev()).chain(seam.into_iter().rev()).collect::<Vec<_>>());
        };
        let ring = self.surface.period(across).is_some();
        for a in low {
            let level = height(&a);
            let above = (0..high.len()).filter(|i| ring || height(&high[*i]) > level).min_by(|i, j| {
                let gap = |i: usize| {
                    let d = height(&high[i]) - level;
                    self.surface.period(across).map_or(d, |t| d.rem_euclid(t))
                };
                gap(*i).total_cmp(&gap(*j))
            });
            let b = above.map(|i| high.swap_remove(i));
            close(a, b, true);
        }
        for b in high {
            close(b, None, false);
        }
        out
    }

    /// The corner of a rim where the seam runs into the fewest holes.
    fn cut(&self, rim: &[Corner], axis: usize, turn: f64, holes: &[Vec<Corner>]) -> usize {
        let spans: Vec<[f64; 2]> = holes
            .iter()
            .map(|h| h.iter().fold([f64::MAX, f64::MIN], |s, c| [s[0].min(c.q[axis]), s[1].max(c.q[axis])]))
            .map(|[a, b]| [a - turn * 0.002, b + turn * 0.002])
            .collect();
        let hits = |c: &Corner| spans.iter().filter(|s| (c.q[axis] - s[0]).rem_euclid(turn) <= s[1] - s[0]).count();
        (0..rim.len()).min_by_key(|i| hits(&rim[*i])).unwrap_or(0)
    }

    /// The outline of the whole surface, for a face without edges.
    fn all_of_it(&self, tol: f64) -> Option<Vec<Corner>> {
        let side = |i: usize| self.whole.map(|w| w[i]).or(self.surface.range(i));
        let ([a, b], [c, d]) = (side(0)?, side(1)?);
        let corners = [[a, c], [b, c], [b, d], [a, d]].map(|q| Corner { q, p: self.surface.at(q) });
        let tips = self.surface.tips();
        let mut out = Vec::new();
        for i in 0..4 {
            let (from, to) = (corners[i], corners[(i + 1) % 4]);
            out.push(from);
            let stuck = tips.iter().any(|t| (from.q[t.0] - t.1).abs() < 1e-9 && (to.q[t.0] - t.1).abs() < 1e-9);
            if stuck {
                out.extend(
                    (1..24)
                        .map(|k| k as f64 / 24.0)
                        .map(|w| Corner { q: [from.q[0] + (to.q[0] - from.q[0]) * w, from.q[1] + (to.q[1] - from.q[1]) * w], p: from.p }),
                );
            } else {
                self.along(from, to, tol, 0, &mut out);
            }
        }
        Some(out)
    }

    /// Fills the shapes, puts points inside where the surface bends, and lifts all of it.
    fn fill(&self, shapes: &[Vec<Corner>], tol: f64, out: &mut Tris) {
        let all = || shapes.iter().flatten();
        let mut lo = [f64::MAX; 2];
        let mut hi = [f64::MIN; 2];
        for c in all() {
            for i in 0..2 {
                lo[i] = lo[i].min(c.q[i]);
                hi[i] = hi[i].max(c.q[i]);
            }
        }
        if !(hi[0] > lo[0] && hi[1] > lo[1]) || !lo.iter().chain(&hi).all(|x| x.is_finite()) {
            return;
        }
        // Stretch the values so that distances are close to the real ones.
        let flat = matches!(self.surface, Surface::Plane(_));
        let scale: [f64; 2] = std::array::from_fn(|i| {
            if flat {
                return 1.0;
            }
            let mut sum = 0.0;
            for a in 0..3 {
                for b in 0..4 {
                    let q = |b: usize| {
                        let mut q = [0.0; 2];
                        q[i] = lo[i] + (hi[i] - lo[i]) * b as f64 / 4.0;
                        q[1 - i] = lo[1 - i] + (hi[1 - i] - lo[1 - i]) * (a as f64 + 0.5) / 3.0;
                        q
                    };
                    sum += self.surface.at(q(b)).dist(self.surface.at(q(b + 1)));
                }
            }
            (sum / 3.0 / (hi[i] - lo[i])).max(1e-9 / (hi[i] - lo[i]))
        });
        let put = |c: Corner| Point { at: Point2::new((c.q[0] - lo[0]) * scale[0], (c.q[1] - lo[1]) * scale[1]), c };
        let mut net: ConstrainedDelaunayTriangulation<Point> = ConstrainedDelaunayTriangulation::new();
        for l in shapes {
            let ids: Vec<_> = l.iter().filter_map(|c| net.insert(put(*c)).ok()).collect();
            for i in 0..ids.len() {
                let (a, b) = (ids[i], ids[(i + 1) % ids.len()]);
                if a != b {
                    net.try_add_constraint(a, b);
                }
            }
        }
        // Points of a straight rim are off the line by a hair, which leaves slivers next to it.
        // What is that close to a rim does not count as inside.
        let hair = 1e-7 * ((hi[0] - lo[0]) * scale[0]).hypot((hi[1] - lo[1]) * scale[1]);
        let at_rim = |q: Uv| {
            let flat = |q: Uv| v((q[0] - lo[0]) * scale[0], (q[1] - lo[1]) * scale[1], 0.0);
            shapes.iter().any(|l| (0..l.len()).any(|i| off(flat(l[i].q), flat(l[(i + 1) % l.len()].q), flat(q)) < hair))
        };
        let within = |q: Uv| shapes.iter().filter(|l| inside(l, q)).count() % 2 == 1 && !at_rim(q);
        if !flat {
            let stops: [Vec<f64>; 2] = std::array::from_fn(|i| self.surface.stops(i, lo[i], hi[i]));
            for a in &stops[0] {
                for b in &stops[1] {
                    if within([*a, *b]) {
                        let _ = net.insert(put(Corner { q: [*a, *b], p: self.surface.at([*a, *b]) }));
                    }
                }
            }
            for _ in 0..12 {
                let mut more = Vec::new();
                for e in net.undirected_edges().filter(|e| !e.is_constraint_edge()) {
                    let [a, b] = e.vertices().map(|v| v.data().c);
                    let q = [(a.q[0] + b.q[0]) / 2.0, (a.q[1] + b.q[1]) / 2.0];
                    let p = self.surface.at(q);
                    if off(a.p, b.p, p) > tol * 1.5 && within(q) {
                        more.push(Corner { q, p });
                    }
                }
                if more.is_empty() || net.num_vertices() > 60_000 {
                    break;
                }
                for c in more {
                    let _ = net.insert(put(c));
                }
            }
        }
        for f in net.inner_faces() {
            let c = f.vertices().map(|v| v.data().c);
            if within(std::array::from_fn(|i| (c[0].q[i] + c[1].q[i] + c[2].q[i]) / 3.0)) {
                let [a, b, d] = c.map(|c| c.p);
                if (b - a).cross(d - a).len() > 1e-14 {
                    let t = if self.same { [a, b, d] } else { [a, d, b] };
                    out.push(t.map(|p| p.0.map(|x| x as f32)));
                }
            }
        }
    }
}

/// A rim that runs towards higher values.
fn forward(f: Flat, axis: usize) -> Vec<Corner> {
    let mut c = f.corners;
    if f.turns[axis] < 0 {
        c.reverse();
    }
    c
}

fn step(axis: usize, by: f64) -> Uv {
    if axis == 0 {
        [by, 0.0]
    } else {
        swap([by, 0.0])
    }
}

/// Distance of `p` from the straight line between `a` and `b`.
fn off(a: V, b: V, p: V) -> f64 {
    let d = b - a;
    let t = if d.dot(d) > 1e-18 { ((p - a).dot(d) / d.dot(d)).clamp(0.0, 1.0) } else { 0.0 };
    (a + d * t).dist(p)
}
