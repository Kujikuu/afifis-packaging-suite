//! Small pictures of the library designs, made in the background the first time they are seen.

use crate::doc::Doc;
use crate::view3d;
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use tayya_library::Design;
use tayya_model::{Camera, Material, Model3D, Object, Project};

/// A design opened with its starting sizes.
pub struct Opened {
    pub project: Project,
    pub flat: Vec<Object>,
    pub size: (f64, f64),
}

struct Ready {
    key: String,
    opened: Option<Arc<Opened>>,
    image: Option<ColorImage>,
}

pub struct Thumbs {
    map: HashMap<String, (Option<Arc<Opened>>, Option<TextureHandle>)>,
    tx: Sender<Ready>,
    rx: Receiver<Ready>,
    ctx: Context,
}

/// Where a design comes from.
#[derive(Clone)]
pub enum Source {
    Library(&'static Design),
    File(PathBuf),
}

impl PartialEq for Source {
    fn eq(&self, o: &Source) -> bool {
        self.key() == o.key()
    }
}

pub use tayya_library::board_for as default_material;

impl Source {
    pub fn key(&self) -> String {
        match self {
            Source::Library(d) => d.code.clone(),
            // A saved change gives the file a new picture.
            Source::File(p) => {
                let changed = std::fs::metadata(p).and_then(|m| m.modified()).ok();
                format!("{} {changed:?}", p.to_string_lossy())
            }
        }
    }
    pub fn name(&self) -> String {
        match self {
            Source::Library(d) => d.code.clone(),
            Source::File(p) => p.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
        }
    }
    pub fn open(&self, material: Option<&Material>) -> Result<(Project, u32), String> {
        match self {
            Source::Library(d) => Ok(tayya_library::open_design(d, material.cloned().unwrap_or_else(|| default_material(d.board)))),
            Source::File(p) => {
                let mut pr = crate::files::project(&crate::files::read(p)?)?;
                let id = pr.drawings.first().ok_or("This file has no drawings")?.id;
                if let (Some(m), Some(o)) = (material, pr.one_up_mut(id)) {
                    o.material = m.clone();
                }
                Ok((pr, id))
            }
        }
    }
}

pub const SIZE: usize = 260;

impl Thumbs {
    pub fn new(ctx: &Context) -> Thumbs {
        let (tx, rx) = channel();
        Thumbs { map: HashMap::new(), tx, rx, ctx: ctx.clone() }
    }

    fn collect(&mut self) {
        while let Ok(r) = self.rx.try_recv() {
            let tex = r.image.map(|i| self.ctx.load_texture(&r.key, i, TextureOptions::LINEAR));
            self.map.insert(r.key, (r.opened, tex));
        }
    }

    /// The opened design and its 3D picture. Both come a moment after the first call.
    pub fn get(&mut self, s: &Source) -> (Option<Arc<Opened>>, Option<TextureHandle>) {
        self.collect();
        let key = s.key();
        if let Some(x) = self.map.get(&key) {
            return x.clone();
        }
        self.map.insert(key.clone(), (None, None));
        let (tx, ctx, s) = (self.tx.clone(), self.ctx.clone(), s.clone());
        rayon::spawn_fifo(move || {
            let r = make(&s);
            let (opened, image) = r.map_or((None, None), |(o, i)| (Some(Arc::new(o)), Some(i)));
            let _ = tx.send(Ready { key, opened, image });
            ctx.request_repaint();
        });
        (None, None)
    }
}

fn make(s: &Source) -> Option<(Opened, ColorImage)> {
    let (project, id) = s.open(None).ok()?;
    let mut doc = Doc::new(project, id);
    let m = doc.project.make_model(id);
    let f = doc.fold(m)?;
    let model = Model3D::new(id);
    // A project of the user looks as it was left. A design shows how it works.
    let body = if matches!(s, Source::Library(_)) { view3d::body_in_library(&model, &f) } else { view3d::body_to_show(&model, &f) };
    let pic = view3d::picture_of(&body, &model, &f, None, SIZE, SIZE, None, &Camera { zoom: 0.94, ..Default::default() });
    let ev = doc.eval(id);
    let b = ev.bbox();
    let image = ColorImage::from_rgba_unmultiplied([pic.w, pic.h], &pic.rgba);
    let flat = ev.objects.clone();
    Some((Opened { project: doc.project, flat, size: (b.w(), b.h()) }, image))
}
