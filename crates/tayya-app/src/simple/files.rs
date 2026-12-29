//! Step 5: files, sorted by who needs them.

use super::Step;
use crate::app::App;
use crate::command::Cmd;
use crate::dialogs::{export, Kind};
use crate::doc::Doc;
use crate::icons;
use crate::lang::tr;
use crate::theme::{self, pal};
use eframe::egui::{self, pos2, vec2, Align2, Button, FontId, Frame, Margin, Rect, RichText, Sense, Ui};
use tayya_io::{Format, Options};
use tayya_model::Geom;

/// Which drawing a file is made from.
#[derive(Clone, Copy, PartialEq)]
enum From {
    Flat,
    Box3d,
    Sheet,
    /// The flat box on paper with its sizes and a title.
    Paper,
}

/// What a file holds besides the lines. Its row shows only when the box has it.
#[derive(Clone, Copy, PartialEq)]
enum Extra {
    None,
    Braille,
    Glue,
}

struct Row {
    icon: &'static str,
    name: &'static str,
    about: &'static str,
    from: From,
    dims: bool,
    artwork: bool,
    extra: Extra,
    kinds: &'static [Kind],
    /// Added to the file's name.
    end: &'static str,
}

const PDF: Kind = Kind::Flat(Format::Pdf);
const DXF: Kind = Kind::Flat(Format::Dxf);
const DWG: Kind = Kind::Flat(Format::Dwg);
const CF2: Kind = Kind::Flat(Format::Cf2);
const AI: Kind = Kind::Flat(Format::Ai);
const SVG: Kind = Kind::Flat(Format::Svg);

const GROUPS: &[(&str, &[Row])] = &[
    (
        "For the printer",
        &[
            Row {
                icon: "layout",
                name: "The whole sheet with the artwork",
                about: "All boxes in their places, in real size.",
                from: From::Sheet,
                dims: false,
                artwork: true,
                extra: Extra::None,
                kinds: &[PDF, AI],
                end: "sheet",
            },
            Row {
                icon: "image",
                name: "One box with the artwork",
                about: "For printers who make their own sheet layout.",
                from: From::Flat,
                dims: false,
                artwork: true,
                extra: Extra::None,
                kinds: &[PDF, AI],
                end: "artwork",
            },
        ],
    ),
    (
        "For the die maker",
        &[
            Row {
                icon: "dieboard",
                name: "Cutting and creasing lines of the sheet",
                about: "Only the lines, each kind on its own layer.",
                from: From::Sheet,
                dims: false,
                artwork: false,
                extra: Extra::None,
                kinds: &[DXF, DWG, CF2, PDF],
                end: "die",
            },
            Row {
                icon: "cut",
                name: "Cutting and creasing lines of one box",
                about: "Also for a sample on the cutting table.",
                from: From::Flat,
                dims: false,
                artwork: false,
                extra: Extra::None,
                kinds: &[DXF, DWG, CF2, PDF],
                end: "die, one box",
            },
            Row {
                icon: "arc-tangent",
                name: "Bending list for the steel",
                about: "Every knife and rule of the sheet: length, bends and bridges.",
                from: From::Sheet,
                dims: false,
                artwork: false,
                extra: Extra::None,
                kinds: &[Kind::Steel, Kind::SteelTable],
                end: "steel",
            },
            Row {
                icon: "braille",
                name: "Braille dots of the sheet",
                about: "For the embossing tool, with the cutting lines to place it.",
                from: From::Sheet,
                dims: false,
                artwork: false,
                extra: Extra::Braille,
                kinds: &[DXF, DWG, PDF],
                end: "braille",
            },
            Row {
                icon: "glue",
                name: "Glue areas of one box",
                about: "For the folding and gluing machine, on their own layer.",
                from: From::Flat,
                dims: false,
                artwork: false,
                extra: Extra::Glue,
                kinds: &[PDF, DXF, DWG],
                end: "glue",
            },
        ],
    ),
    (
        "For the customer",
        &[
            Row {
                icon: "box3d",
                name: "The box in 3D",
                about: "The web page turns and folds, also on a phone.",
                from: From::Box3d,
                dims: false,
                artwork: true,
                extra: Extra::None,
                kinds: &[Kind::Web, Kind::Picture, Kind::Video, Kind::Pdf3d],
                end: "3D",
            },
            Row {
                icon: "dim-linear",
                name: "Drawing with sizes",
                about: "On paper, with the board and the date.",
                from: From::Paper,
                dims: true,
                artwork: false,
                extra: Extra::None,
                kinds: &[PDF],
                end: "drawing",
            },
        ],
    ),
    (
        "For the designer",
        &[Row {
            icon: "edit",
            name: "Template for the artwork",
            about: "The flat box in real size, to draw on.",
            from: From::Flat,
            dims: false,
            artwork: false,
            extra: Extra::None,
            kinds: &[PDF, AI, SVG],
            end: "template",
        }],
    ),
];

/// What stands on the button of a format.
fn button(k: Kind) -> &'static str {
    match k {
        Kind::Web => "Web page",
        Kind::Picture => "Picture",
        Kind::Video => "Film",
        Kind::Pdf3d => "3D PDF",
        Kind::Steel => "PDF",
        Kind::SteelTable => "Excel",
        Kind::Flat(Format::Ai) => "Illustrator",
        Kind::Flat(f) => match f {
            Format::Pdf => "PDF",
            Format::Dxf => "DXF",
            Format::Dwg => "DWG",
            Format::Cf2 => "CF2",
            _ => "SVG",
        },
        _ => "File",
    }
}

pub fn show(app: &mut App, ui: &mut Ui) {
    // Below the list, so that nothing in it moves under the mouse.
    if app.simple.saved.is_some() || !app.jobs.list.is_empty() {
        egui::Panel::bottom("saved file")
            .frame(Frame::new().fill(pal(ui).panel).inner_margin(Margin::symmetric(16, 10)))
            .show_separator_line(true)
            .show(ui, |ui| saved(app, ui));
    }
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let w = ui.available_width().min(820.0);
        let left = ((ui.available_width() - w) / 2.0).max(16.0);
        ui.horizontal(|ui| {
            ui.add_space(left);
            ui.vertical(|ui| {
                ui.set_width(w - 32.0);
                ui.add_space(18.0);
                super::part_box(app, ui, 320.0);
                let braille = has_braille(app);
                let glue = app.with_doc(|_, d| d.root().is_some_and(|r| !d.glue(r).is_empty())).unwrap_or(false);
                problems(app, ui);
                let has = |e: Extra| match e {
                    Extra::None => true,
                    Extra::Braille => braille,
                    Extra::Glue => glue,
                };
                for (who, rows) in GROUPS {
                    ui.add_space(18.0);
                    ui.label(RichText::new(tr(*who)).font(theme::strong(theme::HEAD)));
                    ui.add_space(4.0);
                    for r in rows.iter().filter(|r| has(r.extra)) {
                        row(app, ui, r);
                    }
                }
                ui.add_space(24.0);
            });
        });
    });
}

fn has_braille(app: &App) -> bool {
    let here = |d: &Doc| d.root().and_then(|r| d.project.one_up(r)).is_some_and(|o| o.free.iter().any(|o| matches!(&o.geom, Geom::Code(c) if c.is_braille())));
    app.doc().is_some_and(here)
}

fn row(app: &mut App, ui: &mut Ui, r: &Row) {
    let c = pal(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
    icons::draw(ui.painter(), Rect::from_center_size(rect.left_center() + vec2(16.0, 0.0), vec2(24.0, 24.0)), r.icon, c, false);
    ui.painter().text(rect.left_center() + vec2(44.0, -9.0), Align2::LEFT_CENTER, tr(r.name), FontId::proportional(theme::LARGE), c.ink);
    ui.painter().text(rect.left_center() + vec2(44.0, 10.0), Align2::LEFT_CENTER, tr(r.about), FontId::proportional(theme::TEXT), c.muted);
    let area = Rect::from_min_max(pos2(rect.center().x, rect.top()), rect.max);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::right_to_left(egui::Align::Center)));
    child.spacing_mut().item_spacing.x = 6.0;
    let mut go = None;
    for k in r.kinds.iter().rev() {
        let b = child.add(Button::new(tr(button(*k))).min_size(vec2(64.0, 34.0)));
        let name = format!("{}: {}", r.name, button(*k));
        b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
        if b.clicked() {
            go = Some(*k);
        }
    }
    if let Some(k) = go {
        save(app, ui.ctx(), r, k);
    }
}

fn save(app: &mut App, ctx: &egui::Context, r: &Row, k: Kind) {
    app.simple.saved = None;
    // A sheet or a 3D drawing that nobody opened yet is made on the way.
    let step = match r.from {
        From::Box3d => Step::Box3d,
        From::Sheet => Step::Sheet,
        _ => Step::Files,
    };
    app.go_to_step(step);
    let id = app.doc().map(|d| d.active);
    let right = match (r.from, app.doc()) {
        (From::Box3d, Some(d)) => d.is_3d(),
        (From::Sheet, Some(d)) => matches!(d.kind(), Some(tayya_model::DrawingKind::Layout(_))),
        (_, d) => d.is_some_and(Doc::is_one_up),
    };
    app.go_to_step(Step::Files);
    if let (Some(id), true) = (id, right) {
        let o = Options { dims: r.dims, artwork: r.artwork, braille: r.extra == Extra::Braille, ..Default::default() };
        let k = if r.from == From::Paper { Kind::Paper } else { k };
        export::quick(app, ctx, id, k, o, r.extra == Extra::Glue, r.end);
    } else if r.from == From::Sheet {
        app.fail("This box fits on none of the sheets. Use the files for one box.");
    }
}

/// What is being made now, or the file that was written last and the way to it.
fn saved(app: &mut App, ui: &mut Ui) {
    let c = pal(ui);
    let w = ui.available_width().min(788.0);
    ui.horizontal(|ui| {
        ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
        ui.allocate_ui_with_layout(vec2(w, 32.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !app.jobs.list.is_empty() {
                crate::shell::running(app, ui);
                return;
            }
            let Some(p) = app.simple.saved.clone() else { return };
            if ui.button(tr("Show in its folder")).clicked() {
                if let Err(e) = crate::jobs::show_in_folder(&p) {
                    app.fail(e);
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                icons::draw(ui.painter(), r, "check", c, false);
                ui.label(RichText::new(tr(format!("Saved {}", p.file_name().unwrap_or_default().to_string_lossy()))).size(theme::LARGE));
            });
        });
    });
}

fn problems(app: &mut App, ui: &mut Ui) {
    let c = pal(ui);
    let print = app.simple.check.report().map_or(0, |r| r.findings.iter().filter(|f| f.serious).count());
    if print > 0 {
        ui.horizontal(|ui| {
            let words = if print == 1 { "The artwork has 1 problem".to_string() } else { format!("The artwork has {print} problems") };
            ui.label(RichText::new(tr(words)).size(theme::LARGE).color(c.bad));
            if ui.button(tr("Look at them")).clicked() {
                app.go_to_step(Step::Artwork);
                super::check::open(app);
            }
        });
    }
    let n = app.with_doc(|_, d| d.derive(d.active).problems.len() + crate::dialogs::small::codes(d).len()).unwrap_or(0);
    if n == 0 {
        return;
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr(if n == 1 { "1 problem".to_string() } else { format!("{n} problems") })).size(theme::LARGE).color(c.bad));
        if ui.button(tr("Look at it first")).clicked() {
            app.queue.push(Cmd::CheckDesign);
        }
    });
}
