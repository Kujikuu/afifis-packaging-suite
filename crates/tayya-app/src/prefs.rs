//! What the person set up for themselves: kept in one small file in the usual settings folder.

use crate::command::Cmd;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tayya_model::{Machine, Material, Sheet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub dark: bool,
    /// The interface in Arabic.
    pub arabic: bool,
    /// Five steps with only what they need, instead of all tools at once.
    pub simple: bool,
    pub show_tables: bool,
    pub show_start: bool,
    pub undo_limit: usize,
    /// Minutes between automatic saves. 0 turns them off.
    pub autosave: u32,
    pub grid: bool,
    pub grid_step: f64,
    pub snap_grid: bool,
    pub snap: bool,
    pub axes: bool,
    pub points: bool,
    pub decimals: usize,
    pub gap: f64,
    pub company: String,
    pub author: String,
    pub recent: Vec<PathBuf>,
    /// Boards and sheets added to the built-in ones.
    pub materials: Vec<Material>,
    pub sheets: Vec<Sheet>,
    /// Machines with limits of their own. They stand in for the built-in ones of the same name.
    pub machines: Vec<Machine>,
    /// The one that new boxes have to run on.
    pub machine: Option<Machine>,
    pub last_material: Option<Material>,
    /// Sheet that the easy view lays a new box out on.
    pub last_sheet: String,
    /// Prices of the cost estimate that were typed, for the next box.
    pub prices: BTreeMap<String, String>,
    /// Shortcuts that differ from the ones the program comes with.
    pub keys: BTreeMap<Cmd, String>,
    pub ui_scale: f32,
    /// The version whose news were read last.
    pub seen: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            dark: false,
            arabic: false,
            simple: true,
            show_tables: true,
            show_start: true,
            undo_limit: 100,
            autosave: 2,
            grid: false,
            grid_step: 5.0,
            snap_grid: false,
            snap: true,
            axes: true,
            points: false,
            decimals: 2,
            gap: 5.0,
            company: String::new(),
            author: String::new(),
            recent: vec![],
            materials: vec![],
            sheets: vec![],
            machines: vec![],
            machine: None,
            last_material: None,
            last_sheet: String::new(),
            prices: BTreeMap::new(),
            keys: BTreeMap::new(),
            ui_scale: 1.0,
            seen: String::new(),
        }
    }
}

fn file() -> PathBuf {
    folder().join("settings.json")
}

/// Folder for settings, own designs and automatic saves. `TAYYA_HOME` moves it, for tests.
pub fn folder() -> PathBuf {
    folder_named(crate::brand::NAME)
}

/// Settings and own designs from before version 0.4, when the program had another name, come along.
fn move_in(old: &Path, new: &Path) {
    if new.exists() || !old.is_dir() {
        return;
    }
    let mut todo = vec![PathBuf::new()];
    while let Some(dir) = todo.pop() {
        let _ = std::fs::create_dir_all(new.join(&dir));
        for e in std::fs::read_dir(old.join(&dir)).into_iter().flatten().flatten() {
            let at = dir.join(e.file_name());
            if e.path().is_dir() {
                todo.push(at);
            } else {
                let _ = std::fs::copy(e.path(), new.join(at));
            }
        }
    }
}

fn folder_named(name: &str) -> PathBuf {
    let var = |n: &str| std::env::var_os(n).map(PathBuf::from);
    if let Some(p) = var("TAYYA_HOME") {
        return p;
    }
    let base = if cfg!(target_os = "windows") {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))
    };
    base.unwrap_or_else(|| PathBuf::from(".")).join(name)
}

impl Prefs {
    /// Whether the program starts for the first time on this computer.
    pub fn never_saved() -> bool {
        !file().exists() && !folder_named("Tayya").exists()
    }

    pub fn load() -> Prefs {
        if Prefs::never_saved() {
            // The person sees the program in the language of their computer until they choose one.
            let arabic = sys_locale::get_locale().is_some_and(|l| l.starts_with("ar"));
            return Prefs { arabic, seen: crate::dialogs::VERSION.into(), ..Prefs::default() };
        }
        move_in(&folder_named("Tayya"), &folder());
        let Ok(data) = std::fs::read(file()) else { return Prefs::default() };
        serde_json::from_slice(&data).unwrap_or_else(|_| {
            // A damaged file is kept, because it may hold boards and prices that someone typed.
            let _ = std::fs::copy(file(), folder().join("settings (damaged).json"));
            Prefs::default()
        })
    }
    pub fn save(&self) -> Result<(), String> {
        let text = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        crate::files::write(&folder().join("settings.json"), &text)
    }
    pub fn keys(&self, c: Cmd) -> &str {
        self.keys.get(&c).map_or(c.usual_keys(), String::as_str)
    }
    pub fn remember(&mut self, p: &Path) {
        self.recent.retain(|r| r != p);
        self.recent.insert(0, p.to_path_buf());
        self.recent.truncate(12);
    }
    pub fn all_materials(&self) -> Vec<Material> {
        let mut v = self.materials.clone();
        v.extend(tayya_library::materials());
        v
    }
    pub fn all_sheets(&self) -> Vec<Sheet> {
        let mut v = self.sheets.clone();
        v.extend(tayya_library::sheets());
        v.extend(tayya_library::big_sheets());
        v
    }
    /// What is printed on, without the paper formats of a plotter and the big boards of cutting tables.
    pub fn press_sheets(&self, machine: Option<&Machine>) -> Vec<Sheet> {
        let all =
            self.all_sheets().into_iter().filter(|s| !s.name.starts_with(['A', 'B']) && tayya_library::big_sheets().iter().all(|b| b.name != s.name)).collect();
        tayya_produce::for_machine(all, machine)
    }
    pub fn all_machines(&self) -> Vec<Machine> {
        let mut v = self.machines.clone();
        v.extend(tayya_library::machines().into_iter().filter(|m| self.machines.iter().all(|o| o.name != m.name)));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_along_from_the_old_name_once() {
        let base = std::env::temp_dir().join(format!("tayya-move-{}", std::process::id()));
        let (old, new) = (base.join("old"), base.join("new"));
        std::fs::create_dir_all(old.join("designs")).unwrap();
        std::fs::write(old.join("settings.json"), "first").unwrap();
        std::fs::write(old.join("designs/mine.tayya"), "box").unwrap();
        move_in(&old, &new);
        assert_eq!(std::fs::read_to_string(new.join("settings.json")).unwrap(), "first");
        assert_eq!(std::fs::read_to_string(new.join("designs/mine.tayya")).unwrap(), "box");
        std::fs::write(old.join("settings.json"), "second").unwrap();
        move_in(&old, &new);
        assert_eq!(std::fs::read_to_string(new.join("settings.json")).unwrap(), "first");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn projects_from_before_open() {
        for (name, ours) in [("a.afbox", true), ("a.tayya", true), ("A.TAYYA", true), ("a.dxf", false)] {
            assert_eq!(crate::files::is_project(Path::new(name)), ours, "{name}");
        }
    }
}
