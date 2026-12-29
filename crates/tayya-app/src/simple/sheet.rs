//! Step 4: how many boxes come out of a sheet, what is wasted and what the job costs.

use super::widgets::{fold_out, size_box};
use super::{fact, heading, hint};
use crate::app::App;
use crate::command::Cmd;
use crate::doc::Doc;
use crate::lang::tr;
use crate::theme::pal;
use eframe::egui::{pos2, vec2, Align2, FontId, Id, RichText, Sense, Ui};
use tayya_model::{expr::show as num, DrawingId, DrawingKind, Layout, Machine, Method, Sheet};
use tayya_produce::{automatic, better, Blank, Candidate, CostInput};

/// The best way for every sheet, worked out again when the box or the gap changes.
#[derive(Default)]
pub struct Choices {
    key: String,
    list: Vec<Candidate>,
}

/// Boxes to make when nobody said how many.
const RUN: u32 = 5000;

/// The best candidate of every sheet, in the order of the list. Sheets that are too small are left out.
/// A box that fits on none of them gets the big boards of cutting tables.
fn best(blank: &Blank, sheets: &[Sheet], machine: Option<&Machine>, gap: f64) -> Vec<Candidate> {
    let usual = best_of(blank, sheets, gap);
    if usual.is_empty() {
        best_of(blank, &tayya_produce::for_machine(tayya_library::big_sheets(), machine), gap)
    } else {
        usual
    }
}

fn best_of(blank: &Blank, sheets: &[Sheet], gap: f64) -> Vec<Candidate> {
    let all = automatic(blank, sheets, (gap, gap), true);
    sheets.iter().filter_map(|s| all.iter().filter(|c| c.sheet.name == s.name && c.ups > 0).max_by(|a, b| better(a, b))).cloned().collect()
}

fn layout(c: &Candidate, source: DrawingId, run: u32) -> Layout {
    Layout {
        sheet: c.sheet.clone(),
        gap_x: c.gap_x,
        gap_y: c.gap_y,
        method: Method::Array { pattern: c.pattern, turned: c.turned, rows: c.rows, cols: c.cols, fit: true },
        source,
        placed: c.placed.clone(),
        run,
        marks: false,
    }
}

/// Lays the box out on the usual sheet, or on the next one that it fits on.
pub fn first(app: &mut App, root: DrawingId) {
    let machine = app.prefs.machine.clone();
    let (sheets, gap) = (app.prefs.press_sheets(machine.as_ref()), app.prefs.gap);
    let usual = app.prefs.last_sheet.clone();
    // Without a layout the step says what to do instead.
    app.with_doc(|_, d| {
        let blank = d.blank(root);
        let list = if blank.area > 0.0 { best(&blank, &sheets, machine.as_ref(), gap) } else { vec![] };
        let pick = list.iter().find(|c| c.sheet.name == usual).or_else(|| list.iter().find(|c| c.sheet.name == "700 x 1000")).or(list.first())?;
        let name = format!("{}_Layout", d.project.drawing(root).map_or("Box", |x| x.name.as_str()));
        let l = layout(pick, root, RUN);
        Some(d.change("New layout", |p| {
            p.machine = p.machine.take().or(machine);
            p.add_drawing(&name, DrawingKind::Layout(l))
        }))
    })
    .flatten();
}

fn change(d: &mut Doc, what: &str, f: impl FnOnce(&mut Layout)) {
    let id = d.active;
    d.change_typed(what, &format!("{what} {id}"), |p| {
        if let Some(DrawingKind::Layout(l)) = p.drawing_mut(id).map(|x| &mut x.kind) {
            f(l);
        }
    });
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let Some(DrawingKind::Layout(l)) = app.doc().and_then(Doc::kind).cloned() else {
        too_big(app, ui);
        return;
    };
    let mut run = None;
    if let Some(v) = size_box(ui, Id::unique("boxes to make"), "Boxes to make", f64::from(l.run), "", false) {
        run = Some(v.round().clamp(1.0, 1e9) as u32);
    }
    let result = app.with_doc(|_, d| (d.derive(d.active).stats.clone(), price(d))).unwrap_or_default();
    if let (Some(s), price) = &result {
        ui.add_space(4.0);
        fact(ui, "Boxes on a sheet", &s.ups.to_string(), true);
        fact(ui, "Sheets for the job", &num(s.sheets as f64, 0), true);
        if let Some(m) = s.roll {
            fact(ui, "Cut every", &format!("{} mm", num(l.sheet.w, 0)), true);
            fact(ui, "Length of the roll", &format!("{} m", num(m, 0)), true);
        }
        fact(ui, "Waste", &format!("{}%", num(s.waste * 100.0, 1)), true);
        if let Some((one, total)) = price {
            fact(ui, "Cost of one box", &format!("{one:.3}"), true);
            fact(ui, "Cost of the job", &num(*total, 0), true);
            if app.prefs.prices.is_empty() {
                hint(ui, "Worked out with example prices. Type yours under Prices.");
            }
        }
    }
    heading(ui, "Sheet");
    sheets(app, ui, &l);
    ui.add_space(4.0);
    if fold_out(ui, "Prices") {
        prices(app, ui);
    }
    if fold_out(ui, "Gap and margins") {
        gaps(app, ui, &l);
    }
    if fold_out(ui, "Rolls and machine") {
        super::machine::show(app, ui);
    }
    if fold_out(ui, "More ways to fill a sheet") {
        hint(ui, "Try every sheet and pattern, put different boxes on one sheet, or plan several jobs together.");
        for (c, name) in [(Cmd::AutoLayout, "All sheets and patterns"), (Cmd::NestLayout, "Fit boxes freely"), (Cmd::PlanRun, "Plan several jobs")] {
            if ui.button(tr(name)).clicked() {
                app.queue.push(c);
            }
        }
    }
    if let Some(v) = run {
        app.with_doc(|_, d| change(d, "Boxes to make", |l| l.run = v));
    }
}

/// For a box that is bigger than every sheet: what it costs by itself, and the way to its files.
fn too_big(app: &mut App, ui: &mut Ui) {
    let Some((pieces, area, price)) = app
        .with_doc(|_, d| {
            let b = d.blank(d.root()?);
            Some((b.outlines.len(), b.area / 1e6, price(d)))
        })
        .flatten()
    else {
        return;
    };
    heading(ui, "Bigger than a sheet");
    let why = if pieces > 1 {
        "The parts of this box don't fit on one sheet together. They are usually cut one by one on a cutting table, from the files for one box."
    } else {
        "This box fits on none of the sheets. It is usually cut on a cutting table, from the files for one box."
    };
    hint(ui, why);
    ui.add_space(6.0);
    if pieces > 1 {
        fact(ui, "Parts", &pieces.to_string(), true);
    }
    fact(ui, "Board in one box", &format!("{} m²", num(area, 2)), true);
    if let Some((one, _)) = price {
        fact(ui, "Cost of one box", &format!("{one:.3}"), true);
        if app.prefs.prices.is_empty() {
            hint(ui, "Worked out with example prices. Type yours under Prices.");
        }
    }
    hint(ui, "If your printer has a bigger sheet, add it in the preferences.");
    ui.add_space(4.0);
    if fold_out(ui, "Prices") {
        prices(app, ui);
    }
}

/// Production cost of one box and of the job.
fn price(d: &mut Doc) -> Option<(f64, f64)> {
    let t = d.cost()?;
    let of = |n: &str| d.project.cost.iter().position(|r| r.name == n).and_then(|i| t.values.get(i)?.clone().ok());
    Some((of("CostPerBox")?, of("Total")?))
}

/// What one box would cost on another sheet.
fn price_on(d: &mut Doc, c: &Candidate, blank: &Blank, run: u32) -> Option<f64> {
    let root = d.root()?;
    let ev = d.eval(root);
    let m = d.project.one_up(root)?.material.clone();
    let input = CostInput {
        run: f64::from(run),
        ups: f64::from(c.ups.max(1)),
        sheet_area: c.sheet.w * c.sheet.h / 1e6,
        gsm: m.grammage,
        price: m.price_per_kg,
        cut_len: blank.cut_len,
        crease_len: blank.crease_len,
        blank_area: blank.area / 1e6,
    };
    let at = d.project.cost.iter().position(|r| r.name == "CostPerBox")?;
    tayya_produce::cost(&d.project.cost, &input, &ev.values).get(at)?.clone().ok()
}

fn sheets(app: &mut App, ui: &mut Ui, l: &Layout) {
    let c = pal(ui);
    let machine = app.doc().and_then(|d| d.project.machine.clone());
    let all = app.prefs.press_sheets(machine.as_ref());
    let refused = machine.as_ref().and_then(|m| m.refuses(&l.sheet));
    let mut kept = std::mem::take(&mut app.simple.sheets);
    let mut pick = None;
    app.with_doc(|_, d| {
        let blank = d.blank(l.source);
        let key = format!("{} {} {} {:?} {}", blank.bbox.w(), blank.bbox.h(), blank.area, blank.outlines.len(), l.gap_x) + &format!("{all:?}");
        if kept.key != key {
            kept = Choices { key, list: best(&blank, &all, machine.as_ref(), l.gap_x) };
        }
        let costs: Vec<Option<f64>> = kept.list.iter().map(|k| price_on(d, k, &blank, l.run)).collect();
        let least = costs.iter().flatten().copied().fold(f64::MAX, f64::min);
        for (k, cost) in kept.list.iter().zip(costs) {
            let on = k.sheet.name == l.sheet.name;
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
            if on || resp.hovered() {
                ui.painter().rect_filled(r, 6.0, if on { c.accent_soft } else { c.hover });
            }
            let x = |f: f32, up: f32| pos2(r.left() + r.width() * f, r.center().y + up);
            let say = |at, side, t: String, size: f32, ink| ui.painter().text(at, side, tr(t), FontId::proportional(size), ink);
            say(x(0.03, -7.0), Align2::LEFT_CENTER, k.sheet.name.clone(), crate::theme::LARGE, c.ink);
            let mut about = format!("{} on a sheet, {}% waste", k.ups, num(k.waste * 100.0, 0));
            if k.sheet.roll.is_some() {
                about = format!("{} on every {} mm, {}% waste", k.ups, num(k.sheet.w, 0), num(k.waste * 100.0, 0));
            }
            say(x(0.03, 9.0), Align2::LEFT_CENTER, about, crate::theme::NOTE, c.muted);
            if let Some(v) = cost {
                let cheap = v <= least * 1.0001;
                say(x(0.97, if cheap { -7.0 } else { 0.0 }), Align2::RIGHT_CENTER, format!("{v:.3}"), crate::theme::LARGE, c.ink);
                if cheap {
                    say(x(0.97, 9.0), Align2::RIGHT_CENTER, "Cheapest".into(), crate::theme::NOTE, c.good);
                }
            }
            resp.widget_info(|| eframe::egui::WidgetInfo::selected(eframe::egui::Role::Button, true, on, &k.sheet.name));
            if resp.clicked() && !on {
                pick = Some(k.clone());
            }
        }
        if let Some(k) = &pick {
            let new = layout(k, l.source, l.run);
            change(d, "Change sheet", |l| *l = Layout { marks: l.marks, ..new });
        }
    });
    if let Some(m) = &machine {
        if let Some(why) = refused {
            ui.label(RichText::new(tr(why)).color(c.bad));
        }
        hint(ui, &format!("Only sheets for {}", tr(&m.name)));
    }
    app.simple.sheets = kept;
    if let Some(k) = pick {
        app.prefs.last_sheet = k.sheet.name;
        app.fit = true;
    }
}

fn gaps(app: &mut App, ui: &mut Ui, l: &Layout) {
    let gap = size_box(ui, Id::unique("sheet gap"), "Between boxes", l.gap_x, "mm", false);
    let grip = size_box(ui, Id::unique("sheet gripper"), "Gripper margin", l.sheet.margins[0], "mm", false);
    if gap.is_none() && grip.is_none() {
        return;
    }
    app.with_doc(|_, d| {
        change(d, "Change gaps", |l| {
            (l.gap_x, l.gap_y) = (gap.unwrap_or(l.gap_x), gap.unwrap_or(l.gap_y));
            l.sheet.margins[0] = grip.unwrap_or(l.sheet.margins[0]);
        });
        crate::panels::details::refill(d);
    });
}

/// The person's own prices. They are kept for the next box too.
fn prices(app: &mut App, ui: &mut Ui) {
    hint(ui, "Type your own prices once. They stay for every next box.");
    let mut new = None;
    app.with_doc(|_, d| {
        let Some(t) = d.cost() else { return };
        for (i, r) in d.project.cost.iter().enumerate().filter(|(_, r)| r.input && r.name != "Quantity") {
            let Some(Ok(v)) = t.values.get(i) else { continue };
            if matches!(r.expr.as_str(), "Yes" | "No") {
                let mut on = r.expr == "Yes";
                if crate::widgets::check(ui, &mut on, &r.note).changed() {
                    new = Some((i, if on { "Yes".to_string() } else { "No".to_string() }));
                }
            } else if let Some(v) = size_box(ui, Id::unique(("price", i)), &r.note, *v, "", false) {
                new = Some((i, num(v, 4)));
            }
        }
        if let Some((i, text)) = &new {
            d.change_typed("Change cost", &format!("price {i}"), |p| p.cost[*i].expr = text.clone());
        }
    });
    if let Some((i, text)) = new {
        if let Some(name) = app.doc().and_then(|d| Some(d.project.cost.get(i)?.name.clone())) {
            app.prefs.prices.insert(name, text);
        }
    }
}
