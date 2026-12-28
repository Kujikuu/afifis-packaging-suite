//! Component editor: own parametric parts, written as text with a picture beside it.

use super::{above_buttons, buttons, window};
use crate::app::App;
use crate::files;
use crate::lang::tr;
use crate::panels::components::draw_sample;
use crate::theme::pal;
use crate::widgets::{note, plain, primary};
use eframe::egui::{self, vec2, FontId, Frame, Margin, Panel, ScrollArea, Sense, TextEdit};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tayya_model::ComponentDef;

const EMPTY: &str = "component my_flap
title My flap
folder My components
note Describe it here.
anchors 80
param FD 20 min=2 \"Flap depth\"
param FR 4 min=0 \"Corner radius\"
crease fold=90 step=2: M 0 0 H W
cut: M 0 0 V FD r=FR H W r=FR V 0
point l 0 FD
point r W FD
";

fn folder() -> PathBuf {
    crate::prefs::folder().join("My components")
}

/// Own components, read again only after one was saved.
static READ: Mutex<Option<Vec<Arc<ComponentDef>>>> = Mutex::new(None);

pub fn my_components() -> Vec<Arc<ComponentDef>> {
    let mut r = READ.lock().unwrap_or_else(|e| e.into_inner());
    r.get_or_insert_with(|| {
        let mut v: Vec<_> = std::fs::read_dir(folder())
            .into_iter()
            .flatten()
            .filter_map(|e| ComponentDef::parse(&std::fs::read_to_string(e.ok()?.path()).ok()?).ok())
            .map(Arc::new)
            .collect();
        v.sort_by(|a, b| a.title.cmp(&b.title));
        v
    })
    .clone()
}

pub struct Editor {
    text: String,
    good: Option<Arc<ComponentDef>>,
    error: Option<String>,
}

impl Editor {
    pub fn new(app: &App) -> Editor {
        // Starting from a part that works is easier than from nothing.
        let mine = app.component.as_ref().and_then(|id| my_components().into_iter().find(|c| c.id == *id));
        let mut e = Editor { text: mine.map_or(EMPTY.into(), |c| c.source.clone()), good: None, error: None };
        e.read();
        e
    }

    fn read(&mut self) {
        match ComponentDef::parse(&self.text) {
            Ok(d) => {
                // Mistakes in formulas only show when the shape is built.
                let mut problems = vec![];
                let mut v = tayya_model::expr::Values { thickness: 0.5, ..Default::default() };
                for p in &d.params {
                    if let Ok(x) = tayya_model::expr::eval(&p.expr, &v) {
                        v.vars.insert(p.name.clone(), x);
                    }
                }
                d.build(1, &v, &[], &d.default_gaps(&v), &mut problems);
                self.error = problems.into_iter().next();
                self.good = Some(Arc::new(d));
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub fn show(&mut self, app: &mut App, ctx: &egui::Context) -> bool {
        window(ctx, "Component editor", vec2(1000.0, 660.0), |ui| {
            let c = pal(ui);
            above_buttons(ui, |ui| {
                Panel::right("result").exact_size(370.0).resizable(false).frame(Frame::new().fill(c.chrome).inner_margin(Margin::same(12))).show(ui, |ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 270.0), Sense::hover());
                    if let Some(d) = &self.good {
                        draw_sample(ui, r, d, 10.0);
                    }
                    if let Some(e) = &self.error {
                        ui.label(egui::RichText::new(tr(e)).color(c.bad));
                    }
                    ScrollArea::vertical().show(ui, |ui| {
                        for (k, t) in HELP {
                            ui.monospace(*k);
                            note(ui, t);
                        }
                    });
                });
                egui::CentralPanel::default().frame(Frame::new().inner_margin(Margin::symmetric(12, 8))).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        crate::widgets::combo("start from").width(230.0).height(420.0).selected_text(tr("Start from another component")).show_ui(ui, |ui| {
                            for d in my_components().iter().chain(tayya_library::components()) {
                                if ui.selectable_label(false, tr(&d.title)).clicked() {
                                    self.text = d.source.clone();
                                    self.read();
                                }
                            }
                        });
                        if ui.button(tr("Empty")).clicked() {
                            self.text = EMPTY.into();
                            self.read();
                        }
                    });
                    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        let r = crate::theme::field(ui, |ui| {
                            ui.add(
                                TextEdit::multiline(&mut self.text)
                                    .font(FontId::monospace(crate::theme::TEXT))
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(30)
                                    .margin(Margin::same(8)),
                            )
                        });
                        if r.changed() {
                            self.read();
                        }
                    });
                });
            });
            buttons(ui, |ui| {
                let mut stay = true;
                let ok = self.error.is_none();
                if ui.add_enabled_ui(ok, |ui| primary(ui, "Save component")).inner.clicked() {
                    stay = !self.save(app);
                }
                if plain(ui, "Cancel").clicked() {
                    stay = false;
                }
                stay
            })
        })
    }

    fn save(&self, app: &mut App) -> bool {
        let Some(d) = &self.good else { return false };
        if tayya_library::component(&d.id).is_some() {
            app.fail(format!("{} is a built-in component. Give yours another name in the first line.", d.id));
            return false;
        }
        let path = folder().join(format!("{}.txt", files::safe_name(&d.id)));
        match files::write(&path, self.text.as_bytes()) {
            Ok(()) => {
                *READ.lock().unwrap_or_else(|e| e.into_inner()) = None;
                app.folder = vec![d.folder.clone()];
                app.component = Some(d.id.clone());
                // Projects that already use it get the new shape.
                let (id, text) = (d.id.clone(), self.text.clone());
                app.with_doc(|_, doc| {
                    if doc.project.components.get(&id).is_some_and(|t| *t != text) {
                        doc.change("Component text", |p| p.components.insert(id, text));
                    }
                });
                app.tell(format!("{} is in the component library now", d.title));
                true
            }
            Err(e) => {
                app.fail(e);
                false
            }
        }
    }
}

const HELP: &[(&str, &str)] = &[
    ("anchors 80 40", "Distances between the points where it is attached. In formulas they are W, W1, W2."),
    ("param NAME 20 min=2 \"What it is\"", "A size that people can change."),
    ("let x W/2-d()", "A helper value."),
    ("cut: crease: back: perf: half: cutcrease: glue:", "The style of a path."),
    ("M x y   L x y   H x   V y   Z", "Move, line, level line, upright line, close. Small letters count from the last point."),
    ("r=5", "After a line: rounds the corner that follows."),
    ("crease fold=90 step=2 inset=1:", "How it folds in 3D: angle, order, and thicknesses to move inwards."),
    ("point name x y", "A control point for other components."),
    ("if TEST ... else ... end", "Parts of the shape that depend on a parameter."),
    ("for i 1 N ... end", "Repeats a part of the shape."),
];
