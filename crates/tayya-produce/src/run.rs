//! Plans a print run: several boxes with a number of each, on one shared sheet or on a sheet of
//! their own, and what every way costs.

use crate::layout::automatic;
use crate::nest::OneSheet;
use crate::{stats, Blank};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use tayya_model::{DrawingId, Layout, Method, Sheet};

#[derive(Clone, Debug)]
pub struct RunPlan {
    /// One layout and one die for each. `Layout::run` holds the boxes that come out of it.
    pub layouts: Vec<Layout>,
    pub sheets: u32,
    pub cost: f64,
    /// Boxes that come out beyond the number that was asked for.
    pub extra: u32,
}

impl RunPlan {
    pub fn together(&self) -> bool {
        self.layouts.len() == 1
    }
}

/// `price` says what a layout costs with all its sheets. Each plan is told as soon as it is known,
/// because big sheets take a while.
#[allow(clippy::too_many_arguments)]
pub fn plan_run(
    blanks: &[Blank],
    wanted: &[(DrawingId, u32)],
    sheets: &[Sheet],
    gap: f64,
    turns: bool,
    price: &(dyn Fn(&Layout) -> f64 + Sync),
    stop: &AtomicBool,
    found: &(dyn Fn(RunPlan) + Sync),
) {
    let wanted: Vec<(DrawingId, u32)> = wanted.iter().copied().filter(|w| w.1 > 0).collect();
    if wanted.is_empty() {
        return;
    }
    let finish = |layouts: Vec<Layout>| {
        let sheets = layouts.iter().map(|l| stats(l, blanks).sheets).sum();
        let made: u32 = layouts.iter().map(|l| l.run).sum();
        let extra = made.saturating_sub(wanted.iter().map(|w| w.1).sum());
        RunPlan { sheets, cost: layouts.iter().map(price).sum(), extra, layouts }
    };
    // Every box alone, on the sheet that makes it cheapest.
    let alone: Vec<Vec<Layout>> = wanted.iter().map(|w| alone(blanks, *w, sheets, gap, turns)).collect();
    if alone.iter().all(|a| !a.is_empty()) {
        if let [one] = &alone[..] {
            one.iter().for_each(|l| found(finish(vec![l.clone()])));
        } else {
            let cheapest = |a: &Vec<Layout>| a.iter().min_by(|x, y| price(x).total_cmp(&price(y))).cloned();
            found(finish(alone.iter().filter_map(cheapest).collect()));
        }
    }
    if wanted.len() > 1 {
        sheets.par_iter().for_each(|s| {
            if let Some(l) = together(blanks, &wanted, s, gap, turns, stop).filter(|_| !stop.load(Ordering::Relaxed)) {
                found(finish(vec![l]));
            }
        });
    }
}

/// The best arrangement on every sheet.
fn alone(blanks: &[Blank], (id, count): (DrawingId, u32), sheets: &[Sheet], gap: f64, turns: bool) -> Vec<Layout> {
    let Some(b) = blanks.iter().find(|b| b.id == id) else { return vec![] };
    let mut out: Vec<Layout> = Vec::new();
    for s in sheets {
        let Some(c) = automatic(b, std::slice::from_ref(s), (gap, gap), turns).into_iter().filter(|c| c.ups > 0).max_by(|a, b| crate::layout::better(a, b))
        else {
            continue;
        };
        let method = Method::Array { pattern: c.pattern, turned: c.turned, rows: c.rows, cols: c.cols, fit: true };
        let run = count.div_ceil(c.ups as u32) * c.ups as u32;
        out.push(Layout { sheet: c.sheet, gap_x: c.gap_x, gap_y: c.gap_y, method, source: id, placed: c.placed, run, marks: false });
    }
    out
}

/// All boxes on one sheet, each as often as its number asks for, with the fewest sheets.
fn together(blanks: &[Blank], wanted: &[(DrawingId, u32)], sheet: &Sheet, gap: f64, turns: bool, stop: &AtomicBool) -> Option<Layout> {
    let area = |id: DrawingId| blanks.iter().find(|b| b.id == id).map_or(0.0, |b| b.area);
    let need: f64 = wanted.iter().map(|w| area(w.0) * f64::from(w.1)).sum();
    let ups = |sheets: u32| -> Vec<(DrawingId, u32)> { wanted.iter().map(|w| (w.0, w.1.div_ceil(sheets))).collect() };
    let ids: Vec<DrawingId> = wanted.iter().map(|w| w.0).collect();
    let mut one = OneSheet::new(blanks, &ids, sheet, gap, turns)?;
    let mut try_it = |sheets: u32| {
        let list = ups(sheets);
        let full: f64 = list.iter().map(|w| area(w.0) * f64::from(w.1)).sum();
        if full > sheet.inner_w() * sheet.inner_h() {
            return None;
        }
        one.place(&list.iter().map(|w| w.1).collect::<Vec<_>>(), stop)
    };
    // Fewer sheets than the board itself needs can't be, and one of each is the least on a sheet.
    let mut low = ((need / (sheet.inner_w() * sheet.inner_h())).floor() as u32).max(1);
    let mut high = wanted.iter().map(|w| w.1).max()?;
    let mut best = (high, try_it(high)?);
    while low < high && !stop.load(Ordering::Relaxed) {
        // Numbers of sheets with the same ups are the same try, so big steps are fine.
        let mid = low + (high - low) / 2;
        match try_it(mid) {
            Some(p) => {
                best = (mid, p);
                high = mid;
            }
            None => low = mid + 1,
        }
        if high - low <= high / 200 {
            break;
        }
    }
    let (_, placed) = best;
    // The sheets that are really needed for these ups.
    let on = |id: DrawingId| placed.iter().filter(|p| p.source == id).count() as u32;
    let sheets = wanted.iter().map(|w| w.1.div_ceil(on(w.0).max(1))).max()?;
    let run = sheets * placed.len() as u32;
    Some(Layout {
        sheet: crate::trimmed(sheet, &placed, blanks),
        gap_x: gap,
        gap_y: gap,
        method: Method::Manual,
        source: wanted[0].0,
        placed,
        run,
        marks: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{cut_shape, sheet};

    #[test]
    fn boxes_share_a_sheet_when_a_die_costs_much() {
        let rect = |id, w: f64, h: f64| cut_shape(id, &[(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]);
        let blanks = [rect(1, 100.0, 100.0), rect(2, 200.0, 100.0)];
        let wanted = [(1, 1000), (2, 500)];
        let s = [sheet(400.0, 300.0, 0.0), sheet(200.0, 150.0, 0.0)];
        let plan_run = |wanted: &[(DrawingId, u32)], price: &(dyn Fn(&Layout) -> f64 + Sync)| {
            let all = std::sync::Mutex::new(Vec::new());
            plan_run(&blanks, wanted, &s, 0.0, true, price, &AtomicBool::new(false), &|p| all.lock().unwrap().push(p));
            let mut all: Vec<RunPlan> = all.into_inner().unwrap();
            all.sort_by(|a, b| a.cost.total_cmp(&b.cost));
            all
        };
        let count = |l: &Layout| f64::from(stats(l, &blanks).sheets);
        let dear = plan_run(&wanted, &|l| 1000.0 + count(l) * l.sheet.w * l.sheet.h / 1e5);
        // 12 places of 100 x 100: six small ones and three big ones, for 167 sheets.
        assert!(dear[0].together());
        assert_eq!((dear[0].layouts[0].placed.len(), dear[0].sheets), (9, 167));
        assert_eq!(dear[0].extra, 167 * 9 - 1500);
        for p in &dear {
            for w in &wanted {
                let made: u32 = p.layouts.iter().map(|l| l.placed.iter().filter(|x| x.source == w.0).count() as u32 * stats(l, &blanks).sheets).sum();
                assert!(made >= w.1, "{made} of {}", w.1);
            }
        }
        // With one kind there is a plan for every sheet.
        assert_eq!(plan_run(&wanted[..1], &count).len(), 2);
    }
}
