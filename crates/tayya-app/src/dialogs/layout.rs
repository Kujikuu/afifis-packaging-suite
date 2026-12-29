//! Making layouts: an array on one sheet, the best of many sheets, and free nesting.

use super::{above_buttons, buttons, window};
use crate::app::App;
use crate::doc::Doc;
use crate::jobs::Done;
use crate::lang::tr;
use crate::paint2d;
use crate::panels::details::{figures, sheet_picker};
use crate::theme::{self, pal};
use crate::widgets::{cell_text, cells, note, number, plain, primary, section, table_head, table_row};
use eframe::egui::{self, vec2, Frame, Margin, Panel, Sense, Ui};
use std::collections::BTreeSet;
use tayya_model::{expr::show as num, DrawingId, DrawingKind, Layout, Method, Object, Pattern, Project, Sheet};
use tayya_produce::{array, automatic, layout_objects, stats, Blank, Candidate};

fn blank_of(d: &mut Doc) -> Option<(DrawingId, Blank)> {
    let root = d.root()?;
    let b = d.blank(root);
    (b.area > 0.0).then_some((root, b))
}

fn first_sheet(app: &App, b: &Blank) -> Sheet {
    // The usual sheet, or a bigger one when the box doesn't fit on it.
    let all = app.prefs.all_sheets();
    let fits = |s: &Sheet| (b.bbox.w() <= s.inner_w() && b.bbox.h() <= s.inner_h()) || (b.bbox.h() <= s.inner_w() && b.bbox.w() <= s.inner_h());
    let usual = all.iter().find(|s| s.name == "700 x 1000").cloned().unwrap_or_default();
    if fits(&usual) {
        usual
    } else {
        all.iter().filter(|s| fits(s)).min_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h))).cloned().unwrap_or(usual)
    }
}

fn layout_from(c: &Candidate, source: DrawingId, run: u32, fit: bool) -> Layout {
    Layout {
        sheet: c.sheet.clone(),
        gap_x: c.gap_x,
        gap_y: c.gap_y,
        method: Method::Array { pattern: c.pattern, turned: c.turned, rows: c.rows, cols: c.cols, fit },
        source,
        placed: c.placed.clone(),
        run,
        marks: false,
    }
}

fn add_layout(app: &mut App, l: Layout) {
    let id = app.with_doc(|_, d| {
        let name = d.project.drawing(l.source).map_or("Box".to_string(), |x| x.name.clone());
        d.change("New layout", |p| p.add_drawing(&format!("{name}_Layout"), DrawingKind::Layout(l)))
    });
    if let Some(id) = id {
        app.go_to_drawing(id);
        app.fit = true;
    }
}

/// Draws a layout as a preview.
pub fn preview(app: &App, ui: &mut Ui, l: &Layout, blanks: &[Blank]) {
    let c = pal(ui);
    let (r, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    ui.painter().rect_filled(r, 0.0, c.chrome);
    let objects: Vec<Object> = layout_objects(l, blanks).0;
    if let Some(d) = app.doc() {
        let dark = ui.visuals().dark_mode;
        let objects: Vec<_> = objects.iter().map(paint2d::translated).collect();
        paint2d::thumbnail(ui.painter(), r.shrink(12.0), &d.project, &objects, dark);
    }
}

// ---- Array ------------------------------------------------------------------------------------

pub struct ArrayLayout {
    source: DrawingId,
    blank: Blank,
    sheet: Sheet,
    gap: (f64, f64),
    pattern: Pattern,
    turned: bool,
    fit: bool,
    counts: (f64, f64),
    run: f64,
    /// Result for each pattern, straight and turned.
    all: Vec<Candidate>,
    key: String,
}

impl ArrayLayout {
    pub fn open(app: &App, d: &mut Doc) -> Option<ArrayLayout> {
        let (source, blank) = blank_of(d)?;
        let sheet = first_sheet(app, &blank);
        let mut a = ArrayLayout {
            source,
            sheet,
            blank,
            gap: (app.prefs.gap, app.prefs.gap),
            pattern: Pattern::Straight,
            turned: false,
            fit: true,
            counts: (2.0, 2.0),
            run: 5000.0,
            all: vec![],
            key: String::new(),
        };
        a.work_out();
        if let Some(best) = a.all.iter().max_by(|x, y| x.ups.cmp(&y.ups).then(y.waste.total_cmp(&x.waste))) {
            (a.pattern, a.turned) = (best.pattern, best.turned);
        }
        a.work_out();
        Some(a)
    }

    fn work_out(&mut self) {
        let key = format!("{:?} {:?} {} {:?}", self.sheet, self.gap, self.fit, self.counts);
        if key == self.key {
            return;
        }
        self.key = key;
        let counts = (!self.fit).then_some((self.counts.1.max(1.0) as u32, self.counts.0.max(1.0) as u32));
        self.all = Pattern::ALL.iter().flat_map(|p| [false, true].map(|t| array(&self.blank, &self.sheet, self.gap, *p, t, counts))).collect();
        self.all.sort_by(|x, y| y.ups.cmp(&x.ups).then(x.waste.total_cmp(&y.waste)));
    }
    fn chosen(&self) -> Option<&Candidate> {
        self.all.iter().find(|c| c.pattern == self.pattern && c.turned == self.turned)
    }

    pub fn show(&mut self, app: &mut App, ctx: &egui::Context) -> bool {
        self.work_out();
        window(ctx, "New layout", vec2(980.0, 640.0), |ui| {
            let c = pal(ui);
            above_buttons(ui, |ui| {
                Panel::left("array settings").exact_size(330.0).resizable(false).frame(Frame::new().inner_margin(Margin::symmetric(14, 6))).show(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        section(ui, "Sheet");
                        if let Some(s) = sheet_picker(ui, &app.prefs.all_sheets(), &self.sheet) {
                            self.sheet = s;
                        }
                        section(ui, "Gaps and number");
                        egui::Grid::new("gaps").num_columns(2).spacing([10.0, 6.0]).min_col_width(104.0).show(ui, |ui| {
                            note(ui, "Gap across, up");
                            ui.horizontal(|ui| {
                                number(ui, "gx", &mut self.gap.0, 48.0);
                                number(ui, "gy", &mut self.gap.1, 48.0);
                                note(ui, "mm");
                            });
                            ui.end_row();
                            note(ui, "Fill");
                            crate::widgets::check(ui, &mut self.fit, "As many as fit");
                            ui.end_row();
                            if !self.fit {
                                note(ui, "Columns, rows");
                                ui.horizontal(|ui| {
                                    number(ui, "cols", &mut self.counts.0, 48.0);
                                    number(ui, "rows", &mut self.counts.1, 48.0);
                                });
                                ui.end_row();
                            }
                            note(ui, "Boxes to make");
                            number(ui, "run", &mut self.run, 90.0);
                            ui.end_row();
                        });
                        self.gap = (self.gap.0.max(0.0), self.gap.1.max(0.0));
                        section(ui, "Pattern");
                        let w = ui.available_width();
                        let widths = [w * 0.4, w * 0.22, w * 0.18, w * 0.2];
                        table_head(ui, &[("Pattern", widths[0]), ("Turned", widths[1]), ("Boxes", widths[2]), ("Waste", widths[3])]);
                        for k in &self.all {
                            let on = k.pattern == self.pattern && k.turned == self.turned;
                            let (r, _) = table_row(ui, 26.0, on, |ui, r| {
                                let [a, b, e, f] = cells(r, widths);
                                cell_text(ui, a, k.pattern.label(), c.ink);
                                cell_text(ui, b, if k.turned { "90°" } else { "" }, c.ink);
                                cell_text(ui, e, &k.ups.to_string(), c.ink);
                                cell_text(ui, f, &if k.ups > 0 { format!("{}%", num(k.waste * 100.0, 1)) } else { String::new() }, c.muted);
                            });
                            if r.clicked() {
                                (self.pattern, self.turned) = (k.pattern, k.turned);
                            }
                        }
                    });
                });
                egui::CentralPanel::default().frame(Frame::new()).show(ui, |ui| {
                    if let Some(k) = self.chosen() {
                        preview(app, ui, &layout_from(k, self.source, 1, self.fit), std::slice::from_ref(&self.blank));
                    }
                });
            });
            buttons(ui, |ui| {
                let mut stay = true;
                let ok = self.chosen().is_some_and(|k| k.ups > 0);
                if ui.add_enabled_ui(ok, |ui| primary(ui, "Create layout")).inner.clicked() {
                    if let Some(k) = self.chosen() {
                        app.prefs.gap = self.gap.0;
                        add_layout(app, layout_from(k, self.source, self.run.clamp(1.0, 1e9) as u32, self.fit));
                    }
                    stay = false;
                }
                if plain(ui, "Cancel").clicked() {
                    stay = false;
                }
                if !ok {
                    note(ui, "The box doesn't fit on this sheet");
                }
                stay
            })
        })
    }
}

// ---- Automatic --------------------------------------------------------------------------------

pub struct AutoLayout {
    machine: Option<tayya_model::Machine>,
    source: DrawingId,
    blank: Blank,
    gap: (f64, f64),
    turn: bool,
    sheets: BTreeSet<String>,
    run: f64,
    found: Vec<Candidate>,
    pick: usize,
    key: String,
}

impl AutoLayout {
    pub fn open(app: &App, d: &mut Doc) -> Option<AutoLayout> {
        let (source, blank) = blank_of(d)?;
        // Paper formats are for the plotter, not for the press.
        let machine = d.project.machine.clone();
        let sheets = app.prefs.press_sheets(machine.as_ref()).into_iter().map(|s| s.name).collect();
        Some(AutoLayout {
            machine,
            source,
            blank,
            gap: (app.prefs.gap, app.prefs.gap),
            turn: true,
            sheets,
            run: 5000.0,
            found: vec![],
            pick: 0,
            key: String::new(),
        })
    }

    /// Every sheet that the machine takes.
    fn all(&self, app: &App) -> Vec<Sheet> {
        tayya_produce::for_machine(app.prefs.all_sheets(), self.machine.as_ref())
    }

    pub fn show(&mut self, app: &mut App, ctx: &egui::Context) -> bool {
        let key = format!("{:?} {} {:?}", self.gap, self.turn, self.sheets);
        if key != self.key {
            let list: Vec<Sheet> = self.all(app).into_iter().filter(|s| self.sheets.contains(&s.name)).collect();
            self.found = automatic(&self.blank, &list, self.gap, self.turn);
            self.found.truncate(60);
            (self.pick, self.key) = (0, key);
        }
        window(ctx, "Automatic layout", vec2(1040.0, 660.0), |ui| {
            let c = pal(ui);
            above_buttons(ui, |ui| {
                Panel::left("auto settings").exact_size(230.0).resizable(false).frame(Frame::new().inner_margin(Margin::symmetric(14, 6))).show(ui, |ui| {
                    section(ui, "Gaps");
                    ui.horizontal(|ui| {
                        number(ui, "gx", &mut self.gap.0, 48.0);
                        number(ui, "gy", &mut self.gap.1, 48.0);
                        note(ui, "mm");
                    });
                    self.gap = (self.gap.0.max(0.0), self.gap.1.max(0.0));
                    crate::widgets::check(ui, &mut self.turn, "Allow turning by 90°");
                    ui.horizontal(|ui| {
                        note(ui, "Boxes to make");
                        number(ui, "run", &mut self.run, 70.0);
                    });
                    section(ui, "Sheets");
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        for s in self.all(app) {
                            let mut on = self.sheets.contains(&s.name);
                            if crate::widgets::check(ui, &mut on, &s.name).changed() {
                                if on {
                                    self.sheets.insert(s.name)
                                } else {
                                    self.sheets.remove(&s.name)
                                };
                            }
                        }
                    });
                });
                Panel::left("auto results").exact_size(430.0).resizable(false).frame(Frame::new()).show(ui, |ui| {
                    let w = ui.available_width();
                    let widths = [w * 0.27, w * 0.2, w * 0.15, w * 0.15, w * 0.23];
                    table_head(ui, &[("Sheet", widths[0]), ("Pattern", widths[1]), ("Turned", widths[2]), ("Boxes", widths[3]), ("Waste", widths[4])]);
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        for (i, k) in self.found.iter().enumerate() {
                            let (r, _) = table_row(ui, 26.0, i == self.pick, |ui, r| {
                                let [a, b, e, f, g] = cells(r, widths);
                                cell_text(ui, a, &k.sheet.name, c.ink);
                                cell_text(ui, b, k.pattern.label(), c.ink);
                                cell_text(ui, e, if k.turned { "90°" } else { "" }, c.ink);
                                cell_text(ui, f, &k.ups.to_string(), c.ink);
                                cell_text(ui, g, &format!("{}%", num(k.waste * 100.0, 1)), c.muted);
                            });
                            if r.clicked() {
                                self.pick = i;
                            }
                        }
                        if self.found.is_empty() {
                            Frame::new().inner_margin(Margin::same(12)).show(ui, |ui| note(ui, "The box doesn't fit on any of these sheets."));
                        }
                    });
                });
                egui::CentralPanel::default().frame(Frame::new()).show(ui, |ui| {
                    if let Some(k) = self.found.get(self.pick) {
                        preview(app, ui, &layout_from(k, self.source, 1, true), std::slice::from_ref(&self.blank));
                    }
                });
            });
            buttons(ui, |ui| {
                let mut stay = true;
                if ui.add_enabled_ui(self.pick < self.found.len(), |ui| primary(ui, "Create layout")).inner.clicked() {
                    add_layout(app, layout_from(&self.found[self.pick], self.source, self.run.clamp(1.0, 1e9) as u32, true));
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

// ---- Nesting ----------------------------------------------------------------------------------

pub struct Nesting {
    items: Vec<(DrawingId, String, Blank, f64)>,
    sheet: Sheet,
    gap: f64,
    turns: bool,
}

impl Nesting {
    pub fn open(app: &App, d: &mut Doc) -> Option<Nesting> {
        let root = d.root()?;
        let ids: Vec<(DrawingId, String)> =
            d.project.drawings.iter().filter(|x| matches!(x.kind, DrawingKind::OneUp(_))).map(|x| (x.id, x.name.clone())).collect();
        let items: Vec<_> = ids
            .into_iter()
            .map(|(id, n)| {
                let b = d.blank(id);
                (id, n, b, if id == root { 10.0 } else { 0.0 })
            })
            .filter(|x| x.2.area > 0.0)
            .collect();
        let sheet = first_sheet(app, &items.iter().find(|x| x.0 == root)?.2);
        Some(Nesting { items, sheet, gap: app.prefs.gap, turns: true })
    }

    pub fn show(&mut self, app: &mut App, ctx: &egui::Context) -> bool {
        window(ctx, "Nesting", vec2(640.0, 560.0), |ui| {
            let c = pal(ui);
            let dark = ui.visuals().dark_mode;
            above_buttons(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    Frame::new().inner_margin(Margin::symmetric(16, 4)).show(ui, |ui| {
                        section(ui, "How many of each");
                        for (i, (_, name, b, n)) in self.items.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(vec2(84.0, 62.0), Sense::hover());
                                ui.painter().rect_filled(r, 4.0, c.chrome);
                                paint2d::thumbnail(ui.painter(), r.shrink(4.0), &Project::default(), &b.objects, dark);
                                number(ui, ("wanted", i), n, 56.0);
                                *n = n.round().clamp(0.0, 5000.0);
                                ui.label(tr(name.as_str()));
                                note(ui, &format!("{} x {} mm", num(b.bbox.w(), 1), num(b.bbox.h(), 1)));
                            });
                        }
                        note(ui, "Add more flat drawings to the project to nest different boxes together.");
                        section(ui, "Sheet");
                        if let Some(s) = sheet_picker(ui, &app.prefs.all_sheets(), &self.sheet) {
                            self.sheet = s;
                        }
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(104.0, 22.0), egui::Sense::hover());
                            ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, tr("Gap"), egui::FontId::proportional(theme::TEXT), c.muted);
                            number(ui, "gap", &mut self.gap, 62.0);
                            note(ui, "mm");
                        });
                        self.gap = self.gap.max(0.0);
                        crate::widgets::check(ui, &mut self.turns, "Allow turning by 90°");
                        let area: f64 = self.items.iter().map(|x| x.2.area * x.3).sum();
                        figures(ui, theme::pal(ui), &[("Board needed", format!("{} m²", num(area / 1e6, 2)))]);
                    });
                });
            });
            buttons(ui, |ui| {
                let mut stay = true;
                let any = self.items.iter().any(|x| x.3 > 0.0);
                if ui.add_enabled_ui(any, |ui| primary(ui, "Nest")).inner.clicked() {
                    self.start(app, ctx);
                    stay = false;
                }
                if plain(ui, "Cancel").clicked() {
                    stay = false;
                }
                stay
            })
        })
    }

    fn start(&self, app: &mut App, ctx: &egui::Context) {
        let blanks: Vec<Blank> = self.items.iter().map(|x| x.2.clone()).collect();
        let wanted: Vec<(DrawingId, u32)> = self.items.iter().filter(|x| x.3 > 0.0).map(|x| (x.0, x.3 as u32)).collect();
        let (sheet, gap, turns, doc) = (self.sheet.clone(), self.gap, self.turns, app.at);
        let name = format!("{}_Nest", self.items.iter().find(|x| x.3 > 0.0).map_or("Box", |x| x.1.as_str()));
        app.jobs.start(ctx, "Nesting", move |stop| {
            let (r, sheet) = tayya_produce::nest_on(&blanks, &wanted, &sheet, gap, turns, stop);
            if r.sheets.is_empty() {
                return Err("None of the boxes fits on this sheet".into());
            }
            let list: Vec<Layout> = r
                .sheets
                .into_iter()
                .map(|placed| Layout {
                    sheet: tayya_produce::trimmed(&sheet, &placed, &blanks),
                    gap_x: gap,
                    gap_y: gap,
                    source: placed.first().map_or(wanted[0].0, |p| p.source),
                    run: placed.len() as u32,
                    // Each sheet is different, so none of them is filled again by itself.
                    method: Method::Manual,
                    placed,
                    marks: false,
                })
                .collect();
            let waste = list.iter().map(|l| stats(l, &blanks).waste).sum::<f64>() / list.len() as f64;
            let left: u32 = r.left_out.iter().map(|x| x.1).sum();
            let mut note = format!("{} sheets, {}% waste on average", list.len(), num(waste * 100.0, 1));
            if left > 0 {
                note += &format!(". {left} boxes are bigger than the sheet and were left out");
            }
            Ok(Done::Layouts { doc, name, list, note })
        });
    }
}
