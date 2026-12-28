//! The check before print: what is wrong with the artwork, and where it is on the flat box and in 3D.
//! It works beside the window and starts again by itself after every change.

use super::widgets::{choice, wide_button};
use super::{heading, hint, Step};
use crate::app::App;
use crate::doc::{Doc, Folded};
use crate::lang::tr;
use crate::theme::{self, pal};
use crate::{icons, paint2d};
use eframe::egui::{self, vec2, Painter, RichText, Sense, Shape, Stroke, Ui};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use tayya_fold::{artwork::Artwork, math::V3, mesh, sequence, Structure};
use tayya_geom::BBox;
use tayya_io::preflight::{self, Finding, Flat, Kind, Line, Report, BLEED};
use tayya_model::{Evaluated, Project};

/// The project, its version and the box.
type Key = (usize, u64, u32);

#[derive(Default)]
pub struct Check {
    done: Option<(Key, Arc<Report>)>,
    running: Option<(Key, Receiver<Report>)>,
    /// The list is open in the panel at the side.
    pub open: bool,
    /// The finding that is shown on the box.
    chosen: Option<usize>,
    marked: Option<(String, Arc<Artwork>)>,
}

impl Check {
    pub fn report(&self) -> Option<&Report> {
        self.done.as_ref().map(|d| &*d.1)
    }

    fn chosen(&self) -> Option<&Finding> {
        self.report()?.findings.get(self.chosen.filter(|_| self.open)?)
    }

    /// Changes whenever other marks are to be seen.
    pub fn key(&self) -> String {
        self.chosen().map_or(String::new(), |f| format!("{:?} {}", self.chosen, f.text))
    }

    /// The artwork with the chosen places marked, for the 3D view.
    pub fn marked(&mut self, f: &Folded, version: u64) -> Option<Arc<Artwork>> {
        let (places, lines) = self.chosen().map(|f| (f.places.clone(), f.kind == Kind::Bleed))?;
        let key = format!("{version} {}", self.key());
        if self.marked.as_ref().is_none_or(|m| m.0 != key) {
            let c = crate::brand::MARK;
            self.marked = Some((key, Arc::new(f.artwork.marked(&places, lines, [c.r(), c.g(), c.b()]))));
        }
        self.marked.as_ref().map(|m| m.1.clone())
    }
}

/// Starts the check when something changed since the last one, and takes what is ready.
pub fn keep_up(app: &mut App, ctx: &egui::Context) {
    if !super::artwork::any(app) {
        app.simple.check = Check::default();
        return;
    }
    let at = app.at;
    let Some(key) = app.doc().and_then(|d| Some((at, d.version, d.root()?))) else { return };
    let c = &mut app.simple.check;
    if let Some((k, rx)) = &c.running {
        match rx.try_recv() {
            Ok(r) => {
                // The same finding stays chosen when something else was put right.
                let was = c.chosen().map(|f| f.text.clone());
                c.chosen = was.and_then(|t| r.findings.iter().position(|f| f.text == t));
                c.done = Some((*k, Arc::new(r)));
                c.running = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => return ctx.request_repaint_after(std::time::Duration::from_millis(100)),
            Err(_) => {
                c.done = Some((*k, Arc::default()));
                c.running = None;
            }
        }
    }
    if c.done.as_ref().is_some_and(|d| d.0 == key) {
        return;
    }
    let Some(work) = app.with_doc(|_, d| prepare(d, key.2)) else { return };
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    let run = move || {
        let _ = tx.send(work());
        ctx.request_repaint();
    };
    app.simple.check.running = Some((key, rx));
    if cfg!(test) {
        run();
    } else {
        std::thread::spawn(run);
    }
}

fn prepare(d: &mut Doc, root: u32) -> impl FnOnce() -> Report + Send + 'static {
    let (blank, ev, project) = (d.blank(root), d.eval(root), d.project.clone());
    move || {
        let one = project.one_up(root);
        let bleed = one.map_or(0.0, |o| o.bleed);
        let bleed = if bleed > 0.0 { bleed } else { BLEED };
        let mut r = preflight::check(&Flat { project: &project, objects: &ev.objects, outlines: &blank.outlines, glued: &blank.glued, bleed });
        let thick = one.map_or(0.5, |o| o.material.real_thickness);
        r.findings.extend(upside_down(&project, &ev, thick, &r.lines));
        r
    }
}

/// Texts on the walls that stand on their heads when the box is closed.
fn upside_down(project: &Project, ev: &Evaluated, thick: f64, lines: &[Line]) -> Vec<Finding> {
    if lines.is_empty() {
        return vec![];
    }
    let mut s = Structure::build(project, &ev.objects, thick);
    s.describe(ev);
    let phases = sequence::auto_phases(&s, &|i| s.panels[i].name.clone());
    let closed = sequence::state_at(&phases, sequence::total_time(&phases));
    let body = mesh::build(&s, &mesh::Setup::new(&s, None), &closed, thick, &Default::default());
    let mut out = vec![];
    for l in lines {
        let middle = BBox::of(l.letters.iter().flatten().copied()).center();
        let Some(i) = s.panels.iter().position(|p| p.region.contains(middle)) else { continue };
        let pose = &body.places[i].pose;
        let up: V3 = pose.x * l.up.x + pose.y * l.up.y;
        if pose.z.z.abs() < 0.3 && up.z < -0.8 && out.len() < 8 {
            out.push(Finding {
                kind: Kind::TextUpsideDown,
                serious: false,
                text: format!("This text is upside down when the box stands: {}", l.text.chars().take(28).collect::<String>()),
                places: vec![l.place()],
                objects: [l.object].into(),
            });
        }
    }
    out
}

// ---- In the panel -------------------------------------------------------------------------------

/// The way to the check, with how much there is to look at.
pub fn way_in(app: &mut App, ui: &mut Ui) {
    let n = app.simple.check.report().map(|r| r.findings.len());
    heading(ui, "Before you print");
    match n {
        None => hint(ui, "Checking the artwork..."),
        Some(0) => {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                icons::draw(ui.painter(), r, "check", pal(ui), false);
                ui.label(tr("The check found no problems."));
            });
        }
        _ => {}
    }
    let name = match n {
        Some(1) => "Look at 1 problem".to_string(),
        Some(n) if n > 1 => format!("Look at {n} problems"),
        _ => "What was checked".to_string(),
    };
    if n.is_some() && wide_button(ui, "inspect", &name).clicked() {
        open(app);
    }
}

/// Opens the list with the worst finding shown on the box.
pub fn open(app: &mut App) {
    app.simple.check.open = true;
    if app.simple.check.report().is_some_and(|r| !r.findings.is_empty()) {
        choose(app, 0);
    }
}

fn choose(app: &mut App, i: usize) {
    app.simple.check.chosen = Some(i);
    if app.simple.step == Step::Artwork {
        app.with_doc(|_, d| d.sel.clear());
    }
    face(app);
}

/// Turns the box in 3D so that the chosen place is in front.
fn face(app: &mut App) {
    let Some(at) = app.simple.check.chosen().and_then(|f| f.places.first()).map(|q| BBox::of(q.iter().copied()).center()) else { return };
    let Some(root) = app.doc().and_then(Doc::root) else { return };
    let Some(id) = app.quiet_model(root) else { return };
    let Some((m, f)) = app.with_doc(|_, d| Some((d.model(id)?.clone(), d.fold(id)?))).flatten() else { return };
    // A place on an edge belongs to the panel that it touches.
    let far = |p: &tayya_fold::Panel| if p.region.contains(at) { 0.0 } else { p.region.outer.iter().map(|q| q.dist(at)).fold(f64::INFINITY, f64::min) };
    let Some(i) = (0..f.structure.panels.len()).min_by(|a, b| far(&f.structure.panels[*a]).total_cmp(&far(&f.structure.panels[*b]))) else { return };
    let n = crate::view3d::body_at(&m, &f, f64::MAX).places[i].pose.z;
    // A little from the side and from above, so that the box still looks like a box.
    let (yaw, pitch) = (n.x.atan2(-n.y).to_degrees() - 22.0, (n.z.asin().to_degrees() + 14.0).min(80.0));
    app.simple.preview.look_from(yaw, pitch);
    app.with_doc(|_, d| {
        let cam = tayya_model::Camera { yaw, pitch, pan: [0.0, 0.0], ..m.camera };
        crate::view3d::set_camera(d, id, cam);
    });
}

/// The list, in place of the other settings.
pub fn show(app: &mut App, ui: &mut Ui) {
    let c = pal(ui);
    ui.horizontal(|ui| {
        if crate::widgets::icon_button(ui, "left", 30.0, false, "Back").clicked() {
            app.simple.check.open = false;
        }
        ui.label(RichText::new(tr("Check before print")).font(theme::strong(theme::HEAD)));
    });
    ui.add_space(2.0);
    let step = app.simple.step;
    if let Some(i) = choice(ui, &["On the flat box", "In 3D"], usize::from(step == Step::Box3d)) {
        app.go_to_step([Step::Artwork, Step::Box3d][i]);
        // Marks are easiest to find on a closed box.
        if i == 1 {
            app.with_doc(|_, d| d.looks.entry(d.active).or_default().time = f64::MAX);
            face(app);
        }
    }
    ui.add_space(4.0);
    let Some(report) = app.simple.check.done.as_ref().map(|d| d.1.clone()) else { return hint(ui, "Checking the artwork...") };
    if report.findings.is_empty() {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
            icons::draw(ui.painter(), r, "check", c, false);
            ui.label(tr("The check found no problems."));
        });
    }
    for (i, f) in report.findings.iter().enumerate() {
        if row(ui, f, app.simple.check.chosen == Some(i)) {
            choose(app, i);
        }
    }
    if !report.inks.is_empty() {
        heading(ui, "Inks");
        let names: Vec<String> = report.inks.iter().map(|i| tr(i.as_str())).collect();
        ui.label(names.join(if crate::lang::is_arabic() { "، " } else { ", " }));
    }
    heading(ui, "What was checked");
    hint(ui, "Print past the cut, sharpness of pictures, texts and barcodes on creases or near cuts, small and upside-down texts, thin lines, print on the glue flap, and colours.");
    if report.lines.is_empty() {
        hint(
            ui,
            "There are no texts that can be read in this design. Texts that were turned into outlines, or are part of a picture, have to be checked by eye.",
        );
    }
}

/// One finding with all of its words. True when it was clicked.
fn row(ui: &mut Ui, f: &Finding, chosen: bool) -> bool {
    let c = pal(ui);
    let below = ui.painter().add(Shape::Noop);
    let resp = ui
        .scope_builder(egui::UiBuilder::new().id_salt(("finding", f.text.as_str())).sense(Sense::click()), |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    icons::draw_in(ui.painter(), r, if f.serious { "warning" } else { "eye" }, if f.serious { c.bad } else { c.muted });
                    ui.vertical(|ui| ui.add(egui::Label::new(RichText::new(tr(f.text.as_str())).color(c.ink)).wrap().selectable(false)));
                });
            });
        })
        .response;
    if chosen || resp.hovered() {
        ui.painter().set(below, Shape::rect_filled(resp.rect, 6.0, if chosen { c.accent_soft } else { c.hover }));
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, f.text.as_str()));
    resp.clicked()
}

/// The chosen places on the flat drawing.
pub fn mark(app: &App, p: &Painter, screen: &paint2d::Screen) {
    let Some(f) = app.simple.check.chosen() else { return };
    let c = crate::brand::MARK;
    for q in &f.places {
        let points: Vec<_> = q.iter().map(|q| screen.to(*q)).collect();
        // Edges are lines, everything else is an area.
        if f.kind == Kind::Bleed {
            p.add(Shape::line(points, Stroke::new(6.0, c.gamma_multiply(0.75))));
        } else {
            p.add(Shape::convex_polygon(points, c.gamma_multiply(0.28), Stroke::new(2.0, c)));
        }
    }
}
