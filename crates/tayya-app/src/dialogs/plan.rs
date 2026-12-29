//! Plans a print run: which boxes share a sheet, on which sheet, and what that costs.

use super::layout::preview;
use super::{above_buttons, buttons, window};
use crate::app::App;
use crate::doc::{cost_rows, Doc};
use crate::jobs::Done;
use crate::lang::tr;
use crate::paint2d;
use crate::theme::pal;
use crate::widgets::{cell_text, cells, check, note, number, plain, primary, section, table_head, table_row};
use eframe::egui::{self, vec2, Frame, Margin, Panel, Sense};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use tayya_model::{expr::show as num, DrawingId, DrawingKind, Layout, Project, Sheet};
use tayya_produce::{cost, plan_run, stats, Blank, CostInput, RunPlan};

pub struct RunPlanner {
    machine: Option<tayya_model::Machine>,
    items: Vec<(DrawingId, String, Blank, f64)>,
    sheets: BTreeSet<String>,
    gap: f64,
    turns: bool,
    found: Vec<RunPlan>,
    pick: usize,
    page: usize,
    /// What the shown plans were made from.
    key: String,
    busy: Option<(Receiver<Option<RunPlan>>, Arc<AtomicBool>)>,
}

impl Drop for RunPlanner {
    fn drop(&mut self) {
        self.stop();
    }
}

impl RunPlanner {
    pub fn open(app: &App, d: &mut Doc) -> Option<RunPlanner> {
        let root = d.root()?;
        let ids: Vec<(DrawingId, String)> =
            d.project.drawings.iter().filter(|x| matches!(x.kind, DrawingKind::OneUp(_))).map(|x| (x.id, x.name.clone())).collect();
        let all = ids.into_iter().map(|(id, n)| (id, n, d.blank(id), if id == root { 5000.0 } else { 0.0 }));
        let items: Vec<_> = all.filter(|x| x.2.area > 0.0).collect();
        let machine = d.project.machine.clone();
        let sheets = app.prefs.press_sheets(machine.as_ref()).into_iter().map(|s| s.name).collect();
        (!items.is_empty()).then(|| RunPlanner {
            items,
            machine,
            sheets,
            gap: app.prefs.gap,
            turns: true,
            found: vec![],
            pick: 0,
            page: 0,
            key: String::new(),
            busy: None,
        })
    }

    /// Every sheet that the machine takes.
    fn all(&self, app: &App) -> Vec<Sheet> {
        tayya_produce::for_machine(app.prefs.all_sheets(), self.machine.as_ref())
    }
    fn stop(&mut self) {
        if let Some((_, stop)) = self.busy.take() {
            stop.store(true, Ordering::Relaxed);
        }
    }
    fn wanted(&self) -> Vec<(DrawingId, u32)> {
        self.items.iter().filter(|x| x.3 > 0.0).map(|x| (x.0, x.3 as u32)).collect()
    }
    fn blanks(&self) -> Vec<Blank> {
        self.items.iter().map(|x| x.2.clone()).collect()
    }

    fn start(&mut self, app: &mut App, ctx: &egui::Context) {
        self.stop();
        let (blanks, wanted, gap, turns) = (self.blanks(), self.wanted(), self.gap, self.turns);
        let sheets: Vec<Sheet> = self.all(app).into_iter().filter(|s| self.sheets.contains(&s.name)).collect();
        let Some(Some((rows, values, material))) = app.with_doc(|_, d| {
            let root = d.root()?;
            Some((cost_rows(&d.project), d.eval(root).values.clone(), d.project.one_up(root)?.material.clone()))
        }) else {
            return;
        };
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (s, c) = (stop.clone(), ctx.clone());
        std::thread::spawn(move || {
            // The same cost table as everywhere, with the numbers of each layout.
            let price = |l: &Layout| {
                let (st, ups) = (stats(l, &blanks), l.placed.len().max(1) as f64);
                let input = CostInput {
                    run: f64::from(l.run),
                    ups,
                    sheet_area: st.sheet_area / 1e6,
                    gsm: material.grammage,
                    price: material.price_per_kg,
                    cut_len: st.cut_len / ups,
                    crease_len: st.crease_len / ups,
                    blank_area: st.used_area / ups / 1e6,
                };
                let all = cost(&rows, &input, &values);
                let total = rows.iter().position(|r| r.name == "Total").and_then(|i| all[i].as_ref().ok().copied());
                // Without a total in the table the board decides.
                total.unwrap_or(f64::from(st.sheets) * st.sheet_area / 1e6)
            };
            let tell = |p: Option<RunPlan>| {
                let _ = tx.send(p);
                c.request_repaint();
            };
            plan_run(&blanks, &wanted, &sheets, gap, turns, &price, &s, &|p| tell(Some(p)));
            tell(None);
        });
        self.busy = Some((rx, stop));
        (self.found, self.pick, self.page) = (vec![], 0, 0);
    }

    /// Takes the plans that are ready. The cheapest stays on top.
    fn collect(&mut self) {
        while let Some(got) = self.busy.as_ref().and_then(|b| b.0.try_recv().ok()) {
            let Some(p) = got else {
                self.busy = None;
                return;
            };
            let at = self.found.partition_point(|x| x.cost <= p.cost);
            self.found.insert(at, p);
            if at <= self.pick && self.pick > 0 {
                self.pick += 1;
            }
        }
    }

    pub fn show(&mut self, app: &mut App, ctx: &egui::Context) -> bool {
        let key = format!("{:?} {:?} {} {}", self.wanted(), self.sheets, self.gap, self.turns);
        if key != self.key {
            self.key = key;
            self.start(app, ctx);
        }
        self.collect();
        window(ctx, "Plan a run", vec2(1120.0, 680.0), |ui| {
            let c = pal(ui);
            let dark = ui.visuals().dark_mode;
            above_buttons(ui, |ui| {
                Panel::left("run settings").exact_size(290.0).resizable(false).frame(Frame::new().inner_margin(Margin::symmetric(14, 6))).show(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        section(ui, "Boxes to make");
                        for (i, (_, name, b, n)) in self.items.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(vec2(58.0, 44.0), Sense::hover());
                                ui.painter().rect_filled(r, 4.0, c.chrome);
                                paint2d::thumbnail(ui.painter(), r.shrink(3.0), &Project::default(), &b.objects, dark);
                                number(ui, ("run of", i), n, 66.0);
                                *n = n.round().clamp(0.0, 1e8);
                                ui.add(egui::Label::new(tr(name.as_str())).truncate());
                            });
                        }
                        section(ui, "Placing");
                        ui.horizontal(|ui| {
                            note(ui, "Gap");
                            number(ui, "gap", &mut self.gap, 48.0);
                            note(ui, "mm");
                        });
                        self.gap = self.gap.max(0.0);
                        check(ui, &mut self.turns, "Allow turning by 90°");
                        section(ui, "Sheets");
                        for s in self.all(app) {
                            let mut on = self.sheets.contains(&s.name);
                            if check(ui, &mut on, &s.name).changed() {
                                if on {
                                    self.sheets.insert(s.name)
                                } else {
                                    self.sheets.remove(&s.name)
                                };
                            }
                        }
                    });
                });
                Panel::left("run plans").exact_size(400.0).resizable(false).frame(Frame::new()).show(ui, |ui| {
                    let w = ui.available_width();
                    let widths = [w * 0.42, w * 0.17, w * 0.2, w * 0.21];
                    table_head(ui, &[("Plan", widths[0]), ("Sheets", widths[1]), ("Extra boxes", widths[2]), ("Cost", widths[3])]);
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        for (i, k) in self.found.iter().enumerate() {
                            let (r, _) = table_row(ui, 28.0, i == self.pick, |ui, r| {
                                let [a, b, e, f] = cells(r, widths);
                                let name = if k.together() { k.layouts[0].sheet.name.clone() } else { format!("{} separate dies", k.layouts.len()) };
                                cell_text(ui, a, &name, c.ink);
                                cell_text(ui, b, &k.sheets.to_string(), c.ink);
                                cell_text(ui, e, &k.extra.to_string(), c.muted);
                                cell_text(ui, f, &num(k.cost, 0), c.ink);
                            });
                            if r.clicked() {
                                (self.pick, self.page) = (i, 0);
                            }
                        }
                        let text = match (&self.busy, self.found.is_empty()) {
                            (Some(_), _) => "Looking for the cheapest way...",
                            (None, true) if self.wanted().is_empty() => "Type how many boxes you need.",
                            (None, true) => "The boxes don't fit on any of these sheets.",
                            _ => "Costs come from the cost table of this project.",
                        };
                        Frame::new().inner_margin(Margin::same(12)).show(ui, |ui| note(ui, text));
                    });
                });
                egui::CentralPanel::default().frame(Frame::new()).show(ui, |ui| {
                    let Some(k) = self.found.get(self.pick) else { return };
                    if k.layouts.len() > 1 {
                        Frame::new().inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for (i, l) in k.layouts.iter().enumerate() {
                                    if ui.selectable_label(i == self.page, tr(&l.sheet.name)).clicked() {
                                        self.page = i;
                                    }
                                }
                            })
                        });
                    }
                    if let Some(l) = k.layouts.get(self.page) {
                        preview(app, ui, l, &self.blanks());
                    }
                });
            });
            buttons(ui, |ui| {
                let mut stay = true;
                let plan = self.found.get(self.pick).cloned();
                let label = if plan.as_ref().is_some_and(|p| !p.together()) { "Create layouts" } else { "Create layout" };
                if ui.add_enabled_ui(plan.is_some(), |ui| primary(ui, label)).inner.clicked() {
                    if let Some(p) = plan {
                        let name = format!("{}_Run", self.items.iter().find(|x| x.3 > 0.0).map_or("Box", |x| x.1.as_str()));
                        let note = format!("{} sheets, {} extra boxes", p.sheets, p.extra);
                        app.jobs.finished(ctx, "Plan a run", Done::Layouts { doc: app.at, name, list: p.layouts, note });
                    }
                    stay = false;
                }
                if plain(ui, "Cancel").clicked() {
                    stay = false;
                }
                stay
            })
        })
    }
}
