//! The toolbars: a block that never changes on the left, and a tab for each kind of work.
//! Tools that belong together share a name below them, so they are quick to find.

use crate::app::{App, Group};
use crate::command::{Cmd, Keys};
use crate::icons;
use crate::lang::tr;
use crate::menus::menu_item;
use crate::theme::{self, pal};
use crate::widgets::{icon_button, tab};
use eframe::egui::{self, pos2, vec2, FontId, Id, Rect, Response, Sense, Stroke, Ui, Vec2};
use Cmd::*;

const BTN: f32 = 31.0;
const NAME: f32 = 15.0;

/// One place on a toolbar.
pub enum Item {
    One(Cmd),
    /// Similar tools behind one button, with an arrow to choose.
    Family(&'static [Cmd]),
}
use Item::{Family, One};

type Cluster = (&'static str, &'static [Item]);

/// The two rows that are always there.
const MAIN: [&[Cmd]; 2] = [
    &[Library, New, Open, Save, ZoomWindow, ZoomFit, Select, Undo],
    &[SaveTemplate, PrintFile, Export, Redraw, ZoomSelected, ZoomPrevious, ToggleTables, Redo],
];

pub const GROUPS: &[(Group, &str)] = &[
    (Group::Objects, "Objects"),
    (Group::Transformations, "Transformations"),
    (Group::Dimensions, "Dimensions"),
    (Group::Relations, "Relations"),
    (Group::Model, "3D"),
    (Group::Layout, "Layout"),
    (Group::Diemaking, "Diemaking"),
    (Group::Counterplate, "Counterplate"),
    (Group::Cam, "CAM"),
    (Group::Print, "Print"),
];

pub fn clusters(g: Group) -> &'static [Cluster] {
    match g {
        Group::Objects => &[
            ("Lines", &[Family(&[Line, LineConnected, LineTangent, LineTangent2]), One(Parallel), One(AxisLine)]),
            ("Curves", &[Family(&[Arc3, ArcHeight, ArcCenter, ArcTangent]), Family(&[Circle, Circle2, Circle3]), Family(&[Ellipse, EllipseArc]), One(Spline)]),
            ("Shapes", &[Family(&[Rectangle, RectangleCenter]), One(Polygon), One(Contour)]),
            ("Corners", &[Family(&[Fillet, Chamfer])]),
            ("Holes", &[One(Hole), One(EuroHole)]),
            ("Artwork", &[One(Text), One(Image), One(Hatch), Family(&[Barcode, QrCode, Braille])]),
            ("Marks", &[One(Point), One(Grain), One(Measure)]),
        ],
        Group::Transformations => &[
            ("Move", &[One(Translate), One(Rotate), One(Mirror), One(Scale)]),
            ("Repeat", &[One(ArrayLinear), One(ArrayPolar)]),
            ("Edges", &[One(Extend), One(Trim), One(Break), One(Corner), One(Join)]),
            ("Align", &[One(AlignLeft), One(AlignCenterH), One(AlignRight), One(AlignTop), One(AlignCenterV), One(AlignBottom)]),
            ("Change", &[One(ChangeStyle), One(Explode)]),
        ],
        Group::Dimensions => &[
            ("Distance", &[One(DimLinear), One(DimAligned), One(DimAuto)]),
            ("Curves", &[One(DimRadius), One(DimDiameter)]),
            ("Angle", &[One(DimAngle)]),
            ("Show", &[One(ToggleDims), One(Measure)]),
        ],
        Group::Relations => &[
            ("Position", &[One(RelCoincident), One(RelConcentric), One(RelFix)]),
            ("Direction", &[One(RelHorizontal), One(RelVertical), One(RelParallel), One(RelPerpendicular), One(RelTangent)]),
            ("Size", &[One(RelEqual), One(RelLength), One(RelDistance), One(RelAngle)]),
        ],
        Group::Model => &[
            ("Create", &[One(New3D), One(AddPart), One(ImportModel), One(ExportVideo), One(ClientPicture)]),
            ("Fold", &[One(FoldPanel), One(SetBase), One(AutoPhases), One(Measure3D)]),
            ("View", &[Family(&[ViewIso, ViewFront, ViewBack, ViewTop, ViewBottom, ViewLeft, ViewRight]), One(Perspective), One(ShowImages)]),
            ("Shading", &[One(ShadeSolid), One(ShadeWired), One(ShadeTransparent), One(ShadeWire)]),
            ("Animation", &[One(ToStart), One(StepBack), One(PlayBack), One(PauseAnim), One(Play), One(StepAhead), One(ToEnd)]),
        ],
        Group::Layout => &[
            ("Create", &[One(NewLayout), One(AutoLayout), One(NestLayout), One(PlanRun)]),
            ("Blanks", &[One(TurnPlaced), One(Delete)]),
            ("Continue", &[One(CostCalc), One(NewDieboard), One(NewPrint)]),
        ],
        Group::Diemaking => &[("Create", &[One(NewDieboard), One(NewStripping), One(NewVarnish)]), ("Edit", &[One(BridgeTool), One(NickTool)])],
        Group::Counterplate => &[("Create", &[One(NewCounterplate)])],
        Group::Cam => &[("Create", &[One(NewCam)]), ("Output", &[One(ExportNc)])],
        Group::Print => &[("Create", &[One(NewPrint)]), ("Output", &[One(ExportPdf), One(PrintFile)])],
    }
}

pub fn show(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(1.0, 0.0);
        ui.vertical(|ui| {
            ui.add_space(2.0);
            for row in MAIN {
                ui.horizontal(|ui| {
                    for c in row {
                        tool_button(app, ui, *c, BTN + 2.0);
                    }
                });
            }
        });
        divider(ui, BTN * 2.0 + 6.0);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (g, name) in GROUPS {
                    if tab(ui, name, app.group == *g).clicked() {
                        app.group = *g;
                    }
                }
            });
            ui.add_space(1.0);
            ui.horizontal(|ui| {
                for (i, c) in clusters(app.group).iter().enumerate() {
                    if i > 0 {
                        divider(ui, BTN + NAME);
                    }
                    cluster(app, ui, c);
                }
            });
        });
    });
}

fn cluster(app: &mut App, ui: &mut Ui, (name, items): &Cluster) {
    let c = pal(ui);
    ui.vertical(|ui| {
        let row = ui.horizontal(|ui| {
            // A short row still has to be as wide as its name.
            let wide: f32 = items.iter().map(|i| if matches!(i, Family(_)) { BTN + 11.0 } else { BTN }).sum::<f32>() + items.len() as f32 - 1.0;
            let text = ui.painter().layout_no_wrap(tr(*name), FontId::proportional(theme::NOTE), c.muted).size().x;
            let side = ((text + 4.0 - wide) / 2.0).max(0.0);
            ui.add_space(side);
            // The buttons of a film run from left to right everywhere, like on any player.
            let film = matches!(items[0], One(ToStart)) && crate::lang::is_arabic();
            let order: Vec<&Item> = if film { items.iter().rev().collect() } else { items.iter().collect() };
            for i in order {
                match i {
                    One(c) => drop(tool_button(app, ui, *c, BTN)),
                    Family(list) => tool_family(app, ui, list),
                }
            }
            ui.add_space(side);
        });
        let r = row.response.rect;
        let (n, _) = ui.allocate_exact_size(vec2(r.width(), NAME), Sense::hover());
        ui.painter().text(pos2(n.center().x, n.center().y - 1.0), egui::Align2::CENTER_CENTER, tr(*name), FontId::proportional(theme::NOTE), c.muted);
    });
}

pub fn tool_button(app: &mut App, ui: &mut Ui, c: Cmd, size: f32) -> Response {
    let on = app.is_on(c);
    let r = ui.add_enabled_ui(app.can(c), |ui| icon_button(ui, c.icon(), size, on, "")).inner;
    let keys = Keys::show(app.prefs.keys(c));
    let enabled = r.enabled();
    r.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, enabled, if keys.is_empty() { c.name().to_string() } else { format!("{}  ({keys})", c.name()) })
    });
    if r.clicked() {
        app.queue.push(c);
    }
    let card = |ui: &mut Ui| about(ui, c, &keys);
    r.on_hover_ui(card).on_disabled_hover_ui(card)
}

/// Name, shortcut, and what the tool does.
fn about(ui: &mut Ui, c: Cmd, keys: &str) {
    let p = pal(ui);
    ui.set_max_width(250.0);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tr(c.name())).font(theme::strong(theme::TEXT)).color(p.ink));
        ui.label(egui::RichText::new(tr(keys)).size(theme::NOTE).color(p.muted));
    });
    if !c.about().is_empty() {
        ui.label(egui::RichText::new(tr(c.about())).color(p.muted));
    }
}

/// A button that keeps the last used of several similar tools, with the others behind an arrow.
fn tool_family(app: &mut App, ui: &mut Ui, list: &'static [Cmd]) {
    let id = Id::unique(("family", list[0]));
    let on = list.iter().copied().find(|c| app.is_on(*c));
    let last = on.or_else(|| ui.data(|d| d.get_temp::<Cmd>(id))).unwrap_or(list[0]);
    ui.spacing_mut().item_spacing.x = 0.0;
    tool_button(app, ui, last, BTN);
    let c = pal(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(11.0, BTN), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r.shrink2(vec2(0.0, 1.0)), 3.0, c.hover);
    }
    chevron(ui, r, c.muted);
    egui::Popup::menu(&resp).show(|ui| {
        for c in list {
            if menu_item(ui, app, *c, true, None).clicked() {
                app.queue.push(*c);
                ui.data_mut(|d| d.insert_temp(id, *c));
            }
        }
    });
    if let Some(c) = on {
        ui.data_mut(|d| d.insert_temp(id, c));
    }
    ui.spacing_mut().item_spacing.x = 1.0;
}

/// Small arrow down, for everything that opens a list.
pub fn chevron(ui: &Ui, r: Rect, color: egui::Color32) {
    icons::draw_in(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(12.0)), "down", color);
}

pub fn divider(ui: &mut Ui, h: f32) {
    let c = pal(ui);
    let (r, _) = ui.allocate_exact_size(vec2(11.0, h), Sense::hover());
    ui.painter().vline(r.center().x, r.y_range().shrink(4.0), Stroke::new(1.0, c.line));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_tool_has_a_button() {
        let mut seen: Vec<Cmd> = MAIN.iter().flat_map(|r| r.iter().copied()).collect();
        for (g, _) in GROUPS {
            for (_, items) in clusters(*g) {
                for i in *items {
                    match i {
                        One(c) => seen.push(*c),
                        Family(l) => seen.extend(l.iter().copied()),
                    }
                }
            }
        }
        for c in Cmd::ALL.iter().filter(|c| c.tool().is_some() && **c != Pan) {
            assert!(seen.contains(c), "{c:?}");
        }
        for c in seen {
            assert!(!c.about().is_empty(), "{c:?} says nothing about itself");
        }
    }
}
