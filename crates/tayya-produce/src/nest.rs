//! Free nesting: different boxes, any order, as many equal sheets as needed.
//!
//! For two shapes there is an area where the second one can't go because it would run into
//! the first (the "no-fit area"). Taking the no-fit areas of everything that lies on a sheet
//! away from the sheet leaves all places where the next box fits, and the best place is
//! always at a corner of what is left. After a first try with big boxes first, other orders
//! are tried and the best sheet plan wins. The same input always gives the same result.

use crate::blank::Blank;
use crate::layout::{array, grow};
use crate::shape::{move_poly, quarter, ring, shape_box};
use geo::{unary_union, BooleanOps, CoordsIter, LineString, MultiPolygon, Polygon, Translate};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use tayya_geom::poly::{self, Poly};
use tayya_geom::{pt, BBox, Xf, P2};
use tayya_model::{DrawingId, Pattern, Placed, Sheet};

#[derive(Clone, Debug, Default)]
pub struct Nested {
    pub sheets: Vec<Vec<Placed>>,
    /// Boxes that fit on no sheet, with how many of each.
    pub left_out: Vec<(DrawingId, u32)>,
    /// Waste of every sheet, 0 to 1.
    pub waste: Vec<f64>,
}

const MAX_SHEETS: usize = 200;

/// A place where a box fits exactly is a single point. This much extra room (mm) keeps it from
/// getting lost; the box itself still goes to the exact corner.
const SLACK: f64 = 0.01;

/// A blank in one of its four directions, moved so that its lower left corner is at 0,0.
struct Turned {
    shape: Vec<Poly>,
    size: P2,
    place: Xf,
}

struct Kind {
    id: DrawingId,
    count: usize,
    area: f64,
    ways: Vec<Turned>,
}

struct Job {
    kinds: Vec<Kind>,
    /// Inner size of the sheet.
    room: P2,
    /// No-fit areas, by lying kind, its way, coming kind and its way.
    no_fit: Vec<MultiPolygon<f64>>,
    ways: usize,
    /// Sheets that may be used, and how long to look for something better.
    sheets: usize,
    effort: usize,
}

/// What makes one place better than another.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Taste {
    /// Keep the top edge low.
    Low,
    /// Keep the right edge near.
    Left,
    /// Keep the box around everything small.
    Compact,
}

const TASTES: [Taste; 3] = [Taste::Low, Taste::Left, Taste::Compact];

#[derive(Clone, Copy)]
struct Spot {
    kind: usize,
    way: usize,
    at: P2,
}

/// One sheet while it is being filled.
struct Bin {
    spots: Vec<Spot>,
    used: BBox,
    /// For each kind and way: the places still free, and how many spots were already taken off.
    free: Vec<Option<(MultiPolygon<f64>, usize)>>,
    /// Kinds that don't fit any more. Nothing ever leaves the sheet, so that stays true.
    full: Vec<bool>,
}

pub fn nest(blanks: &[Blank], wanted: &[(DrawingId, u32)], sheet: &Sheet, gap: f64, turns: bool, stop: &AtomicBool) -> Nested {
    // Here the sheet has the size that it has. Only `nest_on` moves the cut of a roll.
    let sheet = &Sheet { roll: None, ..sheet.clone() };
    let mut left_out = Vec::new();
    let mut kinds = Vec::new();
    let room = pt(sheet.inner_w(), sheet.inner_h());
    for &(id, count) in wanted.iter().filter(|w| w.1 > 0) {
        let kind = blanks.iter().find(|b| b.id == id).and_then(|b| kind(b, count as usize, turns, room));
        match kind {
            Some(k) => kinds.push(k),
            None => left_out.push((id, count)),
        }
    }
    let mut out = Nested { left_out, ..Default::default() };
    if kinds.is_empty() {
        return out;
    }
    let job = Job::new(kinds, room, gap.max(0.0), if turns { 4 } else { 2 });
    let mut plan = search(&job, stop);
    if let ([k], false) = (&job.kinds[..], stop.load(Ordering::Relaxed)) {
        // A regular layout is hard to beat when all boxes are the same.
        if let Some(b) = blanks.iter().find(|b| b.id == k.id) {
            let regular = regular(b, k.count, sheet, gap, turns);
            let key = |sheets: usize, last: Option<usize>| (sheets, last.unwrap_or(0));
            let free = key(plan.bins.len(), plan.bins.last().map(Vec::len));
            if !regular.is_empty() && key(regular.len(), regular.last().map(Vec::len)) <= free {
                out.waste = regular.iter().map(|s| 1.0 - s.len() as f64 * k.area / (sheet.w * sheet.h)).collect();
                out.sheets = regular;
                return out;
            }
        }
    }
    let corner = pt(sheet.margins[1], sheet.margins[0]);
    for bin in plan.bins.drain(..) {
        let area: f64 = bin.iter().map(|s| job.kinds[s.kind].area).sum();
        out.waste.push(1.0 - area / (sheet.w * sheet.h));
        out.sheets.push(bin.iter().map(|s| job.placed(s, corner)).collect());
    }
    for (i, n) in plan.missing.iter().enumerate().filter(|m| *m.1 > 0) {
        out.left_out.push((job.kinds[i].id, *n as u32));
    }
    out
}

/// Puts mixed boxes on a single sheet, again and again with other numbers of each.
pub struct OneSheet {
    job: Job,
    corner: P2,
}

impl OneSheet {
    /// `None` when one of the boxes is bigger than the sheet.
    pub fn new(blanks: &[Blank], ids: &[DrawingId], sheet: &Sheet, gap: f64, turns: bool) -> Option<OneSheet> {
        let room = pt(sheet.inner_w(), sheet.inner_h());
        let kinds = ids.iter().map(|id| blanks.iter().find(|b| b.id == *id).and_then(|b| kind(b, 1, turns, room))).collect::<Option<Vec<_>>>()?;
        let mut job = Job::new(kinds, room, gap.max(0.0), if turns { 4 } else { 2 });
        (job.sheets, job.effort) = (1, EFFORT / 8);
        Some(OneSheet { job, corner: pt(sheet.margins[1], sheet.margins[0]) })
    }

    /// `counts` belong to the ids in the same order. `None` when they don't all fit.
    pub fn place(&mut self, counts: &[u32], stop: &AtomicBool) -> Option<Vec<Placed>> {
        self.job.kinds.iter_mut().zip(counts).for_each(|(k, n)| k.count = *n as usize);
        let plan = search(&self.job, stop);
        if plan.missing.iter().any(|n| *n > 0) || plan.bins.len() != 1 {
            return None;
        }
        Some(plan.bins[0].iter().map(|s| self.job.placed(s, self.corner)).collect())
    }
}

/// All sheets with the best array layout, for a single kind of box.
fn regular(b: &Blank, count: usize, sheet: &Sheet, gap: f64, turns: bool) -> Vec<Vec<Placed>> {
    let ways: Vec<(Pattern, bool)> = Pattern::ALL.iter().flat_map(|p| [(*p, false), (*p, true)]).filter(|w| turns || !w.1).collect();
    let all: Vec<_> = ways.par_iter().map(|(p, turned)| array(b, sheet, (gap, gap), *p, *turned, None).placed).collect();
    let Some(best) = all.into_iter().rev().max_by_key(Vec::len).filter(|p| !p.is_empty()) else {
        return vec![];
    };
    let sheets = count.div_ceil(best.len());
    if sheets > MAX_SHEETS {
        return vec![];
    }
    (0..sheets).map(|i| best[..best.len().min(count - i * best.len())].to_vec()).collect()
}

fn kind(b: &Blank, count: usize, turns: bool, room: P2) -> Option<Kind> {
    if b.bbox.is_empty() {
        return None;
    }
    let quarters: &[u8] = if turns { &[0, 2, 1, 3] } else { &[0, 2] };
    let ways: Vec<Turned> = quarters
        .iter()
        .map(|q| {
            let mut place = quarter(*q);
            let corner = shape_box(&b.outlines.iter().map(|p| move_poly(p, &place)).collect::<Vec<_>>()).min;
            (place.e, place.f) = (-corner.x, -corner.y);
            let shape: Vec<Poly> = b.outlines.iter().map(|p| move_poly(p, &place)).collect();
            Turned { size: shape_box(&shape).max, shape, place }
        })
        .collect();
    let fits = ways.iter().any(|w| w.size.x <= room.x + 1e-6 && w.size.y <= room.y + 1e-6);
    fits.then_some(Kind { id: b.id, count, area: b.area, ways })
}

impl Job {
    fn new(kinds: Vec<Kind>, room: P2, gap: f64, ways: usize) -> Job {
        // With fewer corners the search is much faster. The shapes only get a hair bigger.
        let few = |shape: &[Poly]| -> Vec<Poly> { shape.iter().map(|p| fewer_corners(p, 0.15)).collect() };
        let lying: Vec<Vec<Poly>> =
            kinds.iter().flat_map(|k| &k.ways).map(|w| if gap > 0.0 { few(&grow(&few(&w.shape), gap)) } else { few(&w.shape) }).collect();
        let coming: Vec<Vec<Poly>> = kinds.iter().flat_map(|k| &k.ways).map(|w| few(&w.shape)).collect();
        let n = lying.len();
        let no_fit = (0..n * n).into_par_iter().map(|i| no_fit_area(&lying[i / n], &coming[i % n])).collect();
        Job { kinds, room, no_fit, ways, sheets: MAX_SHEETS, effort: EFFORT }
    }
    fn placed(&self, s: &Spot, corner: P2) -> Placed {
        let k = &self.kinds[s.kind];
        Placed { source: k.id, place: k.ways[s.way].place.then(Xf::translate(s.at + corner)) }
    }
    fn no_fit(&self, lying: &Spot, kind: usize, way: usize) -> &MultiPolygon<f64> {
        let n = self.kinds.len() * self.ways;
        &self.no_fit[(lying.kind * self.ways + lying.way) * n + kind * self.ways + way]
    }
}

/// Drops corners of rounded parts without ever cutting board away, so the result covers the
/// whole shape and sticks out by a little more than `tol` at most. Straight sides stay exact.
pub(crate) fn fewer_corners(p: &[P2], tol: f64) -> Poly {
    let mut v = tayya_geom::region::simplify(p, 1e-6);
    if poly::area(&v) < 0.0 {
        v.reverse();
    }
    let mut i = 0;
    let mut quiet = 0;
    while v.len() > 4 && quiet < v.len() {
        let n = v.len();
        i %= n;
        let (a, b, c, d) = (v[(i + n - 1) % n], v[i], v[(i + 1) % n], v[(i + 2) % n]);
        let turn = |p: P2, q: P2, r: P2| (q - p).cross(r - q);
        quiet += 1;
        if turn(a, b, c) < 0.0 {
            // An inner corner: filling it in only adds board.
            let deep = (b - a).cross(c - a).abs() / a.dist(c).max(1e-9);
            if deep < tol {
                v.remove(i);
                quiet = 0;
                continue;
            }
        } else if turn(b, c, d) > 0.0 {
            // A short outer side: let its neighbours meet in one corner outside of it.
            let (u, w) = (b - a, c - d);
            let k = u.cross(w);
            if k.abs() > 1e-9 * u.len() * w.len() {
                let t = (c - b).cross(w) / k;
                let apex = b + u * t;
                let high = (apex - b).cross(c - b).abs() / b.dist(c).max(1e-9);
                if t > 0.0 && high < tol && apex.dist(b) < 3.0 * b.dist(c) {
                    v[i] = apex;
                    v.remove((i + 1) % n);
                    quiet = 0;
                    continue;
                }
            }
        }
        i += 1;
    }
    v
}

/// Every position of `coming` at which it would share board with `lying`.
///
/// Two shapes meet when their borders cross or when one lies inside the other. The first case
/// is a parallelogram for each pair of sides, the second a copy of each shape.
fn no_fit_area(lying: &[Poly], coming: &[Poly]) -> MultiPolygon<f64> {
    let mut pieces = Vec::new();
    for a in lying {
        for b in coming {
            pieces.push(Polygon::new(ring(a.iter().map(|p| *p - b[0]), true), vec![]));
            pieces.push(Polygon::new(ring(b.iter().map(|q| a[0] - *q), true), vec![]));
            for i in 0..a.len() {
                for j in 0..b.len() {
                    let (p, u) = (a[i], a[(i + 1) % a.len()] - a[i]);
                    let (q, w) = (b[j], b[(j + 1) % b.len()] - b[j]);
                    if u.cross(w).abs() > 1e-9 {
                        let o = p - q;
                        pieces.push(Polygon::new(ring([o, o + u, o + u - w, o - w], true), vec![]));
                    }
                }
            }
        }
    }
    without_cracks(unary_union(&pieces))
}

/// Pieces that meet can leave a hole between them that is only rounding, and a box would
/// happily be put there. Real holes are wider.
fn without_cracks(m: MultiPolygon<f64>) -> MultiPolygon<f64> {
    let wide = |r: &LineString<f64>| {
        let p: Poly = r.0.iter().map(|c| pt(c.x, c.y)).collect();
        poly::area(&p).abs() > 1e-3 * poly::perimeter(&p)
    };
    m.into_iter()
        .map(|p| {
            let (outer, holes) = p.into_inner();
            Polygon::new(outer, holes.into_iter().filter(wide).collect())
        })
        .collect()
}

/// The sheets of one try.
#[derive(Clone, Default)]
struct Plan {
    bins: Vec<Vec<Spot>>,
    missing: Vec<usize>,
    /// Room that the last sheet needs, in mm².
    last: f64,
}

impl Plan {
    /// Fewer missing boxes, then fewer sheets, then a smaller last sheet.
    fn better_than(&self, o: &Plan) -> bool {
        let key = |p: &Plan| (p.missing.iter().sum::<usize>(), p.bins.len());
        key(self) < key(o) || (key(self) == key(o) && self.last < o.last - 1.0)
    }
}

/// Order of the boxes, as (kind, how many in a row), with the taste for choosing places.
#[derive(Clone)]
struct Try {
    runs: Vec<(usize, usize)>,
    taste: Taste,
}

fn search(job: &Job, stop: &AtomicBool) -> Plan {
    let mut starts = Vec::new();
    let sorts: [fn(&Kind) -> f64; 3] = [|k| k.area, |k| k.ways[0].size.x.max(k.ways[0].size.y), |k| k.ways[0].size.x * k.ways[0].size.y];
    for size in sorts {
        let mut order: Vec<usize> = (0..job.kinds.len()).collect();
        order.sort_by(|&a, &b| size(&job.kinds[b]).total_cmp(&size(&job.kinds[a])));
        for taste in TASTES {
            starts.push(Try { runs: order.iter().map(|&k| (k, job.kinds[k].count)).collect(), taste });
        }
        if job.kinds.len() == 1 {
            break;
        }
    }
    let done = |t: &Try| (t.clone(), fill(job, t, stop));
    let pick = |mut all: Vec<(Try, Plan)>| {
        let mut best = 0;
        for i in 1..all.len() {
            if all[i].1.better_than(&all[best].1) {
                best = i;
            }
        }
        all.swap_remove(best)
    };
    // With a single sheet the only question is whether everything is on it.
    let enough = |p: &Plan| job.sheets == 1 && p.missing.iter().all(|n| *n == 0);
    let (mut order, mut best) = pick(starts.par_iter().map(done).collect());

    // The work for one try grows with the number of boxes, so big jobs get fewer tries. A
    // fixed number of them, and not a clock, keeps the result the same on every computer.
    let boxes: usize = job.kinds.iter().map(|k| k.count).sum();
    let work = boxes * boxes.min(60) * job.kinds.len() * job.ways;
    let rounds = (job.effort / work.max(1)).min(120);
    const WIDE: usize = 12;
    let mut dice = Dice(0x5EED);
    for _ in 0..rounds {
        if stop.load(Ordering::Relaxed) || enough(&best) {
            break;
        }
        let tries: Vec<Try> = (0..WIDE).map(|_| change(&order, &mut dice)).collect();
        let (t, p) = pick(tries.par_iter().map(done).collect());
        if p.better_than(&best) {
            (order, best) = (t, p);
        }
    }
    best
}

/// Steps of the search for the improvement phase. Set so that it takes about two seconds.
const EFFORT: usize = 250_000;

/// Repeatable random numbers.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

/// A slightly different order: some boxes of one kind move to another place in the queue.
fn change(t: &Try, dice: &mut Dice) -> Try {
    let mut runs = t.runs.clone();
    for _ in 0..1 + dice.below(3) {
        let i = dice.below(runs.len());
        let (kind, n) = runs[i];
        let take = if dice.below(2) == 0 { n } else { 1 + dice.below(n) };
        runs[i].1 -= take;
        runs.retain(|r| r.1 > 0);
        let to = dice.below(runs.len() + 1);
        runs.insert(to, (kind, take));
    }
    // Neighbouring runs of one kind are really a single run.
    let mut tidy: Vec<(usize, usize)> = Vec::new();
    for r in runs {
        match tidy.last_mut() {
            Some(l) if l.0 == r.0 => l.1 += r.1,
            _ => tidy.push(r),
        }
    }
    let taste = if dice.below(4) == 0 { TASTES[dice.below(3)] } else { t.taste };
    Try { runs: tidy, taste }
}

fn fill(job: &Job, t: &Try, stop: &AtomicBool) -> Plan {
    let mut bins: Vec<Bin> = Vec::new();
    let mut missing = vec![0; job.kinds.len()];
    for &(kind, n) in &t.runs {
        for _ in 0..n {
            if stop.load(Ordering::Relaxed) {
                missing[kind] += 1;
                continue;
            }
            let put = bins.iter_mut().any(|b| b.put(job, kind, t.taste));
            if put {
                continue;
            }
            if bins.len() == job.sheets {
                missing[kind] += 1;
                continue;
            }
            let mut b = Bin::new(job);
            if b.put(job, kind, t.taste) {
                bins.push(b);
            } else {
                missing[kind] += 1;
            }
        }
    }
    let last = bins.last().map_or(0.0, |b| b.used.w() * b.used.h());
    Plan { bins: bins.into_iter().map(|b| b.spots).collect(), missing, last }
}

impl Bin {
    fn new(job: &Job) -> Bin {
        let free = job.kinds.iter().flat_map(|k| &k.ways).map(|w| {
            let (x, y) = (job.room.x - w.size.x, job.room.y - w.size.y);
            (x > -1e-6 && y > -1e-6).then(|| {
                let (x, y) = (x.max(0.0) + SLACK, y.max(0.0) + SLACK);
                (MultiPolygon::new(vec![Polygon::new(ring([pt(0.0, 0.0), pt(x, 0.0), pt(x, y), pt(0.0, y)], true), vec![])]), 0)
            })
        });
        Bin { spots: vec![], used: BBox::EMPTY, free: free.collect(), full: vec![false; job.kinds.len()] }
    }
    /// Puts one box in the best free place. False when there is none.
    fn put(&mut self, job: &Job, kind: usize, taste: Taste) -> bool {
        if self.full[kind] {
            return false;
        }
        let mut best: Option<((f64, f64), usize, P2)> = None;
        for way in 0..job.ways {
            let slot = &mut self.free[kind * job.ways + way];
            let Some((free, seen)) = slot else { continue };
            for s in &self.spots[*seen..] {
                *free = free.difference(&job.no_fit(s, kind, way).translate(s.at.x, s.at.y));
            }
            *seen = self.spots.len();
            if free.0.is_empty() {
                *slot = None;
                continue;
            }
            let size = job.kinds[kind].ways[way].size;
            for c in free.exterior_coords_iter() {
                let at = pt(c.x, c.y);
                let k = taste.rate(self.used, at, size);
                let better = best.is_none_or(|(b, _, _)| k.0 < b.0 - 0.05 || (k.0 < b.0 + 0.05 && k.1 < b.1 - 0.05));
                if better {
                    best = Some((k, way, at));
                }
            }
        }
        let Some((_, way, at)) = best else {
            self.full[kind] = true;
            return false;
        };
        let size = job.kinds[kind].ways[way].size;
        // Corners made by the extra room go back to the exact edge.
        let at = pt(at.x.min((job.room.x - size.x).max(0.0)), at.y.min((job.room.y - size.y).max(0.0)));
        self.used.add(at);
        self.used.add(at + size);
        self.spots.push(Spot { kind, way, at });
        true
    }
}

impl Taste {
    /// Smaller is better; the second number decides when the first is equal.
    fn rate(self, used: BBox, at: P2, size: P2) -> (f64, f64) {
        match self {
            Taste::Low => (at.y + size.y, at.x),
            Taste::Left => (at.x + size.x, at.y),
            Taste::Compact => {
                let b = used.union(BBox { min: at, max: at + size });
                (b.w() * b.h() * 1e-2, at.x + at.y)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_clean, closest, cut_shape, design, sheet};

    static GO: AtomicBool = AtomicBool::new(false);

    fn l_shape(id: u32) -> Blank {
        cut_shape(id, &[(0.0, 0.0), (100.0, 0.0), (100.0, 30.0), (30.0, 30.0), (30.0, 100.0), (0.0, 100.0)])
    }
    fn t_shape(id: u32) -> Blank {
        cut_shape(id, &[(30.0, 0.0), (60.0, 0.0), (60.0, 60.0), (90.0, 60.0), (90.0, 90.0), (0.0, 90.0), (0.0, 60.0), (30.0, 60.0)])
    }

    #[test]
    fn the_no_fit_area_of_two_squares_is_a_bigger_square() {
        let sq = [vec![pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0), pt(0.0, 10.0)]];
        let n = no_fit_area(&sq, &sq);
        let b = BBox::of(n.exterior_coords_iter().map(|c| pt(c.x, c.y)));
        assert!(b.min.near(pt(-10.0, -10.0), 1e-5) && b.max.near(pt(10.0, 10.0), 1e-5));
    }

    #[test]
    fn dropping_corners_never_takes_board_away() {
        let (_, b) = design("A50.50.03.03");
        let few = fewer_corners(&b.outlines[0], 0.15);
        assert!(few.len() * 3 < b.outlines[0].len() * 2, "{} {}", few.len(), b.outlines[0].len());
        let r = crate::shape::solid;
        let lost: f64 = poly::difference(&[r(b.outlines[0].clone())], &[r(few.clone())]).iter().map(|r| r.area()).sum();
        let more = poly::area(&few).abs() - poly::area(&b.outlines[0]).abs();
        assert!(lost < 0.01 && more < 30.0, "{lost} {more}");
    }

    #[test]
    fn rectangles_that_fit_exactly_are_not_lost() {
        let b = cut_shape(1, &[(0.0, 0.0), (200.0, 0.0), (200.0, 100.0), (0.0, 100.0)]);
        let s = sheet(1000.0, 700.0, 0.0);
        let n = nest(std::slice::from_ref(&b), &[(1, 35)], &s, 0.0, false, &GO);
        assert_eq!((n.sheets.len(), n.sheets[0].len()), (1, 35));
        assert!(n.waste[0].abs() < 1e-6);
        assert_clean(&n.sheets[0], &[b], &s, "exact");
    }

    #[test]
    fn l_and_t_shapes_go_into_each_other() {
        // Boxes around these shapes would need 20 places of 100 x 100; there are only 15.
        let blanks = [l_shape(1), t_shape(2)];
        let s = sheet(500.0, 300.0, 0.0);
        let n = nest(&blanks, &[(1, 10), (2, 10)], &s, 0.0, true, &GO);
        println!("L and T: {} sheets, waste {:?}", n.sheets.len(), n.waste);
        assert_eq!((n.sheets.len(), n.sheets[0].len()), (1, 20));
        assert!(n.left_out.is_empty());
        assert_clean(&n.sheets[0], &blanks, &s, "L and T");
    }

    #[test]
    fn library_boxes_nest_with_their_gap_and_the_same_way_every_time() {
        let blanks: Vec<Blank> = [("A20.20.03.01", 1), ("A55.20.01.03", 2), ("D10.10.04.00", 3)].map(|(c, id)| Blank { id, ..design(c).1 }).to_vec();
        let s = Sheet::default();
        let wanted = [(1, 10), (2, 4), (3, 5)];
        let n = nest(&blanks, &wanted, &s, 4.0, true, &GO);
        println!("mixed: {:?} waste {:?}", n.sheets.iter().map(Vec::len).collect::<Vec<_>>(), n.waste);
        assert_eq!(n.sheets.iter().map(Vec::len).sum::<usize>(), 19);
        for p in &n.sheets {
            assert_clean(p, &blanks, &s, "mixed");
            assert!(p.len() < 2 || closest(p, &blanks) > 3.95, "{}", closest(p, &blanks));
        }
        assert_eq!(nest(&blanks, &wanted, &s, 4.0, true, &GO).sheets, n.sheets);
    }

    #[test]
    fn what_cannot_be_placed_is_left_out() {
        let n = nest(&[l_shape(1)], &[(1, 3), (9, 2)], &sheet(90.0, 90.0, 0.0), 0.0, true, &GO);
        assert_eq!(n.left_out, vec![(1, 3), (9, 2)]);
        assert!(n.sheets.is_empty());
    }

    #[test]
    fn stopping_early_still_gives_an_answer() {
        let n = nest(&[l_shape(1)], &[(1, 30)], &sheet(500.0, 500.0, 0.0), 0.0, true, &AtomicBool::new(true));
        assert_eq!(n.left_out, vec![(1, 30)]);
    }
}
