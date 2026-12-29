//! Rolls of board, and what the press or the die cutter takes. Both change which sheets are offered.

use super::widgets::size_box;
use super::{heading, hint};
use crate::app::App;
use crate::lang::tr;
use crate::widgets::icon_button;
use eframe::egui::{Id, Ui};
use tayya_model::{Machine, Sheet};

pub fn show(app: &mut App, ui: &mut Ui) {
    heading(ui, "Board from a roll");
    rolls(app, ui);
    heading(ui, "Machine");
    machine(app, ui);
}

fn rolls(app: &mut App, ui: &mut Ui) {
    let mut gone = None;
    for (i, s) in app.prefs.sheets.iter_mut().enumerate() {
        let Some(mut r) = s.roll else { continue };
        ui.horizontal(|ui| {
            ui.label(tr(&s.name));
            if icon_button(ui, "delete", 26.0, false, "Remove").clicked() {
                gone = Some(i);
            }
        });
        let mut new = r;
        for (k, (name, v)) in [("Roll width", &mut new.width), ("Shortest cut", &mut new.shortest), ("Longest cut", &mut new.longest)].into_iter().enumerate() {
            *v = size_box(ui, Id::unique(("roll", i, k)), name, *v, "mm", false).unwrap_or(*v).clamp(50.0, 10_000.0);
        }
        if new != r {
            // The name follows the width, as long as nobody gave it another one.
            if s.name == name_of(r.width) {
                s.name = name_of(new.width);
            }
            new.longest = new.longest.max(new.shortest);
            r = new;
            *s = Sheet::from_roll(&s.name, r, s.margins);
        }
    }
    if let Some(i) = gone {
        app.prefs.sheets.remove(i);
    }
    if app.prefs.sheets.iter().all(|s| s.roll.is_none()) {
        hint(ui, "The board is cut as short as the boxes allow, so less is wasted.");
    }
    if ui.button(tr("Add a roll")).clicked() {
        let mut s = tayya_library::roll();
        // Another one gets a name of its own.
        while app.prefs.sheets.iter().any(|o| o.name == s.name) {
            let mut r = s.roll.unwrap();
            r.width += 100.0;
            s = Sheet::from_roll(&name_of(r.width), r, s.margins);
        }
        app.prefs.sheets.push(s);
    }
}

fn name_of(width: f64) -> String {
    format!("Roll {}", tayya_model::expr::show(width, 0))
}

fn machine(app: &mut App, ui: &mut Ui) {
    let now = app.doc().and_then(|d| d.project.machine.clone());
    let any = "Any machine";
    let mut new = now.clone();
    crate::widgets::combo("machine").width(ui.available_width()).selected_text(tr(now.as_ref().map_or(any, |m| &m.name))).show_ui(ui, |ui| {
        ui.selectable_value(&mut new, None, tr(any));
        for m in app.prefs.all_machines() {
            let name = tr(&m.name);
            ui.selectable_value(&mut new, Some(m), name);
        }
    });
    if let Some(m) = &mut new {
        for (i, name, side) in
            [(0, "Largest sheet, width", true), (1, "Largest sheet, depth", true), (0, "Smallest sheet, width", false), (1, "Smallest sheet, depth", false)]
        {
            let v = if side { &mut m.most[i] } else { &mut m.least[i] };
            *v = size_box(ui, Id::unique(("machine", i, side)), name, *v, "mm", false).unwrap_or(*v).clamp(10.0, 10_000.0);
        }
        hint(ui, "These are usual limits. Type those of your own machine once.");
    }
    if new != now {
        keep(app, new);
    }
}

/// For this box and the next ones. Limits that were typed stay with the machine.
fn keep(app: &mut App, new: Option<Machine>) {
    if let Some(m) = &new {
        app.prefs.machines.retain(|o| o.name != m.name);
        if !tayya_library::machines().contains(m) {
            app.prefs.machines.push(m.clone());
        }
    }
    app.prefs.machine = new.clone();
    app.with_doc(|_, d| d.change_typed("Machine", "machine", |p| p.machine = new));
}
