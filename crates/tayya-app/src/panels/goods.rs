//! Products in the box: shapes, imported models, and a box that takes its size from them.

use crate::app::App;
use crate::doc::Doc;
use crate::lang::tr;
use crate::theme::pal;
use crate::view3d::edit_model;
use crate::widgets::{check, icon_button, list_row, note, number, plain, section};
use eframe::egui::{self, Frame, Grid, Margin, Ui};
use std::path::Path;
use std::sync::Arc;
use tayya_model::goods::{Goods, Shape};
use tayya_model::{expr::show as num, Project};

/// Room between the product and the box, in every direction.
const CLEARANCE: f64 = 2.0;

pub fn show(app: &mut App, d: &mut Doc, ui: &mut Ui) {
    let id = d.active;
    let Some(list) = d.model(id).map(|m| m.goods.clone()) else { return };
    let pick = egui::Id::unique("goods").with(id);
    let mut at = ui.data(|x| x.get_temp::<usize>(pick)).unwrap_or(0).min(list.len().saturating_sub(1));

    Frame::new().inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let mut new = None;
            ui.menu_button(tr("Add product"), |ui| {
                for (name, shape) in shapes() {
                    if ui.button(tr(name)).clicked() {
                        new = Some(Goods::new(name, shape));
                        ui.close();
                    }
                }
                if ui.button(tr("3D model from a file...")).clicked() {
                    app.queue.push(crate::command::Cmd::ImportModel);
                    ui.close();
                }
            });
            if let Some(g) = new {
                add(d, g);
                at = list.len();
            }
            if ui.add_enabled_ui(!list.is_empty(), |ui| icon_button(ui, "delete", 26.0, false, "Delete product")).inner.clicked() {
                d.change("Delete product", |p| edit_model(p, id, |m| drop(m.goods.remove(at))));
                at = at.saturating_sub(1);
            }
        });
    });
    // Adding and deleting changed the list.
    let Some(list) = d.model(id).map(|m| m.goods.clone()) else { return };
    ui.data_mut(|x| x.insert_temp(pick, at));
    if list.is_empty() {
        Frame::new().inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.label(egui::RichText::new(tr("See your product in the box, and let the box take its size.")).color(pal(ui).muted));
        });
        return;
    }
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        for (i, g) in list.iter().enumerate() {
            if list_row(ui, &g.name, "box3d", i == at, 0.0).clicked() {
                ui.data_mut(|x| x.insert_temp(pick, i));
            }
        }
        Frame::new().inner_margin(Margin::symmetric(12, 6)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            let mut g = list[at.min(list.len() - 1)].clone();
            if fields(ui, &mut g) {
                d.change_running("Change product", &format!("goods {at}"), |p| edit_model(p, id, |m| m.goods[at] = g));
            }
            let size = space_for(&list);
            section(ui, "Box");
            note(ui, &format!("The products need {} x {} x {} mm", num(size[0], 1), num(size[1], 1), num(size[2], 1)));
            if plain(ui, "Fit box to products").clicked() {
                let t = d.fold(id).map_or(0.0, |f| f.material.real_thickness);
                let done = d.change("Fit box to products", |p| fit_box(p, size, t));
                if !done {
                    app.fail("This box has no length, width and height to change");
                }
            }
        });
    });
}

/// The product in the easy view: which one, how big, and a box that fits it.
pub fn easy(app: &mut App, d: &mut Doc, ui: &mut Ui) {
    use crate::simple::{size_box, wide_button};
    let id = d.active;
    let Some(list) = d.model(id).map(|m| m.goods.clone()) else { return };
    let Some(first) = list.first() else {
        ui.columns(3, |col| {
            for (ui, (name, shape)) in col.iter_mut().zip(shapes()) {
                if ui.add_sized([92.0, 30.0], egui::Button::new(tr(name))).clicked() {
                    add(d, Goods::new(name, shape));
                }
            }
        });
        if wide_button(ui, "import", "A 3D model from a file...").clicked() {
            app.queue.push(crate::command::Cmd::ImportModel);
        }
        return;
    };
    let mut g = first.clone();
    let size = |ui: &mut Ui, name: &str, v: &mut f64| {
        if let Some(x) = size_box(ui, egui::Id::unique(("product", name)), name, *v, "mm", false) {
            *v = x;
        }
    };
    match &mut g.shape {
        Shape::Block { l, b, h } => {
            size(ui, "Length", l);
            size(ui, "Width", b);
            size(ui, "Height", h);
        }
        Shape::Can { d, h } => {
            size(ui, "Diameter", d);
            size(ui, "Height", h);
        }
        Shape::Bottle { d, h, neck } => {
            size(ui, "Diameter", d);
            size(ui, "Height", h);
            size(ui, "Neck", neck);
        }
        Shape::Model(_) => {}
    }
    if g != *first {
        d.change_running("Change product", "goods 0", |p| edit_model(p, id, |m| m.goods[0] = g));
    }
    if wide_button(ui, "zoom-fit", "Fit the box to the product").clicked() {
        let (need, t) = (space_for(&list), d.fold(id).map_or(0.0, |f| f.material.real_thickness));
        if !d.change("Fit box to products", |p| fit_box(p, need, t)) {
            app.fail("This box has no length, width and height to change");
        }
    }
    if wide_button(ui, "delete", "Take the product out").clicked() {
        d.change("Delete product", |p| edit_model(p, id, |m| m.goods.clear()));
    }
}

fn shapes() -> [(&'static str, Shape); 3] {
    [
        ("Block", Shape::Block { l: 60.0, b: 40.0, h: 100.0 }),
        ("Can", Shape::Can { d: 60.0, h: 110.0 }),
        ("Bottle", Shape::Bottle { d: 60.0, h: 160.0, neck: 26.0 }),
    ]
}

/// All settings of one product. True when something was changed.
fn fields(ui: &mut Ui, g: &mut Goods) -> bool {
    let before = g.clone();
    let row = |ui: &mut Ui, label: &str, list: &mut [&mut f64], unit: &str| {
        note(ui, label);
        ui.horizontal(|ui| {
            for v in list.iter_mut() {
                number(ui, ui.next_auto_id(), v, 50.0);
            }
            note(ui, unit);
        });
        ui.end_row();
    };
    section(ui, "Product");
    Grid::new("product").num_columns(2).min_col_width(70.0).spacing([10.0, 6.0]).show(ui, |ui| {
        note(ui, "Name");
        ui.horizontal(|ui| {
            crate::theme::field(ui, |ui| ui.add(egui::TextEdit::singleline(&mut g.name).desired_width(120.0)));
            ui.color_edit_button_srgb(&mut g.color);
        });
        ui.end_row();
        match &mut g.shape {
            Shape::Block { l, b, h } => row(ui, "Size", &mut [l, b, h], "mm"),
            Shape::Can { d, h } => {
                row(ui, "Diameter", &mut [d], "mm");
                row(ui, "Height", &mut [h], "mm");
            }
            Shape::Bottle { d, h, neck } => {
                row(ui, "Diameter", &mut [d], "mm");
                row(ui, "Height", &mut [h], "mm");
                row(ui, "Neck", &mut [neck], "mm");
            }
            Shape::Model(_) => {
                let mut percent = g.scale * 100.0;
                row(ui, "Scale", &mut [&mut percent], "%");
                g.scale = percent / 100.0;
            }
        }
        let [x, y, z] = &mut g.turn;
        row(ui, "Turn", &mut [x, y, z], "°");
        let mut count = g.count.map(f64::from);
        let [x, y, z] = &mut count;
        row(ui, "How many", &mut [x, y, z], "");
        g.count = count.map(|v| v.round().clamp(1.0, 50.0) as u32);
        row(ui, "Gap", &mut [&mut g.gap], "mm");
        let [x, y, z] = &mut g.at;
        row(ui, "Move", &mut [x, y, z], "mm");
    });
    let mut shown = !g.hidden;
    check(ui, &mut shown, "Show in the box");
    g.hidden = !shown;
    // Sizes of nothing or less can't be drawn.
    let least = |v: &mut f64| *v = v.clamp(0.1, 10_000.0);
    match &mut g.shape {
        Shape::Block { l, b, h } => [l, b, h].into_iter().for_each(least),
        Shape::Can { d, h } => [d, h].into_iter().for_each(least),
        Shape::Bottle { d, h, neck } => [d, h, neck].into_iter().for_each(least),
        Shape::Model(_) => {}
    }
    g.scale = g.scale.clamp(0.0001, 10_000.0);
    *g != before
}

/// Adds a product that isn't taller than the box needs it to be.
fn add(d: &mut Doc, g: Goods) {
    let id = d.active;
    d.change("Add product", |p| edit_model(p, id, |m| m.goods.push(g)));
}

/// Puts a 3D model from a file in the box.
pub fn import(d: &mut Doc, path: &Path) -> Result<(), String> {
    let ext = path.extension().unwrap_or_default().to_string_lossy();
    let solid = tayya_io::solid::read(&crate::files::read(path)?, &ext)?;
    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    add(d, Goods::new(&name, Shape::Model(Arc::new(solid))));
    Ok(())
}

/// Space that all products take up together.
pub fn space_for(list: &[Goods]) -> [f64; 3] {
    let shown = || list.iter().filter(|g| !g.hidden);
    [0, 1, 2].map(|i| {
        // On the floor plan things sit around the middle, and upwards they start at the floor.
        let half = shown().map(|g| g.at[i].abs() + g.group_size()[i] / 2.0).fold(0.0, f64::max) * 2.0;
        if i < 2 {
            half
        } else {
            shown().map(|g| g.at[2] + g.group_size()[2]).fold(0.0, f64::max)
        }
    })
}

/// Gives the main sizes of the box the space that is needed, plus the board and a little room.
fn fit_box(p: &mut Project, size: [f64; 3], board: f64) -> bool {
    let mut found = 0;
    for (names, v) in [(["L", "A"], size[0]), (["B", "W"], size[1]), (["H", "H"], size[2])] {
        let row = p.params.rows.iter_mut().find(|r| r.group == "Main" && names.contains(&r.name.as_str()));
        if let Some(r) = row {
            r.expr = num((v + CLEARANCE + 2.0 * board).ceil(), 0);
            found += 1;
        }
    }
    found == 3
}
