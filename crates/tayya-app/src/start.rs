//! What is shown when no project is open: carry on with a recent one, or start from a design.

use crate::app::App;
use crate::brand;
use crate::command::{Cmd, Keys};
use crate::dialogs::{Dialog, Wizard};
use crate::gallery::{self, tile};
use crate::icons;
use crate::lang::tr;
use crate::theme::{self, pal};
use crate::thumbs::Source;
use crate::widgets::tab;
use eframe::egui::{self, pos2, vec2, Align2, FontId, Frame, Margin, Panel, Rect, Sense, Ui, Vec2};
use std::path::Path;

/// Width of a picture with its name.
const TILE: f32 = 142.0;

pub fn show(app: &mut App, ui: &mut Ui) {
    let c = pal(ui);
    Panel::left("start actions")
        .exact_size(262.0)
        .resizable(false)
        .frame(Frame::new().fill(c.chrome).inner_margin(Margin { left: 16, right: 14, top: 22, bottom: 16 }))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                name(ui, 28.0);
            });
            ui.add_space(14.0);
            // In the easy view the boxes are right here.
            let first = if app.prefs.simple { 2 } else { 0 };
            for cmd in [Cmd::New, Cmd::Library, Cmd::Open, Cmd::Import].into_iter().skip(first) {
                big_action(app, ui, cmd);
            }
            if app.prefs.simple {
                uses(app, ui);
            }
            // The other language is offered in its own words.
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                let other = if app.prefs.arabic { "English" } else { "العربية" };
                if ui.add(egui::Button::new(other).frame(false)).on_hover_text(tr("Language")).clicked() {
                    app.prefs.arabic = !app.prefs.arabic;
                    crate::lang::set_arabic(app.prefs.arabic);
                }
                if app.prefs.seen != crate::dialogs::VERSION {
                    let news = ui.add(egui::Button::new(tr(format!("What's new in {}", crate::dialogs::VERSION))).frame(false));
                    if news.clicked() {
                        app.queue.push(Cmd::News);
                    }
                }
            });
        });
    egui::CentralPanel::default().frame(Frame::new().fill(c.panel).inner_margin(Margin { left: 22, right: 8, top: 18, bottom: 0 })).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            recent(app, ui);
            designs(app, ui);
            ui.add_space(20.0);
        });
    });
}

/// The last projects, as many as fit in one row.
fn recent(app: &mut App, ui: &mut Ui) {
    let list: Vec<_> = app.prefs.recent.iter().filter(|p| p.exists()).cloned().collect();
    if list.is_empty() {
        return;
    }
    ui.label(egui::RichText::new(tr("Recent projects")).font(theme::strong(theme::HEAD)));
    ui.add_space(4.0);
    let fit = (ui.available_width() / TILE).floor().max(2.0) as usize;
    let w = (ui.available_width() / fit as f32).floor();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for p in list.iter().take(fit) {
            let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let r = tile(app, ui, &Source::File(p.clone()), &name, &age(p), vec2(w, TILE + 34.0), false).on_hover_text(p.display().to_string());
            if r.clicked() {
                app.open_path(p);
            }
            r.context_menu(|ui| {
                if ui.button(tr("Remove from the list")).clicked() {
                    app.prefs.recent.retain(|x| x != p);
                    ui.close();
                }
            });
        }
    });
    ui.add_space(14.0);
}

/// When a file was last changed, in words.
fn age(p: &Path) -> String {
    let Some(d) = std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()) else { return String::new() };
    let few = |n: u64, what: &str| if n == 1 { format!("1 {what} ago") } else { format!("{n} {what}s ago") };
    match d.as_secs() {
        s if s < 60 => "Just now".into(),
        s if s < 3600 => few(s / 60, "minute"),
        s if s < 86_400 => few(s / 3600, "hour"),
        s => few(s / 86_400, "day"),
    }
}

fn designs(app: &mut App, ui: &mut Ui) {
    let mut b = std::mem::take(&mut app.browser);
    let simple = app.prefs.simple;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tr(if simple { "What do you want to make?" } else { "Start from a design" })).font(theme::strong(20.0)));
        if simple {
            let w = (ui.available_width() - 30.0).clamp(200.0, 400.0);
            ui.add_space((ui.available_width() - w - 6.0).max(8.0));
            b.search_box(ui, w, "Describe it: perfume bottle, 12 cm high");
        }
    });
    ui.add_space(4.0);
    if !simple {
        folder_tabs(&mut b, ui);
    }
    b.understood(ui);
    ui.add_space(8.0);
    if let Some((s, _)) = b.tiles(app, ui, TILE) {
        if simple {
            let made = b.open(&s, None);
            app.start_with(&s, made);
        } else {
            let mut wz = Wizard::new(app, true);
            wz.search(&b.search);
            wz.choose(s);
            app.dialog = Some(Dialog::New(Box::new(wz)));
        }
    }
    app.browser = b;
}

/// What the boxes are used for, one below the other.
fn uses(app: &mut App, ui: &mut Ui) {
    let c = pal(ui);
    ui.add_space(18.0);
    ui.spacing_mut().item_spacing.y = 1.0;
    let all = [(gallery::POPULAR, gallery::POPULAR)].into_iter().chain(tayya_library::USES.iter().map(|u| (u.name, u.name)));
    for (name, path) in all.chain([("All designs", ""), (gallery::MINE, gallery::MINE)]) {
        let on = app.browser.folder == path;
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
        if on || resp.hovered() {
            ui.painter().rect_filled(r, 5.0, if on { c.accent_soft } else { c.hover });
        }
        let g = crate::rtl::line(ui.painter(), &tr(name), FontId::proportional(theme::LARGE), if on { c.accent } else { c.ink });
        ui.painter().galley(pos2(r.left() + 10.0, r.center().y - g.size().y / 2.0), g, c.ink);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
        if resp.clicked() {
            app.browser.folder = path.into();
            app.browser.search.clear();
        }
    }
}

fn folder_tabs(b: &mut gallery::Browser, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let mut tops: Vec<&str> = tayya_library::designs().iter().filter_map(|d| d.folder.split('/').next()).collect();
        tops.sort_by_key(|t| tayya_library::designs().iter().position(|d| d.folder.starts_with(t)));
        tops.dedup();
        for (name, path) in std::iter::once((gallery::POPULAR, gallery::POPULAR))
            .chain([("All", "")])
            .chain(tops.into_iter().map(|t| (t, t)))
            .chain([(gallery::MINE, gallery::MINE)])
        {
            if tab(ui, name, b.folder == path).clicked() {
                b.folder = path.into();
            }
        }
        let w = 220.0;
        ui.add_space((ui.available_width() - w - 6.0).max(8.0));
        b.search_box(ui, w, "Search or describe it");
    });
}

/// The mark and the name of the program.
pub fn name(ui: &mut Ui, size: f32) {
    brand::show(ui, brand::Logo::Icon, size, pal(ui).ink);
    ui.add_space(2.0);
    ui.label(egui::RichText::new(brand::NAME).font(theme::strong(size * 0.56)));
}

fn big_action(app: &mut App, ui: &mut Ui, cmd: Cmd) {
    let c = pal(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 5.0, c.hover);
    }
    icons::draw(ui.painter(), Rect::from_center_size(pos2(r.left() + 19.0, r.center().y), Vec2::splat(20.0)), cmd.icon(), c, false);
    ui.painter().text(pos2(r.left() + 40.0, r.center().y), Align2::LEFT_CENTER, tr(cmd.name()), FontId::proportional(theme::LARGE), c.ink);
    ui.painter().text(
        pos2(r.right() - 8.0, r.center().y),
        Align2::RIGHT_CENTER,
        tr(Keys::show(app.prefs.keys(cmd))),
        FontId::proportional(theme::NOTE),
        c.muted,
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, cmd.label()));
    if resp.clicked() {
        app.queue.push(cmd);
    }
}
