//! Products that are shown in the folded box, and used to give the box its size.

use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Goods {
    pub name: String,
    pub shape: Shape,
    pub color: [u8; 3],
    /// Middle of the group on the floor of the box, away from the middle of the box.
    pub at: [f64; 3],
    /// Turn around X, Y and Z in degrees.
    pub turn: [f64; 3],
    pub scale: f64,
    /// How many side by side, behind each other and on top of each other.
    pub count: [u32; 3],
    pub gap: f64,
    pub hidden: bool,
    /// What follows the sizes of the box: a value of this product, and its formula.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<(Value, String)>,
    /// Where it stands. `at` moves it from there.
    #[serde(default)]
    pub spot: Spot,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spot {
    /// On the inner floor, in the middle.
    #[default]
    Inside,
    /// On top of the closed box.
    OnTop,
    /// To the right of the box.
    Beside,
}

/// A value of a product that can follow the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Value {
    X,
    Y,
    Z,
    CountX,
    CountY,
    CountZ,
    /// Length or diameter, width, and height of the simple shapes.
    Length,
    Width,
    Height,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    Block {
        l: f64,
        b: f64,
        h: f64,
    },
    Can {
        d: f64,
        h: f64,
    },
    Bottle {
        d: f64,
        h: f64,
        neck: f64,
    },
    /// A model from another program, in millimetres with Z up.
    Model(Arc<Solid>),
    /// Another box of the project, folded: the number of its 3D drawing.
    Part(crate::project::DrawingId),
}

/// Triangles of an imported model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Solid {
    pub tris: Vec<[[f32; 3]; 3]>,
}

impl Goods {
    pub fn new(name: &str, shape: Shape) -> Goods {
        Goods {
            name: name.into(),
            shape,
            color: [214, 224, 232],
            at: [0.0; 3],
            turn: [0.0; 3],
            scale: 1.0,
            count: [1; 3],
            gap: 1.0,
            hidden: false,
            rules: vec![],
            spot: Spot::Inside,
        }
    }

    /// The product with everything that follows the box worked out.
    pub fn ruled(&self, box_values: &crate::expr::Values) -> Goods {
        let mut g = self.clone();
        for (what, formula) in &self.rules {
            let Ok(v) = crate::expr::eval(formula, box_values) else { continue };
            if let Some(n) = g.count_of(*what) {
                *n = v.round().clamp(1.0, 50.0) as u32;
            } else if let Some(x) = g.value_of(*what).filter(|_| v.is_finite()) {
                *x = v;
            }
        }
        g
    }

    fn count_of(&mut self, v: Value) -> Option<&mut u32> {
        [Value::CountX, Value::CountY, Value::CountZ].iter().position(|x| *x == v).map(|i| &mut self.count[i])
    }
    fn value_of(&mut self, v: Value) -> Option<&mut f64> {
        match (v, &mut self.shape) {
            (Value::X, _) => Some(&mut self.at[0]),
            (Value::Y, _) => Some(&mut self.at[1]),
            (Value::Z, _) => Some(&mut self.at[2]),
            (Value::Length, Shape::Block { l: x, .. } | Shape::Can { d: x, .. } | Shape::Bottle { d: x, .. }) => Some(x),
            (Value::Width, Shape::Block { b: x, .. }) => Some(x),
            (Value::Height, Shape::Block { h: x, .. } | Shape::Can { h: x, .. } | Shape::Bottle { h: x, .. }) => Some(x),
            _ => None,
        }
    }

    /// Forgets the formula of every value that is no longer what it was: somebody typed a number there.
    pub fn free_changed(&mut self, before: &Goods) {
        let mut old = before.clone();
        let mut now = self.clone();
        self.rules
            .retain(|(v, _)| old.count_of(*v).map(|n| *n) == now.count_of(*v).map(|n| *n) && old.value_of(*v).map(|x| *x) == now.value_of(*v).map(|x| *x));
    }

    /// Turns a direction the way the product is turned.
    pub fn turned(&self) -> impl Fn([f64; 3]) -> [f64; 3] {
        let [x, y, z] = self.turn.map(|a| a.to_radians().sin_cos());
        move |p| {
            let p = [p[0], p[1] * x.1 - p[2] * x.0, p[1] * x.0 + p[2] * x.1];
            let p = [p[0] * y.1 + p[2] * y.0, p[1], p[2] * y.1 - p[0] * y.0];
            [p[0] * z.1 - p[1] * z.0, p[0] * z.0 + p[1] * z.1, p[2]]
        }
    }

    /// Turned and scaled, with the lowest point at 0 and the middle above it.
    pub fn stood(&self, tris: impl Iterator<Item = [[f64; 3]; 3]>) -> Vec<[[f64; 3]; 3]> {
        let turn = self.turned();
        let mut out: Vec<_> = tris.map(|t| t.map(|p| turn(p.map(|v| v * self.scale)))).collect();
        let (lo, hi) = bounds(&out);
        let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, lo[2]];
        out.iter_mut().flatten().for_each(|p| (0..3).for_each(|i| p[i] -= middle[i]));
        out
    }

    /// Triangles of one product as it stands. A part of the project has none here: they come from its folding.
    pub fn one(&self) -> Vec<[[f64; 3]; 3]> {
        self.stood(self.shape.triangles().into_iter())
    }

    /// Length, width and height of the whole group, when one is as big as `one`.
    pub fn group_size(&self, one: [f64; 3]) -> [f64; 3] {
        [0, 1, 2].map(|i| {
            let n = f64::from(self.count[i].max(1));
            one[i] * n + self.gap * (n - 1.0)
        })
    }

    /// Place of every product in the group.
    pub fn places(&self, one: [f64; 3]) -> Vec<[f64; 3]> {
        let all = self.group_size(one);
        let n = self.count.map(|n| n.max(1));
        let mut out = Vec::new();
        for k in 0..n[2] {
            for j in 0..n[1] {
                for i in 0..n[0] {
                    let step = |axis: usize, i: u32| f64::from(i) * (one[axis] + self.gap);
                    let centred = |axis: usize, i: u32| step(axis, i) + (one[axis] - all[axis]) / 2.0;
                    out.push([self.at[0] + centred(0, i), self.at[1] + centred(1, j), self.at[2] + step(2, k)]);
                }
            }
        }
        out
    }
}

/// Length, width and height that triangles take up.
pub fn size_of(tris: &[[[f64; 3]; 3]]) -> [f64; 3] {
    let (lo, hi) = bounds(tris);
    [0, 1, 2].map(|i| (hi[i] - lo[i]).max(0.0))
}

pub fn bounds(tris: &[[[f64; 3]; 3]]) -> ([f64; 3], [f64; 3]) {
    let mut b = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in tris.iter().flatten() {
        for (i, v) in p.iter().enumerate() {
            b.0[i] = b.0[i].min(*v);
            b.1[i] = b.1[i].max(*v);
        }
    }
    if tris.is_empty() {
        ([0.0; 3], [0.0; 3])
    } else {
        b
    }
}

impl Shape {
    fn triangles(&self) -> Vec<[[f64; 3]; 3]> {
        match self {
            Shape::Block { l, b, h } => {
                let p = |i: usize| [if i & 1 > 0 { *l } else { 0.0 }, if i & 2 > 0 { *b } else { 0.0 }, if i & 4 > 0 { *h } else { 0.0 }];
                let sides = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
                sides.iter().flat_map(|q| [[p(q[0]), p(q[1]), p(q[2])], [p(q[0]), p(q[2]), p(q[3])]]).collect()
            }
            Shape::Can { d, h } => {
                let (r, e) = (d / 2.0, (d * 0.02).min(h * 0.1));
                turned(&[(0.0, 0.0), (r - e, 0.0), (r, e), (r, h - e), (r - e, *h), (0.0, *h)])
            }
            Shape::Bottle { d, h, neck } => {
                let (r, n) = (d / 2.0, (neck / 2.0).min(d / 2.0));
                // Body, a round shoulder, the neck and a cap.
                let (e, shoulder, cap) = (d * 0.04, h * 0.62, h * 0.08);
                let mut line = vec![(0.0, 0.0), (r - e, 0.0), (r, e), (r, shoulder)];
                let rise = h * 0.18;
                line.extend((1..=8).map(|i| {
                    let a = f64::from(i) / 8.0 * std::f64::consts::FRAC_PI_2;
                    (n + (r - n) * a.cos(), shoulder + rise * a.sin())
                }));
                line.extend([(n, h - cap), (n * 1.12, h - cap), (n * 1.12, *h), (0.0, *h)]);
                turned(&line)
            }
            Shape::Model(m) => m.tris.iter().map(|t| t.map(|p| p.map(f64::from))).collect(),
            Shape::Part(_) => vec![],
        }
    }
}

/// Turns an outline of (radius, height) points around the upright axis.
fn turned(line: &[(f64, f64)]) -> Vec<[[f64; 3]; 3]> {
    const N: usize = 48;
    let p = |(r, z): (f64, f64), i: usize| {
        let (s, c) = (i as f64 / N as f64 * std::f64::consts::TAU).sin_cos();
        [r * c, r * s, z]
    };
    let mut out = Vec::new();
    for w in line.windows(2) {
        for i in 0..N {
            let (a, b, c, d) = (p(w[0], i), p(w[0], i + 1), p(w[1], i + 1), p(w[1], i));
            if w[0].0 > 0.0 {
                out.push([a, b, c]);
            }
            if w[1].0 > 0.0 {
                out.push([a, c, d]);
            }
        }
    }
    out
}

impl Serialize for Solid {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use base64::Engine;
        let bytes: Vec<u8> = self.tris.iter().flatten().flatten().flat_map(|v| v.to_le_bytes()).collect();
        s.serialize_str(&base64::engine::general_purpose::STANDARD.encode(bytes))
    }
}

impl<'de> Deserialize<'de> for Solid {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Solid, D::Error> {
        use base64::Engine;
        let text = String::deserialize(d)?;
        let bytes = base64::engine::general_purpose::STANDARD.decode(text).map_err(serde::de::Error::custom)?;
        let numbers: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        Ok(Solid { tris: numbers.chunks_exact(9).map(|c| [[c[0], c[1], c[2]], [c[3], c[4], c[5]], [c[6], c[7], c[8]]]).collect() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_follow_turning_and_counting() {
        let mut g = Goods::new("Soap", Shape::Block { l: 80.0, b: 50.0, h: 20.0 });
        g.turn = [0.0, 90.0, 0.0];
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9);
        assert!(near(size_of(&g.one()), [20.0, 50.0, 80.0]), "{:?}", size_of(&g.one()));
        (g.count, g.gap) = ([3, 2, 1], 2.0);
        assert!(near(g.group_size(size_of(&g.one())), [64.0, 102.0, 80.0]), "{:?}", g.group_size(size_of(&g.one())));
        let places = g.places(size_of(&g.one()));
        assert_eq!(places.len(), 6);
        assert!(near(places[0], [-22.0, -26.0, 0.0]) && near(places[5], [22.0, 26.0, 0.0]), "{places:?}");
    }

    #[test]
    fn a_product_can_follow_the_box() {
        let mut g = Goods::new("Soap", Shape::Block { l: 80.0, b: 50.0, h: 20.0 });
        g.rules = vec![(Value::CountX, "NX".into()), (Value::Z, "H*2".into()), (Value::Length, "L/4".into()), (Value::Y, "nothing".into())];
        let vars = [("NX", 3.0), ("H", 30.0), ("L", 100.0)].map(|(n, v)| (n.to_string(), v)).into();
        let now = g.ruled(&crate::expr::Values { vars, ..Default::default() });
        assert_eq!((now.count[0], now.at, size_of(&now.one())[0]), (3, [0.0, 0.0, 60.0], 25.0));
        // A number that is typed takes the place of the formula. The others stay.
        let mut typed = now.clone();
        typed.count[0] = 5;
        typed.free_changed(&now);
        assert_eq!(typed.rules.len(), 3);
    }

    #[test]
    fn round_shapes_have_their_size_and_a_model_is_kept_in_the_file() {
        let bottle = Goods::new("Bottle", Shape::Bottle { d: 60.0, h: 200.0, neck: 25.0 });
        let s = size_of(&bottle.one());
        assert!((s[0] - 60.0).abs() < 0.1 && (s[2] - 200.0).abs() < 1e-9, "{s:?}");
        let solid = Solid { tris: vec![[[1.5, 2.0, 3.0], [4.0, 5.25, 6.0], [7.0, 8.0, -9.0]]] };
        let g = Goods::new("Part", Shape::Model(Arc::new(solid)));
        let text = serde_json::to_string(&g).unwrap();
        assert_eq!(serde_json::from_str::<Goods>(&text).unwrap(), g);
    }
}
