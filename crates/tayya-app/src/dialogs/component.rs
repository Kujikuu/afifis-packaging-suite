//! Component Parameters: which project parameters a part uses, and its own formulas.

use super::{above_buttons, buttons, window};
use crate::app::App;
use crate::doc::Doc;
use crate::lang::tr;
use crate::panels::components::draw_sample;
use crate::theme::pal;
use crate::widgets::{cell_text, cells, edit_box, in_cell, note, plain, primary, table_head, table_row, Edit};
use eframe::egui::{self, vec2, Frame, Id, Margin, Panel, Sense};
use std::sync::Arc;
use tayya_model::{component::component_values, expr::show as num, ComponentDef, DrawingId, Param, Placement};

struct Row {
    param: Param,
    /// Own formula of this part. Without it the project parameter of the same name counts.
    own: Option<String>,
    /// Not in the project table; follows from the place where the part is attached.
    local: bool,
}

pub struct ComponentParams {
    drawing: DrawingId,
    instance: u32,
    def: Arc<ComponentDef>,
    rows: Vec<Row>,
    mirror: bool,
    all: bool,
}

impl ComponentParams {
    pub fn open(d: &mut Doc, instance: u32) -> Option<ComponentParams> {
        let i = d.project.one_up(d.active)?.instances.iter().find(|i| i.id == instance)?.clone();
        let def = d.component(&i.component)?;
        let rows = def
            .params
            .iter()
            .map(|p| Row { param: p.clone(), own: i.binds.iter().find(|b| b.0 == p.name).map(|b| b.1.clone()), local: def.uses_gaps(&p.expr) })
            .collect();
        let mirror = match i.place {
            Placement::Free { mirror, .. } | Placement::Attached { mirror, .. } => mirror,
        };
        Some(ComponentParams { drawing: d.active, instance, def, rows, mirror, all: false })
    }

    fn apply(&self, d: &mut Doc) {
        let binds: Vec<(String, String)> = self.rows.iter().filter_map(|r| Some((r.param.name.clone(), r.own.clone()?))).collect();
        let (id, inst, mirror) = (self.drawing, self.instance, self.mirror);
        // A part that no longer has its own formula needs the project parameter again.
        let missing: Vec<Param> =
            self.rows.iter().filter(|r| r.own.is_none() && !r.local && d.project.params.get(&r.param.name).is_none()).map(|r| r.param.clone()).collect();
        d.change("Component parameters", |p| {
            for m in missing {
                p.params.add(m);
            }
            let Some(i) = p.one_up_mut(id).and_then(|o| o.instances.iter_mut().find(|i| i.id == inst)) else { return };
            i.binds = binds;
            match &mut i.place {
                Placement::Free { mirror: m, .. } | Placement::Attached { mirror: m, .. } => *m = mirror,
            }
        });
    }

    pub fn show(&mut self, app: &mut App, ctx: &egui::Context) -> bool {
        let def = self.def.clone();
        window(ctx, &format!("Component parameters: {}", def.title), vec2(760.0, 480.0), |ui| {
            let c = pal(ui);
            above_buttons(ui, |ui| {
                Panel::right("part").exact_size(230.0).resizable(false).frame(Frame::new().fill(c.chrome).inner_margin(Margin::same(12))).show(ui, |ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 190.0), Sense::hover());
                    draw_sample(ui, r, &def, 6.0);
                    if !def.note.is_empty() {
                        note(ui, &def.note);
                    }
                    ui.add_space(6.0);
                    crate::widgets::check(ui, &mut self.mirror, "Mirrored");
                    if self.rows.iter().any(|r| r.param.hidden) {
                        crate::widgets::check(ui, &mut self.all, "Show helper values");
                    }
                });
                egui::CentralPanel::default().frame(Frame::new()).show(ui, |ui| self.table(app, ui));
            });
            buttons(ui, |ui| {
                let mut stay = true;
                if primary(ui, "OK").clicked() {
                    app.with_doc(|_, d| self.apply(d));
                    stay = false;
                }
                if plain(ui, "Apply").clicked() {
                    app.with_doc(|_, d| self.apply(d));
                }
                if plain(ui, "Cancel").clicked() {
                    stay = false;
                }
                stay
            })
        })
    }

    fn table(&mut self, app: &mut App, ui: &mut egui::Ui) {
        let c = pal(ui);
        // Values with the formulas as they stand in this window.
        let (values, gaps, known) = app
            .with_doc(|_, d| {
                let ev = d.eval(self.drawing);
                let known: Vec<String> = d.project.params.rows.iter().map(|r| r.name.clone()).collect();
                (ev.values.clone(), ev.gaps.get(&self.instance).cloned().unwrap_or_default(), known)
            })
            .unwrap_or_default();
        let binds: Vec<(String, String)> = self.rows.iter().filter_map(|r| Some((r.param.name.clone(), r.own.clone()?))).collect();
        let now = component_values(&self.def, &values, &binds, &gaps);
        let w = ui.available_width();
        let widths = [30.0, w * 0.15, w * 0.32, w * 0.16, w - 30.0 - w * 0.63];
        table_head(ui, &[("", widths[0]), ("Name", widths[1]), ("Expression", widths[2]), ("Value", widths[3]), ("Description", widths[4])]);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (i, r) in self.rows.iter_mut().enumerate().filter(|(_, r)| self.all || !r.param.hidden) {
                let own = r.own.is_some();
                let shared = known.contains(&r.param.name) && !r.local;
                table_row(ui, 28.0, false, |ui, rect| {
                    let [k, n, e, v, t] = cells(rect, widths);
                    in_cell(ui, k, |ui| {
                        ui.add_space(8.0);
                        let mut on = own;
                        if crate::widgets::check(ui, &mut on, "").on_hover_text(tr("Give this part its own formula")).changed() {
                            r.own = on.then(|| if shared { r.param.name.clone() } else { r.param.expr.clone() });
                        }
                    });
                    cell_text(ui, n, &r.param.name, if own { c.accent } else { c.ink });
                    match &mut r.own {
                        Some(x) => {
                            let bad = tayya_model::expr::Expr::parse(x).is_err().then_some(c.bad);
                            if let Edit::Done(t) | Edit::Typing(t) =
                                in_cell(ui, e, |ui| edit_box(ui, Id::unique(("part formula", i)), x, x, e.width() - 14.0, true, bad)).1
                            {
                                *x = t;
                            }
                        }
                        None => cell_text(ui, e, if shared { "From the project" } else { &r.param.expr }, c.muted),
                    }
                    cell_text(ui, v, &now.get(&r.param.name).map_or("Error".into(), |x| num(*x, 3)), c.muted);
                    cell_text(ui, t, &r.param.note, c.muted);
                });
            }
        });
    }
}
