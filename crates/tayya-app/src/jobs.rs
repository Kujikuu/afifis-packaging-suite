//! Work that takes a while and runs beside the interface: long exports and nesting.

use crate::app::App;
use eframe::egui::Context;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use tayya_model::{Layout, Project};

/// What a finished job leaves behind.
pub enum Done {
    /// Files to write.
    Files(Vec<(PathBuf, Vec<u8>)>),
    /// New layouts, one for each sheet, for the project with this number.
    Layouts { doc: usize, name: String, list: Vec<Layout>, note: String },
}

pub struct Job {
    pub title: String,
    stop: Arc<AtomicBool>,
    rx: Receiver<Result<Done, String>>,
}

#[derive(Default)]
pub struct Jobs {
    pub list: Vec<Job>,
}

impl Jobs {
    pub fn start(&mut self, ctx: &Context, title: &str, work: impl FnOnce(&AtomicBool) -> Result<Done, String> + Send + 'static) {
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (s, c) = (stop.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(work(&s));
            c.request_repaint();
        });
        self.list.push(Job { title: title.into(), stop, rx });
    }
}

impl Jobs {
    /// Something that is ready already goes the same way as a job.
    pub fn finished(&mut self, ctx: &Context, title: &str, done: Done) {
        self.start(ctx, title, move |_| Ok(done));
    }
}

impl Job {
    pub fn cancel(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub fn poll(app: &mut App, ctx: &Context) {
    let mut done = vec![];
    app.jobs.list.retain(|j| match j.rx.try_recv() {
        Ok(r) => {
            done.push((r, j.stop.load(Ordering::Relaxed)));
            false
        }
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            done.push((Err(format!("{} stopped unexpectedly", j.title)), false));
            false
        }
        Err(_) => true,
    });
    if !app.jobs.list.is_empty() {
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
    }
    for (r, cancelled) in done {
        match r {
            _ if cancelled => app.tell("Cancelled"),
            Ok(Done::Files(list)) => write_all(app, &list),
            Ok(Done::Layouts { doc, name, list, note }) => {
                if doc != app.at {
                    app.go_to_doc(doc);
                }
                let Some(d) = app.doc_mut() else { continue };
                let first = d.change("Nesting", |p: &mut Project| {
                    list.into_iter().map(|l| p.add_drawing(&name, tayya_model::DrawingKind::Layout(l))).collect::<Vec<_>>()
                });
                if let Some(id) = first.first() {
                    app.go_to_drawing(*id);
                    app.fit = true;
                }
                app.tell(note);
            }
            Err(e) => app.fail(e),
        }
    }
}

pub fn write_all(app: &mut App, list: &[(PathBuf, Vec<u8>)]) {
    for (p, data) in list {
        if let Err(e) = crate::files::write(p, data) {
            app.fail(e);
            return;
        }
    }
    app.simple.saved = list.first().map(|f| f.0.clone());
    let names: Vec<String> = list.iter().map(|f| f.0.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect();
    app.tell(format!("Exported {}", names.join(", ")));
}

/// Opens the folder of a file, with the file marked where the system can do that.
pub fn show_in_folder(p: &Path) -> Result<(), String> {
    let mut cmd = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg("-R").arg(p);
        c
    } else if cfg!(target_os = "windows") {
        let mut c = std::process::Command::new("explorer");
        let mut arg = std::ffi::OsString::from("/select,");
        arg.push(p);
        c.arg(arg);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(p.parent().unwrap_or(p));
        c
    };
    cmd.spawn().map(|_| ()).map_err(|e| format!("Can't open the folder: {e}"))
}

/// Opens a file with the program that the system uses for it.
pub fn open_with_system(p: &Path) -> Result<(), String> {
    let (cmd, args): (&str, &[&str]) = if cfg!(target_os = "macos") {
        ("open", &[])
    } else if cfg!(target_os = "windows") {
        ("explorer", &[])
    } else {
        ("xdg-open", &[])
    };
    std::process::Command::new(cmd).args(args).arg(p).spawn().map(|_| ()).map_err(|e| format!("Can't open the PDF viewer: {e}"))
}
