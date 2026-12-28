//! Points in space, in double precision.

use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V(pub [f64; 3]);

pub const ZERO: V = V([0.0; 3]);

pub fn v(x: f64, y: f64, z: f64) -> V {
    V([x, y, z])
}

impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        V(std::array::from_fn(|i| self.0[i] + o.0[i]))
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        V(std::array::from_fn(|i| self.0[i] - o.0[i]))
    }
}
impl Mul<f64> for V {
    type Output = V;
    fn mul(self, k: f64) -> V {
        V(self.0.map(|x| x * k))
    }
}
impl Neg for V {
    type Output = V;
    fn neg(self) -> V {
        self * -1.0
    }
}

impl V {
    pub fn dot(self, o: V) -> f64 {
        (0..3).map(|i| self.0[i] * o.0[i]).sum()
    }
    pub fn cross(self, o: V) -> V {
        let (a, b) = (self.0, o.0);
        v(a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])
    }
    pub fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
    pub fn dist(self, o: V) -> f64 {
        (self - o).len()
    }
    pub fn unit(self) -> V {
        let l = self.len();
        if l > 1e-12 {
            self * (1.0 / l)
        } else {
            self
        }
    }
    /// Any direction at a right angle to this one.
    pub fn across(self) -> V {
        let a = if self.0[0].abs() < 0.9 { v(1.0, 0.0, 0.0) } else { v(0.0, 1.0, 0.0) };
        (a - self * a.dot(self)).unit()
    }
}

/// A place with three directions at right angles.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub o: V,
    pub x: V,
    pub y: V,
    pub z: V,
}

impl Frame {
    /// `x` is only a hint: it is made square to `z`.
    pub fn new(o: V, z: V, x: Option<V>) -> Frame {
        let z = if z.len() > 1e-12 { z.unit() } else { v(0.0, 0.0, 1.0) };
        let x = x.map(|x| x - z * x.dot(z)).filter(|x| x.len() > 1e-9).map_or(z.across(), V::unit);
        Frame { o, x, y: z.cross(x), z }
    }
    pub fn local(&self, p: V) -> V {
        let d = p - self.o;
        v(d.dot(self.x), d.dot(self.y), d.dot(self.z))
    }
    pub fn world(&self, p: V) -> V {
        self.o + self.x * p.0[0] + self.y * p.0[1] + self.z * p.0[2]
    }
}

/// A move in space: `m` holds the rows.
#[derive(Clone, Copy, Debug)]
pub struct Move {
    pub m: [V; 3],
    pub t: V,
}

impl Move {
    pub const NONE: Move = Move { m: [V([1.0, 0.0, 0.0]), V([0.0, 1.0, 0.0]), V([0.0, 0.0, 1.0])], t: ZERO };

    pub fn apply(&self, p: V) -> V {
        self.turn(p) + self.t
    }
    pub fn turn(&self, p: V) -> V {
        V(self.m.map(|r| r.dot(p)))
    }
    /// First `self`, then `next`.
    pub fn then(&self, next: &Move) -> Move {
        let col = |i: usize| next.turn(V(std::array::from_fn(|r| self.m[r].0[i])));
        let c = [col(0), col(1), col(2)];
        Move { m: std::array::from_fn(|r| V(std::array::from_fn(|i| c[i].0[r]))), t: next.apply(self.t) }
    }
    /// Takes what stands at `a` to `b`.
    pub fn between(a: &Frame, b: &Frame) -> Move {
        let into = Move { m: [a.x, a.y, a.z], t: -v(a.o.dot(a.x), a.o.dot(a.y), a.o.dot(a.z)) };
        let out = Move { m: std::array::from_fn(|r| v(b.x.0[r], b.y.0[r], b.z.0[r])), t: b.o };
        into.then(&out)
    }
}
