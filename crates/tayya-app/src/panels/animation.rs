//! Folding order, angles and panels of a 3D drawing.

use crate::doc::{panel_name, Doc, Folded};
use crate::lang::tr;
use crate::theme::{self, pal};
use crate::view3d::{edit_model, hinge_of, own_phases, set_fold};
use crate::widgets::{cell_text, cells, edit_box, icon_button, in_cell, note, table_head, table_row, Edit};
use eframe::egui::{self, vec2, Align2, FontId, Frame, Id, Margin, Panel, Rect, Sense, Ui, Vec2};
use std::sync::Arc;
use tayya_fold::sequence::{end_of_step, total_time};
use tayya_model::{expr::show as num, HingeKey, Phase, Step};

/// The bar above the model: the picked panel's angle, or the moment of the animation.
pub fn bar(d: &mut Doc, ui: &mut Ui) {
    let c = pal(ui);
    let id = d.active;
    let Some(f) = d.fold(id) else { return };
    let total = total_time(&f.phases);
    let look = d.looks.entry(id).or_default();
    let (panel, step) = (look.panel, look.step);
    ui.label(egui::RichText::new(tr("Time")).color(c.muted));
    let mut t = look.time.clamp(0.0, total);
    ui.spacing_mut().slider_width = 210.0;
    if crate::theme::slider(ui, egui::Slider::new(&mut t, 0.0..=total.max(0.01)).show_value(false)).changed() {
        (look.time, look.speed) = (t, 0.0);
    }
    ui.label(egui::RichText::new(tr(format!("{t:.1} / {total:.1} s"))).color(c.muted));
    crate::widgets::check(ui, &mut look.looped, "Repeat");
    let (r, _) = ui.allocate_exact_size(vec2(9.0, 24.0), Sense::hover());
    ui.painter().vline(r.center().x, r.y_range().shrink(4.0), egui::Stroke::new(1.0, c.line));
    let Some(i) = panel.filter(|i| *i < f.structure.panels.len()) else {
        ui.label(egui::RichText::new(tr("Click a panel to set its angle")).color(c.muted));
        return;
    };
    let name = d.model(id).map_or(String::new(), |m| panel_name(m, &f.structure, i));
    ui.label(egui::RichText::new(tr(name)).font(theme::strong(theme::TEXT)));
    let Some(h) = hinge_of(&f, i) else {
        ui.label(egui::RichText::new(tr("Base panel, stays in place")).color(c.muted));
        return;
    };
    let now = angle_of(&f, h, step);
    let mut a = now;
    ui.label(egui::RichText::new(tr("Angle")).color(c.muted));
    ui.spacing_mut().slider_width = 150.0;
    if crate::theme::slider(ui, egui::Slider::new(&mut a, -180.0..=180.0).step_by(1.0).suffix("°")).changed() && a != now {
        d.change_running("Fold angle", "angle", |p| edit_model(p, id, |m| set_fold(m, &f, h, a, step)));
        // Show the result of the change, not a moment before it.
        let at = step.map_or(total, |s| end_of_step(&f.phases, s));
        if let Some(l) = d.looks.get_mut(&id) {
            (l.time, l.speed) = (at, 0.0);
        }
    }
    for v in [0.0, 90.0, 180.0] {
        if ui.small_button(format!("{v:.0}°")).clicked() {
            d.change("Fold angle", |p| edit_model(p, id, |m| set_fold(m, &f, h, if now < 0.0 { -v } else { v }, step)));
        }
    }
}

/// Angle that a fold has at the end of a step, or at the end of everything.
fn angle_of(f: &Folded, h: HingeKey, step: Option<usize>) -> f64 {
    let n = step.map_or(usize::MAX, |s| s + 1);
    f.phases.iter().flat_map(|p| &p.steps).take(n).flat_map(|s| &s.folds).filter(|x| x.0 == h).map(|x| x.1).last().unwrap_or(0.0)
}

fn hinge_name(d: &Doc, f: &Folded, h: HingeKey) -> String {
    let Some(m) = d.model(d.active) else { return String::new() };
    let child = f.setup.trees.iter().flat_map(|t| &t.0.links).find(|l| f.structure.hinges[l.1].key == h).map(|l| l.0);
    child.map_or("Lost fold".into(), |i| panel_name(m, &f.structure, i))
}

pub fn show(d: &mut Doc, ui: &mut Ui) {
    let c = pal(ui);
    let id = d.active;
    let Some(f) = d.fold(id) else { return };
    let automatic = d.model(id).is_some_and(|m| m.phases.is_empty());
    let (mut step, time) = d.looks.get(&id).map_or((None, 0.0), |l| (l.step, l.time));
    let count = f.phases.iter().map(|p| p.steps.len()).sum::<usize>();
    step = step.filter(|s| *s < count);

    Panel::bottom("step folds").resizable(true).default_size(230.0).frame(Frame::new().fill(c.panel)).show(ui, |ui| folds(d, ui, &f, step));

    Frame::new().inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let mut act = None;
            for (icon, tip, on) in [
                ("add", "Add step", true),
                ("delete", "Delete step", step.is_some()),
                ("up", "Earlier", step.is_some_and(|s| place(&f.phases, s) != Some((0, 0)))),
                ("down", "Later", step.and_then(|s| place(&f.phases, s)).is_some_and(|(p, s)| p + 1 < f.phases.len() || s + 1 < f.phases[p].steps.len())),
                ("camera", "Keep this view for the step", step.is_some()),
            ] {
                if ui.add_enabled_ui(on, |ui| icon_button(ui, icon, 26.0, false, tip)).inner.clicked() {
                    act = Some(icon);
                }
            }
            if automatic {
                ui.add_space(6.0);
                note(ui, "Made from the creases");
            } else if ui.small_button("Back to automatic").clicked() {
                d.change("Automatic steps", |p| edit_model(p, id, |m| m.phases.clear()));
                step = None;
            }
            if let Some(a) = act {
                step = change_steps(d, &f, a, step);
            }
        });
    });

    let w = ui.available_width();
    let widths = [w * 0.62, w * 0.19, w * 0.19 - 1.0];
    table_head(ui, &[("Folding order", widths[0]), ("Seconds", widths[1]), ("Folds", widths[2])]);
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let (start, _) = table_row(ui, 26.0, time <= 0.0 && step.is_none(), |ui, r| cell_text(ui, r, "Flat", c.ink));
        if start.clicked() {
            step = None;
            if let Some(l) = d.looks.get_mut(&id) {
                (l.time, l.speed) = (0.0, 0.0);
            }
        }
        let mut n = 0;
        for (pi, ph) in f.phases.iter().enumerate() {
            let (r, _) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
            ui.painter().rect_filled(r, 0.0, c.chrome.gamma_multiply(0.7));
            ui.painter().text(r.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, tr(&ph.name), theme::strong(theme::TEXT), c.ink);
            for (si, s) in ph.steps.iter().enumerate() {
                let i = n;
                n += 1;
                let (resp, new) = table_row(ui, 27.0, step == Some(i), |ui, r| {
                    let [a, b, e] = cells(r, widths);
                    let a = Rect::from_min_max(a.min + vec2(10.0, 0.0), a.max);
                    let mut out = None;
                    // The first click picks the step, the next one changes its name.
                    if step != Some(i) {
                        cell_text(ui, a, &s.name, c.ink);
                    } else if let (_, Edit::Done(t)) =
                        in_cell(ui, a, |ui| edit_box(ui, Id::unique(("step", i)), &s.name, &s.name, a.width() - 12.0, false, None))
                    {
                        out = Some((t, s.time));
                    }
                    let shown = num(s.time, 2);
                    if let (_, Edit::Done(t)) = in_cell(ui, b, |ui| edit_box(ui, Id::unique(("seconds", i)), &shown, &shown, b.width() - 12.0, false, None)) {
                        if let Ok(v) = t.trim().parse::<f64>() {
                            out = Some((s.name.clone(), v.clamp(0.0, 60.0)));
                        }
                    }
                    cell_text(ui, e, &s.folds.len().to_string(), c.muted);
                    out
                });
                if resp.clicked() {
                    step = Some(i);
                    let at = end_of_step(&f.phases, i);
                    if let Some(l) = d.looks.get_mut(&id) {
                        (l.time, l.speed) = (at, 0.0);
                    }
                }
                if let Some((name, time)) = new {
                    d.change("Change step", |p| {
                        edit_model(p, id, |m| {
                            own_phases(m, &f);
                            if let Some(s) = m.phases.get_mut(pi).and_then(|p| p.steps.get_mut(si)) {
                                (s.name, s.time) = (name, time);
                            }
                        });
                    });
                }
            }
        }
    });
    if let Some(l) = d.looks.get_mut(&id) {
        l.step = step;
    }
}

/// Finds the phase and the place in it of a step counted over all phases.
fn place(phases: &[Phase], mut i: usize) -> Option<(usize, usize)> {
    for (p, ph) in phases.iter().enumerate() {
        if i < ph.steps.len() {
            return Some((p, i));
        }
        i -= ph.steps.len();
    }
    None
}

fn change_steps(d: &mut Doc, f: &Arc<Folded>, what: &str, step: Option<usize>) -> Option<usize> {
    let id = d.active;
    let cam = d.model(id).map(|m| m.camera);
    let mut now = step;
    d.change("Folding steps", |p| {
        edit_model(p, id, |m| {
            own_phases(m, f);
            if m.phases.is_empty() {
                m.phases.push(Phase { name: "Usage".into(), steps: vec![] });
            }
            let all: usize = m.phases.iter().map(|p| p.steps.len()).sum();
            match (what, step.and_then(|s| place(&m.phases, s))) {
                ("add", at) => {
                    let new = Step { name: format!("Step {}", all + 1), time: 1.0, folds: vec![], view: None };
                    match at {
                        Some((p, s)) => {
                            m.phases[p].steps.insert(s + 1, new);
                            now = step.map(|s| s + 1);
                        }
                        None => {
                            let last = m.phases.len() - 1;
                            m.phases[last].steps.push(new);
                            now = Some(all);
                        }
                    }
                }
                ("delete", Some((p, s))) => {
                    m.phases[p].steps.remove(s);
                    now = None;
                }
                ("video", Some((p, s))) => {
                    let v = &mut m.phases[p].steps[s].view;
                    *v = if v.is_some() { None } else { cam };
                }
                (dir, Some((p, s))) => {
                    // Over the border of a phase the step moves into the next one.
                    let st = m.phases[p].steps.remove(s);
                    if dir == "up" {
                        if s > 0 {
                            m.phases[p].steps.insert(s - 1, st)
                        } else {
                            m.phases[p - 1].steps.push(st)
                        }
                        // Into the phase before it, the count over all phases stays the same.
                        now = if s > 0 { step.map(|n| n - 1) } else { step };
                    } else if s < m.phases[p].steps.len() {
                        m.phases[p].steps.insert(s + 1, st);
                        now = step.map(|s| s + 1);
                    } else {
                        m.phases[p + 1].steps.insert(0, st);
                    }
                }
                _ => {}
            }
        });
    });
    now
}

/// What the picked step folds, and by how much.
fn folds(d: &mut Doc, ui: &mut Ui, f: &Arc<Folded>, step: Option<usize>) {
    let c = pal(ui);
    let id = d.active;
    let w = ui.available_width();
    let widths = [w * 0.5, w * 0.34, w * 0.16 - 1.0];
    table_head(ui, &[("Panel", widths[0]), ("Fold to", widths[1]), ("", widths[2])]);
    let Some(st) = step.and_then(|s| f.phases.iter().flat_map(|p| &p.steps).nth(s)) else {
        Frame::new().inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| note(ui, "Pick a step to see its folds."));
        return;
    };
    let panel = d.looks.get(&id).and_then(|l| l.panel);
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        for (i, (h, a)) in st.folds.iter().enumerate() {
            let name = hinge_name(d, f, *h);
            let mine = panel.and_then(|p| hinge_of(f, p)) == Some(*h);
            let (resp, new) = table_row(ui, 27.0, mine, |ui, r| {
                let [x, y, z] = cells(r, widths);
                cell_text(ui, x, &name, c.ink);
                let shown = num(*a, 1);
                let mut out = None;
                if let (_, Edit::Done(t)) =
                    in_cell(ui, y, |ui| edit_box(ui, Id::unique(("fold", step, i)), &shown, &format!("{shown}°"), y.width() - 12.0, false, None))
                {
                    out = t.trim().trim_end_matches('°').parse::<f64>().ok().map(|v| Some(v.clamp(-180.0, 180.0)));
                }
                if in_cell(ui, z, |ui| icon_button(ui, "close", 22.0, false, "Take out of this step")).clicked() {
                    out = Some(None);
                }
                out
            });
            if resp.clicked() {
                let child = f.setup.trees.iter().flat_map(|t| &t.0.links).find(|l| f.structure.hinges[l.1].key == *h).map(|l| l.0);
                if let Some(l) = d.looks.get_mut(&id) {
                    l.panel = child;
                }
            }
            if let (Some(v), Some(s)) = (new, step) {
                d.change("Fold angle", |p| {
                    edit_model(p, id, |m| match v {
                        Some(a) => set_fold(m, f, *h, a, Some(s)),
                        None => {
                            own_phases(m, f);
                            if let Some((p, s)) = place(&m.phases, s) {
                                m.phases[p].steps[s].folds.retain(|x| x.0 != *h);
                            }
                        }
                    });
                });
            }
        }
        if let (Some(p), Some(s)) = (panel, step) {
            if let Some(h) = hinge_of(f, p).filter(|h| !st.folds.iter().any(|x| x.0 == *h)) {
                Frame::new().inner_margin(Margin::symmetric(8, 6)).show(ui, |ui| {
                    if ui.button(tr(format!("Add {} to this step", hinge_name(d, f, h)))).clicked() {
                        d.change("Fold angle", |p| edit_model(p, id, |m| set_fold(m, f, h, 90.0, Some(s))));
                    }
                });
            }
        }
    });
}

/// All panels: names, base, and which ones are shown.
pub fn parts(d: &mut Doc, ui: &mut Ui) {
    let c = pal(ui);
    let id = d.active;
    let (Some(f), Some(m)) = (d.fold(id), d.model(id).cloned()) else { return };
    let w = ui.available_width();
    let widths = [34.0, w * 0.5 - 34.0, w * 0.3, w * 0.2 - 1.0];
    table_head(ui, &[("", widths[0]), ("Panel", widths[1]), ("Size", widths[2]), ("", widths[3])]);
    let base = m.base.and_then(|k| f.structure.panel_by_key(k)).or_else(|| f.setup.trees.first().map(|t| t.0.root));
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        for (i, p) in f.structure.panels.iter().enumerate() {
            let name = panel_name(&m, &f.structure, i);
            let hidden = m.hidden.contains(&p.key);
            let on = d.looks.get(&id).and_then(|l| l.panel) == Some(i);
            let b = tayya_geom::poly::bbox(&p.region.outer);
            let (resp, (eye, rename)) = table_row(ui, 27.0, on, |ui, r| {
                let [e, a, s, t] = cells(r, widths);
                let er = Rect::from_center_size(e.center(), Vec2::splat(20.0));
                crate::icons::draw(ui.painter(), er.shrink(2.0), if hidden { "eye-off" } else { "eye" }, c, hidden);
                let eye = ui.interact(er, Id::unique(("panel eye", i)), Sense::click()).clicked();
                let mut new = None;
                if let (_, Edit::Done(t)) = in_cell(ui, a, |ui| edit_box(ui, Id::unique(("panel name", i)), &name, &name, a.width() - 12.0, false, None)) {
                    new = Some(t);
                }
                cell_text(ui, s, &format!("{} x {}", num(b.w(), 1), num(b.h(), 1)), c.muted);
                if base == Some(i) {
                    ui.painter().text(t.center(), Align2::CENTER_CENTER, tr("Base"), FontId::proportional(theme::NOTE), c.muted);
                }
                (eye, new)
            });
            let key = p.key;
            if eye {
                d.change("Show panel", |p| {
                    edit_model(p, id, |m| {
                        if !m.hidden.remove(&key) {
                            m.hidden.insert(key);
                        }
                    })
                });
            } else if resp.clicked() {
                if let Some(l) = d.looks.get_mut(&id) {
                    l.panel = Some(i);
                }
            }
            if let Some(t) = rename {
                d.change("Rename panel", |p| {
                    edit_model(p, id, |m| {
                        if t.trim().is_empty() {
                            m.names.remove(&key)
                        } else {
                            m.names.insert(key, t.trim().into())
                        };
                    });
                });
            }
            resp.context_menu(|ui| {
                if ui.button(tr("Set as base panel")).clicked() {
                    d.change("Set base panel", |p| edit_model(p, id, |m| m.base = Some(key)));
                    ui.close();
                }
            });
        }
        if !f.structure.problems.is_empty() {
            Frame::new().inner_margin(Margin::same(10)).show(ui, |ui| {
                for p in &f.structure.problems {
                    ui.label(egui::RichText::new(tr(p)).color(c.bad));
                }
            });
        }
    });
}
