//! About the program, the guide, and what a new version brought.

use super::{above_buttons, buttons, padded, window};
use crate::app::App;
use crate::brand::{self, Logo};
use crate::lang::tr;
use crate::theme::{self, pal};
use crate::widgets::{list_row, plain, primary};
use crate::{icons, jobs};
use eframe::egui::{self, pos2, vec2, CornerRadius, Frame, Margin, Panel, Rect, RichText, ScrollArea, Sense, Ui, Vec2};
use std::path::Path;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const SITE: &str = "https://afifistudio.com";
const SOURCE: &str = env!("CARGO_PKG_REPOSITORY");
/// Everything in the program that other people made, with their licences.
const LICENSES: &str = include_str!("../../../../packaging/licenses.txt");

// ---- About ------------------------------------------------------------------------------------

/// `Some(true)` after the details were copied.
pub struct About {
    pub copied: bool,
}

pub fn about(app: &mut App, ctx: &egui::Context, a: &mut About) -> bool {
    window(ctx, "About", vec2(440.0, 0.0), |ui| {
        // His logo on black, from edge to edge.
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 196.0), Sense::hover());
        let r = r.translate(vec2(0.0, -8.0));
        ui.painter().rect_filled(r, CornerRadius::ZERO, brand::BLACK);
        brand::draw(ui.painter(), Logo::Icon, r.center() - vec2(0.0, 28.0), 72.0, brand::STONE);
        ui.painter().text(r.center() + vec2(0.0, 46.0), egui::Align2::CENTER_CENTER, brand::NAME, theme::strong(19.0), brand::LIGHT);
        let version = crate::rtl::line(ui.painter(), &tr(format!("Version {VERSION}")), egui::FontId::proportional(theme::TEXT), brand::STONE);
        ui.painter().galley(r.center() + vec2(-version.size().x / 2.0, 62.0), version, brand::STONE);
        let mut next = None;
        padded(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (icon, name, more, what) in [
                ("globe", "Afifi's website", "afifistudio.com", Next::Site),
                ("news", "What's new", "", Next::News),
                ("code", "Source code", "GPL-3.0", Next::Source),
                ("text", "Fonts, icons and libraries", "", Next::Licenses),
            ] {
                if row(ui, icon, name, more) {
                    next = Some(what);
                }
            }
        });
        match next {
            Some(w @ (Next::Site | Next::Source)) => {
                let page = if matches!(w, Next::Site) { SITE } else { SOURCE };
                if let Err(e) = jobs::open_with_system(Path::new(page)) {
                    app.fail(e);
                }
            }
            Some(Next::News) => app.dialog = Some(super::Dialog::Guide(Topic::News)),
            Some(Next::Licenses) => app.dialog = Some(super::Dialog::Licenses),
            None => {}
        }
        buttons(ui, |ui| {
            let stay = !primary(ui, "Close").clicked();
            let copy = plain(ui, if a.copied { "Copied" } else { "Copy details" });
            if copy.on_hover_text(tr("Version and computer, for reporting a problem")).clicked() {
                ui.ctx().copy_text(details(app, ui.ctx()));
                a.copied = true;
            }
            stay
        })
    })
}

enum Next {
    Site,
    Source,
    News,
    Licenses,
}

/// A line that opens something. The whole of it can be clicked.
fn row(ui: &mut Ui, icon: &str, name: &str, more: &str) -> bool {
    let c = pal(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r.expand2(vec2(8.0, 0.0)), 6.0, c.hover);
    }
    icons::draw_in(ui.painter(), Rect::from_center_size(pos2(r.left() + 9.0, r.center().y), Vec2::splat(18.0)), icon, c.ink);
    let text = |t: &str, ink| crate::rtl::line(ui.painter(), &tr(t), egui::FontId::proportional(theme::LARGE), ink);
    let g = text(name, c.ink);
    ui.painter().galley(pos2(r.left() + 30.0, r.center().y - g.size().y / 2.0), g, c.ink);
    let g = text(more, c.muted);
    ui.painter().galley(pos2(r.right() - 24.0 - g.size().x, r.center().y - g.size().y / 2.0), g, c.muted);
    icons::draw_in(ui.painter(), Rect::from_center_size(pos2(r.right() - 6.0, r.center().y), Vec2::splat(14.0)), "right", c.muted);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    resp.clicked()
}

/// What helps to find a fault. Nothing about the person or their files.
fn details(app: &App, ctx: &egui::Context) -> String {
    let screen = ctx.content_rect().size() * ctx.pixels_per_point();
    format!(
        "{} {VERSION}\nSystem: {} {}\nWindow: {} x {} at {:.0}%\nLanguage: {}\nView: {}{}{}",
        brand::NAME,
        std::env::consts::OS,
        std::env::consts::ARCH,
        screen.x.round(),
        screen.y.round(),
        ctx.pixels_per_point() * 100.0,
        if app.prefs.arabic { "Arabic" } else { "English" },
        if app.prefs.simple { "easy" } else { "all tools" },
        if app.prefs.dark { ", dark" } else { "" },
        crate::safety::last_fault().map_or(String::new(), |f| format!("\nLast fault: {f}")),
    )
}

pub fn licenses(app: &mut App, ctx: &egui::Context) -> bool {
    let stay = window(ctx, "Fonts, icons and libraries", vec2(760.0, 560.0), |ui| {
        above_buttons(ui, |ui| {
            let lines: Vec<&str> = LICENSES.lines().collect();
            let font = egui::FontId::monospace(theme::NOTE);
            let high = ui.fonts_mut(|f| f.row_height(&font));
            let ink = pal(ui).ink;
            // The licences are in English, so they stay on the left.
            let r = ui.max_rect();
            crate::mirror::keep_live(ui, r, |ui| {
                ScrollArea::vertical().auto_shrink(false).show_rows(ui, high, lines.len(), |ui, rows| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for l in &lines[rows] {
                        ui.horizontal(|ui| {
                            ui.add_space(16.0);
                            ui.add(egui::Label::new(RichText::new(*l).font(font.clone()).color(ink)).extend());
                        });
                    }
                });
            });
        });
        buttons(ui, |ui| !primary(ui, "Close").clicked())
    });
    if !stay && app.dialog.is_none() {
        app.dialog = Some(super::Dialog::About(About { copied: false }));
    }
    stay
}

// ---- The guide --------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Topic {
    Steps,
    Mouse,
    Artwork,
    Files,
    Own,
    Trouble,
    News,
}

impl Topic {
    const ALL: [Topic; 7] = [Topic::Steps, Topic::Mouse, Topic::Artwork, Topic::Files, Topic::Own, Topic::Trouble, Topic::News];

    fn name(self) -> &'static str {
        match self {
            Topic::Steps => "The five steps",
            Topic::Mouse => "Mouse and keys",
            Topic::Artwork => "Artwork that fits",
            Topic::Files => "Who gets which file",
            Topic::Own => "Your own boxes",
            Topic::Trouble => "If something goes wrong",
            Topic::News => "What's new",
        }
    }

    /// An icon, a few words, and what they mean.
    #[rustfmt::skip]
    fn lines(self) -> &'static [(&'static str, &'static str, &'static str)] {
        match self {
            Topic::Steps => &[
                ("flat", "Box size", "Describe your product or choose a box, then type its length, width and height. The drawing follows while you type. Click a flap to change only that flap."),
                ("image", "Artwork", "Drop your design on the window: PDF, Illustrator, SVG, PNG or JPEG. It covers the box, and you can move it or put it on one side."),
                ("box3d", "3D", "Fold the box, turn it around, and put a product inside. Save a picture, a film or a web page for your customer."),
                ("layout", "Sheet and cost", "Type how many boxes you need. Every sheet size shows how many fit, the waste and the cost. Put your own prices in first."),
                ("folder", "Files", "Save what each person needs: the printer, the die maker, the customer and the designer."),
            ],
            Topic::Mouse => &[
                ("zoom-in", "Zoom", "Turn the wheel, or pinch on a trackpad."),
                ("pan", "Move the drawing", "Hold the middle mouse button or Space and drag. On a trackpad, slide two fingers."),
                ("rotate", "Turn the box in 3D", "Drag it. Space plays the folding."),
                ("select", "Select several things", "Hold Ctrl and click, or drag over an area."),
                ("undo", "Go back", "Ctrl+Z undoes the last step. Esc stops the tool that you are using."),
            ],
            Topic::Artwork => &[
                ("save", "1. Save the template", "In Files, under For the designer, save the template as PDF, Illustrator or SVG."),
                ("edit", "2. Draw on it", "Keep the page as big as it is. Let colours run about 3 mm over the cutting lines."),
                ("import", "3. Bring it back", "Save as PDF and drop it on the window. It lands exactly where you drew it, and the text stays sharp for the printer."),
                ("inspect", "4. Look at the check", "If something could go wrong in print, a button under the artwork says how many places to look at, and shows them."),
            ],
            Topic::Files => &[
                ("print", "The printer", "The whole sheet with the artwork, in real size, as PDF or Illustrator."),
                ("dieboard", "The die maker", "Cutting and creasing lines as DXF, DWG, CF2 or PDF, and the bending list for the steel."),
                ("eye", "The customer", "A picture, a film, or a web page where the box turns and folds. It also opens on a phone. A 3D PDF turns in Adobe Acrobat."),
                ("warning", "Before a large job", "Cut and fold one sample first, and check its sizes with the real product."),
            ],
            Topic::Own => &[
                ("save-template", "Keep a box for next time", "File, then Save to my designs. It waits under My designs, and its sizes can still be changed."),
                ("line", "Draw by yourself", "All tools opens lines, curves, dimensions, dies and machine files. Easy view brings the five steps back."),
                ("components", "Build from parts", "Under All tools, put flaps, walls and locks together, or write a part of your own in the component editor."),
            ],
            Topic::Trouble => &[
                ("undo", "A step went wrong", "Undo it with Ctrl+Z. The program remembers many steps."),
                ("save", "The program closed suddenly", "Open it again. It offers the projects that it kept by itself."),
                ("inspect", "The box doesn't fold right", "Under All tools, Tools, then Check design. It lists what is open, double or crossing, and shows where."),
                ("help", "Report a problem", "Open About and press Copy details. Send that together with your project file."),
            ],
            Topic::News => NEWS,
        }
    }
}

/// What this version brought, the most useful first.
#[rustfmt::skip]
const NEWS: &[(&str, &str, &str)] = &[
    ("library", "More than 2,100 boxes", "Over 600 new ones: displays, food boxes, shipping boxes, bags, folders, inserts and rigid boxes. Each one folds in 3D."),
    ("product", "Boxes that belong together", "Put other boxes in, on or beside your box: a stand with its shelves, or a gift box with its insert."),
    ("search", "Similar boxes in the same size", "Not sure about the design? See others like it with your sizes already filled in."),
    ("glue", "Where the glue goes", "Glue areas show on the flat box and in 3D, and have a file of their own for the gluing machine."),
    ("layout", "Board from a roll", "The sheet can be as long as you need, and it stays within the limits of your machine."),
    ("box3d", "3D PDF", "The customer turns the box inside a PDF, in Adobe Acrobat. Other programs show a picture of it."),
    ("dieboard", "Rules that stand too close", "The dieboard marks them before the board goes to the workshop."),
];

pub fn guide(app: &mut App, ctx: &egui::Context, topic: &mut Topic) -> bool {
    if *topic == Topic::News {
        app.prefs.seen = VERSION.into();
    }
    window(ctx, "Guide", vec2(780.0, 610.0), |ui| {
        above_buttons(ui, |ui| {
            Panel::left("topics").exact_size(200.0).resizable(false).frame(Frame::new().inner_margin(Margin::symmetric(10, 8))).show(ui, |ui| {
                for t in Topic::ALL {
                    if list_row(ui, t.name(), "", *topic == t, 0.0).clicked() {
                        *topic = t;
                    }
                }
            });
            egui::CentralPanel::default().frame(Frame::new().inner_margin(Margin { left: 24, right: 14, top: 14, bottom: 4 })).show(ui, |ui| {
                ScrollArea::vertical().auto_shrink(false).id_salt(topic.name()).show(ui, |ui| {
                    let c = pal(ui);
                    let title = if *topic == Topic::News { format!("What's new in {VERSION}") } else { topic.name().to_string() };
                    ui.label(RichText::new(tr(title)).font(theme::strong(20.0)));
                    ui.add_space(12.0);
                    for (icon, name, text) in topic.lines() {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing = vec2(14.0, 3.0);
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                            icons::draw_in(ui.painter(), r, icon, c.ink);
                            ui.vertical(|ui| {
                                ui.label(RichText::new(tr(*name)).font(theme::strong(theme::LARGE)));
                                ui.label(RichText::new(tr(*text)).size(theme::LARGE).color(c.muted));
                            });
                        });
                        ui.add_space(12.0);
                    }
                });
            });
        });
        buttons(ui, |ui| {
            let stay = !primary(ui, "Close").clicked();
            if *topic == Topic::Mouse && plain(ui, "All shortcuts").clicked() {
                app.dialog = Some(super::Dialog::Preferences(super::Page::Shortcuts));
            }
            if *topic == Topic::Trouble && plain(ui, "Open the settings folder").clicked() {
                if let Err(e) = jobs::open_with_system(&crate::prefs::folder()) {
                    app.fail(e);
                }
            }
            stay
        })
    })
}
