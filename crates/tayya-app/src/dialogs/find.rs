//! Lines and other objects, sorted by style and kind: how many, how long together, and a way to
//! select them.

use super::{above_buttons, buttons, window};
use crate::app::App;
use crate::theme::pal;
use crate::widgets::{cell_text, cells, note, number, plain, primary, table_head, table_row};
use eframe::egui::{self, vec2, Frame, Margin};
use std::collections::BTreeSet;
use tayya_geom::Curve;
use tayya_model::{expr::show as num, Geom, ObjId, Object, StyleId};

/// What an object is, in the words of the drawing tools.
fn kind(g: &Geom) -> &'static str {
    match g {
        Geom::Curve(Curve::Line { .. }) => "Lines",
        Geom::Curve(Curve::Arc { .. }) => "Arcs",
        Geom::Curve(_) => "Curves",
        Geom::Point(_) => "Points",
        Geom::Text { .. } => "Texts",
        Geom::Dim(_) => "Dimensions",
        Geom::Picture(_) => "Pictures",
        Geom::Code(_) => "Codes",
        Geom::Hatch { .. } => "Hatches",
    }
}

type Row = (StyleId, &'static str);

/// Objects of one style and kind.
struct Sum {
    row: Row,
    ids: Vec<ObjId>,
    length: f64,
}

#[derive(Default)]
pub struct Find {
    rows: BTreeSet<Row>,
    /// Shortest and longest that count. Zero leaves an end open.
    from: f64,
    to: f64,
}

impl Find {
    /// Curves are measured. Everything else has no length, so a limit leaves it out.
    fn takes(&self, o: &Object) -> bool {
        let open = self.from <= 0.0 && self.to <= 0.0;
        o.as_curve().map_or(open, |c| {
            let l = c.len();
            l >= self.from - 1e-6 && (self.to <= 0.0 || l <= self.to + 1e-6)
        })
    }

    fn sums(&self, objects: &[&Object]) -> Vec<Sum> {
        let mut out: Vec<Sum> = Vec::new();
        for o in objects.iter().filter(|o| self.takes(o)) {
            let row = (o.style, kind(&o.geom));
            let i = out.iter().position(|s| s.row == row).unwrap_or_else(|| {
                out.push(Sum { row, ids: vec![], length: 0.0 });
                out.len() - 1
            });
            out[i].ids.push(o.id);
            out[i].length += o.as_curve().map_or(0.0, Curve::len);
        }
        out.sort_by_key(|s| s.row);
        out
    }

    pub fn show(&mut self, app: &mut App, ctx: &egui::Context) -> bool {
        let found = app.with_doc(|_, d| {
            let x = d.derive(d.active);
            let shown: Vec<&Object> = x.objects.iter().filter(|o| d.project.is_shown(o)).collect();
            let sums = self.sums(&shown);
            let names: Vec<String> = sums.iter().map(|s| d.project.style(s.row.0).name.clone()).collect();
            (sums, names, d.is_one_up())
        });
        let Some((sums, names, one_up)) = found else { return false };
        self.rows.retain(|r| sums.iter().any(|s| s.row == *r));
        window(ctx, "Find objects", vec2(560.0, 480.0), |ui| {
            let c = pal(ui);
            above_buttons(ui, |ui| {
                Frame::new().inner_margin(Margin::symmetric(16, 6)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        note(ui, "Length from");
                        number(ui, "from", &mut self.from, 60.0);
                        note(ui, "to");
                        number(ui, "to", &mut self.to, 60.0);
                        note(ui, "mm. 0 is any length.");
                    });
                    (self.from, self.to) = (self.from.max(0.0), self.to.max(0.0));
                });
                let w = ui.available_width();
                let widths = [w * 0.38, w * 0.22, w * 0.16, w * 0.24];
                table_head(ui, &[("Style", widths[0]), ("Kind", widths[1]), ("Count", widths[2]), ("Length", widths[3])]);
                let length = |l: f64| if l > 0.0 { format!("{} mm", num(l, 1)) } else { String::new() };
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    for (s, name) in sums.iter().zip(&names) {
                        let on = self.rows.contains(&s.row);
                        let (r, _) = table_row(ui, 26.0, on, |ui, r| {
                            let [a, b, n, l] = cells(r, widths);
                            cell_text(ui, a, name, c.ink);
                            cell_text(ui, b, s.row.1, c.ink);
                            cell_text(ui, n, &s.ids.len().to_string(), c.ink);
                            cell_text(ui, l, &length(s.length), c.muted);
                        });
                        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("{name}, {}", s.row.1)));
                        if r.clicked() && !self.rows.remove(&s.row) {
                            self.rows.insert(s.row);
                        }
                    }
                });
            });
            // The rows that were clicked, or all of them.
            let taken = || sums.iter().filter(|s| self.rows.is_empty() || self.rows.contains(&s.row));
            let count: usize = taken().map(|s| s.ids.len()).sum();
            let total: f64 = taken().map(|s| s.length).sum();
            buttons(ui, |ui| {
                let mut stay = true;
                if one_up && ui.add_enabled_ui(count > 0, |ui| primary(ui, "Select")).inner.clicked() {
                    let ids: BTreeSet<ObjId> = taken().flat_map(|s| s.ids.iter().copied()).collect();
                    app.with_doc(|_, d| {
                        let ev = d.eval(d.active);
                        d.sel = ids.into_iter().filter(|i| ev.find(*i).is_some()).collect();
                    });
                    stay = false;
                }
                if plain(ui, "Close").clicked() {
                    stay = false;
                }
                ui.label(crate::lang::tr(format!("{count} objects, {} mm together", num(total, 1))));
                stay
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tayya_geom::pt;
    use tayya_model::style;

    #[test]
    fn objects_are_counted_and_measured_by_style_and_length() {
        let line = |id, l: f64, s| Object { id, ..Object::curve(s, Curve::line(pt(0.0, 0.0), pt(l, 0.0))) };
        let all = [line(1, 10.0, style::CUTTING), line(2, 30.0, style::CUTTING), line(3, 50.0, style::CREASING)];
        let all: Vec<&Object> = all.iter().collect();
        let sums = Find::default().sums(&all);
        assert_eq!(sums.len(), 2);
        let cut = sums.iter().find(|s| s.row.0 == style::CUTTING).unwrap();
        assert_eq!((cut.ids.len(), cut.length, cut.row.1), (2, 40.0, "Lines"));
        let long = Find { from: 20.0, to: 40.0, ..Default::default() }.sums(&all);
        assert_eq!((long.len(), &long[0].ids[..]), (1, &[2][..]));
    }
}
