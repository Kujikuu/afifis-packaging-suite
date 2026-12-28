//! The menu bar at the top of a Mac's screen, with the same menus as the bar in the window.

use crate::app::App;
use crate::command::{Cmd, Keys};
use crate::lang::tr;
use crate::menus::{self, Entry};
use eframe::egui::Context;
use muda::accelerator::Accelerator;
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use std::sync::Mutex;

/// What was picked in the bar since the last look.
pub enum Picked {
    Cmd(Cmd),
    Recent(usize),
    Window(usize),
}

static PICKED: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub struct Bar {
    /// Stays here as long as the system shows it.
    _menu: Menu,
    items: Vec<Item>,
    /// What the menus were made from. They are made again when it changes.
    made_from: String,
}

/// An entry with what the system shows of it now.
struct Item {
    cmd: Cmd,
    kind: Kind,
    enabled: bool,
    on: bool,
}

enum Kind {
    Plain(MenuItem),
    Check(CheckMenuItem),
}

/// Makes the bar when there is none yet, and keeps it in step with the program.
pub fn refresh(bar: &mut Option<Bar>, app: &App, ctx: &Context) {
    let made_from = format!("{} {} {:?} {:?} {}", app.prefs.arabic, app.prefs.simple, app.prefs.recent, app.titles(), app.at);
    if bar.as_ref().is_none_or(|b| b.made_from != made_from) {
        if bar.is_none() {
            let ctx = ctx.clone();
            MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
                if let Ok(mut p) = PICKED.lock() {
                    p.push(e.id.0);
                }
                ctx.request_repaint();
            }));
        }
        let mut items = vec![];
        match make(app, &mut items) {
            Ok(menu) => {
                menu.init_for_nsapp();
                *bar = Some(Bar { _menu: menu, items, made_from });
            }
            // The window shows its own menus then.
            Err(_) => return,
        }
    }
    let Some(bar) = bar else { return };
    for i in &mut bar.items {
        let (enabled, on) = (app.can(i.cmd), app.is_on(i.cmd));
        if enabled != i.enabled {
            match &i.kind {
                Kind::Plain(m) => m.set_enabled(enabled),
                Kind::Check(m) => m.set_enabled(enabled),
            }
        }
        if let (Kind::Check(m), true) = (&i.kind, on != i.on) {
            m.set_checked(on);
        }
        (i.enabled, i.on) = (enabled, on);
    }
}

pub fn picked() -> Vec<Picked> {
    let ids = PICKED.lock().map(|mut p| std::mem::take(&mut *p)).unwrap_or_default();
    ids.iter()
        .filter_map(|id| {
            let (kind, what) = id.split_once(' ')?;
            Some(match kind {
                "cmd" => Picked::Cmd(Cmd::ALL.iter().copied().find(|c| format!("{c:?}") == what)?),
                "recent" => Picked::Recent(what.parse().ok()?),
                _ => Picked::Window(what.parse().ok()?),
            })
        })
        .collect()
}

fn make(app: &App, items: &mut Vec<Item>) -> muda::Result<Menu> {
    let menu = Menu::new();
    // The first menu always has the name of the program.
    let own = Submenu::new(crate::brand::NAME, true);
    add(app, &own, &[Entry::Cmd(Cmd::About), Entry::Line, Entry::Cmd(Cmd::Preferences), Entry::Line], items)?;
    own.append_items(&[
        &PredefinedMenuItem::hide(Some(&tr(format!("Hide {}", crate::brand::NAME)))),
        &PredefinedMenuItem::hide_others(Some(&tr("Hide others"))),
        &PredefinedMenuItem::show_all(Some(&tr("Show all"))),
        &PredefinedMenuItem::separator(),
    ])?;
    add(app, &own, &[Entry::Cmd(Cmd::Quit)], items)?;
    menu.append(&own)?;
    for (name, mut list) in menus::all(app.prefs.simple) {
        // Those are in the first menu here.
        list.retain(|e| !matches!(e, Entry::Cmd(Cmd::About | Cmd::Preferences | Cmd::Quit)));
        let sub = Submenu::new(tr(name), true);
        add(app, &sub, &list, items)?;
        menu.append(&sub)?;
    }
    Ok(menu)
}

fn add(app: &App, to: &Submenu, list: &[Entry], items: &mut Vec<Item>) -> muda::Result<()> {
    for e in list {
        match e {
            Entry::Line => to.append(&PredefinedMenuItem::separator())?,
            Entry::Sub(name, list) => {
                let sub = Submenu::new(tr(*name), true);
                add(app, &sub, list, items)?;
                to.append(&sub)?;
            }
            Entry::Recent => {
                let sub = Submenu::new(tr("Open recent"), !app.prefs.recent.is_empty());
                for (i, p) in app.prefs.recent.iter().enumerate() {
                    sub.append(&MenuItem::with_id(format!("recent {i}"), p.file_name().unwrap_or_default().to_string_lossy(), true, None))?;
                }
                to.append(&sub)?;
            }
            Entry::Windows => {
                for (i, t) in app.titles().iter().enumerate() {
                    to.append(&CheckMenuItem::with_id(format!("window {i}"), t, true, i == app.at, None))?;
                }
            }
            Entry::Cmd(c) => {
                let (id, enabled, on) = (format!("cmd {c:?}"), app.can(*c), app.is_on(*c));
                let text = tr(c.name());
                let kind = if format!("{c:?}").starts_with("Toggle") {
                    let m = CheckMenuItem::with_id(id, text, enabled, on, keys(app, *c));
                    to.append(&m)?;
                    Kind::Check(m)
                } else {
                    let m = MenuItem::with_id(id, text, enabled, keys(app, *c));
                    to.append(&m)?;
                    Kind::Plain(m)
                };
                items.push(Item { cmd: *c, kind, enabled, on });
            }
        }
    }
    Ok(())
}

/// The keys that the menu shows and takes. Keys that text boxes need stay with the window, and so
/// do the ones that are pressed one after the other.
fn keys(app: &App, c: Cmd) -> Option<Accelerator> {
    if matches!(c, Cmd::Undo | Cmd::Redo | Cmd::CutSel | Cmd::Copy | Cmd::Paste | Cmd::Delete | Cmd::SelectAll) {
        return None;
    }
    let k = Keys::parse(app.prefs.keys(c))?;
    let [key] = &k.list[..] else { return None };
    if !k.ctrl {
        return None;
    }
    let text = format!("{}{}super+{key}", if k.shift { "shift+" } else { "" }, if k.alt { "alt+" } else { "" });
    text.parse().ok()
}
