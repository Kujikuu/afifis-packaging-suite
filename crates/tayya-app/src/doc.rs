//! One open project: its data, what is selected, how it is viewed, and results that were
//! already worked out. Every change goes through `change`, which makes it undoable.

use crate::{page, tools::ToolState};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use tayya_fold::{goods::Part, mesh::Setup, sequence, Artwork, Structure, Surface};
use tayya_geom::{pt, BBox, Xf, P2};
use tayya_model::{
    component::base_id,
    goods::{Goods, Shape},
    project::DefCache,
    ComponentDef, CostRow, Drawing, DrawingId, DrawingKind, Evaluated, Geom, History, Layer, Material, Model3D, ObjId, Object, ParamTable, Phase, PointRef,
    Project, StyleId,
};
use tayya_produce::{Blank, CostInput, DieWork, Plan, PlateWork, Stats, StripWork, Trouble, VarnishWork};

/// Part of a 2D drawing that is on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View2 {
    pub center: P2,
    /// Screen points for one millimetre.
    pub scale: f64,
}

#[derive(Default)]
pub struct Views {
    pub now: HashMap<DrawingId, View2>,
    pub before: Vec<(DrawingId, View2)>,
}

/// Numbers and pictures of a 3D drawing that don't belong in the file.
pub struct Look3 {
    pub time: f64,
    /// 1 plays, -1 plays backwards, 0 stands still.
    pub speed: f64,
    pub looped: bool,
    pub panel: Option<usize>,
    pub step: Option<usize>,
    pub corners: Vec<(u64, P2)>,
    pub texture: Option<eframe::egui::TextureHandle>,
    pub drawn: Option<String>,
}

impl Default for Look3 {
    fn default() -> Self {
        // A box opens closed, so that it is clear at once what it is.
        Look3 { time: f64::MAX, speed: 0.0, looped: false, panel: None, step: None, corners: vec![], texture: None, drawn: None }
    }
}

/// A component on its way into the drawing.
#[derive(Clone)]
pub struct Placing {
    pub def: Arc<ComponentDef>,
    pub binds: Vec<(String, String)>,
    pub to: Vec<(PointRef, P2)>,
}

/// Everything worked out from one drawing.
#[derive(Default)]
pub struct Derived {
    pub objects: Vec<Object>,
    /// For layouts: which blank an object belongs to.
    pub owner: Vec<Option<usize>>,
    pub problems: Vec<String>,
    pub stats: Option<Stats>,
    pub troubles: Vec<Trouble>,
    pub die: Option<DieWork>,
    pub varnish: Option<VarnishWork>,
    pub strip: Option<StripWork>,
    pub plate: Option<PlateWork>,
    pub plan: Option<Plan>,
    pub page: Option<(f64, f64)>,
}

/// The folded model, ready to be posed.
pub struct Folded {
    pub structure: Structure,
    pub setup: Setup,
    pub phases: Vec<Phase>,
    pub artwork: Artwork,
    pub material: Material,
    /// Other boxes that stand in or on this one.
    pub parts: Vec<Part>,
    /// The products, with everything that follows the box worked out.
    pub goods: Vec<Goods>,
}

pub struct Doc {
    pub project: Project,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub history: History,
    pub active: DrawingId,
    pub views: Views,
    pub sel: BTreeSet<ObjId>,
    /// Picked blanks of a layout.
    pub sel_placed: BTreeSet<usize>,
    pub tool: ToolState,
    pub placing: Option<Placing>,
    /// Style that new objects get.
    pub style: StyleId,
    pub rear: bool,
    /// Middle of the selection when a transformation started.
    pub selection_center: Option<P2>,
    pub looks: HashMap<DrawingId, Look3>,
    /// Goes up with every change; results from an older version are thrown away.
    pub version: u64,
    defs: DefCache,
    evaluated: HashMap<DrawingId, (u64, Arc<Evaluated>)>,
    derived: HashMap<DrawingId, (u64, Arc<Derived>)>,
    folded: HashMap<DrawingId, (u64, Arc<Folded>)>,
    pub glued: HashMap<DrawingId, (u64, Arc<Vec<tayya_fold::glue::Glued>>)>,
    /// Boxes that are being folded right now, one in the other.
    folding: Vec<DrawingId>,
    costs: Option<(u64, DrawingId, Arc<CostTable>)>,
    /// The last change, so that typing in one box makes one undo step.
    last_change: Option<(String, std::time::Instant)>,
}

pub struct CostTable {
    pub values: Vec<Result<f64, String>>,
}

impl Doc {
    pub fn new(project: Project, active: DrawingId) -> Doc {
        Doc {
            project,
            path: None,
            dirty: false,
            history: History::default(),
            active,
            views: Views::default(),
            sel: BTreeSet::new(),
            sel_placed: BTreeSet::new(),
            tool: ToolState::default(),
            placing: None,
            style: tayya_model::style::CUTTING,
            rear: false,
            selection_center: None,
            looks: HashMap::new(),
            version: 1,
            defs: DefCache::default(),
            evaluated: HashMap::new(),
            derived: HashMap::new(),
            folded: HashMap::new(),
            glued: HashMap::new(),
            folding: vec![],
            costs: None,
            last_change: None,
        }
    }

    pub fn title(&self) -> String {
        let name = self.path.as_ref().and_then(|p| p.file_stem()).map_or(self.project.name.clone(), |s| s.to_string_lossy().into_owned());
        if self.dirty {
            format!("{name} *")
        } else {
            name
        }
    }

    // ---- Changing -------------------------------------------------------------------------

    /// Changes the project as one undo step.
    pub fn change<R>(&mut self, what: &str, f: impl FnOnce(&mut Project) -> R) -> R {
        self.last_change = None;
        self.history.push(what, self.project.clone());
        self.touch();
        f(&mut self.project)
    }
    /// Like `change`, but changes with the same `key` that follow each other quickly are one step.
    /// Used while dragging and for value boxes.
    pub fn change_running<R>(&mut self, what: &str, key: &str, f: impl FnOnce(&mut Project) -> R) -> R {
        self.change_within(1.0, what, key, f)
    }
    /// The same for a value that a person types letter by letter, which takes longer.
    pub fn change_typed<R>(&mut self, what: &str, key: &str, f: impl FnOnce(&mut Project) -> R) -> R {
        self.change_within(10.0, what, key, f)
    }
    fn change_within<R>(&mut self, seconds: f32, what: &str, key: &str, f: impl FnOnce(&mut Project) -> R) -> R {
        let now = std::time::Instant::now();
        let same = self.last_change.as_ref().is_some_and(|(k, t)| k == key && now.duration_since(*t).as_secs_f32() < seconds);
        if !same {
            self.history.push(what, self.project.clone());
        }
        self.last_change = Some((key.to_string(), now));
        self.touch();
        f(&mut self.project)
    }
    fn touch(&mut self) {
        self.version += 1;
        self.dirty = true;
    }
    pub fn undo(&mut self) -> Option<String> {
        let r = self.history.undo(&mut self.project);
        self.after_history(r)
    }
    pub fn redo(&mut self) -> Option<String> {
        let r = self.history.redo(&mut self.project);
        self.after_history(r)
    }
    fn after_history(&mut self, r: Option<String>) -> Option<String> {
        if r.is_some() {
            self.touch();
            self.last_change = None;
            if self.project.drawing(self.active).is_none() {
                self.active = self.project.drawings.first().map_or(0, |d| d.id);
            }
            self.sel_placed.clear();
            let ev = self.eval(self.active);
            self.sel.retain(|id| ev.find(*id).is_some());
        }
        r
    }

    pub fn go_to(&mut self, id: DrawingId) {
        if self.project.drawing(id).is_some() && self.active != id {
            self.active = id;
            self.sel.clear();
            self.sel_placed.clear();
            self.placing = None;
            self.tool.start(crate::tools::Tool::Select);
        }
    }

    // ---- Reading --------------------------------------------------------------------------

    pub fn drawing(&self) -> Option<&Drawing> {
        self.project.drawing(self.active)
    }
    pub fn kind(&self) -> Option<&DrawingKind> {
        Some(&self.drawing()?.kind)
    }
    pub fn is_one_up(&self) -> bool {
        matches!(self.kind(), Some(DrawingKind::OneUp(_)))
    }
    pub fn is_3d(&self) -> bool {
        matches!(self.kind(), Some(DrawingKind::Model3D(_)))
    }
    /// The flat box that the active drawing comes from.
    pub fn root(&self) -> Option<DrawingId> {
        self.project.root_one_up(self.active)
    }
    pub fn material(&self) -> Option<&Material> {
        Some(&self.project.one_up(self.root()?)?.material)
    }

    pub fn eval(&mut self, id: DrawingId) -> Arc<Evaluated> {
        if let Some((v, e)) = self.evaluated.get(&id) {
            if *v == self.version {
                return e.clone();
            }
        }
        let e = Arc::new(self.project.evaluate(id, &mut self.defs));
        self.evaluated.insert(id, (self.version, e.clone()));
        e
    }
    pub fn component(&mut self, id: &str) -> Option<Arc<ComponentDef>> {
        self.defs.get(id, &self.project.components).ok()
    }

    pub fn blank(&mut self, id: DrawingId) -> Blank {
        let ev = self.eval(id);
        let mut b = tayya_produce::blank(&self.project, id, &ev.objects, &ev.panels);
        // Varnish and prints only mind the glue that touches the printed side.
        let glue = self.find_glue(id, 0.0);
        if !glue.is_empty() {
            b.glued = glue.into_iter().flat_map(|g| std::iter::once(g.on).chain(g.to)).filter(|s| s.front).flat_map(|s| s.shape).collect();
        }
        b
    }

    /// The finished lines of any 2D drawing.
    pub fn derive(&mut self, id: DrawingId) -> Arc<Derived> {
        if let Some((v, d)) = self.derived.get(&id) {
            if *v == self.version {
                return d.clone();
            }
        }
        let d = Arc::new(self.work_out(id, 0));
        self.derived.insert(id, (self.version, d.clone()));
        d
    }

    fn work_out(&mut self, id: DrawingId, depth: usize) -> Derived {
        let mut out = Derived::default();
        let Some(kind) = self.project.drawing(id).map(|d| d.kind.clone()) else { return out };
        if depth > 8 {
            return out;
        }
        match kind {
            DrawingKind::OneUp(one) => {
                let ev = self.eval(id);
                out.objects = ev.objects.clone();
                if one.show_dims {
                    out.objects.extend(ev.component_dims.iter().cloned());
                }
                if one.bleed > 0.0 {
                    let cut: Vec<_> =
                        ev.objects.iter().filter(|o| self.project.style(o.style).process.is_structural()).filter_map(|o| o.as_curve().copied()).collect();
                    let bleed = tayya_model::edit::contour_around(&cut, one.bleed);
                    out.objects.extend(bleed.into_iter().map(|c| Object { layer: Layer::Artwork, ..Object::curve(tayya_model::style::BLEED, c) }));
                }
                out.problems = ev.problems.clone();
            }
            DrawingKind::Layout(l) => {
                let mut blanks = self.blanks_of(&l);
                for b in &mut blanks {
                    // Neighbours share the gap between them.
                    let own = self.project.one_up(b.id).map_or(0.0, |o| o.bleed);
                    let bleed = if own > 0.0 { own } else { 3.0 }.min(l.gap_x.min(l.gap_y).max(0.0) / 2.0);
                    let flat = self.eval(b.id);
                    b.artwork = tayya_produce::artwork(&self.project, &flat.objects, &b.outlines, bleed);
                }
                let (objects, owner) = tayya_produce::layout_objects(&l, &blanks);
                out.troubles = tayya_produce::check(&l, &blanks);
                let refused = self.project.machine.as_ref().and_then(|m| m.refuses(&l.sheet));
                out.troubles.extend(refused.map(|text| Trouble { at: vec![], text }));
                out.problems = out.troubles.iter().map(|t| t.text.clone()).collect();
                out.stats = Some(tayya_produce::stats(&l, &blanks));
                (out.objects, out.owner) = (objects, owner);
            }
            DrawingKind::Dieboard(d) => {
                let lines = self.derive(d.source);
                let w = tayya_produce::dieboard(&self.project, &d, &lines.objects);
                out.objects = w.objects.clone();
                out.problems = w.problems.clone();
                out.die = Some(w);
            }
            DrawingKind::Varnish(v) => {
                let source = self.project.drawing(v.source).map(|d| d.kind.clone());
                let w = if let Some(DrawingKind::Layout(l)) = source {
                    let blanks = self.blanks_of(&l);
                    tayya_produce::varnish(&v, Some(&l.sheet), &l.placed, &blanks)
                } else {
                    let one = tayya_model::Placed { source: v.source, place: Xf::ID };
                    tayya_produce::varnish(&v, None, &[one], &[self.blank(v.source)])
                };
                out.objects = w.objects.clone();
                out.problems = w.problems.clone();
                out.varnish = Some(w);
            }
            DrawingKind::Stripping(d) => {
                let lines = self.derive(d.source);
                let w = tayya_produce::stripping(&self.project, &d, &lines.objects);
                // Both halves of the die stand next to each other.
                let area = w.male.iter().fold(BBox::EMPTY, |b, o| b.union(o.bbox()));
                let shift = Xf::translate(pt(area.w() * 1.08 + 20.0, 0.0));
                out.objects = w.male.clone();
                out.objects.extend(w.female.iter().flat_map(|o| o.transformed(&shift)));
                let label = |text: &str, x: f64| Object {
                    id: 0,
                    style: tayya_model::style::ANNOTATION,
                    layer: Layer::Annotation,
                    geom: Geom::Text { at: pt(x, area.max.y + area.h() * 0.02), height: area.h().max(100.0) * 0.022, angle: 0.0, text: text.into() },
                    fold: None,
                    hidden: false,
                };
                out.objects.push(label("Male die", area.min.x));
                out.objects.push(label("Female die", area.min.x + shift.e));
                out.problems = w.problems.clone();
                out.strip = Some(w);
            }
            DrawingKind::Counterplate(d) => {
                let lines = self.derive(d.source);
                let m = self.project.root_one_up(id).and_then(|r| self.project.one_up(r)).map(|o| o.material.clone()).unwrap_or_default();
                let w = tayya_produce::counterplate(&self.project, &d, &m, &lines.objects);
                out.objects = w.objects.clone();
                out.problems = w.problems.clone();
                out.plate = Some(w);
            }
            DrawingKind::Cam(c) => {
                let lines = self.derive(c.source);
                let plan = tayya_produce::plan(&self.project, &c, &lines.objects);
                out.objects = lines.objects.clone();
                out.plan = Some(plan);
            }
            DrawingKind::Print(p) => {
                let lines = self.derive(p.source);
                let material = self.project.root_one_up(id).and_then(|r| self.project.one_up(r)).map(|o| o.material.clone());
                let values = self.project.root_one_up(id).map(|r| self.eval(r));
                let made = page::compose(&self.project, &p, &lines.objects, material.as_ref(), values.as_deref());
                out.page = Some((made.w, made.h));
                out.objects = made.objects;
            }
            DrawingKind::Model3D(_) => {}
        }
        // Lines that were made just now need a name of their own to be picked.
        for (i, o) in out.objects.iter_mut().enumerate().filter(|(_, o)| o.id == 0) {
            o.id = (1 << 62) | i as u64;
        }
        out
    }

    pub fn blanks_of(&mut self, l: &tayya_model::Layout) -> Vec<Blank> {
        let mut ids: Vec<DrawingId> = vec![l.source];
        if let tayya_model::Method::Nest { wanted, .. } = &l.method {
            ids.extend(wanted.iter().map(|w| w.0));
        }
        ids.extend(l.placed.iter().map(|p| p.source));
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter().map(|i| self.blank(i)).collect()
    }

    pub fn model(&self, id: DrawingId) -> Option<&Model3D> {
        match &self.project.drawing(id)?.kind {
            DrawingKind::Model3D(m) => Some(m),
            _ => None,
        }
    }

    /// Panels, hinges and folding steps of a 3D drawing.
    pub fn fold(&mut self, id: DrawingId) -> Option<Arc<Folded>> {
        if let Some((v, f)) = self.folded.get(&id) {
            if *v == self.version {
                return Some(f.clone());
            }
        }
        let m = self.model(id)?.clone();
        let material = self.project.one_up(m.source)?.material.clone();
        let ev = self.eval(m.source);
        let mut structure = Structure::build(&self.project, &ev.objects, material.real_thickness);
        structure.describe(&ev);
        let names = |i: usize| panel_name(&m, &structure, i);
        let phases = sequence::phases_of(&m, &structure, &names);
        let artwork = Artwork::bake(&self.project, &ev.objects, ev.bbox(), 4096);
        let mut f = Folded {
            setup: Setup::new(&structure, m.base),
            phases,
            artwork,
            material,
            structure,
            parts: vec![],
            goods: m.goods.iter().map(|g| g.ruled(&ev.values)).collect(),
        };
        self.add_parts(id, &m, &mut f);
        let f = Arc::new(f);
        self.folded.insert(id, (self.version, f.clone()));
        Some(f)
    }

    /// What stands in and around a box, with everything that follows its size worked out.
    pub fn goods(&mut self, id: DrawingId) -> Vec<Goods> {
        self.fold(id).map_or(vec![], |f| f.goods.clone())
    }

    /// Folds the other boxes that stand in this one, and puts their artwork beside its own.
    fn add_parts(&mut self, id: DrawingId, m: &Model3D, f: &mut Folded) {
        let mut ids: Vec<DrawingId> = m.goods.iter().filter_map(|g| if let Shape::Part(x) = g.shape { Some(x) } else { None }).collect();
        ids.sort_unstable();
        ids.dedup();
        // A box can't stand in itself, not even by way of another one.
        self.folding.push(id);
        let others: Vec<(DrawingId, Model3D, Arc<Folded>)> = ids
            .into_iter()
            .filter(|x| !self.folding.contains(x))
            .collect::<Vec<_>>()
            .into_iter()
            .filter_map(|x| Some((x, self.model(x)?.clone(), self.fold(x)?)))
            .collect();
        self.folding.pop();
        if others.is_empty() {
            return;
        }
        let colors = |m: &Material| [m.front, m.back];
        let own = |o: &Folded| Some(colors(&o.material)).filter(|c| *c != colors(&f.material));
        let blank = Artwork { area: f.artwork.area, ..Default::default() };
        let of_others = others.iter().map(|(_, m, o)| (if m.show_images { &o.artwork } else { &blank }, own(o)));
        let sheets: Vec<_> = std::iter::once((&f.artwork, None)).chain(of_others).collect();
        let (artwork, moves) = Artwork::joined(&sheets, 8192);
        f.parts = others
            .iter()
            .zip(&moves[1..])
            .map(|((x, m, o), to)| {
                let mut body = crate::view3d::body_at(m, o, f64::MAX);
                body.tris.iter_mut().filter(|t| matches!(t.surface, Surface::Front | Surface::Back)).for_each(|t| t.uv = t.uv.map(|q| q + *to));
                Part { id: *x, body }
            })
            .collect();
        f.artwork = artwork;
    }

    /// The parameters of the box that is open: those of the project, or its own when it is another part.
    pub fn table(&self) -> &ParamTable {
        self.project.table(self.active)
    }

    /// Area of a drawing on its own sheet, for zooming.
    pub fn extent(&mut self, id: DrawingId) -> BBox {
        let d = self.derive(id);
        if let Some((w, h)) = d.page {
            return BBox::of([pt(0.0, 0.0), pt(w, h)]);
        }
        let mut b = d.objects.iter().filter(|o| self.project.is_shown(o)).fold(BBox::EMPTY, |b, o| b.union(o.bbox()));
        if b.is_empty() {
            b = BBox::of([pt(-20.0, -20.0), pt(230.0, 160.0)]);
        }
        b
    }

    /// Cost of the job. It uses the open layout, or the first layout of this box.
    pub fn cost(&mut self) -> Option<Arc<CostTable>> {
        if let Some((v, id, c)) = &self.costs {
            if *v == self.version && *id == self.active {
                return Some(c.clone());
            }
        }
        let root = self.root()?;
        let layout = self.layout_for_cost();
        let one = self.blank(root);
        let ev = self.eval(root);
        let m = self.project.one_up(root)?.material.clone();
        let mut input = CostInput {
            run: 1000.0,
            ups: 1.0,
            sheet_area: one.bbox.w() * one.bbox.h() / 1e6,
            gsm: m.grammage,
            price: m.price_per_kg,
            cut_len: one.cut_len,
            crease_len: one.crease_len,
            blank_area: one.area / 1e6,
        };
        if let Some((_, l)) = layout {
            input.run = f64::from(l.run);
            input.ups = l.placed.len().max(1) as f64;
            input.sheet_area = l.sheet.w * l.sheet.h / 1e6;
        }
        let values = tayya_produce::cost(&self.project.cost, &input, &ev.values);
        let t = Arc::new(CostTable { values });
        self.costs = Some((self.version, self.active, t.clone()));
        Some(t)
    }
    pub fn layout_for_cost(&self) -> Option<(String, tayya_model::Layout)> {
        let root = self.root()?;
        let mut all = self.project.drawings.iter().filter_map(|d| match &d.kind {
            DrawingKind::Layout(l) if self.project.root_one_up(d.id) == Some(root) => Some((d.id, d.name.clone(), l.clone())),
            _ => None,
        });
        let first = all.next();
        let open = std::iter::once(first.clone()?).chain(all).find(|l| l.0 == self.active);
        open.or(first).map(|l| (l.1, l.2))
    }

    // ---- Objects --------------------------------------------------------------------------

    pub fn selected(&mut self) -> Vec<Object> {
        let ev = self.eval(self.active);
        ev.objects.iter().chain(&ev.component_dims).filter(|o| self.sel.contains(&o.id)).cloned().collect()
    }

    /// Adds objects to the open flat drawing and gives back their ids.
    pub fn add_objects(&mut self, what: &str, list: Vec<Object>) -> Vec<ObjId> {
        let id = self.active;
        if list.is_empty() || !self.is_one_up() {
            return vec![];
        }
        self.change(what, |p| p.one_up_mut(id).map(|one| push_objects(one, list)).unwrap_or_default())
    }

    /// Takes objects away. Lines of components are only marked, so the component stays whole.
    pub fn delete_objects(&mut self, ids: &BTreeSet<ObjId>) {
        let id = self.active;
        self.change("Delete", |p| {
            if let Some(one) = p.one_up_mut(id) {
                remove_objects(one, ids);
            }
        });
        self.sel.clear();
    }

    /// Replaces one object with others, for trim, fillet and the like. A component line becomes
    /// free lines in its old place.
    pub fn replace_objects(&mut self, what: &str, old: &[ObjId], new: Vec<Object>) -> Vec<ObjId> {
        let id = self.active;
        let gone: BTreeSet<ObjId> = old.iter().copied().collect();
        self.change(what, |p| {
            let Some(one) = p.one_up_mut(id) else { return vec![] };
            remove_objects(one, &gone);
            push_objects(one, new)
        })
    }
}

pub fn push_objects(one: &mut tayya_model::OneUp, list: Vec<Object>) -> Vec<ObjId> {
    list.into_iter()
        .map(|mut o| {
            one.next += 1;
            o.id = one.next;
            let id = o.id;
            one.free.push(o);
            id
        })
        .collect()
}

pub fn remove_objects(one: &mut tayya_model::OneUp, ids: &BTreeSet<ObjId>) {
    one.free.retain(|o| !ids.contains(&o.id));
    one.relations.retain(|r| !r.objects().iter().any(|o| ids.contains(o)));
    one.removed.extend(ids.iter().filter(|i| **i & tayya_model::object::GENERATED != 0).map(|i| base_id(*i)));
}

pub fn panel_name(m: &Model3D, s: &Structure, i: usize) -> String {
    m.names.get(&s.panels[i].key).cloned().unwrap_or_else(|| s.panels[i].name.clone())
}

/// A new cost model for projects that came without one.
pub fn cost_rows(p: &Project) -> Vec<CostRow> {
    if p.cost.is_empty() {
        tayya_library::cost_model()
    } else {
        p.cost.clone()
    }
}
