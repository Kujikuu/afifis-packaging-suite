//! The easy view, which the program starts with: one box, five steps in a row, and for every step
//! only what it needs. Every other tool is one button away ("All tools").

mod artwork;
mod box3d;
mod check;
mod files;
mod machine;
mod parts;
mod sheet;
mod size;
mod widgets;

use crate::app::App;
use crate::command::Cmd;
use crate::doc::Doc;
use crate::lang::tr;
use crate::theme::{self, pal};
use crate::thumbs::Source;
use crate::tools::Tool;
use crate::widgets::{icon_button, primary};
use crate::{canvas, icons, shell, start, view3d};
use eframe::egui::{self, pos2, vec2, Align, Align2, FontId, Frame, Id, Layout, Margin, Panel, Rect, RichText, Sense, Ui, Vec2};
use std::path::PathBuf;
use tayya_model::{DrawingId, DrawingKind};

pub use artwork::{code_name, cover, put_on_side, side_at};
pub use check::mark as mark_findings;
pub use parts::has_sizes;
pub use widgets::{choice, size_box, wide_button};

/// The way from a box to a finished file.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Step {
    #[default]
    Size,
    Artwork,
    Box3d,
    Sheet,
    Files,
}

impl Step {
    pub const ALL: [Step; 5] = [Step::Size, Step::Artwork, Step::Box3d, Step::Sheet, Step::Files];
    pub fn name(self) -> &'static str {
        match self {
            Step::Size => "Box size",
            Step::Artwork => "Artwork",
            Step::Box3d => "3D",
            Step::Sheet => "Sheet and cost",
            Step::Files => "Files",
        }
    }
    fn next(self) -> Option<Step> {
        Step::ALL.iter().copied().skip_while(|s| *s != self).nth(1)
    }
}

/// What the easy view remembers while the program runs.
#[derive(Default)]
pub struct Simple {
    pub step: Step,
    /// The start page is shown although a project is open.
    pub home: bool,
    /// Size whose box gets the cursor, by the name of its parameter.
    pub focus: Option<String>,
    /// Part of the box that was clicked.
    pub part: Option<u32>,
    /// The next click on a side of the box puts the chosen picture there.
    pub to_side: bool,
    /// The last file that was written.
    pub saved: Option<PathBuf>,
    /// Another box of the project that was asked for. It opens with its sizes.
    pub go_to: Option<DrawingId>,
    preview: box3d::Preview,
    sheets: sheet::Choices,
    pub check: check::Check,
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let c = pal(ui);
    if let Some(root) = app.simple.go_to.take() {
        app.go_to_part(root, Step::Size);
    }
    if matches!(app.simple.step, Step::Artwork | Step::Box3d | Step::Files) {
        check::keep_up(app, ui.ctx());
    }
    let open = app.doc().is_some() && !app.simple.home;
    Panel::top("simple bar").frame(Frame::new().fill(c.chrome).inner_margin(Margin::symmetric(10, 0))).exact_size(52.0).show(ui, |ui| bar(app, ui, open));
    if !open {
        egui::CentralPanel::default().frame(Frame::new().fill(c.panel)).show(ui, |ui| start::show(app, ui));
        return;
    }
    if app.simple.step == Step::Files {
        egui::CentralPanel::default().frame(Frame::new().fill(c.panel)).show(ui, |ui| files::show(app, ui));
        return;
    }
    Panel::bottom("simple status")
        .frame(Frame::new().fill(c.chrome).inner_margin(Margin::symmetric(12, 2)))
        .exact_size(28.0)
        .show(ui, |ui| shell::status(app, ui));
    Panel::right("simple side").frame(Frame::new().fill(c.panel)).resizable(false).exact_size(330.0).show(ui, |ui| side(app, ui));
    let flat = matches!(app.simple.step, Step::Size | Step::Artwork);
    if flat {
        Panel::left("simple tools")
            .frame(Frame::new().fill(c.chrome).inner_margin(Margin::symmetric(5, 8)))
            .resizable(false)
            .exact_size(84.0)
            .show(ui, |ui| tools(app, ui));
    }
    if flat && app.doc().is_some_and(|d| d.tool.tool != Tool::Select) {
        Panel::top("simple values").frame(Frame::new().fill(c.panel).inner_margin(Margin::symmetric(12, 0))).exact_size(40.0).show(ui, |ui| running(app, ui));
    }
    egui::CentralPanel::default().frame(Frame::new().fill(c.canvas)).show(ui, |ui| {
        shell::remember_canvas(ui.max_rect());
        if app.doc().is_some_and(Doc::is_3d) {
            crate::mirror::keep_live(ui, ui.max_rect(), |ui| view3d::show(app, ui));
        } else {
            crate::mirror::keep_live(ui, ui.max_rect(), |ui| canvas::show(app, ui));
        }
    });
}

// ---- The bar on top ---------------------------------------------------------------------------

fn bar(app: &mut App, ui: &mut Ui, open: bool) {
    let whole = ui.max_rect();
    let mut free = whole.x_range();
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if app.doc().is_some() {
            let home = app.simple.home;
            if icon_button(ui, "home", 34.0, home, if home { "Back to the box" } else { "All boxes" }).clicked() {
                app.simple.home = !home;
            }
            ui.add_space(4.0);
        }
        free.min = if app.system_menus { ui.cursor().left() } else { crate::menus::short(app, ui) } + 8.0;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let all = ui.add(egui::Button::new(tr("All tools")).min_size(vec2(0.0, 30.0))).on_hover_text(tr("Shows every drawing, die and machine tool"));
            if all.clicked() {
                app.queue.push(Cmd::ToggleSimple);
            }
            if open {
                ui.add_space(6.0);
                for c in [Cmd::Save, Cmd::Redo, Cmd::Undo] {
                    crate::toolbar::tool_button(app, ui, c, 34.0);
                }
            }
            free.max = ui.min_rect().left() - 8.0;
        });
    });
    if open {
        steps(app, ui, whole, free);
    }
}

/// The steps in the middle of the bar. Each can be opened at any time. `free` is what the menus and
/// the buttons leave, and the steps move closer together when it is short.
fn steps(app: &mut App, ui: &mut Ui, bar: Rect, free: egui::Rangef) {
    let c = pal(ui);
    let now = app.simple.step;
    let text: Vec<_> = Step::ALL
        .iter()
        .map(|s| crate::rtl::line(ui.painter(), &tr(s.name()), if *s == now { theme::strong(theme::LARGE) } else { FontId::proportional(theme::LARGE) }, c.ink))
        .collect();
    let words: f32 = text.iter().map(|g| g.size().x).sum();
    let ease = ((free.span() - words - 5.0 * 12.0 - 4.0 * 14.0) / (5.0 * 16.0 + 4.0 * 8.0)).clamp(0.0, 1.0);
    let (room, gap) = (12.0 + 16.0 * ease, 14.0 + 8.0 * ease);
    let wide = words + room * 5.0 + gap * 4.0;
    // In the middle of the window, unless the menus or the buttons need the place.
    let mut x = (bar.center().x - wide / 2.0).min(free.max - wide).max(free.min);
    for (i, (s, g)) in Step::ALL.into_iter().zip(text).enumerate() {
        let r = Rect::from_min_size(pos2(x, bar.top() + 9.0), vec2(g.size().x + room, 34.0));
        let resp = ui.interact(r, Id::unique(("step", i)), Sense::click());
        let on = s == now;
        if on || resp.hovered() {
            ui.painter().rect_filled(r, 7.0, if on { c.accent_soft } else { c.hover });
        }
        let ink = if on { c.accent } else { c.ink };
        ui.painter().galley_with_override_text_color(r.center() - g.size() / 2.0, g, ink);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, s.name()));
        if resp.clicked() {
            app.go_to_step(s);
        }
        x = r.right() + gap;
        if i < 4 {
            let m = pos2(r.right() + gap / 2.0, r.center().y);
            icons::draw_in(ui.painter(), Rect::from_center_size(m, Vec2::splat(14.0)), "right", c.muted.gamma_multiply(0.7));
        }
    }
}

// ---- Tools on the left ------------------------------------------------------------------------

fn tools(app: &mut App, ui: &mut Ui) {
    use Cmd::*;
    // Short names, as they are in every drawing program.
    let list: &[(Cmd, &str)] = if app.simple.step == Step::Artwork {
        &[(Select, "Select"), (Image, "Picture"), (Text, "Text"), (Barcode, "Barcode"), (QrCode, "QR code"), (Braille, "Braille"), (Measure, "Measure")]
    } else {
        &[
            (Select, "Select"),
            (Line, "Line"),
            (Rectangle, "Rectangle"),
            (Circle, "Circle"),
            (Hole, "Hole"),
            (EuroHole, "Hook hole"),
            (Fillet, "Round"),
            (Trim, "Trim"),
            (Measure, "Measure"),
        ]
    };
    ui.spacing_mut().item_spacing.y = 2.0;
    let c = pal(ui);
    for (cmd, name) in list {
        let on = app.is_on(*cmd);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
        if on || resp.hovered() {
            ui.painter().rect_filled(r, 6.0, if on { c.accent_soft } else { c.hover });
        }
        icons::draw_in(
            ui.painter(),
            Rect::from_center_size(pos2(r.center().x, r.top() + 19.0), Vec2::splat(24.0)),
            cmd.icon(),
            if on { c.accent } else { c.ink },
        );
        let mut job = egui::text::LayoutJob::simple(tr(*name), FontId::proportional(theme::NOTE), if on { c.accent } else { c.ink }, r.width());
        job.halign = Align::Center;
        job.wrap.max_rows = 1;
        let g = crate::rtl::fix(ui.painter().layout_job(job));
        ui.painter().galley(pos2(r.center().x, r.top() + 35.0), g, c.ink);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, *name));
        if resp.on_hover_text(tr(cmd.about())).clicked() {
            app.queue.push(*cmd);
        }
    }
}

/// What the running tool wants to know: which kind of line it draws, and its sizes.
fn running(app: &mut App, ui: &mut Ui) {
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if app.doc().is_some_and(|d| matches!(d.tool.tool, Tool::Line | Tool::Rectangle | Tool::Circle)) {
            app.with_doc(|_, d| {
                if let Some(s) = parts::line_kinds(ui, d, d.style) {
                    d.style = s;
                }
            });
            ui.add_space(10.0);
        }
        app.with_doc(|app, d| shell::tool_values(app, d, ui));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(egui::Button::new(tr("Done")).min_size(vec2(64.0, 28.0))).clicked() {
                app.queue.push(Cmd::Select);
            }
        });
    });
}

// ---- The side ---------------------------------------------------------------------------------

/// Which box of the project is open, when there are more: the main one, a tray, a header...
pub(super) fn part_box(app: &mut App, ui: &mut Ui, wide: f32) {
    let Some(d) = app.doc().filter(|d| d.project.parts().nth(1).is_some()) else { return };
    let now = d.root().unwrap_or(d.active);
    let list: Vec<(DrawingId, String)> =
        d.project.parts().map(|(id, x, one)| (id, if one.own.is_none() { d.project.name.clone() } else { x.name.clone() })).collect();
    let name = list.iter().find(|p| p.0 == now).map_or(String::new(), |p| p.1.clone());
    let mut to = None;
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 34.0;
        ui.spacing_mut().button_padding.x = 10.0;
        crate::widgets::combo("part of the project").width(wide).height(420.0).selected_text(RichText::new(tr(&name)).size(theme::LARGE)).show_ui(ui, |ui| {
            ui.set_min_width(wide - 12.0);
            for (id, name) in &list {
                if ui.selectable_label(*id == now, tr(name)).clicked() && *id != now {
                    to = Some(*id);
                }
            }
        });
    });
    if let Some(root) = to {
        app.go_to_part(root, app.simple.step);
    }
}

fn side(app: &mut App, ui: &mut Ui) {
    let c = pal(ui);
    let step = app.simple.step;
    if let Some(next) = step.next() {
        Panel::bottom("next step").frame(Frame::new().fill(c.panel).inner_margin(Margin::symmetric(18, 12))).show(ui, |ui| {
            let name = format!("Next: {}", next.name());
            let r = ui.scope(|ui| {
                ui.spacing_mut().button_padding = vec2(12.0, 9.0);
                ui.vertical_centered_justified(|ui| primary(ui, &name)).inner
            });
            if r.inner.clicked() && !ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                app.go_to_step(next);
            }
        });
    }
    egui::CentralPanel::default().frame(Frame::new().fill(c.panel)).show(ui, |ui| {
        let r = ui.available_rect_before_wrap();
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(r));
        ui.shrink_clip_rect(r);
        if app.doc().is_some_and(|d| d.project.parts().nth(1).is_some()) {
            Frame::new().inner_margin(Margin { left: 18, right: 18, top: 10, bottom: 8 }).show(ui, |ui| part_box(app, ui, 294.0));
        }
        // The small box takes the room that the settings leave, so the panel is never half empty.
        // That is worked out when the step opens. After that nothing moves under the mouse.
        let grows = step == Step::Size || step == Step::Artwork && !artwork::any(app);
        let checking = app.simple.check.open && matches!(step, Step::Artwork | Step::Box3d);
        let (kept, state) = (Id::unique("side height"), (app.at, step, ui.available_height() as i32, app.doc().map_or(0, |d| d.table().rows.len())));
        let known = ui.data(|d| d.get_temp::<((usize, Step, i32, usize), f32)>(kept)).filter(|k| k.0 == state);
        if matches!(step, Step::Size | Step::Artwork) {
            let room = ui.available_height() - known.map_or(420.0, |k| k.1);
            box3d::preview(app, ui, if grows { room.clamp(200.0, 380.0).round() } else { 215.0 });
        }
        let list = egui::ScrollArea::vertical().id_salt(("side", step as u8, checking)).auto_shrink(false).show(ui, |ui| {
            Frame::new().inner_margin(Margin::symmetric(18, 12)).show(ui, |ui| {
                ui.set_width(294.0);
                ui.spacing_mut().item_spacing = vec2(8.0, 7.0);
                ui.spacing_mut().button_padding = vec2(12.0, 6.0);
                match step {
                    _ if checking => check::show(app, ui),
                    Step::Size => size::show(app, ui),
                    Step::Artwork => artwork::show(app, ui),
                    Step::Box3d => box3d::show(app, ui),
                    Step::Sheet => sheet::show(app, ui),
                    Step::Files => {}
                }
            });
        });
        if known.is_none() {
            ui.data_mut(|d| d.insert_temp(kept, (state, list.content_size.y)));
            ui.ctx().request_repaint();
        }
    });
}

/// The project's name, which can be typed over.
fn name_box(ui: &mut Ui, d: &mut Doc) {
    let id = Id::unique("project name");
    let mut t = d.project.name.clone();
    let ink = pal(ui).ink;
    let mut order = crate::rtl::layouter(theme::strong(theme::HEAD), ink);
    let edit = egui::TextEdit::singleline(&mut t).layouter(&mut order).desired_width(290.0).clip_text(true);
    let edit = if ui.memory(|m| m.has_focus(id)) { edit } else { edit.frame(Frame::NONE.inner_margin(Margin::symmetric(0, 4))) };
    if theme::field(ui, |ui| crate::rtl::edit(ui, id, &d.project.name, edit)).on_hover_text(tr("Click to change the name")).changed() && !t.trim().is_empty() {
        d.change_typed("Rename", "name", |p| p.name = t);
    }
}

// ---- Moving between the steps -----------------------------------------------------------------

impl App {
    /// Opens another box of the project at this step.
    pub fn go_to_part(&mut self, root: DrawingId, s: Step) {
        if let Some(d) = self.doc_mut() {
            d.go_to(root);
        }
        self.go_to_step(s);
        self.fit = true;
    }

    /// Opens a step, and makes its drawing the first time.
    pub fn go_to_step(&mut self, s: Step) {
        self.simple.home = false;
        self.simple.part = None;
        self.simple.to_side = false;
        let changed = self.simple.step != s;
        self.simple.step = s;
        let root = self.doc().and_then(Doc::root);
        let Some(root) = root.or_else(|| self.doc()?.project.drawings.first().map(|d| d.id)) else { return };
        let to = match s {
            Step::Size | Step::Artwork | Step::Files => Some(root),
            Step::Box3d => self.model_of(root),
            Step::Sheet => {
                if self.sheet_of(root).is_none() {
                    sheet::first(self, root);
                }
                // A box that is too big for every sheet stays in sight as it is.
                self.sheet_of(root).or(Some(root))
            }
        };
        let Some(id) = to else { return };
        let same = self.doc().is_some_and(|d| d.active == id);
        if let Some(d) = self.doc_mut() {
            d.go_to(id);
            d.tool.start(Tool::Select);
            if changed {
                d.sel.clear();
            }
            d.sel.clear();
        }
        if !same || changed {
            self.fit = true;
        }
        self.after_switch();
        self.simple.step = s;
    }

    /// The 3D drawing of a box. It is made the first time.
    fn model_of(&mut self, root: DrawingId) -> Option<DrawingId> {
        let d = self.doc_mut()?;
        if d.project.model_of(root).is_none() {
            d.version += 1;
        }
        Some(d.project.make_model(root))
    }
    /// The 3D drawing for the small picture. Making it is not a change of the project.
    fn quiet_model(&mut self, root: DrawingId) -> Option<DrawingId> {
        self.model_of(root)
    }
    fn sheet_of(&self, root: DrawingId) -> Option<DrawingId> {
        self.doc()?.project.drawings.iter().find(|x| matches!(&x.kind, DrawingKind::Layout(l) if l.source == root)).map(|x| x.id)
    }

    /// Follows a change of the open drawing that came from somewhere else, like Undo.
    pub fn step_of_drawing(&mut self) {
        let Some(kind) = self.doc().and_then(Doc::kind) else { return };
        let fits = match kind {
            DrawingKind::OneUp(_) => matches!(self.simple.step, Step::Size | Step::Artwork | Step::Files),
            DrawingKind::Model3D(_) => self.simple.step == Step::Box3d,
            DrawingKind::Layout(_) => self.simple.step == Step::Sheet,
            _ => self.simple.step == Step::Files,
        };
        if !fits {
            self.simple.step = match kind {
                DrawingKind::OneUp(_) => Step::Size,
                DrawingKind::Model3D(_) => Step::Box3d,
                DrawingKind::Layout(_) => Step::Sheet,
                _ => Step::Files,
            };
        }
    }

    #[cfg(test)]
    pub fn start_from(&mut self, s: &Source) {
        self.start_with(s, s.open(None).map(|(p, id)| (p, id, true)));
    }

    /// Starts a box from a design with one click. The cursor waits in the first size. The flag says
    /// whether the box has the size that was asked for.
    pub fn start_with(&mut self, s: &Source, made: Result<(tayya_model::Project, u32, bool), String>) {
        let (mut p, id, fits) = match made {
            Ok(m) => m,
            Err(e) => return self.fail(e),
        };
        if let Source::Library(d) = s {
            p.name = tr(d.everyday());
        }
        p.info.author = self.prefs.author.clone();
        p.info.company = self.prefs.company.clone();
        p.make_model(id);
        // A design that was only looked at makes room for the next one.
        if self.doc().is_some_and(|d| !d.dirty && d.path.is_none()) {
            self.close_now();
        }
        self.simple.focus = p.params.rows.iter().find(|r| r.group == "Main" && !r.hidden && !r.yes_no).map(|r| r.name.clone());
        self.simple.step = Step::Size;
        self.add_doc(Doc::new(p, id));
        let focus = self.simple.focus.take();
        self.go_to_step(Step::Size);
        self.simple.focus = focus;
        if !fits {
            self.tell(NOT_IN_THAT_SIZE);
        }
    }
}

/// Said when a box opens with its own sizes in place of the ones in the search.
pub const NOT_IN_THAT_SIZE: &str = "This design can't be made in the size you wrote, so it opened in its usual size.";

/// A heading in the side panel.
pub fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    let g = crate::rtl::line(ui.painter(), &tr(text), theme::strong(theme::LARGE), pal(ui).ink);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + 2.0), Sense::hover());
    ui.painter().galley(r.min, g, pal(ui).ink);
}

/// A fact with its value at the other end of the line.
fn fact(ui: &mut Ui, name: &str, value: &str, strong: bool) {
    let c = pal(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, tr(name), FontId::proportional(theme::LARGE), c.muted);
    ui.painter().text(
        r.right_center(),
        Align2::RIGHT_CENTER,
        tr(value),
        if strong { theme::strong(theme::LARGE) } else { FontId::proportional(theme::LARGE) },
        c.ink,
    );
}

/// Small grey text that may take several lines.
fn hint(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(tr(text)).size(theme::TEXT).color(pal(ui).muted));
}
