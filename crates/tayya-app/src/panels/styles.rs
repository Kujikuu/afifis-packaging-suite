//! Line styles: how they look and which tool makes them.

use crate::doc::Doc;
use crate::lang::tr;
use crate::shell::line_sample;
use crate::theme::pal;
use crate::widgets::{edit_box, icon_button, number, section, Edit};
use eframe::egui::{self, pos2, vec2, Align2, FontId, Frame, Id, Margin, Panel, Rect, Sense, Ui, Vec2};
use tayya_model::{Process, Style, StyleId};

pub fn show(d: &mut Doc, ui: &mut Ui) {
    let c = pal(ui);
    let dark = ui.visuals().dark_mode;
    Panel::bottom("style details").resizable(true).default_size(286.0).frame(Frame::new().fill(c.panel)).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            Frame::new().inner_margin(Margin::symmetric(12, 6)).show(ui, |ui| details(d, ui));
        });
    });
    Frame::new().inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if icon_button(ui, "add", 26.0, false, "New style from this one").clicked() {
                let id = d.project.new_style_id();
                let mut s = d.project.style(d.style).clone();
                (s.id, s.name, s.system, s.parent) = (id, format!("{} copy", s.name), false, Some(d.style));
                d.change("New style", |p| p.styles.push(s));
                d.style = id;
            }
            let own = !d.project.style(d.style).system;
            ui.add_enabled_ui(own, |ui| {
                if icon_button(ui, "delete", 26.0, false, "Delete style").clicked() {
                    delete(d);
                }
            });
        });
    });
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let list: Vec<Style> = d.project.styles.clone();
        for s in &list {
            // Styles made from another one stand a step to the right.
            let indent = if s.parent.is_some() { 16.0 } else { 0.0 };
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 27.0), Sense::click());
            if s.id == d.style || resp.hovered() {
                ui.painter().rect_filled(r, 0.0, if s.id == d.style { c.accent_soft } else { c.hover.gamma_multiply(0.6) });
            }
            let eye = Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), Vec2::splat(20.0));
            crate::icons::draw(ui.painter(), eye.shrink(2.0), if s.visible { "eye" } else { "eye-off" }, c, !s.visible);
            line_sample(ui, Rect::from_min_size(pos2(r.left() + 38.0 + indent, r.top()), vec2(34.0, r.height())), s, dark);
            ui.painter().text(
                pos2(r.left() + 82.0 + indent, r.center().y),
                Align2::LEFT_CENTER,
                tr(&s.name),
                FontId::proportional(crate::theme::TEXT),
                if s.visible { c.ink } else { c.muted },
            );
            if ui.interact(eye, Id::unique(("eye", s.id)), Sense::click()).on_hover_text(tr("Show or hide")).clicked() {
                edit(d, "Show style", s.id, |s| s.visible = !s.visible);
            } else if resp.clicked() {
                d.style = s.id;
            }
        }
    });
}

fn edit(d: &mut Doc, what: &str, id: StyleId, f: impl FnOnce(&mut Style)) {
    d.change_running(what, &format!("style {id} {what}"), |p| {
        if let Some(s) = p.styles.iter_mut().find(|s| s.id == id) {
            f(s);
        }
    });
}

/// Objects of a deleted style go back to the one it came from.
fn delete(d: &mut Doc) {
    let id = d.style;
    let to = d.project.style(id).parent.unwrap_or(tayya_model::style::CUTTING);
    d.change("Delete style", |p| {
        p.styles.retain(|s| s.id != id);
        for x in &mut p.drawings {
            if let tayya_model::DrawingKind::OneUp(o) = &mut x.kind {
                o.free.iter_mut().filter(|o| o.style == id).for_each(|o| o.style = to);
                o.restyled.values_mut().filter(|s| **s == id).for_each(|s| *s = to);
            }
        }
        p.styles.iter_mut().filter(|s| s.parent == Some(id)).for_each(|s| s.parent = Some(to));
    });
    d.style = to;
}

fn details(d: &mut Doc, ui: &mut Ui) {
    let s = d.project.style(d.style).clone();
    let id = s.id;
    if let (_, Edit::Done(t)) = {
        section(ui, "Name");
        edit_box(ui, Id::unique(("style name", id)), &s.name, &s.name, ui.available_width() - 12.0, true, None)
    } {
        edit(d, "Rename style", id, |s| s.name = t);
    }
    ui.add_space(6.0);
    egui::Grid::new("style").num_columns(2).spacing([14.0, 7.0]).show(ui, |ui| {
        ui.label(tr("Colour"));
        let mut c = s.color;
        if ui.color_edit_button_srgb(&mut c).changed() {
            edit(d, "Style colour", id, |s| s.color = c);
        }
        ui.end_row();
        ui.label(tr("Width on screen"));
        let mut w = s.weight;
        if crate::theme::slider(ui, egui::Slider::new(&mut w, 0.5..=5.0).step_by(0.1)).changed() {
            edit(d, "Style width", id, |s| s.weight = w);
        }
        ui.end_row();
        ui.label(tr("Line"));
        const LINES: &[(&str, &[f32])] =
            &[("Solid", &[]), ("Dashed", &[8.0, 4.0]), ("Short dashes", &[4.0, 3.0]), ("Dash dot", &[8.0, 4.0, 2.0, 4.0]), ("Dotted", &[1.5, 3.0])];
        let name = LINES.iter().find(|l| l.1 == s.pattern.as_slice()).map_or("Own", |l| l.0);
        crate::widgets::combo("line kind").selected_text(tr(name)).show_ui(ui, |ui| {
            for (n, p) in LINES {
                if ui.selectable_label(*n == name, tr(*n)).clicked() {
                    edit(d, "Style line", id, |s| s.pattern = p.to_vec());
                }
            }
        });
        ui.end_row();
        ui.label(tr("Made with"));
        crate::widgets::combo("process").selected_text(tr(s.process.label())).show_ui(ui, |ui| {
            for p in Process::ALL {
                if ui.selectable_label(p == s.process, tr(p.label())).clicked() {
                    edit(d, "Style tool", id, |s| s.process = p);
                }
            }
        });
        ui.end_row();
        ui.label(tr("Rule thickness"));
        ui.horizontal(|ui| {
            let mut v = s.rule_pt;
            if number(ui, "pt", &mut v, 50.0) {
                edit(d, "Style rule", id, |s| s.rule_pt = v.clamp(0.1, 20.0));
            }
            crate::widgets::note(ui, &format!("pt, {} mm", tayya_model::expr::show(s.rule_pt * 0.3528, 2)));
        });
        ui.end_row();
        if matches!(s.process, Process::Perforate | Process::CutCrease | Process::Nick) {
            ui.label(tr("Cut length"));
            let mut v = s.cut_len;
            if number(ui, "cut", &mut v, 50.0) {
                edit(d, "Style cut length", id, |s| s.cut_len = v.max(0.05));
            }
            ui.end_row();
            if s.process != Process::Nick {
                ui.label(tr("Gap length"));
                let mut v = s.gap_len;
                if number(ui, "gap", &mut v, 50.0) {
                    edit(d, "Style gap length", id, |s| s.gap_len = v.max(0.05));
                }
                ui.end_row();
            }
        }
    });
}
