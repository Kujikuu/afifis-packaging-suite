//! What can be drawn: lines, text, pictures, dimensions, codes.

use crate::style::{self, StyleId};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tayya_geom::{pt, BBox, Curve, Xf, P2};

pub type ObjId = u64;
/// Objects made by a component have this bit set in their id.
pub const GENERATED: ObjId = 1 << 63;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Layer {
    Structural,
    Dimensions,
    Artwork,
    Annotation,
    Auxiliary,
}

impl Layer {
    pub const ALL: [Layer; 5] = [Layer::Structural, Layer::Dimensions, Layer::Artwork, Layer::Annotation, Layer::Auxiliary];
    pub fn label(self) -> &'static str {
        match self {
            Layer::Structural => "Structural",
            Layer::Dimensions => "Dimensions",
            Layer::Artwork => "Artwork",
            Layer::Annotation => "Annotation",
            Layer::Auxiliary => "Auxiliary",
        }
    }
}

/// How a crease folds in 3D.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoldInfo {
    /// Degrees. Positive folds towards the inside (away from the print).
    pub angle: f64,
    /// Folds with a lower step close first.
    pub step: i32,
    /// How many board thicknesses the panel is moved inwards, so that it lies under another one.
    pub inset: f64,
}

impl Default for FoldInfo {
    fn default() -> Self {
        FoldInfo { angle: 90.0, step: 1, inset: 0.0 }
    }
}

/// A dimension end. When it holds on to an object it follows that object.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anchor {
    pub p: P2,
    pub on: Option<(ObjId, f64)>,
}

impl Anchor {
    pub fn at(p: P2) -> Anchor {
        Anchor { p, on: None }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum DimKind {
    /// Measured along a direction: 0 is horizontal, 90 is vertical.
    Linear {
        a: Anchor,
        b: Anchor,
        dir_deg: f64,
    },
    /// Measured straight from one point to the other.
    Aligned {
        a: Anchor,
        b: Anchor,
    },
    Radius {
        on: ObjId,
        curve: Curve,
    },
    Diameter {
        on: ObjId,
        curve: Curve,
    },
    Angle {
        center: P2,
        a: Anchor,
        b: Anchor,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dim {
    pub kind: DimKind,
    /// Where the dimension line goes through.
    pub place: P2,
    /// Replaces the measured value, or adds the parameter name in front of it.
    #[serde(default)]
    pub label: String,
}

/// A finished dimension, ready to be drawn or exported.
pub struct DimShape {
    pub lines: Vec<(P2, P2)>,
    pub arcs: Vec<Curve>,
    /// Arrow tips with the direction they point to.
    pub arrows: Vec<(P2, P2)>,
    pub text_at: P2,
    pub text_angle: f64,
    pub value: f64,
    pub is_angle: bool,
    pub prefix: &'static str,
    /// Ends of a straight dimension line.
    ends: Option<(P2, P2)>,
}

impl DimShape {
    /// Moves the text past the end of the line when it is too long to stand between the arrows.
    pub fn fit_text(&mut self, width: f64, text_h: f64) {
        let Some((a, b)) = self.ends else { return };
        if a.dist(b) < width + text_h * 1.6 {
            let u = (b - a).unit();
            let past = b + u * (width / 2.0 + text_h * 0.5);
            self.text_at = past - P2::polar(text_h * 0.36, self.text_angle).left();
        }
    }
}

impl Dim {
    pub fn shape(&self, text_h: f64) -> DimShape {
        let mut s =
            DimShape { lines: vec![], arcs: vec![], arrows: vec![], text_at: self.place, text_angle: 0.0, value: 0.0, is_angle: false, prefix: "", ends: None };
        let gap = text_h * 0.4;
        match &self.kind {
            DimKind::Linear { a, b, dir_deg } => linear(&mut s, a.p, b.p, P2::polar(1.0, dir_deg.to_radians()), self.place, gap),
            DimKind::Aligned { a, b } => linear(&mut s, a.p, b.p, (b.p - a.p).unit(), self.place, gap),
            DimKind::Radius { curve, .. } | DimKind::Diameter { curve, .. } => {
                if let Curve::Arc { c, r, .. } = *curve {
                    let u = (self.place - c).unit();
                    let on = c + u * r;
                    let dia = matches!(self.kind, DimKind::Diameter { .. });
                    s.lines.push((if dia { c - u * r } else { c }, self.place));
                    s.arrows.push((on, u));
                    if dia {
                        s.arrows.push((c - u * r, -u));
                    }
                    s.value = if dia { 2.0 * r } else { r };
                    s.prefix = if dia { "Ø" } else { "R" };
                    s.text_at = self.place + pt(0.0, gap);
                }
            }
            DimKind::Angle { center, a, b } => {
                let r = self.place.dist(*center);
                let (ua, ub) = ((a.p - *center).unit(), (b.p - *center).unit());
                let ccw = ua.cross(ub) >= 0.0;
                let arc = Curve::arc_center(*center, *center + ua * r, *center + ub * r, ccw);
                s.value = ua.dot(ub).clamp(-1.0, 1.0).acos().to_degrees();
                s.is_angle = true;
                s.lines.push((*center, *center + ua * (r + gap)));
                s.lines.push((*center, *center + ub * (r + gap)));
                s.arrows.push((arc.start(), -arc.tangent(0.0)));
                s.arrows.push((arc.end(), arc.tangent(1.0)));
                s.text_at = arc.mid() + (arc.mid() - *center).unit() * gap;
                s.arcs.push(arc);
            }
        }
        s
    }
}

fn linear(s: &mut DimShape, a: P2, b: P2, u: P2, place: P2, gap: f64) {
    let n = u.left();
    let h = (place - a).dot(n);
    let (fa, fb) = (a + n * h, b + n * ((place - b).dot(n)));
    s.value = (b - a).dot(u).abs();
    for (p, f) in [(a, fa), (b, fb)] {
        let v = (f - p).unit();
        if f.dist(p) > gap {
            s.lines.push((p + v * gap * 0.6, f + v * gap));
        }
    }
    s.lines.push((fa, fb));
    s.ends = Some((fa, fb));
    let w = (fb - fa).unit();
    s.arrows.push((fa, -w));
    s.arrows.push((fb, w));
    // Text reads from the bottom or from the right.
    let mut ang = w.angle();
    if ang > std::f64::consts::FRAC_PI_2 + 1e-6 || ang <= -std::f64::consts::FRAC_PI_2 + 1e-6 {
        ang += std::f64::consts::PI;
    }
    s.text_angle = ang;
    s.text_at = fa.lerp(fb, 0.5) + P2::polar(gap, ang).left();
}

/// A picture placed on the board.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    pub name: String,
    /// The original file (PNG or JPEG), so quality is never lost.
    #[serde(with = "bytes_as_text")]
    pub file: Arc<Vec<u8>>,
    pub px: [u32; 2],
    /// Takes the unit square (0,0)-(1,1) to its place in the drawing.
    pub place: Xf,
    pub back_side: bool,
    /// Set when the picture was made from a page with sharp lines and letters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master: Option<Master>,
}

/// The PDF page that a picture shows. Print files take the page itself, so its text stays sharp
/// and its inks stay as the designer made them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Master {
    #[serde(with = "bytes_as_text")]
    pub file: Arc<Vec<u8>>,
    /// Width and height of the page in mm, and the part of it that stays after cutting.
    pub size: P2,
    pub trim: BBox,
    /// Takes the unit square of the page to the unit square of the picture. They are the same
    /// until a part of the picture is cut out.
    #[serde(default)]
    pub place: Xf,
    /// The part of the page that shows, as outlines in its unit square. Empty for all of it.
    #[serde(default)]
    pub clip: Vec<Vec<P2>>,
}

mod bytes_as_text {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use serde::{Deserialize, Deserializer, Serializer};
    use std::sync::Arc;
    pub fn serialize<S: Serializer>(b: &Arc<Vec<u8>>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&STANDARD.encode(b.as_slice()))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Arc<Vec<u8>>, D::Error> {
        let t = String::deserialize(d)?;
        STANDARD.decode(t).map(Arc::new).map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CodeKind {
    Qr,
    Ean13,
    Braille,
}

/// A code or a text that is made of bars or dots.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Code {
    pub kind: CodeKind,
    /// Lower left corner.
    pub at: P2,
    /// Width of the code. For braille, the distance between two dots.
    pub size: f64,
    pub data: String,
    #[serde(default)]
    pub angle: f64,
}

/// What a code is made of, at its place in the drawing.
#[derive(Clone, Debug, PartialEq)]
pub enum Marks {
    /// Corners of each bar.
    Bars(Vec<[P2; 4]>),
    /// Middle of each dot, and the radius of all.
    Dots(Vec<P2>, f64),
}

impl Code {
    pub fn is_braille(&self) -> bool {
        self.kind == CodeKind::Braille
    }
    /// Width and height in mm.
    pub fn room(&self) -> [f64; 2] {
        match self.kind {
            CodeKind::Qr => [self.size, self.size],
            CodeKind::Ean13 => [self.size, self.size * 0.7],
            CodeKind::Braille => crate::braille::room(&self.data, self.size),
        }
    }
    fn place(&self) -> Xf {
        Xf::rotate(self.angle).then(Xf::translate(self.at))
    }
    /// From the lower left corner, against the clock.
    pub fn corners(&self) -> [P2; 4] {
        let ([w, h], m) = (self.room(), self.place());
        [pt(0.0, 0.0), pt(w, 0.0), pt(w, h), pt(0.0, h)].map(|p| m.apply(p))
    }
    /// The bars or dots, or what is wrong with the text.
    pub fn marks(&self) -> Result<Marks, String> {
        let m = self.place();
        if self.is_braille() {
            let d = crate::braille::dots(&self.data, self.size)?;
            return Ok(Marks::Dots(d.at.iter().map(|p| m.apply(*p)).collect(), d.radius));
        }
        let corners = |b: &[f64; 4]| {
            let [x, y, w, h] = b.map(|v| v * self.size);
            [pt(x, y), pt(x + w, y), pt(x + w, y + h), pt(x, y + h)].map(|p| m.apply(p))
        };
        Ok(Marks::Bars(crate::codes::build(self.kind, &self.data)?.iter().map(corners).collect()))
    }
    /// A mirrored code would be unreadable, so only its place is mirrored.
    fn moved(&self, m: &Xf) -> Code {
        let q = self.corners().map(|p| m.apply(p));
        let (corner, side) = if !m.flips() {
            (q[0], q[1] - q[0])
        } else {
            let turned = |v: P2| (P2::polar(1.0, self.angle)).dot(v.unit());
            // The two ways to put it upright in the same room. Take the one that turns it less.
            if turned(q[0] - q[1]) >= turned(q[2] - q[3]) {
                (q[1], q[0] - q[1])
            } else {
                (q[3], q[2] - q[3])
            }
        };
        Code { at: corner, size: self.size * m.scale_factor(), angle: side.angle(), ..self.clone() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Geom {
    Curve(Curve),
    Point(P2),
    Text {
        at: P2,
        height: f64,
        angle: f64,
        text: String,
    },
    Dim(Dim),
    Picture(Picture),
    Code(Code),
    /// An area filled with slanted lines, for example a glue zone.
    Hatch {
        outline: Vec<P2>,
        angle_deg: f64,
        spacing: f64,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: ObjId,
    pub style: StyleId,
    pub layer: Layer,
    pub geom: Geom,
    #[serde(default)]
    pub fold: Option<FoldInfo>,
    #[serde(default)]
    pub hidden: bool,
}

impl Object {
    pub fn curve(style: StyleId, c: Curve) -> Object {
        let layer = if style == style::AXES { Layer::Auxiliary } else { Layer::Structural };
        Object { id: 0, style, layer, geom: Geom::Curve(c), fold: None, hidden: false }
    }
    pub fn as_curve(&self) -> Option<&Curve> {
        match &self.geom {
            Geom::Curve(c) => Some(c),
            _ => None,
        }
    }
    pub fn is_generated(&self) -> bool {
        self.id & GENERATED != 0
    }
    pub fn bbox(&self) -> BBox {
        match &self.geom {
            Geom::Curve(c) => c.bbox(),
            Geom::Point(p) => BBox::of([*p]),
            Geom::Text { at, height, angle, text } => {
                let w = height * 0.6 * text.chars().count() as f64;
                let m = Xf::rotate(*angle).then(Xf::translate(*at));
                BBox::of([pt(0.0, 0.0), pt(w, 0.0), pt(w, *height), pt(0.0, *height)].map(|p| m.apply(p)))
            }
            Geom::Dim(d) => {
                let s = d.shape(3.0);
                BBox::of(s.lines.iter().flat_map(|l| [l.0, l.1]).chain([s.text_at]))
            }
            Geom::Picture(p) => BBox::of([pt(0.0, 0.0), pt(1.0, 0.0), pt(1.0, 1.0), pt(0.0, 1.0)].map(|q| p.place.apply(q))),
            Geom::Code(c) => BBox::of(c.corners()),
            Geom::Hatch { outline, .. } => BBox::of(outline.iter().copied()),
        }
    }
    /// Moves, turns, mirrors or scales the object. One arc can become several curves.
    pub fn transformed(&self, m: &Xf) -> Vec<Object> {
        let with = |g: Geom| Object { geom: g, ..self.clone() };
        match &self.geom {
            Geom::Curve(c) => c.transform_any(m).into_iter().map(|c| with(Geom::Curve(c))).collect(),
            Geom::Point(p) => vec![with(Geom::Point(m.apply(*p)))],
            Geom::Text { at, height, angle, text } => vec![with(Geom::Text {
                at: m.apply(*at),
                height: height * m.scale_factor(),
                angle: if m.flips() { *angle } else { angle + m.angle() },
                text: text.clone(),
            })],
            Geom::Picture(p) => vec![with(Geom::Picture(Picture { place: p.place.then(*m), ..p.clone() }))],
            Geom::Code(c) => vec![with(Geom::Code(c.moved(m)))],
            Geom::Hatch { outline, angle_deg, spacing } => {
                vec![with(Geom::Hatch { outline: outline.iter().map(|p| m.apply(*p)).collect(), angle_deg: *angle_deg, spacing: *spacing })]
            }
            Geom::Dim(d) => {
                let mv = |a: &Anchor| Anchor { p: m.apply(a.p), on: a.on };
                let kind = match &d.kind {
                    DimKind::Linear { a, b, dir_deg } => {
                        DimKind::Linear { a: mv(a), b: mv(b), dir_deg: m.apply_vec(P2::polar(1.0, dir_deg.to_radians())).angle().to_degrees() }
                    }
                    DimKind::Aligned { a, b } => DimKind::Aligned { a: mv(a), b: mv(b) },
                    DimKind::Radius { on, curve } => DimKind::Radius { on: *on, curve: curve.transform(m) },
                    DimKind::Diameter { on, curve } => DimKind::Diameter { on: *on, curve: curve.transform(m) },
                    DimKind::Angle { center, a, b } => DimKind::Angle { center: m.apply(*center), a: mv(a), b: mv(b) },
                };
                vec![with(Geom::Dim(Dim { kind, place: m.apply(d.place), label: d.label.clone() }))]
            }
        }
    }
    /// How far a point is from the drawn object, for picking with the mouse.
    pub fn distance(&self, q: P2) -> f64 {
        match &self.geom {
            Geom::Curve(c) => c.nearest(q).1,
            Geom::Point(p) => p.dist(q),
            Geom::Dim(d) => {
                let s = d.shape(3.0);
                let lines = s.lines.iter().map(|l| Curve::line(l.0, l.1).nearest(q).1);
                lines.chain(s.arcs.iter().map(|a| a.nearest(q).1)).fold(s.text_at.dist(q) - 2.0, f64::min).max(0.0)
            }
            Geom::Picture(p) => {
                let u = p.place.inverse().apply(q);
                if (0.0..=1.0).contains(&u.x) && (0.0..=1.0).contains(&u.y) {
                    0.0
                } else {
                    f64::INFINITY
                }
            }
            Geom::Hatch { outline, .. } => {
                if tayya_geom::poly::contains(outline, q) {
                    0.0
                } else {
                    f64::INFINITY
                }
            }
            Geom::Text { .. } | Geom::Code(_) => {
                if self.bbox().contains(q) {
                    0.0
                } else {
                    f64::INFINITY
                }
            }
        }
    }
    /// Ends, middles and centres that the mouse can catch.
    pub fn snap_points(&self) -> Vec<(P2, Snap)> {
        match &self.geom {
            Geom::Curve(c) => {
                let mut v = Vec::new();
                if !c.is_closed() {
                    v.extend([(c.start(), Snap::End), (c.end(), Snap::End), (c.mid(), Snap::Middle)]);
                }
                if let Curve::Arc { c: center, r, .. } = c {
                    v.push((*center, Snap::Center));
                    if self.as_curve().is_some_and(Curve::is_closed) {
                        v.extend((0..4).map(|i| (*center + P2::polar(*r, i as f64 * std::f64::consts::FRAC_PI_2), Snap::Quadrant)));
                    }
                }
                v
            }
            Geom::Point(p) => vec![(*p, Snap::End)],
            Geom::Text { at, .. } | Geom::Code(Code { at, .. }) => vec![(*at, Snap::End)],
            Geom::Picture(_) => self.bbox().corners().map(|p| (p, Snap::End)).to_vec(),
            Geom::Hatch { outline, .. } => outline.iter().map(|p| (*p, Snap::End)).collect(),
            Geom::Dim(_) => vec![],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Snap {
    End,
    Middle,
    Center,
    Quadrant,
    Crossing,
    OnLine,
    Grid,
    Free,
}

impl Snap {
    pub fn label(self) -> &'static str {
        match self {
            Snap::End => "End point",
            Snap::Middle => "Middle",
            Snap::Center => "Center",
            Snap::Quadrant => "Quadrant",
            Snap::Crossing => "Intersection",
            Snap::OnLine => "On object",
            Snap::Grid => "Grid",
            Snap::Free => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(kind: CodeKind) -> Code {
        Code { kind, at: pt(10.0, 20.0), size: if kind == CodeKind::Braille { 2.5 } else { 30.0 }, data: "4006381333931".into(), angle: 0.3 }
    }

    /// A mirrored code covers the mirrored place, and is not mirrored itself.
    #[test]
    fn codes_move_with_the_box_and_stay_readable() {
        let turn = Xf::rotate(1.0).then(Xf::translate(pt(5.0, -7.0)));
        let mirror = Xf { a: -1.0, b: 0.0, c: 0.0, d: 1.0, e: 100.0, f: 0.0 };
        for kind in [CodeKind::Qr, CodeKind::Ean13, CodeKind::Braille] {
            for m in [turn, mirror, turn.then(mirror), Xf::scale(2.0, 2.0)] {
                let (old, new) = (code(kind), code(kind).moved(&m));
                let goal = old.corners().map(|p| m.apply(p));
                for p in new.corners() {
                    assert!(goal.iter().any(|q| q.dist(p) < 1e-6), "{kind:?} {p:?} {goal:?}");
                }
                let q = new.corners();
                assert!((q[1] - q[0]).left().dot(q[3] - q[0]) > 0.0, "left and right stay as they are");
            }
        }
    }
}
