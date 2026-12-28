//! What was clicked on the flat box: a part with its own sizes, or a line that was drawn.

use super::widgets::{choice, size_box};
use super::{heading, hint};
use crate::app::App;
use crate::command::Cmd;
use crate::doc::Doc;
use crate::lang::tr;
use crate::theme::pal;
use crate::widgets::check;
use eframe::egui::{Id, RichText, Ui};
use tayya_model::component::component_values;
use tayya_model::{expr::show as num, style as st, Code, Geom, Object, StyleId};

/// Shows what is selected instead of the whole box. False when nothing is.
pub fn show(app: &mut App, ui: &mut Ui) -> bool {
    if let Some(i) = app.simple.part {
        if back(ui) {
            app.simple.part = None;
        }
        let known = app.with_doc(|_, d| part(ui, d, i)).unwrap_or(false);
        if !known {
            app.simple.part = None;
        }
        return true;
    }
    let list = app.with_doc(|_, d| d.selected()).unwrap_or_default();
    if list.is_empty() {
        return false;
    }
    if back(ui) {
        app.with_doc(|_, d| d.sel.clear());
        return true;
    }
    drawn(app, ui, &list);
    true
}

fn back(ui: &mut Ui) -> bool {
    ui.add(eframe::egui::Button::new(tr("Back to the whole box")).min_size(eframe::egui::vec2(0.0, 28.0))).clicked()
}

/// Whether a part has sizes of its own. The sides of the box only follow its length and width.
pub fn has_sizes(d: &mut Doc, id: u32) -> bool {
    let name = d.project.one_up(d.active).and_then(|o| o.instances.iter().find(|i| i.id == id)).map(|i| i.component.clone());
    let Some(def) = name.and_then(|n| d.component(&n)) else { return false };
    let main = |n: &str| d.project.params.get(n).is_some_and(|r| r.group == "Main");
    def.params.iter().any(|p| shown(&def, p) && !main(&p.name))
}

/// Sizes that a person would want to change. Counters like "1 or 3" say how a part is built.
fn shown(def: &tayya_model::ComponentDef, p: &tayya_model::Param) -> bool {
    !p.hidden && !p.note.is_empty() && !def.uses_gaps(&p.expr) && !p.note.contains("1 or ")
}

/// Sizes of one part of the box. They change only this part.
fn part(ui: &mut Ui, d: &mut Doc, id: u32) -> bool {
    let root = d.active;
    let Some(inst) = d.project.one_up(root).and_then(|o| o.instances.iter().find(|i| i.id == id)).cloned() else { return false };
    let Some(def) = d.component(&inst.component) else { return false };
    heading(ui, &def.title);
    let ev = d.eval(root);
    let gaps = ev.gaps.get(&id).cloned().unwrap_or_default();
    let now = component_values(&def, &ev.values, &inst.binds, &gaps);
    let mut new: Option<(String, String)> = None;
    let mut any = false;
    for p in def.params.iter().filter(|p| shown(&def, p)) {
        let Some(v) = now.get(&p.name).copied() else { continue };
        // The three sizes of the box itself belong to the whole box.
        if d.project.params.get(&p.name).is_some_and(|r| r.group == "Main") {
            continue;
        }
        any = true;
        if p.yes_no {
            let mut on = v != 0.0;
            if check(ui, &mut on, &p.note).changed() {
                new = Some((p.name.clone(), if on { "Yes".into() } else { "No".into() }));
            }
            continue;
        }
        let unit = if p.note.to_lowercase().contains("angle") { "°" } else { "mm" };
        if let Some(v) = size_box(ui, Id::unique(("part size", id, &p.name)), &p.note, v, unit, false) {
            new = Some((p.name.clone(), num(v, 3)));
        }
    }
    if !any {
        hint(ui, "This part follows the size of the box.");
    }
    if let Some((name, text)) = new {
        super::artwork::resize(d, "Change part", &format!("part {id} {name}"), |p| {
            let Some(i) = p.one_up_mut(root).and_then(|o| o.instances.iter_mut().find(|i| i.id == id)) else { return };
            match i.binds.iter_mut().find(|b| b.0 == name) {
                Some(b) => b.1 = text,
                None => i.binds.push((name, text)),
            }
        });
        super::size::keep_in_view(d);
        return true;
    }
    if inst.binds.is_empty() {
        return true;
    }
    // Some parts come with formulas of their own.
    let usual = tayya_library::designs().iter().find(|x| d.project.drawing(root).is_some_and(|o| o.name == x.code)).and_then(|x| {
        let (p, id0) = tayya_library::open_design(x, d.material()?.clone());
        p.one_up(id0)?.instances.iter().find(|i| i.id == id).map(|i| i.binds.clone())
    });
    if usual.as_ref() != Some(&inst.binds) && ui.button(tr("Back to the usual sizes")).clicked() {
        d.change("Back to the usual sizes", |p| {
            if let Some(i) = p.one_up_mut(root).and_then(|o| o.instances.iter_mut().find(|i| i.id == id)) {
                i.binds = usual.unwrap_or_default();
            }
        });
    }
    true
}

const KINDS: [(StyleId, &str); 4] = [(st::CUTTING, "Cut"), (st::CREASING, "Crease"), (st::PERFORATING, "Tear line"), (st::HALF_CUTTING, "Half cut")];

/// The kinds of lines that people draw. Gives the one that was chosen.
pub fn line_kinds(ui: &mut Ui, d: &Doc, now: StyleId) -> Option<StyleId> {
    let dark = ui.visuals().dark_mode;
    let mut out = None;
    for (id, name) in KINDS {
        let c = pal(ui);
        let g = crate::rtl::line(ui.painter(), &tr(name), eframe::egui::FontId::proportional(crate::theme::TEXT), c.ink);
        let (r, resp) = ui.allocate_exact_size(eframe::egui::vec2(g.size().x + 44.0, 28.0), eframe::egui::Sense::click());
        if id == now || resp.hovered() {
            ui.painter().rect_filled(r, 6.0, if id == now { c.accent_soft } else { c.hover });
        }
        let line = eframe::egui::Rect::from_min_size(r.min + eframe::egui::vec2(8.0, 0.0), eframe::egui::vec2(20.0, r.height()));
        crate::shell::line_sample(ui, line, d.project.style(id), dark);
        ui.painter().galley(eframe::egui::pos2(r.left() + 34.0, r.center().y - g.size().y / 2.0), g, c.ink);
        resp.widget_info(|| eframe::egui::WidgetInfo::selected(eframe::egui::Role::Button, true, id == now, name));
        if resp.clicked() {
            out = Some(id);
        }
    }
    out
}

/// Lines and shapes that were drawn by hand.
fn drawn(app: &mut App, ui: &mut Ui, list: &[Object]) {
    let one = if let [o] = list { Some(o) } else { None };
    let name = match one.map(|o| &o.geom) {
        Some(Geom::Curve(k)) if k.is_closed() => "Circle",
        Some(Geom::Curve(tayya_geom::Curve::Line { .. })) => "Line",
        Some(Geom::Curve(_)) => "Curve",
        Some(Geom::Text { .. }) => "Text",
        Some(Geom::Picture(_)) => "Picture",
        Some(Geom::Code(k)) => super::code_name(k.kind),
        _ => "Selected objects",
    };
    heading(ui, name);
    if let Some(Geom::Text { height, text, .. }) = one.map(|o| &o.geom) {
        text_fields(app, ui, list[0].id, text, *height);
    }
    if let Some(Geom::Code(k)) = one.map(|o| &o.geom) {
        code_fields(app, ui, list[0].id, k);
    }
    if list.iter().all(|o| matches!(o.geom, Geom::Curve(_))) {
        let now = KINDS.iter().position(|k| list.iter().all(|o| o.style == k.0)).unwrap_or(9);
        if let Some(i) = choice(ui, &KINDS.map(|k| k.1), now) {
            app.with_doc(|_, d| {
                let sel = d.sel.clone();
                d.restyle(&sel, KINDS[i].0);
            });
        }
    }
    if ui.button(tr("Delete")).clicked() {
        app.queue.push(Cmd::Delete);
    }
}

/// The text of a barcode, a QR code or braille, and its size.
pub fn code_fields(app: &mut App, ui: &mut Ui, id: tayya_model::ObjId, k: &Code) {
    let mut t = k.data.clone();
    let font = eframe::egui::FontId::proportional(crate::theme::LARGE);
    let mut order = crate::rtl::layouter(font, pal(ui).ink);
    let r = crate::theme::field(ui, |ui| {
        let edit = if k.is_braille() { eframe::egui::TextEdit::multiline(&mut t).desired_rows(2) } else { eframe::egui::TextEdit::singleline(&mut t) };
        let edit = edit.layouter(&mut order).margin(eframe::egui::Margin::symmetric(10, 8)).desired_width(f32::INFINITY);
        crate::rtl::edit(ui, Id::unique(("code of", id)), &k.data, edit)
    });
    for f in app.with_doc(|_, d| crate::dialogs::small::codes(d)).into_iter().flatten().filter(|f| f.objects.contains(&id)) {
        ui.label(RichText::new(tr(f.text)).color(pal(ui).bad));
    }
    // The dots of braille have one right size.
    let w = if k.is_braille() { None } else { size_box(ui, Id::unique(("code width", id)), "Width", k.size, "mm", false) };
    if r.changed() || w.is_some() {
        app.with_doc(|_, d| {
            let root = d.active;
            d.change_typed("Change code", &format!("code {id}"), |p| {
                let Some(o) = p.one_up_mut(root).and_then(|o| o.free.iter_mut().find(|o| o.id == id)) else { return };
                if let Geom::Code(k) = &mut o.geom {
                    k.data = t;
                    k.size = w.unwrap_or(k.size).max(3.0_f64.min(k.size));
                }
            });
        });
    }
}

pub fn text_fields(app: &mut App, ui: &mut Ui, id: tayya_model::ObjId, text: &str, height: f64) {
    let mut t = text.to_string();
    let font = eframe::egui::FontId::proportional(crate::theme::LARGE);
    let mut order = crate::rtl::layouter(font, pal(ui).ink);
    let r = crate::theme::field(ui, |ui| {
        let edit = eframe::egui::TextEdit::singleline(&mut t).layouter(&mut order);
        let edit = edit.margin(eframe::egui::Margin::symmetric(10, 8)).desired_width(f32::INFINITY);
        crate::rtl::edit(ui, Id::unique(("text of", id)), text, edit)
    });
    let h = size_box(ui, Id::unique(("text height", id)), "Height", height, "mm", false);
    if r.changed() || h.is_some() {
        app.with_doc(|_, d| {
            let root = d.active;
            d.change_typed("Change text", &format!("text {id}"), |p| {
                let Some(o) = p.one_up_mut(root).and_then(|o| o.free.iter_mut().find(|o| o.id == id)) else { return };
                if let Geom::Text { text, height, .. } = &mut o.geom {
                    *text = t;
                    *height = h.unwrap_or(*height);
                }
            });
        });
    }
}
