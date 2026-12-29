//! Step 1: how big the box is and what it is made of.

use super::widgets::{fold_out, size_box, wide_button};
use super::{fact, heading, name_box, parts};
use crate::app::App;
use crate::dialogs::Dialog;
use crate::lang::tr;
use crate::theme::pal;
use crate::widgets::check;
use eframe::egui::{Id, RichText, Ui};
use tayya_model::{expr::show as num, Material, Param};

pub fn show(app: &mut App, ui: &mut Ui) {
    if parts::show(app, ui) {
        return;
    }
    app.with_doc(|_, d| name_box(ui, d));
    main_sizes(app, ui);
    heading(ui, "Board type");
    board(app, ui);
    let flat = app.with_doc(|_, d| {
        let id = d.active;
        d.eval(id).bbox()
    });
    if let Some(b) = flat.filter(|b| !b.is_empty()) {
        fact(ui, "Flat size", &format!("{} x {} mm", num(b.w(), 0), num(b.h(), 0)), false);
    }
    more_sizes(app, ui);
    ui.add_space(6.0);
    if wide_button(ui, "library", "Choose another box").clicked() {
        app.simple.home = true;
    }
    // Known by the code that the drawing got from the library.
    let code = app.doc().and_then(|d| Some(d.project.drawing(d.root()?)?.name.clone())).filter(|c| tayya_library::designs().iter().any(|d| d.code == *c));
    if let Some(code) = code {
        if wide_button(ui, "images", "Similar boxes in this size").clicked() {
            let now = app.doc().map(|d| (d.table().clone(), d.material().cloned().unwrap_or_default()));
            if let Some((sizes, board)) = now {
                app.browser.like(&code, sizes, board);
                app.simple.home = true;
            }
        }
    }
}

/// Length, width and height, and whatever else this box is made by.
fn main_sizes(app: &mut App, ui: &mut Ui) {
    let focus = app.simple.focus.take();
    app.with_doc(|_, d| {
        for i in rows(&d.table().rows, true) {
            param(ui, d, i, focus.as_deref());
        }
    });
}

fn more_sizes(app: &mut App, ui: &mut Ui) {
    let any = app.doc().is_some_and(|d| !rows(&d.table().rows, false).is_empty());
    if any && fold_out(ui, "Flaps and other sizes") {
        app.with_doc(|_, d| {
            for i in rows(&d.table().rows, false) {
                param(ui, d, i, None);
            }
        });
    }
}

/// The main sizes, or all the others that a person may want to change.
fn rows(all: &[Param], main: bool) -> Vec<usize> {
    let pick = |p: &Param| !p.hidden && !p.note.is_empty() && (p.group == "Main") == main;
    (0..all.len()).filter(|i| pick(&all[*i])).collect()
}

fn param(ui: &mut Ui, d: &mut crate::doc::Doc, i: usize, focus: Option<&str>) {
    let row = d.table().rows[i].clone();
    let root = d.root().unwrap_or(d.active);
    // A size that breaks its own limits, from an older file, still has to be there to be corrected.
    let v = match d.eval(root).rows.get(i) {
        Some(Ok(v)) => *v,
        _ => tayya_model::expr::eval(&row.expr, &tayya_model::expr::Values::default()).unwrap_or(0.0),
    };
    let set = |d: &mut crate::doc::Doc, text: String| {
        super::artwork::resize(d, "Change size", &format!("param {}", row.name), |p| p.table_mut(root).rows[i].expr = text)
    };
    if row.yes_no {
        let mut on = v != 0.0;
        if check(ui, &mut on, &row.note).changed() {
            set(d, if on { "Yes".into() } else { "No".into() });
        }
        return;
    }
    let unit = if row.note.to_lowercase().contains("angle") { "°" } else { "mm" };
    let unit = if row.note.to_lowercase().contains("number") { "" } else { unit };
    let id = Id::unique(("size", &row.name));
    if let Some(v) = size_box(ui, id, &row.note, v, unit, focus == Some(row.name.as_str())) {
        // While typing 150 the box passes 1 and 15. Sizes that can't be made are only told about.
        let said = refused(d, root, i, &num(v, 3));
        if said.is_none() {
            set(d, num(v, 3));
            keep_in_view(d);
        }
        ui.data_mut(|m| m.insert_temp(id.with("refused"), said.unwrap_or_default()));
    }
    if ui.memory(|m| m.has_focus(id)) {
        let said = ui.data(|m| m.get_temp::<String>(id.with("refused"))).unwrap_or_default();
        if !said.is_empty() {
            ui.label(RichText::new(tr(said)).size(crate::theme::TEXT).color(pal(ui).bad));
        }
    } else {
        ui.data_mut(|m| m.remove::<String>(id.with("refused")));
    }
}

/// Shows the whole box again when a new size makes it too big or too small for the window.
pub fn keep_in_view(d: &mut crate::doc::Doc) {
    let id = d.active;
    let b = d.eval(id).bbox();
    let r = crate::shell::last_canvas();
    let Some(v) = d.views.now.get(&id).copied().filter(|_| !b.is_empty() && r.width() > 60.0) else { return };
    let seen = crate::paint2d::Screen { rect: r, view: v, rear: false }.seen();
    let all_in = seen.contains(b.min) && seen.contains(b.max);
    let big_enough = b.w() > seen.w() * 0.35 || b.h() > seen.h() * 0.35;
    if !(all_in && big_enough) {
        d.views.now.remove(&id);
    }
}

/// Why the box can't be made with this text for a size, if it can't.
fn refused(d: &crate::doc::Doc, root: u32, i: usize, text: &str) -> Option<String> {
    let t = d.project.one_up(root)?.material.thickness;
    let outside = d.project.outside(root);
    let mut p = d.project.table(root).clone();
    let before = p.evaluate_with(t, &outside).1;
    p.rows[i].expr = text.into();
    let after = p.evaluate_with(t, &outside).1;
    let bad = after.iter().zip(&before).position(|(a, b)| a.is_err() && b.is_ok())?;
    let why = after[bad].as_ref().err()?;
    // The message starts with the short name of the size.
    let note = &p.rows[bad].note;
    Some(why.strip_prefix(p.rows[bad].name.as_str()).filter(|_| !note.is_empty()).map_or(why.clone(), |rest| format!("{note}{rest} mm")))
}

/// How a board is called in the list: what it is and how heavy or thick, not its trade code.
fn board_name(m: &Material) -> String {
    if m.base.starts_with("Folding") {
        format!("{} {}", tr(&m.kind), tr(format!("{} g", num(m.grammage, 0))))
    } else {
        format!("{}, {}", tr(&m.name), tr(format!("{} mm", num(m.real_thickness, 2))))
    }
}

fn board(app: &mut App, ui: &mut Ui) {
    let list = app.prefs.all_materials();
    let Some(now) = app.doc().and_then(|d| d.material().cloned()) else { return };
    let mut new = None;
    ui.spacing_mut().interact_size.y = 34.0;
    ui.spacing_mut().button_padding.x = 10.0;
    crate::widgets::combo("easy board")
        .width(ui.available_width())
        .height(420.0)
        .selected_text(RichText::new(board_name(&now)).size(crate::theme::LARGE))
        .show_ui(ui, |ui| {
            ui.set_min_width(280.0);
            let mut base = String::new();
            for m in list {
                if m.base != base {
                    base = m.base.clone();
                    ui.add_space(4.0);
                    ui.label(RichText::new(tr(&base)).size(crate::theme::NOTE).color(pal(ui).muted));
                }
                if ui.selectable_label(m.name == now.name, board_name(&m)).on_hover_text(tr(format!("{}   {}", m.name, m.kind))).clicked() {
                    new = Some(m);
                }
            }
            ui.separator();
            if ui.selectable_label(false, tr("Another thickness...")).clicked() {
                app.dialog = Some(Dialog::Material(now.clone()));
            }
        });
    if let Some(m) = new {
        app.prefs.last_material = Some(m.clone());
        app.with_doc(|_, d| {
            if let Some(root) = d.root() {
                d.change("Change board", |p| {
                    if let Some(o) = p.one_up_mut(root) {
                        o.material = m;
                    }
                });
            }
        });
    }
}
