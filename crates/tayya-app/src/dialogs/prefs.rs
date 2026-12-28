//! Preferences: general settings, drawing, boards, sheets and shortcuts.

use super::{above_buttons, buttons, window};
use crate::app::App;
use crate::command::{Cmd, Keys};
use crate::lang::tr;
use crate::theme::{self, pal};
use crate::widgets::{edit_box, icon_button, list_row, note, number, primary, section, Edit};
use eframe::egui::{self, vec2, Frame, Id, Margin, Panel, ScrollArea, TextEdit, Ui};
use tayya_model::{expr::show as num, Sheet};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    General,
    Drawing,
    Boards,
    Sheets,
    Shortcuts,
}

pub fn show(app: &mut App, ctx: &egui::Context, page: &mut Page) -> bool {
    window(ctx, "Preferences", vec2(780.0, 560.0), |ui| {
        above_buttons(ui, |ui| {
            Panel::left("pages").exact_size(170.0).resizable(false).frame(Frame::new().inner_margin(Margin::symmetric(10, 8))).show(ui, |ui| {
                for (p, n) in [
                    (Page::General, "General"),
                    (Page::Drawing, "Drawing"),
                    (Page::Boards, "My boards"),
                    (Page::Sheets, "My sheets"),
                    (Page::Shortcuts, "Shortcuts"),
                ] {
                    if list_row(ui, n, "", *page == p, 0.0).clicked() {
                        *page = p;
                    }
                }
            });
            egui::CentralPanel::default().frame(Frame::new().inner_margin(Margin { left: 16, right: 8, top: 4, bottom: 4 })).show(ui, |ui| match page {
                Page::General => general(app, ctx, ui),
                Page::Drawing => drawing(app, ui),
                Page::Boards => boards(app, ui),
                Page::Sheets => sheets(app, ui),
                Page::Shortcuts => shortcuts(app, ui),
            });
        });
        buttons(ui, |ui| !primary(ui, "Close").clicked())
    })
}

fn line<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    note(ui, label);
    let r = ui.horizontal(add).inner;
    ui.end_row();
    r
}
fn grid(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::Grid::new(id).num_columns(2).spacing([14.0, 8.0]).min_col_width(150.0).show(ui, add);
}

fn general(app: &mut App, ctx: &egui::Context, ui: &mut Ui) {
    section(ui, "Appearance");
    grid(ui, "look", |ui| {
        line(ui, "Language", |ui| {
            for (arabic, n) in [(false, "English"), (true, "العربية")] {
                if ui.selectable_label(app.prefs.arabic == arabic, n).clicked() {
                    app.prefs.arabic = arabic;
                    crate::lang::set_arabic(arabic);
                }
            }
        });
        line(ui, "Colours", |ui| {
            for (d, n) in [(false, "Light"), (true, "Dark")] {
                if ui.selectable_label(app.prefs.dark == d, tr(n)).clicked() && app.prefs.dark != d {
                    app.prefs.dark = d;
                    theme::apply(ctx, d);
                }
            }
        });
        line(ui, "Size of the interface", |ui| {
            for k in [0.9, 1.0, 1.1, 1.25, 1.5] {
                if ui.selectable_label((ctx.zoom_factor() - k).abs() < 0.01, tr(format!("{:.0}%", k * 100.0))).clicked() {
                    app.prefs.ui_scale = k;
                    ctx.set_zoom_factor(k);
                }
            }
        });
    });
    section(ui, "Safety");
    grid(ui, "safety", |ui| {
        line(ui, "Automatic save every", |ui| {
            let mut v = f64::from(app.prefs.autosave);
            if number(ui, "auto", &mut v, 50.0) {
                app.prefs.autosave = v.clamp(0.0, 120.0) as u32;
            }
            note(ui, "minutes, 0 turns it off");
        });
        line(ui, "Steps to undo", |ui| {
            let mut v = app.prefs.undo_limit as f64;
            if number(ui, "undo", &mut v, 50.0) {
                app.prefs.undo_limit = v.clamp(5.0, 1000.0) as usize;
            }
        });
    });
    section(ui, "For new projects");
    grid(ui, "about me", |ui| {
        for (n, i) in [("Company", 0), ("Author", 1)] {
            line(ui, n, |ui| {
                let t = if i == 0 { &mut app.prefs.company } else { &mut app.prefs.author };
                let mut order = crate::rtl::layouter(egui::FontId::proportional(theme::TEXT), pal(ui).ink);
                let now = t.clone();
                let edit = TextEdit::singleline(t).layouter(&mut order).desired_width(240.0).margin(Margin::symmetric(6, 4));
                crate::theme::field(ui, |ui| crate::rtl::edit(ui, Id::unique(("me", i)), &now, edit));
            });
        }
    });
}

fn drawing(app: &mut App, ui: &mut Ui) {
    let p = &mut app.prefs;
    section(ui, "Grid and snapping");
    crate::widgets::check(ui, &mut p.snap, "Snap to ends, middles, centers and crossings");
    crate::widgets::check(ui, &mut p.grid, "Show the grid");
    crate::widgets::check(ui, &mut p.snap_grid, "Snap to the grid");
    ui.horizontal(|ui| {
        note(ui, "Grid step");
        number(ui, "grid", &mut p.grid_step, 56.0);
        note(ui, "mm");
        p.grid_step = p.grid_step.clamp(0.1, 1000.0);
    });
    section(ui, "Shown on flat drawings");
    crate::widgets::check(ui, &mut p.axes, "Axes");
    crate::widgets::check(ui, &mut p.points, "Control points of components");
    section(ui, "Layouts");
    ui.horizontal(|ui| {
        note(ui, "Usual gap between boxes");
        number(ui, "gap", &mut p.gap, 56.0);
        note(ui, "mm");
        p.gap = p.gap.clamp(0.0, 200.0);
    });
}

fn boards(app: &mut App, ui: &mut Ui) {
    note(ui, "Boards added here come before the built-in ones. Open Material in the File menu to add the board of a project.");
    ui.add_space(6.0);
    let mut gone = None;
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        for (i, m) in app.prefs.materials.iter().enumerate() {
            ui.horizontal(|ui| {
                if icon_button(ui, "delete", 24.0, false, "Remove").clicked() {
                    gone = Some(i);
                }
                ui.label(tr(&m.name));
                note(ui, &format!("{}, {} mm, {} g/m²", m.base, num(m.thickness, 2), num(m.grammage, 0)));
            });
        }
    });
    if let Some(i) = gone {
        app.prefs.materials.remove(i);
    }
}

fn sheets(app: &mut App, ui: &mut Ui) {
    if ui.button(tr("Add sheet")).clicked() {
        app.prefs.sheets.push(Sheet { name: format!("My sheet {}", app.prefs.sheets.len() + 1), ..Default::default() });
    }
    ui.add_space(6.0);
    let mut gone = None;
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        for (i, s) in app.prefs.sheets.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                if icon_button(ui, "delete", 24.0, false, "Remove").clicked() {
                    gone = Some(i);
                }
                if let (_, Edit::Done(t)) = edit_box(ui, Id::unique(("sheet name", i)), &s.name, &s.name, 140.0, true, None) {
                    s.name = t;
                }
                number(ui, ("w", i), &mut s.w, 56.0);
                note(ui, "×");
                number(ui, ("h", i), &mut s.h, 56.0);
                note(ui, "mm, gripper");
                number(ui, ("g", i), &mut s.margins[0], 40.0);
                (s.w, s.h) = (s.w.clamp(20.0, 10_000.0), s.h.clamp(20.0, 10_000.0));
            });
        }
    });
    if let Some(i) = gone {
        app.prefs.sheets.remove(i);
    }
}

fn shortcuts(app: &mut App, ui: &mut Ui) {
    let c = pal(ui);
    let id = Id::unique("find shortcut");
    let mut find = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    ui.horizontal(|ui| {
        let edit = TextEdit::singleline(&mut find).id(id.with("box")).hint_text(tr("Search")).desired_width(260.0).margin(Margin::symmetric(8, 5));
        crate::theme::field(ui, |ui| ui.add(edit));
        if !app.prefs.keys.is_empty() && ui.button(tr("Back to the original ones")).clicked() {
            app.prefs.keys.clear();
        }
    });
    note(ui, &Keys::show("Ctrl+D L means: hold Ctrl and press D, then L. Click a shortcut to change it."));
    ui.add_space(4.0);
    let words = find.to_lowercase();
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for cmd in Cmd::ALL {
            let label = cmd.label().trim_end_matches("...");
            if !label.to_lowercase().contains(&words) {
                continue;
            }
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(20.0, 24.0), egui::Sense::hover());
                crate::icons::draw(ui.painter(), r.shrink2(vec2(1.0, 3.0)), cmd.icon(), c, false);
                let (t, _) = ui.allocate_exact_size(vec2(270.0, 24.0), egui::Sense::hover());
                crate::widgets::cell_text(ui, t, label, c.ink);
                let now = app.prefs.keys(*cmd).to_string();
                if let (_, Edit::Done(t)) =
                    edit_box(ui, Id::unique(("keys", cmd)), &now, &Keys::show(&now), 150.0, false, app.prefs.keys.contains_key(cmd).then_some(c.accent))
                {
                    set_keys(app, *cmd, t.trim());
                }
            });
        }
    });
    ui.data_mut(|d| d.insert_temp(id, find));
}

fn set_keys(app: &mut App, cmd: Cmd, text: &str) {
    if text.is_empty() {
        app.prefs.keys.insert(cmd, String::new());
        return;
    }
    let text = text.replace("Cmd", "Ctrl");
    let Some(k) = Keys::parse(&text) else {
        app.fail("Write a shortcut like Ctrl+D L");
        return;
    };
    let clash = Cmd::ALL.iter().find(|o| {
        **o != cmd
            && Keys::parse(app.prefs.keys(**o))
                .is_some_and(|x| x.ctrl == k.ctrl && x.alt == k.alt && x.shift == k.shift && (x.list.starts_with(&k.list) || k.list.starts_with(&x.list)))
    });
    match clash {
        Some(o) => app.fail(format!("{text} belongs to {}", o.label().trim_end_matches("..."))),
        None if text == cmd.usual_keys() => drop(app.prefs.keys.remove(&cmd)),
        None => drop(app.prefs.keys.insert(cmd, text)),
    }
}
