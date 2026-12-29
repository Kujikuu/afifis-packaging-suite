//! The menus, as one list for the bar in the window and for the bar of a Mac.

use crate::app::App;
use crate::command::{Cmd, Keys};
use crate::icons;
use crate::lang::tr;
use crate::theme::pal;
use eframe::egui::{self, pos2, vec2, Align, Layout, Rect, Response, Sense, Ui, Vec2};

pub enum Entry {
    Cmd(Cmd),
    Line,
    Sub(&'static str, Vec<Entry>),
    /// The projects that were open lately.
    Recent,
    /// The projects that are open.
    Windows,
}

macro_rules! list {
    ($($x:ident $(($name:literal $($y:ident)*))?)*) => { vec![$(list!(@ $x $(($name $($y)*))?)),*] };
    (@ sep) => { Entry::Line };
    (@ recent) => { Entry::Recent };
    (@ windows) => { Entry::Windows };
    (@ sub($name:literal $($y:ident)*)) => { Entry::Sub($name, list![$($y)*]) };
    (@ $x:ident) => { Entry::Cmd(Cmd::$x) };
}

/// All menus with their entries. The easy view has the few that everybody needs.
#[rustfmt::skip]
pub fn all(simple: bool) -> Vec<(&'static str, Vec<Entry>)> {
    if simple {
        return vec![
            ("File", list![Open recent sep Save SaveAs SaveTemplate sep Import Export PrintFile sep ProjectProps CloseProject Quit]),
            ("Edit", list![Undo Redo sep CutSel Copy Paste Delete sep SelectAll]),
            ("View", list![ZoomIn ZoomOut ZoomFit sep ToggleSide ToggleDark ToggleSimple sep Preferences]),
            ("Help", list![Guide Shortcuts News sep About]),
        ];
    }
    vec![
        ("File", list![New Library Open recent sep Save SaveAs SaveTemplate sep Import Export PrintFile sep ProjectProps MaterialProps sep CloseProject Quit]),
        ("Edit", list![Undo Redo sep CutSel Copy Paste Delete sep SelectAll SelectNone SelectInvert SelectConnected FindObjects sep Properties]),
        ("View", list![ZoomIn ZoomOut ZoomFit ZoomWindow ZoomSelected ZoomPrevious Pan Redraw sep ToggleGrid ToggleSnapGrid ToggleSnap ToggleAxes TogglePoints ToggleDims ToggleGlue ToggleSide sep
            ToggleTables ToggleSimple ToggleDark]),
        ("Objects", list![Point
            sub("Lines" Line LineConnected LineTangent LineTangent2 Parallel AxisLine)
            sub("Arcs" Arc3 ArcHeight ArcCenter ArcTangent)
            sub("Circles and ellipses" Circle Circle2 Circle3 Ellipse EllipseArc)
            Rectangle RectangleCenter Polygon Spline Contour sep Fillet Chamfer sep Text Hatch Image Barcode QrCode Braille sep Hole EuroHole Grain]),
        ("Relations", list![RelCoincident RelHorizontal RelVertical RelParallel RelPerpendicular RelEqual RelTangent RelConcentric sep RelLength RelDistance RelAngle RelFix]),
        ("Transformations", list![Translate Rotate Mirror Scale sep ArrayLinear ArrayPolar sep Extend Trim Break Corner Join sep
            sub("Align" AlignLeft AlignCenterH AlignRight sep AlignTop AlignCenterV AlignBottom)
            ChangeStyle Explode]),
        ("Dimensions", list![DimLinear DimAligned DimRadius DimDiameter DimAngle sep DimAuto ToggleDims sep Measure]),
        ("Layout", list![NewLayout AutoLayout NestLayout PlanRun sep TurnPlaced]),
        ("Tools", list![New3D AddPart ImportModel ClientPicture sep NewDieboard NewStripping NewVarnish NewCounterplate NewCam NewPrint sep CheckDesign CostCalc ComponentEditor sep Preferences]),
        ("Window", list![windows]),
        ("Help", list![Guide Shortcuts News sep About]),
    ]
}

/// The menu bar above the tools.
pub fn bar(app: &mut App, ui: &mut Ui) {
    egui::MenuBar::new().ui(ui, |ui| {
        ui.spacing_mut().button_padding = vec2(8.0, 3.0);
        menus(app, ui, false);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button(tr("Easy view")).on_hover_text(tr("Five steps with only what they need.")).clicked() {
                app.queue.push(Cmd::ToggleSimple);
            }
        });
    });
}

/// The menus of the easy view. Answers where the last one ends.
pub fn short(app: &mut App, ui: &mut Ui) -> f32 {
    egui::MenuBar::new()
        .ui(ui, |ui| {
            ui.spacing_mut().button_padding = vec2(8.0, 5.0);
            menus(app, ui, true);
            ui.cursor().left()
        })
        .inner
}

fn menus(app: &mut App, ui: &mut Ui, simple: bool) {
    for (name, list) in all(simple) {
        ui.menu_button(tr(name), |ui| entries(app, ui, &list));
    }
}

fn entries(app: &mut App, ui: &mut Ui, list: &[Entry]) {
    for e in list {
        match e {
            Entry::Cmd(c) => {
                if menu_item(ui, app, *c, true, None).clicked() {
                    app.queue.push(*c);
                }
            }
            Entry::Line => drop(ui.separator()),
            Entry::Sub(name, list) => drop(ui.menu_button(tr(*name), |ui| entries(app, ui, list))),
            Entry::Recent => recent(app, ui),
            Entry::Windows => windows(app, ui),
        }
    }
}

fn recent(app: &mut App, ui: &mut Ui) {
    let recent = app.prefs.recent.clone();
    ui.add_enabled_ui(!recent.is_empty(), |ui| {
        ui.menu_button(tr("Open recent"), |ui| {
            for p in recent {
                if ui.button(tr(p.file_name().unwrap_or_default().to_string_lossy())).on_hover_text(p.display().to_string()).clicked() {
                    app.open_path(&p);
                    ui.close();
                }
            }
        });
    });
}

fn windows(app: &mut App, ui: &mut Ui) {
    let titles = app.titles();
    for (i, t) in titles.iter().enumerate() {
        if ui.selectable_label(i == app.at, tr(t)).clicked() {
            app.go_to_doc(i);
            ui.close();
        }
    }
    if titles.is_empty() {
        ui.add_enabled(false, egui::Button::new(tr("No open projects")));
    }
}

/// One command in a menu, with its icon, name and shortcut.
pub fn menu_item(ui: &mut Ui, app: &App, c: Cmd, on: bool, name: Option<&str>) -> Response {
    let enabled = on && app.can(c);
    let r = ui
        .add_enabled_ui(enabled, |ui| {
            let p = pal(ui);
            let keys = Keys::show(app.prefs.keys(c));
            let label = name.unwrap_or(c.label());
            let text = ui.painter().layout_no_wrap(tr(label), egui::FontId::proportional(crate::theme::TEXT), p.ink);
            let hint = ui.painter().layout_no_wrap(keys, egui::FontId::proportional(crate::theme::NOTE), p.muted);
            let w = (text.size().x + hint.size().x + 66.0).max(ui.available_width().min(420.0)).max(190.0);
            let (r, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
            if resp.hovered() && enabled {
                ui.painter().rect_filled(r, 4.0, p.hover);
            }
            let ink = if enabled { p.ink } else { p.muted.gamma_multiply(0.6) };
            let ir = Rect::from_center_size(pos2(r.left() + 15.0, r.center().y), Vec2::splat(17.0));
            if app.is_on(c) && c.tool().is_none() {
                ui.painter().rect_filled(ir.expand(2.0), 3.0, p.accent_soft);
                icons::draw(ui.painter(), ir, if c.icon().is_empty() { "check" } else { c.icon() }, p, !enabled);
            } else {
                icons::draw(ui.painter(), ir, c.icon(), p, !enabled);
            }
            ui.painter().galley_with_override_text_color(pos2(r.left() + 32.0, r.center().y - text.size().y / 2.0), text, ink);
            ui.painter().galley(pos2(r.right() - 8.0 - hint.size().x, r.center().y - hint.size().y / 2.0), hint, p.muted);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
            resp
        })
        .inner;
    if r.clicked() {
        ui.close();
    }
    r
}
