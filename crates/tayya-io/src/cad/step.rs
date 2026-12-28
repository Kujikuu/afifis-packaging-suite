//! Reads STEP files (AP203, AP214 and AP242): solids and surfaces with their exact shape, the
//! triangles that some programs save next to them, and assemblies with every part in its place.

use super::curve::*;
use super::face::Face;
use super::surface::*;
use super::vec::*;
use super::{share, tolerance, Tris};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Clone, Debug)]
enum Val {
    Num(f64),
    Ref(usize),
    /// Words between dots, like `.T.`
    Word(String),
    Text,
    List(Vec<Val>),
    /// A value with its type around it, like `LENGTH_MEASURE(25.4)`.
    Typed(Vec<Val>),
    None,
}

/// One line of the file. Most have one part. Some are put together from several.
type Entity = Vec<(String, Vec<Val>)>;

struct File {
    all: HashMap<usize, Entity>,
    tol: f64,
    edges: HashMap<usize, OnceLock<Vec<V>>>,
}

pub fn read(text: &str) -> Result<Tris, String> {
    let all = parse(text)?;
    let edges = all.iter().filter(|(_, e)| e[0].0 == "EDGE_CURVE").map(|(i, _)| (*i, OnceLock::new())).collect();
    let mut file = File { all, tol: 0.0, edges };
    let points = file.all.values().filter(|e| e[0].0 == "CARTESIAN_POINT").filter_map(|e| point(e[0].1.get(1)?));
    // A ball or a ring may have no other point than its middle.
    let wide = file.all.values().filter(|e| e[0].0 == "SPHERICAL_SURFACE" || e[0].0 == "TOROIDAL_SURFACE");
    let wide = wide.map(|e| e[0].1.iter().skip(2).filter_map(|r| r.num()).sum::<f64>() * 2.0);
    file.tol = tolerance(wide.fold(extent(points), f64::max));
    Ok(file.build())
}

/// Splits the file into its lines and reads the values in them.
fn parse(text: &str) -> Result<HashMap<usize, Entity>, String> {
    let b = text.as_bytes();
    let mut at = text.find("DATA;").or_else(|| text.find("DATA(")).ok_or("This STEP file has no data in it")? + 5;
    let mut all = HashMap::new();
    while at < b.len() {
        blank(b, &mut at);
        if at < b.len() && b[at] == b'#' {
            let mut p = Reader { b, at, deep: 0 };
            if let Some((id, e)) = p.line() {
                all.insert(id, e);
            }
            at = p.at.max(at + 1);
        }
        // On to the next line, past any text that holds a semicolon.
        while at < b.len() && b[at] != b';' {
            if b[at] == b'\'' {
                at += 1;
                while at < b.len() && b[at] != b'\'' {
                    at += 1;
                }
            }
            at += 1;
        }
        at += 1;
    }
    Ok(all)
}

/// Skips spaces and notes.
fn blank(b: &[u8], at: &mut usize) {
    while *at < b.len() {
        if b[*at].is_ascii_whitespace() {
            *at += 1;
        } else if b[*at..].starts_with(b"/*") {
            *at += 2;
            while *at < b.len() && !b[*at..].starts_with(b"*/") {
                *at += 1;
            }
            *at += 2;
        } else {
            break;
        }
    }
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
    deep: u32,
}

impl Reader<'_> {
    fn peek(&mut self) -> Option<u8> {
        blank(self.b, &mut self.at);
        self.b.get(self.at).copied()
    }
    fn eat(&mut self, c: u8) -> Option<()> {
        (self.peek()? == c).then(|| self.at += 1)
    }
    fn run(&mut self, ok: impl Fn(u8) -> bool) -> String {
        let from = self.at;
        while self.at < self.b.len() && ok(self.b[self.at]) {
            self.at += 1;
        }
        String::from_utf8_lossy(&self.b[from..self.at]).into_owned()
    }
    fn name(&mut self) -> String {
        self.run(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'!').to_uppercase()
    }
    fn number(&mut self) -> Option<usize> {
        self.eat(b'#')?;
        self.run(|c| c.is_ascii_digit()).parse().ok()
    }
    fn line(&mut self) -> Option<(usize, Entity)> {
        let id = self.number()?;
        self.eat(b'=')?;
        let mut parts = Vec::new();
        if self.peek()? == b'(' {
            self.at += 1;
            while self.peek()? != b')' {
                let name = self.name();
                parts.push((name, self.list()?));
            }
        } else {
            let name = self.name();
            parts.push((name, self.list()?));
        }
        (!parts.is_empty()).then_some((id, parts))
    }
    fn list(&mut self) -> Option<Vec<Val>> {
        self.eat(b'(')?;
        self.deep += 1;
        if self.deep > 40 {
            return None;
        }
        let mut out = Vec::new();
        while self.peek()? != b')' {
            out.push(self.value()?);
            if self.peek()? == b',' {
                self.at += 1;
            }
        }
        self.at += 1;
        self.deep -= 1;
        Some(out)
    }
    fn value(&mut self) -> Option<Val> {
        Some(match self.peek()? {
            b'#' => Val::Ref(self.number()?),
            b'(' => Val::List(self.list()?),
            b'\'' => {
                self.at += 1;
                // Two quotes in a row are one quote inside the text.
                loop {
                    self.run(|c| c != b'\'');
                    self.at += 1;
                    if self.b.get(self.at) != Some(&b'\'') {
                        break Val::Text;
                    }
                    self.at += 1;
                }
            }
            b'"' => {
                self.at += 1;
                self.run(|c| c != b'"');
                self.at += 1;
                Val::None
            }
            b'.' => {
                self.at += 1;
                let w = self.run(|c| c != b'.');
                self.at += 1;
                Val::Word(w.to_uppercase())
            }
            b'$' | b'*' => {
                self.at += 1;
                Val::None
            }
            c if c.is_ascii_digit() || c == b'-' || c == b'+' => Val::Num(self.run(|c| c.is_ascii_digit() || b"+-.eE".contains(&c)).parse().ok()?),
            c if c.is_ascii_alphabetic() => {
                self.name();
                Val::Typed(self.list()?)
            }
            _ => return None,
        })
    }
}

impl Val {
    fn num(&self) -> Option<f64> {
        match self {
            Val::Num(n) => Some(*n),
            Val::Typed(v) => v.first()?.num(),
            _ => None,
        }
    }
    fn id(&self) -> Option<usize> {
        if let Val::Ref(i) = self {
            Some(*i)
        } else {
            None
        }
    }
    fn list(&self) -> &[Val] {
        match self {
            Val::List(l) => l,
            _ => &[],
        }
    }
    fn is(&self, word: &str) -> bool {
        matches!(self, Val::Word(w) if w == word)
    }
    fn nums(&self) -> Vec<f64> {
        self.list().iter().filter_map(Val::num).collect()
    }
    fn ids(&self) -> impl Iterator<Item = usize> + '_ {
        self.list().iter().filter_map(Val::id)
    }
}

fn point(v: &Val) -> Option<V> {
    let n = v.nums();
    Some(V([*n.first()?, *n.get(1)?, n.get(2).copied().unwrap_or(0.0)]))
}

/// Every knot as often as the file says it counts.
fn spread(times: &Val, knots: &Val) -> Vec<f64> {
    times.nums().iter().zip(knots.nums()).flat_map(|(n, k)| std::iter::repeat_n(k, (*n as usize).min(60))).collect()
}

/// Knots for the kinds of splines that leave them out.
fn usual_knots(kind: &str, degree: usize, count: usize) -> Vec<f64> {
    match kind {
        // Pieces that only share their end points.
        "BEZIER" => {
            (0..count + degree + 1).map(|i| if i == 0 { 0.0 } else { ((i - 1) / degree) as f64 }).map(|k| k.min(((count - 1) / degree) as f64)).collect()
        }
        "QUASI" => (0..count + degree + 1).map(|i| (i.max(degree) - degree).min(count - degree) as f64).collect(),
        _ => (0..count + degree + 1).map(|i| i as f64).collect(),
    }
}

const SOLIDS: &[&str] = &[
    "MANIFOLD_SOLID_BREP",
    "FACETED_BREP",
    "BREP_WITH_VOIDS",
    "SHELL_BASED_SURFACE_MODEL",
    "FACE_BASED_SURFACE_MODEL",
    "GEOMETRIC_SET",
    "GEOMETRIC_CURVE_SET",
    "OPEN_SHELL",
    "CLOSED_SHELL",
    "CONNECTED_FACE_SET",
    "ORIENTED_CLOSED_SHELL",
    "ORIENTED_OPEN_SHELL",
];
const FACETS: &[&str] = &[
    "TESSELLATED_SOLID",
    "TESSELLATED_SHELL",
    "TESSELLATED_GEOMETRIC_SET",
    "TRIANGULATED_FACE",
    "COMPLEX_TRIANGULATED_FACE",
    "TRIANGULATED_SURFACE_SET",
    "COMPLEX_TRIANGULATED_SURFACE_SET",
];

impl File {
    /// The values of one part of an entity.
    fn part(&self, id: usize, name: &str) -> Option<&[Val]> {
        self.all.get(&id)?.iter().find(|p| p.0 == name).map(|p| &p.1[..])
    }
    fn name(&self, id: usize) -> &str {
        self.all.get(&id).map_or("", |e| &e[0].0)
    }
    /// The values of an entity that has one part.
    fn args(&self, id: usize) -> &[Val] {
        self.all.get(&id).map_or(&[], |e| &e[0].1)
    }
    fn each<'a>(&'a self, name: &'a str) -> impl Iterator<Item = (usize, &'a [Val])> {
        self.all.iter().filter_map(move |(i, e)| e.iter().find(|p| p.0 == name).map(|p| (*i, &p.1[..])))
    }

    fn point(&self, v: &Val) -> Option<V> {
        let id = v.id()?;
        match self.name(id) {
            "VERTEX_POINT" => self.point(self.args(id).get(1)?),
            "CARTESIAN_POINT" => point(self.args(id).get(1)?),
            _ => None,
        }
    }
    fn direction(&self, v: &Val) -> Option<V> {
        point(self.args(v.id()?).get(1)?)
    }
    fn vector(&self, v: &Val) -> Option<V> {
        let a = self.args(v.id()?);
        Some(self.direction(a.get(1)?)?.unit() * a.get(2)?.num()?)
    }
    fn frame(&self, place: &Val) -> Option<Frame> {
        let a = self.args(place.id()?);
        let z = a.get(2).and_then(|z| self.direction(z)).unwrap_or(v(0.0, 0.0, 1.0));
        Some(Frame::new(self.point(a.get(1)?)?, z, Some(a.get(3).and_then(|x| self.direction(x)).unwrap_or(v(1.0, 0.0, 0.0)))))
    }

    fn curve(&self, id: usize, deep: u32) -> Option<Curve> {
        if deep > 12 {
            return None;
        }
        let a = self.args(id);
        let num = |i: usize| a.get(i)?.num();
        Some(match self.name(id) {
            "LINE" => Curve::Line { p: self.point(a.get(1)?)?, d: self.vector(a.get(2)?)? },
            "CIRCLE" => {
                let (f, r) = (self.frame(a.get(1)?)?, num(2)?);
                Curve::Conic { c: f.o, x: f.x * r, y: f.y * r }
            }
            "ELLIPSE" => {
                let f = self.frame(a.get(1)?)?;
                Curve::Conic { c: f.o, x: f.x * num(2)?, y: f.y * num(3)? }
            }
            "PARABOLA" => {
                let (f, r) = (self.frame(a.get(1)?)?, num(2)?);
                Curve::Parabola { c: f.o, x: f.x * r, y: f.y * (2.0 * r) }
            }
            "HYPERBOLA" => {
                let f = self.frame(a.get(1)?)?;
                Curve::Hyperbola { c: f.o, x: f.x * num(2)?, y: f.y * num(3)? }
            }
            "POLYLINE" => Curve::Points(a.get(1)?.list().iter().filter_map(|p| self.point(p)).collect()),
            "SURFACE_CURVE" | "SEAM_CURVE" | "INTERSECTION_CURVE" => self.curve(a.get(1)?.id()?, deep + 1)?,
            "TRIMMED_CURVE" => {
                let c = self.curve(a.get(1)?.id()?, deep + 1)?;
                let end = |v: &Val| {
                    let place = v.list().iter().find_map(|v| self.point(v));
                    place.or_else(|| v.list().iter().find_map(Val::num).map(|t| c.at(self.value_on(a.get(1).and_then(Val::id).unwrap_or(0), t))))
                };
                Curve::Points(c.between(end(a.get(2)?)?, end(a.get(3)?)?, !a.get(4)?.is("F"), self.tol))
            }
            "COMPOSITE_CURVE" => {
                let mut out: Vec<V> = Vec::new();
                for s in a.get(1)?.ids() {
                    let s = self.args(s);
                    let c = self.curve(s.get(2)?.id()?, deep + 1)?;
                    let [lo, hi] = c.domain()?;
                    let mut p = c.sample(lo, hi, self.tol);
                    if s.get(1)?.is("F") {
                        p.reverse();
                    }
                    out.extend(p.into_iter().skip(usize::from(!out.is_empty())));
                }
                Curve::Points(out)
            }
            _ => Curve::Nurbs(self.spline(id)?),
        })
    }

    /// The value on a curve that a trimming number of the file means.
    fn value_on(&self, id: usize, t: f64) -> f64 {
        let degrees = self.each("PLANE_ANGLE_UNIT").any(|(i, _)| self.part(i, "CONVERSION_BASED_UNIT").is_some());
        if degrees && matches!(self.name(id), "CIRCLE" | "ELLIPSE") {
            t.to_radians()
        } else {
            t
        }
    }

    fn spline(&self, id: usize) -> Option<Nurbs> {
        // Written in one piece, the name comes first. In parts, every part has only its own values.
        let whole = |name: &str| self.part(id, name).filter(|a| a.len() > 5);
        let (base, knots, kind) = if let Some(a) = whole("B_SPLINE_CURVE_WITH_KNOTS") {
            (&a[1..], Some((a.get(6)?, a.get(7)?)), "")
        } else if let Some((a, k)) =
            [("BEZIER_CURVE", "BEZIER"), ("QUASI_UNIFORM_CURVE", "QUASI"), ("UNIFORM_CURVE", "UNIFORM")].iter().find_map(|(n, k)| Some((whole(n)?, *k)))
        {
            (&a[1..], None, k)
        } else {
            let a = self.part(id, "B_SPLINE_CURVE")?;
            let k = self.part(id, "B_SPLINE_CURVE_WITH_KNOTS").and_then(|k| Some((k.first()?, k.get(1)?)));
            (a, k, self.kind(id, "CURVE"))
        };
        let degree = base.first()?.num()? as usize;
        let mut points: Vec<[f64; 4]> = base.get(1)?.list().iter().map(|p| self.point(p).map(|p| [p.0[0], p.0[1], p.0[2], 1.0])).collect::<Option<_>>()?;
        if let Some(w) = self.part(id, "RATIONAL_B_SPLINE_CURVE") {
            for (p, w) in points.iter_mut().zip(w.first()?.nums()) {
                *p = p.map(|x| x * w);
            }
        }
        let knots = knots.map_or_else(|| usual_knots(kind, degree.max(1), points.len()), |(m, k)| spread(m, k));
        Nurbs::new(degree, knots, points)
    }
    fn kind(&self, id: usize, what: &str) -> &'static str {
        let has = |n: &str| self.part(id, &format!("{n}_{what}")).is_some();
        if has("BEZIER") {
            "BEZIER"
        } else if has("QUASI_UNIFORM") {
            "QUASI"
        } else {
            "UNIFORM"
        }
    }

    /// A surface, and whether the file's idea of its outside is the other way around.
    fn surface(&self, id: usize, angle: f64, deep: u32) -> Option<(Surface, bool)> {
        if deep > 12 {
            return None;
        }
        let a = self.args(id);
        let num = |i: usize| a.get(i)?.num();
        let s = match self.name(id) {
            "PLANE" => Surface::Plane(self.frame(a.get(1)?)?),
            "CYLINDRICAL_SURFACE" => Surface::Cone { f: self.frame(a.get(1)?)?, r: num(2)?, slope: 0.0 },
            "CONICAL_SURFACE" => Surface::Cone { f: self.frame(a.get(1)?)?, r: num(2)?, slope: (num(3)? * angle).tan() },
            "SPHERICAL_SURFACE" => Surface::Sphere { f: self.frame(a.get(1)?)?, r: num(2)? },
            "TOROIDAL_SURFACE" | "DEGENERATE_TOROIDAL_SURFACE" => Surface::Torus { f: self.frame(a.get(1)?)?, big: num(2)?, small: num(3)? },
            "SURFACE_OF_LINEAR_EXTRUSION" => Surface::push(self.curve(a.get(1)?.id()?, 0)?, self.vector(a.get(2)?)?),
            "SURFACE_OF_REVOLUTION" => {
                let axis = self.args(a.get(2)?.id()?);
                let z = axis.get(2).and_then(|z| self.direction(z)).unwrap_or(v(0.0, 0.0, 1.0));
                return Some(Surface::turn(self.curve(a.get(1)?.id()?, 0)?, self.point(axis.get(1)?)?, z));
            }
            "RECTANGULAR_TRIMMED_SURFACE" => {
                let (s, flip) = self.surface(a.get(1)?.id()?, angle, deep + 1)?;
                return Some((s, flip != (a.get(6).is_some_and(|w| w.is("F")) != a.get(7).is_some_and(|w| w.is("F")))));
            }
            "CURVE_BOUNDED_SURFACE" => return self.surface(a.get(1)?.id()?, angle, deep + 1),
            "OFFSET_SURFACE" => {
                let (s, flip) = self.surface(a.get(1)?.id()?, angle, deep + 1)?;
                return Some((Surface::Offset(Box::new(s), num(2)? * if flip { -1.0 } else { 1.0 }), flip));
            }
            _ => Surface::Nurbs(Box::new(self.patch(id)?)),
        };
        Some((s, false))
    }

    fn patch(&self, id: usize) -> Option<Patch> {
        let whole = |name: &str| self.part(id, name).filter(|a| a.len() > 6);
        let (base, knots, kind) = if let Some(a) = whole("B_SPLINE_SURFACE_WITH_KNOTS") {
            (&a[1..], Some([(a.get(8)?, a.get(10)?), (a.get(9)?, a.get(11)?)]), "")
        } else if let Some((a, k)) =
            [("BEZIER_SURFACE", "BEZIER"), ("QUASI_UNIFORM_SURFACE", "QUASI"), ("UNIFORM_SURFACE", "UNIFORM")].iter().find_map(|(n, k)| Some((whole(n)?, *k)))
        {
            (&a[1..], None, k)
        } else {
            let a = self.part(id, "B_SPLINE_SURFACE")?;
            let k = self.part(id, "B_SPLINE_SURFACE_WITH_KNOTS").and_then(|k| Some([(k.first()?, k.get(2)?), (k.get(1)?, k.get(3)?)]));
            (a, k, self.kind(id, "SURFACE"))
        };
        let degree = [base.first()?.num()? as usize, base.get(1)?.num()? as usize];
        let mut points: Vec<Vec<[f64; 4]>> = Vec::new();
        for row in base.get(2)?.list() {
            points.push(row.list().iter().map(|p| self.point(p).map(|p| [p.0[0], p.0[1], p.0[2], 1.0])).collect::<Option<_>>()?);
        }
        if let Some(w) = self.part(id, "RATIONAL_B_SPLINE_SURFACE") {
            for (row, w) in points.iter_mut().zip(w.first()?.list()) {
                for (p, w) in row.iter_mut().zip(w.nums()) {
                    *p = p.map(|x| x * w);
                }
            }
        }
        let count = [points.len(), points.first()?.len()];
        let knots = std::array::from_fn(|i| match &knots {
            Some(k) => spread(k[i].0, k[i].1),
            None => usual_knots(kind, degree[i].max(1), count[i]),
        });
        Patch::new(degree, knots, points)
    }

    /// The points of an edge, the same ones for both faces that meet there.
    fn edge(&self, id: usize) -> &[V] {
        let Some(slot) = self.edges.get(&id) else { return &[] };
        slot.get_or_init(|| {
            let a = self.args(id);
            let ends = a.get(1).and_then(|p| self.point(p)).zip(a.get(2).and_then(|p| self.point(p)));
            let Some((from, to)) = ends else { return vec![] };
            let along = !a.get(4).is_some_and(|w| w.is("F"));
            match a.get(3).and_then(Val::id).and_then(|c| self.curve(c, 0)) {
                Some(c) => c.between(from, to, along, self.tol),
                None => vec![from, to],
            }
        })
    }

    fn row(&self, id: usize) -> Vec<V> {
        let a = self.args(id);
        let mut out: Vec<V> = Vec::new();
        match self.name(id) {
            "POLY_LOOP" => out = a.get(1).map_or(vec![], |l| l.list().iter().filter_map(|p| self.point(p)).collect()),
            "EDGE_LOOP" => {
                for e in a.get(1).into_iter().flat_map(Val::ids) {
                    let e = self.args(e);
                    let Some(id) = e.get(3).and_then(Val::id) else { continue };
                    let p = self.edge(id);
                    let Some(n) = p.len().checked_sub(1) else { continue };
                    if e.get(4).is_some_and(|w| w.is("F")) {
                        out.extend(p[1..].iter().rev());
                    } else {
                        out.extend(&p[..n]);
                    }
                }
            }
            _ => {}
        }
        out.dedup();
        out
    }

    fn face(&self, id: usize, flip: bool, angle: f64) -> Option<Face> {
        let a = self.args(id);
        match self.name(id) {
            "ORIENTED_FACE" => self.face(a.get(2)?.id()?, flip != a.get(3)?.is("F"), angle),
            "ADVANCED_FACE" | "FACE_SURFACE" | "FACE" => {
                let mut loops: Vec<Vec<V>> = Vec::new();
                for b in a.get(1)?.ids() {
                    let b = self.args(b);
                    let mut l = self.row(b.get(1)?.id()?);
                    if b.get(2).is_some_and(|w| w.is("F")) {
                        l.reverse();
                    }
                    if l.len() > 1 {
                        loops.push(l);
                    }
                }
                let (surface, turned, same) = match a.get(2).and_then(Val::id) {
                    Some(s) => {
                        let (s, turned) = self.surface(s, angle, 0)?;
                        (s, turned, !a.get(3).is_some_and(|w| w.is("F")))
                    }
                    // Faces of plain facets come without a surface: they are flat.
                    None => (flat_through(loops.first()?)?, false, true),
                };
                if flip {
                    loops.iter_mut().for_each(|l| l.reverse());
                }
                Some(Face { surface, sure: true, same: (same != turned) != flip, loops, whole: None })
            }
            // Surfaces that stand alone, without a shell around them.
            "RECTANGULAR_TRIMMED_SURFACE" => {
                let (surface, turned) = self.surface(id, angle, 0)?;
                let [a, b, c, d] = [2, 3, 4, 5].map(|i| a.get(i).and_then(Val::num));
                let span = |a: f64, b: f64| if a < b { [a, b] } else { [b, a] };
                Some(Face { surface, sure: true, same: !turned, loops: vec![], whole: Some([span(a?, b?), span(c?, d?)]) })
            }
            _ => {
                let (surface, turned) = self.surface(id, angle, 0)?;
                Some(Face { surface, sure: true, same: !turned, loops: vec![], whole: None })
            }
        }
    }

    /// Finds the faces in a solid, a shell or a set.
    fn faces(&self, id: usize, flip: bool, deep: u32, out: &mut Vec<(usize, bool)>) {
        if deep > 12 {
            return;
        }
        let name = self.name(id);
        if ["ADVANCED_FACE", "FACE_SURFACE", "FACE", "ORIENTED_FACE"].contains(&name) || name.ends_with("_SURFACE") && deep > 0 {
            out.push((id, flip));
        } else if SOLIDS.contains(&name) || name.is_empty() {
            let a = self.args(id);
            let flip = flip != (name.starts_with("ORIENTED") && a.last().is_some_and(|w| w.is("F")));
            for v in a.iter().skip(1) {
                v.id().into_iter().chain(v.ids()).for_each(|i| self.faces(i, flip, deep + 1, out));
            }
        } else if name == "B_SPLINE_SURFACE" || name == "BOUNDED_SURFACE" {
            out.push((id, flip));
        }
    }

    /// Triangles that are saved as such.
    fn facets(&self, id: usize, deep: u32, out: &mut Tris) -> Option<()> {
        let (name, a) = (self.name(id), self.args(id));
        if deep > 6 || !FACETS.contains(&name) {
            return None;
        }
        if !name.contains("TRIANGULATED") {
            for i in a.get(1)?.ids() {
                self.facets(i, deep + 1, out);
            }
            return Some(());
        }
        let points: Vec<V> = self.args(a.get(1)?.id()?).last()?.list().iter().filter_map(point).collect();
        // Sets leave out the link to the exact face.
        let at = if name.ends_with("_SET") { 4 } else { 5 };
        let own: Vec<usize> = a.get(at)?.nums().into_iter().map(|n| n as usize).collect();
        let place = |n: f64| {
            let n = n as usize;
            let n = if own.is_empty() { n } else { *own.get(n.checked_sub(1)?)? };
            points.get(n.checked_sub(1)?).map(|p| p.0.map(|x| x as f32))
        };
        let mut add = |t: [f64; 3]| {
            if let [Some(a), Some(b), Some(c)] = t.map(place) {
                out.push([a, b, c]);
            }
        };
        if name.starts_with("COMPLEX") {
            for s in a.get(at + 1)?.list().iter().map(Val::nums) {
                s.windows(3).enumerate().for_each(|(i, w)| add(if i % 2 == 0 { [w[0], w[1], w[2]] } else { [w[1], w[0], w[2]] }));
            }
            for f in a.get(at + 2)?.list().iter().map(Val::nums).filter(|f| f.len() > 2) {
                (1..f.len() - 1).for_each(|i| add([f[0], f[i], f[i + 1]]));
            }
        } else {
            a.get(at + 1)?.list().iter().map(Val::nums).filter(|t| t.len() == 3).for_each(|t| add([t[0], t[1], t[2]]));
        }
        Some(())
    }

    /// Millimetres in one unit of length, and radians in one unit of angle.
    fn units(&self, context: Option<usize>) -> (f64, f64) {
        let (mut length, mut angle) = (1.0, 1.0);
        let units = context.and_then(|c| self.part(c, "GLOBAL_UNIT_ASSIGNED_CONTEXT")).and_then(|u| u.first());
        for u in units.into_iter().flat_map(Val::ids) {
            if self.part(u, "LENGTH_UNIT").is_some() {
                length = self.unit(u, 0).unwrap_or(0.001) * 1000.0;
            } else if self.part(u, "PLANE_ANGLE_UNIT").is_some() {
                angle = self.unit(u, 0).unwrap_or(1.0);
            }
        }
        (length, angle)
    }
    fn unit(&self, id: usize, deep: u32) -> Option<f64> {
        if let Some(a) = self.part(id, "SI_UNIT") {
            let Val::Word(w) = a.first()? else { return Some(1.0) };
            return Some(match w.as_str() {
                "KILO" => 1e3,
                "DECI" => 0.1,
                "CENTI" => 0.01,
                "MILLI" => 1e-3,
                "MICRO" => 1e-6,
                "NANO" => 1e-9,
                _ => 1.0,
            });
        }
        let a = self.part(id, "CONVERSION_BASED_UNIT")?;
        let by = self.all.get(&a.get(1)?.id()?)?.iter().find_map(|p| Some((p.1.first()?.num()?, p.1.get(1)?.id()?)))?;
        if deep > 5 {
            None
        } else {
            Some(by.0 * self.unit(by.1, deep + 1)?)
        }
    }

    /// The items and the context of a representation, whatever it is called.
    fn representation(&self, id: usize) -> Option<(&[Val], Option<usize>)> {
        let e = self.all.get(&id)?;
        let p = e.iter().find(|p| p.0 == "REPRESENTATION" || p.0.ends_with("_REPRESENTATION") && p.1.len() >= 3)?;
        Some((p.1.get(1)?.list(), p.1.get(2)?.id()))
    }

    fn build(&self) -> Tris {
        // What stands directly in every representation, and which part stands where in it.
        let mut parts: HashMap<usize, Tris> = HashMap::new();
        let mut inside: HashMap<usize, Vec<(usize, Move)>> = HashMap::new();
        let mut jobs: Vec<(usize, Face, f64)> = Vec::new();
        let mut used: HashSet<usize> = HashSet::new();
        let mut reps: Vec<usize> = self.all.keys().copied().filter(|i| self.representation(*i).is_some()).collect();
        reps.sort_unstable();
        for &r in &reps {
            let Some((items, context)) = self.representation(r) else { continue };
            let (length, angle) = self.units(context);
            let mut found = Vec::new();
            for i in items.iter().filter_map(Val::id) {
                let before = found.len();
                self.faces(i, false, 0, &mut found);
                let mut plain = Tris::new();
                if self.facets(i, 0, &mut plain).is_some() {
                    let scaled = plain.into_iter().map(|t| t.map(|p| p.map(|x| x * length as f32)));
                    parts.entry(r).or_default().extend(scaled);
                }
                if before != found.len() {
                    used.insert(i);
                }
                if self.name(i) == "MAPPED_ITEM" {
                    if let Some((child, m)) = self.mapped(i, length) {
                        inside.entry(r).or_default().push((child, m));
                    }
                }
            }
            // Exact faces win over the triangles saved beside them.
            jobs.extend(found.into_iter().filter_map(|(f, flip)| Some((r, self.face(f, flip, angle)?, length))));
        }
        for (r, t) in self.mesh(jobs) {
            parts.entry(r).or_default().extend(t);
        }

        // Representations that are only two names for the same thing.
        let mut same: HashMap<usize, Vec<usize>> = HashMap::new();
        for (id, a) in self.each("SHAPE_REPRESENTATION_RELATIONSHIP").chain(self.each("REPRESENTATION_RELATIONSHIP")) {
            let ends = self.part(id, "REPRESENTATION_RELATIONSHIP").unwrap_or(a);
            let Some([Some(a), Some(b)]) = ends.get(2..4).map(|e| [e[0].id(), e[1].id()]) else { continue };
            if self.part(id, "REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION").is_none() {
                same.entry(a).or_default().push(b);
                same.entry(b).or_default().push(a);
            }
        }
        for (id, a) in self.each("REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION") {
            if let Some((parent, child, m)) = self.placed(id, a) {
                inside.entry(parent).or_default().push((child, m));
            }
        }
        let group = |r: usize| {
            let (mut seen, mut next) = (HashSet::from([r]), vec![r]);
            while let Some(n) = next.pop() {
                next.extend(same.get(&n).into_iter().flatten().filter(|m| seen.insert(**m)));
            }
            let mut g: Vec<usize> = seen.into_iter().collect();
            g.sort_unstable();
            g
        };
        let children: HashSet<usize> = inside.values().flatten().flat_map(|c| group(c.0)).collect();
        let mut out = Tris::new();
        let mut done = HashSet::new();
        for r in reps.iter().copied().filter(|r| !children.contains(r)) {
            let g = group(r);
            if g.iter().any(|m| !done.insert(*m)) {
                continue;
            }
            let mut work = vec![(g, Move::NONE, 0)];
            while let Some((g, m, deep)) = work.pop() {
                for r in g {
                    let place = |p: [f32; 3]| m.apply(V(p.map(f64::from))).0.map(|x| x as f32);
                    out.extend(parts.get(&r).into_iter().flatten().map(|t| t.map(place)));
                    if deep < 30 && out.len() < 3_000_000 {
                        work.extend(inside.get(&r).into_iter().flatten().map(|(c, n)| (group(*c), n.then(&m), deep + 1)));
                    }
                }
            }
        }
        if out.is_empty() {
            // Some programs leave the solids outside any representation.
            let mut all: Vec<usize> = self.all.keys().copied().filter(|i| SOLIDS.contains(&self.name(*i))).collect();
            all.sort_unstable();
            let mut found = Vec::new();
            all.iter().for_each(|i| self.faces(*i, false, 0, &mut found));
            let mut seen = HashSet::new();
            found.retain(|f| seen.insert(f.0));
            let context = self.each("GLOBAL_UNIT_ASSIGNED_CONTEXT").map(|c| c.0).min();
            let (length, angle) = self.units(context);
            let jobs = found.into_iter().filter_map(|(f, flip)| Some((0, self.face(f, flip, angle)?, length))).collect();
            out = self.mesh(jobs).into_iter().flat_map(|m| m.1).collect();
        }
        out
    }

    /// Meshes many faces at once, on all the cores.
    fn mesh(&self, jobs: Vec<(usize, Face, f64)>) -> Vec<(usize, Tris)> {
        share(&jobs, |(r, face, length)| {
            let mut t = Tris::new();
            face.mesh(self.tol, &mut t);
            if *length != 1.0 {
                t.iter_mut().flatten().flatten().for_each(|x| *x *= *length as f32);
            }
            (*r, t)
        })
    }

    fn mapped(&self, id: usize, length: f64) -> Option<(usize, Move)> {
        let a = self.args(id);
        let map = self.args(a.get(1)?.id()?);
        let from = self.frame(map.first()?)?;
        let to = self.frame(a.get(2)?)?;
        Some((map.get(1)?.id()?, scaled(Move::between(&from, &to), length)))
    }

    /// Which part a line of an assembly puts into which, and where.
    fn placed(&self, id: usize, a: &[Val]) -> Option<(usize, usize, Move)> {
        let ends = self.part(id, "REPRESENTATION_RELATIONSHIP")?;
        let (first, second) = (ends.get(2)?.id()?, ends.get(3)?.id()?);
        let t = self.args(a.first()?.id()?);
        let (one, two) = (self.frame(t.get(2)?)?, self.frame(t.get(3)?)?);
        // The part comes first in most files. The product structure tells for sure.
        let usage = self.each("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION").find(|(_, c)| c.first().and_then(Val::id) == Some(id));
        let child = usage.and_then(|(_, c)| {
            let usage = self.args(c.get(1)?.id()?).get(2)?.id()?;
            let product = self.args(usage).get(4)?.id()?;
            self.each("SHAPE_DEFINITION_REPRESENTATION")
                .find(|(_, s)| s.first().and_then(Val::id).and_then(|p| self.args(p).get(2)?.id()) == Some(product))?
                .1
                .get(1)?
                .id()
        });
        let unit = |r: usize| self.units(self.representation(r).and_then(|r| r.1)).0;
        let turned = child == Some(second) && child != Some(first);
        let grow = |f: Frame, by: f64| Frame { o: f.o * by, ..f };
        let (one, two) = (grow(one, unit(first)), grow(two, unit(second)));
        Some(if turned { (first, second, Move::between(&two, &one)) } else { (second, first, Move::between(&one, &two)) })
    }
}

fn scaled(m: Move, by: f64) -> Move {
    Move { t: m.t * by, ..m }
}

/// The plane that a row of points lies in.
pub fn flat_through(l: &[V]) -> Option<Surface> {
    let o = *l.first()?;
    let n = (1..l.len().saturating_sub(1)).fold(ZERO, |n, i| n + (l[i] - o).cross(l[i + 1] - o));
    (n.len() > 1e-12).then(|| Surface::Plane(Frame::new(o, n, None)))
}
