//! What the drawing tools do once they have their clicks: adds, changes and joins objects.

use crate::doc::{push_objects, Doc};
use crate::tools::{dim, shape, Needs, Pick, Tool};
use std::collections::BTreeSet;
use tayya_geom::{pt, region::Graph, Curve, Xf, P2};
use tayya_model::{
    component::{attach, base_id, instance_of},
    edit,
    relations::Axis,
    relations::Relation,
    relations::Spot,
    style, DimKind, DrawingKind, Geom, Layer, ObjId, Object, Picture, Placement, PointRef, StyleId,
};

/// A short message under the drawing. `true` means something could not be done.
pub type Say = Option<(String, bool)>;

fn no(text: &str) -> Say {
    Some((text.to_string(), true))
}

/// Object of the right layer for what was drawn.
pub fn object(g: Geom, style_id: StyleId) -> Object {
    let (style, layer) = match &g {
        Geom::Dim(_) => (style::DIMENSIONS, Layer::Dimensions),
        Geom::Text { .. } => (style::ANNOTATION, Layer::Artwork),
        Geom::Code(c) if c.is_braille() => (style::BRAILLE, Layer::Artwork),
        Geom::Picture(_) | Geom::Code(_) => (style::ANNOTATION, Layer::Artwork),
        Geom::Hatch { .. } => (style::GLUE, Layer::Auxiliary),
        _ => (style_id, if style_id == style::AXES { Layer::Auxiliary } else { Layer::Structural }),
    };
    Object { id: 0, style, layer, geom: g, fold: None, hidden: false }
}

impl Doc {
    /// Moves, turns or mirrors the selection. With `copies`, leaves the old ones and adds new ones.
    pub fn transform_selection(&mut self, what: &str, steps: &[Xf], copy: bool) -> Say {
        let list = self.selected();
        let steps = if copy { steps } else { &steps[..steps.len().min(1)] };
        if copy {
            let new: Vec<Object> = steps.iter().flat_map(|m| list.iter().flat_map(|o| o.transformed(m)).collect::<Vec<_>>()).collect();
            let ids = self.add_objects(what, new);
            self.sel = ids.into_iter().collect();
            return None;
        }
        let m = *steps.first()?;
        // Whole components move when they stand free. Their lines alone can't.
        let parts: BTreeSet<u32> = list.iter().filter_map(|o| instance_of(o.id)).collect();
        let fixed: Vec<String> = self.attached_parts(&parts);
        if let Some(name) = fixed.first() {
            return no(&format!("{name} is attached to another part. Change its parameters, or break the component into lines first."));
        }
        let (id, picked) = (self.active, self.sel.clone());
        let new = self.change(what, |p| {
            let one = p.one_up_mut(id)?;
            for i in one.instances.iter_mut().filter(|i| parts.contains(&i.id)) {
                if let Placement::Free { at, angle_deg, mirror } = &mut i.place {
                    *at = m.apply(*at);
                    if m.flips() {
                        let dir = m.apply_vec(P2::polar(1.0, angle_deg.to_radians()));
                        (*mirror, *angle_deg) = (!*mirror, dir.angle().to_degrees());
                    } else {
                        *angle_deg += m.angle().to_degrees();
                    }
                }
            }
            let mut new = BTreeSet::new();
            let old = std::mem::take(&mut one.free);
            let mut extra = vec![];
            for o in old {
                if !picked.contains(&o.id) {
                    one.free.push(o);
                    continue;
                }
                let mut parts = o.transformed(&m).into_iter();
                if let Some(first) = parts.next() {
                    new.insert(first.id);
                    one.free.push(first);
                }
                extra.extend(parts);
            }
            new.extend(push_objects(one, extra));
            Some(new)
        });
        if parts.is_empty() {
            self.sel = new.unwrap_or_default();
        }
        None
    }

    /// Titles of the picked components that hang on another one.
    fn attached_parts(&mut self, parts: &BTreeSet<u32>) -> Vec<String> {
        let Some(one) = self.project.one_up(self.active) else { return vec![] };
        let list: Vec<String> =
            one.instances.iter().filter(|i| parts.contains(&i.id) && matches!(i.place, Placement::Attached { .. })).map(|i| i.component.clone()).collect();
        list.into_iter().map(|c| self.component(&c).map_or(c, |d| d.title.clone())).collect()
    }

    /// Reacts to a click with the running tool.
    pub fn click(&mut self, at: Pick, under: Option<ObjId>) -> Say {
        let tool = self.tool.tool;
        match tool.needs() {
            Needs::Points(n) => {
                self.tool.push(at);
                if self.tool.picks.len() < n {
                    return None;
                }
                self.finish_points()
            }
            Needs::Many => {
                self.tool.push(at);
                None
            }
            Needs::Objects(n) => {
                let Some(id) = under else { return no("Click on an object.") };
                self.tool.push(Pick { p: at.p, on: Some((id, 0.0)), ..at });
                if self.tool.picks.len() < n {
                    return None;
                }
                let say = self.finish_objects();
                self.tool.again();
                say
            }
            Needs::Selection(n) => {
                if self.sel.is_empty() {
                    if let Some(id) = under {
                        self.sel.insert(id);
                        return None;
                    }
                    return no("Select objects first.");
                }
                self.tool.push(at);
                // Typed values make the reference click unnecessary.
                if self.tool.picks.len() < n {
                    return None;
                }
                self.finish_selection()
            }
            Needs::Own => self.click_own(at, under),
        }
    }

    /// Enter finishes tools that take any number of clicks, or that already have their values.
    pub fn enter(&mut self, mouse: Option<P2>) -> Say {
        let tool = self.tool.tool;
        match (tool.needs(), self.tool.picks.len()) {
            (Needs::Many, n) if n >= 2 => {
                let p: Vec<P2> = self.tool.picks.iter().map(|p| p.p).collect();
                let list = shape(&self.tool, &p, None).into_iter().map(|g| object(g, self.style)).collect();
                self.add_objects(crate::shell::tool_name(tool), list);
                self.tool.again();
                None
            }
            (Needs::Selection(0), _) => self.finish_selection(),
            (Needs::Selection(_), 1) if self.tool.any_locked() && matches!(tool, Tool::Rotate | Tool::Scale) => self.finish_selection(),
            (Needs::Points(_) | Needs::Selection(_) | Needs::Own, _) if self.tool.any_locked() => {
                let p = self.tool.hold(mouse.unwrap_or_default(), false);
                self.click(Pick::at(p), None)
            }
            _ => None,
        }
    }

    fn finish_points(&mut self) -> Say {
        let tool = self.tool.tool;
        let picks = self.tool.picks.clone();
        let p: Vec<P2> = picks.iter().map(|p| p.p).collect();
        if tool == Tool::Hatch {
            let say = self.hatch(p[0]);
            self.tool.again();
            return say;
        }
        if tool == Tool::Measure {
            let d = p[1] - p[0];
            let f = tayya_model::expr::show;
            let say = format!("Length {}, dX {}, dY {}, angle {}°", f(d.len(), 3), f(d.x, 3), f(d.y, 3), f(d.angle().to_degrees(), 2));
            self.tool.again();
            return Some((say, false));
        }
        let start = self.direction_at(&picks[0]);
        let mut list: Vec<Object> = shape(&self.tool, &p, start).into_iter().map(|g| object(g, self.style)).collect();
        if tool == Tool::AxisLine {
            for o in &mut list {
                (o.style, o.layer) = (style::AXES, Layer::Auxiliary);
            }
        }
        if tool == Tool::Grain {
            list = grain(p[0], self.tool.num("Length").unwrap_or(30.0), self.material().map_or(0.0, |m| m.grain_deg));
        }
        if list.is_empty() {
            self.tool.again();
            return no("These points don't make a shape.");
        }
        self.add_objects(crate::shell::tool_name(tool), list);
        self.tool.again();
        if tool == Tool::LineConnected {
            self.tool.push(Pick::at(p[1]));
        }
        None
    }

    /// Direction in which a line or arc leaves the clicked end.
    pub fn direction_at(&mut self, p: &Pick) -> Option<P2> {
        let (id, _) = p.on?;
        let ev = self.eval(self.active);
        let c = *ev.find(id)?.as_curve()?;
        if c.is_closed() {
            return None;
        }
        Some(if edit::nearer_end(&c, p.p) { c.tangent(1.0) } else { -c.tangent(0.0) })
    }

    fn hatch(&mut self, at: P2) -> Say {
        let ev = self.eval(self.active);
        let curves: Vec<Curve> = ev.objects.iter().filter_map(|o| o.as_curve().copied()).collect();
        let g = Graph::build(&curves, 0.02);
        let Some(face) = g.faces.iter().find(|f| f.region.contains(at)) else { return no("Click inside a closed area.") };
        let geom = Geom::Hatch {
            outline: face.region.outer.clone(),
            angle_deg: self.tool.num("Angle").unwrap_or(45.0),
            spacing: self.tool.num("Spacing").unwrap_or(3.0).max(0.2),
        };
        self.add_objects("Hatch", vec![object(geom, self.style)]);
        None
    }

    fn curve_of(&mut self, id: ObjId) -> Option<(Object, Curve)> {
        let ev = self.eval(self.active);
        let o = ev.find(id)?.clone();
        let c = *o.as_curve()?;
        Some((o, c))
    }

    fn other_curves(&mut self, ids: &[ObjId]) -> Vec<Curve> {
        let ev = self.eval(self.active);
        ev.objects.iter().filter(|o| !ids.contains(&o.id) && self.project.is_shown(o)).filter_map(|o| o.as_curve().copied()).collect()
    }

    fn finish_objects(&mut self) -> Say {
        let tool = self.tool.tool;
        let picks = self.tool.picks.clone();
        let id = picks[0].on?.0;
        if tool == Tool::ChangeStyle {
            self.restyle(&[id].into(), self.style);
            return None;
        }
        let Some((oa, a)) = self.curve_of(id) else { return no("This works on lines, arcs and splines.") };
        let with = |o: &Object, c: Curve| Object { geom: Geom::Curve(c), ..o.clone() };
        let name = crate::shell::tool_name(tool);
        if let [_, second] = picks.as_slice() {
            let idb = second.on?.0;
            if idb == id {
                return no("Click two different objects.");
            }
            let Some((ob, b)) = self.curve_of(idb) else { return no("This works on lines, arcs and splines.") };
            let (pa, pb) = (picks[0].p, second.p);
            let new = match tool {
                Tool::Fillet => {
                    let r = self.tool.num("Radius").unwrap_or(5.0);
                    if r <= 0.0 {
                        edit::corner(&a, pa, &b, pb).map(|(x, y)| (x, y, None))
                    } else {
                        edit::fillet(&a, pa, &b, pb, r).map(|(x, y, z)| (x, y, Some(z)))
                    }
                }
                Tool::Chamfer => {
                    let (da, db) = (self.tool.num("Distance 1").unwrap_or(5.0), self.tool.num("Distance 2").unwrap_or(5.0));
                    edit::chamfer(&a, pa, &b, pb, da, db).map(|(x, y, z)| (x, y, Some(z)))
                }
                Tool::Corner => edit::corner(&a, pa, &b, pb).map(|(x, y)| (x, y, None)),
                Tool::LineTangent2 => {
                    let Some(l) = edit::tangent_between(&a, pa, &b, pb) else { return no("Click two arcs or circles.") };
                    self.add_objects(name, vec![Object::curve(self.style, l)]);
                    return None;
                }
                _ => None,
            };
            let Some((x, y, z)) = new else { return no("These objects can't be joined this way. Try a smaller size.") };
            let mut list = vec![with(&oa, x), with(&ob, y)];
            list.extend(z.map(|c| with(&oa, c)));
            self.replace_objects(name, &[id, idb], list);
            return None;
        }
        let at = picks[0].p;
        let others = self.other_curves(&[id]);
        let new: Vec<Curve> = match tool {
            Tool::Trim => edit::trim(&a, &others, at),
            Tool::Break => {
                let t = a.nearest(at).0;
                if t < 1e-4 || t > 1.0 - 1e-4 {
                    return no("Click between the ends of the object.");
                }
                vec![a.sub(0.0, t), a.sub(t, 1.0)]
            }
            Tool::Extend => {
                let by = self.tool.num("By length");
                match edit::extend(&a, &others, at, by) {
                    Some(c) => vec![c],
                    None => return no("There is nothing to extend to. Type a length instead."),
                }
            }
            _ => return None,
        };
        self.replace_objects(name, &[id], new.into_iter().map(|c| with(&oa, c)).collect());
        None
    }

    /// The moves that the running transformation would make, for the preview and the result.
    pub fn moves(&self, picks: &[P2]) -> Vec<Xf> {
        let t = &self.tool;
        let copies = if t.is_on("Copy") { t.num("Copies").unwrap_or(1.0).clamp(1.0, 500.0) as usize } else { 1 };
        match (t.tool, picks) {
            (Tool::Translate, [a, b]) => (1..=copies).map(|i| Xf::translate((*b - *a) * i as f64)).collect(),
            (Tool::Rotate, [c, rest @ ..]) => {
                let a = match rest {
                    [r, q] => (*q - *c).angle() - (*r - *c).angle(),
                    _ => t.field("Rotation").filter(|f| f.locked).and_then(|f| f.value).unwrap_or(0.0).to_radians(),
                };
                let a = t.field("Rotation").filter(|f| f.locked).and_then(|f| f.value).map_or(a, f64::to_radians);
                (1..=copies).map(|i| Xf::about(*c, Xf::rotate(a * i as f64))).collect()
            }
            (Tool::Scale, [c, rest @ ..]) => {
                let typed = t.field("Factor").filter(|f| f.locked).and_then(|f| f.value);
                let k = typed.unwrap_or(match rest {
                    [r, q] => q.dist(*c) / r.dist(*c).max(1e-9),
                    _ => 1.0,
                });
                vec![Xf::about(*c, Xf::scale(k, k))]
            }
            (Tool::Mirror, [a, b]) if a.dist(*b) > 1e-6 => vec![Xf::mirror(*a, *b)],
            (Tool::ArrayLinear, _) => {
                let n = |k, d: f64| t.num(k).unwrap_or(d);
                let (cols, rows) = (n("Columns", 3.0).clamp(1.0, 200.0) as usize, n("Rows", 2.0).clamp(1.0, 200.0) as usize);
                let (dx, dy) = (n("dX", 50.0), n("dY", 50.0));
                (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))).skip(1).map(|(r, c)| Xf::translate(pt(c as f64 * dx, r as f64 * dy))).collect()
            }
            (Tool::ArrayPolar, [c]) => {
                let n = t.num("Number").unwrap_or(6.0).clamp(2.0, 500.0) as usize;
                let total = t.num("Total angle").unwrap_or(360.0);
                let step = (if total.abs() >= 359.99 { total / n as f64 } else { total / (n - 1) as f64 }).to_radians();
                let turn = t.is_on("Turn copies");
                let mid = self.selection_center.unwrap_or(*c);
                (1..n)
                    .map(|i| {
                        let r = Xf::about(*c, Xf::rotate(step * i as f64));
                        if turn {
                            r
                        } else {
                            Xf::translate(r.apply(mid) - mid)
                        }
                    })
                    .collect()
            }
            _ => vec![],
        }
    }

    pub fn finish_selection(&mut self) -> Say {
        let tool = self.tool.tool;
        if self.sel.is_empty() {
            return no("Select objects first.");
        }
        self.note_selection_center();
        let picks: Vec<P2> = self.tool.picks.iter().map(|p| p.p).collect();
        let moves = self.moves(&picks);
        let copy = self.tool.is_on("Copy") || matches!(tool, Tool::ArrayLinear | Tool::ArrayPolar);
        let keep = self.sel.clone();
        let say = if moves.is_empty() { None } else { self.transform_selection(crate::shell::tool_name(tool), &moves, copy) };
        if copy {
            self.sel = keep;
        }
        self.tool.start(if say.is_some() { tool } else { Tool::Select });
        say
    }

    pub fn note_selection_center(&mut self) {
        let b = self.selected().iter().fold(tayya_geom::BBox::EMPTY, |b, o| b.union(o.bbox()));
        self.selection_center = (!b.is_empty()).then(|| b.center());
    }

    fn click_own(&mut self, at: Pick, under: Option<ObjId>) -> Say {
        match self.tool.tool {
            Tool::Component => self.place_component(at),
            Tool::LineTangent => {
                if self.tool.picks.is_empty() {
                    self.tool.push(at);
                    return None;
                }
                let c = under.and_then(|id| self.curve_of(id)).map(|c| c.1);
                let Some(l) = c.and_then(|c| edit::tangent_line(self.tool.picks[0].p, &c, at.p)) else {
                    return no("Click an arc or circle, from outside of it.");
                };
                self.add_objects("Tangent line", vec![Object::curve(self.style, l)]);
                self.tool.again();
                None
            }
            Tool::Parallel => {
                if self.tool.picks.is_empty() {
                    let Some(id) = under.filter(|id| self.curve_of(*id).is_some()) else { return no("Click a line, arc or spline.") };
                    self.tool.push(Pick { on: Some((id, 0.0)), ..at });
                    return None;
                }
                let list = self.parallel(at.p);
                if list.is_empty() {
                    return no("There is no parallel at this distance.");
                }
                self.add_objects("Parallel line", list);
                self.tool.again();
                None
            }
            Tool::DimRadius | Tool::DimDiameter => {
                if self.tool.picks.is_empty() {
                    let arc = under.and_then(|id| self.curve_of(id)).filter(|c| matches!(c.1, Curve::Arc { .. }));
                    let Some((o, _)) = arc else { return no("Click an arc or circle.") };
                    self.tool.push(Pick { on: Some((o.id, 0.0)), ..at });
                    return None;
                }
                let list = self.object_dim(at.p);
                self.add_objects("Dimension", list);
                self.tool.again();
                None
            }
            Tool::DimAngle => {
                if self.tool.picks.len() < 2 {
                    let line = under.and_then(|id| self.curve_of(id)).filter(|c| matches!(c.1, Curve::Line { .. }));
                    let Some((o, _)) = line else { return no("Click a straight line.") };
                    self.tool.push(Pick { on: Some((o.id, 0.0)), ..at });
                    return None;
                }
                let list = self.object_dim(at.p);
                if list.is_empty() {
                    self.tool.again();
                    return no("These lines are parallel.");
                }
                self.add_objects("Dimension", list);
                self.tool.again();
                None
            }
            Tool::Bridge => self.bridge(at.p),
            Tool::Nick => self.nick(at.p),
            _ => None,
        }
    }

    /// Parallels of the picked object that go through the mouse, or at the typed distance.
    pub fn parallel(&mut self, mouse: P2) -> Vec<Object> {
        let Some((id, _)) = self.tool.picks.first().and_then(|p| p.on) else { return vec![] };
        let Some((o, c)) = self.curve_of(id) else { return vec![] };
        let (t, away) = c.nearest(mouse);
        let side = if c.tangent(t).cross(mouse - c.at(t)) >= 0.0 { 1.0 } else { -1.0 };
        let d = self.tool.field("Distance").filter(|f| f.locked).and_then(|f| f.value).unwrap_or(away);
        self.tool.set_live("Distance", away);
        let curves = if self.tool.is_on("Whole contour") {
            let ev = self.eval(self.active);
            let same: Vec<(ObjId, Curve)> = ev.objects.iter().filter(|x| x.style == o.style).filter_map(|x| Some((x.id, *x.as_curve()?))).collect();
            let list: Vec<Curve> = same.iter().map(|s| s.1).collect();
            let start = same.iter().position(|s| s.0 == id).unwrap_or(0);
            let order = edit::chain(&list, start);
            // The chain may run the other way round than the clicked piece.
            let chain: Vec<Curve> = joined(&order.iter().map(|i| list[*i]).collect::<Vec<_>>());
            let k = order.iter().position(|i| *i == start).unwrap_or(0);
            let flip = if chain.get(k).is_some_and(|x| x.start().near(c.start(), 1e-6)) { 1.0 } else { -1.0 };
            edit::offset_chain(&chain, d * side * flip)
        } else {
            c.offset(d * side).into_iter().collect()
        };
        curves.into_iter().map(|c| Object { geom: Geom::Curve(c), fold: None, ..o.clone() }).collect()
    }

    /// Radius, diameter and angle dimensions, which belong to objects and not to points.
    pub fn object_dim(&mut self, place: P2) -> Vec<Object> {
        let ids: Vec<ObjId> = self.tool.picks.iter().filter_map(|p| p.on).map(|o| o.0).collect();
        let curves: Vec<Curve> = ids.iter().filter_map(|id| self.curve_of(*id)).map(|c| c.1).collect();
        let kind = match (self.tool.tool, ids.as_slice(), curves.as_slice()) {
            (Tool::DimRadius, [on], [curve]) => DimKind::Radius { on: *on, curve: *curve },
            (Tool::DimDiameter, [on], [curve]) => DimKind::Diameter { on: *on, curve: *curve },
            (Tool::DimAngle, [ia, ib], [a, b]) => {
                let Some(&(_, _, center)) = a.intersect_extended(b, true).first() else { return vec![] };
                let far = |c: &Curve, id: ObjId, click: P2| {
                    // The clicked side of the crossing decides which of the angles is meant.
                    let u = (click - center).dot((c.end() - c.start()).unit());
                    let end = (c.end() - center).dot((c.end() - c.start()).unit()) * u >= 0.0 && c.end().dist(center) > 1e-6;
                    let t = if end { 1.0 } else { 0.0 };
                    tayya_model::Anchor { p: c.at(t), on: Some((id, t)) }
                };
                DimKind::Angle { center, a: far(a, *ia, self.tool.picks[0].p), b: far(b, *ib, self.tool.picks[1].p) }
            }
            _ => return vec![],
        };
        dim(kind, place, &self.tool).into_iter().map(|g| object(g, self.style)).collect()
    }

    // ---- Components -----------------------------------------------------------------------

    /// Named control point at a place, if there is one.
    pub fn control_point(&mut self, p: P2, within: f64) -> Option<(PointRef, P2)> {
        let ev = self.eval(self.active);
        let best = ev.points.iter().map(|x| (x.2.dist(p), x)).filter(|x| x.0 <= within).min_by(|a, b| a.0.total_cmp(&b.0))?;
        Some((PointRef::Of { instance: best.1 .0, point: best.1 .1.clone() }, best.1 .2))
    }

    /// A flap belongs outside the board, whichever way its corners were clicked. True when it
    /// would lie on the panel it hangs on, while the other side is free.
    fn lands_inside(&mut self, lines: &[Object], points: &[P2]) -> bool {
        let hangs = lines.iter().any(|o| o.fold.is_some() && o.as_curve().is_some_and(|c| c.start().y.abs() < 1e-6 && c.end().y.abs() < 1e-6));
        let [a, b, ..] = *points else { return false };
        if !hangs || a.dist(b) < 1e-6 {
            return false;
        }
        let (mid, left) = (a.lerp(b, 0.5), (b - a).unit().left() * 1.5);
        let board = self.blank(self.active);
        let on = |p: P2| board.outlines.iter().any(|o| tayya_geom::poly::contains(o, p));
        on(mid + left) && !on(mid - left)
    }

    fn place_component(&mut self, at: Pick) -> Say {
        let needed = self.placing.as_ref()?.def.gaps.len();
        let found = self.control_point(at.p, 0.01);
        let mut pl = self.placing.clone()?;
        let mirror = self.tool.is_on("Mirror");
        let place = if needed == 0 {
            Placement::Free { at: at.p, angle_deg: 0.0, mirror }
        } else {
            pl.to.push(found.unwrap_or((PointRef::Fixed(at.p), at.p)));
            if pl.to.len() <= needed {
                self.placing = Some(pl);
                self.tool.picks.push(at);
                return None;
            }
            if pl.to[0].1.dist(pl.to[needed].1) < 1e-6 {
                pl.to.clear();
                self.placing = Some(pl);
                self.tool.picks.clear();
                return no("The control points are in the same place.");
            }
            let ev = self.eval(self.active);
            let pts: Vec<P2> = pl.to.iter().map(|t| t.1).collect();
            let lines = component_lines(&pl, &ev, &attach(&pts, false).1);
            let mirror = mirror != self.lands_inside(&lines, &pts);
            Placement::Attached { to: pl.to.iter().map(|t| t.0.clone()).collect(), mirror }
        };
        let id = self.active;
        let (def, binds) = (pl.def.clone(), pl.binds.clone());
        self.change(&format!("Add {}", def.title), |p| p.add_component(id, &def, binds, place));
        // Ready for the next one of the same kind.
        pl.to.clear();
        self.placing = Some(pl);
        self.tool.picks.clear();
        None
    }

    /// Lines that the component would add with the clicks so far and the mouse.
    pub fn component_preview(&mut self, mouse: P2) -> Vec<Object> {
        let Some(pl) = self.placing.clone() else { return vec![] };
        let ev = self.eval(self.active);
        let mirror = self.tool.is_on("Mirror");
        let needed = pl.def.gaps.len();
        let gaps0 = pl.def.default_gaps(&ev.values);
        let (xf, gaps) = if needed == 0 {
            (attach(&[mouse, mouse + pt(1.0, 0.0)], mirror).0, gaps0)
        } else {
            let mut pts: Vec<P2> = pl.to.iter().map(|t| t.1).collect();
            if pts.is_empty() {
                (attach(&[mouse, mouse + pt(1.0, 0.0)], mirror).0, gaps0)
            } else {
                if pts[pts.len() - 1].dist(mouse) < 1e-6 {
                    return vec![];
                }
                pts.push(mouse);
                let mut gaps = attach(&pts, false).1;
                gaps.extend(gaps0.into_iter().skip(pts.len() - 1));
                let lines = component_lines(&pl, &ev, &gaps);
                let mirror = mirror != self.lands_inside(&lines, &pts);
                let xf = attach(&pts, mirror).0;
                (xf, gaps)
            }
        };
        component_lines(&pl, &ev, &gaps).iter().flat_map(|o| o.transformed(&xf)).collect()
    }

    /// Turns the picked components into free lines.
    pub fn explode(&mut self) -> Say {
        let parts: BTreeSet<u32> = self.sel.iter().filter_map(|o| instance_of(*o)).collect();
        if parts.is_empty() {
            return no("Select a line of a component first.");
        }
        let id = self.active;
        let ev = self.eval(id);
        let one = self.project.one_up(id)?;
        let hangs = |i: &tayya_model::Instance| match &i.place {
            Placement::Attached { to, .. } => to.iter().any(|r| matches!(r, PointRef::Of { instance, .. } if parts.contains(instance))),
            Placement::Free { .. } => false,
        };
        // Parts that hang on these need their places written down as plain numbers.
        let pinned: Vec<(u32, Vec<PointRef>)> = one
            .instances
            .iter()
            .filter(|i| !parts.contains(&i.id) && hangs(i))
            .filter_map(|i| match &i.place {
                Placement::Attached { to, .. } => Some((
                    i.id,
                    to.iter()
                        .map(|r| match r {
                            PointRef::Of { instance, point } if parts.contains(instance) => {
                                ev.points.iter().find(|p| p.0 == *instance && p.1 == *point).map_or(r.clone(), |p| PointRef::Fixed(p.2))
                            }
                            r => r.clone(),
                        })
                        .collect(),
                )),
                Placement::Free { .. } => None,
            })
            .collect();
        let lines: Vec<Object> = ev.objects.iter().filter(|o| instance_of(o.id).is_some_and(|i| parts.contains(&i))).cloned().collect();
        let ids = self.change("Break component into lines", |p| {
            let Some(one) = p.one_up_mut(id) else { return vec![] };
            for (i, to) in pinned {
                if let Some(Placement::Attached { to: old, .. }) = one.instances.iter_mut().find(|x| x.id == i).map(|x| &mut x.place) {
                    *old = to;
                }
            }
            one.instances.retain(|i| !parts.contains(&i.id));
            push_objects(one, lines)
        });
        self.sel = ids.into_iter().collect();
        None
    }

    pub fn delete_component(&mut self, instance: u32) -> Say {
        let id = self.active;
        let one = self.project.one_up(id)?;
        let hung = one.instances.iter().filter(|i| match &i.place {
            Placement::Attached { to, .. } => to.iter().any(|r| matches!(r, PointRef::Of { instance: x, .. } if *x == instance)),
            Placement::Free { .. } => false,
        });
        let n = hung.count();
        if n > 0 {
            return no(&format!("{n} other parts are attached to this one. Delete them first."));
        }
        self.change("Delete component", |p| {
            if let Some(one) = p.one_up_mut(id) {
                one.instances.retain(|i| i.id != instance);
            }
        });
        self.sel.clear();
        None
    }

    // ---- Styles and joining ---------------------------------------------------------------

    pub fn restyle(&mut self, ids: &BTreeSet<ObjId>, to: StyleId) {
        let id = self.active;
        self.change("Change style", |p| {
            let Some(one) = p.one_up_mut(id) else { return };
            for o in one.free.iter_mut().filter(|o| ids.contains(&o.id)) {
                o.style = to;
                o.fold = None;
            }
            for i in ids.iter().filter(|i| **i & tayya_model::object::GENERATED != 0) {
                one.restyled.insert(base_id(*i), to);
            }
        });
    }

    /// Joins touching straight lines in one direction, and arcs of one circle.
    pub fn join(&mut self) -> Say {
        let list: Vec<Object> = self.selected().into_iter().filter(|o| o.as_curve().is_some()).collect();
        if list.len() < 2 {
            return no("Select at least two lines or arcs that touch.");
        }
        let ids: Vec<ObjId> = list.iter().map(|o| o.id).collect();
        let new = tayya_io::clean_up(list.clone(), 0.02);
        if new.len() == list.len() {
            return no("These objects don't continue each other.");
        }
        let ids = self.replace_objects("Join lines", &ids, new);
        self.sel = ids.into_iter().collect();
        None
    }

    pub fn contour(&mut self, d: f64) -> Say {
        let curves: Vec<Curve> = self.selected().iter().filter_map(|o| o.as_curve().copied()).collect();
        if curves.is_empty() {
            return no("Select the objects to draw around first.");
        }
        let list: Vec<Object> = edit::contour_around(&curves, d).into_iter().map(|c| Object::curve(self.style, c)).collect();
        if list.is_empty() {
            return no("The selection doesn't close an area.");
        }
        self.add_objects("Contour", list);
        None
    }

    /// Lines up the selection, by component or by single object.
    pub fn align(&mut self, how: crate::command::Cmd) -> Say {
        use crate::command::Cmd;
        let list = self.selected();
        if list.len() < 2 {
            return no("Select two or more objects to align.");
        }
        if list.iter().any(Object::is_generated) {
            return no("Lines of a component follow their parameters. Break the component into lines first.");
        }
        let all = list.iter().fold(tayya_geom::BBox::EMPTY, |b, o| b.union(o.bbox()));
        let id = self.active;
        self.change("Align", |p| {
            let Some(one) = p.one_up_mut(id) else { return };
            for o in &list {
                let b = o.bbox();
                let d = match how {
                    Cmd::AlignLeft => pt(all.min.x - b.min.x, 0.0),
                    Cmd::AlignRight => pt(all.max.x - b.max.x, 0.0),
                    Cmd::AlignCenterH => pt(all.center().x - b.center().x, 0.0),
                    Cmd::AlignTop => pt(0.0, all.max.y - b.max.y),
                    Cmd::AlignBottom => pt(0.0, all.min.y - b.min.y),
                    _ => pt(0.0, all.center().y - b.center().y),
                };
                if let (Some(old), Some(new)) = (one.free.iter_mut().find(|x| x.id == o.id), o.transformed(&Xf::translate(d)).into_iter().next()) {
                    *old = new;
                }
            }
        });
        None
    }

    /// Overall width and height around the selection, or around the whole box.
    pub fn overall_dims(&mut self) -> Say {
        let ev = self.eval(self.active);
        let list = if self.sel.is_empty() { ev.objects.clone() } else { self.selected() };
        let b = list.iter().filter(|o| o.as_curve().is_some()).fold(tayya_geom::BBox::EMPTY, |b, o| b.union(o.bbox()));
        if b.is_empty() {
            return no("There is nothing to measure.");
        }
        let gap = (b.w().max(b.h()) * 0.05).clamp(6.0, 40.0);
        let a = tayya_model::Anchor::at;
        let w = DimKind::Linear { a: a(b.min), b: a(pt(b.max.x, b.min.y)), dir_deg: 0.0 };
        let h = DimKind::Linear { a: a(pt(b.max.x, b.min.y)), b: a(b.max), dir_deg: 90.0 };
        let mut list = dim(w, pt(b.center().x, b.min.y - gap), &self.tool);
        list.extend(dim(h, pt(b.max.x + gap, b.center().y), &self.tool));
        let style = self.style;
        self.add_objects("Overall dimensions", list.into_iter().map(|g| object(g, style)).collect());
        None
    }

    // ---- Relations ------------------------------------------------------------------------

    pub fn relate(&mut self, how: crate::command::Cmd) -> Say {
        use crate::command::Cmd;
        let list = self.selected();
        if list.is_empty() {
            return no("Select one or two objects first.");
        }
        if list.iter().any(Object::is_generated) {
            return no("Relations are for lines you drew. Components already follow their parameters.");
        }
        let c: Vec<(ObjId, Curve)> = list.iter().filter_map(|o| Some((o.id, *o.as_curve()?))).collect();
        let show = |v: f64| tayya_model::expr::show(v, 3);
        let two = || if let [a, b, ..] = c.as_slice() { Some((*a, *b)) } else { None };
        let lines = |a: &Curve| matches!(a, Curve::Line { .. });
        let new: Vec<Relation> = match how {
            Cmd::RelHorizontal => c.iter().filter(|x| lines(&x.1)).map(|x| Relation::Horizontal(x.0)).collect(),
            Cmd::RelVertical => c.iter().filter(|x| lines(&x.1)).map(|x| Relation::Vertical(x.0)).collect(),
            Cmd::RelFix => c
                .iter()
                .flat_map(|x| {
                    if x.1.is_closed() {
                        vec![Relation::Fixed(Spot::Center(x.0), center(&x.1))]
                    } else {
                        vec![Relation::Fixed(Spot::Start(x.0), x.1.start()), Relation::Fixed(Spot::End(x.0), x.1.end())]
                    }
                })
                .collect(),
            Cmd::RelLength => c
                .iter()
                .map(|x| match x.1 {
                    Curve::Arc { r, .. } => Relation::Radius(x.0, show(r)),
                    _ => Relation::Length(x.0, show(x.1.len())),
                })
                .collect(),
            _ => {
                let Some((a, b)) = two() else { return no("Select two objects.") };
                let r = match how {
                    Cmd::RelCoincident => {
                        let (p, q) = nearest_ends(&a, &b);
                        Relation::Coincident(p.0, q.0)
                    }
                    Cmd::RelDistance => {
                        let (p, q) = nearest_ends(&a, &b);
                        Relation::Distance { a: p.0, b: q.0, axis: Axis::Free, expr: show(p.1.dist(q.1)) }
                    }
                    Cmd::RelParallel => Relation::Parallel(a.0, b.0),
                    Cmd::RelPerpendicular => Relation::Perpendicular(a.0, b.0),
                    Cmd::RelEqual => Relation::Equal(a.0, b.0),
                    Cmd::RelTangent => Relation::Tangent(a.0, b.0),
                    Cmd::RelConcentric => Relation::Concentric(a.0, b.0),
                    _ => {
                        let (u, v) = (a.1.tangent(0.0), b.1.tangent(0.0));
                        Relation::Angle(a.0, b.0, show(u.cross(v).atan2(u.dot(v)).to_degrees()))
                    }
                };
                let both_lines = lines(&a.1) && lines(&b.1);
                let fits = match how {
                    Cmd::RelParallel | Cmd::RelPerpendicular | Cmd::RelAngle => both_lines,
                    Cmd::RelTangent => !both_lines,
                    Cmd::RelConcentric => matches!((a.1, b.1), (Curve::Arc { .. }, Curve::Arc { .. })),
                    _ => true,
                };
                if !fits {
                    return no("This relation doesn't fit these two objects.");
                }
                vec![r]
            }
        };
        if new.is_empty() {
            return no("This relation doesn't fit the selection.");
        }
        let id = self.active;
        // The solved places become the drawn ones, so later relations start from what is on screen.
        self.change(how.label(), |p| {
            if let Some(one) = p.one_up_mut(id) {
                one.relations.extend(new);
            }
        });
        let ev = self.eval(id);
        if let Some(e) = ev.problems.iter().find(|e| e.contains("elation")) {
            let e = e.clone();
            self.undo();
            return no(&e);
        }
        None
    }

    // ---- Dies -----------------------------------------------------------------------------

    fn bridge(&mut self, p: P2) -> Say {
        let id = self.active;
        let d = self.derive(id);
        let near = d.die.as_ref()?.bridges.iter().copied().filter(|b| b.dist(p) < 6.0).min_by(|a, b| a.dist(p).total_cmp(&b.dist(p)));
        self.change(if near.is_some() { "Remove bridge" } else { "Add bridge" }, |pr| {
            let Some(DrawingKind::Dieboard(d)) = pr.drawing_mut(id).map(|d| &mut d.kind) else { return };
            match near {
                Some(b) => {
                    let before = d.extra_bridges.len();
                    d.extra_bridges.retain(|x| x.dist(b) > 7.0);
                    if d.extra_bridges.len() == before {
                        d.no_bridges.push(b);
                    }
                }
                None => {
                    let before = d.no_bridges.len();
                    d.no_bridges.retain(|x| x.dist(p) > 7.0);
                    if d.no_bridges.len() == before {
                        d.extra_bridges.push(p);
                    }
                }
            }
        });
        None
    }

    fn nick(&mut self, p: P2) -> Say {
        let id = self.active;
        let width = self.project.style(style::NICK).cut_len.max(0.3);
        // One that came by itself is remembered as taken away.
        let own = self.derive(id).die.as_ref().and_then(|w| w.nicks.iter().copied().find(|n| n.dist(p) < 3.0));
        self.change("Nick", |pr| {
            let Some(DrawingKind::Dieboard(d)) = pr.drawing_mut(id).map(|d| &mut d.kind) else { return };
            let before = d.nicks.len();
            d.nicks.retain(|n| n.at.dist(p) > 3.0);
            if d.nicks.len() < before {
                return;
            }
            let gone = d.no_nicks.len();
            d.no_nicks.retain(|n| n.dist(p) > 3.0);
            if let Some(n) = own {
                d.no_nicks.push(n);
            } else if d.no_nicks.len() == gone {
                d.nicks.push(tayya_model::Nick { at: p, width });
            }
        });
        None
    }

    /// Puts a picture on the drawing, in its own proportions.
    pub fn picture(&self, pic: &Picture, at: P2) -> Geom {
        let w = self.tool.num("Width").unwrap_or(50.0).max(1.0);
        let h = w * f64::from(pic.px[1]) / f64::from(pic.px[0]).max(1.0);
        Geom::Picture(Picture { place: Xf::scale(w, h).then(Xf::translate(at)), back_side: self.tool.is_on("Back side"), ..pic.clone() })
    }
}

/// The lines of a component at the origin, before it is part of the drawing.
fn component_lines(pl: &crate::doc::Placing, ev: &tayya_model::project::Evaluated, gaps: &[f64]) -> Vec<Object> {
    let mut values = ev.values.clone();
    // Parameters that the project doesn't have yet take the component's own start values.
    for p in &pl.def.params {
        if !values.vars.contains_key(&p.name) && !pl.def.uses_gaps(&p.expr) {
            if let Ok(v) = tayya_model::expr::eval(&p.expr, &values) {
                values.vars.insert(p.name.clone(), v);
            }
        }
    }
    let built = pl.def.build(0, &values, &pl.binds, gaps, &mut vec![]);
    built.objects.into_iter().filter(|o| o.style != style::ERASE).collect()
}

fn center(c: &Curve) -> P2 {
    match c {
        Curve::Arc { c, .. } => *c,
        c => c.mid(),
    }
}

/// The two ends, one of each object, that are closest to each other.
fn nearest_ends(a: &(ObjId, Curve), b: &(ObjId, Curve)) -> ((Spot, P2), (Spot, P2)) {
    let ends = |x: &(ObjId, Curve)| {
        if x.1.is_closed() {
            vec![(Spot::Center(x.0), center(&x.1))]
        } else {
            vec![(Spot::Start(x.0), x.1.start()), (Spot::End(x.0), x.1.end())]
        }
    };
    let (ea, eb) = (ends(a), ends(b));
    let mut best = (ea[0], eb[0]);
    for p in &ea {
        for q in &eb {
            if p.1.dist(q.1) < best.0 .1.dist(best.1 .1) {
                best = (*p, *q);
            }
        }
    }
    best
}

/// Turns the pieces of a chain so that each one starts where the last one ended.
fn joined(list: &[Curve]) -> Vec<Curve> {
    let mut out: Vec<Curve> = list.to_vec();
    if let [a, b, ..] = *list {
        let end = a.end();
        if !end.near(b.start(), 1e-4) && !end.near(b.end(), 1e-4) {
            out[0] = a.reversed();
        }
    }
    for i in 1..out.len() {
        if !out[i].start().near(out[i - 1].end(), 1e-4) {
            out[i] = out[i].reversed();
        }
    }
    out
}

/// Double arrow along the grain or the flutes.
fn grain(at: P2, len: f64, deg: f64) -> Vec<Object> {
    let u = P2::polar(1.0, deg.to_radians());
    let (a, b) = (at - u * (len / 2.0), at + u * (len / 2.0));
    let tip = |p: P2, d: P2| [Curve::line(p, p - d.rotated(0.45) * (len * 0.15)), Curve::line(p, p - d.rotated(-0.45) * (len * 0.15))];
    let mut v = vec![Curve::line(a, b)];
    v.extend(tip(b, u));
    v.extend(tip(a, -u));
    v.into_iter().map(|c| Object { style: style::ANNOTATION, layer: Layer::Annotation, ..Object::curve(style::ANNOTATION, c) }).collect()
}
