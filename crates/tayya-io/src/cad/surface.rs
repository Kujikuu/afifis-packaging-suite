//! Surfaces: a point for every pair of values (u, v), and the way back from a point to its values.

use super::curve::*;
use super::vec::*;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Debug)]
pub enum Surface {
    Plane(Frame),
    /// `slope` is how fast the radius grows with height: 0 for a cylinder.
    Cone {
        f: Frame,
        r: f64,
        slope: f64,
    },
    Sphere {
        f: Frame,
        r: f64,
    },
    Torus {
        f: Frame,
        big: f64,
        small: f64,
    },
    /// A curve pushed along a direction. `flat` is the curve seen along it.
    Push {
        curve: Curve,
        flat: Curve,
        dir: V,
    },
    /// A curve turned around the z of the frame. u is the angle, v goes along the curve.
    Turn {
        curve: Curve,
        f: Frame,
    },
    Nurbs(Box<Patch>),
    Offset(Box<Surface>, f64),
}

/// A rational B-spline surface.
#[derive(Clone, Debug)]
pub struct Patch {
    pub degree: [usize; 2],
    pub knots: [Vec<f64>; 2],
    /// `points[u][v]`
    pub points: Vec<Vec<[f64; 4]>>,
    closed: [bool; 2],
    /// Points all over the surface, to find the nearest one fast.
    net: Vec<([f64; 2], V)>,
}

impl Patch {
    pub fn new(degree: [usize; 2], knots: [Vec<f64>; 2], points: Vec<Vec<[f64; 4]>>) -> Option<Patch> {
        let rows = points.first()?.len();
        if points.iter().any(|r| r.len() != rows) || !knots_fit(&knots[0], degree[0], points.len()) || !knots_fit(&knots[1], degree[1], rows) {
            return None;
        }
        let mut p = Patch { degree, knots, points, closed: [false; 2], net: Vec::new() };
        let (us, vs) = (p.stops(0, 3), p.stops(1, 3));
        p.net = us.iter().flat_map(|u| vs.iter().map(move |v| [*u, *v])).map(|q| (q, p.at(q))).collect();
        let size = extent(p.net.iter().map(|n| n.1));
        for axis in 0..2 {
            let [lo, hi] = p.domain(axis);
            let other = if axis == 0 { &vs } else { &us };
            let end = |t: f64, w: f64| p.at(if axis == 0 { [t, w] } else { [w, t] });
            p.closed[axis] = other.iter().all(|w| end(lo, *w).dist(end(hi, *w)) < size * 1e-6);
        }
        Some(p)
    }
    fn domain(&self, axis: usize) -> [f64; 2] {
        let count = if axis == 0 { self.points.len() } else { self.points[0].len() };
        [self.knots[axis][self.degree[axis]], self.knots[axis][count]]
    }
    fn at(&self, uv: [f64; 2]) -> V {
        let place = |axis: usize| {
            let [lo, hi] = self.domain(axis);
            let t = if self.closed[axis] && !(lo..=hi).contains(&uv[axis]) { lo + (uv[axis] - lo).rem_euclid(hi - lo) } else { uv[axis].clamp(lo, hi) };
            let count = if axis == 0 { self.points.len() } else { self.points[0].len() };
            (t, span(&self.knots[axis], self.degree[axis], count, t))
        };
        let ((u, ku), (w, kw)) = (place(0), place(1));
        let [du, dv] = self.degree;
        project(de_boor(&self.knots[0], du, ku, u, |i| {
            let row = &self.points[i + ku - du];
            de_boor(&self.knots[1], dv, kw, w, |j| row[j + kw - dv])
        }))
    }
    fn stops(&self, axis: usize, each: usize) -> Vec<f64> {
        let [lo, hi] = self.domain(axis);
        let mut ks: Vec<f64> = self.knots[axis].iter().copied().filter(|k| (lo..=hi).contains(k)).collect();
        ks.dedup();
        let each = match self.degree[axis] {
            1 => 1,
            _ if ks.len() < 4 => each * 3,
            _ => each,
        };
        let mut out: Vec<f64> = ks.windows(2).flat_map(|w| (0..each).map(move |i| w[0] + (w[1] - w[0]) * i as f64 / each as f64)).collect();
        out.push(hi);
        out
    }
    /// The values of the point nearest to `p`. `near` is where the last one was.
    fn find(&self, p: V, near: Option<[f64; 2]>) -> [f64; 2] {
        let far = |q: [f64; 2]| self.at(q).dist(p);
        let first = near.map(|q| self.closer(p, q)).map(|q| (far(q), q));
        let step = self.net[0].1.dist(self.net[1].1);
        if let Some((d, q)) = first {
            if d < step * 1e-4 {
                return q;
            }
        }
        let mut best: Vec<(f64, [f64; 2])> = Vec::new();
        for (q, x) in &self.net {
            let d = x.dist(p);
            if best.len() < 3 || d < best[2].0 {
                best.push((d, *q));
                best.sort_by(|a, b| a.0.total_cmp(&b.0));
                best.truncate(3);
            }
        }
        let tries = best.into_iter().map(|(_, q)| self.closer(p, q)).map(|q| (far(q), q));
        tries.chain(first).min_by(|a, b| a.0.total_cmp(&b.0)).map_or([0.0; 2], |b| b.1)
    }
    /// Gauss and Newton's steps towards `p`, held back where they would overshoot.
    fn closer(&self, p: V, mut q: [f64; 2]) -> [f64; 2] {
        let range = [self.domain(0), self.domain(1)];
        let wide = range.map(|[a, b]| b - a);
        let keep = |mut q: [f64; 2]| {
            for i in 0..2 {
                q[i] = if self.closed[i] { range[i][0] + (q[i] - range[i][0]).rem_euclid(wide[i]) } else { q[i].clamp(range[i][0], range[i][1]) };
            }
            q
        };
        let (mut hold, mut off) = (1e-6, self.at(q) - p);
        for _ in 0..40 {
            let slope = |i: usize| {
                let h = wide[i] * 1e-6;
                let (mut a, mut b) = (q, q);
                if self.closed[i] || (q[i] - h >= range[i][0] && q[i] + h <= range[i][1]) {
                    a[i] -= h;
                    b[i] += h;
                } else if q[i] + h <= range[i][1] {
                    b[i] += h;
                } else {
                    a[i] -= h;
                }
                (self.at(b) - self.at(a)) * (wide[i] / (b[i] - a[i]))
            };
            let (du, dv) = (slope(0), slope(1));
            let (a, b, c) = (du.dot(du), du.dot(dv), dv.dot(dv));
            let (e, f) = (-du.dot(off), -dv.dot(off));
            let more = hold * (a + c) + 1e-300;
            let det = (a + more) * (c + more) - b * b;
            let (x, y) = (((c + more) * e - b * f) / det, ((a + more) * f - b * e) / det);
            let next = keep([q[0] + x * wide[0], q[1] + y * wide[1]]);
            let now = self.at(next) - p;
            if now.len() < off.len() {
                let small = x.abs().max(y.abs()) < 1e-10 || off.len() - now.len() < 1e-13 * (1.0 + off.len());
                (q, off) = (next, now);
                hold *= 0.2;
                if small {
                    break;
                }
            } else {
                hold *= 8.0;
                if hold > 1e6 {
                    break;
                }
            }
        }
        q
    }
}

/// Diagonal of the box around some points.
pub fn extent(points: impl Iterator<Item = V>) -> f64 {
    let (mut lo, mut hi) = (v(f64::MAX, f64::MAX, f64::MAX), v(f64::MIN, f64::MIN, f64::MIN));
    for p in points.filter(|p| p.0.iter().all(|x| x.is_finite())) {
        for i in 0..3 {
            lo.0[i] = lo.0[i].min(p.0[i]);
            hi.0[i] = hi.0[i].max(p.0[i]);
        }
    }
    if lo.0[0] > hi.0[0] {
        0.0
    } else {
        hi.dist(lo)
    }
}

fn ring(f: &Frame, u: f64) -> V {
    f.x * u.cos() + f.y * u.sin()
}

impl Surface {
    pub fn push(curve: Curve, dir: V) -> Surface {
        let n = dir.unit();
        let row = |i: usize| V(std::array::from_fn(|k| if i == k { 1.0 } else { 0.0 } - n.0[i] * n.0[k]));
        let flat = curve.moved(&Move { m: [row(0), row(1), row(2)], t: ZERO });
        Surface::Push { curve, flat, dir }
    }

    /// A curve turned around an axis. Circles become a sphere or a torus, whose values run
    /// differently: `true` then says that the outside changed sides.
    pub fn turn(curve: Curve, origin: V, axis: V) -> (Surface, bool) {
        let f = Frame::new(origin, axis, None);
        let turned = Surface::Turn { curve: curve.clone(), f };
        let Curve::Conic { c, x, y } = &curve else { return (turned, false) };
        let (at, r) = (f.local(*c), x.len());
        let away = at.0[0].hypot(at.0[1]);
        let n = x.cross(*y).unit();
        // The circle has to lie in a plane that holds the axis.
        if (r - y.len()).abs() > 1e-7 * r || n.dot(f.z).abs() > 1e-6 || (away > 1e-7 * r && n.dot(*c - f.o).abs() > 1e-6 * r) {
            return (turned, false);
        }
        let middle = Frame { o: f.o + f.z * at.0[2], ..f };
        let round = if away < 1e-7 * r { Surface::Sphere { f: middle, r } } else { Surface::Torus { f: middle, big: away, small: r } };
        let probe = [0.3, 1.0];
        let p = turned.at(probe);
        let same = turned.normal(probe).dot(round.normal(round.find(p, None)));
        (round, same < 0.0)
    }

    pub fn at(&self, [a, b]: [f64; 2]) -> V {
        match self {
            Surface::Plane(f) => f.o + f.x * a + f.y * b,
            Surface::Cone { f, r, slope } => f.o + ring(f, a) * (r + b * slope) + f.z * b,
            Surface::Sphere { f, r } => f.o + (ring(f, a) * b.cos() + f.z * b.sin()) * *r,
            Surface::Torus { f, big, small } => f.o + ring(f, a) * (big + small * b.cos()) + f.z * (small * b.sin()),
            Surface::Push { curve, dir, .. } => curve.at(a) + *dir * b,
            Surface::Turn { curve, f } => {
                let p = f.local(curve.at(b));
                let (s, c) = a.sin_cos();
                f.world(v(p.0[0] * c - p.0[1] * s, p.0[0] * s + p.0[1] * c, p.0[2]))
            }
            Surface::Nurbs(p) => p.at([a, b]),
            Surface::Offset(s, d) => s.at([a, b]) + s.normal([a, b]) * *d,
        }
    }

    pub fn normal(&self, q: [f64; 2]) -> V {
        let slope = |i: usize| {
            let h = self.range(i).map_or(1e-5, |[a, b]| (b - a) * 1e-5);
            let (mut a, mut b) = (q, q);
            a[i] -= h;
            b[i] += h;
            self.at(b) - self.at(a)
        };
        slope(0).cross(slope(1)).unit()
    }

    /// The values of the point nearest to `p`. `near` is where the point before it was.
    pub fn find(&self, p: V, near: Option<[f64; 2]>) -> [f64; 2] {
        match self {
            Surface::Plane(f) => {
                let l = f.local(p);
                [l.0[0], l.0[1]]
            }
            Surface::Cone { f, r, slope } => {
                let l = f.local(p);
                let side = if r + l.0[2] * slope < 0.0 { -1.0 } else { 1.0 };
                [(side * l.0[1]).atan2(side * l.0[0]), l.0[2]]
            }
            Surface::Sphere { f, .. } => {
                let l = f.local(p);
                [l.0[1].atan2(l.0[0]), l.0[2].atan2(l.0[0].hypot(l.0[1]))]
            }
            Surface::Torus { f, big, .. } => {
                let l = f.local(p);
                [l.0[1].atan2(l.0[0]), l.0[2].atan2(l.0[0].hypot(l.0[1]) - big)]
            }
            Surface::Push { curve, flat, dir } => {
                let n = dir.unit();
                let u = flat.nearest(p - n * p.dot(n));
                [u, (p - curve.at(u)).dot(*dir) / dir.dot(*dir).max(1e-300)]
            }
            Surface::Turn { curve, f } => {
                let l = f.local(p);
                let (r, h) = (l.0[0].hypot(l.0[1]), l.0[2]);
                let seen = |t: f64| {
                    let c = f.local(curve.at(t));
                    (c.0[0].hypot(c.0[1]), c.0[2])
                };
                let t = match curve {
                    Curve::Line { p: o, d } => {
                        let (o, d) = (f.local(*o), v(d.dot(f.x), d.dot(f.y), d.dot(f.z)));
                        if d.0[2].abs() > 1e-9 * d.len() {
                            (h - o.0[2]) / d.0[2]
                        } else {
                            let out = v(o.0[0], o.0[1], 0.0);
                            let grow = if out.len() > 1e-9 { d.dot(out.unit()) } else { d.len() };
                            (r - out.len()) / grow
                        }
                    }
                    Curve::Parabola { .. } | Curve::Hyperbola { .. } => {
                        let stops: Vec<f64> = (-60..=60).map(|i| i as f64 / 6.0).collect();
                        lowest(&stops, |t| (seen(t).0 - r).hypot(seen(t).1 - h))
                    }
                    _ => lowest(&curve.stops(), |t| (seen(t).0 - r).hypot(seen(t).1 - h)),
                };
                let c = f.local(curve.at(t));
                [l.0[1].atan2(l.0[0]) - c.0[1].atan2(c.0[0]), t]
            }
            Surface::Nurbs(s) => s.find(p, near),
            Surface::Offset(s, d) => {
                let mut q = s.find(p, near);
                for _ in 0..4 {
                    q = s.find(p - s.normal(q) * *d, Some(q));
                }
                q
            }
        }
    }

    /// The length after which the values of this axis repeat.
    pub fn period(&self, axis: usize) -> Option<f64> {
        match (self, axis) {
            (Surface::Cone { .. } | Surface::Sphere { .. } | Surface::Turn { .. }, 0) | (Surface::Torus { .. }, _) => Some(TAU),
            (Surface::Push { curve, .. }, 0) | (Surface::Turn { curve, .. }, 1) if curve.closed() => curve.domain().map(|[a, b]| b - a),
            (Surface::Nurbs(p), _) if p.closed[axis] => Some(p.domain(axis)[1] - p.domain(axis)[0]),
            (Surface::Offset(s, _), _) => s.period(axis),
            _ => None,
        }
    }

    /// Where the values of this axis start and end, if they do.
    pub fn range(&self, axis: usize) -> Option<[f64; 2]> {
        match (self, axis) {
            (Surface::Cone { .. } | Surface::Turn { .. }, 0) | (Surface::Torus { .. }, _) => Some([0.0, TAU]),
            (Surface::Sphere { .. }, _) => Some([[0.0, TAU], [-FRAC_PI_2, FRAC_PI_2]][axis]),
            (Surface::Push { curve, .. }, 0) | (Surface::Turn { curve, .. }, 1) => curve.domain(),
            (Surface::Nurbs(p), _) => Some(p.domain(axis)),
            (Surface::Offset(s, _), _) => s.range(axis),
            _ => None,
        }
    }

    /// Places where a whole line of values is one single point: the tip of a cone, the ends of a
    /// ball. Gives the axis that is stuck there, its value and the point.
    pub fn tips(&self) -> Vec<(usize, f64, V)> {
        match self {
            Surface::Cone { f, r, slope } if slope.abs() > 1e-12 => vec![(1, -r / slope, f.o - f.z * (r / slope))],
            Surface::Sphere { f, r } => vec![(1, FRAC_PI_2, f.o + f.z * *r), (1, -FRAC_PI_2, f.o - f.z * *r)],
            Surface::Torus { f, big, small } if big <= small => {
                let a = (-big / small).acos();
                let h = f.z * (small * a.sin());
                vec![(1, a, f.o + h), (1, -a, f.o - h), (1, TAU - a, f.o - h)]
            }
            Surface::Turn { curve, f } => {
                let off = |t: f64| {
                    let c = f.local(curve.at(t));
                    c.0[0].hypot(c.0[1])
                };
                let ends = match curve {
                    Curve::Line { p, d } => {
                        let (o, d) = (f.local(*p), v(d.dot(f.x), d.dot(f.y), 0.0));
                        if d.len() > 1e-12 {
                            vec![-v(o.0[0], o.0[1], 0.0).dot(d) / d.dot(d)]
                        } else {
                            vec![]
                        }
                    }
                    _ => curve.domain().map_or(vec![], |d| d.to_vec()),
                };
                let size = ends.iter().map(|t| curve.at(*t).dist(f.o)).fold(1e-3, f64::max);
                ends.into_iter().filter(|t| off(*t) < 1e-6 * size).map(|t| (1, t, curve.at(t))).collect()
            }
            Surface::Nurbs(p) => {
                let size = extent(p.net.iter().map(|n| n.1));
                let mut out = Vec::new();
                for axis in 0..2 {
                    for t in p.domain(axis) {
                        let along: Vec<V> = p.stops(1 - axis, 2).into_iter().map(|w| p.at(if axis == 0 { [t, w] } else { [w, t] })).collect();
                        if along.iter().all(|q| q.dist(along[0]) < size * 1e-6) {
                            out.push((axis, t, along[0]));
                        }
                    }
                }
                out
            }
            _ => vec![],
        }
    }

    /// Values at which to put points inside a face, before looking closer.
    pub fn stops(&self, axis: usize, lo: f64, hi: f64) -> Vec<f64> {
        let even = |step: f64| -> Vec<f64> {
            let n = (((hi - lo) / step).ceil() as usize).clamp(1, 64);
            (1..n).map(|i| lo + (hi - lo) * i as f64 / n as f64).collect()
        };
        let own = |all: Vec<f64>, period: Option<f64>| -> Vec<f64> {
            let turns: &[f64] = if period.is_some() { &[-2.0, -1.0, 0.0, 1.0, 2.0] } else { &[0.0] };
            let mut out: Vec<f64> = turns.iter().flat_map(|k| all.iter().map(move |t| t + k * period.unwrap_or(0.0))).filter(|t| *t > lo && *t < hi).collect();
            out.sort_by(f64::total_cmp);
            out.dedup();
            while out.len() > 96 {
                out = out.into_iter().step_by(2).collect();
            }
            out
        };
        match (self, axis) {
            (Surface::Sphere { .. } | Surface::Torus { .. }, _) | (Surface::Turn { .. }, 0) => even(PI / 10.0),
            (Surface::Turn { curve, .. }, 1) if curve.domain().is_some() => own(curve.stops(), self.period(1)),
            (Surface::Nurbs(p), _) => own(p.stops(axis, 1), self.period(axis)),
            (Surface::Offset(s, _), _) => s.stops(axis, lo, hi),
            _ => vec![],
        }
    }

    pub fn moved(&self, m: &Move) -> Surface {
        let go = |f: &Frame| Frame { o: m.apply(f.o), x: m.turn(f.x), y: m.turn(f.y), z: m.turn(f.z) };
        match self {
            Surface::Plane(f) => Surface::Plane(go(f)),
            Surface::Cone { f, r, slope } => Surface::Cone { f: go(f), r: *r, slope: *slope },
            Surface::Sphere { f, r } => Surface::Sphere { f: go(f), r: *r },
            Surface::Torus { f, big, small } => Surface::Torus { f: go(f), big: *big, small: *small },
            Surface::Push { curve, dir, .. } => Surface::push(curve.moved(m), m.turn(*dir)),
            Surface::Turn { curve, f } => Surface::Turn { curve: curve.moved(m), f: go(f) },
            Surface::Nurbs(p) => {
                let points = p.points.iter().map(|r| r.iter().map(|h| moved_h(*h, m)).collect()).collect();
                Patch::new(p.degree, p.knots.clone(), points).map_or(self.clone(), |p| Surface::Nurbs(Box::new(p)))
            }
            Surface::Offset(s, d) => Surface::Offset(Box::new(s.moved(m)), *d),
        }
    }
}
