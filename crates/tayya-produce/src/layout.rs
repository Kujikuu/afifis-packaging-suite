//! Repeats one box over a sheet, checks a sheet, and draws it.

use crate::blank::Blank;
use crate::nest::{nest, Nested};
use crate::profile::Profile;
use crate::shape::{aux_box, aux_line, move_poly, note, number, on_layer, quarter, shape_box, solid};
use rayon::prelude::*;
use std::sync::atomic::AtomicBool;
use tayya_geom::poly::{self, Poly, Region};
use tayya_geom::{pt, BBox, Curve, Xf, P2};
use tayya_model::style;
use tayya_model::{DrawingId, Geom, Layer, Layout, Machine, Method, Object, Pattern, Placed, Project, Roll, Sheet};

#[derive(Clone, Debug)]
pub struct Candidate {
    pub sheet: Sheet,
    /// The boxes are turned by 90 degrees.
    pub turned: bool,
    pub pattern: Pattern,
    pub gap_x: f64,
    pub gap_y: f64,
    pub rows: u32,
    pub cols: u32,
    pub placed: Vec<Placed>,
    pub ups: u32,
    /// Part of the whole sheet that doesn't end up in a box, 0 to 1.
    pub waste: f64,
}

/// A repeating arrangement. `along` runs over the boxes that take turns being upside down,
/// `across` over the lines of boxes that are all alike.
struct Grid {
    /// Where the boxes of one repeat sit: one, or two of which the second is upside down.
    cell: Vec<P2>,
    along: f64,
    across: f64,
    /// Size of one box.
    size: P2,
}

impl Grid {
    fn place(&self, along: u32, across: u32) -> P2 {
        let n = self.cell.len() as u32;
        self.cell[(along % n) as usize] + pt(f64::from(along / n) * self.along, f64::from(across) * self.across)
    }
    /// Room taken by this many boxes.
    fn room(&self, along: u32, across: u32) -> BBox {
        let mut b = BBox::EMPTY;
        for i in [0, 1, along.saturating_sub(2), along - 1] {
            for j in [0, across - 1] {
                let p = self.place(i.min(along - 1), j);
                b.add(p);
                b.add(p + self.size);
            }
        }
        b
    }
    fn fill(&self, space: P2) -> (u32, u32) {
        let fits = |i: u32, j: u32| {
            let b = self.room(i, j);
            b.w() < space.x + 1e-6 && b.h() < space.y + 1e-6
        };
        let most = |ok: &dyn Fn(u32) -> bool| (1..=1000).take_while(|n| ok(*n)).last().unwrap_or(0);
        let along = most(&|n| fits(n, 1));
        if along == 0 {
            return (0, 0);
        }
        // One box alone in each line needs less height, because no shifted neighbour is there.
        [1, along].map(|i| (i, most(&|j| fits(i, j)))).into_iter().max_by_key(|(i, j)| i * j).unwrap_or((0, 0))
    }
}

/// The four sides of a shape and of the same shape with the gap around it.
struct Sides {
    right: Profile,
    left: Profile,
    top: Profile,
    bottom: Profile,
}

fn flipped(shape: &[Poly]) -> Vec<Poly> {
    shape.iter().map(|p| p.iter().map(|q| pt(q.y, q.x)).collect()).collect()
}

impl Sides {
    fn new(shape: &[Poly], gap: P2) -> Sides {
        // Only the side that pushes carries the gap, so the distance between two is one gap.
        let grown = |g: f64| {
            if g > 0.0 {
                grow(shape, g)
            } else {
                shape.to_vec()
            }
        };
        Sides {
            right: Profile::new(&grown(gap.x), true),
            left: Profile::new(shape, false),
            top: Profile::new(&flipped(&grown(gap.y)), true),
            bottom: Profile::new(&flipped(shape), false),
        }
    }
}

/// Outer contours of a shape with a margin around it.
pub fn grow(shape: &[Poly], by: f64) -> Vec<Poly> {
    let regions: Vec<Region> = shape.iter().map(|p| solid(p.clone())).collect();
    poly::offset(&regions, by).into_iter().map(|r| r.outer).collect()
}

/// Works out the closest grids for one box and one way of repeating it.
struct Packer {
    /// The box, and the box upside down when the pattern uses it.
    items: Vec<Sides>,
    size: P2,
    gap: P2,
    /// Heights of flap edges, where shifting the turned box is likely to pay.
    levels: Vec<f64>,
}

impl Packer {
    fn new(shape: &[Poly], gap: P2, two: bool) -> Packer {
        let size = shape_box(shape).max;
        let back = Xf { e: size.x, f: size.y, ..quarter(2) };
        let mut items = vec![Sides::new(shape, gap)];
        if two {
            let turned: Vec<Poly> = shape.iter().map(|p| move_poly(p, &back)).collect();
            items.push(Sides::new(&turned, gap));
        }
        Packer { items, size, gap, levels: flap_levels(shape) }
    }
    /// Shared heights below this are only rounding. Grown shapes are rounded a bit more.
    fn dust(gap: f64) -> f64 {
        if gap > 0.0 {
            2e-3
        } else {
            1e-6
        }
    }
    /// How far right box `b` must be from box `a` when it is `lift` higher.
    fn push_right(&self, a: usize, b: usize, lift: f64) -> f64 {
        self.items[a].right.clear(&self.items[b].left, lift, Self::dust(self.gap.x)).unwrap_or(0.0)
    }
    /// The same upwards, for a box that is `shift` further right.
    fn push_up(&self, a: usize, b: usize, shift: f64) -> f64 {
        self.items[a].top.clear(&self.items[b].bottom, shift, Self::dust(self.gap.y)).unwrap_or(0.0)
    }
    /// Smallest step between whole lines of boxes.
    fn line_step(&self, cell: &[P2], along: f64) -> f64 {
        let mut step: f64 = 0.0;
        let reach = (self.size.x / along).ceil() as i32 + 1;
        for (a, p) in cell.iter().enumerate() {
            for (b, q) in cell.iter().enumerate() {
                for k in -reach..=reach {
                    let shift = q.x - p.x + f64::from(k) * along;
                    step = step.max(self.push_up(a, b, shift) + p.y - q.y);
                }
            }
        }
        step
    }
    /// Smallest distance between two neighbouring columns whose boxes repeat every `across`.
    fn column_step(&self, a: usize, b: usize, lift: f64, across: f64) -> f64 {
        let reach = (self.size.y / across).ceil() as i32 + 1;
        (-reach..=reach).map(|k| self.push_right(a, b, lift + f64::from(k) * across)).fold(0.0, f64::max)
    }
    fn grid(&self, cell: Vec<P2>, along: f64, across: f64) -> Grid {
        Grid { cell, along, across, size: self.size }
    }
    /// All grids worth trying.
    fn grids(&self) -> Vec<Grid> {
        let plain = self.size + self.gap;
        let start = pt(0.0, 0.0);
        let alone_up = self.push_up(0, 0, 0.0);
        if self.items.len() == 1 {
            let along = self.push_right(0, 0, 0.0);
            return vec![
                self.grid(vec![start], along, self.line_step(&[start], along)),
                self.grid(vec![start], self.column_step(0, 0, 0.0, alone_up), alone_up),
                self.grid(vec![start], plain.x, plain.y),
            ];
        }
        let near = |lift: f64| {
            // Boxes as close as they go along the line, then the lines as close as they go.
            let there = self.push_right(0, 1, lift);
            let along = (there + self.push_right(1, 0, -lift)).max(self.push_right(0, 0, 0.0));
            let cell = vec![start, pt(there, lift)];
            let across = self.line_step(&cell, along);
            // The other way round: tight columns first, or columns with whole boxes.
            let columns = |across: f64| {
                let there = self.column_step(0, 1, lift, across);
                let along = (there + self.column_step(1, 0, -lift, across)).max(self.column_step(0, 0, 0.0, across));
                self.grid(vec![start, pt(there, lift)], along, across)
            };
            [self.grid(cell, along, across), columns(alone_up), columns(plain.y)]
        };
        self.lifts().into_par_iter().map(near).collect::<Vec<_>>().into_iter().flatten().collect()
    }
    /// Sideways shifts to try for the upside-down box.
    fn lifts(&self) -> Vec<f64> {
        let h = self.size.y;
        let mut v: Vec<f64> = (-50..=50).map(|i| h * f64::from(i) / 50.0).collect();
        for a in &self.levels {
            for b in &self.levels {
                let level = a - (h - b);
                v.extend([level, level - self.gap.x, level + self.gap.x]);
            }
        }
        v.retain(|l| l.abs() <= h + self.gap.y);
        // The smallest shift first, so that a tidy layout wins when others are no better.
        v.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        v
    }
}

/// More edges than this take long to try, and change next to nothing.
const EDGES: usize = 28;

fn flap_levels(shape: &[Poly]) -> Vec<f64> {
    let mut edges: Vec<(P2, P2)> = shape.iter().flat_map(|p| (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()]))).filter(|(a, b)| a.dist(*b) > 3.0).collect();
    edges.sort_by(|a, b| b.0.dist(b.1).total_cmp(&a.0.dist(a.1)));
    let mut v: Vec<f64> = edges.into_iter().take(EDGES).flat_map(|(a, b)| [a.y, b.y]).collect();
    v.sort_by(f64::total_cmp);
    v.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    v
}

/// One box, one pattern, one direction: its grids can be tried on any number of sheets.
struct Plan<'a> {
    blank: &'a Blank,
    gap: (f64, f64),
    pattern: Pattern,
    turned: bool,
    /// Moves the box to the corner of the drawing, lying the way it goes on the sheet.
    home: Xf,
    grids: Vec<Grid>,
}

impl Plan<'_> {
    fn new(b: &Blank, gap: (f64, f64), pattern: Pattern, turned: bool) -> Plan<'_> {
        let mut home = quarter(u8::from(turned));
        let corner = shape_box(&b.outlines.iter().map(|p| move_poly(p, &home)).collect::<Vec<_>>()).min;
        (home.e, home.f) = (-corner.x, -corner.y);
        let mut shape: Vec<Poly> = b.outlines.iter().map(|p| move_poly(p, &home)).collect();
        // Rounded parts have a lot of tiny sides. A few less make packing many times faster.
        for p in shape.iter_mut().filter(|p| p.len() > 60) {
            *p = crate::nest::fewer_corners(p, 0.05);
        }
        let mut gaps = pt(gap.0.max(0.0), gap.1.max(0.0));
        if pattern == Pattern::TwoRows {
            // The same job as two columns with x and y changed over.
            shape = flipped(&shape);
            gaps = pt(gaps.y, gaps.x);
        }
        let has_size = !b.bbox.is_empty() && b.bbox.w() > 0.1 && b.bbox.h() > 0.1;
        let grids = if has_size { Packer::new(&shape, gaps, pattern != Pattern::Straight).grids() } else { vec![] };
        Plan { blank: b, gap, pattern, turned, home, grids }
    }
    fn swap<T>(&self, x: T, y: T) -> (T, T) {
        if self.pattern == Pattern::TwoRows {
            (y, x)
        } else {
            (x, y)
        }
    }
    fn on_sheet(&self, sheet: &Sheet, counts: Option<(u32, u32)>) -> Candidate {
        let (w, h) = self.swap(sheet.inner_w(), sheet.inner_h());
        let sized = self.grids.iter().map(|g| {
            let (along, across) = match counts {
                Some((rows, cols)) => self.swap(cols.max(1), rows.max(1)),
                None => g.fill(pt(w, h)),
            };
            (g, along, across)
        });
        // Most boxes first, then the least room.
        let mut best: Option<(&Grid, u32, u32, f64)> = None;
        for (g, along, across) in sized.filter(|s| s.1 * s.2 > 0) {
            let room = g.room(along, across);
            let room = room.w() * room.h();
            let better = best.is_none_or(|b| along * across > b.1 * b.2 || (along * across == b.1 * b.2 && room < b.3 - 0.5));
            if better {
                best = Some((g, along, across, room));
            }
        }
        let (placed, rows, cols) = match best {
            Some((g, along, across, _)) => {
                let (cols, rows) = self.swap(along, across);
                (self.put(g, along, across, sheet), rows, cols)
            }
            None => (vec![], 0, 0),
        };
        let ups = placed.len() as u32;
        Candidate {
            waste: 1.0 - f64::from(ups) * self.blank.area / (sheet.w * sheet.h),
            sheet: sheet.clone(),
            turned: self.turned,
            pattern: self.pattern,
            gap_x: self.gap.0,
            gap_y: self.gap.1,
            rows,
            cols,
            placed,
            ups,
        }
    }
    /// Every number of columns that a cut of the roll can hold, each cut as short as it goes.
    fn on_roll(&self, sheet: &Sheet) -> Vec<Candidate> {
        let mut out: Vec<Candidate> = Vec::new();
        let mut long = longest(sheet);
        while out.len() < 80 {
            let found = self.on_sheet(&long, None);
            if found.ups == 0 {
                break;
            }
            let cut = cut_to(&long, needed(&found, self.blank));
            let c = self.on_sheet(&cut, None);
            // Rounding never costs a box.
            let c = if c.ups >= found.ups { c } else { found };
            let w = c.sheet.w;
            if out.last().is_some_and(|l| l.ups == c.ups) {
                out.pop();
            }
            out.push(c);
            // A little shorter, and one column less fits.
            let next = cut_to(&long, w - 1.0);
            if next.w >= long.w {
                break;
            }
            long = next;
        }
        out
    }
    /// The layout stands on the gripper margin and in the middle of the sheet's width.
    fn put(&self, g: &Grid, along: u32, across: u32, sheet: &Sheet) -> Vec<Placed> {
        let room = g.room(along, across);
        let (min_x, min_y) = self.swap(room.min.x, room.min.y);
        let (w, _) = self.swap(room.w(), room.h());
        let corner = pt(sheet.margins[1] + (sheet.inner_w() - w) * 0.5 - min_x, sheet.margins[0] - min_y);
        let (sx, sy) = self.swap(g.size.x, g.size.y);
        let back = Xf { e: sx, f: sy, ..quarter(2) };
        let mut out = Vec::new();
        for j in 0..across {
            for i in 0..along {
                let p = g.place(i, j);
                let (x, y) = self.swap(p.x, p.y);
                let turned_back = g.cell.len() == 2 && i % 2 == 1;
                let base = if turned_back { self.home.then(back) } else { self.home };
                out.push(Placed { source: self.blank.id, place: base.then(Xf::translate(corner + pt(x, y))) });
            }
        }
        out
    }
}

/// Repeats the pattern. `counts` None fills the sheet, Some((rows, cols)) uses these numbers
/// even when it doesn't fit.
pub fn array(b: &Blank, sheet: &Sheet, gap: (f64, f64), pattern: Pattern, turned: bool, counts: Option<(u32, u32)>) -> Candidate {
    let plan = Plan::new(b, gap, pattern, turned);
    match (sheet.roll, counts) {
        (None, _) => plan.on_sheet(sheet, counts),
        (Some(_), None) => plan.on_roll(sheet).into_iter().min_by(|a, b| a.waste.total_cmp(&b.waste)).unwrap_or_else(|| plan.on_sheet(&longest(sheet), None)),
        (Some(_), Some(_)) => {
            let long = longest(sheet);
            let c = plan.on_sheet(&long, counts);
            plan.on_sheet(&cut_to(&long, needed(&c, b)), counts)
        }
    }
}

/// A sheet of a roll before anyone knows where it is cut.
fn longest(s: &Sheet) -> Sheet {
    s.roll.map_or_else(|| s.clone(), |r| Sheet { w: r.longest.max(r.shortest), ..s.clone() })
}

/// The same roll, cut at `w` or the next length that the machine can cut. Whole millimetres.
fn cut_to(s: &Sheet, w: f64) -> Sheet {
    let r = s.roll.expect("only rolls are cut");
    Sheet { w: (w - 1e-6).ceil().clamp(r.shortest.min(r.longest), r.longest), ..s.clone() }
}

/// Cuts a roll right after its last box. A sheet stays as it is.
pub fn trimmed(sheet: &Sheet, placed: &[Placed], blanks: &[Blank]) -> Sheet {
    if sheet.roll.is_none() || placed.is_empty() {
        return sheet.clone();
    }
    let boxes = placed.iter().filter_map(|p| Some((blanks.iter().find(|b| b.id == p.source)?, p)));
    let end = boxes.flat_map(|(b, p)| b.outlines.iter().map(move |o| BBox::of(move_poly(o, &p.place)).max.x)).fold(0.0, f64::max);
    cut_to(sheet, end + sheet.margins[3])
}

/// Fits the boxes on sheets. When one cut of a roll holds them all, it gets as short as it can be.
pub fn nest_on(blanks: &[Blank], wanted: &[(DrawingId, u32)], sheet: &Sheet, gap: f64, turns: bool, stop: &AtomicBool) -> (Nested, Sheet) {
    let long = longest(sheet);
    let mut best = nest(blanks, wanted, &long, gap, turns, stop);
    if sheet.roll.is_none() || best.sheets.len() != 1 {
        return (best, long);
    }
    let mut cut = trimmed(&long, &best.sheets[0], blanks);
    let mut low = sheet.roll.map_or(0.0, |r| r.shortest);
    while cut.w - low > 2.0 && !stop.load(std::sync::atomic::Ordering::Relaxed) {
        let half = cut_to(&long, (low + cut.w) / 2.0);
        let n = nest(blanks, wanted, &half, gap, turns, stop);
        if n.sheets.len() == 1 && n.left_out.len() == best.left_out.len() {
            cut = trimmed(&half, &n.sheets[0], blanks);
            best = n;
        } else {
            low = half.w;
        }
    }
    (best, cut)
}

/// The sheets that a machine takes. A roll is slit into every number of lanes that it takes.
pub fn for_machine(sheets: Vec<Sheet>, machine: Option<&Machine>) -> Vec<Sheet> {
    let Some(m) = machine else { return sheets };
    let mut out = Vec::new();
    for s in sheets {
        let Some(r) = s.roll else {
            out.extend(Some(s).filter(|s| m.refuses(s).is_none()));
            continue;
        };
        let roll = Roll { shortest: r.shortest.max(m.least[0]), longest: r.longest.min(m.most[0]), ..r };
        for lanes in 1..=12 {
            let name = if lanes == 1 { s.name.clone() } else { format!("{}, {lanes} lanes", s.name) };
            let lane = Sheet::from_roll(&name, Roll { lanes, ..roll }, s.margins);
            if roll.shortest <= roll.longest && m.refuses(&lane).is_none() {
                out.push(lane);
            }
        }
    }
    out
}

/// How long a sheet has to be for the boxes on it.
fn needed(c: &Candidate, b: &Blank) -> f64 {
    let all: Vec<Poly> = c.placed.iter().flat_map(|p| b.outlines.iter().map(|o| move_poly(o, &p.place))).collect();
    shape_box(&all).w().max(0.0) + c.sheet.margins[1] + c.sheet.margins[3]
}

/// All sheets, patterns and both directions, least waste first. Runs on several threads.
pub fn automatic(b: &Blank, sheets: &[Sheet], gap: (f64, f64), allow_turn: bool) -> Vec<Candidate> {
    let mut ways = Vec::new();
    for pattern in Pattern::ALL {
        ways.push((pattern, false));
        if allow_turn {
            ways.push((pattern, true));
        }
    }
    let mut out: Vec<Candidate> = ways
        .par_iter()
        .flat_map(|&(pattern, turned)| {
            let plan = Plan::new(b, gap, pattern, turned);
            let on = |s: &Sheet| if s.roll.is_some() { plan.on_roll(s) } else { vec![plan.on_sheet(s, None)] };
            sheets.par_iter().flat_map_iter(on).filter(|c| c.ups > 0).collect::<Vec<_>>()
        })
        .collect();
    // Equal waste keeps the order above, so the simplest pattern comes first.
    out.sort_by(|a, b| (a.waste * 1e6).round().total_cmp(&(b.waste * 1e6).round()));
    out
}

/// Most boxes on a sheet, and the least waste on a roll, where more boxes only make a longer sheet.
pub fn better(a: &Candidate, b: &Candidate) -> std::cmp::Ordering {
    let ups = if a.sheet.roll.is_some() { std::cmp::Ordering::Equal } else { a.ups.cmp(&b.ups) };
    ups.then(b.waste.total_cmp(&a.waste))
}

/// Puts the boxes on the sheet again and says in words what went wrong.
pub fn refill(layout: &mut Layout, blanks: &[Blank]) -> Vec<String> {
    let mut problems = Vec::new();
    match &mut layout.method {
        Method::Manual => {}
        Method::Array { pattern, turned, rows, cols, fit } => {
            let Some(b) = blanks.iter().find(|b| b.id == layout.source) else {
                layout.placed.clear();
                return vec!["The box of this layout is missing".into()];
            };
            let counts = (!*fit).then_some((*rows, *cols));
            let c = array(b, &layout.sheet, (layout.gap_x, layout.gap_y), *pattern, *turned, counts);
            if c.ups == 0 {
                problems.push(format!("The box ({:.0} x {:.0} mm) doesn't fit on this sheet", b.bbox.w(), b.bbox.h()));
            }
            if *fit {
                (*rows, *cols) = (c.rows, c.cols);
            } else {
                problems.extend(too_big(&c, b));
            }
            layout.sheet = c.sheet;
            layout.placed = c.placed;
        }
        Method::Nest { wanted, turns } => {
            let gap = layout.gap_x.max(layout.gap_y);
            let (n, sheet) = nest_on(blanks, wanted, &layout.sheet, gap, *turns, &AtomicBool::new(false));
            layout.sheet = sheet;
            let asked: u32 = wanted.iter().map(|w| w.1).sum();
            let missing: u32 = n.left_out.iter().map(|l| l.1).sum();
            if missing > 0 {
                problems.push(format!("{missing} of {asked} boxes are too big for this sheet or have no drawing"));
            }
            if n.sheets.len() > 1 {
                problems.push(format!("All the boxes need {} sheets. This one holds {}", n.sheets.len(), n.sheets[0].len()));
            }
            layout.placed = n.sheets.into_iter().next().unwrap_or_default();
        }
    }
    problems
}

fn too_big(c: &Candidate, b: &Blank) -> Option<String> {
    let all: Vec<Poly> = c.placed.iter().flat_map(|p| b.outlines.iter().map(|o| move_poly(o, &p.place))).collect();
    let (room, s) = (shape_box(&all), &c.sheet);
    (room.w() > s.inner_w() + 1e-3 || room.h() > s.inner_h() + 1e-3).then(|| {
        let (w, h) = (room.w(), room.h());
        let space = format!("{:.1} x {:.1} mm", s.inner_w(), s.inner_h());
        format!("{} x {} boxes need {w:.1} x {h:.1} mm, but the sheet has room for {space}", c.rows, c.cols)
    })
}

/// Something wrong on a sheet and the boxes it is about.
#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    pub at: Vec<usize>,
    pub text: String,
}

/// Boxes that share less board than this (mm²) only touch, as they do with a common knife.
const TOUCHING: f64 = 0.5;

/// Boxes that overlap or leave the printable area.
pub fn check(layout: &Layout, blanks: &[Blank]) -> Vec<Trouble> {
    let s = &layout.sheet;
    let inner = BBox { min: pt(s.margins[1], s.margins[0]), max: pt(s.w - s.margins[3], s.h - s.margins[2]) }.grow(0.01);
    let shapes: Vec<Vec<Region>> = layout
        .placed
        .iter()
        .map(|p| {
            let outlines = blanks.iter().find(|b| b.id == p.source).map(|b| b.outlines.as_slice()).unwrap_or_default();
            outlines.iter().map(|o| solid(move_poly(o, &p.place))).collect()
        })
        .collect();
    let boxes: Vec<BBox> = shapes.iter().map(|r| BBox::of(r.iter().flat_map(|r| r.outer.iter().copied()))).collect();
    let mut out = Vec::new();
    for (i, b) in boxes.iter().enumerate() {
        if b.is_empty() {
            out.push(Trouble { at: vec![i], text: format!("Box {} has no drawing", i + 1) });
        } else if !inner.contains_box(b) {
            out.push(Trouble { at: vec![i], text: format!("Box {} is outside the printable area", i + 1) });
        }
    }
    let all_pairs = (0..boxes.len()).flat_map(|i| (i + 1..boxes.len()).map(move |j| (i, j)));
    let pairs: Vec<(usize, usize)> = all_pairs.filter(|&(i, j)| boxes[i].touches(&boxes[j])).collect();
    out.par_extend(pairs.par_iter().filter_map(|&(i, j)| {
        let shared: f64 = poly::intersection(&shapes[i], &shapes[j]).iter().map(Region::area).sum();
        (shared > TOUCHING).then(|| Trouble { at: vec![i, j], text: format!("Boxes {} and {} overlap", i + 1, j + 1) })
    }));
    out
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub ups: usize,
    /// Areas in mm².
    pub used_area: f64,
    pub sheet_area: f64,
    pub waste: f64,
    /// Sheets for the whole run.
    pub sheets: u32,
    /// Metres of the roll for the whole run, when there is one.
    pub roll: Option<f64>,
    /// Lengths on one sheet. A cut that two boxes share counts once.
    pub cut_len: f64,
    pub crease_len: f64,
}

pub fn stats(layout: &Layout, blanks: &[Blank]) -> Stats {
    let of = |p: &Placed| blanks.iter().find(|b| b.id == p.source);
    let ups = layout.placed.len();
    let used_area: f64 = layout.placed.iter().filter_map(of).map(|b| b.area).sum();
    let sheet_area = layout.sheet.w * layout.sheet.h;
    // The lengths of the blanks are right for their styles; only shared lines have to go.
    let total = |f: fn(&Blank) -> f64| layout.placed.iter().filter_map(of).map(f).sum::<f64>();
    let twice = shared_lengths(layout, blanks);
    let sheets = if ups > 0 { layout.run.div_ceil(ups as u32) } else { 0 };
    Stats {
        roll: layout.sheet.roll.map(|r| f64::from(sheets.div_ceil(r.lanes.max(1))) * layout.sheet.w / 1000.0),
        ups,
        used_area,
        sheet_area,
        waste: if sheet_area > 0.0 { 1.0 - used_area / sheet_area } else { 0.0 },
        sheets,
        cut_len: total(|b| b.cut_len) - twice,
        crease_len: total(|b| b.crease_len),
    }
}

/// Length of cuts that two boxes have in common.
fn shared_lengths(layout: &Layout, blanks: &[Blank]) -> f64 {
    // Only the outside of a box can touch another one, so the outlines say enough.
    let project = Project::default();
    let outline = |p: &Poly| -> Vec<Object> {
        let sides = (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()]));
        // The short sides are pieces of rounded corners, and those don't fit on each other.
        sides.filter(|(a, b)| a.dist(*b) > 2.0).map(|(a, b)| Object::curve(style::CUTTING, Curve::line(a, b))).collect()
    };
    let mut lines = Vec::new();
    let mut apart = 0.0;
    for p in &layout.placed {
        let Some(b) = blanks.iter().find(|b| b.id == p.source) else {
            continue;
        };
        for o in &b.outlines {
            let one = outline(&move_poly(o, &p.place));
            apart += crate::blank::lengths(&project, &one)[0];
            lines.extend(one);
        }
    }
    (apart - crate::blank::lengths(&project, &lines)[0]).max(0.0)
}

/// The sheet with its margins and gripper arrow, and every box on it. The second list says
/// which placed box each object belongs to.
pub fn layout_objects(layout: &Layout, blanks: &[Blank]) -> (Vec<Object>, Vec<Option<usize>>) {
    let s = &layout.sheet;
    let mut out = aux_box(style::SHEET, &BBox { min: pt(0.0, 0.0), max: pt(s.w, s.h) });
    if s.margins.iter().any(|m| *m > 0.0) {
        out.extend(aux_box(style::AXES, &BBox { min: pt(s.margins[1], s.margins[0]), max: pt(s.w - s.margins[3], s.h - s.margins[2]) }));
    }
    out.extend(gripper_arrow(s));
    if layout.marks {
        out.extend(print_marks(s));
    }
    let mut owner = vec![None; out.len()];
    for (i, p) in layout.placed.iter().enumerate() {
        let Some(b) = blanks.iter().find(|b| b.id == p.source) else {
            continue;
        };
        out.extend(b.artwork.iter().chain(&b.objects).flat_map(|o| o.transformed(&p.place)));
        owner.resize(out.len(), Some(i));
    }
    number(&mut out);
    (out, owner)
}

/// Crosses that show whether the colours lie on each other, and corners for the trimmer. They
/// stand in the margins, so a side with a narrow margin gets none.
fn print_marks(s: &Sheet) -> Vec<Object> {
    let [bottom, left, top, right] = s.margins;
    let line = |a: P2, b: P2| on_layer(style::MARKS, Layer::Artwork, Geom::Curve(Curve::line(a, b)));
    let mut out = Vec::new();
    for (margin, c) in [(left, pt(left * 0.5, s.h * 0.5)), (right, pt(s.w - right * 0.5, s.h * 0.5)), (top, pt(s.w * 0.5, s.h - top * 0.5))] {
        let r = (margin * 0.45).min(4.0);
        if r >= 1.5 {
            out.extend([line(c - pt(r, 0.0), c + pt(r, 0.0)), line(c - pt(0.0, r), c + pt(0.0, r))]);
            out.push(on_layer(style::MARKS, Layer::Artwork, Geom::Curve(Curve::circle(c, r * 0.6))));
        }
    }
    let (x, y) = ([(left, left, -1.0), (s.w - right, right, 1.0)], [(bottom, bottom, -1.0), (s.h - top, top, 1.0)]);
    for (px, mx, dx) in x {
        for (py, my, dy) in y {
            let (lx, ly) = ((mx * 0.8).min(6.0), (my * 0.8).min(6.0));
            let p = pt(px, py);
            if lx >= 1.5 {
                out.push(line(p + pt(dx * lx * 0.2, 0.0), p + pt(dx * lx, 0.0)));
            }
            if ly >= 1.5 {
                out.push(line(p + pt(0.0, dy * ly * 0.2), p + pt(0.0, dy * ly)));
            }
        }
    }
    out
}

/// Below the sheet, pointing at the edge that the press pulls.
fn gripper_arrow(s: &Sheet) -> Vec<Object> {
    let k = s.w.min(s.h) * 0.04;
    let tip = pt(s.w * 0.5, -k * 0.2);
    let line = |a: P2, b: P2| aux_line(style::ANNOTATION, tip + a * k, tip + b * k);
    vec![
        line(pt(0.0, 0.0), pt(0.0, -1.0)),
        line(pt(0.0, 0.0), pt(-0.25, -0.4)),
        line(pt(0.0, 0.0), pt(0.25, -0.4)),
        note(tip + pt(0.5, -1.0) * k, k * 0.5, "Gripper"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assert_clean, closest, cut_shape, design, sheet};
    use tayya_library::sheets;

    fn layout_of(c: &Candidate, source: u32) -> Layout {
        let method = Method::Array { pattern: c.pattern, turned: c.turned, rows: c.rows, cols: c.cols, fit: true };
        Layout { sheet: c.sheet.clone(), gap_x: c.gap_x, gap_y: c.gap_y, method, source, placed: c.placed.clone(), run: 1000, marks: false }
    }

    #[test]
    fn plain_rectangles_fill_the_sheet_exactly() {
        let b = cut_shape(1, &[(0.0, 0.0), (100.0, 0.0), (100.0, 50.0), (0.0, 50.0)]);
        let c = array(&b, &sheet(1000.0, 500.0, 0.0), (0.0, 0.0), Pattern::Straight, false, None);
        assert_eq!((c.cols, c.rows, c.ups), (10, 10, 100));
        assert!(c.waste.abs() < 1e-9);
        // With 5 mm between them 9 columns take 940 mm and 9 rows take 490 mm.
        let c = array(&b, &sheet(1000.0, 500.0, 0.0), (5.0, 5.0), Pattern::Straight, false, None);
        assert_eq!((c.cols, c.rows), (9, 9));
        assert!((c.waste - (1.0 - 81.0 * 5000.0 / 500_000.0)).abs() < 1e-9);
        assert!((closest(&c.placed, &[b]) - 5.0).abs() < 1e-6);
    }

    fn roll(width: f64, shortest: f64, longest: f64) -> Sheet {
        Sheet::from_roll("Roll", Roll { width, shortest, longest, lanes: 1 }, [0.0; 4])
    }

    #[test]
    fn a_roll_is_cut_right_after_the_boxes() {
        let b = cut_shape(1, &[(0.0, 0.0), (130.0, 0.0), (130.0, 50.0), (0.0, 50.0)]);
        // Seven columns take 910 of the 1000 mm, and nothing is left over.
        let c = array(&b, &roll(500.0, 300.0, 1000.0), (0.0, 0.0), Pattern::Straight, false, None);
        assert!(c.sheet.w % 130.0 < 1e-6 && c.waste.abs() < 1e-9 && c.ups as f64 == c.sheet.w / 13.0, "{} {}", c.sheet.w, c.ups);
        // Every number of columns between the shortest and the longest cut.
        let all = automatic(&b, &[roll(500.0, 300.0, 1000.0)], (0.0, 0.0), false);
        let mut cuts: Vec<f64> = all.iter().filter(|c| c.pattern == Pattern::Straight).map(|c| c.sheet.w).collect();
        cuts.sort_by(f64::total_cmp);
        assert_eq!(cuts, [300.0, 390.0, 520.0, 650.0, 780.0, 910.0]);
        // A fixed number of columns, and what the whole job takes.
        let c = array(&b, &roll(500.0, 300.0, 1000.0), (0.0, 0.0), Pattern::Straight, false, Some((10, 3)));
        assert_eq!((c.sheet.w, c.ups), (390.0, 30));
        let l = Layout { run: 3000, ..layout_of(&c, 1) };
        assert_eq!(stats(&l, std::slice::from_ref(&b)).roll, Some(39.0));
        // After a change it finds its length again, also when it is nested.
        let mut l = Layout { method: Method::Nest { wanted: vec![(1, 20)], turns: false }, ..l };
        assert!(refill(&mut l, std::slice::from_ref(&b)).is_empty());
        assert_eq!((l.placed.len(), l.sheet.w), (20, 300.0));
        assert!(check(&l, &[b]).is_empty());
    }

    #[test]
    fn a_machine_leaves_out_what_it_cant_take() {
        let m = tayya_library::machines().into_iter().find(|m| m.name == "Press 530 x 740").unwrap();
        let fits = for_machine(tayya_library::sheets(), Some(&m));
        assert!(fits.iter().any(|s| s.name == "500 x 700") && fits.iter().all(|s| s.w <= 740.0 && s.h <= 530.0));
        // A wide roll is slit until it fits, and cut where the machine likes it.
        let wide = for_machine(vec![roll(1200.0, 200.0, 2000.0)], Some(&m));
        assert_eq!(wide.iter().map(|s| s.h).collect::<Vec<_>>(), [400.0, 300.0, 240.0]);
        assert!(wide.iter().all(|s| s.roll.is_some_and(|r| r.longest == 740.0 && r.shortest == 297.0)));
        assert!(m.refuses(&sheet(800.0, 500.0, 0.0)).unwrap().contains("too big"));
        assert!(m.refuses(&sheet(250.0, 300.0, 0.0)).unwrap().contains("too small"));
    }

    #[test]
    fn l_shapes_interlock_upside_down() {
        // Two of these make a 130 x 100 block when one is turned.
        let l = cut_shape(1, &[(0.0, 0.0), (100.0, 0.0), (100.0, 30.0), (30.0, 30.0), (30.0, 100.0), (0.0, 100.0)]);
        let s = sheet(260.0, 200.0, 0.0);
        assert!(array(&l, &s, (0.0, 0.0), Pattern::Straight, false, None).ups <= 4);
        // Two rows is the same arrangement lying the other way.
        for (p, s) in [(Pattern::TwoColumns, s), (Pattern::TwoRows, sheet(200.0, 260.0, 0.0))] {
            let c = array(&l, &s, (0.0, 0.0), p, false, None);
            assert_clean(&c.placed, std::slice::from_ref(&l), &s, p.label());
            assert!(c.ups >= 5, "{p:?} {}", c.ups);
        }
    }

    #[test]
    fn library_designs_never_overlap_and_keep_their_gap() {
        let s = sheets().into_iter().find(|s| s.name == "700 x 1000").unwrap();
        for code in ["A20.20.03.01", "A20.20.03.03", "A55.20.01.03", "A60.20.00.03", "A50.50.03.03", "FEFCO 0300", "D10.10.00.00"] {
            let (_, b) = design(code);
            for gap in [0.0, 4.0] {
                let mut all = automatic(&b, std::slice::from_ref(&s), (gap, gap), true);
                assert!(!all.is_empty(), "{code} doesn't fit");
                assert!(all.windows(2).all(|w| w[0].waste <= w[1].waste + 1e-6));
                all.truncate(4);
                for c in &all {
                    let what = format!("{code} {:?} turned {} gap {gap}", c.pattern, c.turned);
                    assert_eq!(c.ups, c.rows * c.cols);
                    assert_clean(&c.placed, std::slice::from_ref(&b), &s, &what);
                    if c.ups > 1 {
                        assert!(closest(&c.placed, std::slice::from_ref(&b)) > gap - 0.05, "{what}");
                    }
                    assert!(check(&layout_of(c, b.id), std::slice::from_ref(&b)).is_empty(), "{what}");
                }
            }
        }
    }

    #[test]
    fn interlocking_beats_boxes_around_the_blanks() {
        let s = sheets().into_iter().find(|s| s.name == "700 x 1000").unwrap();
        for code in ["A20.20.03.01", "A20.20.03.03", "A55.20.01.03", "A60.20.00.03", "FEFCO 0201", "D10.10.04.00"] {
            let (_, b) = design(code);
            let fit = |w: f64, h: f64| ((s.inner_w() + 4.0) / (w + 4.0)).floor() * ((s.inner_h() + 4.0) / (h + 4.0)).floor();
            let plain = fit(b.bbox.w(), b.bbox.h()).max(fit(b.bbox.h(), b.bbox.w()));
            let all = automatic(&b, std::slice::from_ref(&s), (4.0, 4.0), true);
            let Some(best) = all.first() else { continue };
            println!("{code}: {} ups, waste {:.1}% ({} plain), {:?} turned {}", best.ups, best.waste * 100.0, plain, best.pattern, best.turned);
            assert!(f64::from(best.ups) >= plain);
        }
    }

    #[test]
    fn fixed_counts_are_used_even_when_too_big() {
        let b = cut_shape(1, &[(0.0, 0.0), (100.0, 0.0), (100.0, 50.0), (0.0, 50.0)]);
        let c = array(&b, &sheet(300.0, 300.0, 10.0), (0.0, 0.0), Pattern::Straight, false, Some((2, 4)));
        assert_eq!((c.rows, c.cols, c.ups), (2, 4, 8));
        let mut l = layout_of(&c, 1);
        l.method = Method::Array { pattern: Pattern::Straight, turned: false, rows: 2, cols: 4, fit: false };
        let p = refill(&mut l, std::slice::from_ref(&b));
        assert_eq!(p.len(), 1);
        assert!(p[0].contains("400.0 x 100.0"), "{}", p[0]);
        // The outer columns stick out on both sides.
        assert_eq!(check(&l, &[b]).len(), 4);
    }

    #[test]
    fn overlaps_are_found_by_number() {
        let b = cut_shape(7, &[(0.0, 0.0), (100.0, 0.0), (100.0, 50.0), (0.0, 50.0)]);
        let at = |x: f64, y: f64| Placed { source: 7, place: Xf::translate(pt(x, y)) };
        let method = Method::Manual;
        let l = Layout {
            sheet: sheet(500.0, 500.0, 5.0),
            gap_x: 0.0,
            gap_y: 0.0,
            method,
            source: 7,
            placed: vec![at(10.0, 10.0), at(110.0, 10.0), at(200.0, 40.0)],
            run: 10,
            marks: true,
        };
        let t = check(&l, std::slice::from_ref(&b));
        assert_eq!(t.len(), 1);
        assert_eq!((t[0].at.clone(), t[0].text.as_str()), (vec![1, 2], "Boxes 2 and 3 overlap"));
        // The first two share a 50 mm cut.
        let s = stats(&l, &[b]);
        assert!((s.cut_len - 850.0).abs() < 1e-6, "{}", s.cut_len);
        assert_eq!((s.ups, s.sheets), (3, 4));
    }

    #[test]
    fn drawing_a_layout_keeps_track_of_owners() {
        let (_, b) = design("A20.20.03.01");
        let c = &automatic(&b, &sheets()[4..5], (3.0, 3.0), true)[0];
        let (o, owner) = layout_objects(&layout_of(c, b.id), std::slice::from_ref(&b));
        assert_eq!(o.len(), owner.len());
        assert!(o.iter().enumerate().all(|(i, o)| o.id == i as u64 + 1));
        for i in 0..c.placed.len() {
            assert_eq!(owner.iter().filter(|w| **w == Some(i)).count(), b.objects.len());
        }
        assert_eq!(crate::shape::sheet_box(&o).unwrap().max, pt(1000.0, 700.0));
    }
}
