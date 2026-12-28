//! Dimensions and relations in a table, so that they can be found and changed.

use crate::doc::Doc;
use crate::lang::tr;
use crate::theme::pal;
use crate::view3d::edit_model;
use crate::widgets::{cell_text, cells, edit_box, icon_button, in_cell, note, section, table_head, table_row, Edit};
use eframe::egui::{self, Frame, Id, Margin, Ui};
use tayya_model::{expr::show as num, DimKind, Geom};

pub fn show(d: &mut Doc, ui: &mut Ui) {
    if d.is_3d() {
        in_3d(d, ui);
        return;
    }
    let c = pal(ui);
    let id = d.active;
    let ev = d.eval(id);
    let w = ui.available_width();
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let widths = [w * 0.32, w * 0.24, w * 0.44 - 1.0];
        let dims: Vec<_> = ev.objects.iter().filter_map(|o| if let Geom::Dim(x) = &o.geom { Some((o.id, x.clone())) } else { None }).collect();
        table_head(ui, &[("Dimension", widths[0]), ("Value", widths[1]), ("Label", widths[2])]);
        for (oid, x) in &dims {
            let s = x.shape(3.0);
            let kind = match x.kind {
                DimKind::Linear { .. } => "Linear",
                DimKind::Aligned { .. } => "Aligned",
                DimKind::Radius { .. } => "Radius",
                DimKind::Diameter { .. } => "Diameter",
                DimKind::Angle { .. } => "Angle",
            };
            let (resp, new) = table_row(ui, 27.0, d.sel.contains(oid), |ui, r| {
                let [a, b, e] = cells(r, widths);
                cell_text(ui, a, kind, c.ink);
                cell_text(ui, b, &format!("{}{}", num(s.value, 2), if s.is_angle { "°" } else { "" }), c.ink);
                match in_cell(ui, e, |ui| edit_box(ui, Id::unique(("dim label", oid)), &x.label, &x.label, e.width() - 12.0, false, None)).1 {
                    Edit::Done(t) => Some(t),
                    _ => None,
                }
            });
            if resp.clicked() {
                d.sel = [*oid].into();
            }
            if let Some(t) = new {
                d.change("Dimension label", |p| {
                    if let Some(o) = p.one_up_mut(id).and_then(|o| o.free.iter_mut().find(|o| o.id == *oid)) {
                        if let Geom::Dim(x) = &mut o.geom {
                            x.label = t;
                        }
                    }
                });
            }
        }
        if dims.is_empty() {
            Frame::new().inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| note(ui, "Dimensions you add are listed here."));
        }

        let relations = d.project.one_up(id).map(|o| o.relations.clone()).unwrap_or_default();
        Frame::new().inner_margin(Margin { left: 7, right: 7, top: 10, bottom: 2 }).show(ui, |ui| section(ui, "Relations"));
        if relations.is_empty() {
            Frame::new().inner_margin(Margin::symmetric(10, 2)).show(ui, |ui| note(ui, "Select lines and use the Relations tools to tie them together."));
        }
        let widths = [w * 0.46, w * 0.42, w * 0.12 - 1.0];
        for (i, r) in relations.iter().enumerate() {
            let mut r2 = r.clone();
            let formula = r2.expr_mut().map(|e| e.clone());
            let label = r.label();
            let name = label.split(" = ").next().unwrap_or_default().to_string();
            let on = r.objects().iter().all(|o| d.sel.contains(o)) && !d.sel.is_empty();
            let (resp, change) = table_row(ui, 27.0, on, |ui, rect| {
                let [a, b, e] = cells(rect, widths);
                cell_text(ui, a, &name, c.ink);
                let mut out = None;
                if let Some(f) = &formula {
                    if let (_, Edit::Done(t)) = in_cell(ui, b, |ui| edit_box(ui, Id::unique(("relation", i)), f, f, b.width() - 12.0, false, None)) {
                        out = Some(Some(t));
                    }
                }
                if in_cell(ui, e, |ui| icon_button(ui, "close", 22.0, false, "Delete relation")).clicked() {
                    out = Some(None);
                }
                out
            });
            if resp.clicked() {
                d.sel = r.objects().into_iter().collect();
            }
            if let Some(x) = change {
                d.change(if x.is_some() { "Change relation" } else { "Delete relation" }, |p| {
                    let Some(one) = p.one_up_mut(id) else { return };
                    match x {
                        Some(t) => {
                            if let Some(e) = one.relations.get_mut(i).and_then(|r| r.expr_mut()) {
                                *e = t;
                            }
                        }
                        None => drop(one.relations.remove(i)),
                    }
                });
            }
        }
    });
}

fn in_3d(d: &mut Doc, ui: &mut Ui) {
    let c = pal(ui);
    let id = d.active;
    let (Some(m), Some(f)) = (d.model(id).cloned(), d.fold(id)) else { return };
    let time = d.looks.get(&id).map_or(f64::MAX, |l| l.time);
    let angles = tayya_fold::state_at(&f.phases, time);
    let body = tayya_fold::mesh::build(&f.structure, &f.setup, &angles, f.material.real_thickness, &m.hidden);
    let size = body.max - body.min;
    Frame::new().inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
        section(ui, "Outside size");
        egui::Grid::new("size").num_columns(2).spacing([30.0, 4.0]).show(ui, |ui| {
            for (n, v) in [("Width", size.x), ("Depth", size.y), ("Height", size.z)] {
                note(ui, n);
                ui.label(tr(format!("{} mm", num(v.max(0.0), 1))));
                ui.end_row();
            }
        });
        ui.add_space(4.0);
        let mut on = m.show_overall;
        if crate::widgets::check(ui, &mut on, "Show on the model").changed() {
            d.change("Show size", |p| edit_model(p, id, |m| m.show_overall = on));
        }
        section(ui, "Measured distances");
        if m.measures.is_empty() {
            note(ui, "Use Measure in 3D and click two corners.");
        }
    });
    let w = ui.available_width();
    for (i, pair) in m.measures.iter().enumerate() {
        let p: Vec<_> = pair.iter().filter_map(|(k, q)| Some(body.places.get(f.structure.panel_by_key(*k)?)?.at(*q, 0.0))).collect();
        let len = if let [a, b] = p[..] { format!("{} mm", num((b - a).len(), 2)) } else { "The panel is gone".into() };
        let (_, gone) = table_row(ui, 27.0, false, |ui, r| {
            let [a, b, e] = cells(r, [w * 0.4, w * 0.45, w * 0.15]);
            cell_text(ui, a, &format!("Distance {}", i + 1), c.ink);
            cell_text(ui, b, &len, c.ink);
            in_cell(ui, e, |ui| icon_button(ui, "close", 22.0, false, "Delete")).clicked()
        });
        if gone {
            d.change("Delete distance", |p| {
                edit_model(p, id, |m| {
                    m.measures.retain({
                        let mut n = 0;
                        move |_| {
                            n += 1;
                            n - 1 != i
                        }
                    })
                })
            });
        }
    }
}
