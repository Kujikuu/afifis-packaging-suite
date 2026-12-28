//! New project: the board and details, and the design to start from.

use super::{above_buttons, buttons, window};
use crate::app::App;
use crate::doc::Doc;
use crate::gallery::Browser;
use crate::lang::tr;
use crate::theme::{self, pal};
use crate::thumbs::Source;
use crate::widgets::{list_row, note, number, plain, primary, section};
use eframe::egui::{self, pos2, vec2, FontId, Frame, Id, Margin, Panel, Sense, Stroke, TextEdit, Ui};
use tayya_library::Board;
use tayya_model::{project::blank_project, project::Info, Material, Model3D};

#[derive(Clone, Copy, PartialEq)]
enum Start {
    Blank,
    Design,
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Material,
    Design,
}

pub struct Wizard {
    start: Start,
    step: Step,
    browser: Browser,
    name: String,
    named: bool,
    info: Info,
    material: Material,
    /// The person chose the board, so a new design doesn't change it.
    own_material: bool,
    open_3d: bool,
}

impl Wizard {
    /// `library` goes straight to the designs.
    pub fn new(app: &App, library: bool) -> Wizard {
        Wizard {
            start: Start::Design,
            step: if library { Step::Design } else { Step::Material },
            browser: Browser::at(&app.browser.folder),
            name: "Project 1".into(),
            named: false,
            info: Info { author: app.prefs.author.clone(), company: app.prefs.company.clone(), ..Default::default() },
            material: app.prefs.last_material.clone().unwrap_or_default(),
            own_material: false,
            open_3d: true,
        }
    }

    /// Keeps what was searched for before, with the size in it.
    pub fn search(&mut self, text: &str) {
        self.browser.search = text.into();
    }

    pub fn choose(&mut self, s: Source) {
        if !self.named {
            self.name = s.name();
        }
        if let (Source::Library(d), false) = (&s, self.own_material) {
            // A shipping box out of thin carton would only confuse.
            if self.material.is_corrugated() != (d.board == Board::Corrugated) {
                self.material = crate::thumbs::default_material(d.board);
            }
        }
        self.browser.choice = Some(s);
    }

    pub fn show(&mut self, app: &mut App, ctx: &egui::Context) -> bool {
        let mut import = false;
        let mut make = false;
        let stay = window(ctx, "New project", vec2(1180.0, 760.0), |ui| {
            above_buttons(ui, |ui| {
                Panel::left("start with")
                    .exact_size(172.0)
                    .resizable(false)
                    .frame(Frame::new().fill(pal(ui).chrome).inner_margin(Margin::symmetric(8, 10)))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (s, icon, name) in [(Start::Blank, "new", "Blank drawing"), (Start::Design, "library", "Resizable design")] {
                            if list_row(ui, name, icon, self.start == s, 0.0).clicked() {
                                self.start = s;
                                self.step = if s == Start::Blank { Step::Material } else { Step::Design };
                            }
                        }
                        import = list_row(ui, "Import a file", "import", false, 0.0).clicked();
                    });
                if self.start == Start::Design {
                    Panel::top("steps")
                        .exact_size(38.0)
                        .show_separator_line(false)
                        .frame(Frame::new().inner_margin(Margin::symmetric(16, 0)))
                        .show(ui, |ui| self.steps(ui));
                }
                egui::CentralPanel::default().frame(Frame::new()).show(ui, |ui| match self.step {
                    Step::Material => self.details(app, ui),
                    Step::Design => make = self.designs(app, ui),
                });
            });
            buttons(ui, |ui| {
                let mut stay = !import;
                let ready = self.start == Start::Blank || self.browser.choice.is_some();
                if self.step == Step::Material && !ready {
                    if primary(ui, "Next").clicked() {
                        self.step = Step::Design;
                    }
                } else if ui.add_enabled_ui(ready, |ui| primary(ui, "Create")).inner.clicked() || make {
                    stay = !self.create(app);
                }
                if plain(ui, "Cancel").clicked() {
                    stay = false;
                }
                if self.start == Start::Design && self.step == Step::Design && plain(ui, "Back").clicked() {
                    self.step = Step::Material;
                }
                stay
            })
        });
        if import {
            app.queue.push(crate::command::Cmd::Import);
        }
        stay
    }

    /// The way through the window. Both steps can be opened at any time.
    fn steps(&mut self, ui: &mut Ui) {
        let c = pal(ui);
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (i, (s, name)) in [(Step::Material, "Material"), (Step::Design, "Resizable design")].into_iter().enumerate() {
                if i > 0 {
                    let (r, _) = ui.allocate_exact_size(vec2(56.0, 20.0), Sense::hover());
                    ui.painter().hline(r.x_range().shrink(8.0), r.center().y, Stroke::new(1.0, c.line));
                }
                let on = self.step == s;
                let g = ui.painter().layout_no_wrap(
                    tr(name),
                    if on { theme::strong(theme::TEXT) } else { FontId::proportional(theme::TEXT) },
                    if on { c.ink } else { c.muted },
                );
                let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 22.0, 24.0), Sense::click());
                let dot = pos2(r.left() + 7.0, r.center().y);
                if on {
                    ui.painter().circle_filled(dot, 4.5, c.accent);
                } else {
                    ui.painter().circle_stroke(dot, 4.0, Stroke::new(1.4, if resp.hovered() { c.accent } else { c.muted }));
                }
                ui.painter().galley(pos2(r.left() + 18.0, r.center().y - g.size().y / 2.0), g, c.ink);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
                if resp.clicked() {
                    self.step = s;
                }
            }
        });
    }

    /// Folders, pictures and the chosen design. True when a double click asks to create it.
    fn designs(&mut self, app: &mut App, ui: &mut Ui) -> bool {
        let c = pal(ui);
        let mut make = false;
        Panel::left("folders")
            .exact_size(226.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin { left: 10, right: 4, top: 0, bottom: 6 }))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("folders").auto_shrink(false).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    self.browser.tree(ui);
                });
            });
        Panel::right("design preview")
            .exact_size(310.0)
            .resizable(false)
            .frame(Frame::new().fill(c.panel).inner_margin(Margin { left: 14, right: 14, top: 2, bottom: 6 }))
            .show(ui, |ui| self.browser.preview(app, ui));
        egui::CentralPanel::default().frame(Frame::new().inner_margin(Margin { left: 6, right: 2, top: 0, bottom: 0 })).show(ui, |ui| {
            let w = ui.available_width() - 14.0;
            self.browser.search_box(ui, w, "Search or describe it: perfume bottle, 12 cm high");
            ui.add_space(4.0);
            self.browser.understood(ui);
            egui::ScrollArea::vertical().id_salt("designs").auto_shrink(false).show(ui, |ui| {
                if let Some((s, twice)) = self.browser.tiles(app, ui, 128.0) {
                    self.choose(s);
                    make = twice;
                }
            });
        });
        make
    }

    fn details(&mut self, app: &mut App, ui: &mut Ui) {
        let c = pal(ui);
        if self.start == Start::Design && self.browser.choice.is_some() {
            Panel::right("design preview")
                .exact_size(310.0)
                .resizable(false)
                .frame(Frame::new().fill(c.panel).inner_margin(Margin { left: 14, right: 14, top: 2, bottom: 6 }))
                .show(ui, |ui| self.browser.preview(app, ui));
        }
        egui::ScrollArea::vertical().id_salt("project details").auto_shrink(false).show(ui, |ui| {
            Frame::new().inner_margin(Margin::symmetric(16, 4)).show(ui, |ui| {
                section(ui, "Project properties");
                egui::Grid::new("project").num_columns(2).spacing([14.0, 7.0]).min_col_width(104.0).show(ui, |ui| {
                    let line = |ui: &mut Ui, label: &str, t: &mut String| {
                        note(ui, label);
                        let mut order = crate::rtl::layouter(FontId::proportional(theme::TEXT), pal(ui).ink);
                        let now = t.clone();
                        let edit = TextEdit::singleline(t).layouter(&mut order).desired_width(320.0);
                        let edit = edit.align(egui::Align2::LEFT_CENTER).margin(Margin::symmetric(6, 4));
                        let r = theme::field(ui, |ui| crate::rtl::edit(ui, Id::unique(("wizard", label)), &now, edit));
                        ui.end_row();
                        r.changed()
                    };
                    self.named |= line(ui, "File name", &mut self.name);
                    line(ui, "Title", &mut self.info.title);
                    line(ui, "Customer", &mut self.info.customer);
                    line(ui, "Author", &mut self.info.author);
                    line(ui, "Description", &mut self.info.description);
                });
                ui.add_space(8.0);
                section(ui, "Material");
                let list = app.prefs.all_materials();
                if board_fields(ui, &list, &mut self.material) {
                    self.own_material = true;
                }
                if self.start == Start::Design {
                    ui.add_space(8.0);
                    crate::widgets::check(ui, &mut self.open_3d, "Open in 3D first");
                }
            });
        });
    }

    fn create(&mut self, app: &mut App) -> bool {
        let made = match (&self.browser.choice, self.start) {
            (Some(s), Start::Design) => self.browser.clone().open(s, Some(&self.material)),
            _ => Ok(blank_project(&self.name, self.material.clone())).map(|(p, id)| (p, id, true)),
        };
        let (mut p, id, fits) = match made {
            Ok(m) => m,
            Err(e) => {
                app.fail(e);
                return false;
            }
        };
        p.name = if self.name.trim().is_empty() { "Project 1".into() } else { self.name.trim().into() };
        let title = std::mem::take(&mut p.info.title);
        p.info = self.info.clone();
        if p.info.title.is_empty() {
            p.info.title = title;
        }
        app.prefs.last_material = Some(self.material.clone());
        if !self.info.author.is_empty() {
            app.prefs.author = self.info.author.clone();
        }
        let mut open = id;
        if self.start != Start::Blank {
            let flat = p.drawing(id).map_or(String::new(), |d| d.name.clone());
            let three = p.add_drawing(&format!("{flat}_3D"), tayya_model::DrawingKind::Model3D(Model3D::new(id)));
            if self.open_3d {
                open = three;
            }
        }
        app.add_doc(Doc::new(p, open));
        if !fits {
            app.tell(crate::simple::NOT_IN_THAT_SIZE);
        }
        true
    }
}

/// Choosing a board and changing its numbers. True when something changed.
pub fn board_fields(ui: &mut Ui, list: &[Material], m: &mut Material) -> bool {
    let mut changed = false;
    egui::Grid::new("board").num_columns(2).spacing([14.0, 7.0]).min_col_width(104.0).show(ui, |ui| {
        let mut bases: Vec<&str> = vec![];
        for x in list {
            if !bases.contains(&x.base.as_str()) {
                bases.push(&x.base);
            }
        }
        note(ui, "Base type");
        crate::widgets::combo("base").width(320.0).selected_text(tr(&m.base)).show_ui(ui, |ui| {
            for b in &bases {
                if ui.selectable_label(m.base == *b, tr(*b)).clicked() && m.base != *b {
                    if let Some(x) = list.iter().find(|x| x.base == *b) {
                        *m = x.clone();
                        changed = true;
                    }
                }
            }
        });
        ui.end_row();
        note(ui, "Name");
        crate::widgets::combo("board name").width(320.0).height(360.0).selected_text(tr(&m.name)).show_ui(ui, |ui| {
            for x in list.iter().filter(|x| x.base == m.base).cloned().collect::<Vec<_>>() {
                if ui.selectable_label(m.name == x.name, tr(format!("{}   {}", x.name, x.kind))).clicked() {
                    *m = x;
                    changed = true;
                }
            }
        });
        ui.end_row();
        note(ui, "Calc. thickness");
        ui.horizontal(|ui| {
            changed |= number(ui, "calc", &mut m.thickness, 60.0);
            note(ui, "mm");
        });
        ui.end_row();
        note(ui, "Real thickness");
        ui.horizontal(|ui| {
            changed |= number(ui, "real", &mut m.real_thickness, 60.0);
            note(ui, "mm");
        });
        ui.end_row();
        note(ui, "Grammage");
        ui.horizontal(|ui| {
            changed |= number(ui, "gsm", &mut m.grammage, 60.0);
            note(ui, "g/m²");
        });
        ui.end_row();
        note(ui, if m.is_corrugated() { "Flute direction" } else { "Grain direction" });
        ui.horizontal(|ui| {
            for (v, n) in [(0.0, "Across"), (90.0, "Up")] {
                if ui.selectable_label((m.grain_deg - v).abs() < 1.0, tr(n)).clicked() {
                    m.grain_deg = v;
                    changed = true;
                }
            }
        });
        ui.end_row();
        note(ui, "Front and back");
        ui.horizontal(|ui| {
            changed |= ui.color_edit_button_srgb(&mut m.front).changed();
            changed |= ui.color_edit_button_srgb(&mut m.back).changed();
        });
        ui.end_row();
    });
    m.thickness = m.thickness.clamp(0.02, 60.0);
    m.real_thickness = m.real_thickness.clamp(0.02, 60.0);
    m.grammage = m.grammage.clamp(10.0, 20_000.0);
    changed
}
