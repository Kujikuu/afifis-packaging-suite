//! Another box or part for the open box: a tray, a divider, a header, or the boxes that a carton holds.

use super::{above_buttons, buttons, window, Dialog};
use crate::app::App;
use crate::doc::Doc;
use crate::gallery::Browser;
use crate::lang::tr;
use crate::theme::{self, pal};
use crate::thumbs::Source;
use crate::view3d::edit_model;
use crate::widgets::plain;
use eframe::egui::{self, vec2, Frame, Margin, Panel, RichText, ScrollArea};
use tayya_fold::goods;
use tayya_model::goods::{Goods, Shape, Spot};
use tayya_model::{DrawingId, Project};

pub struct AddPart {
    browser: Browser,
}

impl AddPart {
    pub fn open(app: &mut App) {
        app.dialog = Some(Dialog::Part(Box::new(AddPart { browser: Browser::at("Dividers and inserts") })));
    }

    pub fn show(&mut self, app: &mut App, ctx: &egui::Context) -> bool {
        window(ctx, "Another box or part", vec2(1080.0, 720.0), |ui| {
            let mut taken = None;
            above_buttons(ui, |ui| {
                Panel::left("part uses")
                    .exact_size(232.0)
                    .resizable(false)
                    .frame(Frame::new().fill(pal(ui).chrome).inner_margin(Margin::symmetric(12, 14)))
                    .show(ui, |ui| ScrollArea::vertical().show(ui, |ui| self.browser.uses(ui)));
                egui::CentralPanel::default().frame(Frame::new().inner_margin(Margin { left: 18, right: 8, top: 14, bottom: 0 })).show(ui, |ui| {
                    self.browser.search_box(ui, 380.0, "Describe it: perfume bottle, 12 cm high");
                    ui.add_space(4.0);
                    self.browser.understood(ui);
                    ScrollArea::vertical().id_salt("part designs").auto_shrink(false).show(ui, |ui| {
                        taken = self.browser.tiles(app, ui, 142.0).map(|t| t.0);
                    });
                });
            });
            let mut stay = buttons(ui, |ui| {
                let stay = !plain(ui, "Cancel").clicked();
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add_space(4.0);
                    ui.label(RichText::new(tr("It gets its own drawing, sizes, board and artwork.")).size(theme::TEXT).color(pal(ui).muted));
                });
                stay
            });
            if let Some(s) = taken {
                match self.browser.open(&s, None) {
                    Ok((p, id, _)) => {
                        let name = if let Source::Library(d) = &s { tr(d.everyday()) } else { s.name() };
                        app.with_doc(|_, d| add(d, p, id, &name));
                        stay = false;
                    }
                    Err(e) => app.fail(e),
                }
            }
            stay
        })
    }
}

/// Takes a box out of a project into the open one, and puts it where it fits.
pub fn add(d: &mut Doc, other: Project, id: DrawingId, name: &str) -> bool {
    let model = d.active;
    let mut made = None;
    let running = format!("part {}", d.project.next_drawing);
    d.change_running("Add part", &running, |p| {
        let Some((_, m)) = p.take_in(other, id, name) else { return };
        edit_model(p, model, |x| x.goods.push(Goods::new(name, Shape::Part(m))));
        made = Some(m);
    });
    if made.is_none() {
        return false;
    }
    let Some(at) = d.goods(model).len().checked_sub(1) else { return false };
    // What doesn't fit inside stands beside the box.
    if !fits(d, at) {
        let last = |p: &mut Project| edit_model(p, model, |m| m.goods[at].spot = Spot::Beside);
        d.change_running("Add part", &running, last);
    }
    true
}

/// Whether the group is smaller than the closed box.
fn fits(d: &mut Doc, at: usize) -> bool {
    let Some(f) = d.fold(d.active) else { return true };
    let Some((lo, hi)) = goods::space(&f.structure, &f.setup, &f.phases, f.material.real_thickness) else { return true };
    let size = f.goods[at].group_size(goods::size(&f.goods[at], &f.parts));
    size[0] <= hi.x - lo.x + 0.5 && size[1] <= hi.y - lo.y + 0.5 && size[2] <= hi.z + 0.5
}
