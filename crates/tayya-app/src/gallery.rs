//! Browsing the design library: groups, search, and pictures. The start page and the
//! new project window show the same one.

use crate::app::App;
use crate::lang::tr;
use crate::theme::{self, pal};
use crate::thumbs::{Opened, Source};
use crate::widgets::note;
use crate::{files, paint2d};
use eframe::egui::{self, pos2, vec2, FontId, Margin, Rect, Sense, TextEdit, Ui, Vec2};
use tayya_library::{designs, popular, Design, Wish, USES};
use tayya_model::expr::show as num;
use tayya_model::{Material, ParamTable, Project};

/// Group that holds the person's own designs.
pub const MINE: &str = "My designs";
/// Group with one box of every common kind. The library opens on it.
pub const POPULAR: &str = "Popular";

#[derive(Clone)]
pub struct Browser {
    /// Folder path that is open. Empty shows everything.
    pub folder: String,
    pub search: String,
    pub choice: Option<Source>,
    /// What was made of the search text, until the text changes.
    wish: Option<(String, std::sync::Arc<Wish>)>,
    /// The box that others are compared with, in the folder `SIMILAR`.
    like: Option<Like>,
}

/// A box, its sizes and its board.
#[derive(Clone)]
struct Like {
    design: &'static Design,
    params: ParamTable,
    board: Material,
}

/// Folder of the designs that are like the open box.
const SIMILAR: &str = "Similar boxes";

impl Default for Browser {
    fn default() -> Browser {
        Browser { folder: POPULAR.into(), search: String::new(), choice: None, wish: None, like: None }
    }
}

/// A line of the folder tree.
#[derive(Clone)]
struct Folder {
    path: String,
    name: String,
    depth: usize,
    count: usize,
}

fn inside(path: &str, folder: &str) -> bool {
    folder.is_empty() || path == folder || path.strip_prefix(folder).is_some_and(|r| r.starts_with('/'))
}

/// All folders in the order of the library, each parent before its children.
fn folders() -> Vec<Folder> {
    let mut out: Vec<Folder> = vec![Folder { path: String::new(), name: "All designs".into(), depth: 0, count: designs().len() }];
    for d in designs() {
        let parts: Vec<&str> = d.folder.split('/').collect();
        for depth in 0..parts.len() {
            let path = parts[..=depth].join("/");
            match out.iter_mut().find(|f| f.path == path) {
                Some(f) => f.count += 1,
                None => {
                    // After everything that is already in the same parent.
                    let parent = parts[..depth].join("/");
                    let at = if depth == 0 { out.len() } else { out.iter().rposition(|f| inside(&f.path, &parent)).map_or(out.len(), |i| i + 1) };
                    out.insert(at, Folder { path, name: parts[depth].into(), depth, count: 1 });
                }
            }
        }
    }
    out
}

fn describe(s: &Source) -> String {
    match s {
        Source::Library(d) => d.title.clone(),
        Source::File(_) => "My design".into(),
    }
}

impl Browser {
    /// Opens on this folder.
    pub fn at(folder: &str) -> Browser {
        Browser { folder: folder.into(), ..Default::default() }
    }

    /// Shows what is like this box. It is known by the code that its drawing started with.
    pub fn like(&mut self, code: &str, params: ParamTable, board: Material) {
        let Some(design) = designs().iter().find(|d| d.code == code) else { return };
        self.like = Some(Like { design, params, board });
        self.folder = SIMILAR.into();
        self.search.clear();
    }

    /// What the designs are like, while they are the similar ones of a box.
    pub fn like_what(&self) -> Option<&'static str> {
        self.like.as_ref().filter(|_| self.folder == SIMILAR).map(|l| l.design.everyday())
    }

    /// What the search asks for, when it describes a product or a size.
    fn wish(&mut self) -> Option<std::sync::Arc<Wish>> {
        if self.wish.as_ref().is_none_or(|w| w.0 != self.search) {
            self.wish = Some((self.search.clone(), std::sync::Arc::new(Wish::read(&self.search))));
        }
        self.wish.as_ref().map(|w| w.1.clone()).filter(|w| w.is_clear())
    }

    /// Opens a design in the size that the search asks for. The flag is false when it can't be made in that size.
    pub fn open(&mut self, s: &Source, board: Option<&Material>) -> Result<(Project, u32, bool), String> {
        let wish = self.wish().filter(|w| w.size.is_some());
        let mut fits = true;
        if let (Source::Library(d), Some(l), None) = (s, self.like.as_ref().filter(|_| self.folder == SIMILAR), &wish) {
            let board = if d.board == l.design.board { l.board.clone() } else { crate::thumbs::default_material(d.board) };
            if let Some((p, id)) = tayya_library::open_like(d, board, &l.params) {
                return Ok((p, id, true));
            }
            fits = false;
        }
        if let (Source::Library(d), Some(w)) = (s, wish) {
            let board = board.cloned().unwrap_or_else(|| crate::thumbs::default_material(d.board));
            if let Some((p, id)) = tayya_library::open_for(&w, d, board) {
                return Ok((p, id, true));
            }
            fits = false;
        }
        s.open(board).map(|(p, id)| (p, id, fits))
    }

    /// Says what was understood from a description, so that a wrong size is seen before a box is opened.
    pub fn understood(&mut self, ui: &mut Ui) {
        let Some(w) = self.wish() else { return };
        let arabic = crate::lang::is_arabic();
        let names: Vec<&str> = w.found.iter().map(|e| if arabic { e.arabic } else { e.english }).collect();
        let names = names.join(if arabic { "، " } else { ", " });
        let size = w.size.map(|s| format!("{} x {} x {} mm", num(s.0, 0), num(s.1, 0), num(s.2, 0)));
        let about = match (size, w.count, w.written) {
            (Some(s), 1, true) => tr(format!("Size {s}")),
            (Some(s), 1, false) => tr(format!("Usual size {s}")),
            (Some(s), n, true) => tr(format!("{n} in a box, each {s}")),
            (Some(s), n, false) => tr(format!("{n} in a box, usual size {s} each")),
            _ => String::new(),
        };
        let c = pal(ui);
        ui.horizontal(|ui| {
            for (text, color) in [(names, c.ink), (about, c.muted)].into_iter().filter(|t| !t.0.is_empty()) {
                let g = crate::rtl::line(ui.painter(), &text, FontId::proportional(theme::LARGE), color);
                let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
                ui.painter().galley(r.min, g, color);
                ui.add_space(6.0);
            }
        });
    }

    pub fn list(&mut self) -> Vec<Source> {
        let wish = self.wish();
        let words: Vec<String> = self.search.to_lowercase().split_whitespace().map(String::from).collect();
        let fits = |t: String| words.iter().all(|w| t.contains(w));
        // A search in the popular ones looks everywhere.
        if self.folder == POPULAR && words.is_empty() {
            return popular().into_iter().map(Source::Library).collect();
        }
        if let Some(l) = self.like.as_ref().filter(|_| self.folder == SIMILAR && words.is_empty()) {
            return tayya_library::similar(l.design).into_iter().map(Source::Library).collect();
        }
        let text = |d: &Design| {
            let uses = USES.iter().filter(|u| u.is_for(d)).map(|u| format!("{} {} {} {}", u.name, u.words, tr(u.name), tr(u.words)));
            let names = [&d.code, &d.title, &d.note, &d.folder, d.everyday()].map(|t: &str| format!("{t} {}", tr(t)));
            names.into_iter().chain(uses).collect::<Vec<_>>().join(" ").to_lowercase()
        };
        // A code or a name that is written out goes before what its words could mean.
        let exact = !words.is_empty() && designs().iter().any(|d| d.code.to_lowercase() == self.search.trim().to_lowercase());
        if let Some(w) = wish.filter(|_| !exact && self.folder != MINE) {
            let group = USES.iter().find(|u| u.name == self.folder);
            let here = |d: &Design| group.map_or(self.folder == POPULAR || self.folder == SIMILAR || inside(&d.folder, &self.folder), |u| u.is_for(d));
            let mut found: Vec<_> = w.designs().into_iter().filter(|d| here(d)).collect();
            // Words that aren't products can still be in the names.
            found.sort_by_cached_key(|d| !w.rest.iter().all(|r| text(d).contains(r)));
            let own = files::my_designs().into_iter().map(Source::File).filter(|s| fits(s.name().to_lowercase()));
            return own.chain(found.into_iter().map(Source::Library)).collect();
        }
        if let Some(u) = USES.iter().find(|u| u.name == self.folder) {
            return u.designs().into_iter().filter(|d| fits(text(d))).map(Source::Library).collect();
        }
        let folder = if self.folder == POPULAR || self.folder == SIMILAR { "" } else { &self.folder };
        let mut out: Vec<Source> = if folder.is_empty() || folder == MINE {
            files::my_designs().into_iter().map(Source::File).filter(|s| fits(s.name().to_lowercase())).collect()
        } else {
            vec![]
        };
        let mut found: Vec<&Design> = designs().iter().filter(|d| inside(&d.folder, folder) && (words.is_empty() || fits(text(d)))).collect();
        if !words.is_empty() {
            // A box that is called that comes before the ones that can be used for it.
            // After those, the best known one of its group.
            let used: Vec<_> = USES.iter().filter(|u| fits(format!("{} {} {}", u.name, u.words, tr(u.words)).to_lowercase())).map(|u| u.designs()).collect();
            let place = |d: &Design| used.iter().filter_map(|u| u.iter().position(|x| x.code == d.code)).min();
            let named = |d: &Design| [&d.code, &d.title, d.everyday()].iter().any(|t: &&str| fits(format!("{t} {}", tr(*t)).to_lowercase()));
            found.sort_by_cached_key(|d| (!named(d), place(d).unwrap_or(usize::MAX)));
        }
        out.extend(found.into_iter().map(Source::Library));
        out
    }

    /// Folder tree with the number of designs in each folder.
    pub fn tree(&mut self, ui: &mut Ui) {
        let c = pal(ui);
        let mine = files::my_designs().len();
        let group = |name: &str, count| Folder { path: name.into(), name: name.into(), depth: 0, count };
        let list: Vec<Folder> = [group(POPULAR, popular().len())].into_iter().chain(folders()).chain([group(MINE, mine)]).collect();
        for (i, f) in list.iter().enumerate() {
            // Only the open folder and the ones on the way to it show what is inside them.
            let parent = f.path.rsplit_once('/').map(|p| p.0);
            if parent.is_some_and(|p| !inside(&self.folder, p)) {
                continue;
            }
            let has_more = list.get(i + 1).is_some_and(|n| n.depth > f.depth);
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 25.0), Sense::click());
            let on = self.folder == f.path;
            if on || resp.hovered() {
                ui.painter().rect_filled(r, 4.0, if on { c.accent_soft } else { c.hover });
            }
            let n = ui.painter().layout_no_wrap(f.count.to_string(), FontId::proportional(theme::NOTE), c.muted);
            let x = r.left() + 20.0 + f.depth as f32 * 13.0;
            if has_more {
                let open = inside(&self.folder, &f.path);
                let at = Rect::from_center_size(pos2(x - 9.0, r.center().y), Vec2::splat(12.0));
                crate::icons::draw_in(ui.painter(), at, if open { "down" } else { "right" }, c.muted);
            }
            let font = if f.depth == 0 { theme::strong(theme::TEXT) } else { FontId::proportional(theme::TEXT) };
            let mut job = egui::text::LayoutJob::simple_singleline(tr(f.name.clone()), font, c.ink);
            job.wrap = egui::text::TextWrapping::truncate_at_width(r.right() - x - n.size().x - 16.0);
            let g = ui.painter().layout_job(job);
            ui.painter().galley(pos2(x, r.center().y - g.size().y / 2.0), g, c.ink);
            ui.painter().galley(pos2(r.right() - 8.0 - n.size().x, r.center().y - n.size().y / 2.0), n, c.muted);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &f.name));
            if resp.on_hover_text(tr(&f.name)).clicked() {
                self.folder = f.path.clone();
            }
        }
    }

    pub fn search_box(&mut self, ui: &mut Ui, width: f32, hint: &str) {
        let mut order = crate::rtl::layouter(FontId::proportional(theme::TEXT), pal(ui).ink);
        let (id, text) = (ui.scope_id().with("find design"), self.search.clone());
        let edit = TextEdit::singleline(&mut self.search).layouter(&mut order).hint_text(tr(hint));
        let edit = edit.desired_width(width).margin(Margin { left: 32, right: 10, top: 8, bottom: 7 });
        let r = theme::field(ui, |ui| crate::rtl::edit(ui, id, &text, edit));
        let at = Rect::from_center_size(r.rect.left_center() + vec2(18.0, 0.0), Vec2::splat(16.0));
        crate::icons::draw_in(ui.painter(), at, "search", pal(ui).muted);
    }

    /// The kinds of boxes by what they are for, one below the other.
    pub fn uses(&mut self, ui: &mut Ui) {
        let c = pal(ui);
        ui.spacing_mut().item_spacing.y = 1.0;
        let all = [(POPULAR, POPULAR)].into_iter().chain(tayya_library::USES.iter().map(|u| (u.name, u.name)));
        for (name, path) in all.chain([("All designs", ""), (MINE, MINE)]) {
            let on = self.folder == path;
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
            if on || resp.hovered() {
                ui.painter().rect_filled(r, 5.0, if on { c.accent_soft } else { c.hover });
            }
            let g = crate::rtl::line(ui.painter(), &tr(name), FontId::proportional(theme::LARGE), if on { c.accent } else { c.ink });
            ui.painter().galley(pos2(r.left() + 10.0, r.center().y - g.size().y / 2.0), g, c.ink);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
            if resp.clicked() {
                self.folder = path.into();
                self.search.clear();
            }
        }
    }

    /// Pictures of the designs. Gives the one that was clicked, and whether it was a double click.
    pub fn tiles(&mut self, app: &mut App, ui: &mut Ui, wide: f32) -> Option<(Source, bool)> {
        let list = self.list();
        let mut out = None;
        if list.is_empty() {
            let t = if self.folder == MINE && self.search.is_empty() {
                "Use Save to my designs in the File menu to keep a box here."
            } else {
                "Nothing matches. Try the name of the product, its size, or the kind of box."
            };
            ui.add_space(30.0);
            ui.vertical_centered(|ui| note(ui, t));
            return None;
        }
        let cols = (ui.available_width() / wide).floor().max(2.0) as usize;
        let size = vec2((ui.available_width() / cols as f32).floor(), wide + 34.0);
        let rows = list.len().div_ceil(cols);
        // Only the rows in view are drawn, so a big library stays quick.
        let top = ui.cursor().top();
        let first = ((ui.clip_rect().top() - top) / size.y).floor().max(0.0) as usize;
        let last = (((ui.clip_rect().bottom() - top) / size.y).ceil().max(0.0) as usize).min(rows);
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.add_space(first.min(rows) as f32 * size.y);
        for row in list.chunks(cols).take(last).skip(first) {
            ui.horizontal(|ui| {
                for s in row {
                    let on = self.choice.as_ref() == Some(s);
                    // People who don't know the codes read the name first.
                    let r = match s {
                        Source::Library(d) if app.prefs.simple => tile_with(app, ui, s, (d.everyday(), 2), (&d.code, 1), size, on),
                        _ => tile(app, ui, s, &s.name(), &describe(s), size, on),
                    };
                    if r.clicked() || r.double_clicked() {
                        out = Some((s.clone(), r.double_clicked()));
                    }
                }
            });
        }
        ui.add_space(rows.saturating_sub(last) as f32 * size.y);
        out
    }

    /// The chosen design up close: its flat drawing, the box, and its sizes.
    pub fn preview(&self, app: &mut App, ui: &mut Ui) {
        let Some(s) = &self.choice else {
            ui.add_space(ui.available_height() * 0.4);
            ui.vertical_centered(|ui| note(ui, "Pick a design to see its drawing and sizes."));
            return;
        };
        let (opened, tex) = app.thumbs.get(s);
        ui.label(egui::RichText::new(tr(s.name())).font(theme::strong(theme::HEAD)));
        ui.label(tr(describe(s)));
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(vec2(w, 215.0), Sense::hover());
        if let Some(o) = &opened {
            paint2d::thumbnail(ui.painter(), r, &o.project, &o.flat, ui.visuals().dark_mode);
        }
        ui.horizontal(|ui| {
            let side = 118.0;
            let (r, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
            if let Some(t) = tex {
                ui.painter().image(t.id(), r, WHOLE, egui::Color32::WHITE);
            }
            ui.vertical(|ui| {
                ui.add_space(8.0);
                if let Some(o) = &opened {
                    egui::Grid::new("sizes").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                        for (name, value) in sizes(o) {
                            note(ui, &name);
                            ui.label(tr(value));
                            ui.end_row();
                        }
                    });
                }
            });
        });
        if let Source::Library(d) = s {
            if !d.note.is_empty() {
                note(ui, &d.note);
            }
        }
    }
}

const WHOLE: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

fn sizes(o: &Opened) -> Vec<(String, String)> {
    let main = o.project.params.rows.iter().filter(|p| p.group == "Main" && !p.hidden);
    let mut v: Vec<(String, String)> = main
        .take(4)
        .map(|p| {
            let name = p.note.split(',').next().unwrap_or_default();
            (if name.is_empty() || name.len() > 20 { p.name.clone() } else { name.to_string() }, p.expr.clone())
        })
        .collect();
    v.push(("Flat size".into(), format!("{} x {}", num(o.size.0, 0), num(o.size.1, 0))));
    v
}

/// A picture with a name and up to two lines under it.
pub fn tile(app: &mut App, ui: &mut Ui, s: &Source, name: &str, under: &str, size: Vec2, on: bool) -> egui::Response {
    tile_with(app, ui, s, (name, 1), (under, 2), size, on)
}

/// Both texts come with the lines that they may take.
fn tile_with(app: &mut App, ui: &mut Ui, s: &Source, (name, rows): (&str, usize), (under, under_rows): (&str, usize), size: Vec2, on: bool) -> egui::Response {
    let c = pal(ui);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    if !ui.is_rect_visible(r) {
        return resp;
    }
    let inner = r.shrink(3.0);
    if on || resp.hovered() {
        ui.painter().rect_filled(inner, 6.0, if on { c.accent_soft } else { c.hover });
    }
    let (_, tex) = app.thumbs.get(s);
    let side = (inner.height() - 58.0).min(inner.width() - 10.0);
    let pic = Rect::from_center_size(pos2(inner.center().x, inner.top() + 5.0 + side / 2.0), Vec2::splat(side));
    if let Some(t) = tex {
        ui.painter().image(t.id(), pic, WHOLE, egui::Color32::WHITE);
    }
    let line = |text: &str, font: FontId, color, rows, y: f32| {
        let mut job = egui::text::LayoutJob::simple(tr(text), font, color, inner.width() - 10.0);
        job.halign = egui::Align::Center;
        job.wrap.max_rows = rows;
        let g = crate::rtl::fix(ui.painter().layout_job(job));
        let bottom = y + g.size().y;
        ui.painter().galley(pos2(inner.center().x, y), g, color);
        bottom
    };
    let y = line(name, theme::strong(theme::TEXT), c.ink, rows, inner.bottom() - 49.0);
    line(under, FontId::proportional(theme::NOTE), c.muted, under_rows, y + 1.0);
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_description_opens_the_box_in_its_size() {
        let mut b = Browser { search: "علبة عطر 6x4x13 سم".into(), ..Default::default() };
        let first = b.list().remove(0);
        let (p, _, fits) = b.open(&first, None).unwrap();
        let value = |n: &str| p.params.rows.iter().find(|r| r.name == n).unwrap().expr.clone();
        assert!(fits);
        assert_eq!([value("A"), value("B"), value("H")], ["60", "40", "130"]);
        // A word of the trade still finds its designs, and a code only that design.
        b.search = "crash-lock".into();
        assert!(b.list().len() > 50);
        b.search = "fefco 0427".into();
        assert_eq!(b.list()[0].name(), "FEFCO 0427");
        b.search = "zzzz".into();
        assert!(b.list().is_empty());
    }

    #[test]
    fn every_design_is_in_the_tree_and_can_be_found() {
        let f = folders();
        assert_eq!(f.iter().filter(|f| f.depth == 0).skip(1).map(|f| f.count).sum::<usize>(), designs().len());
        for d in designs() {
            assert!(f.iter().any(|f| f.path == d.folder), "{}", d.folder);
            let mut b = Browser { search: d.code.to_lowercase(), ..Default::default() };
            assert!(b.list().iter().any(|s| s.name() == d.code));
        }
        // Parents come right before what is in them.
        for w in f.windows(2) {
            assert!(w[1].depth <= w[0].depth + 1);
        }
    }
}
