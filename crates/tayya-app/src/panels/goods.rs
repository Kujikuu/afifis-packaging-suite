//! Products in the box: shapes, imported models, and a box that takes its size from them.

use crate::app::App;
use crate::doc::Doc;
use crate::lang::tr;
use crate::theme::pal;
use crate::view3d::edit_model;
use crate::widgets::{check, icon_button, list_row, note, number, plain, section};
use eframe::egui::{self, Frame, Grid, Margin, Ui};
use std::sync::Arc;
use tayya_fold::goods::Part;
use tayya_model::goods::{Goods, Shape, Spot};
use tayya_model::{expr::show as num, DrawingId, Project};

/// Room between the product and the box, in every direction.
const CLEARANCE: f64 = 2.0;

pub fn show(app: &mut App, d: &mut Doc, ui: &mut Ui) {
    let id = d.active;
    let list = d.goods(id);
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
                if ui.button(tr("Another box or part...")).clicked() {
                    app.queue.push(crate::command::Cmd::AddPart);
                    ui.close();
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
                match list[at].shape {
                    Shape::Part(m) => remove_part(d, at, m),
                    _ => drop(d.change("Delete product", |p| edit_model(p, id, |m| drop(m.goods.remove(at))))),
                }
                at = at.saturating_sub(1);
            }
        });
    });
    // Adding and deleting changed the list.
    let list = d.goods(id);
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
                set(d, at, g);
            }
            let size = d.fold(id).map_or([0.0; 3], |f| space_for(&list, &f.parts));
            section(ui, "Box");
            note(ui, &format!("The products need {} x {} x {} mm", num(size[0], 1), num(size[1], 1), num(size[2], 1)));
            if plain(ui, "Fit box to products").clicked() {
                fit(app, d, &list);
            }
        });
    });
}

/// What stands in the box or beside it, in the easy view: which one, how big, where, and a box that fits it.
pub fn easy(app: &mut App, d: &mut Doc, ui: &mut Ui) {
    use crate::simple::wide_button;
    let id = d.active;
    let list = d.goods(id);
    let pick = egui::Id::unique("easy goods").with(id);
    let at = ui.data(|x| x.get_temp::<usize>(pick)).unwrap_or(usize::MAX).min(list.len().saturating_sub(1));
    if list.len() > 1 {
        for (i, g) in list.iter().enumerate() {
            if list_row(ui, &g.name, "box3d", i == at, 0.0).clicked() {
                ui.data_mut(|x| x.insert_temp(pick, i));
            }
        }
    }
    if let Some(g) = list.get(at) {
        if let Shape::Part(m) = g.shape {
            easy_part(app, d, ui, at, m);
        } else {
            easy_product(app, d, ui, at, &list);
        }
        ui.add_space(4.0);
    }
    if list.is_empty() {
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
    }
    if wide_button(ui, "library", "Another box or part...").clicked() {
        app.queue.push(crate::command::Cmd::AddPart);
    }
}

fn easy_product(app: &mut App, d: &mut Doc, ui: &mut Ui, at: usize, list: &[Goods]) {
    use crate::simple::{size_box, wide_button};
    let id = d.active;
    let mut g = list[at].clone();
    let size = |ui: &mut Ui, name: &str, v: &mut f64| {
        if let Some(x) = size_box(ui, egui::Id::unique(("product", at, name)), name, *v, "mm", false) {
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
        Shape::Model(_) | Shape::Part(_) => {}
    }
    if g != list[at] {
        set(d, at, g);
    }
    if wide_button(ui, "zoom-fit", "Fit the box to the product").clicked() {
        fit(app, d, list);
    }
    if wide_button(ui, "delete", "Take the product out").clicked() {
        d.change("Delete product", |p| edit_model(p, id, |m| drop(m.goods.remove(at))));
    }
}

/// Another box of the project: where it stands and how many there are.
fn easy_part(app: &mut App, d: &mut Doc, ui: &mut Ui, at: usize, model: DrawingId) {
    use crate::simple::{choice, wide_button};
    let list = d.goods(d.active);
    let mut g = list[at].clone();
    let spots = [Spot::Inside, Spot::OnTop, Spot::Beside];
    let now = if g.at == [0.0; 3] { spots.iter().position(|s| *s == g.spot).unwrap_or(9) } else { 9 };
    if let Some(i) = choice(ui, &["Inside", "On top", "Beside"], now) {
        (g.spot, g.at) = (spots[i], [0.0; 3]);
    }
    note(ui, "How many: in length, in width, on top of each other");
    ui.horizontal(|ui| {
        for (i, n) in g.count.iter_mut().enumerate() {
            let mut v = f64::from(*n);
            number(ui, ui.scope_id().with(("easy count", at, i)), &mut v, 82.0);
            *n = v.round().clamp(1.0, 50.0) as u32;
        }
    });
    if wide_button(ui, "rotate", "Turn it").clicked() {
        g.turn[2] = (g.turn[2] + 90.0) % 360.0;
    }
    if g != list[at] {
        set(d, at, g.clone());
    }
    if g.spot == Spot::Inside && wide_button(ui, "zoom-fit", "Fit the box to it").clicked() {
        fit(app, d, &list);
    }
    if wide_button(ui, "edit", "Its sizes and artwork").clicked() {
        app.simple.go_to = d.project.root_one_up(model);
    }
    if wide_button(ui, "delete", "Take it out").clicked() {
        remove_part(d, at, model);
    }
}

/// Changes a product. A number that was typed takes the place of a formula.
fn set(d: &mut Doc, at: usize, mut g: Goods) {
    let id = d.active;
    let Some(before) = d.goods(id).get(at).cloned() else { return };
    g.free_changed(&before);
    d.change_running("Change product", &format!("goods {at}"), |p| edit_model(p, id, |m| m.goods[at] = g));
}

/// Takes a part out of the picture, and out of the project when nothing else uses it.
fn remove_part(d: &mut Doc, at: usize, model: DrawingId) {
    let id = d.active;
    d.change("Delete part", |p| {
        edit_model(p, id, |m| drop(m.goods.remove(at)));
        let used = |x: &tayya_model::Drawing| matches!(&x.kind, tayya_model::DrawingKind::Model3D(m) if m.goods.iter().any(|g| g.shape == Shape::Part(model)));
        if let (false, Some(root)) = (p.drawings.iter().any(used), p.root_one_up(model)) {
            p.delete_drawing(root);
        }
    });
}

fn fit(app: &mut App, d: &mut Doc, list: &[Goods]) {
    let id = d.active;
    let (need, t) = d.fold(id).map_or(([0.0; 3], 0.0), |f| (space_for(list, &f.parts), f.material.real_thickness));
    if !d.change("Fit box to products", |p| fit_box(p, id, need, t)) {
        app.fail("This box has no length, width and height to change");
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
            Shape::Part(_) => {}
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
        note(ui, "Place");
        let spots = [(Spot::Inside, "Inside"), (Spot::OnTop, "On top"), (Spot::Beside, "Beside")];
        let name = spots.iter().find(|s| s.0 == g.spot).map_or("", |s| s.1);
        crate::widgets::combo("place of the product").width(110.0).selected_text(tr(name)).show_ui(ui, |ui| {
            for (s, name) in spots {
                ui.selectable_value(&mut g.spot, s, tr(name));
            }
        });
        ui.end_row();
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
        Shape::Model(_) | Shape::Part(_) => {}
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
pub fn add_model(d: &mut Doc, name: &str, solid: tayya_model::goods::Solid) {
    add(d, Goods::new(name, Shape::Model(Arc::new(solid))));
}

/// Space that all products take up together.
pub fn space_for(list: &[Goods], parts: &[Part]) -> [f64; 3] {
    let group = |g: &Goods| g.group_size(tayya_fold::goods::size(g, parts));
    let shown = || list.iter().filter(|g| !g.hidden && g.spot == Spot::Inside);
    [0, 1, 2].map(|i| {
        // On the floor plan things sit around the middle, and upwards they start at the floor.
        let half = shown().map(|g| g.at[i].abs() + group(g)[i] / 2.0).fold(0.0, f64::max) * 2.0;
        if i < 2 {
            half
        } else {
            shown().map(|g| g.at[2] + group(g)[2]).fold(0.0, f64::max)
        }
    })
}

/// Gives the main sizes of the box the space that is needed, plus the board and a little room.
fn fit_box(p: &mut Project, id: DrawingId, size: [f64; 3], board: f64) -> bool {
    let mut found = 0;
    for (names, v) in [(["L", "A"], size[0]), (["B", "W"], size[1]), (["H", "H"], size[2])] {
        let row = p.table_mut(id).rows.iter_mut().find(|r| r.group == "Main" && (!r.hidden || r.name == "A") && names.contains(&r.name.as_str()));
        if let Some(r) = row {
            r.expr = num((v + CLEARANCE + 2.0 * board).ceil(), 0);
            found += 1;
        }
    }
    found == 3
}
