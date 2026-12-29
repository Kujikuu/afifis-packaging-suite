//! The parameter table: change a formula and the whole box follows.

use crate::app::App;
use crate::doc::Doc;
use crate::lang::tr;
use crate::theme::pal;
use crate::widgets::{cell_text, cells, edit_box, icon_button, in_cell, note, table_head, table_row, Edit};
use eframe::egui::{self, Frame, Id, Margin, Ui};
use tayya_model::params::MAIN;
use tayya_model::{expr::show as num, expr::FUNCTIONS, Param};

pub fn show(app: &mut App, d: &mut Doc, ui: &mut Ui) {
    let c = pal(ui);
    let hidden_id = Id::unique("hidden parameters");
    let mut all = ui.data(|m| m.get_temp::<bool>(hidden_id)).unwrap_or(false);
    let id = d.active;
    let picked_id = Id::unique("picked parameter");
    let mut picked = ui.data(|m| m.get_temp::<String>(picked_id)).unwrap_or_default();

    Frame::new().inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if icon_button(ui, "add", 26.0, false, "Add parameter").clicked() {
                let name = (1..).map(|i| format!("P{i}")).find(|n| d.table().get(n).is_none()).unwrap_or_default();
                d.change("Add parameter", |p| p.table_mut(id).add(Param { name: name.clone(), group: "Main".into(), expr: "10".into(), ..Default::default() }));
                picked = name;
            }
            let at = d.table().rows.iter().position(|r| r.name == picked);
            ui.add_enabled_ui(at.is_some(), |ui| {
                if icon_button(ui, "delete", 26.0, false, "Delete parameter").clicked() {
                    delete(app, d, &picked);
                }
            });
            ui.add_enabled_ui(at.is_some_and(|i| i > 0), |ui| {
                if icon_button(ui, "up", 26.0, false, "Move up").clicked() {
                    if let Some(i) = at {
                        d.change("Move parameter", |p| p.table_mut(id).rows.swap(i, i - 1));
                    }
                }
            });
            ui.add_enabled_ui(at.is_some_and(|i| i + 1 < d.table().rows.len()), |ui| {
                if icon_button(ui, "down", 26.0, false, "Move down").clicked() {
                    if let Some(i) = at {
                        d.change("Move parameter", |p| p.table_mut(id).rows.swap(i, i + 1));
                    }
                }
            });
            let help = icon_button(ui, "help", 26.0, false, "Functions for formulas");
            egui::Popup::menu(&help).show(|ui| {
                egui::Grid::new("functions").num_columns(2).spacing([18.0, 4.0]).show(ui, |ui| {
                    for (f, t) in FUNCTIONS {
                        ui.monospace(*f);
                        note(ui, t);
                        ui.end_row();
                    }
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                crate::widgets::check(ui, &mut all, "All");
            });
        });
    });

    let Some(root) = d.root() else { return };
    let ev = d.eval(root);
    let w = ui.available_width();
    let n = |k: f32| (w * k).floor();
    let widths = [n(0.19), n(0.30), n(0.19), n(0.32) - 1.0];
    table_head(ui, &[("Name", widths[0]), ("Expression", widths[1]), ("Value", widths[2]), ("Description", widths[3])]);
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let mut groups: Vec<String> = vec![];
        for r in &d.table().rows {
            if !groups.contains(&r.group) {
                groups.push(r.group.clone());
            }
        }
        // The sizes that people change most come first.
        groups.sort_by_key(|g| g != "Main");
        for g in groups {
            let rows: Vec<usize> = (0..d.table().rows.len()).filter(|i| d.table().rows[*i].group == g && (all || !d.table().rows[*i].hidden)).collect();
            if rows.is_empty() {
                continue;
            }
            let group = Id::unique(("group", &g));
            let open = ui.data_mut(|m| *m.get_persisted_mut_or_insert_with(group, || true));
            let (r, resp) = ui.allocate_exact_size(egui::vec2(w, 24.0), egui::Sense::click());
            ui.painter().rect_filled(r, 0.0, c.chrome.gamma_multiply(0.7));
            crate::icons::draw(
                ui.painter(),
                egui::Rect::from_center_size(r.left_center() + egui::vec2(12.0, 0.0), egui::Vec2::splat(13.0)),
                if open { "down" } else { "right" },
                c,
                false,
            );
            ui.painter().text(r.left_center() + egui::vec2(23.0, 0.0), egui::Align2::LEFT_CENTER, tr(&g), crate::theme::strong(crate::theme::TEXT), c.ink);
            if resp.clicked() {
                ui.data_mut(|m| m.insert_persisted(group, !open));
            }
            if !open {
                continue;
            }
            for i in rows {
                let row = d.table().rows[i].clone();
                let value = ev.rows.get(i).cloned().unwrap_or(Ok(0.0));
                let (resp, change) = table_row(ui, 27.0, picked == row.name, |ui, r| {
                    let [a, b, v, t] = cells(r, widths);
                    let mut out: Option<(&str, String)> = None;
                    let edit = |ui: &mut Ui, r: egui::Rect, part: &'static str, source: &str, color| {
                        in_cell(ui, r, |ui| edit_box(ui, Id::unique(("param", i, part)), source, source, r.width() - 12.0, false, color))
                    };
                    match edit(ui, a, "name", &row.name, None) {
                        (_, Edit::Done(x)) => out = Some(("name", x)),
                        (r, _) if r.gained_focus() => out = Some(("pick", String::new())),
                        _ => {}
                    }
                    if row.yes_no {
                        in_cell(ui, b, |ui| {
                            ui.add_space(6.0);
                            let mut on = value.as_ref().is_ok_and(|x| *x != 0.0);
                            let label = if on { "Yes" } else { "No" };
                            if crate::widgets::check(ui, &mut on, label).changed() {
                                out = Some(("expr", if on { "Yes".into() } else { "No".into() }));
                            }
                        });
                    } else {
                        let bad = value.is_err().then_some(c.bad);
                        match edit(ui, b, "expr", &row.expr, bad) {
                            (r, _) if r.gained_focus() => out = Some(("pick", String::new())),
                            (_, Edit::Done(x)) => out = Some(("expr", x)),
                            // The box follows while a plain number is typed.
                            (_, Edit::Typing(x)) if x.trim().parse::<f64>().is_ok_and(|v| v > 0.0) => out = Some(("live", x)),
                            _ => {}
                        }
                    }
                    match &value {
                        Ok(x) if row.yes_no => cell_text(ui, v, if *x != 0.0 { "Yes" } else { "No" }, c.muted),
                        Ok(x) => cell_text(ui, v, &num(*x, 3), c.muted),
                        Err(e) => {
                            cell_text(ui, v, "Error", c.bad);
                            ui.interact(v, Id::unique(("param error", i)), egui::Sense::hover()).on_hover_text(tr(e));
                        }
                    }
                    if let (_, Edit::Done(x)) = edit(ui, t, "note", &row.note, Some(c.muted)) {
                        out = Some(("note", x));
                    }
                    out
                });
                if resp.clicked() {
                    picked = row.name.clone();
                }
                resp.context_menu(|ui| limits(d, i, ui));
                if let Some((what, x)) = change {
                    picked = row.name.clone();
                    if what != "pick" {
                        apply(app, d, i, what, x.trim());
                    }
                }
            }
        }
        if !ev.problems.is_empty() {
            Frame::new().inner_margin(Margin::same(10)).show(ui, |ui| {
                for p in ev.problems.iter().take(6) {
                    ui.label(egui::RichText::new(tr(p)).color(c.bad));
                }
            });
        }
    });
    ui.data_mut(|m| {
        m.insert_temp(hidden_id, all);
        m.insert_temp(picked_id, picked);
    });
}

fn apply(app: &mut App, d: &mut Doc, i: usize, what: &str, x: &str) {
    let id = d.active;
    let old = d.table().rows[i].name.clone();
    if what == "name" {
        let good = x.chars().next().is_some_and(char::is_alphabetic) && x.chars().all(|c| c.is_alphanumeric() || c == '_');
        if !good || (x != old && d.table().get(x).is_some()) {
            app.fail(format!("{x} can't be used as a name"));
            return;
        }
        d.change("Rename parameter", |p| rename(p, id, &old, x));
        return;
    }
    d.change_running("Change parameter", &format!("param {old}"), |p| {
        let r = &mut p.table_mut(id).rows[i];
        match what {
            "note" => r.note = x.into(),
            _ => r.expr = x.into(),
        }
    });
}

/// Smallest and largest value, and the group. Opens with a right click.
fn limits(d: &mut Doc, i: usize, ui: &mut Ui) {
    ui.set_min_width(220.0);
    let id = d.active;
    let row = d.table().rows[i].clone();
    for (label, part, text) in [("Group", 0, row.group), ("Smallest", 1, row.min), ("Largest", 2, row.max)] {
        ui.horizontal(|ui| {
            ui.add_sized([64.0, 22.0], egui::Label::new(tr(label)).halign(egui::Align::LEFT));
            if let (_, Edit::Done(x)) = edit_box(ui, Id::unique(("limit", i, part)), &text, &text, 130.0, true, None) {
                d.change("Change parameter", |p| {
                    let r = &mut p.table_mut(id).rows[i];
                    match part {
                        0 => r.group = x,
                        1 => r.min = x,
                        _ => r.max = x,
                    }
                });
            }
        });
    }
    let mut hidden = row.hidden;
    if crate::widgets::check(ui, &mut hidden, "Hide in the short list").changed() {
        d.change("Change parameter", |p| p.table_mut(id).rows[i].hidden = hidden);
    }
}

fn delete(app: &mut App, d: &mut Doc, name: &str) {
    let id = d.active;
    let used = d.table().rows.iter().any(|r| r.name != name && uses(&r.expr, name));
    if used {
        app.fail(format!("{name} is used in another formula"));
        return;
    }
    let before = d.root().map(|r| d.eval(r).problems.len()).unwrap_or(0);
    d.change("Delete parameter", |p| p.table_mut(id).rows.retain(|r| r.name != name));
    if d.root().map(|r| d.eval(r).problems.len()).unwrap_or(0) > before {
        d.undo();
        app.fail(format!("{name} is needed by a component"));
    }
}

fn uses(expr: &str, name: &str) -> bool {
    let mut v = vec![];
    if let Ok(e) = tayya_model::expr::Expr::parse(expr) {
        e.vars(&mut v);
    }
    v.iter().any(|x| x == name)
}

/// A formula with another name in place of one of its names.
fn replaced(text: &str, old: &str, new: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    for ch in text.chars().chain(['\0']) {
        if ch.is_alphanumeric() || ch == '_' {
            word.push(ch);
            continue;
        }
        out.push_str(if word == old { new } else { &word });
        word.clear();
        if ch != '\0' {
            out.push(ch);
        }
    }
    out
}

/// Gives a parameter another name, in every formula that uses it. Components keep their own
/// name for it and get a link to the new one.
fn rename(p: &mut tayya_model::Project, id: tayya_model::DrawingId, old: &str, new: &str) {
    let root = p.root_one_up(id).unwrap_or(id);
    let of_main = p.one_up(root).is_some_and(|o| o.own.is_none());
    let swap = |t: &str| replaced(t, old, new);
    // The other parts call the sizes of the main box by a longer name.
    let swap_main = |t: &str| replaced(t, &format!("{MAIN}{old}"), &format!("{MAIN}{new}"));
    for r in &mut p.table_mut(id).rows {
        if r.name == old {
            r.name = new.into();
        }
        (r.expr, r.min, r.max) = (swap(&r.expr), swap(&r.min), swap(&r.max));
    }
    let known: Vec<(String, bool)> =
        p.components.iter().filter_map(|(id, s)| Some((id.clone(), tayya_model::ComponentDef::parse(s).ok()?.params.iter().any(|x| x.name == old)))).collect();
    for d in &mut p.drawings {
        let tayya_model::DrawingKind::OneUp(one) = &mut d.kind else { continue };
        if let Some(own) = one.own.as_mut().filter(|_| of_main) {
            for r in &mut own.rows {
                (r.expr, r.min, r.max) = (swap_main(&r.expr), swap_main(&r.min), swap_main(&r.max));
            }
        }
        // The other parts have a parameter of the same name for themselves.
        if one.own.is_none() != of_main || !of_main && d.id != root {
            continue;
        }
        for i in &mut one.instances {
            for b in &mut i.binds {
                b.1 = swap(&b.1);
            }
            if known.iter().any(|k| k.0 == i.component && k.1) && !i.binds.iter().any(|b| b.0 == old) {
                i.binds.push((old.into(), new.into()));
            }
        }
        for r in &mut one.relations {
            if let Some(e) = r.expr_mut() {
                *e = swap(e);
            }
        }
        for o in &mut one.free {
            if let tayya_model::Geom::Dim(x) = &mut o.geom {
                x.label = swap(&x.label);
            }
        }
    }
    for r in &mut p.cost {
        r.expr = swap(&r.expr);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_renamed_parameter_keeps_the_box_the_same() {
        for code in ["A20.20.03.01", "FEFCO 0427"] {
            let d = tayya_library::designs().iter().find(|d| d.code == code).unwrap();
            let (mut p, id) = tayya_library::open_design(d, tayya_model::Material::default());
            let before = p.evaluate(id, &mut Default::default());
            for n in ["B", "H"] {
                rename(&mut p, id, n, &format!("{n}_new"));
            }
            let after = p.evaluate(id, &mut Default::default());
            assert!(after.problems.is_empty(), "{:?}", after.problems);
            assert_eq!(before.bbox(), after.bbox());
            assert_eq!(before.objects.len(), after.objects.len());
        }
    }
}
