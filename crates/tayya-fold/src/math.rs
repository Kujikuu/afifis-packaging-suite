use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

pub const fn v3(x: f64, y: f64, z: f64) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    pub fn dot(self, o: V3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V3) -> V3 {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
    pub fn unit(self) -> V3 {
        let l = self.len();
        if l < 1e-12 {
            self
        } else {
            self * (1.0 / l)
        }
    }
    pub fn lerp(self, o: V3, t: f64) -> V3 {
        self + (o - self) * t
    }
}

impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f64> for V3 {
    type Output = V3;
    fn mul(self, k: f64) -> V3 {
        v3(self.x * k, self.y * k, self.z * k)
    }
}
impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        v3(-self.x, -self.y, -self.z)
    }
}

/// A place and a direction in space: three axis columns and an origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub x: V3,
    pub y: V3,
    pub z: V3,
    pub o: V3,
}

impl Pose {
    pub const ID: Pose = Pose { x: v3(1.0, 0.0, 0.0), y: v3(0.0, 1.0, 0.0), z: v3(0.0, 0.0, 1.0), o: v3(0.0, 0.0, 0.0) };

    pub fn dir(&self, v: V3) -> V3 {
        self.x * v.x + self.y * v.y + self.z * v.z
    }
    pub fn at(&self, v: V3) -> V3 {
        self.dir(v) + self.o
    }
    /// `inner` is given in the frame of `self`.
    pub fn then_inner(&self, inner: &Pose) -> Pose {
        Pose { x: self.dir(inner.x), y: self.dir(inner.y), z: self.dir(inner.z), o: self.at(inner.o) }
    }
    /// The movement that takes everything back.
    pub fn inverse(&self) -> Pose {
        let (a, b, c) = (self.x, self.y, self.z);
        let back = Pose { x: v3(a.x, b.x, c.x), y: v3(a.y, b.y, c.y), z: v3(a.z, b.z, c.z), o: v3(0.0, 0.0, 0.0) };
        Pose { o: -back.dir(self.o), ..back }
    }
    pub fn shift(v: V3) -> Pose {
        Pose { o: v, ..Pose::ID }
    }
    /// Turn around the line through `p` with direction `axis`, right-handed.
    pub fn turn(p: V3, axis: V3, angle: f64) -> Pose {
        let u = axis.unit();
        let (s, c) = angle.sin_cos();
        let r = |v: V3| v * c + u.cross(v) * s + u * (u.dot(v) * (1.0 - c));
        let (x, y, z) = (r(Pose::ID.x), r(Pose::ID.y), r(Pose::ID.z));
        let m = Pose { x, y, z, o: v3(0.0, 0.0, 0.0) };
        Pose { o: p - m.dir(p), ..m }
    }
    /// Unit quaternion (x, y, z, w) of the rotation part.
    pub fn quaternion(&self) -> [f64; 4] {
        let (m00, m11, m22) = (self.x.x, self.y.y, self.z.z);
        let t = m00 + m11 + m22;
        if t > 0.0 {
            let s = (t + 1.0).sqrt() * 2.0;
            [(self.y.z - self.z.y) / s, (self.z.x - self.x.z) / s, (self.x.y - self.y.x) / s, 0.25 * s]
        } else if m00 > m11 && m00 > m22 {
            let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
            [0.25 * s, (self.y.x + self.x.y) / s, (self.z.x + self.x.z) / s, (self.y.z - self.z.y) / s]
        } else if m11 > m22 {
            let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
            [(self.y.x + self.x.y) / s, 0.25 * s, (self.z.y + self.y.z) / s, (self.z.x - self.x.z) / s]
        } else {
            let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
            [(self.z.x + self.x.z) / s, (self.z.y + self.y.z) / s, 0.25 * s, (self.x.y - self.y.x) / s]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_a_quarter_about_an_offset_line() {
        let p = Pose::turn(v3(1.0, 0.0, 0.0), v3(0.0, 0.0, 1.0), std::f64::consts::FRAC_PI_2);
        assert!((p.at(v3(2.0, 0.0, 0.0)) - v3(1.0, 1.0, 0.0)).len() < 1e-12);
    }
}
