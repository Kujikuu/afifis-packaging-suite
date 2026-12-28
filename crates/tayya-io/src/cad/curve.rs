//! Curves in space: what edges follow, and what some surfaces are swept from.

use super::vec::*;
use std::f64::consts::TAU;

#[derive(Clone, Debug)]
pub enum Curve {
    Line {
        p: V,
        d: V,
    },
    /// Circle or ellipse. `x` and `y` are as long as its half axes.
    Conic {
        c: V,
        x: V,
        y: V,
    },
    /// c + x·t² + y·t
    Parabola {
        c: V,
        x: V,
        y: V,
    },
    /// c + x·cosh t + y·sinh t
    Hyperbola {
        c: V,
        x: V,
        y: V,
    },
    Nurbs(Nurbs),
    Points(Vec<V>),
}

/// Rational B-spline. The fourth number of a point is its weight, already multiplied in.
#[derive(Clone, Debug)]
pub struct Nurbs {
    pub degree: usize,
    pub knots: Vec<f64>,
    pub points: Vec<[f64; 4]>,
}

/// Index of the knot span that holds `t`.
pub fn span(knots: &[f64], degree: usize, count: usize, t: f64) -> usize {
    let (mut lo, mut hi) = (degree, count);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if knots[mid] <= t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// De Boor's scheme on the points `at(0)..=at(degree)` of one span.
pub fn de_boor(knots: &[f64], p: usize, k: usize, t: f64, at: impl Fn(usize) -> [f64; 4]) -> [f64; 4] {
    let mut d: Vec<[f64; 4]> = (0..=p).map(at).collect();
    for r in 1..=p {
        for j in (r..=p).rev() {
            let (a, b) = (knots[j + k - p], knots[j + 1 + k - r]);
            let w = if b - a > 1e-14 { (t - a) / (b - a) } else { 0.0 };
            d[j] = std::array::from_fn(|i| (1.0 - w) * d[j - 1][i] + w * d[j][i]);
        }
    }
    d[p]
}

pub fn project(h: [f64; 4]) -> V {
    let w = if h[3].abs() > 1e-14 { h[3] } else { 1.0 };
    v(h[0] / w, h[1] / w, h[2] / w)
}

/// Knots and numbers of points have to fit each other.
pub fn knots_fit(knots: &[f64], degree: usize, count: usize) -> bool {
    degree >= 1 && degree < 30 && count > degree && knots.len() == count + degree + 1 && knots.windows(2).all(|w| w[0] <= w[1]) && knots[count] > knots[degree]
}

impl Nurbs {
    pub fn new(degree: usize, knots: Vec<f64>, points: Vec<[f64; 4]>) -> Option<Nurbs> {
        knots_fit(&knots, degree, points.len()).then_some(Nurbs { degree, knots, points })
    }
    /// A stretch of a circle or an ellipse, exactly, from angle `a` to angle `b`.
    pub fn arc(c: V, x: V, y: V, a: f64, b: f64) -> Option<Nurbs> {
        let n = ((b - a) / 1.6).ceil().max(1.0) as usize;
        let half = (b - a) / n as f64 / 2.0;
        let (mut points, mut knots) = (Vec::new(), vec![a; 3]);
        for i in 0..=2 * n {
            // Every second point is where the straight lines along the ends of a piece meet.
            let t = a + half * i as f64;
            let w = if i % 2 == 0 { 1.0 } else { half.cos() };
            let p = c * w + x * t.cos() + y * t.sin();
            points.push([p.0[0], p.0[1], p.0[2], w]);
            if i % 2 == 0 && i > 0 && i < 2 * n {
                knots.extend([t; 2]);
            }
        }
        knots.extend([b; 3]);
        Nurbs::new(2, knots, points)
    }
    pub fn domain(&self) -> [f64; 2] {
        [self.knots[self.degree], self.knots[self.points.len()]]
    }
    pub fn at(&self, t: f64) -> V {
        let [a, b] = self.domain();
        let t = t.clamp(a, b);
        let k = span(&self.knots, self.degree, self.points.len(), t);
        project(de_boor(&self.knots, self.degree, k, t, |j| self.points[j + k - self.degree]))
    }
    /// Values worth a look: a few in every span.
    fn stops(&self, each: usize) -> Vec<f64> {
        let [a, b] = self.domain();
        let mut ks: Vec<f64> = self.knots.iter().copied().filter(|k| *k >= a && *k <= b).collect();
        ks.dedup();
        let each = if self.degree == 1 { 1 } else { each };
        let mut out: Vec<f64> = ks.windows(2).flat_map(|w| (0..each).map(move |i| w[0] + (w[1] - w[0]) * i as f64 / each as f64)).collect();
        out.push(b);
        out
    }
}

/// The value where `far` is smallest: first over the stops, then closer around the best one.
pub fn lowest(stops: &[f64], far: impl Fn(f64) -> f64) -> f64 {
    let all: Vec<f64> = stops.iter().map(|t| far(*t)).collect();
    let best = (0..stops.len()).min_by(|a, b| all[*a].total_cmp(&all[*b])).unwrap_or(0);
    let (mut a, mut b) = (stops[best.saturating_sub(1)], stops[(best + 1).min(stops.len() - 1)]);
    let (mut l, mut r) = (a + (b - a) * 0.381966, a + (b - a) * 0.618034);
    let (mut fl, mut fr) = (far(l), far(r));
    for _ in 0..45 {
        if fl < fr {
            (b, r, fr) = (r, l, fl);
            l = a + (b - a) * 0.381966;
            fl = far(l);
        } else {
            (a, l, fl) = (l, r, fr);
            r = a + (b - a) * 0.618034;
            fr = far(r);
        }
    }
    let m = (a + b) / 2.0;
    // The ends themselves can be nearer than what the search came to.
    if all[best] <= far(m) {
        stops[best]
    } else {
        m
    }
}

/// Number of steps for an arc.
pub fn arc_steps(angle: f64, radius: f64, tol: f64) -> usize {
    let step = (2.0 * (1.0 - (tol / radius.max(tol)).min(1.0)).acos()).clamp(0.02, 0.35);
    ((angle.abs() / step).ceil() as usize).clamp(1, 400)
}

impl Curve {
    pub fn at(&self, t: f64) -> V {
        let t = self.wrapped(t);
        match self {
            Curve::Line { p, d } => *p + *d * t,
            Curve::Conic { c, x, y } => *c + *x * t.cos() + *y * t.sin(),
            Curve::Parabola { c, x, y } => *c + *x * (t * t) + *y * t,
            Curve::Hyperbola { c, x, y } => *c + *x * t.cosh() + *y * t.sinh(),
            Curve::Nurbs(n) => n.at(t),
            Curve::Points(p) => {
                let i = (t.max(0.0) as usize).min(p.len().saturating_sub(2));
                match (p.get(i), p.get(i + 1)) {
                    (Some(a), Some(b)) => *a + (*b - *a) * (t - i as f64),
                    (Some(a), None) => *a,
                    _ => ZERO,
                }
            }
        }
    }

    /// Where it starts and ends. Lines have no end.
    pub fn domain(&self) -> Option<[f64; 2]> {
        match self {
            Curve::Line { .. } | Curve::Parabola { .. } | Curve::Hyperbola { .. } => None,
            Curve::Conic { .. } => Some([0.0, TAU]),
            Curve::Nurbs(n) => Some(n.domain()),
            Curve::Points(p) => Some([0.0, p.len().saturating_sub(1) as f64]),
        }
    }

    pub fn closed(&self) -> bool {
        match (self, self.domain()) {
            (Curve::Conic { .. }, _) => true,
            (_, Some([a, b])) => {
                let (p, q, m) = (self.at(a), self.at(b), self.at((a + b) / 2.0));
                p.dist(q) < 1e-6 * (1.0 + p.dist(m))
            }
            _ => false,
        }
    }

    /// Past the end of a closed row or spline it starts again from the beginning.
    fn wrapped(&self, t: f64) -> f64 {
        let (Curve::Nurbs(_) | Curve::Points(_), Some([a, b])) = (self, self.domain()) else { return t };
        if (a..=b).contains(&t) || !self.closed() {
            return t;
        }
        a + (t - a).rem_euclid(b - a)
    }

    /// The value whose point is nearest to `p`.
    pub fn nearest(&self, p: V) -> f64 {
        match self {
            Curve::Line { p: o, d } => (p - *o).dot(*d) / d.dot(*d).max(1e-300),
            Curve::Conic { c, x, y } if (x.len() - y.len()).abs() < 1e-9 * x.len() => (p - *c).dot(*y).atan2((p - *c).dot(*x)).rem_euclid(TAU),
            Curve::Parabola { c, y, .. } => (p - *c).dot(*y) / y.dot(*y).max(1e-300),
            Curve::Hyperbola { c, y, .. } => ((p - *c).dot(*y) / y.dot(*y).max(1e-300)).asinh(),
            _ => lowest(&self.stops(), |t| self.at(t).dist(p)),
        }
    }

    /// Values close enough to each other that nothing hides between them.
    pub fn stops(&self) -> Vec<f64> {
        match self {
            Curve::Nurbs(n) => n.stops(8),
            Curve::Points(q) => (0..q.len()).map(|i| i as f64).collect(),
            _ => (0..=48).map(|i| i as f64 / 48.0 * TAU).collect(),
        }
    }

    /// Points along the curve from value `a` to value `b`, both included.
    pub fn sample(&self, a: f64, b: f64, tol: f64) -> Vec<V> {
        match self {
            Curve::Line { .. } => vec![self.at(a), self.at(b)],
            Curve::Conic { x, y, .. } => {
                let n = arc_steps(b - a, x.len().max(y.len()), tol);
                (0..=n).map(|i| self.at(a + (b - a) * i as f64 / n as f64)).collect()
            }
            Curve::Parabola { .. } | Curve::Hyperbola { .. } => thin((0..=64).map(|i| self.at(a + (b - a) * i as f64 / 64.0)).collect(), tol * 0.5),
            Curve::Nurbs(n) => {
                let (lo, hi) = (a.min(b), a.max(b));
                let mut ts = vec![lo];
                ts.extend(n.stops(if n.degree == 1 { 1 } else { 12 }).into_iter().filter(|t| *t > lo + 1e-12 && *t < hi - 1e-12));
                ts.push(hi);
                let mut out = thin(ts.iter().map(|t| self.at(*t)).collect(), tol * 0.5);
                if a > b {
                    out.reverse();
                }
                out
            }
            Curve::Points(p) => {
                let (lo, hi) = (a.min(b), a.max(b));
                let mut out = vec![self.at(lo)];
                out.extend(p.iter().enumerate().filter(|(i, _)| *i as f64 > lo + 1e-9 && (*i as f64) < hi - 1e-9).map(|(_, q)| *q));
                out.push(self.at(hi));
                if a > b {
                    out.reverse();
                }
                out
            }
        }
    }

    /// The stretch of the curve from one point to another. `along` says whether it goes the way
    /// the curve goes. The same point twice means all the way around.
    pub fn between(&self, from: V, to: V, along: bool, tol: f64) -> Vec<V> {
        if !along {
            let mut back = self.between(to, from, true, tol);
            back.reverse();
            return back;
        }
        let mut out = match self {
            Curve::Line { .. } => vec![from, to],
            Curve::Parabola { .. } | Curve::Hyperbola { .. } => self.sample(self.nearest(from), self.nearest(to), tol),
            _ => {
                let [lo, hi] = self.domain().unwrap_or([0.0, 1.0]);
                let (mut a, mut b) = (self.nearest(from), self.nearest(to));
                let tiny = (hi - lo) * 1e-7;
                let same = from.dist(to) <= 1e-6;
                match self {
                    Curve::Conic { .. } => {
                        if same || b <= a + tiny {
                            b += TAU;
                        }
                        self.sample(a, b, tol)
                    }
                    _ if self.closed() => {
                        // An end that lies on the seam can come out at either end of the values.
                        if hi - a < tiny {
                            a = lo;
                        }
                        if b - lo < tiny {
                            b = hi;
                        }
                        if b > a + tiny {
                            self.sample(a, b, tol)
                        } else {
                            let mut out = self.sample(a, hi, tol);
                            out.pop();
                            out.extend(self.sample(lo, b, tol));
                            out
                        }
                    }
                    _ => self.sample(a, b, tol),
                }
            }
        };
        // Edges have to meet exactly.
        if let Some(p) = out.first_mut() {
            *p = from;
        }
        if let Some(p) = out.last_mut() {
            *p = to;
        }
        out
    }

    pub fn moved(&self, m: &Move) -> Curve {
        match self {
            Curve::Line { p, d } => Curve::Line { p: m.apply(*p), d: m.turn(*d) },
            Curve::Conic { c, x, y } => Curve::Conic { c: m.apply(*c), x: m.turn(*x), y: m.turn(*y) },
            Curve::Parabola { c, x, y } => Curve::Parabola { c: m.apply(*c), x: m.turn(*x), y: m.turn(*y) },
            Curve::Hyperbola { c, x, y } => Curve::Hyperbola { c: m.apply(*c), x: m.turn(*x), y: m.turn(*y) },
            Curve::Nurbs(n) => Curve::Nurbs(Nurbs { points: n.points.iter().map(|h| moved_h(*h, m)).collect(), ..n.clone() }),
            Curve::Points(p) => Curve::Points(p.iter().map(|q| m.apply(*q)).collect()),
        }
    }
}

pub fn moved_h(h: [f64; 4], m: &Move) -> [f64; 4] {
    let p = m.turn(v(h[0], h[1], h[2])) + m.t * h[3];
    [p.0[0], p.0[1], p.0[2], h[3]]
}

/// Leaves out points that a straight line through the others comes near enough to.
fn thin(points: Vec<V>, tol: f64) -> Vec<V> {
    fn part(p: &[V], tol: f64, out: &mut Vec<V>) {
        let (a, b) = (p[0], p[p.len() - 1]);
        let d = b - a;
        let off = |q: V| {
            let t = if d.dot(d) > 1e-18 { ((q - a).dot(d) / d.dot(d)).clamp(0.0, 1.0) } else { 0.0 };
            (a + d * t).dist(q)
        };
        let worst = (1..p.len() - 1).max_by(|i, j| off(p[*i]).total_cmp(&off(p[*j])));
        match worst.filter(|i| off(p[*i]) > tol) {
            Some(i) => {
                part(&p[..=i], tol, out);
                part(&p[i..], tol, out);
            }
            None => out.push(b),
        }
    }
    if points.len() < 3 {
        return points;
    }
    let mut out = vec![points[0]];
    part(&points, tol, &mut out);
    out
}
