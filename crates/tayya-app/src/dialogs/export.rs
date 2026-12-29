//! Exports to every format, and what to do with an imported drawing.

use super::{buttons, padded, window};
use crate::app::App;
use crate::doc::{Doc, Folded};
use crate::jobs::{write_all, Done};
use crate::lang::tr;
use crate::theme::pal;
use crate::view3d;
use crate::widgets::{list_row, note, number, plain, primary, section};
use crate::{files, paint2d};
use eframe::egui::{self, vec2, Sense};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tayya_fold::{export as fold_files, sequence};
use tayya_io::{Format, Options, Page};
use tayya_model::{expr::show as num, DrawingId, DrawingKind, Model3D, NcFormat, Object, Project};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Flat(Format),
    /// The flat box on paper, with its sizes and a title block.
    Paper,
    Nc,
    /// Every piece of steel of a die, with its bends: on paper, and as a table.
    Steel,
    SteelTable,
    Picture,
    Video,
    Web,
    Pdf3d,
    Gif,
    Frames,
    Glb,
    Obj,
    Stl,
}

impl Kind {
    fn all(k: &DrawingKind) -> Vec<Kind> {
        match k {
            DrawingKind::Model3D(_) => vec![Kind::Picture, Kind::Video, Kind::Web, Kind::Pdf3d, Kind::Gif, Kind::Frames, Kind::Glb, Kind::Obj, Kind::Stl],
            DrawingKind::Cam(_) => std::iter::once(Kind::Nc).chain(Format::EXPORTS.iter().map(|f| Kind::Flat(*f))).collect(),
            DrawingKind::Dieboard(d) if d.rotary.is_none() => Format::EXPORTS.iter().map(|f| Kind::Flat(*f)).chain([Kind::Steel, Kind::SteelTable]).collect(),
            _ => Format::EXPORTS.iter().map(|f| Kind::Flat(*f)).collect(),
        }
    }
    fn label(self) -> String {
        match self {
            Kind::Flat(f) => f.label().into(),
            Kind::Paper => "PDF".into(),
            Kind::Nc => "NC file for the cutting table".into(),
            Kind::Steel => "Bending list on paper".into(),
            Kind::SteelTable => "Bending list for Excel".into(),
            Kind::Picture => "PNG picture".into(),
            Kind::Video => "MP4 film".into(),
            Kind::Web => "Web page".into(),
            Kind::Pdf3d => "3D PDF".into(),
            Kind::Gif => "Animated GIF".into(),
            Kind::Frames => "PNG pictures, one for each frame".into(),
            Kind::Glb => "GLB with the folding animation".into(),
            Kind::Obj => "OBJ model".into(),
            Kind::Stl => "STL model".into(),
        }
    }
    fn ext(self, nc: NcFormat) -> &'static str {
        match self {
            Kind::Flat(f) => f.ext(),
            Kind::Paper | Kind::Steel | Kind::Pdf3d => "pdf",
            Kind::SteelTable => "csv",
            Kind::Nc if nc == NcFormat::GCode => "nc",
            Kind::Nc => "plt",
            Kind::Picture | Kind::Frames => "png",
            Kind::Video => "mp4",
            Kind::Web => "html",
            Kind::Gif => "gif",
            Kind::Glb => "glb",
            Kind::Obj => "obj",
            Kind::Stl => "stl",
        }
    }
}

pub struct Export {
    drawing: DrawingId,
    kinds: Vec<Kind>,
    kind: Kind,
    o: Options,
    width: f64,
    height: f64,
    clear: bool,
    fps: f64,
    left_out: usize,
    nc: NcFormat,
    /// No piece of steel is longer than this, in mm.
    longest: f64,
    /// Paper to split a PDF over. `None` makes one page of any size.
    paper: Option<&'static str>,
    /// Adds the areas that get glue.
    glue: bool,
    has_glue: bool,
}

/// Saves one drawing without asking for more than a place. `end` is added to the file's name.
pub fn quick(app: &mut App, ctx: &egui::Context, drawing: DrawingId, kind: Kind, o: Options, glue: bool, end: &str) {
    let name = app.doc().map_or("Box".into(), |d| d.project.name.clone());
    let o = Options { title: name.clone(), ..o };
    let e = Export {
        drawing,
        kinds: vec![],
        kind,
        o,
        width: 1600.0,
        height: 1200.0,
        clear: false,
        fps: 25.0,
        left_out: 0,
        nc: NcFormat::Hpgl,
        longest: crate::steel::LONGEST,
        paper: None,
        glue,
        has_glue: glue,
    };
    e.save_as(app, ctx, &format!("{name}, {}", tr(end)));
}

impl Export {
    pub fn open(app: &mut App, kind: Option<Kind>) -> Option<Export> {
        app.with_doc(|_, d| {
            let id = d.active;
            let k = d.kind()?.clone();
            let kinds = Kind::all(&k);
            let kind = kind.filter(|x| kinds.contains(x)).unwrap_or(kinds[0]);
            let nc = if let DrawingKind::Cam(c) = &k { c.format } else { NcFormat::Hpgl };
            Some(Export {
                drawing: id,
                kinds,
                kind,
                o: Options { title: d.project.name.clone(), ..Default::default() },
                width: 1600.0,
                height: 1200.0,
                clear: false,
                fps: 25.0,
                left_out: 0,
                nc,
                longest: crate::steel::LONGEST,
                paper: None,
                glue: false,
                has_glue: d.is_one_up() && !d.glue(id).is_empty(),
            })
        })
        .flatten()
    }

    pub fn show(&mut self, app: &mut App, ctx: &egui::Context) -> bool {
        if let Kind::Flat(f) = self.kind {
            let id = self.drawing;
            self.left_out = app.with_doc(|_, d| tayya_io::pictures_left_out(&d.derive(id).objects, f)).unwrap_or(0);
        }
        window(ctx, "Export", vec2(640.0, 0.0), |ui| {
            let c = pal(ui);
            padded(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui(vec2(300.0, 330.0), |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            for k in self.kinds.clone() {
                                if list_row(ui, &k.label(), "", self.kind == k, 0.0).clicked() {
                                    self.kind = k;
                                }
                            }
                        });
                    });
                    ui.add_space(14.0);
                    ui.vertical(|ui| {
                        ui.set_min_height(330.0);
                        section(ui, "Options");
                        self.options(ui);
                        if self.left_out > 0 && matches!(self.kind, Kind::Flat(_)) {
                            ui.add_space(8.0);
                            let what = if self.left_out == 1 { "1 image".into() } else { format!("{} images", self.left_out) };
                            ui.label(egui::RichText::new(tr(format!("This format can't hold pictures, so {what} will be missing."))).color(c.warn));
                        }
                    });
                });
            });
            buttons(ui, |ui| {
                let mut stay = true;
                if primary(ui, "Export...").clicked() {
                    stay = !self.save(app, ctx);
                }
                if plain(ui, "Cancel").clicked() {
                    stay = false;
                }
                stay
            })
        })
    }

    fn options(&mut self, ui: &mut egui::Ui) {
        let size = |ui: &mut egui::Ui, w: &mut f64, h: &mut f64| {
            ui.horizontal(|ui| {
                note(ui, "Size");
                number(ui, "w", w, 56.0);
                note(ui, "×");
                number(ui, "h", h, 56.0);
                note(ui, "px");
            });
            (*w, *h) = (w.clamp(64.0, 8000.0), h.clamp(64.0, 8000.0));
        };
        match self.kind {
            Kind::Flat(f) => {
                crate::widgets::check(ui, &mut self.o.dims, "Dimensions");
                crate::widgets::check(ui, &mut self.o.artwork, "Artwork: pictures, text and codes");
                if self.has_glue {
                    crate::widgets::check(ui, &mut self.glue, "Glue areas");
                }
                if matches!(f, Format::Dxf | Format::Dwg | Format::Cf2) {
                    crate::widgets::check(ui, &mut self.o.inches, "In inches");
                }
                if matches!(f, Format::Png | Format::Jpeg) {
                    ui.horizontal(|ui| {
                        note(ui, "Resolution");
                        number(ui, "dpi", &mut self.o.dpi, 56.0);
                        note(ui, "dpi");
                    });
                    self.o.dpi = self.o.dpi.clamp(20.0, 1200.0);
                }
                if !matches!(f, Format::Cf2 | Format::Hpgl | Format::Png | Format::Jpeg) {
                    ui.horizontal(|ui| {
                        note(ui, "Scale");
                        let mut p = self.o.scale * 100.0;
                        if number(ui, "scale", &mut p, 56.0) {
                            self.o.scale = p.clamp(0.1, 10_000.0) / 100.0;
                        }
                        note(ui, "%");
                    });
                }
                if f == Format::Pdf {
                    ui.horizontal(|ui| {
                        note(ui, "Pages");
                        let one = "One, as big as the drawing";
                        crate::widgets::combo("pages").width(190.0).selected_text(tr(self.paper.unwrap_or(one))).show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.paper, None, tr(one));
                            for p in crate::page::PAPERS {
                                ui.selectable_value(&mut self.paper, Some(p.0), tr(p.0));
                            }
                        });
                    });
                    if self.paper.is_some() {
                        note(ui, "Print them in real size, cut along the thin lines and glue them together.");
                    }
                }
            }
            Kind::Paper => {}
            Kind::Steel | Kind::SteelTable => {
                ui.horizontal(|ui| {
                    note(ui, "Longest piece");
                    number(ui, "longest", &mut self.longest, 56.0);
                    note(ui, "mm");
                });
                self.longest = self.longest.clamp(20.0, 10_000.0);
                note(ui, "Every knife and creasing rule with its length, bends and bridges. Sizes are in the middle of the steel, so take off what your bender adds.");
            }
            Kind::Nc => drop(note(ui, "Uses the tools and the format set in the tool path drawing.")),
            Kind::Picture => {
                size(ui, &mut self.width, &mut self.height);
                crate::widgets::check(ui, &mut self.clear, "See-through background");
            }
            Kind::Video | Kind::Gif | Kind::Frames => {
                size(ui, &mut self.width, &mut self.height);
                ui.horizontal(|ui| {
                    note(ui, "Frames a second");
                    number(ui, "fps", &mut self.fps, 46.0);
                });
                self.fps = self.fps.clamp(2.0, 60.0);
                if self.kind == Kind::Gif {
                    (self.width, self.height) = (self.width.min(1920.0), self.height.min(1920.0));
                } else if self.kind == Kind::Frames {
                    note(ui, "For video programs. They turn the pictures into a film.");
                }
            }
            Kind::Web => drop(note(ui, "One file to send to a customer. The box turns and folds in the browser, also on a phone.")),
            Kind::Pdf3d => drop(note(ui, "The box turns in Adobe Acrobat Reader on a computer. Other programs show a picture of it.")),
            Kind::Glb => drop(note(ui, "For web pages, phones and 3D programs. Opens with the folding.")),
            Kind::Obj | Kind::Stl => drop(note(ui, "The box as it stands now, with the board thickness.")),
        }
    }

    fn save(&mut self, app: &mut App, ctx: &egui::Context) -> bool {
        let name = app.doc().and_then(|d| Some(d.project.drawing(self.drawing)?.name.clone())).unwrap_or("Drawing".into());
        self.save_as(app, ctx, &name)
    }

    fn save_as(&self, app: &mut App, ctx: &egui::Context, name: &str) -> bool {
        let ext = self.kind.ext(self.nc);
        let name = files::safe_name(name);
        let mut dlg = rfd::FileDialog::new().add_filter(self.kind.label(), &[ext]).set_file_name(format!("{name}.{ext}"));
        if let Some(p) = app.doc().and_then(|d| d.path.as_ref()?.parent().map(Path::to_path_buf)) {
            dlg = dlg.set_directory(p);
        }
        let Some(path) = dlg.save_file() else { return false };
        let path = if path.extension().is_none() { path.with_extension(ext) } else { path };
        self.run(app, ctx, path);
        true
    }

    fn run(&self, app: &mut App, ctx: &egui::Context, path: PathBuf) {
        let id = self.drawing;
        match self.kind {
            Kind::Flat(f) => {
                let paper = self.paper.filter(|_| f == Format::Pdf);
                let r = app.with_doc(|_, d| if let Some(p) = paper { tiled(d, id, p, &self.o) } else { flat(d, id, f, &self.o, self.glue) });
                finish(app, path, r);
            }
            Kind::Paper => {
                let r = app.with_doc(|_, d| print_pdf(d));
                finish(app, path, r);
            }
            Kind::Steel | Kind::SteelTable => {
                let r = app.with_doc(|_, d| steel(d, id, self.kind, self.longest));
                finish(app, path, r);
            }
            Kind::Nc => {
                let r = app.with_doc(|_, d| nc(d, id));
                finish(app, path, r);
            }
            _ => {
                let got = app.with_doc(|_, d| Some((d.model(id)?.clone(), d.fold(id)?, d.looks.get(&id).map_or(f64::MAX, |l| l.time)))).flatten();
                let Some((m, f, time)) = got else { return };
                let (kind, w, h, fps, clear) = (self.kind, self.width as usize, self.height as usize, self.fps, self.clear);
                app.jobs.start(ctx, "Exporting", move |stop| Ok(Done::Files(model(&m, &f, kind, &path, time, (w, h), fps, clear, stop)?)));
            }
        }
    }
}

fn finish(app: &mut App, path: PathBuf, r: Option<Result<Vec<u8>, String>>) {
    match r {
        Some(Ok(data)) => write_all(app, &[(path, data)]),
        Some(Err(e)) => app.fail(e),
        None => {}
    }
}

fn tiled(d: &mut Doc, id: DrawingId, paper: &str, o: &Options) -> Result<Vec<u8>, String> {
    let x = d.derive(id);
    let wanted = |x: &&Object| (o.dims || !matches!(x.geom, tayya_model::Geom::Dim(_))) && (o.artwork || x.layer != tayya_model::Layer::Artwork);
    let shown: Vec<Object> = x.objects.iter().filter(|x| d.project.is_shown(x)).filter(wanted).cloned().collect();
    let pages = crate::page::tiles(&shown, paper, o.scale);
    if pages.len() > 400 {
        return Err(format!("This needs {} pages. Take a bigger paper or a smaller scale.", pages.len()));
    }
    let pages: Vec<Page> = pages.into_iter().map(|m| Page { w: m.w, h: m.h, objects: m.objects }).collect();
    tayya_io::pdf_pages(&d.project, &pages, o)
}

/// Objects of a drawing as they go into files.
fn flat(d: &mut Doc, id: DrawingId, f: Format, o: &Options, glue: bool) -> Result<Vec<u8>, String> {
    let x = d.derive(id);
    if let (Some((w, h)), Format::Pdf | Format::Ai) = (x.page, f) {
        // Print drawings are pages already.
        return tayya_io::pdf_pages(&d.project, &[Page { w, h, objects: x.objects.clone() }], &Options { scale: 1.0, ..o.clone() });
    }
    if glue {
        // The die maker's lines say where it lies.
        let own = |o: &&Object| d.project.style(o.style).process != tayya_model::Process::Glue;
        let mut objects: Vec<Object> = x.objects.iter().filter(own).cloned().collect();
        objects.extend(crate::glue::lines(&d.glue(id)));
        return tayya_io::export(&d.project, &objects, f, o);
    }
    tayya_io::export(&d.project, &x.objects, f, o)
}

/// The open drawing on paper, for printing.
pub fn print_pdf(d: &mut Doc) -> Result<Vec<u8>, String> {
    let id = d.active;
    if d.is_3d() {
        return Err("Export a picture of the 3D view to print it".into());
    }
    let x = d.derive(id);
    if x.page.is_some() {
        return flat(d, id, Format::Pdf, &Options::default(), false);
    }
    let b = d.extent(id);
    let p = crate::page::new_print(id, b.w() > b.h());
    let root = d.root();
    let ev = root.map(|r| d.eval(r));
    let m = d.material().cloned();
    // The sizes can't be read on top of the artwork, so a flat box goes on paper without it.
    let shown: Vec<Object> = x.objects.iter().filter(|o| !d.is_one_up() || o.layer != tayya_model::Layer::Artwork).cloned().collect();
    let made = crate::page::compose(&d.project, &p, &shown, m.as_ref(), ev.as_deref());
    tayya_io::pdf_pages(&d.project, &[Page { w: made.w, h: made.h, objects: made.objects }], &Options::default())
}

fn steel(d: &mut Doc, id: DrawingId, kind: Kind, longest: f64) -> Result<Vec<u8>, String> {
    let list = crate::steel::of(d, id, longest)?;
    if kind == Kind::SteelTable {
        return Ok(crate::steel::table(&list));
    }
    let pages: Vec<Page> = crate::steel::pages(&d.project, &list).into_iter().map(|m| Page { w: m.w, h: m.h, objects: m.objects }).collect();
    tayya_io::pdf_pages(&d.project, &pages, &Options { title: d.project.name.clone(), ..Default::default() })
}

fn nc(d: &mut Doc, id: DrawingId) -> Result<Vec<u8>, String> {
    let x = d.derive(id);
    let (Some(plan), Some(DrawingKind::Cam(c))) = (&x.plan, d.project.drawing(id).map(|x| &x.kind)) else { return Err("This isn't a tool path".into()) };
    if plan.passes.iter().all(|p| p.paths.is_empty()) {
        return Err("No tool has anything to cut".into());
    }
    let text = if c.format == NcFormat::Hpgl { tayya_produce::hpgl(plan, c) } else { tayya_produce::gcode(plan, c) };
    Ok(text.into_bytes())
}

#[allow(clippy::too_many_arguments)]
fn model(
    m: &Model3D,
    f: &Arc<Folded>,
    kind: Kind,
    path: &Path,
    time: f64,
    (w, h): (usize, usize),
    fps: f64,
    clear: bool,
    stop: &AtomicBool,
) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    let total = sequence::total_time(&f.phases);
    let bg = Some([236, 236, 234]);
    let one = |data: Vec<u8>| vec![(path.to_path_buf(), data)];
    let at = |t: f64| view3d::picture(m, f, t, w, h, if clear { None } else { bg }, &m.camera);
    let t = f.material.real_thickness;
    let body = || view3d::body_at(m, f, time);
    let count = ((total * fps).ceil() as usize).max(2);
    Ok(match kind {
        Kind::Picture => one(fold_files::png(&at(time))?),
        Kind::Video | Kind::Gif => {
            let mut stopped = false;
            let frame = |k: f64| {
                stopped |= stop.load(Ordering::Relaxed);
                if stopped {
                    tayya_fold::Frame { w, h, rgba: vec![255; w * h * 4] }
                } else {
                    at(k * total)
                }
            };
            one(if kind == Kind::Gif { fold_files::gif(count, (1000.0 / fps) as u32, frame)? } else { tayya_fold::video::mp4(count, fps, frame)? })
        }
        Kind::Frames => {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let mut out = vec![];
            for i in 0..count {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                out.push((path.with_file_name(format!("{stem}_{:04}.png", i + 1)), fold_files::png(&at(total * i as f64 / (count - 1) as f64))?));
            }
            out
        }
        Kind::Web => {
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            one(view3d::web_page(m, f, &name)?.into_bytes())
        }
        Kind::Pdf3d => {
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            one(view3d::pdf(m, f, time, &name)?)
        }
        Kind::Glb => {
            let art = m.show_images.then_some(&f.artwork).filter(|a| a.front.is_some() || a.back.is_some());
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            one(fold_files::glb(
                &f.structure,
                &f.setup,
                &f.phases,
                t,
                f.material.front,
                f.material.back,
                art,
                (!m.goods.is_empty()).then(|| view3d::body_at(m, f, total)).as_ref(),
                &name,
            ))
        }
        Kind::Obj => one(fold_files::obj(&body()).into_bytes()),
        Kind::Stl => one(fold_files::stl(&body())),
        Kind::Flat(_) | Kind::Paper | Kind::Nc | Kind::Steel | Kind::SteelTable => vec![],
    })
}

/// A project file, or a drawing from another program in a project of its own.
fn read_any(path: &Path) -> Result<Project, String> {
    let data = files::read(path)?;
    let ext = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let Some(format) = tayya_io::Format::from_ext(&ext).filter(|f| tayya_io::Format::IMPORTS.contains(f)) else {
        return crate::files::project(&data);
    };
    let got = tayya_io::import(&data, format, None)?;
    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let (mut p, id) = tayya_model::project::blank_project(&name, Default::default());
    if let Some(one) = p.one_up_mut(id) {
        crate::doc::push_objects(one, got.objects);
    }
    Ok(p)
}

/// `packaging-suite --export file.dxf project.afbox [drawing name]`: exports without opening a window.
pub fn run_from_command_line(args: &[String]) -> Result<String, String> {
    let (out, input) = (args.first().ok_or("Name the file to write")?, args.get(1).ok_or("Name the project to read")?);
    let p = read_any(Path::new(input))?;
    let id = match args.get(2) {
        Some(n) => p.drawings.iter().find(|d| d.name == *n).ok_or_else(|| format!("There is no drawing called {n}"))?.id,
        None => p.drawings.first().ok_or("The project is empty")?.id,
    };
    let path = PathBuf::from(out);
    let ext = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let mut d = Doc::new(p, id);
    let kind = d.kind().cloned().ok_or("The drawing is empty")?;
    let list = Kind::all(&kind);
    let k = list
        .into_iter()
        .find(|k| k.ext(if ext == "nc" { NcFormat::GCode } else { NcFormat::Hpgl }) == ext)
        .ok_or_else(|| format!("This drawing can't be saved as .{ext}"))?;
    let files_out = match k {
        Kind::Flat(f) => {
            let o = Options { title: d.project.name.clone(), ..Default::default() };
            vec![(path, flat(&mut d, id, f, &o, false)?)]
        }
        Kind::Nc => vec![(path, nc(&mut d, id)?)],
        Kind::Steel | Kind::SteelTable => vec![(path, steel(&mut d, id, k, crate::steel::LONGEST)?)],
        _ => {
            let (m, f) = (d.model(id).cloned().ok_or("Not a 3D drawing")?, d.fold(id).ok_or("Nothing to fold")?);
            model(&m, &f, k, &path, f64::MAX, (800, 600), 15.0, false, &AtomicBool::new(false))?
        }
    };
    for (p, data) in &files_out {
        files::write(p, data)?;
    }
    Ok(format!("Wrote {}", files_out[0].0.display()))
}

// ---- Import -----------------------------------------------------------------------------------

/// An imported drawing on its way into the project.
pub struct Imported {
    name: String,
    objects: Vec<Object>,
    notes: Vec<String>,
    scale: f64,
    clean: bool,
}

impl Imported {
    pub fn new(name: String, got: tayya_io::Imported) -> Imported {
        Imported { name, objects: got.objects, notes: got.notes, scale: 100.0, clean: true }
    }

    pub fn show(&mut self, app: &mut App, ctx: &egui::Context) -> bool {
        window(ctx, &format!("Import {}", self.name), vec2(640.0, 0.0), |ui| {
            let c = pal(ui);
            let dark = ui.visuals().dark_mode;
            padded(ui, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 300.0), Sense::hover());
                ui.painter().rect_filled(r, 4.0, c.chrome);
                let fallback = Project::default();
                paint2d::thumbnail(ui.painter(), r.shrink(8.0), app.doc().map_or(&fallback, |d| &d.project), &self.objects, dark);
                let b = self.objects.iter().fold(tayya_geom::BBox::EMPTY, |b, o| b.union(o.bbox()));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    note(ui, "Size");
                    let (mut w, k) = (b.w() * self.scale / 100.0, b.h() * self.scale / 100.0);
                    if number(ui, "wide", &mut w, 70.0) && w > 0.0 && b.w() > 0.0 {
                        self.scale = w / b.w() * 100.0;
                    }
                    note(ui, &format!("x {} mm", num(k, 2)));
                    ui.add_space(14.0);
                    note(ui, "Scale");
                    number(ui, "scale", &mut self.scale, 60.0);
                    note(ui, "%");
                    self.scale = self.scale.clamp(0.001, 1e6);
                });
                crate::widgets::check(ui, &mut self.clean, "Join small pieces into lines and arcs");
                for n in self.notes.iter().take(8) {
                    note(ui, n);
                }
            });
            buttons(ui, |ui| {
                let mut stay = true;
                if primary(ui, "Import").clicked() {
                    let m = tayya_geom::Xf::scale(self.scale / 100.0, self.scale / 100.0);
                    let mut list: Vec<Object> = self.objects.iter().flat_map(|o| o.transformed(&m)).collect();
                    if self.clean {
                        list = tayya_io::clean_up(list, 0.02);
                    }
                    app.with_doc(|_, d| {
                        let ids = d.add_objects("Import", list);
                        d.sel = ids.into_iter().collect();
                    });
                    app.fit = true;
                    stay = false;
                }
                if plain(ui, "Cancel").clicked() {
                    stay = false;
                }
                stay
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The box to try at a print shop, with all its files:
    /// `TAYYA_KIT=folder cargo test -p tayya test_box -- --ignored`
    #[test]
    #[ignore = "writes files for a print shop"]
    fn test_box() {
        let to = PathBuf::from(std::env::var("TAYYA_KIT").unwrap());
        crate::lang::set_arabic(std::env::var("TAYYA_ENGLISH").is_err());
        let d = tayya_library::designs().iter().find(|d| d.code == "A20.20.03.01").unwrap();
        let (mut p, id) = tayya_library::open_design(d, crate::thumbs::default_material(d.board));
        for (name, size) in [("A", 70.0), ("B", 45.0), ("H", 120.0)] {
            p.params.rows.iter_mut().find(|r| r.name == name).unwrap().expr = size.to_string();
        }
        p.name = "Test box 70x45x120".into();
        p.add_drawing("Box_3D", DrawingKind::Model3D(Model3D::new(id)));
        let mut d = Doc::new(p, id);
        let write = |name: String, data: Vec<u8>| files::write(&to.join(name), &data).unwrap();
        let o = Options { dims: false, title: "Test box".into(), ..Default::default() };
        for f in [Format::Pdf, Format::Dxf, Format::Dwg, Format::Cf2, Format::Ai] {
            write(format!("test-box-cut.{}", f.ext()), flat(&mut d, id, f, &o, false).unwrap());
        }
        write("test-box-sizes.pdf".into(), print_pdf(&mut d).unwrap());
        write("test-box.afbox".into(), d.project.to_file().unwrap());
        let b = d.extent(id);
        println!("{} {:.2} x {:.2} mm", d.project.name, b.w(), b.h());
        for r in &d.project.params.rows {
            println!("{} = {} {}", r.name, r.expr, r.note);
        }
    }
}
