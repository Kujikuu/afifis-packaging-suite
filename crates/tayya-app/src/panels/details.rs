//! Settings and results of layouts, dies, counterplates, tool paths and print drawings.

use crate::app::App;
use crate::doc::Doc;
use crate::lang::tr;
use crate::page;
use crate::theme::{self, pal, Palette};
use crate::widgets::{cell_text, cells, edit_box, note, number, primary, section, table_head, table_row, Edit};
use eframe::egui::{self, Frame, Grid, Id, Margin, RichText, Ui};
use tayya_model::{expr::show as num, AutoNicks, Dieboard, DrawingKind, Method, NcFormat, Pattern, Rotary, Sheet};

/// The most important figures, above the drawing.
pub fn bar(d: &mut Doc, ui: &mut Ui) {
    let c = pal(ui);
    let id = d.active;
    let x = d.derive(id);
    let mut facts: Vec<(&str, String)> = vec![];
    match d.kind() {
        Some(DrawingKind::Layout(l)) => {
            if let Some(s) = &x.stats {
                facts = vec![
                    ("Sheet", format!("{} x {} mm", num(l.sheet.w, 1), num(l.sheet.h, 1))),
                    ("Boxes on a sheet", s.ups.to_string()),
                    ("Waste", format!("{}%", num(s.waste * 100.0, 1))),
                    ("Sheets for the job", s.sheets.to_string()),
                ];
            }
        }
        Some(DrawingKind::Dieboard(_)) => {
            if let Some(w) = &x.die {
                let len: f64 = w.rules.iter().map(|r| r.len).sum();
                facts = vec![("Rule", format!("{} m", num(len / 1000.0, 2))), ("Bridges", w.bridges.len().to_string()), ("Nicks", w.nicks.len().to_string())];
            }
        }
        Some(DrawingKind::Stripping(_)) => {
            if let Some(w) = &x.strip {
                facts = vec![("Waste pieces", w.waste_pieces.to_string())];
            }
        }
        Some(DrawingKind::Varnish(_)) => {
            if let Some(w) = &x.varnish {
                facts = vec![("Varnished", format!("{} cm²", num(w.area / 100.0, 0))), ("Free for glue", format!("{} cm²", num(w.free / 100.0, 0)))];
            }
        }
        Some(DrawingKind::Counterplate(_)) => {
            if let Some(w) = &x.plate {
                facts = vec![("Channels", w.channels.to_string()), ("Channel width", format!("{} mm", num(w.channel_width, 2)))];
            }
        }
        Some(DrawingKind::Cam(_)) => {
            if let Some(p) = &x.plan {
                facts = vec![
                    ("Cutting", format!("{} m", num(p.cut_len / 1000.0, 2))),
                    ("Moving", format!("{} m", num(p.travel / 1000.0, 2))),
                    ("Time", time(p.seconds)),
                ];
            }
        }
        Some(DrawingKind::Print(p)) => {
            let (w, h) = page::paper_size(p);
            facts = vec![("Paper", format!("{}, {} x {} mm", p.paper, num(w, 1), num(h, 1)))];
        }
        _ => {}
    }
    for (n, v) in facts {
        ui.label(RichText::new(tr(n)).color(c.muted));
        ui.label(RichText::new(tr(v)).font(theme::strong(theme::TEXT)));
        ui.add_space(12.0);
    }
}

pub fn time(s: f64) -> String {
    if s < 60.0 {
        format!("{} s", num(s, 0))
    } else {
        format!("{} min {} s", (s / 60.0).floor(), num(s % 60.0, 0))
    }
}

pub fn show(app: &mut App, d: &mut Doc, ui: &mut Ui) {
    let c = pal(ui);
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        Frame::new().inner_margin(Margin::symmetric(12, 6)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            match d.kind().cloned() {
                Some(DrawingKind::Layout(_)) => layout(app, d, ui),
                Some(DrawingKind::Dieboard(_)) => die(d, ui),
                Some(DrawingKind::Stripping(_)) => strip(d, ui),
                Some(DrawingKind::Varnish(_)) => varnish(d, ui),
                Some(DrawingKind::Counterplate(_)) => plate(d, ui),
                Some(DrawingKind::Cam(_)) => cam(app, d, ui),
                Some(DrawingKind::Print(_)) => print(d, ui),
                _ => {}
            }
            let x = d.derive(d.active);
            if !x.problems.is_empty() {
                section(ui, "To check");
                for p in x.problems.iter().take(12) {
                    ui.label(RichText::new(tr(p)).color(c.bad));
                }
            }
        });
    });
}

/// Changes the open drawing's own settings.
fn edit(d: &mut Doc, what: &str, f: impl FnOnce(&mut DrawingKind)) {
    let id = d.active;
    d.change_running(what, &format!("{what} {id}"), |p| {
        if let Some(x) = p.drawing_mut(id) {
            f(&mut x.kind);
        }
    });
}

macro_rules! edit_as {
    ($d:expr, $what:expr, $kind:ident, |$x:ident| $body:expr) => {
        edit($d, $what, |k| {
            if let DrawingKind::$kind($x) = k {
                $body;
            }
        })
    };
}

fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    note(ui, label);
    let r = ui.horizontal(add).inner;
    ui.end_row();
    r
}
fn grid(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    Grid::new(id).num_columns(2).min_col_width(104.0).spacing([10.0, 6.0]).show(ui, add);
}
fn value(ui: &mut Ui, v: f64, unit: &str) -> Option<f64> {
    let mut x = v;
    let changed = number(ui, ui.next_auto_id(), &mut x, 62.0);
    if !unit.is_empty() {
        note(ui, unit);
    }
    changed.then_some(x)
}

/// Sheet size, chosen from the list or typed.
pub fn sheet_picker(ui: &mut Ui, sheets: &[Sheet], now: &Sheet) -> Option<Sheet> {
    let mut out = None;
    grid(ui, "sheet", |ui| {
        row(ui, "Sheet", |ui| {
            crate::widgets::combo("sheet").width(160.0).height(360.0).selected_text(tr(&now.name)).show_ui(ui, |ui| {
                for s in sheets {
                    if ui.selectable_label(s.name == now.name, tr(&s.name)).clicked() {
                        out = Some(s.clone());
                    }
                }
            });
        });
        if let Some(r) = now.roll {
            let mut new = r;
            for (name, v) in [("Roll width", &mut new.width), ("Shortest cut", &mut new.shortest), ("Longest cut", &mut new.longest)] {
                row(ui, name, |ui| *v = value(ui, *v, "mm").unwrap_or(*v).clamp(20.0, 10_000.0));
            }
            row(ui, "Lanes", |ui| new.lanes = value(ui, f64::from(new.lanes), "").map_or(new.lanes, |v| v.round().clamp(1.0, 12.0) as u32));
            if new != r {
                out = Some(Sheet::from_roll(&now.name, new, now.margins));
            }
        } else {
            row(ui, "Size", |ui| {
                let w = value(ui, now.w, "×");
                let h = value(ui, now.h, "mm");
                if w.is_some() || h.is_some() {
                    let mut s = now.clone();
                    (s.w, s.h) = (w.unwrap_or(s.w).clamp(20.0, 10_000.0), h.unwrap_or(s.h).clamp(20.0, 10_000.0));
                    s.name = format!("{} x {}", num(s.h.min(s.w), 1), num(s.w.max(s.h), 1));
                    out = Some(s);
                }
            });
        }
        let names = ["Gripper margin", "Left margin", "Top margin", "Right margin"];
        for (i, n) in names.iter().enumerate() {
            row(ui, n, |ui| {
                if let Some(v) = value(ui, now.margins[i], "mm") {
                    let mut s = now.clone();
                    s.margins[i] = v.max(0.0);
                    out = Some(s);
                }
            });
        }
    });
    out
}

/// Puts the blanks on the sheet again after a setting changed.
pub fn refill(d: &mut Doc) {
    let id = d.active;
    let Some(DrawingKind::Layout(l)) = d.kind().cloned() else { return };
    let blanks = d.blanks_of(&l);
    if let Some(DrawingKind::Layout(l)) = d.project.drawing_mut(id).map(|x| &mut x.kind) {
        tayya_produce::refill(l, &blanks);
    }
    d.version += 1;
}

fn layout(app: &mut App, d: &mut Doc, ui: &mut Ui) {
    let c = pal(ui);
    let Some(DrawingKind::Layout(l)) = d.kind().cloned() else { return };
    let x = d.derive(d.active);
    if let Some(s) = &x.stats {
        section(ui, "Result");
        let mut list = vec![
            ("Boxes on a sheet", s.ups.to_string()),
            ("Waste", format!("{}%", num(s.waste * 100.0, 1))),
            ("Sheets for the job", s.sheets.to_string()),
            ("Cutting on a sheet", format!("{} m", num(s.cut_len / 1000.0, 2))),
            ("Creasing on a sheet", format!("{} m", num(s.crease_len / 1000.0, 2))),
        ];
        if let Some(m) = s.roll {
            list.push(("Cut every", format!("{} mm", num(l.sheet.w, 0))));
            list.push(("Length of the roll", format!("{} m", num(m, 0))));
        }
        figures(ui, c, &list);
    }
    section(ui, "Job");
    grid(ui, "job", |ui| {
        row(ui, "Boxes to make", |ui| {
            if let Some(v) = value(ui, f64::from(l.run), "") {
                edit_as!(d, "Boxes to make", Layout, |l| l.run = v.clamp(1.0, 1e9) as u32);
            }
        });
    });
    section(ui, "Sheet");
    if let Some(s) = sheet_picker(ui, &app.prefs.all_sheets(), &l.sheet) {
        edit_as!(d, "Sheet", Layout, |l| l.sheet = s);
        refill(d);
    }
    let mut marks = l.marks;
    if crate::widgets::check(ui, &mut marks, "Print marks").changed() {
        edit_as!(d, "Print marks", Layout, |l| l.marks = marks);
    }
    section(ui, "Placing");
    let mut again = false;
    grid(ui, "placing", |ui| {
        row(ui, "Gap across", |ui| {
            if let Some(v) = value(ui, l.gap_x, "mm") {
                edit_as!(d, "Gap", Layout, |l| l.gap_x = v.max(0.0));
                again = true;
            }
        });
        row(ui, "Gap up", |ui| {
            if let Some(v) = value(ui, l.gap_y, "mm") {
                edit_as!(d, "Gap", Layout, |l| l.gap_y = v.max(0.0));
                again = true;
            }
        });
        if let Method::Array { pattern, turned, rows, cols, fit } = l.method {
            let set = |d: &mut Doc, f: &dyn Fn(&mut Method)| edit_as!(d, "Array", Layout, |l| f(&mut l.method));
            row(ui, "Pattern", |ui| {
                for p in Pattern::ALL {
                    if ui.selectable_label(p == pattern, tr(p.label())).clicked() {
                        set(d, &|m| {
                            if let Method::Array { pattern, .. } = m {
                                *pattern = p
                            }
                        });
                        again = true;
                    }
                }
            });
            row(ui, "Direction", |ui| {
                let mut t = turned;
                if crate::widgets::check(ui, &mut t, "Turned by 90°").changed() {
                    set(d, &|m| {
                        if let Method::Array { turned, .. } = m {
                            *turned = t
                        }
                    });
                    again = true;
                }
            });
            row(ui, "Fill", |ui| {
                let mut f = fit;
                if crate::widgets::check(ui, &mut f, "As many as fit").changed() {
                    set(d, &|m| {
                        if let Method::Array { fit, .. } = m {
                            *fit = f
                        }
                    });
                    again = true;
                }
            });
            if !fit {
                row(ui, "Columns, rows", |ui| {
                    let (a, b) = (value(ui, f64::from(cols), "×"), value(ui, f64::from(rows), ""));
                    if a.is_some() || b.is_some() {
                        let (nc, nr) = (a.map_or(cols, |v| v.clamp(1.0, 200.0) as u32), b.map_or(rows, |v| v.clamp(1.0, 200.0) as u32));
                        set(d, &|m| {
                            if let Method::Array { rows, cols, .. } = m {
                                (*cols, *rows) = (nc, nr)
                            }
                        });
                        again = true;
                    }
                });
            }
        }
    });
    if again {
        refill(d);
    }
    match l.method {
        Method::Manual => {
            note(ui, "Placed freely, by hand or by nesting.");
            if ui.button(tr("Arrange again")).clicked() {
                edit_as!(d, "Arrange again", Layout, |l| l.method = Method::Array { pattern: Pattern::Straight, turned: false, rows: 1, cols: 1, fit: true });
                refill(d);
            }
        }
        Method::Nest { .. } => drop(note(ui, "Placed by nesting. Moving a blank by hand keeps the others where they are.")),
        Method::Array { .. } => {}
    }
}

/// Names with their values, the way results are shown everywhere.
pub fn figures(ui: &mut Ui, c: &Palette, list: &[(&str, String)]) {
    grid(ui, list.first().map_or("figures", |l| l.0), |ui| {
        for (n, v) in list {
            note(ui, n);
            ui.label(RichText::new(tr(v)).color(c.ink));
            ui.end_row();
        }
    });
}

fn die(d: &mut Doc, ui: &mut Ui) {
    let c = pal(ui);
    let Some(DrawingKind::Dieboard(b)) = d.kind().cloned() else { return };
    let x = d.derive(d.active);
    if let Some(w) = &x.die {
        section(ui, "Rules to order");
        let width = ui.available_width();
        // On a rotary die the bent steel is another product than the straight one.
        let last = if b.rotary.is_some() { 0.2 } else { 0.0 };
        let widths = [width * (0.4 - last * 0.3), width * (0.18 - last * 0.2), width * (0.18 - last * 0.1), width * (0.24 - last * 0.4), width * last];
        let mut head = vec![("Style", widths[0]), ("Rule", widths[1]), ("Pieces", widths[2]), ("Length", widths[3])];
        if b.rotary.is_some() {
            head.push(("Curved", widths[4]));
        }
        table_head(ui, &head);
        for r in &w.rules {
            table_row(ui, 25.0, false, |ui, rect| {
                let [a, p, e, f, g] = cells(rect, widths);
                cell_text(ui, a, &r.name, c.ink);
                cell_text(ui, p, &format!("{} pt", num(r.pt, 1)), c.muted);
                cell_text(ui, e, &r.count.to_string(), c.muted);
                cell_text(ui, f, &format!("{} m", num(r.len / 1000.0, 2)), c.ink);
                if b.rotary.is_some() {
                    cell_text(ui, g, &format!("{} m", num(r.bent / 1000.0, 2)), c.ink);
                }
            });
        }
        ui.add_space(6.0);
        for n in &w.notes {
            note(ui, n);
        }
        if let Some(t) = w.tight.first() {
            let places = if w.tight.len() == 1 { "1 place".to_string() } else { format!("{} places", w.tight.len()) };
            ui.label(RichText::new(tr(format!("Thin wood between rules: {}, {} mm at the least", tr(places), num(t.gap, 1)))).color(c.warn))
                .on_hover_text(tr("Wood under 3 mm breaks out. Ask the die maker for a metal strip there, or move the lines apart."));
        }
        if w.rubber_area > 0.0 {
            figures(
                ui,
                c,
                &[("Rubber", format!("{} cm²", num(w.rubber_area / 100.0, 0))), ("Bridges", w.bridges.len().to_string()), ("Nicks", w.nicks.len().to_string())],
            );
        }
    }
    section(ui, "Board");
    grid(ui, "board", |ui| {
        row(ui, "Die", |ui| {
            for (label, round) in [("Flat", false), ("Rotary", true)] {
                if ui.selectable_label(b.rotary.is_some() == round, tr(label)).clicked() && b.rotary.is_some() != round {
                    edit_as!(d, label, Dieboard, |b| b.rotary = round.then(Default::default));
                }
            }
        });
        if let Some(r) = b.rotary {
            return rotary(d, ui, &r);
        }
        row(ui, "Size", |ui| {
            let (w, h) = (value(ui, b.board.w, "×"), value(ui, b.board.h, "mm"));
            if w.is_some() || h.is_some() {
                edit_as!(d, "Board size", Dieboard, |b| (b.board.w, b.board.h) = (w.unwrap_or(b.board.w).max(50.0), h.unwrap_or(b.board.h).max(50.0)));
            }
        });
    });
    for (label, on, i) in
        [("Stripping knives", b.stripping_knives, 0), ("Ejection rubber", b.rubber, 1), ("Chase holes", b.chase_holes, 2), ("Centre line", b.center_line, 3)]
    {
        if i == 2 && b.rotary.is_some() {
            continue;
        }
        let mut v = on;
        if crate::widgets::check(ui, &mut v, label).changed() {
            edit_as!(d, label, Dieboard, |b| match i {
                0 => b.stripping_knives = v,
                1 => b.rubber = v,
                2 => b.chase_holes = v,
                _ => b.center_line = v,
            });
        }
    }
    if b.rubber {
        grid(ui, "rubber", |ui| {
            row(ui, "Rubber width", |ui| {
                if let Some(v) = value(ui, b.rubber_width, "mm") {
                    edit_as!(d, "Rubber width", Dieboard, |b| b.rubber_width = v.clamp(1.0, 60.0));
                }
            })
        });
    }
    section(ui, "Bridges");
    grid(ui, "bridges", |ui| {
        row(ui, "Bridge width", |ui| {
            if let Some(v) = value(ui, b.bridge_width, "mm") {
                edit_as!(d, "Bridge width", Dieboard, |b| b.bridge_width = v.clamp(1.0, 30.0));
            }
        });
        for (i, r) in b.bridge_rules.iter().enumerate() {
            let label = if r.up_to > 1e8 { "Longer rules".to_string() } else { format!("Up to {} mm", num(r.up_to, 0)) };
            row(ui, &label, |ui| {
                if let Some(v) = value(ui, f64::from(r.count), "bridges") {
                    edit_as!(d, "Bridges", Dieboard, |b| b.bridge_rules[i].count = v.clamp(0.0, 60.0) as u32);
                }
            });
        }
    });
    if !(b.extra_bridges.is_empty() && b.no_bridges.is_empty()) && ui.button(tr("Undo changes by hand")).clicked() {
        edit_as!(d, "Bridges", Dieboard, |b| {
            b.extra_bridges.clear();
            b.no_bridges.clear();
        });
    }
    nicks(d, ui, &b);
}

fn rotary(d: &mut Doc, ui: &mut Ui, r: &Rotary) {
    let mut set = |f: &dyn Fn(&mut Rotary)| {
        edit_as!(d, "Rotary die", Dieboard, |b| {
            if let Some(r) = &mut b.rotary {
                f(r)
            }
        })
    };
    row(ui, "Cylinder", |ui| {
        let (w, h) = (value(ui, r.cylinder, "×"), value(ui, r.across, "mm"));
        if w.is_some() || h.is_some() {
            set(&|r| (r.cylinder, r.across) = (w.unwrap_or(r.cylinder).clamp(50.0, 3000.0), h.unwrap_or(r.across).clamp(100.0, 8000.0)));
        }
    });
    row(ui, "Wood", |ui| {
        if let Some(v) = value(ui, r.wood, "mm thick") {
            set(&|r| r.wood = v.clamp(1.0, 60.0));
        }
    });
    row(ui, "One turn", |ui| {
        if let Some(v) = value(ui, r.turn, "mm of board") {
            set(&|r| r.turn = v.clamp(100.0, 12000.0));
        }
    });
    row(ui, "Size on the wood", |ui| {
        ui.label(tr(format!("{} %", num(r.shrink() * 100.0, 2))));
    });
    row(ui, "Sheet runs", |ui| {
        for (label, turned) in [("Up", false), ("Sideways", true)] {
            if ui.selectable_label(r.turned == turned, tr(label)).clicked() {
                set(&|r| r.turned = turned);
            }
        }
    });
    row(ui, "Shells", |ui| {
        for n in [1, 2, 4] {
            if ui.selectable_label(r.shells == n, n.to_string()).clicked() {
                set(&|r| (r.shells, r.joint) = (n, None));
            }
        }
    });
    row(ui, "Joint at", |ui| {
        if let Some(v) = r.joint.and_then(|j| value(ui, j, "mm")) {
            set(&|r| r.joint = Some(v.max(0.0)));
        }
        let mut free = r.joint.is_none();
        if crate::widgets::check(ui, &mut free, "Best place").changed() {
            set(&|r| r.joint = (!free).then_some(0.0));
        }
    });
    row(ui, "Bolts", |ui| {
        let (step, n) = (value(ui, r.bolt_step, "mm apart,"), value(ui, f64::from(r.bolts_around), "around"));
        if step.is_some() || n.is_some() {
            set(&|r| (r.bolt_step, r.bolts_around) = (step.unwrap_or(r.bolt_step).clamp(0.0, 2000.0), n.map_or(r.bolts_around, |n| n.clamp(0.0, 90.0) as u32)));
        }
    });
    row(ui, "Bolt hole", |ui| {
        if let Some(v) = value(ui, r.bolt, "mm") {
            set(&|r| r.bolt = v.clamp(0.0, 60.0));
        }
    });
}

/// How many nicks: a name, one for how much rule, and how wide.
const NICKS: [(&str, Option<AutoNicks>); 4] = [
    ("By hand only", None),
    ("Few", Some(AutoNicks { every: 250.0, width: 0.4 })),
    ("Normal", Some(AutoNicks { every: 120.0, width: 0.5 })),
    ("Many", Some(AutoNicks { every: 70.0, width: 0.7 })),
];

fn nicks(d: &mut Doc, ui: &mut Ui, b: &Dieboard) {
    section(ui, "Nicks");
    grid(ui, "nicks", |ui| {
        row(ui, "On every knife", |ui| {
            let name = NICKS.iter().find(|n| n.1 == b.auto_nicks).map_or("Own", |n| n.0);
            crate::widgets::combo("nicks").width(130.0).selected_text(tr(name)).show_ui(ui, |ui| {
                for (n, how) in NICKS {
                    if ui.selectable_label(how == b.auto_nicks, tr(n)).clicked() {
                        edit_as!(d, "Nicks", Dieboard, |b| (b.auto_nicks, b.no_nicks) = (how, vec![]));
                    }
                }
            });
        });
        let Some(a) = b.auto_nicks else { return };
        row(ui, "One in", |ui| {
            if let Some(v) = value(ui, a.every, "mm") {
                edit_as!(d, "Nicks", Dieboard, |b| b.auto_nicks = Some(AutoNicks { every: v.clamp(20.0, 2000.0), ..a }));
            }
        });
        row(ui, "Width", |ui| {
            if let Some(v) = value(ui, a.width, "mm") {
                edit_as!(d, "Nicks", Dieboard, |b| b.auto_nicks = Some(AutoNicks { width: v.clamp(0.1, 5.0), ..a }));
            }
        });
    });
}

fn strip(d: &mut Doc, ui: &mut Ui) {
    let Some(DrawingKind::Stripping(s)) = d.kind().cloned() else { return };
    section(ui, "Gap around the waste");
    grid(ui, "strip", |ui| {
        row(ui, "Male die", |ui| {
            if let Some(v) = value(ui, s.male_offset, "mm smaller") {
                edit_as!(d, "Male die", Stripping, |s| s.male_offset = v.clamp(0.0, 20.0));
            }
        });
        row(ui, "Female die", |ui| {
            if let Some(v) = value(ui, s.female_offset, "mm bigger") {
                edit_as!(d, "Female die", Stripping, |s| s.female_offset = v.clamp(0.0, 20.0));
            }
        });
    });
}

fn varnish(d: &mut Doc, ui: &mut Ui) {
    let Some(DrawingKind::Varnish(v)) = d.kind().cloned() else { return };
    section(ui, "Varnish");
    grid(ui, "varnish", |ui| {
        row(ui, "Past the edge", |ui| {
            if let Some(x) = value(ui, v.over, "mm") {
                edit_as!(d, "Past the edge", Varnish, |v| v.over = x.clamp(-20.0, 20.0));
            }
        });
        row(ui, "Free around glue", |ui| {
            if let Some(x) = value(ui, v.glue_gap, "mm") {
                edit_as!(d, "Free around glue", Varnish, |v| v.glue_gap = x.clamp(0.0, 30.0));
            }
        });
    });
    let mut fill = v.fill;
    if crate::widgets::check(ui, &mut fill, "Fill the areas").changed() {
        edit_as!(d, "Fill the areas", Varnish, |v| v.fill = fill);
    }
}

fn plate(d: &mut Doc, ui: &mut Ui) {
    let Some(DrawingKind::Counterplate(p)) = d.kind().cloned() else { return };
    let auto = d.derive(d.active).plate.as_ref().map_or(0.0, |p| p.channel_width);
    section(ui, "Plate");
    grid(ui, "plate", |ui| {
        row(ui, "Thickness", |ui| {
            if let Some(v) = value(ui, p.thickness, "mm") {
                edit_as!(d, "Plate thickness", Counterplate, |p| p.thickness = v.clamp(0.1, 10.0));
            }
        });
        row(ui, "Channel width", |ui| {
            let mut own = p.channel_width > 0.0;
            if crate::widgets::check(ui, &mut own, "").on_hover_text(tr("Off works it out from the board and the rule")).changed() {
                edit_as!(d, "Channel width", Counterplate, |p| p.channel_width = if own { auto } else { 0.0 });
            }
            if own {
                if let Some(v) = value(ui, p.channel_width, "mm") {
                    edit_as!(d, "Channel width", Counterplate, |p| p.channel_width = v.clamp(0.3, 20.0));
                }
            } else {
                note(ui, &format!("{} mm, automatic", num(auto, 2)));
            }
        });
        row(ui, "Edge distance", |ui| {
            if let Some(v) = value(ui, p.edge_distance, "mm") {
                edit_as!(d, "Edge distance", Counterplate, |p| p.edge_distance = v.clamp(0.0, 30.0));
            }
        });
        row(ui, "Chamfer", |ui| {
            if let Some(v) = value(ui, p.chamfer, "°") {
                edit_as!(d, "Chamfer", Counterplate, |p| p.chamfer = v.clamp(0.0, 80.0));
            }
        });
    });
}

fn cam(app: &mut App, d: &mut Doc, ui: &mut Ui) {
    let c = pal(ui);
    let Some(DrawingKind::Cam(k)) = d.kind().cloned() else { return };
    let x = d.derive(d.active);
    section(ui, "Tools");
    for (i, t) in k.tools.iter().enumerate() {
        ui.horizontal(|ui| {
            let mut on = t.on;
            if crate::widgets::check(ui, &mut on, &format!("{}  {}", t.number, t.name)).changed() {
                edit_as!(d, "Tool", Cam, |k| k.tools[i].on = on);
            }
            if let Some(p) = x.plan.as_ref().and_then(|p| p.passes.iter().find(|p| p.tool.number == t.number)) {
                note(ui, &format!("{} m", num(p.len / 1000.0, 2)));
            }
        });
        let used = x.plan.as_ref().is_none_or(|p| p.passes.iter().any(|p| p.tool.number == t.number));
        if t.on {
            ui.indent(("tool", i), |ui| {
                // A tool with no lines to follow needs no settings yet.
                if used {
                    grid(ui, &format!("tool {i}"), |ui| {
                        row(ui, "Speed", |ui| {
                            if let Some(v) = value(ui, t.speed, "mm/s") {
                                edit_as!(d, "Tool speed", Cam, |k| k.tools[i].speed = v.clamp(1.0, 5000.0));
                            }
                        });
                        row(ui, "Depth", |ui| {
                            if let Some(v) = value(ui, t.depth, "mm") {
                                edit_as!(d, "Tool depth", Cam, |k| k.tools[i].depth = v.clamp(0.0, 100.0));
                            }
                        });
                    });
                }
                let styles: Vec<String> = t.styles.iter().map(|s| d.project.style(*s).name.clone()).collect();
                let list = ui.menu_button(tr(if styles.is_empty() { "No styles".into() } else { styles.join(", ") }), |ui| {
                    let mut change = None;
                    for s in &d.project.styles {
                        let mut has = t.styles.contains(&s.id);
                        if crate::widgets::check(ui, &mut has, &s.name).changed() {
                            change = Some((s.id, has));
                        }
                    }
                    change
                });
                if let Some(Some((s, has))) = list.inner {
                    edit_as!(d, "Tool styles", Cam, |k| if has { k.tools[i].styles.push(s) } else { k.tools[i].styles.retain(|x| *x != s) });
                }
            });
        }
    }
    section(ui, "File");
    grid(ui, "nc", |ui| {
        row(ui, "Format", |ui| {
            for (f, n) in [(NcFormat::Hpgl, "HPGL"), (NcFormat::GCode, "G-code")] {
                if ui.selectable_label(k.format == f, tr(n)).clicked() {
                    edit_as!(d, "NC format", Cam, |k| k.format = f);
                }
            }
        });
        row(ui, "Passes", |ui| {
            if let Some(v) = value(ui, f64::from(k.repeat), "times over each line") {
                edit_as!(d, "Passes", Cam, |k| k.repeat = v.clamp(1.0, 50.0) as u32);
            }
        });
        row(ui, "Origin", |ui| {
            let (a, b) = (value(ui, k.origin.x, ""), value(ui, k.origin.y, "mm"));
            if a.is_some() || b.is_some() {
                edit_as!(d, "Origin", Cam, |k| (k.origin.x, k.origin.y) = (a.unwrap_or(k.origin.x), b.unwrap_or(k.origin.y)));
            }
        });
    });
    ui.add_space(8.0);
    if primary(ui, "Generate NC file...").clicked() {
        app.queue.push(crate::command::Cmd::ExportNc);
    }
    let _ = c;
}

fn print(d: &mut Doc, ui: &mut Ui) {
    let Some(DrawingKind::Print(p)) = d.kind().cloned() else { return };
    section(ui, "Page");
    grid(ui, "page", |ui| {
        row(ui, "Paper", |ui| {
            crate::widgets::combo("paper").width(90.0).selected_text(tr(&p.paper)).show_ui(ui, |ui| {
                for (n, _, _) in page::PAPERS {
                    if ui.selectable_label(*n == p.paper, tr(*n)).clicked() {
                        edit_as!(d, "Paper", Print, |p| p.paper = n.to_string());
                    }
                }
            });
            let mut wide = p.landscape;
            if crate::widgets::check(ui, &mut wide, "Landscape").changed() {
                edit_as!(d, "Paper", Print, |p| p.landscape = wide);
            }
        });
        row(ui, "Scale", |ui| {
            const S: &[f64] = &[0.0, 2.0, 1.0, 0.5, 0.25, 0.2, 0.1, 0.05];
            let name = |k: f64| if k <= 0.0 { "Fit to page".to_string() } else { page::scale_text(k) };
            crate::widgets::combo("scale").width(110.0).selected_text(tr(name(p.scale))).show_ui(ui, |ui| {
                for k in S {
                    if ui.selectable_label(*k == p.scale, tr(name(*k))).clicked() {
                        edit_as!(d, "Scale", Print, |p| p.scale = *k);
                    }
                }
            });
        });
    });
    for (n, on, i) in [("Dimensions", p.show_dims, 0), ("Parameter table", p.show_table, 1), ("Line legend", p.show_legend, 2)] {
        let mut v = on;
        if crate::widgets::check(ui, &mut v, n).changed() {
            edit_as!(d, n, Print, |p| match i {
                0 => p.show_dims = v,
                1 => p.show_table = v,
                _ => p.show_legend = v,
            });
        }
    }
    section(ui, "Title block");
    grid(ui, "title block", |ui| {
        for (n, text, i) in [("Company", &p.company, 0), ("Customer", &p.customer, 1), ("Job", &p.job, 2), ("Remarks", &p.remarks, 3)] {
            row(ui, n, |ui| {
                if let (_, Edit::Done(t)) = edit_box(ui, Id::unique(("block", i)), text, text, 210.0, true, None) {
                    edit_as!(d, n, Print, |p| match i {
                        0 => p.company = t,
                        1 => p.customer = t,
                        2 => p.job = t,
                        _ => p.remarks = t,
                    });
                }
            });
        }
    });
}
