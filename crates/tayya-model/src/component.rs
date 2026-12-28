//! Parametric components: the building blocks of resizable boxes.
//!
//! A component is written as a short text, for example a glue flap:
//!
//! ```text
//! component glue_flap
//! title  Glue flap
//! folder Individual Components/Flaps
//! anchors 100
//! param  GL 15 "Glue flap width"
//! param  GLA 15 "Glue flap angle"
//! let    s GL*tan(GLA)
//! crease fold=90 step=1: M 0 0 L W 0
//! cut: M 0 0 L s GL r=1 L W-s GL r=1 L W 0
//! panel  W/2 GL/2 Glue flap
//! ```
//!
//! It is drawn in its own frame: the anchors lie on the X axis (`W`, `W1`, `W2`... are the
//! gaps between them) and the shape grows upwards. Expressions have no spaces inside them.

use crate::expr::{Expr, Scope, Values};
use crate::object::{Anchor, Dim, DimKind, FoldInfo, Geom, Layer, ObjId, Object, GENERATED};
use crate::params::Param;
use crate::style::{self, StyleId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tayya_geom::{arc_from_three_points, pt, Curve, Xf, P2};

#[derive(Clone, Debug)]
pub struct ComponentDef {
    pub id: String,
    pub title: String,
    /// Folder path in the component library.
    pub folder: String,
    pub note: String,
    /// Default gaps between the anchors. One more anchor than gaps.
    pub gaps: Vec<Expr>,
    pub params: Vec<Param>,
    body: Vec<Stmt>,
    /// The text it was read from; this is what gets saved.
    pub source: String,
}

#[derive(Clone, Debug)]
struct Stmt {
    no: usize,
    kind: Kind,
}

#[derive(Clone, Debug)]
enum Kind {
    Let(String, Expr),
    Point(String, Expr, Expr),
    /// Name of the panel that this point lies on.
    Panel(String, Expr, Expr),
    /// How the finished box stands: a point on the panel that stays still, the way up on the
    /// sheet, how many degrees that panel leans back, its level in a stack of parts,
    /// and how high it sits above that level.
    Stand([Expr; 7]),
    Path {
        style: StyleId,
        fold: Option<(Expr, Expr, Expr)>,
        cmds: Vec<Cmd>,
    },
    /// With a value, the dimension shows that instead of the distance: inside sizes, for example.
    Dim {
        v: [Expr; 5],
        label: String,
        value: Option<Expr>,
    },
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    For(String, Expr, Expr, Vec<Stmt>),
}

#[derive(Clone, Debug)]
enum Cmd {
    Move(Expr, Expr, bool),
    /// Missing X or Y keeps the current one.
    Line {
        x: Option<Expr>,
        y: Option<Expr>,
        rel: bool,
        round: Option<Expr>,
    },
    /// Radius is positive for a left turn.
    Arc {
        x: Expr,
        y: Expr,
        rel: bool,
        radius: Expr,
    },
    Via([Expr; 4]),
    Bezier([Expr; 6]),
    Circle([Expr; 3]),
    Rect([Expr; 5]),
    Close,
}

/// Where a component sits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Placement {
    Free {
        at: P2,
        angle_deg: f64,
        mirror: bool,
    },
    /// Each anchor is caught on a control point. `mirror` flips it to the other side of the line.
    Attached {
        to: Vec<PointRef>,
        mirror: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PointRef {
    /// A named control point of another component.
    Of { instance: u32, point: String },
    /// A fixed place, used when nothing parametric was under the mouse.
    Fixed(P2),
}

/// A component used in a drawing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    pub id: u32,
    pub component: String,
    /// Parameters with their own formula. The rest use the project parameter with the same name.
    pub binds: Vec<(String, String)>,
    pub place: Placement,
}

/// What a component gives after it is worked out.
#[derive(Clone, Debug, Default)]
pub struct Built {
    pub objects: Vec<Object>,
    pub dims: Vec<Object>,
    pub points: Vec<(String, P2)>,
    /// Names for the panels, each with a point that lies on its panel.
    pub panels: Vec<(String, P2)>,
    pub stand: Option<Stand>,
}

/// How the finished box stands on the table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    /// A point on the panel that stays still.
    pub at: P2,
    /// The direction on the sheet that points up.
    pub up: P2,
    /// Degrees that the panel leans back. -90 lies on its printed side, 90 on its back.
    pub lean: f64,
    /// Parts with levels are shown one above the other: 0 is on the table. Below 0: on its own.
    pub level: f64,
    /// Height above that level: a shelf in a display.
    pub lift: f64,
}

/// Which instance an object came from.
pub fn instance_of(id: ObjId) -> Option<u32> {
    (id & GENERATED != 0).then_some(((id >> 40) & 0x3f_ffff) as u32)
}

/// The id without the piece number, so a crease that got split still has one name.
pub fn base_id(id: ObjId) -> ObjId {
    if id & GENERATED != 0 {
        id & !0xff
    } else {
        id
    }
}

fn make_id(instance: u32, stmt: usize, part: usize) -> ObjId {
    GENERATED | (u64::from(instance) & 0x3f_ffff) << 40 | ((stmt as u64) & 0xffff) << 24 | ((part as u64) & 0xffff) << 8
}

fn ex(t: &str) -> Result<Expr, String> {
    Expr::parse(t)
}

impl ComponentDef {
    pub fn parse(source: &str) -> Result<ComponentDef, String> {
        let mut def = ComponentDef {
            id: String::new(),
            title: String::new(),
            folder: String::new(),
            note: String::new(),
            gaps: vec![],
            params: vec![],
            body: vec![],
            source: source.to_string(),
        };
        // Open blocks: the statements so far, and what the block will become.
        let mut blocks: Vec<(Vec<Stmt>, Option<Kind>, bool)> = vec![(vec![], None, false)];
        for (n, raw) in source.lines().enumerate() {
            let line = raw.split(" //").next().unwrap_or("").trim();
            if line.is_empty() || line.starts_with("//") {
                continue;
            }
            def.line(line, n, &mut blocks).map_err(|e| format!("{} line {}: {e}", def.id, n + 1))?;
        }
        if blocks.len() != 1 {
            return Err(format!("{}: an if or for is not closed with end", def.id));
        }
        def.body = blocks.pop().map(|b| b.0).unwrap_or_default();
        if def.id.is_empty() {
            return Err("the component has no name".into());
        }
        Ok(def)
    }

    fn line(&mut self, line: &str, no: usize, blocks: &mut Vec<(Vec<Stmt>, Option<Kind>, bool)>) -> Result<(), String> {
        let (word, rest) = line.split_once(char::is_whitespace).map_or((line, ""), |(a, b)| (a, b.trim()));
        let args: Vec<&str> = rest.split_whitespace().collect();
        let mut add = |k: Kind| blocks.last_mut().expect("root block").0.push(Stmt { no, kind: k });
        match word {
            "component" => self.id = rest.into(),
            "title" => self.title = rest.into(),
            "folder" => self.folder = rest.into(),
            "note" => self.note = rest.into(),
            "anchors" => self.gaps = args.iter().map(|a| ex(a)).collect::<Result<_, _>>()?,
            "param" => {
                let mut p = Param { name: args.first().ok_or("param needs a name")?.to_string(), group: "Components".into(), ..Default::default() };
                p.expr = args.get(1).ok_or("param needs a value")?.to_string();
                p.yes_no = matches!(p.expr.as_str(), "Yes" | "No");
                if let Some(q) = rest.find('"') {
                    p.note = rest[q + 1..].trim_end_matches('"').into();
                }
                for a in args.iter().skip(2).take_while(|a| !a.starts_with('"')) {
                    match a.split_once('=') {
                        Some(("min", v)) => p.min = v.into(),
                        Some(("max", v)) => p.max = v.into(),
                        Some(("group", v)) => p.group = v.into(),
                        _ if *a == "hidden" => p.hidden = true,
                        _ => return Err(format!("unknown option {a}")),
                    }
                }
                self.params.push(p);
            }
            "let" => add(Kind::Let(args.first().ok_or("let needs a name")?.to_string(), ex(args.get(1).ok_or("let needs a value")?)?)),
            "point" if args.len() == 3 => add(Kind::Point(args[0].into(), ex(args[1])?, ex(args[2])?)),
            "stand" if matches!(args.len(), 6 | 7) => {
                let mut v: Vec<Expr> = args.iter().map(|a| ex(a)).collect::<Result<_, _>>()?;
                v.resize(7, Expr::Num(0.0));
                add(Kind::Stand(v.try_into().map_err(|_| "stand needs seven numbers")?));
            }
            "panel" if args.len() >= 3 => add(Kind::Panel(args[2..].join(" "), ex(args[0])?, ex(args[1])?)),
            "dim" if args.len() >= 6 => {
                let v: Vec<Expr> = args[..5].iter().map(|a| ex(a)).collect::<Result<_, _>>()?;
                let v: [Expr; 5] = v.try_into().map_err(|_| "dim needs five numbers")?;
                let (label, value) = args[5].split_once('=').map_or((args[5], None), |(l, e)| (l, Some(e)));
                add(Kind::Dim { v, label: label.into(), value: value.map(ex).transpose()? });
            }
            "if" => blocks.push((vec![], Some(Kind::If(ex(rest)?, vec![], vec![])), false)),
            "else" => match blocks.last_mut() {
                Some((stmts, Some(Kind::If(_, yes, _)), in_else)) if !*in_else => {
                    *yes = std::mem::take(stmts);
                    *in_else = true;
                }
                _ => return Err("else without if".into()),
            },
            "for" if args.len() == 3 => blocks.push((vec![], Some(Kind::For(args[0].into(), ex(args[1])?, ex(args[2])?, vec![])), false)),
            "end" => {
                let (stmts, kind, in_else) = if blocks.len() > 1 { blocks.pop().unwrap_or_default() } else { return Err("end without a block".into()) };
                let kind = match kind {
                    Some(Kind::If(c, yes, _)) if in_else => Kind::If(c, yes, stmts),
                    Some(Kind::If(c, _, _)) => Kind::If(c, stmts, vec![]),
                    Some(Kind::For(v, a, b, _)) => Kind::For(v, a, b, stmts),
                    _ => return Err("end without a block".into()),
                };
                blocks.last_mut().expect("root block").0.push(Stmt { no, kind });
            }
            _ => {
                let (head, path) = line.split_once(':').ok_or_else(|| format!("unknown word {word}"))?;
                let mut head = head.split_whitespace();
                let style = match head.next() {
                    Some("cut") => style::CUTTING,
                    Some("crease") => style::CREASING,
                    Some("back") => style::REVERSE_CREASING,
                    Some("perf") => style::PERFORATING,
                    Some("half") => style::HALF_CUTTING,
                    Some("cutcrease") => style::CUT_CREASE,
                    Some("glue") => style::GLUE,
                    Some("mark") => style::ANNOTATION,
                    // Takes away an edge without putting anything in its place.
                    Some("open") => style::ERASE,
                    other => return Err(format!("unknown line style {}", other.unwrap_or(""))),
                };
                let folds = matches!(style, style::CREASING | style::REVERSE_CREASING | style::CUT_CREASE);
                let mut fold = folds.then(|| (Expr::Num(90.0), Expr::Num(1.0), Expr::Num(0.0)));
                for o in head {
                    let (k, v) = o.split_once('=').ok_or_else(|| format!("unknown option {o}"))?;
                    let f = fold.get_or_insert((Expr::Num(0.0), Expr::Num(1.0), Expr::Num(0.0)));
                    match k {
                        "fold" => f.0 = ex(v)?,
                        "step" => f.1 = ex(v)?,
                        "inset" => f.2 = ex(v)?,
                        _ => return Err(format!("unknown option {k}")),
                    }
                }
                let cmds = parse_path(path)?;
                add(Kind::Path { style, fold, cmds });
            }
        }
        Ok(())
    }

    /// Name and formula of every parameter that depends on the place where it is attached.
    pub fn uses_gaps(&self, expr: &str) -> bool {
        let mut names = Vec::new();
        if let Ok(e) = Expr::parse(expr) {
            e.vars(&mut names);
        }
        names.iter().any(|n| n == "W" || (n.starts_with('W') && n.len() > 1 && n[1..].chars().all(|c| c.is_ascii_digit())))
    }

    /// Default gaps between anchors for a component that isn't attached to anything.
    pub fn default_gaps(&self, scope: &Values) -> Vec<f64> {
        self.gaps.iter().map(|g| g.eval(scope).unwrap_or(50.0)).collect()
    }

    /// Works out the shape in its own frame.
    pub fn build(&self, instance: u32, project: &Values, binds: &[(String, String)], gaps: &[f64], problems: &mut Vec<String>) -> Built {
        let mut local = Values { thickness: project.thickness, ..Default::default() };
        for (i, g) in gaps.iter().enumerate() {
            local.vars.insert(format!("W{}", i + 1), *g);
        }
        local.vars.insert("W".into(), gaps.first().copied().unwrap_or(0.0));
        for p in &self.params {
            let v = if let Some((_, e)) = binds.iter().find(|(n, _)| *n == p.name) {
                // The person's own formula sees both project parameters and the gaps.
                crate::expr::eval(e, &Both { a: project, b: &local })
            } else if let (Some(v), false) = (project.vars.get(&p.name), self.uses_gaps(&p.expr)) {
                Ok(*v)
            } else {
                crate::expr::eval(&p.expr, &Both { a: &local, b: project })
            };
            match v {
                Ok(v) => {
                    local.vars.insert(p.name.clone(), v);
                }
                Err(e) => problems.push(format!("{}, {}: {e}", self.title, p.name)),
            }
        }
        // The shape may also read project parameters that the component doesn't list itself.
        for (n, v) in &project.vars {
            local.vars.entry(n.clone()).or_insert(*v);
        }
        let mut out = Built::default();
        if let Err(e) = run(&self.body, instance, &mut local, &mut out, 0) {
            problems.push(format!("{}: {e}", self.title));
        }
        out
    }
}

/// Looks in `a` first and then in `b`.
struct Both<'a> {
    a: &'a Values,
    b: &'a Values,
}

impl Scope for Both<'_> {
    fn var(&self, name: &str) -> Result<f64, String> {
        self.a.var(name).or_else(|_| self.b.var(name))
    }
    fn call(&self, name: &str, args: &[f64]) -> Option<f64> {
        self.a.call(name, args)
    }
}

fn run(body: &[Stmt], inst: u32, s: &mut Values, out: &mut Built, turn: usize) -> Result<(), String> {
    for st in body {
        match &st.kind {
            Kind::Let(n, e) => {
                let v = e.eval(s)?;
                s.vars.insert(n.clone(), v);
            }
            Kind::Point(n, x, y) => {
                let name = if turn > 0 { format!("{n}{turn}") } else { n.clone() };
                out.points.push((name, pt(x.eval(s)?, y.eval(s)?)));
            }
            Kind::Stand(v) => {
                let v: Vec<f64> = v.iter().map(|e| e.eval(s)).collect::<Result<_, _>>()?;
                out.stand = Some(Stand { at: pt(v[0], v[1]), up: pt(v[2], v[3]), lean: v[4], level: v[5], lift: v[6] });
            }
            Kind::Panel(n, x, y) => out.panels.push((n.clone(), pt(x.eval(s)?, y.eval(s)?))),
            Kind::Dim { v, label, value } => {
                let label = match value {
                    Some(e) => format!("{label} = {}", crate::expr::show(e.eval(s)?, 2)),
                    None => label.clone(),
                };
                let v: Vec<f64> = v.iter().map(|e| e.eval(s)).collect::<Result<_, _>>()?;
                let (a, b) = (pt(v[0], v[1]), pt(v[2], v[3]));
                let place = a.lerp(b, 0.5) + (b - a).unit().left() * v[4];
                let dim = Dim { kind: DimKind::Aligned { a: Anchor::at(a), b: Anchor::at(b) }, place, label };
                out.dims.push(Object {
                    id: make_id(inst, st.no, turn),
                    style: style::DIMENSIONS,
                    layer: Layer::Dimensions,
                    geom: Geom::Dim(dim),
                    fold: None,
                    hidden: false,
                });
            }
            Kind::If(c, yes, no) => run(if c.eval(s)? != 0.0 { yes } else { no }, inst, s, out, turn)?,
            Kind::For(v, a, b, inner) => {
                let (a, b) = (a.eval(s)?.round() as i64, b.eval(s)?.round() as i64);
                if b - a > 500 {
                    return Err("too many repeats".into());
                }
                for i in a..=b {
                    s.vars.insert(v.clone(), i as f64);
                    run(inner, inst, s, out, turn * 40 + (i - a) as usize + 1)?;
                }
            }
            Kind::Path { style, fold, cmds } => {
                let fold = match fold {
                    Some((a, step, i)) => Some(FoldInfo { angle: a.eval(s)?, step: step.eval(s)?.round() as i32, inset: i.eval(s)? }),
                    None => None,
                };
                for (k, c) in build_path(cmds, s)?.into_iter().enumerate() {
                    let mut o = Object::curve(*style, c);
                    o.id = make_id(inst, st.no, turn * 32 + k);
                    o.fold = fold;
                    if !matches!(*style, style::GLUE | style::ANNOTATION) {
                        o.layer = Layer::Structural;
                    } else {
                        o.layer = Layer::Annotation;
                    }
                    out.objects.push(o);
                }
            }
        }
    }
    Ok(())
}

fn parse_path(text: &str) -> Result<Vec<Cmd>, String> {
    let t: Vec<&str> = text.split_whitespace().collect();
    let mut i = 0;
    let mut out = Vec::new();
    let take = |i: &mut usize, n: usize| -> Result<Vec<Expr>, String> {
        let part = t.get(*i..*i + n).ok_or("the path ends too early")?;
        *i += n;
        part.iter().map(|a| ex(a).map_err(|e| format!("{a}: {e}"))).collect()
    };
    while i < t.len() {
        let c = t[i];
        i += 1;
        let rel = c.chars().all(|c| c.is_lowercase());
        let mut cmd = match c.to_uppercase().as_str() {
            "M" => {
                let mut v = take(&mut i, 2)?.into_iter();
                Cmd::Move(v.next().ok_or("x")?, v.next().ok_or("y")?, rel)
            }
            "L" => {
                let mut v = take(&mut i, 2)?.into_iter();
                Cmd::Line { x: v.next(), y: v.next(), rel, round: None }
            }
            "H" => Cmd::Line { x: take(&mut i, 1)?.pop(), y: None, rel, round: None },
            "V" => Cmd::Line { x: None, y: take(&mut i, 1)?.pop(), rel, round: None },
            "A" => {
                let mut v = take(&mut i, 3)?.into_iter();
                Cmd::Arc { x: v.next().ok_or("x")?, y: v.next().ok_or("y")?, rel, radius: v.next().ok_or("radius")? }
            }
            "T" => Cmd::Via(take(&mut i, 4)?.try_into().map_err(|_| "T needs four numbers")?),
            "C" => Cmd::Bezier(take(&mut i, 6)?.try_into().map_err(|_| "C needs six numbers")?),
            "O" => Cmd::Circle(take(&mut i, 3)?.try_into().map_err(|_| "O needs three numbers")?),
            "R" => Cmd::Rect(take(&mut i, 5)?.try_into().map_err(|_| "R needs five numbers")?),
            "Z" => Cmd::Close,
            _ => return Err(format!("unknown path step {c}")),
        };
        if let (Cmd::Line { round, .. }, Some(r)) = (&mut cmd, t.get(i).and_then(|a| a.strip_prefix("r="))) {
            *round = Some(ex(r)?);
            i += 1;
        }
        out.push(cmd);
    }
    Ok(out)
}

/// Turns path steps into curves, rounding the corners that ask for it.
fn build_path(cmds: &[Cmd], s: &Values) -> Result<Vec<Curve>, String> {
    let mut out: Vec<Curve> = Vec::new();
    let mut rounds: Vec<(usize, f64)> = Vec::new(); // (curve before the corner, radius)
    let (mut cur, mut first) = (pt(0.0, 0.0), pt(0.0, 0.0));
    let e = |x: &Expr| x.eval(s);
    for c in cmds {
        match c {
            Cmd::Move(x, y, rel) => {
                let p = pt(e(x)?, e(y)?);
                cur = if *rel { cur + p } else { p };
                first = cur;
            }
            Cmd::Line { x, y, rel, round } => {
                let get = |v: &Option<Expr>, now: f64| -> Result<f64, String> {
                    match v {
                        Some(v) if *rel => Ok(now + v.eval(s)?),
                        Some(v) => v.eval(s),
                        None => Ok(now),
                    }
                };
                let p = pt(get(x, cur.x)?, get(y, cur.y)?);
                if !p.near(cur, 1e-7) {
                    out.push(Curve::line(cur, p));
                    if let Some(r) = round {
                        rounds.push((out.len() - 1, e(r)?));
                    }
                }
                cur = p;
            }
            Cmd::Arc { x, y, rel, radius } => {
                let mut p = pt(e(x)?, e(y)?);
                if *rel {
                    p = cur + p;
                }
                let r = e(radius)?;
                let half = cur.dist(p) / 2.0;
                if half > 1e-7 {
                    let rr = r.abs().max(half * 1.000_001);
                    let h = (rr * rr - half * half).max(0.0).sqrt();
                    let n = (p - cur).unit().left();
                    let center = cur.lerp(p, 0.5) + n * if r >= 0.0 { h } else { -h };
                    out.push(Curve::arc_center(center, cur, p, r >= 0.0));
                }
                cur = p;
            }
            Cmd::Via(v) => {
                let (m, p) = (pt(e(&v[0])?, e(&v[1])?), pt(e(&v[2])?, e(&v[3])?));
                out.push(arc_from_three_points(cur, m, p).unwrap_or(Curve::line(cur, p)));
                cur = p;
            }
            Cmd::Bezier(v) => {
                let p = [cur, pt(e(&v[0])?, e(&v[1])?), pt(e(&v[2])?, e(&v[3])?), pt(e(&v[4])?, e(&v[5])?)];
                out.push(Curve::Bezier { p });
                cur = p[3];
            }
            Cmd::Circle(v) => out.push(Curve::circle(pt(e(&v[0])?, e(&v[1])?), e(&v[2])?)),
            Cmd::Rect(v) => {
                let (x, y, w, h) = (e(&v[0])?, e(&v[1])?, e(&v[2])?, e(&v[3])?);
                let r = e(&v[4])?;
                let start = out.len();
                out.extend(tayya_geom::region::rect_curves(x, y, w, h));
                round_corners(&mut out, &[(start, r), (start + 1, r), (start + 2, r)]);
                // The last corner joins the end to the beginning.
                let last = out.len() - 1;
                if let Some((a, arc, b)) = fillet(&out[last], &out[start], r) {
                    out[last] = a;
                    out[start] = b;
                    out.push(arc);
                }
            }
            Cmd::Close => {
                if !cur.near(first, 1e-7) {
                    out.push(Curve::line(cur, first));
                }
                cur = first;
            }
        }
    }
    round_corners(&mut out, &rounds);
    out.retain(|c| !c.is_empty());
    Ok(out)
}

fn round_corners(curves: &mut Vec<Curve>, rounds: &[(usize, f64)]) {
    // From the back, so the earlier positions stay right.
    for &(i, r) in rounds.iter().rev() {
        if i + 1 < curves.len() {
            if let Some((a, arc, b)) = fillet(&curves[i], &curves[i + 1], r) {
                curves[i] = a;
                curves[i + 1] = b;
                curves.insert(i + 1, arc);
            }
        }
    }
}

/// Rounds the corner where `a` ends and `b` starts. The radius shrinks when there is no room.
pub fn fillet(a: &Curve, b: &Curve, r: f64) -> Option<(Curve, Curve, Curve)> {
    let (Curve::Line { a: p, b: q }, Curve::Line { a: q2, b: w }) = (*a, *b) else { return None };
    if !q.near(q2, 1e-6) || r <= 1e-6 {
        return None;
    }
    let (u, v) = ((p - q).unit(), (w - q).unit());
    let half = (u.dot(v).clamp(-1.0, 1.0)).acos() / 2.0;
    if half < 1e-3 || half > std::f64::consts::FRAC_PI_2 - 1e-3 {
        return None;
    }
    let room = p.dist(q).min(w.dist(q)) * 0.999;
    let cut = (r / half.tan()).min(room);
    let r = cut * half.tan();
    let c = q + (u + v).unit() * (r / half.sin());
    let (s, e) = (q + u * cut, q + v * cut);
    let arc = Curve::arc_center(c, s, e, (q - p).cross(w - q) > 0.0);
    Some((Curve::line(p, s), arc, Curve::line(e, w)))
}

/// Finds where an attached component goes: its transform and the gaps between its anchors.
pub fn attach(points: &[P2], mirror: bool) -> (Xf, Vec<f64>) {
    let first = points.first().copied().unwrap_or_default();
    let last = points.last().copied().unwrap_or(first);
    let dir = (last - first).unit();
    let gaps = points.windows(2).map(|w| (w[1] - w[0]).dot(dir)).collect();
    let flip = Xf::scale(1.0, if mirror { -1.0 } else { 1.0 });
    (flip.then(Xf::rotate(dir.angle())).then(Xf::translate(first)), gaps)
}

/// Marker for values computed per instance, used by the parameters dialog.
pub fn component_values(def: &ComponentDef, project: &Values, binds: &[(String, String)], gaps: &[f64]) -> HashMap<String, f64> {
    let mut local = Values { thickness: project.thickness, ..Default::default() };
    for (i, g) in gaps.iter().enumerate() {
        local.vars.insert(format!("W{}", i + 1), *g);
    }
    local.vars.insert("W".into(), gaps.first().copied().unwrap_or(0.0));
    for p in &def.params {
        let bound = binds.iter().find(|(n, _)| *n == p.name);
        let v = match bound {
            Some((_, e)) => crate::expr::eval(e, &Both { a: project, b: &local }),
            None => match project.vars.get(&p.name) {
                Some(v) if !def.uses_gaps(&p.expr) => Ok(*v),
                _ => crate::expr::eval(&p.expr, &Both { a: &local, b: project }),
            },
        };
        if let Ok(v) = v {
            local.vars.insert(p.name.clone(), v);
        }
    }
    local.vars
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLAP: &str =
        "component flap\ntitle Flap\nanchors 100\nparam D 20 \"Depth\"\ncrease fold=90 step=2: M 0 0 L W 0\ncut: M 0 0 V D r=5 H W r=5 V 0\npoint end W D";

    #[test]
    fn a_flap_is_built_and_resized() {
        let def = ComponentDef::parse(FLAP).unwrap();
        let mut err = vec![];
        let b = def.build(1, &Values::default(), &[], &[60.0], &mut err);
        assert!(err.is_empty());
        assert_eq!(b.objects.len(), 6);
        assert_eq!(b.points[0].1, pt(60.0, 20.0));
        let b = def.build(1, &Values::default(), &[("D".into(), "W/2".into())], &[60.0], &mut err);
        assert_eq!(b.points[0].1.y, 30.0);
        assert_eq!(b.objects[0].fold.unwrap().step, 2);
    }

    #[test]
    fn rounding_joins_up_without_gaps() {
        let def = ComponentDef::parse(FLAP).unwrap();
        let b = def.build(1, &Values::default(), &[], &[60.0], &mut vec![]);
        for w in b.objects[1..].windows(2) {
            assert!(w[0].as_curve().unwrap().end().near(w[1].as_curve().unwrap().start(), 1e-6));
        }
    }

    #[test]
    fn mistakes_name_the_line() {
        let e = ComponentDef::parse("component x\ncut: M 0 0 L 5").unwrap_err();
        assert!(e.contains("line 2"), "{e}");
        assert!(ComponentDef::parse("component x\nif 1").is_err());
    }

    #[test]
    fn mirrored_attachment_flips_the_side() {
        let (m, gaps) = attach(&[pt(0.0, 0.0), pt(10.0, 0.0)], true);
        assert_eq!(gaps, vec![10.0]);
        assert!(m.apply(pt(3.0, 4.0)).near(pt(3.0, -4.0), 1e-9));
    }
}
