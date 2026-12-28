//! Drawings of the project, how they hang together, and the layers.

use crate::app::App;
use crate::command::Cmd;
use crate::lang::tr;
use crate::menus::menu_item;
use crate::shell::{drawing_menu, kind_icon};
use crate::theme::pal;
use crate::widgets::{icon_button, list_row, section};
use eframe::egui::{self, Frame, Margin, Ui};
use tayya_model::{Drawing, Layer};

pub fn show(app: &mut App, ui: &mut Ui) {
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        Frame::new().inner_margin(Margin::symmetric(8, 6)).show(ui, |ui| {
            let new = ui.add(egui::Button::new(tr("New drawing")).right_text("").min_size(egui::vec2(124.0, 26.0)));
            crate::toolbar::chevron(ui, egui::Rect::from_center_size(new.rect.right_center() - egui::vec2(13.0, 0.0), egui::Vec2::splat(12.0)), pal(ui).muted);
            egui::Popup::menu(&new).show(|ui| {
                for c in [Cmd::New3D, Cmd::NewLayout, Cmd::NewDieboard, Cmd::NewStripping, Cmd::NewVarnish, Cmd::NewCounterplate, Cmd::NewCam, Cmd::NewPrint] {
                    if menu_item(ui, app, c, true, None).clicked() {
                        app.queue.push(c);
                    }
                }
            });
            section(ui, "Drawings");
            let Some(d) = app.doc() else { return };
            let (list, active) = (d.project.drawings.clone(), d.active);
            let roots: Vec<&Drawing> = list.iter().filter(|x| x.kind.source().is_none()).collect();
            for r in roots {
                branch(app, ui, &list, r, active, 0);
            }
            ui.add_space(10.0);
            section(ui, "Layers");
            layers(app, ui);
        });
    });
}

/// A drawing with everything that was made from it below it.
fn branch(app: &mut App, ui: &mut Ui, list: &[Drawing], x: &Drawing, active: u32, depth: usize) {
    let r = list_row(ui, &x.name, kind_icon(&x.kind), x.id == active, depth as f32 * 18.0);
    if r.clicked() {
        app.go_to_drawing(x.id);
    }
    drawing_menu(app, &r, x.id, &x.name);
    if depth < 8 {
        for y in list.iter().filter(|y| y.kind.source() == Some(x.id)) {
            branch(app, ui, list, y, active, depth + 1);
        }
    }
}

fn layers(app: &mut App, ui: &mut Ui) {
    let c = pal(ui);
    let Some(d) = app.doc_mut() else { return };
    for l in Layer::ALL {
        let (hidden, locked) = (d.project.hidden_layers.contains(&l), d.project.locked_layers.contains(&l));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let flip = |v: &mut Vec<Layer>| if v.contains(&l) { v.retain(|x| *x != l) } else { v.push(l) };
            if icon_button(ui, if hidden { "eye-off" } else { "eye" }, 22.0, false, if hidden { "Show" } else { "Hide" }).clicked() {
                d.change("Show layer", |p| flip(&mut p.hidden_layers));
            }
            if icon_button(ui, if locked { "lock" } else { "unlock" }, 22.0, false, if locked { "Unlock" } else { "Lock, so it can't be selected" }).clicked() {
                d.change("Lock layer", |p| flip(&mut p.locked_layers));
            }
            ui.add_space(4.0);
            ui.label(egui::RichText::new(tr(l.label())).color(if hidden { c.muted } else { c.ink }));
        });
    }
}
