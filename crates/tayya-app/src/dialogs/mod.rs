//! Windows that ask for something: new project, layout, export, preferences and the rest.

mod component;
mod editor;
pub mod export;
mod find;
mod help;
mod layout;
pub mod part;
mod plan;
mod prefs;
mod props;
pub mod small;
pub mod studio;
mod wizard;

pub use component::ComponentParams;
pub use editor::{my_components, Editor};
pub use export::{print_pdf, run_from_command_line, Export, Imported, Kind};
pub use find::Find;
pub use help::{About, Topic, VERSION};
pub use layout::{ArrayLayout, AutoLayout, Nesting};
pub use plan::RunPlanner;
pub use prefs::Page;
pub use small::{check, Finding};
pub use wizard::Wizard;

use crate::app::App;
use crate::lang::tr;
use crate::theme::{self, pal};
use crate::widgets::icon_button;
use eframe::egui::{self, vec2, Align, Color32, Frame, Id, Key, Layout, Margin, Modal, Ui};
use std::path::PathBuf;
use tayya_model::Material;

pub enum Dialog {
    New(Box<Wizard>),
    Component(ComponentParams),
    Properties,
    Project,
    Material(Material),
    Layout(ArrayLayout),
    Auto(AutoLayout),
    Nest(Nesting),
    Plan(RunPlanner),
    Export(Export),
    Studio(Box<studio::ClientPicture>),
    Part(Box<part::AddPart>),
    Imported(Imported),
    Preferences(Page),
    Editor(Box<Editor>),
    Contour(f64),
    Find(Find),
    Check(Vec<Finding>),
    Unsaved,
    Rescue(Vec<PathBuf>),
    About(About),
    Licenses,
    Guide(Topic),
}

/// Draws the open dialog. Each one says whether it stays open.
pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(mut d) = app.dialog.take() else { return };
    let stay = match &mut d {
        Dialog::New(w) => w.show(app, ctx),
        Dialog::Component(c) => c.show(app, ctx),
        Dialog::Properties => props::object(app, ctx),
        Dialog::Project => props::project(app, ctx),
        Dialog::Material(m) => props::material(app, ctx, m),
        Dialog::Layout(l) => l.show(app, ctx),
        Dialog::Auto(l) => l.show(app, ctx),
        Dialog::Nest(l) => l.show(app, ctx),
        Dialog::Plan(l) => l.show(app, ctx),
        Dialog::Export(e) => e.show(app, ctx),
        Dialog::Studio(s) => s.show(app, ctx),
        Dialog::Part(p) => p.show(app, ctx),
        Dialog::Imported(i) => i.show(app, ctx),
        Dialog::Preferences(p) => prefs::show(app, ctx, p),
        Dialog::Editor(e) => e.show(app, ctx),
        Dialog::Find(f) => f.show(app, ctx),
        Dialog::Contour(v) => small::contour(app, ctx, v),
        Dialog::Check(list) => small::findings(app, ctx, list),
        Dialog::Unsaved => small::unsaved(app, ctx),
        Dialog::Rescue(list) => small::rescue(app, ctx, list),
        Dialog::About(a) => help::about(app, ctx, a),
        Dialog::Licenses => help::licenses(app, ctx),
        Dialog::Guide(t) => help::guide(app, ctx, t),
    };
    // A dialog may have opened another one in its place.
    if stay && app.dialog.is_none() {
        app.dialog = Some(d);
    }
}

/// A window in front of everything, with a title and a close button. Returns false when it is
/// closed with that button or with Esc.
pub fn window(ctx: &egui::Context, title: &str, size: egui::Vec2, body: impl FnOnce(&mut Ui) -> bool) -> bool {
    let c = theme::of(ctx.global_style().visuals.dark_mode);
    let screen = ctx.content_rect().size() - vec2(40.0, 40.0);
    let size = size.min(screen);
    let shadow = ctx.global_style().visuals.window_shadow;
    let frame = Frame::new().fill(c.panel).corner_radius(8.0).stroke(egui::Stroke::new(1.0, c.line)).shadow(shadow);
    let mut stay = true;
    let had_focus = ctx.memory(|m| m.focused().is_some());
    Modal::new(Id::unique(("dialog", title))).backdrop_color(Color32::from_black_alpha(46)).frame(frame).show(ctx, |ui| {
        ui.set_width(size.x);
        if size.y > 0.0 {
            ui.set_height(size.y);
        }
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        Frame::new().inner_margin(Margin { left: 16, right: 10, top: 9, bottom: 7 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tr(title)).font(theme::strong(theme::LARGE)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, "close", 24.0, false, "").clicked() {
                        stay = false;
                    }
                });
            });
        });
        ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top() - 3.0, egui::Stroke::new(1.0, c.line));
        stay &= body(ui);
    });
    // The first Esc only leaves a text box.
    if ctx.input(|i| i.key_pressed(Key::Escape)) && !had_focus {
        stay = false;
    }
    stay
}

/// Space around the contents of a dialog.
pub fn padded<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new().inner_margin(Margin::symmetric(16, 8)).show(ui, add).inner
}

/// Buttons at the bottom right. The first one drawn stands at the far right.
pub fn buttons<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let c = pal(ui);
    ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), egui::Stroke::new(1.0, c.line));
    ui.add_space(1.0);
    Frame::new()
        .inner_margin(Margin::symmetric(16, 10))
        .show(ui, |ui| ui.allocate_ui_with_layout(vec2(ui.available_width(), 28.0), Layout::right_to_left(Align::Center), add).inner)
        .inner
}

/// The part of a dialog above its buttons takes all the height that is left.
pub fn above_buttons<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let h = (ui.available_height() - 56.0).max(60.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), egui::Sense::hover());
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(Layout::top_down(Align::Min)));
    child.shrink_clip_rect(r);
    add(&mut child)
}
