//! The program itself: open projects, running commands, messages and automatic saves.

use crate::act::Say;
use crate::brand;
use crate::canvas::{self, Drag};
use crate::command::{Cmd, Keys};
use crate::dialogs::{self, Dialog};
use crate::doc::{cost_rows, Doc, Placing};
use crate::jobs::Done;
use crate::paint2d::Pictures;
use crate::prefs::Prefs;
use crate::thumbs::Thumbs;
use crate::tools::Tool;
use crate::{files, page, shell, theme, view3d};
use eframe::egui::{self, Key};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::time::Instant;
use tayya_geom::{BBox, Xf, P2};
use tayya_model::{component::instance_of, DrawingKind, Method, Model3D, ObjId, Object, Picture, Shading, StyleId};

/// Pictures made of pixels, by their file extension.
const PICTURES: &[&str] = &["png", "jpg", "jpeg"];

/// Which objects an area takes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickMode {
    /// Depends on the direction of the drag.
    Auto,
    Crossing,
    Inside,
    Outside,
    Lasso,
}

/// Groups of tools above the drawing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Objects,
    Transformations,
    Dimensions,
    Relations,
    Model,
    Layout,
    Diemaking,
    Counterplate,
    Cam,
    Print,
}

/// Tables on the right.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Table {
    Components,
    Parameters,
    Cost,
    Styles,
    Drawings,
    Dimensions,
    Animation,
    Panels,
    Goods,
    Details,
}

pub struct App {
    pub docs: Vec<Option<Doc>>,
    pub at: usize,
    pub prefs: Prefs,
    saved_prefs: Prefs,
    pub dialog: Option<Dialog>,
    pub message: Option<(String, bool, Instant)>,
    pub group: Group,
    pub table: Table,
    /// Keeps the table that was open for each kind of drawing.
    pub tables: std::collections::HashMap<&'static str, Table>,
    pub drag: Drag,
    pub pick: PickMode,
    /// Areas take only this style.
    pub filter: Option<StyleId>,
    pub mouse: Option<P2>,
    pub fit: bool,
    pub pictures: Pictures,
    /// Picture that is being placed.
    pub picture: Option<Picture>,
    pub typed: Option<String>,
    /// Where the drawing stands in the window.
    pub canvas: egui::Rect,
    clip: Vec<Object>,
    /// Commands asked for while a menu was being drawn.
    pub queue: Vec<Cmd>,
    pub thumbs: Thumbs,
    /// Which designs the start page shows.
    pub browser: crate::gallery::Browser,
    pub speed3d: f64,
    chord: Vec<String>,
    chord_at: Instant,
    /// What the window's title bar says now.
    title: String,
    pub safety: crate::safety::Safety,
    pub jobs: crate::jobs::Jobs,
    quitting: bool,
    pub folder: Vec<String>,
    pub component: Option<String>,
    pub simple: crate::simple::Simple,
    /// Shown before anything else, and then gone.
    pub splash: Option<crate::intro::Splash>,
    pub welcome: Option<crate::intro::Welcome>,
    /// Whether scrolling comes from a trackpad, where two fingers move the picture.
    pub trackpad: bool,
    /// The menus are in the bar of the system, so the easy view doesn't show them again.
    pub system_menus: bool,
    /// The last command that a system menu gave.
    #[cfg(target_os = "macos")]
    last_menu: Option<(Cmd, Instant)>,
    #[cfg(target_os = "macos")]
    bar: Option<crate::mac_menu::Bar>,
    /// Component under the mouse in the list, marked in the drawing.
    pub pointed: Option<u32>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, open: Vec<PathBuf>) -> App {
        let first = Prefs::never_saved();
        let prefs = Prefs::load();
        theme::install_fonts(&cc.egui_ctx);
        // Those keys zoom the drawing, not the letters of the window.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        cc.egui_ctx.add_plugin(crate::typing::InTurn::default());
        cc.egui_ctx.add_plugin(crate::mirror::Mirror::default());
        crate::lang::set_arabic(prefs.arabic);
        theme::apply(&cc.egui_ctx, prefs.dark);
        cc.egui_ctx.set_zoom_factor(prefs.ui_scale.clamp(0.5, 3.0));
        let mut a = App {
            docs: vec![],
            at: 0,
            saved_prefs: prefs.clone(),
            prefs,
            dialog: None,
            message: None,
            group: Group::Objects,
            table: Table::Components,
            tables: Default::default(),
            drag: Drag::None,
            pick: PickMode::Auto,
            filter: None,
            mouse: None,
            fit: true,
            pictures: Pictures::default(),
            picture: None,
            typed: None,
            canvas: egui::Rect::NOTHING,
            clip: vec![],
            queue: vec![],
            thumbs: Thumbs::new(&cc.egui_ctx),
            browser: Default::default(),
            speed3d: 1.0,
            chord: vec![],
            chord_at: Instant::now(),
            title: String::new(),
            safety: Default::default(),
            jobs: crate::jobs::Jobs::new(&cc.egui_ctx),
            quitting: false,
            folder: vec![],
            component: None,
            simple: Default::default(),
            // The tests start with the program itself.
            splash: (!cfg!(test)).then(|| crate::intro::Splash::new(&cc.egui_ctx)),
            welcome: (first && !cfg!(test)).then(crate::intro::Welcome::new),
            trackpad: false,
            system_menus: false,
            #[cfg(target_os = "macos")]
            last_menu: None,
            #[cfg(target_os = "macos")]
            bar: None,
            pointed: None,
        };
        for p in open {
            a.open_path(&p);
        }
        // The tests share one folder, and would find each other's copies.
        if !cfg!(test) {
            a.offer_rescue();
        }
        a
    }

    /// The splash screen and the welcome. Says whether the program itself is drawn too.
    fn intro(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) -> bool {
        if let Some(mut s) = self.splash.take() {
            if s.show(self, ctx) {
                let covers = s.covers();
                self.splash = Some(s);
                if covers {
                    return false;
                }
            }
        }
        if let Some(mut w) = self.welcome.take() {
            if w.show(self, ui) {
                self.welcome = Some(w);
                return false;
            }
            // From now on there are settings, so the welcome doesn't come back.
            if let Err(e) = self.prefs.save() {
                self.fail(e);
            }
        }
        true
    }

    // ---- Projects -------------------------------------------------------------------------

    pub fn doc(&self) -> Option<&Doc> {
        self.docs.get(self.at)?.as_ref()
    }
    pub fn doc_mut(&mut self) -> Option<&mut Doc> {
        self.docs.get_mut(self.at)?.as_mut()
    }
    /// Takes the open project out for a moment, so that it and the app can both be changed.
    pub fn take_doc(&mut self) -> Option<Doc> {
        self.docs.get_mut(self.at)?.take()
    }
    pub fn put_doc(&mut self, d: Doc) {
        if let Some(slot) = self.docs.get_mut(self.at) {
            *slot = Some(d);
        }
    }
    /// Runs something with both the app and the open project.
    pub fn with_doc<R>(&mut self, f: impl FnOnce(&mut App, &mut Doc) -> R) -> Option<R> {
        let mut d = self.take_doc()?;
        // The project comes back in its place even when a fault stops the work on it.
        let r = catch_unwind(AssertUnwindSafe(|| f(self, &mut d)));
        self.put_doc(d);
        match r {
            Ok(r) => Some(r),
            Err(fault) => resume_unwind(fault),
        }
    }
    pub fn titles(&self) -> Vec<String> {
        self.docs.iter().map(|d| d.as_ref().map_or(String::new(), Doc::title)).collect()
    }
    pub fn add_doc(&mut self, mut d: Doc) {
        d.history.limit = self.prefs.undo_limit;
        let own_costs = !d.project.cost.is_empty() && d.path.is_some();
        d.project.cost = cost_rows(&d.project);
        for r in d.project.cost.iter_mut().filter(|r| r.input && !own_costs) {
            if let Some(x) = self.prefs.prices.get(&r.name) {
                r.expr = x.clone();
            }
        }
        self.docs.push(Some(d));
        self.simple.home = false;
        self.simple.part = None;
        self.at = self.docs.len() - 1;
        self.fit = true;
        self.after_switch();
    }
    pub fn go_to_doc(&mut self, i: usize) {
        if i < self.docs.len() && i != self.at {
            self.at = i;
            self.simple.home = false;
            self.simple.part = None;
            self.after_switch();
        }
    }
    pub fn go_to_drawing(&mut self, id: u32) {
        if let Some(d) = self.doc_mut() {
            d.go_to(id);
        }
        self.after_switch();
    }

    /// Shows the tools and tables that belong to the open drawing.
    pub fn after_switch(&mut self) {
        self.drag = Drag::None;
        let Some(kind) = self.doc().and_then(Doc::kind).cloned() else { return };
        let one_up_groups = [Group::Objects, Group::Transformations, Group::Dimensions, Group::Relations];
        self.group = match &kind {
            DrawingKind::OneUp(_) if one_up_groups.contains(&self.group) => self.group,
            DrawingKind::OneUp(_) => Group::Objects,
            DrawingKind::Model3D(_) => Group::Model,
            DrawingKind::Layout(_) => Group::Layout,
            DrawingKind::Dieboard(_) | DrawingKind::Stripping(_) | DrawingKind::Varnish(_) => Group::Diemaking,
            DrawingKind::Counterplate(_) => Group::Counterplate,
            DrawingKind::Cam(_) => Group::Cam,
            DrawingKind::Print(_) => Group::Print,
        };
        let list = shell::tables_for(&kind);
        let last = self.tables.get(shell::kind_name(&kind)).copied();
        self.table = last.filter(|t| list.contains(t)).unwrap_or(list[0]);
        self.step_of_drawing();
    }

    pub fn say(&mut self, s: Say) {
        if let Some((text, bad)) = s {
            self.message = Some((text, bad, Instant::now()));
        }
    }
    pub fn tell(&mut self, text: impl Into<String>) {
        self.message = Some((text.into(), false, Instant::now()));
    }
    pub fn fail(&mut self, text: impl Into<String>) {
        self.message = Some((text.into(), true, Instant::now()));
    }
    pub fn dialog_open(&self) -> bool {
        self.dialog.is_some()
    }

    pub fn open_path(&mut self, path: &Path) {
        if let Some(i) = self.docs.iter().position(|d| d.as_ref().is_some_and(|d| d.path.as_deref() == Some(path))) {
            self.go_to_doc(i);
            return;
        }
        let is_ours = files::is_project(path);
        if !is_ours {
            self.import_path(path);
            return;
        }
        match files::read(path).and_then(|d| crate::files::project(&d)) {
            Ok(p) => {
                let first = p.drawings.first().map_or(0, |d| d.id);
                let mut d = Doc::new(p, first);
                d.path = Some(path.to_path_buf());
                self.prefs.remember(path);
                self.add_doc(d);
            }
            Err(e) => self.fail(e),
        }
    }

    fn open_dialog(&mut self) {
        let mut all = vec![files::EXT, files::OLD_EXT];
        all.extend(tayya_io::Format::IMPORTS.iter().flat_map(|f| f.exts()));
        let picked = rfd::FileDialog::new()
            .add_filter("Projects and drawings", &all)
            .add_filter(format!("{} project", brand::NAME), &[files::EXT, files::OLD_EXT])
            .pick_files();
        for p in picked.into_iter().flatten() {
            self.open_path(&p);
        }
    }

    pub fn save(&mut self, choose: bool) -> bool {
        let Some(d) = self.doc() else { return false };
        let old = d.path.clone();
        let path = match (&old, choose) {
            (Some(p), false) => p.clone(),
            _ => {
                let name = files::safe_name(d.title().trim_end_matches(" *"));
                let mut dlg =
                    rfd::FileDialog::new().add_filter(format!("{} project", brand::NAME), &[files::EXT]).set_file_name(format!("{name}.{}", files::EXT));
                if let Some(dir) = old.as_ref().and_then(|p| p.parent()) {
                    dlg = dlg.set_directory(dir);
                }
                let Some(p) = dlg.save_file() else { return false };
                if p.extension().is_none() {
                    p.with_extension(files::EXT)
                } else {
                    p
                }
            }
        };
        self.save_to(&path)
    }
    pub fn save_to(&mut self, path: &Path) -> bool {
        let Some(d) = self.doc_mut() else { return false };
        match d.project.to_file().and_then(|data| files::write(path, &data)) {
            Ok(()) => {
                d.dirty = false;
                d.path = Some(path.to_path_buf());
                self.prefs.remember(path);
                self.tell(format!("Saved {}", path.file_name().unwrap_or_default().to_string_lossy()));
                true
            }
            Err(e) => {
                self.fail(e);
                false
            }
        }
    }

    /// Closes the open project, or asks first when it has changes.
    pub fn close(&mut self) {
        match self.doc() {
            Some(d) if d.dirty => self.dialog = Some(Dialog::Unsaved),
            Some(_) => self.close_now(),
            None => {}
        }
    }
    pub fn close_now(&mut self) {
        if self.at < self.docs.len() {
            self.docs.remove(self.at);
            self.at = self.at.min(self.docs.len().saturating_sub(1));
            self.fit = true;
            self.after_switch();
        }
        if self.quitting {
            self.quit();
        }
    }
    pub fn stay(&mut self) {
        self.quitting = false;
    }
    /// Goes through the projects with changes one after the other, then leaves.
    fn quit(&mut self) {
        self.quitting = true;
        match self.docs.iter().position(|d| d.as_ref().is_some_and(|d| d.dirty)) {
            Some(i) => {
                self.go_to_doc(i);
                self.dialog = Some(Dialog::Unsaved);
            }
            None => {
                self.docs.clear();
                self.queue.push(Cmd::Quit);
            }
        }
    }

    /// Copies of changed projects from a session that ended badly.
    fn offer_rescue(&mut self) {
        let left = crate::safety::left_over();
        if !left.is_empty() && self.dialog.is_none() {
            self.dialog = Some(Dialog::Rescue(left));
        }
    }

    // ---- Import, clipboard ----------------------------------------------------------------

    fn import_dialog(&mut self) {
        let kinds: Vec<&str> = tayya_io::Format::IMPORTS.iter().flat_map(|f| f.exts()).copied().collect();
        if let Some(p) = rfd::FileDialog::new().add_filter("Drawings", &kinds).pick_file() {
            self.import_path(&p);
        }
    }

    /// Imports into the open drawing, or into a new project when none is open.
    /// Reads a file that isn't a project of ours. That happens beside the window, so a big file doesn't
    /// hold it up and a damaged one can't close it.
    pub fn import_path(&mut self, path: &Path) {
        let ext = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let file = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        // On an open box in the easy view, a page is the printed design. Elsewhere it is a drawing.
        let is_design = self.prefs.simple && self.doc().is_some_and(|d| d.root().is_some()) && tayya_io::art::EXTENSIONS.contains(&ext.as_str());
        if is_design || PICTURES.contains(&ext.as_str()) {
            self.load_picture(path);
            return;
        }
        let from = path.to_path_buf();
        if tayya_io::solid::EXTENSIONS.contains(&ext.as_str()) {
            match self.doc() {
                None => self.fail("Open a box first, then add the model to its 3D drawing"),
                Some(d) if !d.is_3d() => self.fail("Open a 3D drawing first, then add the model"),
                Some(_) => self.jobs.open(&file, move || Ok(Done::Model(name, tayya_io::solid::read(&files::read(&from)?, &ext)?))),
            }
            return;
        }
        let Some(format) = tayya_io::Format::from_ext(&ext).filter(|f| tayya_io::Format::IMPORTS.contains(f)) else {
            self.fail(format!("Files that end in .{ext} can't be opened"));
            return;
        };
        self.jobs.open(&file, move || Ok(Done::Drawing(name, tayya_io::import(&files::read(&from)?, format, None)?)));
    }

    /// Goes on with a drawing that was read.
    pub fn imported(&mut self, name: String, got: tayya_io::Imported) {
        if !self.doc().is_some_and(Doc::is_one_up) {
            let m = self.prefs.last_material.clone().unwrap_or_default();
            let (p, id) = tayya_model::project::blank_project(&name, m);
            self.add_doc(Doc::new(p, id));
        }
        self.dialog = Some(Dialog::Imported(dialogs::Imported::new(name, got)));
    }

    fn load_picture(&mut self, path: &Path) {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let ext = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let from = path.to_path_buf();
        self.jobs.open(&name.clone(), move || {
            let d = files::read(&from)?;
            if tayya_io::art::EXTENSIONS.contains(&ext.as_str()) {
                let art = tayya_io::art::read(&d, &ext, &name)?;
                let note = (art.pages > 1).then(|| format!("The file has {} pages. The first one is used.", art.pages));
                return Ok(Done::Picture(art.picture, note));
            }
            let img = image::load_from_memory(&d).map_err(|_| "This picture can't be read".to_string())?;
            let px = [img.width(), img.height()];
            Ok(Done::Picture(Picture { name, px, file: std::sync::Arc::new(d), place: Xf::default(), back_side: false, master: None }, None))
        });
    }

    /// Goes on with a picture that was read.
    pub fn got_picture(&mut self, picture: Picture) {
        self.picture = Some(picture);
        if self.prefs.simple && self.doc().is_some_and(|d| d.root().is_some()) {
            self.cover_with_picture();
        } else if let Some(d) = self.docs.get_mut(self.at).and_then(Option::as_mut).filter(|d| d.is_one_up()) {
            d.tool.start(Tool::PlaceImage);
            // A page knows how wide it is.
            if let Some(m) = self.picture.as_ref().and_then(|p| p.master.as_ref()) {
                d.tool.set("Width", m.size.x);
            }
        } else {
            self.fail("Open a flat drawing first, then add the image");
        }
    }

    /// The easy view puts a new picture over the whole box. From there it can be moved.
    fn cover_with_picture(&mut self) {
        self.go_to_step(crate::simple::Step::Artwork);
        let Some(p) = self.picture.take() else { return };
        self.with_doc(|_, d| {
            let area = d.eval(d.active).bbox();
            let place = if area.is_empty() { Xf::scale(100.0, 100.0 * f64::from(p.px[1]) / f64::from(p.px[0].max(1))) } else { crate::simple::cover(&p, area) };
            let o = crate::act::object(tayya_model::Geom::Picture(Picture { place, ..p }), d.style);
            d.sel = d.add_objects("Image", vec![o]).into_iter().collect();
        });
    }

    pub fn clip_at(&self, at: P2) -> Vec<Object> {
        let b = self.clip.iter().fold(BBox::EMPTY, |b, o| b.union(o.bbox()));
        let m = Xf::translate(at - b.center());
        self.clip.iter().flat_map(|o| o.transformed(&m)).collect()
    }
    pub fn paste_at(&mut self, doc: &mut Doc, at: P2) {
        let ids = doc.add_objects("Paste", self.clip_at(at));
        doc.tool.start(Tool::Select);
        doc.sel = ids.into_iter().collect();
    }

    // ---- Dialogs --------------------------------------------------------------------------

    pub fn open_component(&mut self, doc: &mut Doc, instance: u32) {
        self.dialog = dialogs::ComponentParams::open(doc, instance).map(Dialog::Component);
    }
    pub fn open_properties(&mut self) {
        self.dialog = Some(Dialog::Properties);
    }
    /// Starts putting a component on the drawing.
    pub fn place(&mut self, id: &str) {
        let found = tayya_library::component(id).or_else(|| self.doc_mut()?.component(id));
        let (Some(def), Some(d)) = (found, self.doc_mut()) else { return };
        if !d.is_one_up() {
            self.fail("Components go on a flat drawing");
            return;
        }
        d.sel.clear();
        d.placing = Some(Placing { def, binds: vec![], to: vec![] });
        d.tool.start(Tool::Component);
    }

    // ---- Commands -------------------------------------------------------------------------

    /// Whether a command can be used right now.
    pub fn can(&self, c: Cmd) -> bool {
        use Cmd::*;
        let Some(d) = self.doc() else {
            return matches!(
                c,
                New | Library
                    | Open
                    | Import
                    | Quit
                    | Preferences
                    | Guide
                    | Shortcuts
                    | News
                    | About
                    | ToggleDark
                    | ToggleSimple
                    | ToggleTables
                    | ComponentEditor
            );
        };
        let one_up = d.is_one_up();
        let three = d.is_3d();
        let layout = matches!(d.kind(), Some(DrawingKind::Layout(_)));
        let die = matches!(d.kind(), Some(DrawingKind::Dieboard(_)));
        let has = !d.sel.is_empty();
        match c {
            Undo => d.history.undo_name().is_some(),
            Redo => d.history.redo_name().is_some(),
            CutSel | Copy | Properties | SelectConnected | Explode | Contour | Join => one_up && has,
            AlignLeft | AlignRight | AlignTop | AlignBottom | AlignCenterH | AlignCenterV => one_up && d.sel.len() > 1,
            RelCoincident | RelParallel | RelPerpendicular | RelEqual | RelTangent | RelConcentric | RelDistance | RelAngle => one_up && d.sel.len() > 1,
            RelHorizontal | RelVertical | RelFix | RelLength => one_up && has,
            Paste => one_up && !self.clip.is_empty(),
            Delete => (one_up && has) || (layout && !d.sel_placed.is_empty()),
            TurnPlaced => layout && !d.sel_placed.is_empty(),
            ZoomSelected => !three && (has || !d.sel_placed.is_empty()),
            ZoomPrevious => d.views.before.iter().any(|v| v.0 == d.active),
            SelectAll | SelectInvert | SelectNone => one_up || layout,
            ToggleSide | TogglePoints | ToggleDims | DimAuto | Image => one_up,
            ToggleGlue => one_up || three,
            FindObjects => !three,
            BridgeTool | NickTool => die,
            New3D | NewLayout | AutoLayout | NestLayout | PlanRun | MaterialProps | CheckDesign | CostCalc => d.root().is_some(),
            NewDieboard | NewStripping | NewVarnish | NewCounterplate => tool_source(d).is_some(),
            NewCam => !three && !matches!(d.kind(), Some(DrawingKind::Print(_) | DrawingKind::Cam(_))),
            NewPrint => !three && !matches!(d.kind(), Some(DrawingKind::Print(_))),
            ExportNc => matches!(d.kind(), Some(DrawingKind::Cam(_))),
            ZoomWindow | ToggleGrid | ToggleSnap | ToggleSnapGrid | ToggleAxes | PickCrossing | PickInside | PickOutside | PickLasso => !three,
            AutoPhases | ViewIso | ViewFront | ViewBack | ViewTop | ViewBottom | ViewLeft | ViewRight | ShadeSolid | ShadeWired | ShadeTransparent
            | ShadeWire | ShowImages | Perspective | ToStart | StepBack | PlayBack | Play | PauseAnim | StepAhead | ToEnd | ExportVideo | ClientPicture
            | AddPart | ImportModel => three,
            _ => match c.tool() {
                Some(t) if t.is_3d() => three,
                Some(Tool::Select | Tool::Pan) => true,
                Some(_) => one_up,
                None => true,
            },
        }
    }

    /// Whether a switch is on, or a tool is running.
    pub fn is_on(&self, c: Cmd) -> bool {
        let p = &self.prefs;
        let d = self.doc();
        let shade = |s| d.and_then(|d| d.model(d.active)).is_some_and(|m| m.shading == s);
        match c {
            Cmd::ToggleGrid => p.grid,
            Cmd::ToggleSnapGrid => p.snap_grid,
            Cmd::ToggleSnap => p.snap,
            Cmd::ToggleAxes => p.axes,
            Cmd::TogglePoints => p.points,
            Cmd::ToggleTables => p.show_tables,
            Cmd::ToggleDark => p.dark,
            Cmd::ToggleSimple => p.simple,
            Cmd::ToggleSide => d.is_some_and(|d| d.rear),
            Cmd::ToggleGlue => d.and_then(|d| d.project.one_up(d.root()?)).is_some_and(|o| o.show_glue),
            Cmd::ToggleDims => d.and_then(|d| d.project.one_up(d.active)).is_some_and(|o| o.show_dims),
            Cmd::PickCrossing => self.pick == PickMode::Crossing,
            Cmd::PickInside => self.pick == PickMode::Inside,
            Cmd::PickOutside => self.pick == PickMode::Outside,
            Cmd::PickLasso => self.pick == PickMode::Lasso,
            Cmd::ShadeSolid => shade(Shading::Solid),
            Cmd::ShadeWired => shade(Shading::SolidWired),
            Cmd::ShadeTransparent => shade(Shading::Transparent),
            Cmd::ShadeWire => shade(Shading::Wireframe),
            Cmd::ShowImages => d.and_then(|d| d.model(d.active)).is_some_and(|m| m.show_images),
            Cmd::Perspective => d.and_then(|d| d.model(d.active)).is_some_and(|m| m.camera.perspective),
            Cmd::Play => d.and_then(|d| d.looks.get(&d.active)).is_some_and(|l| l.speed > 0.0),
            Cmd::PlayBack => d.and_then(|d| d.looks.get(&d.active)).is_some_and(|l| l.speed < 0.0),
            _ => c.tool().is_some_and(|t| d.is_some_and(|d| d.tool.tool == t)),
        }
    }

    pub fn run(&mut self, ctx: &egui::Context, c: Cmd) {
        use Cmd::*;
        if !self.can(c) {
            return;
        }
        if let Some(t) = c.tool() {
            if let Some(d) = self.doc_mut() {
                d.placing = None;
                // A second press on a running tool leaves it.
                let again = d.tool.tool == t && t != Tool::Select;
                d.tool.start(if again { Tool::Select } else { t });
            }
            return;
        }
        match c {
            New => self.dialog = Some(Dialog::New(Box::new(dialogs::Wizard::new(self, false)))),
            Library => self.dialog = Some(Dialog::New(Box::new(dialogs::Wizard::new(self, true)))),
            Open => self.open_dialog(),
            Save => drop(self.save(false)),
            SaveAs => drop(self.save(true)),
            SaveTemplate => self.save_template(),
            Import => self.import_dialog(),
            Export => self.dialog = dialogs::Export::open(self, None).map(Dialog::Export),
            ExportPdf => self.dialog = dialogs::Export::open(self, Some(dialogs::Kind::Flat(tayya_io::Format::Pdf))).map(Dialog::Export),
            ClientPicture => dialogs::studio::open(self),
            AddPart => dialogs::part::AddPart::open(self),
            ExportVideo => self.dialog = dialogs::Export::open(self, Some(dialogs::Kind::Video)).map(Dialog::Export),
            ExportNc => self.dialog = dialogs::Export::open(self, Some(dialogs::Kind::Nc)).map(Dialog::Export),
            PrintFile => self.print(),
            ProjectProps => self.dialog = Some(Dialog::Project),
            MaterialProps => self.dialog = Some(Dialog::Material(self.doc().and_then(Doc::material).cloned().unwrap_or_default())),
            CloseProject => self.close(),
            Quit => {
                if self.docs.is_empty() {
                    self.safety.clear();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else {
                    self.quit();
                }
            }
            Undo | Redo => {
                let r = self.doc_mut().and_then(|d| if c == Undo { d.undo() } else { d.redo() });
                if let Some(what) = r {
                    self.tell(format!("{}: {what}", if c == Undo { "Undone" } else { "Done again" }));
                }
                self.after_switch();
            }
            CutSel | Copy => {
                if let Some(d) = self.doc_mut() {
                    let list = d.selected();
                    if c == CutSel {
                        let ids = d.sel.clone();
                        d.delete_objects(&ids);
                    }
                    self.clip = list.into_iter().map(|o| Object { id: 0, ..o }).collect();
                    // Pasting only reaches the window when the computer has something to paste.
                    ctx.copy_text(format!("{}: {}", crate::brand::NAME, self.clip.len()));
                }
            }
            Paste => {
                if let Some(d) = self.doc_mut() {
                    d.tool.start(Tool::PasteAt);
                }
            }
            Delete => self.delete(),
            SelectAll | SelectNone | SelectInvert => self.select(c),
            SelectConnected => self.select_connected(),
            FindObjects => self.dialog = Some(Dialog::Find(Default::default())),
            Properties => self.open_properties(),
            ZoomIn | ZoomOut | ZoomFit | ZoomSelected | ZoomPrevious => self.zoom(c),
            Redraw => {
                if let Some(d) = self.doc_mut() {
                    d.version += 1;
                }
            }
            ToggleGrid => self.prefs.grid = !self.prefs.grid,
            ToggleSnapGrid => self.prefs.snap_grid = !self.prefs.snap_grid,
            ToggleSnap => self.prefs.snap = !self.prefs.snap,
            ToggleAxes => self.prefs.axes = !self.prefs.axes,
            TogglePoints => self.prefs.points = !self.prefs.points,
            ToggleTables => self.prefs.show_tables = !self.prefs.show_tables,
            ToggleDark => {
                self.prefs.dark = !self.prefs.dark;
                theme::apply(ctx, self.prefs.dark);
            }
            ToggleSimple => {
                self.prefs.simple = !self.prefs.simple;
                self.simple.home = false;
                self.after_switch();
                self.fit = true;
            }
            ToggleSide => {
                if let Some(d) = self.doc_mut() {
                    d.rear = !d.rear;
                }
            }
            ToggleGlue => {
                if let Some((d, id)) = self.doc_mut().and_then(|d| d.root().map(|id| (d, id))) {
                    d.change("Glue areas", |p| {
                        if let Some(o) = p.one_up_mut(id) {
                            o.show_glue = !o.show_glue;
                        }
                    });
                }
            }
            ToggleDims => {
                if let Some(d) = self.doc_mut() {
                    let id = d.active;
                    d.change("Component dimensions", |p| {
                        if let Some(o) = p.one_up_mut(id) {
                            o.show_dims = !o.show_dims;
                        }
                    });
                }
            }
            PickCrossing | PickInside | PickOutside | PickLasso => {
                let m = match c {
                    PickCrossing => PickMode::Crossing,
                    PickInside => PickMode::Inside,
                    PickOutside => PickMode::Outside,
                    _ => PickMode::Lasso,
                };
                self.pick = if self.pick == m { PickMode::Auto } else { m };
            }
            Image => {
                if let Some(p) = rfd::FileDialog::new().add_filter("Images", &[PICTURES, tayya_io::art::EXTENSIONS].concat()).pick_file() {
                    self.load_picture(&p);
                }
            }
            Contour => {
                self.dialog =
                    Some(Dialog::Contour(self.doc().and_then(|d| d.project.one_up(d.active)).map_or(3.0, |o| if o.bleed > 0.0 { o.bleed } else { 3.0 })))
            }
            Join => self.doc_say(Doc::join),
            Explode => self.doc_say(Doc::explode),
            DimAuto => self.doc_say(Doc::overall_dims),
            AlignLeft | AlignRight | AlignTop | AlignBottom | AlignCenterH | AlignCenterV => self.doc_say(|d| d.align(c)),
            RelCoincident | RelHorizontal | RelVertical | RelParallel | RelPerpendicular | RelEqual | RelTangent | RelConcentric | RelFix | RelLength
            | RelDistance | RelAngle => self.doc_say(|d| d.relate(c)),
            New3D => self.new_3d(),
            ImportModel => {
                if let Some(path) = rfd::FileDialog::new().add_filter("3D models", tayya_io::solid::EXTENSIONS).pick_file() {
                    self.import_path(&path);
                }
            }
            AutoPhases | ShadeSolid | ShadeWired | ShadeTransparent | ShadeWire | ShowImages | Perspective | ViewIso | ViewFront | ViewBack | ViewTop
            | ViewBottom | ViewLeft | ViewRight => self.model(c),
            ToStart | StepBack | PlayBack | Play | PauseAnim | StepAhead | ToEnd => self.animate(c),
            NewLayout => self.dialog = self.with_doc(|a, d| dialogs::ArrayLayout::open(a, d)).flatten().map(Dialog::Layout),
            AutoLayout => self.dialog = self.with_doc(|a, d| dialogs::AutoLayout::open(a, d)).flatten().map(Dialog::Auto),
            PlanRun => self.dialog = self.with_doc(|a, d| dialogs::RunPlanner::open(a, d)).flatten().map(Dialog::Plan),
            NestLayout => self.dialog = self.with_doc(|a, d| dialogs::Nesting::open(a, d)).flatten().map(Dialog::Nest),
            TurnPlaced => {
                self.with_doc(|_, d| canvas::move_blanks(d, "Turn blanks", |b| Xf::about(b.center(), Xf::rotate(std::f64::consts::PI))));
            }
            NewDieboard | NewStripping | NewVarnish | NewCounterplate | NewCam | NewPrint => self.derived_drawing(c),
            CheckDesign => self.dialog = self.with_doc(|_, d| Dialog::Check(dialogs::check(d))),
            CostCalc => self.show_table(Table::Cost),
            ComponentEditor => self.dialog = Some(Dialog::Editor(Box::new(dialogs::Editor::new(self)))),
            Preferences => self.dialog = Some(Dialog::Preferences(dialogs::Page::General)),
            Shortcuts => self.dialog = Some(Dialog::Preferences(dialogs::Page::Shortcuts)),
            Guide => self.dialog = Some(Dialog::Guide(dialogs::Topic::Steps)),
            News => self.dialog = Some(Dialog::Guide(dialogs::Topic::News)),
            About => self.dialog = Some(Dialog::About(dialogs::About { copied: false })),
            _ => {}
        }
    }

    fn doc_say(&mut self, f: impl FnOnce(&mut Doc) -> Say) {
        let s = self.doc_mut().and_then(f);
        self.say(s);
    }

    pub fn show_table(&mut self, t: Table) {
        let Some(kind) = self.doc().and_then(Doc::kind) else { return };
        if !shell::tables_for(kind).contains(&t) {
            if let Some(root) = self.doc().and_then(Doc::root) {
                self.go_to_drawing(root);
            }
        }
        self.prefs.show_tables = true;
        self.set_table(t);
    }
    pub fn set_table(&mut self, t: Table) {
        self.table = t;
        if let Some(k) = self.doc().and_then(Doc::kind).map(shell::kind_name) {
            self.tables.insert(k, t);
        }
    }

    fn delete(&mut self) {
        let Some(d) = self.doc_mut() else { return };
        if d.is_one_up() {
            let ids = d.sel.clone();
            // A whole component goes as one; single lines of it are only taken out.
            let parts: std::collections::BTreeSet<u32> = ids.iter().filter_map(|i| instance_of(*i)).collect();
            let ev = d.eval(d.active);
            let whole = parts.len() == 1 && ev.objects.iter().filter(|o| instance_of(o.id) == parts.first().copied()).all(|o| ids.contains(&o.id));
            if let (true, Some(p)) = (whole, parts.first()) {
                let s = d.delete_component(*p);
                self.say(s);
            } else {
                d.delete_objects(&ids);
            }
            return;
        }
        let (id, gone) = (d.active, std::mem::take(&mut d.sel_placed));
        d.change("Delete blanks", |p| {
            if let Some(DrawingKind::Layout(l)) = p.drawing_mut(id).map(|d| &mut d.kind) {
                l.method = Method::Manual;
                let mut i = 0;
                l.placed.retain(|_| {
                    i += 1;
                    !gone.contains(&(i - 1))
                });
            }
        });
    }

    fn select(&mut self, c: Cmd) {
        let Some(d) = self.doc_mut() else { return };
        if d.is_one_up() {
            let ev = d.eval(d.active);
            let all: std::collections::BTreeSet<ObjId> =
                ev.objects.iter().filter(|o| d.project.is_shown(o) && !d.project.locked_layers.contains(&o.layer)).map(|o| o.id).collect();
            d.sel = match c {
                Cmd::SelectAll => all,
                Cmd::SelectInvert => all.difference(&d.sel).copied().collect(),
                _ => Default::default(),
            };
        } else if let Some(DrawingKind::Layout(l)) = d.kind() {
            let all: std::collections::BTreeSet<usize> = (0..l.placed.len()).collect();
            d.sel_placed = match c {
                Cmd::SelectAll => all,
                Cmd::SelectInvert => all.difference(&d.sel_placed).copied().collect(),
                _ => Default::default(),
            };
        }
    }

    fn select_connected(&mut self) {
        let Some(d) = self.doc_mut() else { return };
        let ev = d.eval(d.active);
        let ends = |o: &Object| o.as_curve().map(|c| [c.start(), c.end()]);
        let mut found = d.sel.clone();
        let mut open: Vec<ObjId> = found.iter().copied().collect();
        while let Some(id) = open.pop() {
            let Some(e) = ev.find(id).and_then(ends) else { continue };
            for o in ev.objects.iter().filter(|o| !found.contains(&o.id)).collect::<Vec<_>>() {
                if ends(o).is_some_and(|f| f.iter().any(|p| e.iter().any(|q| p.near(*q, 0.02)))) {
                    found.insert(o.id);
                    open.push(o.id);
                }
            }
        }
        d.sel = found;
    }

    fn zoom(&mut self, c: Cmd) {
        if c == Cmd::ZoomFit {
            self.with_doc(|_, d| {
                canvas::remember_view(d);
                let id = d.active;
                if d.is_3d() {
                    if let Some(mut cam) = d.model(id).map(|m| m.camera) {
                        (cam.zoom, cam.pan) = (1.0, [0.0, 0.0]);
                        view3d::set_camera(d, id, cam);
                    }
                }
            });
            self.fit = true;
            return;
        }
        let Some(d) = self.doc_mut() else { return };
        let id = d.active;
        if d.is_3d() {
            if let Some(mut cam) = d.model(id).map(|m| m.camera) {
                cam.zoom *= if c == Cmd::ZoomIn { 1.25 } else { 0.8 };
                view3d::set_camera(d, id, cam);
            }
            return;
        }
        match c {
            Cmd::ZoomIn | Cmd::ZoomOut => {
                if let Some(v) = d.views.now.get_mut(&id) {
                    v.scale *= if c == Cmd::ZoomIn { 1.25 } else { 0.8 };
                }
            }
            Cmd::ZoomPrevious => {
                if let Some(i) = d.views.before.iter().rposition(|v| v.0 == id) {
                    let (_, v) = d.views.before.remove(i);
                    d.views.now.insert(id, v);
                }
            }
            _ => {
                let b = if d.is_one_up() {
                    d.selected().iter().fold(BBox::EMPTY, |b, o| b.union(o.bbox()))
                } else {
                    let x = d.derive(id);
                    x.objects.iter().zip(&x.owner).filter(|o| o.1.is_some_and(|n| d.sel_placed.contains(&n))).fold(BBox::EMPTY, |b, o| b.union(o.0.bbox()))
                };
                if !b.is_empty() {
                    canvas::zoom_area(d, shell::last_canvas(), b);
                }
            }
        }
    }

    // ---- Making drawings ------------------------------------------------------------------

    fn new_3d(&mut self) {
        let Some(d) = self.doc_mut() else { return };
        let Some(root) = d.root() else { return };
        let name = format!("{}_3D", d.project.drawing(root).map_or("Drawing", |x| x.name.as_str()));
        let id = d.change("New 3D drawing", |p| p.add_drawing(&name, DrawingKind::Model3D(Model3D::new(root))));
        self.go_to_drawing(id);
    }

    fn derived_drawing(&mut self, c: Cmd) {
        let Some(d) = self.doc_mut() else { return };
        let tool = matches!(c, Cmd::NewDieboard | Cmd::NewStripping | Cmd::NewVarnish | Cmd::NewCounterplate);
        let Some(source) = (if tool { tool_source(d) } else { Some(d.active) }) else { return };
        let base = d.project.drawing(source).map_or(String::new(), |x| x.name.clone());
        let area = d.extent(source);
        let stamp = tayya_library::dieboard_defaults(source);
        let project = &d.project;
        let t = d.material().map_or(0.5, |m| m.real_thickness);
        let (suffix, kind) = match c {
            Cmd::NewDieboard => {
                // The board has to be bigger than what it cuts.
                let mut b = stamp;
                (b.board.w, b.board.h) = (b.board.w.max((area.w() / 10.0).ceil() * 10.0 + 80.0), b.board.h.max((area.h() / 10.0).ceil() * 10.0 + 80.0));
                ("Die", DrawingKind::Dieboard(b))
            }
            Cmd::NewStripping => ("Strip", DrawingKind::Stripping(tayya_model::StrippingDie { source, male_offset: 1.5, female_offset: 1.5 })),
            Cmd::NewVarnish => ("Varnish", DrawingKind::Varnish(tayya_model::VarnishPlate { source, over: 1.0, glue_gap: 2.0, fill: true })),
            Cmd::NewCounterplate => (
                "Plate",
                DrawingKind::Counterplate(tayya_model::Counterplate {
                    source,
                    thickness: (t * 1.2 * 10.0).ceil() / 10.0,
                    channel_width: 0.0,
                    edge_distance: 2.0,
                    chamfer: 15.0,
                }),
            ),
            Cmd::NewCam => (
                "CAM",
                DrawingKind::Cam(tayya_model::Cam {
                    source,
                    tools: tayya_produce::default_tools(project),
                    format: tayya_model::NcFormat::Hpgl,
                    repeat: 1,
                    origin: Default::default(),
                }),
            ),
            _ => ("Print", DrawingKind::Print(tayya_model::Print { company: self.prefs.company.clone(), ..page::new_print(source, area.w() > area.h()) })),
        };
        let Some(d) = self.doc_mut() else { return };
        let id = d.change(c.label(), |p| p.add_drawing(&format!("{base}_{suffix}"), kind));
        self.go_to_drawing(id);
        self.fit = true;
    }

    fn model(&mut self, c: Cmd) {
        let Some(d) = self.doc_mut() else { return };
        let id = d.active;
        let turn = |yaw: f64, pitch: f64| (yaw, pitch);
        let view = match c {
            Cmd::ViewIso => Some(turn(-35.0, 24.0)),
            Cmd::ViewFront => Some(turn(0.0, 0.0)),
            Cmd::ViewBack => Some(turn(180.0, 0.0)),
            Cmd::ViewTop => Some(turn(0.0, 89.0)),
            Cmd::ViewBottom => Some(turn(0.0, -89.0)),
            Cmd::ViewLeft => Some(turn(-90.0, 0.0)),
            Cmd::ViewRight => Some(turn(90.0, 0.0)),
            _ => None,
        };
        if let (Some((yaw, pitch)), Some(mut cam)) = (view, d.model(id).map(|m| m.camera)) {
            (cam.yaw, cam.pitch, cam.pan) = (yaw, pitch, [0.0, 0.0]);
            view3d::set_camera(d, id, cam);
            return;
        }
        d.change(c.label(), |p| {
            view3d::edit_model(p, id, |m| match c {
                Cmd::AutoPhases => m.phases.clear(),
                Cmd::ShadeSolid => m.shading = Shading::Solid,
                Cmd::ShadeWired => m.shading = Shading::SolidWired,
                Cmd::ShadeTransparent => m.shading = Shading::Transparent,
                Cmd::ShadeWire => m.shading = Shading::Wireframe,
                Cmd::ShowImages => m.show_images = !m.show_images,
                Cmd::Perspective => m.camera.perspective = !m.camera.perspective,
                _ => {}
            });
        });
    }

    fn animate(&mut self, c: Cmd) {
        let Some(d) = self.doc_mut() else { return };
        let id = d.active;
        let Some(f) = d.fold(id) else { return };
        let ends: Vec<f64> = std::iter::once(0.0)
            .chain(f.phases.iter().flat_map(|p| &p.steps).scan(0.0, |t, s| {
                *t += s.time;
                Some(*t)
            }))
            .collect();
        let total = ends.last().copied().unwrap_or(0.0);
        let l = d.looks.entry(id).or_default();
        l.time = l.time.clamp(0.0, total);
        match c {
            Cmd::ToStart => (l.time, l.speed) = (0.0, 0.0),
            Cmd::ToEnd => (l.time, l.speed) = (total, 0.0),
            Cmd::StepBack => (l.time, l.speed) = (ends.iter().rev().copied().find(|e| *e < l.time - 1e-6).unwrap_or(0.0), 0.0),
            Cmd::StepAhead => (l.time, l.speed) = (ends.iter().copied().find(|e| *e > l.time + 1e-6).unwrap_or(total), 0.0),
            Cmd::PauseAnim => l.speed = 0.0,
            Cmd::PlayBack => {
                l.speed = -1.0;
                if l.time <= 1e-6 {
                    l.time = total;
                }
            }
            _ => {
                l.speed = 1.0;
                if l.time >= total - 1e-6 {
                    l.time = 0.0;
                }
            }
        }
    }

    fn save_template(&mut self) {
        let Some(d) = self.doc() else { return };
        // Only the flat box is worth starting from again.
        let mut p = d.project.clone();
        p.drawings.retain(|x| matches!(x.kind, DrawingKind::OneUp(_)));
        let name = files::safe_name(d.title().trim_end_matches(" *"));
        let path = files::designs_folder().join(format!("{name}.{}", files::EXT));
        match p.to_file().and_then(|x| files::write(&path, &x)) {
            Ok(()) => self.tell(format!("{name} is in My designs now")),
            Err(e) => self.fail(e),
        }
    }

    /// Printing goes through a PDF, which every system can print at the right size.
    fn print(&mut self) {
        let r = self.with_doc(|_, d| dialogs::print_pdf(d));
        match r {
            Some(Ok(data)) => {
                let path = std::env::temp_dir().join("Box to print.pdf");
                match files::write(&path, &data).and_then(|()| crate::jobs::open_with_system(&path)) {
                    Ok(()) => self.tell("The page is open in your PDF viewer. Print it from there at 100%."),
                    Err(e) => self.fail(e),
                }
            }
            Some(Err(e)) => self.fail(e),
            None => {}
        }
    }

    // ---- Keyboard -------------------------------------------------------------------------

    /// Files from the Finder, and the menu bar at the top of the screen.
    #[cfg(target_os = "macos")]
    fn mac(&mut self, ctx: &egui::Context) {
        for p in crate::mac::arrived(ctx) {
            self.open_path(&p);
        }
        let mut bar = self.bar.take();
        crate::mac_menu::refresh(&mut bar, self, ctx);
        self.system_menus = bar.is_some();
        self.bar = bar;
        for picked in crate::mac_menu::picked() {
            match picked {
                crate::mac_menu::Picked::Cmd(c) if self.can(c) && !self.dialog_open() => {
                    self.last_menu = Some((c, Instant::now()));
                    self.queue.push(c);
                }
                crate::mac_menu::Picked::Cmd(_) => {}
                crate::mac_menu::Picked::Recent(i) => {
                    if let Some(p) = self.prefs.recent.get(i).cloned() {
                        self.open_path(&p);
                    }
                }
                crate::mac_menu::Picked::Window(i) => {
                    self.go_to_doc(i);
                    // The system took the tick off. A new bar has it at the right place.
                    self.bar = None;
                }
            }
        }
    }
    /// The system may send the keys of a menu entry to the window too. They count once.
    fn from_menu(&self, _c: Cmd) -> bool {
        #[cfg(target_os = "macos")]
        return self.last_menu.is_some_and(|(m, at)| m == _c && at.elapsed().as_secs_f32() < 0.3);
        #[cfg(not(target_os = "macos"))]
        false
    }
    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.dialog_open() {
            self.chord.clear();
            return;
        }
        let typing = ctx.egui_wants_keyboard_input();
        let (mods, pressed, clip) = ctx.input(|i| {
            let keys: Vec<Key> = i
                .events
                .iter()
                .filter_map(|e| if let egui::Event::Key { key, pressed: true, repeat: false, .. } = e { Some(*key) } else { None })
                .filter(|k| !is_modifier(*k))
                .collect();
            // Copy, cut and paste reach us as events of their own.
            let clip = i.events.iter().find_map(|e| match e {
                egui::Event::Copy => Some(Cmd::Copy),
                egui::Event::Cut => Some(Cmd::CutSel),
                egui::Event::Paste(_) => Some(Cmd::Paste),
                _ => None,
            });
            (i.modifiers, keys, clip)
        });
        // The keys after the first one may come with Ctrl held down or after letting it go.
        let waiting = !self.chord.is_empty();
        if waiting && (self.chord_at.elapsed().as_secs_f32() > 3.0 || ctx.input(|i| i.pointer.any_pressed() || i.key_pressed(Key::Escape))) {
            self.chord.clear();
        }
        let waiting = !self.chord.is_empty();
        if waiting {
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
        }
        if let (Some(c), false) = (clip, typing) {
            if self.chord.is_empty() {
                self.queue.push(c);
                return;
            }
        }
        for k in pressed {
            let name = key_name(k);
            if typing && !waiting && !mods.command && !name.starts_with('F') {
                continue;
            }
            let mut now = self.chord.clone();
            now.push(name);
            let want = Keys { ctrl: mods.command || waiting, shift: mods.shift, alt: mods.alt, list: now.clone() };
            let mut begins = false;
            let mut hit = None;
            for c in Cmd::ALL {
                let Some(k) = Keys::parse(self.prefs.keys(*c)) else { continue };
                // Shift is only needed for the first key of a sequence.
                let same = k.ctrl == want.ctrl && k.alt == want.alt && (k.shift == want.shift || now.len() > 1);
                if same && k.list == want.list {
                    hit = Some(*c);
                } else if same && k.list.len() > now.len() && k.list.starts_with(&now) {
                    begins = true;
                }
            }
            if let Some(c) = hit {
                // Text boxes keep their own select all and undo.
                if !(typing && matches!(c, Cmd::SelectAll | Cmd::Undo | Cmd::Redo | Cmd::Delete)) && !self.from_menu(c) {
                    self.queue.push(c);
                }
                self.chord.clear();
            } else if begins {
                self.chord = now;
                self.chord_at = Instant::now();
            } else {
                self.chord.clear();
            }
        }
        if !self.chord.is_empty() {
            ctx.request_repaint();
        }
    }
    /// Keys pressed so far, shown in the status bar.
    pub fn chord_text(&self) -> Option<String> {
        (!self.chord.is_empty()).then(|| Keys::show(&format!("Ctrl+{}", self.chord.join(" "))))
    }
}

/// Whether something scrolled with two fingers, or with a wheel. None for other events.
fn by_trackpad(e: &egui::Event) -> Option<bool> {
    use egui::MouseWheelSource::{Momentum, Trackpad, Unknown, Wheel};
    let egui::Event::MouseWheel { unit, source, .. } = e else { return None };
    Some(match source {
        Trackpad | Momentum => true,
        Wheel => false,
        // A trackpad moves by points and a wheel by lines.
        Unknown => *unit == egui::MouseWheelUnit::Point,
    })
}

/// Ctrl, Shift and the like are never a shortcut by themselves.
fn is_modifier(k: Key) -> bool {
    let n = k.name();
    ["Control", "Shift", "Alt", "Super", "Meta", "Command", "Option", "CapsLock"].iter().any(|m| n.starts_with(m))
}

pub fn key_name(k: Key) -> String {
    match k {
        Key::Delete | Key::Backspace => "Delete".into(),
        Key::Equals | Key::Plus => "=".into(),
        Key::Minus => "-".into(),
        Key::Comma => ",".into(),
        k => k.name().to_string(),
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // In a test, a fault has to stop the test.
        if cfg!(test) {
            self.window(ui);
        } else {
            self.guarded(&ctx, |app| app.window(ui));
        }
    }
}

impl App {
    /// Everything in the window, and what the person did since the last picture of it.
    fn window(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let typing = ctx.memory(|m| m.focused().is_some());
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("typing"), typing));
        let rolled = ctx.input(|i| i.raw.events.iter().rev().find_map(by_trackpad));
        self.trackpad = rolled.unwrap_or(self.trackpad);
        self.shortcuts(&ctx);
        self.autosave();
        crate::jobs::poll(self, &ctx);
        #[cfg(target_os = "macos")]
        self.mac(&ctx);
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            self.open_path(f.path());
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.docs.is_empty() {
            if self.docs.iter().flatten().any(|d| d.dirty) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.quit();
            } else {
                self.safety.clear();
            }
        }
        if !self.intro(ui, &ctx) {
            return;
        }
        shell::show(self, ui);
        dialogs::show(self, &ctx);
        shell::toast(self, &ctx);
        for c in std::mem::take(&mut self.queue) {
            self.run(&ctx, c);
        }
        let title = self.doc().map_or(brand::NAME.to_string(), |d| format!("{} - {}", d.title(), brand::NAME));
        // Every command draws a new frame, so the title is only sent when it changes.
        if self.title != title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        if self.prefs != self.saved_prefs {
            if let Err(e) = self.prefs.save() {
                self.fail(e);
            }
            self.saved_prefs = self.prefs.clone();
        }
    }
}

/// The box or layout that a die, stripping tool or counterplate is made for. Standing on one of
/// these tools means its own box or layout.
fn tool_source(d: &Doc) -> Option<tayya_model::DrawingId> {
    match d.kind()? {
        DrawingKind::OneUp(_) | DrawingKind::Layout(_) => Some(d.active),
        DrawingKind::Dieboard(x) => Some(x.source),
        DrawingKind::Stripping(x) => Some(x.source),
        DrawingKind::Varnish(x) => Some(x.source),
        DrawingKind::Counterplate(x) => Some(x.source),
        _ => None,
    }
}
