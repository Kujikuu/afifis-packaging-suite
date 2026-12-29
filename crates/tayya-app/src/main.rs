//! Starts the program. `packaging-suite [files...]` opens files; `packaging-suite --export out.dxf in.afbox [drawing]`
//! exports without a window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod act;
mod app;
mod brand;
mod canvas;
mod command;
mod dialogs;
mod doc;
mod files;
mod gallery;
mod glue;
mod icons;
mod intro;
mod jobs;
mod lang;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
mod mac_menu;
mod menus;
mod mirror;
mod page;
mod paint2d;
mod panels;
mod prefs;
mod rtl;
mod safety;
mod shell;
mod simple;
mod start;
mod steel;
mod theme;
mod thumbs;
mod toolbar;
mod tools;
mod typing;
#[cfg(test)]
mod ui_tests;
mod view3d;
mod widgets;

use eframe::egui::{IconData, ViewportBuilder};
use std::path::PathBuf;

fn main() -> eframe::Result {
    safety::watch();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--export") {
        match dialogs::run_from_command_line(&args[1..]) {
            Ok(t) => println!("{t}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let files = args.into_iter().filter(|a| !a.starts_with('-')).map(PathBuf::from).collect();
    let icon = image::load_from_memory(include_bytes!("../assets/icon.png")).map(|i| i.to_rgba8()).ok();
    let mut view =
        ViewportBuilder::default().with_title(brand::NAME).with_app_id("packaging-suite").with_inner_size([1440.0, 900.0]).with_min_inner_size([980.0, 620.0]);
    if let Some(i) = icon {
        view = view.with_icon(IconData { width: i.width(), height: i.height(), rgba: i.into_raw() });
    }
    let options = eframe::NativeOptions { viewport: view, ..Default::default() };
    let create: eframe::AppCreator = Box::new(|cc| Ok(Box::new(app::App::new(cc, files))));
    #[cfg(target_os = "macos")]
    return mac::run(options, create);
    #[cfg(not(target_os = "macos"))]
    eframe::run_native(brand::NAME, options, create)
}
