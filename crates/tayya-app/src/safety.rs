//! Keeps the work safe: copies of changed projects while the person works, and what happens after a
//! fault of the program itself.

use crate::app::App;
use crate::files;
use eframe::egui;
use std::fs::File;
use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

/// The file in a folder of copies that is locked for as long as the program that made it runs.
const LOCK: &str = "in use";

/// The copies of one run of the program. Each run has a folder of its own, so two windows don't mix them up.
pub struct Safety {
    folder: Option<(PathBuf, File)>,
    saved: Instant,
    /// When the program last had faults.
    faults: Vec<Instant>,
}

impl Default for Safety {
    fn default() -> Self {
        Safety { folder: None, saved: Instant::now(), faults: vec![] }
    }
}

impl Safety {
    /// Saves a copy of every changed project, and removes the copies of those that are safe by now.
    fn save(&mut self, list: &[(String, Vec<u8>)]) -> Result<(), String> {
        self.saved = Instant::now();
        if list.is_empty() {
            self.clear();
            return Ok(());
        }
        let folder = self.folder()?;
        let mut kept = vec![];
        for (name, data) in list {
            // Two projects can have the same name.
            let mut path = folder.join(format!("{name}.{}", files::EXT));
            let mut n = 2;
            while kept.contains(&path) {
                path = folder.join(format!("{name} {n}.{}", files::EXT));
                n += 1;
            }
            files::write(&path, data)?;
            kept.push(path);
        }
        for old in projects_in(&folder).into_iter().filter(|p| !kept.contains(p)) {
            let _ = std::fs::remove_file(old);
        }
        Ok(())
    }

    fn folder(&mut self) -> Result<PathBuf, String> {
        if let Some((f, _)) = &self.folder {
            return Ok(f.clone());
        }
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis();
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let folder = files::autosave_folder().join(format!("{now}-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
        let lock = std::fs::create_dir_all(&folder).and_then(|()| File::create(folder.join(LOCK))).map_err(|e| format!("Can't keep safety copies: {e}"))?;
        let _ = lock.try_lock();
        self.folder = Some((folder.clone(), lock));
        Ok(folder)
    }

    #[cfg(test)]
    pub fn copies(&self) -> Vec<PathBuf> {
        self.folder.iter().flat_map(|(f, _)| projects_in(f)).collect()
    }

    /// Nothing is left to save: everything is, or the person didn't want it.
    pub fn clear(&mut self) {
        if let Some((folder, lock)) = self.folder.take() {
            drop(lock);
            remove(&folder);
        }
    }
}

fn projects_in(folder: &Path) -> Vec<PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().filter_map(|e| Some(e.ok()?.path())).filter(|p| files::is_project(p)).collect();
    v.sort();
    v
}

/// Removes a folder of copies, file by file, so that nothing else can go with it.
fn remove(folder: &Path) {
    for p in projects_in(folder) {
        let _ = std::fs::remove_file(p);
    }
    let _ = std::fs::remove_file(folder.join(LOCK));
    let _ = std::fs::remove_dir(folder);
}

/// Copies from runs that ended badly. Folders of a program that still runs are left alone.
pub fn left_over() -> Vec<PathBuf> {
    let root = files::autosave_folder();
    // Up to version 0.6 all copies were in one folder.
    let mut all = projects_in(&root);
    for folder in std::fs::read_dir(root).into_iter().flatten().filter_map(|e| Some(e.ok()?.path())).filter(|p| p.is_dir()) {
        let runs = File::open(folder.join(LOCK)).is_ok_and(|f| f.try_lock().is_err());
        if runs {
            continue;
        }
        let list = projects_in(&folder);
        if list.is_empty() {
            remove(&folder);
        }
        all.extend(list);
    }
    all
}

/// Forgets copies that were opened again or not wanted.
pub fn discard(list: &[PathBuf]) {
    for p in list {
        let _ = std::fs::remove_file(p);
        if let Some(folder) = p.parent().filter(|f| *f != files::autosave_folder() && projects_in(f).is_empty()) {
            remove(folder);
        }
    }
}

impl App {
    /// Saves copies when it is time again.
    pub fn autosave(&mut self) {
        let every = u64::from(self.prefs.autosave) * 60;
        if every > 0 && self.safety.saved.elapsed().as_secs() >= every {
            self.save_copies();
        }
    }

    pub fn save_copies(&mut self) {
        let list: Vec<_> = self
            .docs
            .iter()
            .flatten()
            .filter(|d| d.dirty)
            .filter_map(|d| Some((files::safe_name(d.title().trim_end_matches(" *")), d.project.to_file().ok()?)))
            .collect();
        if let Err(e) = self.safety.save(&list) {
            self.fail(e);
        }
    }

    /// One picture of the window. A fault in it doesn't close the program: the work is saved first, and
    /// then the person can go on.
    pub fn guarded(&mut self, ctx: &egui::Context, draw: impl FnOnce(&mut App)) {
        if catch_unwind(AssertUnwindSafe(|| draw(self))).is_ok() {
            return;
        }
        self.dialog = None;
        self.queue.clear();
        let _ = catch_unwind(AssertUnwindSafe(|| self.save_copies()));
        let faults = &mut self.safety.faults;
        faults.retain(|t| t.elapsed() < Duration::from_secs(8));
        faults.push(Instant::now());
        match faults.len() {
            1..=2 => self.fail("Something went wrong in the program. Your work is safe, you can go on."),
            // It comes back with every picture, so the last change is what brings it.
            3..=5 => {
                if let Some(d) = self.doc_mut() {
                    d.undo();
                }
                self.fail("The last change made the program stop, so it was undone. Your work is safe.");
            }
            _ => {
                rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Error)
                    .set_title(crate::brand::NAME)
                    .set_description(crate::lang::tr("The program has to close. Your work is saved, and is there when you open it again."))
                    .show();
                std::process::exit(1);
            }
        }
        ctx.request_repaint();
    }
}

// ---- What went wrong --------------------------------------------------------------------------

static LAST: Mutex<Option<String>> = Mutex::new(None);

/// Writes down every fault, for a report. Nothing about the person or their files is in it.
pub fn watch() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        usual(info);
        let what = info.payload().downcast_ref::<String>().map(String::as_str).or_else(|| info.payload().downcast_ref::<&str>().copied()).unwrap_or("");
        let place = info.location().map_or(String::new(), |l| format!("{}:{}", l.file(), l.line()));
        let text = format!("{} {}, {}: {place} {what}", crate::brand::NAME, env!("CARGO_PKG_VERSION"), std::env::consts::OS);
        let path = crate::prefs::folder().join("problems.txt");
        let small = std::fs::metadata(&path).map_or(true, |m| m.len() < 100_000);
        if let Ok(mut f) = File::options().create(true).append(small).write(true).truncate(!small).open(path) {
            let _ = writeln!(f, "{text}");
        }
        if let Ok(mut l) = LAST.lock() {
            *l = Some(text);
        }
    }));
}

/// The last fault since the program was opened.
pub fn last_fault() -> Option<String> {
    LAST.lock().ok()?.clone()
}
