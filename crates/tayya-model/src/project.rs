use crate::component::{attach, base_id, ComponentDef, Instance, Placement, PointRef, Stand};
use crate::drawing::*;
use crate::expr::Values;
use crate::material::Material;
use crate::object::*;
use crate::params::{ParamTable, RowResult, BOARD, MAIN};
use crate::style::{system_styles, Style, StyleId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use tayya_geom::{BBox, Curve, P2};

pub type DrawingId = u32;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum DrawingKind {
    OneUp(OneUp),
    Model3D(Model3D),
    Layout(Layout),
    Dieboard(Dieboard),
    Stripping(StrippingDie),
    Varnish(VarnishPlate),
    Counterplate(Counterplate),
    Cam(Cam),
    Print(Print),
}

impl DrawingKind {
    pub fn source(&self) -> Option<DrawingId> {
        match self {
            DrawingKind::OneUp(_) => None,
            DrawingKind::Model3D(d) => Some(d.source),
            DrawingKind::Layout(d) => Some(d.source),
            DrawingKind::Dieboard(d) => Some(d.source),
            DrawingKind::Stripping(d) => Some(d.source),
            DrawingKind::Varnish(d) => Some(d.source),
            DrawingKind::Counterplate(d) => Some(d.source),
            DrawingKind::Cam(d) => Some(d.source),
            DrawingKind::Print(d) => Some(d.source),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Drawing {
    pub id: DrawingId,
    pub name: String,
    pub kind: DrawingKind,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Info {
    pub title: String,
    pub description: String,
    pub keywords: String,
    pub author: String,
    pub customer: String,
    pub company: String,
}

/// Everything in one project file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub format: u32,
    pub name: String,
    pub info: Info,
    pub params: ParamTable,
    pub styles: Vec<Style>,
    pub hidden_layers: Vec<Layer>,
    pub locked_layers: Vec<Layer>,
    /// Text of every component in use, so the file opens anywhere.
    pub components: BTreeMap<String, String>,
    pub drawings: Vec<Drawing>,
    pub cost: Vec<CostRow>,
    pub next_drawing: DrawingId,
    /// The press or die cutter that the sheets have to run on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<crate::Machine>,
}

/// A one-up after all its formulas are worked out.
#[derive(Clone, Debug, Default)]
pub struct Evaluated {
    pub objects: Vec<Object>,
    /// Dimensions that belong to components.
    pub component_dims: Vec<Object>,
    /// Named control points, for attaching more components.
    pub points: Vec<(u32, String, P2)>,
    /// What the components call their panels, each with a point on the panel.
    pub panels: Vec<(String, P2)>,
    /// The component of every entry in `panels`.
    pub panel_of: Vec<u32>,
    /// How the finished box stands, when a component says so.
    pub stands: Vec<Stand>,
    /// Gaps between the anchors of each component.
    pub gaps: HashMap<u32, Vec<f64>>,
    pub values: Values,
    pub rows: Vec<RowResult>,
    pub problems: Vec<String>,
}

impl Evaluated {
    pub fn bbox(&self) -> BBox {
        self.objects.iter().filter(|o| o.layer == Layer::Structural).fold(BBox::EMPTY, |b, o| b.union(o.bbox()))
    }
    pub fn full_bbox(&self) -> BBox {
        self.objects.iter().fold(BBox::EMPTY, |b, o| b.union(o.bbox()))
    }
    pub fn find(&self, id: ObjId) -> Option<&Object> {
        self.objects.iter().chain(&self.component_dims).find(|o| o.id == id)
    }
}

pub const FORMAT: u32 = 1;

impl Default for Project {
    fn default() -> Self {
        Project {
            format: FORMAT,
            name: "Project 1".into(),
            info: Info::default(),
            params: ParamTable::default(),
            styles: system_styles(),
            hidden_layers: vec![],
            locked_layers: vec![],
            components: BTreeMap::new(),
            drawings: vec![],
            cost: vec![],
            next_drawing: 1,
            machine: None,
        }
    }
}

impl Project {
    pub fn add_drawing(&mut self, name: &str, kind: DrawingKind) -> DrawingId {
        let id = self.next_drawing;
        self.next_drawing += 1;
        self.drawings.push(Drawing { id, name: self.free_name(name), kind });
        id
    }
    /// The name itself, or with _1, _2... when it is already used.
    pub fn free_name(&self, name: &str) -> String {
        let taken = |n: &str| self.drawings.iter().any(|d| d.name == n);
        if !taken(name) {
            return name.into();
        }
        (1..).map(|i| format!("{name}_{i}")).find(|n| !taken(n)).unwrap_or_default()
    }
    pub fn drawing(&self, id: DrawingId) -> Option<&Drawing> {
        self.drawings.iter().find(|d| d.id == id)
    }
    pub fn drawing_mut(&mut self, id: DrawingId) -> Option<&mut Drawing> {
        self.drawings.iter_mut().find(|d| d.id == id)
    }
    pub fn one_up(&self, id: DrawingId) -> Option<&OneUp> {
        match &self.drawing(id)?.kind {
            DrawingKind::OneUp(o) => Some(o),
            _ => None,
        }
    }
    pub fn one_up_mut(&mut self, id: DrawingId) -> Option<&mut OneUp> {
        match &mut self.drawing_mut(id)?.kind {
            DrawingKind::OneUp(o) => Some(o),
            _ => None,
        }
    }
    /// The one-up that a drawing finally comes from.
    pub fn root_one_up(&self, id: DrawingId) -> Option<DrawingId> {
        let mut id = id;
        for _ in 0..self.drawings.len() + 1 {
            match self.drawing(id)?.kind.source() {
                None => return Some(id),
                Some(s) => id = s,
            }
        }
        None
    }
    /// All boxes and parts, the main one first.
    pub fn parts(&self) -> impl Iterator<Item = (DrawingId, &Drawing, &OneUp)> {
        let one = |d| match d {
            &Drawing { id, kind: DrawingKind::OneUp(ref o), .. } => Some((id, d, o)),
            _ => None,
        };
        self.drawings.iter().filter_map(one)
    }
    /// The 3D drawing of a box, if it has one.
    pub fn model_of(&self, one: DrawingId) -> Option<DrawingId> {
        self.drawings.iter().find(|d| matches!(&d.kind, DrawingKind::Model3D(m) if m.source == one)).map(|d| d.id)
    }
    /// The same, and a new one when there is none yet.
    pub fn make_model(&mut self, one: DrawingId) -> DrawingId {
        self.model_of(one).unwrap_or_else(|| {
            let name = format!("{}_3D", self.drawing(one).map_or("Box", |d| d.name.as_str()));
            self.add_drawing(&name, DrawingKind::Model3D(Model3D::new(one)))
        })
    }

    /// The parameters that a drawing works with: those of the project, or of its own part.
    pub fn table(&self, id: DrawingId) -> &ParamTable {
        self.root_one_up(id).and_then(|r| self.one_up(r)?.own.as_ref()).unwrap_or(&self.params)
    }
    pub fn table_mut(&mut self, id: DrawingId) -> &mut ParamTable {
        let own = self.root_one_up(id).filter(|r| self.one_up(*r).is_some_and(|o| o.own.is_some()));
        // Looked up twice, because the borrow of the first look can't end early.
        match own.and_then(|r| self.drawings.iter().position(|d| d.id == r)) {
            Some(i) => match &mut self.drawings[i].kind {
                DrawingKind::OneUp(OneUp { own: Some(t), .. }) => t,
                _ => &mut self.params,
            },
            None => &mut self.params,
        }
    }
    /// What the formulas of a flat box can use from outside: the numbers of its board, and the
    /// values of the main box when it is another part.
    pub fn outside(&self, id: DrawingId) -> Values {
        let mut out = Values::default();
        let Some(one) = self.one_up(id) else { return out };
        out.vars.extend(one.material.extra.iter().map(|(n, v)| (format!("{BOARD}{n}"), *v)));
        if one.own.is_some() {
            let main = self.parts().find(|p| p.2.own.is_none()).map(|p| (p.0, p.2.material.thickness));
            let values = main.map(|(m, t)| self.params.evaluate_with(t, &self.outside(m)).0).unwrap_or_default();
            out.vars.extend(values.vars.into_iter().filter(|v| !v.0.starts_with(BOARD)).map(|(n, v)| (format!("{MAIN}{n}"), v)));
        }
        out
    }

    /// Takes a box out of another project in as one more part, with sizes of its own. Gives its flat
    /// drawing and its 3D drawing.
    pub fn take_in(&mut self, other: Project, id: DrawingId, name: &str) -> Option<(DrawingId, DrawingId)> {
        let mut one = other.one_up(id)?.clone();
        one.own = Some(other.table(id).clone());
        let folded = other.drawings.iter().find_map(|d| match &d.kind {
            DrawingKind::Model3D(m) if m.source == id => Some(m.clone()),
            _ => None,
        });
        for (k, v) in other.components {
            self.components.entry(k).or_insert(v);
        }
        for s in other.styles {
            if !self.styles.iter().any(|x| x.id == s.id) {
                self.styles.push(s);
            }
        }
        let flat = self.add_drawing(name, DrawingKind::OneUp(one));
        let mut m = folded.unwrap_or_else(|| Model3D::new(flat));
        // What stood in it belongs to the other project.
        (m.source, m.goods) = (flat, vec![]);
        let name = format!("{}_3D", self.drawing(flat)?.name);
        Some((flat, self.add_drawing(&name, DrawingKind::Model3D(m))))
    }

    /// Deletes a drawing and everything made from it.
    pub fn delete_drawing(&mut self, id: DrawingId) {
        let mut gone = vec![id];
        let mut i = 0;
        while i < gone.len() {
            let more: Vec<_> = self.drawings.iter().filter(|d| d.kind.source() == Some(gone[i]) && !gone.contains(&d.id)).map(|d| d.id).collect();
            gone.extend(more);
            i += 1;
        }
        self.drawings.retain(|d| !gone.contains(&d.id));
        for d in &mut self.drawings {
            if let DrawingKind::Model3D(m) = &mut d.kind {
                m.goods.retain(|g| !matches!(g.shape, crate::goods::Shape::Part(x) if gone.contains(&x)));
            }
        }
    }

    pub fn style(&self, id: StyleId) -> &Style {
        static FALLBACK: std::sync::OnceLock<Style> = std::sync::OnceLock::new();
        self.styles.iter().find(|s| s.id == id).unwrap_or_else(|| FALLBACK.get_or_init(|| system_styles().remove(0)))
    }
    pub fn new_style_id(&self) -> StyleId {
        self.styles.iter().map(|s| s.id).max().unwrap_or(0).max(99) + 1
    }
    pub fn is_shown(&self, o: &Object) -> bool {
        !o.hidden && !self.hidden_layers.contains(&o.layer) && self.style(o.style).visible
    }

    /// Adds a component and its parameters to a one-up. Parameters whose name exists already
    /// use the project's own one; that is how a new top follows the box it is put on.
    pub fn add_component(&mut self, drawing: DrawingId, def: &ComponentDef, binds: Vec<(String, String)>, place: Placement) -> Option<u32> {
        // What depends on a value that only this part has stays with the part.
        let mut own: Vec<String> = binds.iter().map(|b| b.0.clone()).collect();
        for p in &def.params {
            let mut names = Vec::new();
            if let Ok(e) = crate::expr::Expr::parse(&p.expr) {
                e.vars(&mut names);
            }
            if own.contains(&p.name) || def.uses_gaps(&p.expr) || names.iter().any(|n| own.contains(n)) {
                own.push(p.name.clone());
                continue;
            }
            self.table_mut(drawing).add(p.clone());
        }
        self.components.insert(def.id.clone(), def.source.clone());
        let one = self.one_up_mut(drawing)?;
        one.next += 1;
        let id = one.next as u32;
        one.instances.push(Instance { id, component: def.id.clone(), binds, place });
        Some(id)
    }

    /// Works out a one-up: parameters, then components in order, then hand-drawn objects.
    pub fn evaluate(&self, id: DrawingId, defs: &mut DefCache) -> Evaluated {
        let mut ev = Evaluated::default();
        let Some(one) = self.one_up(id) else { return ev };
        let (values, rows) = self.table(id).evaluate_with(one.material.thickness, &self.outside(id));
        for (p, r) in self.table(id).rows.iter().zip(&rows) {
            if let Err(e) = r {
                ev.problems.push(format!("{}: {e}", p.name));
            }
        }
        for inst in &one.instances {
            let def = match defs.get(&inst.component, &self.components) {
                Ok(d) => d,
                Err(e) => {
                    ev.problems.push(e);
                    continue;
                }
            };
            let (xf, gaps) = match &inst.place {
                Placement::Free { at, angle_deg, mirror } => {
                    let a = P2::polar(1.0, angle_deg.to_radians());
                    (attach(&[*at, *at + a], *mirror).0, def.default_gaps(&values))
                }
                Placement::Attached { to, mirror } => {
                    let pts: Vec<P2> = to
                        .iter()
                        .filter_map(|r| match r {
                            PointRef::Fixed(p) => Some(*p),
                            PointRef::Of { instance, point } => ev.points.iter().find(|(i, n, _)| i == instance && n == point).map(|p| p.2),
                        })
                        .collect();
                    if pts.len() < 2 {
                        ev.problems.push(format!("{} has lost the place it was attached to", def.title));
                        continue;
                    }
                    attach(&pts, *mirror)
                }
            };
            let built = def.build(inst.id, &values, &inst.binds, &gaps, &mut ev.problems);
            ev.gaps.insert(inst.id, gaps);
            for (n, p) in built.points {
                ev.points.push((inst.id, n, xf.apply(p)));
            }
            ev.stands.extend(built.stand.map(|s| Stand { at: xf.apply(s.at), up: xf.apply(s.at + s.up) - xf.apply(s.at), ..s }));
            ev.panel_of.extend(built.panels.iter().map(|_| inst.id));
            ev.panels.extend(built.panels.into_iter().map(|(n, p)| (n, xf.apply(p))));
            ev.component_dims.extend(built.dims.iter().flat_map(|o| o.transformed(&xf)));
            for o in built.objects.iter().flat_map(|o| o.transformed(&xf)) {
                let Some(c) = o.as_curve().copied() else { continue };
                clear_under(&mut ev.objects, &c);
                if o.style != crate::style::ERASE {
                    ev.objects.push(o);
                }
            }
        }
        ev.objects.retain(|o| !one.removed.contains(&base_id(o.id)));
        for o in &mut ev.objects {
            if let Some(s) = one.restyled.get(&base_id(o.id)) {
                o.style = *s;
            }
        }
        let mut free = one.free.clone();
        if !one.relations.is_empty() {
            ev.problems.extend(crate::relations::solve(&mut free, &one.relations, &values));
        }
        ev.objects.extend(free);
        for o in &mut ev.objects {
            if let Some(f) = one.refolded.get(&base_id(o.id)) {
                o.fold = Some(*f);
            } else if o.fold.is_none() && self.style(o.style).process.is_fold() {
                o.fold = Some(FoldInfo::default());
            }
        }
        follow_anchors(&mut ev.objects);
        ev.values = values;
        ev.rows = rows;
        ev
    }

    pub fn to_file(&self) -> Result<Vec<u8>, String> {
        serde_json::to_vec(self).map_err(|e| e.to_string())
    }
    pub fn from_file(data: &[u8]) -> Result<Project, String> {
        let mut p: Project = serde_json::from_slice(data).map_err(|e| format!("This isn't a readable project file ({e})"))?;
        if p.format > FORMAT {
            return Err("This project was saved by a newer version of the program".into());
        }
        // Styles that came after the project was saved.
        for s in system_styles() {
            if !p.styles.iter().any(|x| x.id == s.id) {
                p.styles.push(s);
            }
        }
        Ok(p)
    }
}

/// Dimensions follow the objects they hold on to.
fn follow_anchors(objects: &mut [Object]) {
    if !objects.iter().any(|o| matches!(o.geom, Geom::Dim(_))) {
        return;
    }
    let curves: HashMap<ObjId, Curve> = objects.iter().filter_map(|o| Some((o.id, *o.as_curve()?))).collect();
    let fix = |a: &mut Anchor| {
        if let Some((id, t)) = a.on {
            if let Some(c) = curves.get(&id) {
                a.p = c.at(t);
            }
        }
    };
    for o in objects.iter_mut() {
        let Geom::Dim(d) = &mut o.geom else { continue };
        let before = dim_origin(&d.kind);
        match &mut d.kind {
            DimKind::Linear { a, b, .. } | DimKind::Aligned { a, b } | DimKind::Angle { a, b, .. } => {
                fix(a);
                fix(b);
            }
            DimKind::Radius { on, curve } | DimKind::Diameter { on, curve } => {
                if let Some(c) = curves.get(on) {
                    *curve = *c;
                }
            }
        }
        d.place = d.place + (dim_origin(&d.kind) - before);
    }
}

fn dim_origin(k: &DimKind) -> P2 {
    match k {
        DimKind::Linear { a, b, .. } | DimKind::Aligned { a, b } => a.p.lerp(b.p, 0.5),
        DimKind::Radius { curve, .. } | DimKind::Diameter { curve, .. } => curve.mid(),
        DimKind::Angle { center, .. } => *center,
    }
}

/// Takes away the parts of older straight lines that a new line lies on top of. So a flap put
/// on the edge of a panel turns that stretch of the edge into its crease.
fn clear_under(objects: &mut Vec<Object>, new: &Curve) {
    let Curve::Line { a, b } = *new else { return };
    let len = a.dist(b);
    if len < 1e-6 {
        return;
    }
    let u = (b - a) / len;
    let area = new.bbox().grow(0.02);
    let mut i = 0;
    while i < objects.len() {
        let Some(&Curve::Line { a: p, b: q }) = objects[i].as_curve() else {
            i += 1;
            continue;
        };
        let off = |r: P2| (r - a).cross(u).abs();
        if !area.touches(&Curve::line(p, q).bbox()) || off(p) > 0.01 || off(q) > 0.01 {
            i += 1;
            continue;
        }
        let (s, e) = ((p - a).dot(u), (q - a).dot(u));
        let (lo, hi) = (s.min(e), s.max(e));
        if hi < 0.01 || lo > len - 0.01 {
            i += 1;
            continue;
        }
        let old = objects.remove(i);
        let at = |v: f64| p.lerp(q, (v - s) / (e - s));
        let mut piece = 0;
        for (v0, v1) in [(lo, lo.max(0.0)), (hi.min(len), hi)] {
            if v1 - v0 > 0.01 {
                piece += 1;
                let ends = if s < e { (at(v0), at(v1)) } else { (at(v1), at(v0)) };
                let mut o = old.clone();
                o.id = (old.id & !0xff) | (((old.id & 0xff) * 2 + piece) & 0xff);
                o.geom = Geom::Curve(Curve::line(ends.0, ends.1));
                objects.insert(i, o);
                i += 1;
            }
        }
    }
}

/// Components that were already read, so typing in the parameter table stays quick.
#[derive(Clone, Default)]
pub struct DefCache {
    map: HashMap<String, (String, Arc<ComponentDef>)>,
}

impl DefCache {
    pub fn get(&mut self, id: &str, sources: &BTreeMap<String, String>) -> Result<Arc<ComponentDef>, String> {
        let src = sources.get(id).ok_or_else(|| format!("The component {id} is missing from this file"))?;
        if let Some((s, d)) = self.map.get(id) {
            if s == src {
                return Ok(d.clone());
            }
        }
        let d = Arc::new(ComponentDef::parse(src)?);
        self.map.insert(id.into(), (src.clone(), d.clone()));
        Ok(d)
    }
}

/// Undo and redo. Each step keeps a whole copy of the project; pictures are shared, so copies are small.
#[derive(Default)]
pub struct History {
    undo: Vec<(String, Project)>,
    redo: Vec<(String, Project)>,
    pub limit: usize,
}

impl History {
    /// Call with the project as it was before the change.
    pub fn push(&mut self, what: &str, before: Project) {
        self.undo.push((what.into(), before));
        let limit = if self.limit == 0 { 100 } else { self.limit };
        if self.undo.len() > limit {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    pub fn undo(&mut self, now: &mut Project) -> Option<String> {
        let (what, old) = self.undo.pop()?;
        self.redo.push((what.clone(), std::mem::replace(now, old)));
        Some(what)
    }
    pub fn redo(&mut self, now: &mut Project) -> Option<String> {
        let (what, next) = self.redo.pop()?;
        self.undo.push((what.clone(), std::mem::replace(now, next)));
        Some(what)
    }
    pub fn undo_name(&self) -> Option<&str> {
        self.undo.last().map(|s| s.0.as_str())
    }
    pub fn redo_name(&self) -> Option<&str> {
        self.redo.last().map(|s| s.0.as_str())
    }
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

/// Outer contour of a drawing: what the sheet is really cut to.
pub fn outline(project: &Project, objects: &[Object]) -> Vec<tayya_geom::poly::Poly> {
    let curves: Vec<Curve> = objects.iter().filter(|o| project.style(o.style).process.is_structural()).filter_map(|o| o.as_curve().copied()).collect();
    tayya_geom::region::Graph::build(&curves, 0.02).outlines()
}

/// A blank project with one empty drawing.
pub fn blank_project(name: &str, material: Material) -> (Project, DrawingId) {
    let mut p = Project { name: name.into(), ..Default::default() };
    let id = p.add_drawing("Drawing 1", DrawingKind::OneUp(OneUp { material, ..Default::default() }));
    (p, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style;
    use tayya_geom::pt;

    const PANEL: &str = "component panel\ntitle Panel\nparam A 80\nparam H 100\ncut: R 0 0 A H 0\npoint tl 0 H\npoint tr A H";
    const FLAP: &str = "component flap\ntitle Flap\nanchors 50\nparam D 20\ncrease fold=90 step=1: M 0 0 L W 0\ncut: M 0 0 V D H W V 0";

    fn box_with_flap() -> (Project, DrawingId) {
        let (mut p, id) = blank_project("t", Material::default());
        let panel = ComponentDef::parse(PANEL).unwrap();
        let flap = ComponentDef::parse(FLAP).unwrap();
        let a = p.add_component(id, &panel, vec![], Placement::Free { at: pt(0.0, 0.0), angle_deg: 0.0, mirror: false }).unwrap();
        let to = ["tl", "tr"].map(|n| PointRef::Of { instance: a, point: n.into() }).to_vec();
        p.add_component(id, &flap, vec![], Placement::Attached { to, mirror: false }).unwrap();
        (p, id)
    }

    #[test]
    fn a_second_box_keeps_its_own_sizes() {
        let make = |size: &str| {
            let mut p = Project::default();
            p.params.add(crate::Param { name: "L".into(), group: "Main".into(), expr: size.into(), ..Default::default() });
            let id = p.add_drawing("Box", DrawingKind::OneUp(OneUp::default()));
            (p, id)
        };
        let (mut p, first) = make("300");
        let (q, id) = make("50");
        let (flat, m) = p.take_in(q, id, "Tray").unwrap();
        p.table_mut(m).set("L", "main_L/2");
        let mut defs = DefCache::default();
        assert_eq!(p.evaluate(flat, &mut defs).values.vars["L"], 150.0);
        p.table_mut(first).set("L", "200");
        assert_eq!(p.evaluate(flat, &mut defs).values.vars["L"], 100.0);
        // Without the tray, nothing of it stays in the picture of the box.
        let mut shown = Model3D::new(first);
        shown.goods.push(crate::Goods::new("Tray", crate::goods::Shape::Part(m)));
        let shown = p.add_drawing("Box_3D", DrawingKind::Model3D(shown));
        p.delete_drawing(flat);
        assert!(p.drawings.len() == 2 && matches!(&p.drawing(shown).unwrap().kind, DrawingKind::Model3D(m) if m.goods.is_empty()));
    }

    #[test]
    fn a_flap_replaces_the_edge_and_follows_the_panel() {
        let (mut p, id) = box_with_flap();
        let mut c = DefCache::default();
        let ev = p.evaluate(id, &mut c);
        assert!(ev.problems.is_empty(), "{:?}", ev.problems);
        // 4 panel sides minus the top one, a crease and 3 flap sides.
        assert_eq!(ev.objects.len(), 7);
        assert_eq!(ev.bbox().h(), 120.0);
        p.params.set("H", "150");
        p.params.set("D", "A/4");
        assert_eq!(p.evaluate(id, &mut c).bbox().h(), 170.0);
    }

    #[test]
    fn files_open_as_they_were_saved() {
        let (p, _) = box_with_flap();
        let q = Project::from_file(&p.to_file().unwrap()).unwrap();
        assert_eq!(p, q);
        assert!(Project::from_file(b"hello").is_err());
    }

    #[test]
    fn undo_and_redo_go_both_ways() {
        let (mut p, _) = box_with_flap();
        let mut h = History::default();
        h.push("Change H", p.clone());
        p.params.set("H", "150");
        assert_eq!(h.undo(&mut p).as_deref(), Some("Change H"));
        assert_eq!(p.params.get("H").unwrap().expr, "100");
        h.redo(&mut p);
        assert_eq!(p.params.get("H").unwrap().expr, "150");
    }

    #[test]
    fn a_shorter_line_splits_the_one_below() {
        let mut v = vec![Object::curve(style::CUTTING, Curve::line(pt(0.0, 0.0), pt(100.0, 0.0)))];
        clear_under(&mut v, &Curve::line(pt(60.0, 0.0), pt(40.0, 0.0)));
        let sum: f64 = v.iter().map(|o| o.as_curve().unwrap().len()).sum();
        assert_eq!((v.len(), sum), (2, 80.0));
    }

    #[test]
    fn deleting_a_drawing_takes_what_depends_on_it() {
        let (mut p, id) = box_with_flap();
        let m = p.add_drawing("3D", DrawingKind::Model3D(Model3D::new(id)));
        assert_eq!(p.root_one_up(m), Some(id));
        p.delete_drawing(id);
        assert!(p.drawings.is_empty());
    }
}
