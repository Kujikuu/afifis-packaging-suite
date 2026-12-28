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
    Layouts {
        doc: usize,
        name: String,
        list: Vec<Layout>,
        note: String,
    },
    /// A drawing, a picture, or a 3D model that was read from a file, with its name.
    Drawing(String, tayya_io::Imported),
    Picture(tayya_model::Picture, Option<String>),
    Model(String, tayya_model::goods::Solid),
}

/// Damaged files and very detailed boxes can nest deeply, which needs more room than a thread usually has.
const STACK: usize = 256 << 20;

pub struct Job {
    pub title: String,
    stop: Arc<AtomicBool>,
    rx: Receiver<Result<Done, String>>,
    /// It reads a file, so a fault in it most likely comes from that file.
    reads: bool,
}

pub struct Jobs {
    pub list: Vec<Job>,
    ctx: Context,
}

impl Jobs {
    pub fn new(ctx: &Context) -> Jobs {
        Jobs { list: vec![], ctx: ctx.clone() }
    }
    pub fn start(&mut self, ctx: &Context, title: &str, work: impl FnOnce(&AtomicBool) -> Result<Done, String> + Send + 'static) {
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (s, c) = (stop.clone(), ctx.clone());
        let thread = std::thread::Builder::new().stack_size(STACK).spawn(move || {
            let _ = tx.send(work(&s));
            // After a fault in the work, the sender is gone, and that is how the window learns about it.
            c.request_repaint();
        });
        if thread.is_ok() {
            self.list.push(Job { title: title.into(), stop, rx, reads: false });
        }
    }
    /// Reads a file.
    pub fn open(&mut self, file: &str, work: impl FnOnce() -> Result<Done, String> + Send + 'static) {
        self.start(&self.ctx.clone(), &format!("Opening {file}"), move |_| work());
        if let Some(j) = self.list.last_mut() {
            j.reads = true;
        }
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
            let why = if j.reads {
                "This file can't be read. It may be damaged."
            } else {
                "This didn't work, because of a fault in the program. Your project is safe."
            };
            done.push((Err(why.into()), false));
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
            Ok(Done::Drawing(name, got)) => app.imported(name, got),
            Ok(Done::Picture(p, note)) => {
                if let Some(t) = note {
                    app.tell(t);
                }
                app.got_picture(p);
            }
            Ok(Done::Model(name, solid)) => {
                app.with_doc(|_, d| crate::panels::goods::add_model(d, &name, solid));
                app.set_table(crate::app::Table::Goods);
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
