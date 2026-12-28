use serde::{Deserialize, Serialize};
use std::ops::{Add, Div, Mul, Neg, Sub};

/// A point (or a vector) in the drawing plane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct P2 {
    pub x: f64,
    pub y: f64,
}

/// Short way to build a point.
pub const fn pt(x: f64, y: f64) -> P2 {
    P2 { x, y }
}

impl P2 {
    pub fn dot(self, o: P2) -> f64 {
        self.x * o.x + self.y * o.y
    }
    /// Z part of the cross product. Positive when `o` is to the left of `self`.
    pub fn cross(self, o: P2) -> f64 {
        self.x * o.y - self.y * o.x
    }
    pub fn len(self) -> f64 {
        self.x.hypot(self.y)
    }
    pub fn dist(self, o: P2) -> f64 {
        (self - o).len()
    }
    /// Unit vector. A zero vector stays zero.
    pub fn unit(self) -> P2 {
        let l = self.len();
        if l < 1e-12 {
            self
        } else {
            self / l
        }
    }
    /// Turned 90 degrees to the left.
    pub fn left(self) -> P2 {
        pt(-self.y, self.x)
    }
    pub fn angle(self) -> f64 {
        self.y.atan2(self.x)
    }
    pub fn polar(r: f64, a: f64) -> P2 {
        pt(r * a.cos(), r * a.sin())
    }
    pub fn lerp(self, o: P2, t: f64) -> P2 {
        self + (o - self) * t
    }
    pub fn rotated(self, a: f64) -> P2 {
        let (s, c) = a.sin_cos();
        pt(self.x * c - self.y * s, self.x * s + self.y * c)
    }
    pub fn near(self, o: P2, tol: f64) -> bool {
        (self.x - o.x).abs() <= tol && (self.y - o.y).abs() <= tol && self.dist(o) <= tol
    }
}

impl Add for P2 {
    type Output = P2;
    fn add(self, o: P2) -> P2 {
        pt(self.x + o.x, self.y + o.y)
    }
}
impl Sub for P2 {
    type Output = P2;
    fn sub(self, o: P2) -> P2 {
        pt(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f64> for P2 {
    type Output = P2;
    fn mul(self, k: f64) -> P2 {
        pt(self.x * k, self.y * k)
    }
}
impl Div<f64> for P2 {
    type Output = P2;
    fn div(self, k: f64) -> P2 {
        pt(self.x / k, self.y / k)
    }
}
impl Neg for P2 {
    type Output = P2;
    fn neg(self) -> P2 {
        pt(-self.x, -self.y)
    }
}

/// Affine transform: `x' = a x + c y + e`, `y' = b x + d y + f`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Xf {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Default for Xf {
    fn default() -> Self {
        Xf::ID
    }
}

impl Xf {
    pub const ID: Xf = Xf { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };

    pub fn translate(v: P2) -> Xf {
        Xf { e: v.x, f: v.y, ..Xf::ID }
    }
    pub fn scale(kx: f64, ky: f64) -> Xf {
        Xf { a: kx, d: ky, ..Xf::ID }
    }
    pub fn rotate(a: f64) -> Xf {
        let (s, c) = a.sin_cos();
        Xf { a: c, b: s, c: -s, d: c, e: 0.0, f: 0.0 }
    }
    /// Does `self` first and `next` after it.
    pub fn then(self, next: Xf) -> Xf {
        let (m, n) = (self, next);
        Xf {
            a: n.a * m.a + n.c * m.b,
            b: n.b * m.a + n.d * m.b,
            c: n.a * m.c + n.c * m.d,
            d: n.b * m.c + n.d * m.d,
            e: n.a * m.e + n.c * m.f + n.e,
            f: n.b * m.e + n.d * m.f + n.f,
        }
    }
    /// Runs `inner` as if `center` were the origin.
    pub fn about(center: P2, inner: Xf) -> Xf {
        Xf::translate(-center).then(inner).then(Xf::translate(center))
    }
    /// Mirror across the line through `p` and `q`.
    pub fn mirror(p: P2, q: P2) -> Xf {
        let a = (q - p).angle();
        Xf::about(p, Xf::rotate(-a).then(Xf::scale(1.0, -1.0)).then(Xf::rotate(a)))
    }
    pub fn apply(&self, p: P2) -> P2 {
        pt(self.a * p.x + self.c * p.y + self.e, self.b * p.x + self.d * p.y + self.f)
    }
    /// Transforms a direction, ignoring the shift.
    pub fn apply_vec(&self, p: P2) -> P2 {
        pt(self.a * p.x + self.c * p.y, self.b * p.x + self.d * p.y)
    }
    pub fn det(&self) -> f64 {
        self.a * self.d - self.b * self.c
    }
    pub fn inverse(&self) -> Xf {
        let k = 1.0 / self.det();
        let (a, b, c, d) = (self.d * k, -self.b * k, -self.c * k, self.a * k);
        Xf { a, b, c, d, e: -(a * self.e + c * self.f), f: -(b * self.e + d * self.f) }
    }
    pub fn flips(&self) -> bool {
        self.det() < 0.0
    }
    /// True when circles stay circles (no uneven scaling and no shear).
    pub fn keeps_shape(&self) -> bool {
        let (u, v) = (pt(self.a, self.b), pt(self.c, self.d));
        (u.len() - v.len()).abs() < 1e-9 * u.len().max(1.0) && u.dot(v).abs() < 1e-9 * u.len().max(1.0)
    }
    pub fn scale_factor(&self) -> f64 {
        self.det().abs().sqrt()
    }
    pub fn angle(&self) -> f64 {
        self.b.atan2(self.a)
    }
}

/// Axis-aligned bounding box. Starts out empty.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BBox {
    pub min: P2,
    pub max: P2,
}

impl Default for BBox {
    fn default() -> Self {
        BBox::EMPTY
    }
}

impl BBox {
    pub const EMPTY: BBox = BBox { min: pt(f64::INFINITY, f64::INFINITY), max: pt(f64::NEG_INFINITY, f64::NEG_INFINITY) };

    pub fn of(points: impl IntoIterator<Item = P2>) -> BBox {
        let mut b = BBox::EMPTY;
        for p in points {
            b.add(p);
        }
        b
    }
    pub fn add(&mut self, p: P2) {
        self.min = pt(self.min.x.min(p.x), self.min.y.min(p.y));
        self.max = pt(self.max.x.max(p.x), self.max.y.max(p.y));
    }
    pub fn union(mut self, o: BBox) -> BBox {
        if !o.is_empty() {
            self.add(o.min);
            self.add(o.max);
        }
        self
    }
    pub fn is_empty(&self) -> bool {
        self.min.x > self.max.x
    }
    pub fn w(&self) -> f64 {
        if self.is_empty() {
            0.0
        } else {
            self.max.x - self.min.x
        }
    }
    pub fn h(&self) -> f64 {
        if self.is_empty() {
            0.0
        } else {
            self.max.y - self.min.y
        }
    }
    pub fn center(&self) -> P2 {
        self.min.lerp(self.max, 0.5)
    }
    pub fn grow(&self, d: f64) -> BBox {
        BBox { min: self.min - pt(d, d), max: self.max + pt(d, d) }
    }
    pub fn contains(&self, p: P2) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }
    pub fn contains_box(&self, o: &BBox) -> bool {
        self.contains(o.min) && self.contains(o.max)
    }
    pub fn touches(&self, o: &BBox) -> bool {
        self.min.x <= o.max.x && self.max.x >= o.min.x && self.min.y <= o.max.y && self.max.y >= o.min.y
    }
    pub fn corners(&self) -> [P2; 4] {
        [self.min, pt(self.max.x, self.min.y), self.max, pt(self.min.x, self.max.y)]
    }
}
