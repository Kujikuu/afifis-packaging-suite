//! Cost estimate: inputs that can be typed, and formulas that follow from them.

use crate::doc::Doc;
use crate::lang::tr;
use crate::theme::{self, pal};
use crate::widgets::{cell_text, cells, edit_box, icon_button, in_cell, note, table_head, table_row, Edit};
use eframe::egui::{self, Frame, Id, Margin, Rect, Ui};
use tayya_model::{expr::show as num, CostRow};

pub fn show(d: &mut Doc, ui: &mut Ui) {
    let c = pal(ui);
    let Some(t) = d.cost() else { return };
    let mode = Id::unique("cost formulas");
    let mut formulas = ui.data(|m| m.get_temp::<bool>(mode)).unwrap_or(false);
    let mut picked = ui.data(|m| m.get_temp::<usize>(mode.with("row"))).unwrap_or(usize::MAX);

    Frame::new().inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
        let from = match d.layout_for_cost() {
            Some((name, l)) => format!("From {name}: {} on a sheet, {} boxes", l.placed.len(), num(f64::from(l.run), 0)),
            None => "One box on its own sheet. Make a layout for real numbers.".into(),
        };
        note(ui, &from);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if crate::widgets::tab(ui, "Estimate", !formulas).clicked() {
                formulas = false;
            }
            if crate::widgets::tab(ui, "Formulas", formulas).clicked() {
                formulas = true;
            }
            if formulas {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(picked < d.project.cost.len(), |ui| {
                        if icon_button(ui, "delete", 26.0, false, "Delete row").clicked() {
                            d.change("Delete cost row", |p| p.cost.remove(picked));
                            picked = usize::MAX;
                        }
                    });
                    if icon_button(ui, "add", 26.0, false, "Add row").clicked() {
                        let at = if picked < d.project.cost.len() { picked + 1 } else { d.project.cost.len() };
                        d.change("Add cost row", |p| {
                            p.cost.insert(
                                at,
                                CostRow { name: format!("Item{}", p.cost.len() + 1), expr: "0".into(), note: String::new(), unit: String::new(), input: true },
                            )
                        });
                        picked = at;
                    }
                    let help = icon_button(ui, "help", 26.0, false, "Functions for cost formulas");
                    egui::Popup::menu(&help).show(|ui| {
                        egui::Grid::new("cost functions").num_columns(2).spacing([18.0, 4.0]).show(ui, |ui| {
                            for (f, t) in tayya_produce::COST_FUNCTIONS {
                                ui.monospace(*f);
                                note(ui, t);
                                ui.end_row();
                            }
                        });
                    });
                });
            }
        });
    });

    let w = ui.available_width();
    let widths = if formulas { [w * 0.3, w * 0.42, w * 0.28 - 1.0] } else { [w * 0.52, w * 0.27, w * 0.21 - 1.0] };
    let heads = if formulas { ["Parameter", "Formula", "Value"] } else { ["Description", "Value", "Unit"] };
    table_head(ui, &[(heads[0], widths[0]), (heads[1], widths[1]), (heads[2], widths[2])]);
    let rows = d.project.cost.clone();
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        for (i, r) in rows.iter().enumerate() {
            let v = t.values.get(i).cloned().unwrap_or(Ok(0.0));
            let yes_no = matches!(r.expr.as_str(), "Yes" | "No");
            let (resp, change) = table_row(ui, 27.0, formulas && picked == i, |ui, rect| {
                let [a, b, e] = cells(rect, widths);
                let mut out: Option<(&str, String)> = None;
                let id = Id::unique(("cost", i));
                if formulas {
                    if let (_, Edit::Done(x)) = in_cell(ui, a, |ui| edit_box(ui, id.with("name"), &r.name, &r.name, a.width() - 12.0, false, None)) {
                        out = Some(("name", x));
                    }
                    if let (_, Edit::Done(x)) =
                        in_cell(ui, b, |ui| edit_box(ui, id.with("expr"), &r.expr, &r.expr, b.width() - 12.0, false, v.is_err().then_some(c.bad)))
                    {
                        out = Some(("expr", x));
                    }
                    value(ui, e, &v, yes_no, c);
                    return out;
                }
                cell_text(ui, a, if r.note.is_empty() { &r.name } else { &r.note }, c.ink);
                if yes_no {
                    in_cell(ui, b, |ui| {
                        ui.add_space(6.0);
                        let mut on = r.expr == "Yes";
                        if crate::widgets::check(ui, &mut on, "").changed() {
                            out = Some(("expr", if on { "Yes".into() } else { "No".into() }));
                        }
                    });
                } else if r.input {
                    let shown = v.as_ref().map_or("Error".into(), |x| num(*x, 3));
                    if let (_, Edit::Done(x)) =
                        in_cell(ui, b, |ui| edit_box(ui, id.with("value"), &shown, &shown, b.width() - 14.0, true, v.is_err().then_some(c.bad)))
                    {
                        out = Some(("expr", x));
                    }
                } else {
                    value(ui, b, &v, false, c);
                }
                cell_text(ui, e, &r.unit, c.muted);
                out
            });
            if resp.clicked() {
                picked = i;
            }
            if let Err(e) = &v {
                resp.on_hover_text(tr(e));
            }
            if let Some((what, x)) = change {
                d.change("Change cost", |p| match what {
                    "name" => p.cost[i].name = x.trim().into(),
                    _ => p.cost[i].expr = x.trim().into(),
                });
            }
        }
        // The one figure everybody looks for.
        if let Some(i) = rows.iter().position(|r| r.name == "PricePerBox") {
            if let Some(Ok(v)) = t.values.get(i) {
                Frame::new().inner_margin(Margin::symmetric(12, 12)).show(ui, |ui| {
                    note(ui, "Selling price of one box");
                    ui.label(egui::RichText::new(tr(num(*v, 4))).font(theme::strong(22.0)));
                });
            }
        }
    });
    ui.data_mut(|m| {
        m.insert_temp(mode, formulas);
        m.insert_temp(mode.with("row"), picked);
    });
}

fn value(ui: &Ui, r: Rect, v: &Result<f64, String>, yes_no: bool, c: &theme::Palette) {
    match v {
        Ok(x) if yes_no => cell_text(ui, r, if *x != 0.0 { "Yes" } else { "No" }, c.muted),
        Ok(x) => cell_text(ui, r, &num(*x, 3), c.muted),
        Err(_) => cell_text(ui, r, "Error", c.bad),
    }
}
