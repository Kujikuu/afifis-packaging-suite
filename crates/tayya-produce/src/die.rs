//! The dieboard: which rules go into it, where they are bridged, and everything around them.

use crate::lines::{join, Rule};
use crate::parts::{parts, Part};
use crate::shape::{around, at_length, aux_box, aux_line, number, on_layer, sheet_box, solid, take_away, without_holes};
use rayon::prelude::*;
use tayya_geom::poly::{self, Region};
use tayya_geom::{pt, BBox, Curve, Xf, P2};
use tayya_model::style;
use tayya_model::{AutoNicks, Dieboard, Geom, Layer, Object, Process, Project, Rotary, StyleId};

/// All rules of one style, for ordering steel.
#[derive(Clone, Debug, PartialEq)]
pub struct RuleLine {
    pub style: StyleId,
    pub name: String,
    pub pt: f64,
    pub count: usize,
    /// Steel to buy in mm. A rule runs over its bridges, so they are not taken off.
    pub len: f64,
    /// The part of it that is bent around the cylinder of a rotary die.
    pub bent: f64,
}

#[derive(Clone, Debug, Default)]
pub struct DieWork {
    pub objects: Vec<Object>,
    pub bridges: Vec<P2>,
    pub nicks: Vec<P2>,
    pub rules: Vec<RuleLine>,
    /// mm² of ejection rubber.
    pub rubber_area: f64,
    pub problems: Vec<String>,
    /// Worth knowing, and nothing is wrong.
    pub notes: Vec<String>,
    /// Where two rules stand so close that hardly any wood is left between them.
    pub tight: Vec<Tight>,
}

/// Two rules side by side.
#[derive(Clone, Debug)]
pub struct Tight {
    /// The stretch of one of them.
    pub line: Vec<P2>,
    /// Smallest distance to the other one, in mm.
    pub gap: f64,
}

/// Bridges stay this far from corners and crossings, or the wood there breaks out.
const CLEAR: f64 = 8.0;
/// A bridge or nick that was set by hand belongs to a rule within this distance.
const REACH: f64 = 25.0;
/// Room between a cutting rule and its rubber.
const RUBBER_GAP: f64 = 1.5;
/// Rubber strips narrower than this can't be glued down.
const RUBBER_MIN: f64 = 2.0;
/// Waste pieces along the edge of the sheet are at least this long.
const KNIFE_STEP: f64 = 100.0;
/// A shorter rule gets no nick of its own.
const NICK_MIN: f64 = 40.0;
const CHASE_HOLE: f64 = 8.5;
/// From the edge of the board to the middle of a chase hole.
const HOLE_INSET: f64 = 15.0;

/// Wood thinner than this between two rules breaks out, in mm.
const THIN_WOOD: f64 = 3.0;

/// The rules of a die as the sheet lies flat, and the bridges of each one.
pub(crate) fn standing(project: &Project, die: &Dieboard, lines: &[Object]) -> (Vec<Rule>, Vec<Vec<f64>>) {
    let mut rules = join(project, lines, Process::is_structural);
    if rules.is_empty() {
        return (vec![], vec![]);
    }
    if die.stripping_knives {
        let found = rules.iter().fold(BBox::EMPTY, |b, r| b.union(r.curve.bbox()));
        let on_sheet = sheet_box(lines);
        let more = knives(project, lines, &rules, &on_sheet.unwrap_or_else(|| found.grow(10.0)), on_sheet.is_some());
        rules.extend(more);
    }
    let bridges = place_bridges(&rules, die, &mut vec![]);
    (rules, bridges)
}

/// `lines` are the objects of a layout, or of a single box.
pub fn dieboard(project: &Project, die: &Dieboard, lines: &[Object]) -> DieWork {
    let mut out = DieWork::default();
    let mut rules = join(project, lines, Process::is_structural);
    if rules.is_empty() {
        out.problems.push("There are no cutting or creasing lines to make a die from".into());
        return out;
    }
    let found = rules.iter().fold(BBox::EMPTY, |b, r| b.union(r.curve.bbox()));
    let on_sheet = sheet_box(lines);
    let sheet = on_sheet.unwrap_or_else(|| found.grow(10.0));
    if die.stripping_knives {
        rules.extend(knives(project, lines, &rules, &sheet, on_sheet.is_some()));
    }
    // Everything is worked out as the sheet lies flat. A rotary die is made shorter at the end.
    let around = die.rotary.as_ref().map(|r| on_cylinder(r, &sheet));
    let flat = around.as_ref().map(|m| lay_flat(die, &m.inverse()));
    let die = flat.as_ref().unwrap_or(die);
    let bridges = place_bridges(&rules, die, &mut out.problems);
    for (r, b) in rules.iter().zip(&bridges) {
        out.bridges.extend(b.iter().map(|s| r.curve.at(at_length(&r.curve, *s))));
        let pieces = without_gaps(&r.curve, b, die.bridge_width);
        out.objects.extend(pieces.into_iter().map(|c| on_layer(r.style, Layer::Structural, Geom::Curve(c))));
    }
    out.tight = tight(&rules, &parts(project, lines).boxes);
    out.rules = rule_list(project, &rules, die.rotary.as_ref());
    add_nicks(project, die, lines, &rules, &bridges, &mut out);
    if die.rotary.is_none() {
        add_board(die, &sheet, &found, &rules, &mut out);
    }
    if die.rubber {
        let strips = rubber(project, &rules, die.rubber_width);
        out.rubber_area = strips.iter().map(Region::area).sum();
        let hatch = |r: Region| Geom::Hatch { outline: r.outer, angle_deg: 45.0, spacing: 2.5 };
        out.objects.extend(strips.into_iter().map(|r| on_layer(style::ANNOTATION, Layer::Auxiliary, hatch(r))));
    }
    if let (Some(r), Some(m)) = (&die.rotary, around) {
        out.objects = out.objects.iter().flat_map(|o| bend(o, &m)).collect();
        let near = out.tight.iter_mut().flat_map(|t| &mut t.line);
        out.bridges.iter_mut().chain(&mut out.nicks).chain(near).for_each(|p| *p = m.apply(*p));
        add_shells(r, die.center_line, &sheet, &found, &rules, &m, &mut out);
    }
    number(&mut out.objects);
    out
}

/// Finds rules that run beside each other with too little wood between them. Rules that meet in a
/// corner come close there too, so nothing is looked at near an end. The narrow slots between the
/// flaps of one box belong to its design, and die makers have their ways for them.
fn tight(rules: &[Rule], whole: &[Part]) -> Vec<Tight> {
    let owner = |p: P2| whole.iter().position(|b| poly::contains(&b.region.outer, p));
    // Each rule has its box on the side away from the other rule.
    let one_box = |p: P2, q: P2| {
        let away = (p - q).unit() * 0.05;
        owner(p + away).is_some_and(|b| owner(q - away) == Some(b))
    };
    let boxes: Vec<BBox> = rules.iter().map(|r| r.curve.bbox()).collect();
    let mut out: Vec<Tight> = rules
        .par_iter()
        .enumerate()
        .flat_map_iter(|(i, r)| {
            let near: Vec<usize> = (0..i).filter(|j| boxes[*j].touches(&boxes[i].grow(THIN_WOOD))).collect();
            let len = r.curve.len();
            let steps = ((len / 2.0).ceil() as usize).clamp(1, 4000);
            let points: Vec<P2> =
                (0..=steps).map(|k| len * k as f64 / steps as f64).filter(|s| *s > 5.0 && *s < len - 5.0).map(|s| r.curve.at(at_length(&r.curve, s))).collect();
            near.into_iter()
                .flat_map(move |j| {
                    let other = &rules[j].curve;
                    let ends = [other.start(), other.end()];
                    let mut runs: Vec<Tight> = Vec::new();
                    let mut open = false;
                    for p in &points {
                        let (t, d) = other.nearest(*p);
                        let on = d > 0.2
                            && d < THIN_WOOD - 1e-6
                            && ends.iter().all(|e| other.at(t).dist(*e) > 5.0 || other.is_closed())
                            && !one_box(*p, other.at(t));
                        if on && !open {
                            runs.push(Tight { line: vec![], gap: d });
                        }
                        open = on;
                        if let (true, Some(l)) = (on, runs.last_mut()) {
                            l.line.push(*p);
                            l.gap = l.gap.min(d);
                        }
                    }
                    runs.retain(|t| t.line.len() > 2);
                    runs
                })
                .collect::<Vec<_>>()
        })
        .collect();
    out.sort_by(|a, b| a.gap.total_cmp(&b.gap));
    out
}

// ---------------------------------------------------------------- rotary

/// Makes the sheet shorter around the cylinder. Its middle stays where it is.
fn on_cylinder(r: &Rotary, sheet: &BBox) -> Xf {
    let (c, k) = (sheet.center(), r.shrink());
    let (x, y) = if r.turned { (k, 1.0) } else { (1.0, k) };
    Xf { a: x, b: 0.0, c: 0.0, d: y, e: c.x * (1.0 - x), f: c.y * (1.0 - y) }
}

/// Bridges and nicks were set by hand on the wood, and are looked up on the flat sheet.
fn lay_flat(die: &Dieboard, m: &Xf) -> Dieboard {
    let mut d = die.clone();
    let places = d.extra_bridges.iter_mut().chain(&mut d.no_bridges).chain(&mut d.no_nicks);
    places.chain(d.nicks.iter_mut().map(|n| &mut n.at)).for_each(|p| *p = m.apply(*p));
    d
}

fn bend(o: &Object, m: &Xf) -> Vec<Object> {
    let with = |geom| Object { geom, ..o.clone() };
    match &o.geom {
        Geom::Curve(c) => c.transform_any(m).into_iter().map(|c| with(Geom::Curve(c))).collect(),
        Geom::Hatch { outline, angle_deg, spacing } => {
            let outline = outline.iter().map(|p| m.apply(*p)).collect();
            vec![with(Geom::Hatch { outline, angle_deg: *angle_deg, spacing: *spacing })]
        }
        _ => vec![o.clone()],
    }
}

/// The outside of the wood rolled out flat: the edges of the shells, and the bolt holes.
fn add_shells(r: &Rotary, center_line: bool, sheet: &BBox, found: &BBox, rules: &[Rule], m: &Xf, out: &mut DieWork) {
    let c = sheet.center();
    let (half, around) = (r.across * 0.5, r.around());
    // A place across the cylinder and a place around it, both from the middle.
    let at = |x: f64, y: f64| if r.turned { c + pt(y, x) } else { c + pt(x, y) };
    let (wide, long) = if r.turned { (found.h(), found.w()) } else { (found.w(), found.h()) };
    if wide > r.across + 0.01 {
        out.problems.push(format!("The layout is {wide:.0} mm across, and the cylinder has room for {:.0} mm", r.across));
    }
    if long > r.turn + 0.01 {
        out.problems.push(format!("The layout is {long:.0} mm long, and one turn of the cylinder is {:.0} mm", r.turn));
    }
    let shells = r.shells.max(1);
    let shell = around / f64::from(shells);
    // How far each rule reaches around the cylinder.
    let spans: Vec<(f64, f64)> = rules
        .iter()
        .map(|k| {
            let b = k.curve.bbox();
            let (lo, hi) = (m.apply(b.min) - c, m.apply(b.max) - c);
            let (lo, hi) = if r.turned { (lo.x, hi.x) } else { (lo.y, hi.y) };
            (lo + around * 0.5, hi + around * 0.5)
        })
        .collect();
    // From the first joint before a rule to its ends.
    let from_joint = |s: &(f64, f64), first: f64| {
        let lo = (s.0 - first).rem_euclid(shell);
        (lo, lo + s.1 - s.0)
    };
    // Rules that lie along a joint have no wood to stand in. Those that only cross it are fine.
    let lies = |s: &(f64, f64), first: f64| s.1 - s.0 < CLEAR && (from_joint(s, first).0 < CLEAR || from_joint(s, first).1 > shell - CLEAR);
    let on_joint = |first: f64| spans.iter().filter(|s| lies(s, first)).count();
    let crossing = |first: f64| spans.iter().filter(|s| from_joint(s, first).1 > shell).count();
    let tries = (0..(shell / 5.0) as i32).map(|i| f64::from(i) * 5.0);
    let best = || tries.min_by_key(|t| (on_joint(*t), crossing(*t))).unwrap_or(0.0);
    let first = r.joint.map_or_else(best, |j| j.rem_euclid(shell));
    let n = on_joint(first);
    if n > 0 {
        out.problems.push(format!("{n} rules lie along the joint between two shells, and have no wood to stand in"));
    }
    for i in 0..shells {
        let y = first + shell * f64::from(i) - around * 0.5;
        out.objects.push(aux_line(style::SHEET, at(-half, y), at(half, y)));
    }
    let ends = if first == 0.0 { style::SHEET } else { style::AXES };
    out.objects.push(aux_line(ends, at(-half, around * 0.5), at(half, around * 0.5)));
    if first > 0.0 {
        out.objects.push(aux_line(ends, at(-half, -around * 0.5), at(half, -around * 0.5)));
    }
    for x in [-half, half] {
        out.objects.push(aux_line(style::SHEET, at(x, -around * 0.5), at(x, around * 0.5)));
    }
    let edge = |p: P2| m.apply(p);
    out.objects.extend(aux_box(style::AXES, &BBox::of([edge(sheet.min), edge(sheet.max)])));
    if center_line {
        out.objects.push(aux_line(style::AXES, at(0.0, -around * 0.5), at(0.0, around * 0.5)));
    }
    if r.bolt < 0.1 || r.bolt_step < r.bolt || r.bolts_around == 0 {
        return;
    }
    let bent: Vec<Curve> = rules.iter().flat_map(|k| k.curve.transform_any(m)).collect();
    let (columns, step) = ((r.across / r.bolt_step).floor() as i32, around / f64::from(r.bolts_around));
    let mut blocked = 0;
    for i in 0..columns {
        let x = (f64::from(i) - f64::from(columns - 1) * 0.5) * r.bolt_step;
        for k in 0..r.bolts_around {
            let hole = at(x, (first + step * (f64::from(k) + 0.5)).rem_euclid(around) - around * 0.5);
            let room = BBox::of([hole]).grow(r.bolt * 0.5 + 2.0);
            if bent.iter().any(|b| b.bbox().touches(&room) && b.nearest(hole).1 < r.bolt * 0.5 + 2.0) {
                blocked += 1;
            } else {
                out.objects.push(on_layer(style::SHEET, Layer::Auxiliary, Geom::Curve(Curve::circle(hole, r.bolt * 0.5))));
            }
        }
    }
    if blocked > 0 {
        out.notes.push(format!("{blocked} bolt holes are left out, because a rule stands there"));
    }
}

fn rule_list(project: &Project, rules: &[Rule], rotary: Option<&Rotary>) -> Vec<RuleLine> {
    let mut list: Vec<RuleLine> = Vec::new();
    for r in rules {
        let at = list.iter().position(|l| l.style == r.style).unwrap_or_else(|| {
            let s = project.style(r.style);
            list.push(RuleLine { style: r.style, name: s.name.clone(), pt: s.rule_pt, count: 0, len: 0.0, bent: 0.0 });
            list.len() - 1
        });
        list[at].count += 1;
        list[at].len += r.curve.len();
        // Only a rule that lies along the cylinder stays straight.
        let straight = |c: &Curve, turned: bool| matches!(c, Curve::Line { a, b } if if turned { (a.x - b.x).abs() } else { (a.y - b.y).abs() } < 0.05);
        if rotary.is_some_and(|x| !straight(&r.curve, x.turned)) {
            list[at].bent += r.curve.len();
        }
    }
    list.sort_by_key(|l| l.style);
    list
}

// ---------------------------------------------------------------- bridges

/// For every rule the middles of its bridges, in mm from its start.
fn place_bridges(rules: &[Rule], die: &Dieboard, problems: &mut Vec<String>) -> Vec<Vec<f64>> {
    let w = die.bridge_width.max(0.0);
    let mut out: Vec<Vec<f64>> = (0..rules.len())
        .into_par_iter()
        .map(|i| {
            let len = rules[i].curve.len();
            let count = die.bridge_rules.iter().find(|r| len <= r.up_to).or(die.bridge_rules.last()).map_or(0, |r| r.count);
            if w < 0.01 || count == 0 {
                return vec![];
            }
            spread(len, count as usize, w, &touching(rules, i))
        })
        .collect();
    for p in &die.no_bridges {
        let all = out.iter().enumerate().flat_map(|(i, b)| b.iter().enumerate().map(move |(k, s)| (i, k, *s)));
        let far = |&(i, _, s): &(usize, usize, f64)| rules[i].curve.at(at_length(&rules[i].curve, s)).dist(*p);
        match all.min_by(|a, b| far(a).total_cmp(&far(b))) {
            Some(b) if far(&b) < REACH => {
                out[b.0].remove(b.1);
            }
            _ => problems.push(format!("A bridge was taken away at {:.0}, {:.0}, but there is none near that place any more", p.x, p.y)),
        }
    }
    for p in &die.extra_bridges {
        let nearest = (0..rules.len()).map(|i| (i, rules[i].curve.nearest(*p))).min_by(|a, b| a.1 .1.total_cmp(&b.1 .1));
        let Some((i, (t, d))) = nearest.filter(|n| n.1 .1 < REACH) else {
            problems.push(format!("The added bridge at {:.0}, {:.0} is not near any rule", p.x, p.y));
            continue;
        };
        let c = &rules[i].curve;
        let len = c.len();
        if len < w * 1.5 || d.is_nan() {
            problems.push(format!("The rule at {:.0}, {:.0} is too short for a bridge", p.x, p.y));
            continue;
        }
        let s = c.sub(0.0, t).len().clamp(w * 0.75, len - w * 0.75);
        if out[i].iter().all(|b| (b - s).abs() > w) {
            out[i].push(s);
            out[i].sort_by(f64::total_cmp);
        }
    }
    out
}

/// Places along rule `i` where another rule meets it.
fn touching(rules: &[Rule], i: usize) -> Vec<f64> {
    let c = &rules[i].curve;
    let near = c.bbox().grow(0.1);
    let mut at = Vec::new();
    for (j, o) in rules.iter().enumerate() {
        if i == j || !near.touches(&o.curve.bbox()) {
            continue;
        }
        at.extend(c.intersect(&o.curve).into_iter().map(|h| h.0));
        at.extend([o.curve.start(), o.curve.end()].into_iter().map(|p| c.nearest(p)).filter(|n| n.1 < 0.1).map(|n| n.0));
    }
    let len = c.len();
    at.into_iter().map(|t| if matches!(c, Curve::Bezier { .. }) { c.sub(0.0, t).len() } else { t * len }).collect()
}

/// Spreads `count` bridges evenly and then moves each one away from corners and crossings.
fn spread(len: f64, count: usize, w: f64, crossings: &[f64]) -> Vec<f64> {
    let step = len / count as f64;
    let half = w * 0.5;
    let mut out: Vec<f64> = Vec::new();
    for i in 0..count {
        let ideal = step * (i as f64 + 0.5);
        // How far the edge of the bridge is from the nearest trouble.
        let room = |s: f64| {
            let ends = s.min(len - s) - half;
            let before = out.last().map_or(f64::INFINITY, |b| s - b - w);
            crossings.iter().map(|c| (c - s).abs() - half).fold(ends.min(before), f64::min)
        };
        let tries = (0..=80).flat_map(|k| [1.0, -1.0].map(|side| ideal + side * step * 0.5 * f64::from(k) / 80.0));
        let good = tries.clone().find(|s| room(*s) >= CLEAR);
        // On a crowded rule the roomiest place is the best there is.
        let s = good.or_else(|| tries.max_by(|a, b| room(*a).min(CLEAR).total_cmp(&room(*b).min(CLEAR))));
        if let Some(s) = s.filter(|s| room(*s) > 0.0) {
            out.push(s);
        }
    }
    out
}

/// The curve without the bridges.
fn without_gaps(c: &Curve, bridges: &[f64], w: f64) -> Vec<Curve> {
    let len = c.len();
    let mut out = Vec::new();
    let mut from = 0.0;
    for (lo, hi) in bridges.iter().map(|s| (s - w * 0.5, s + w * 0.5)).chain([(len, len)]) {
        if lo - from > 0.01 {
            let end = if lo >= len { 1.0 } else { at_length(c, lo) };
            out.push(c.sub(at_length(c, from), end));
        }
        from = hi;
    }
    out
}

// ---------------------------------------------------------------- nicks

/// Nicks set by hand and nicks that were drawn on the box. Each one is a short line across
/// its cutting rule.
fn add_nicks(project: &Project, die: &Dieboard, lines: &[Object], rules: &[Rule], bridges: &[Vec<f64>], out: &mut DieWork) {
    let drawn = lines.iter().filter(|o| project.style(o.style).process == Process::Nick).map(|o| (o.bbox().center(), o.style));
    let mut own: Vec<P2> = die.auto_nicks.map_or(vec![], |a| spread_nicks(project, a, rules, bridges));
    for p in &die.no_nicks {
        if let Some(i) = (0..own.len()).min_by(|a, b| own[*a].dist(*p).total_cmp(&own[*b].dist(*p))).filter(|i| own[*i].dist(*p) < REACH) {
            own.remove(i);
        }
    }
    let width = die.auto_nicks.map_or(0.0, |a| a.width);
    let wanted: Vec<(P2, f64, StyleId)> = own
        .into_iter()
        .map(|p| (p, width, style::NICK))
        .chain(die.nicks.iter().map(|n| (n.at, n.width, style::NICK)))
        .chain(drawn.map(|(p, s)| (p, project.style(s).cut_len, s)))
        .collect();
    let cuts: Vec<&Curve> = rules.iter().filter(|r| project.style(r.style).process.is_cut()).map(|r| &r.curve).collect();
    for (p, width, style) in wanted {
        let near = cuts.iter().map(|c| (c, c.nearest(p))).min_by(|a, b| a.1 .1.total_cmp(&b.1 .1));
        let Some((c, (t, _))) = near.filter(|n| n.1 .1 < REACH) else {
            out.problems.push(format!("The nick at {:.0}, {:.0} is not near a cutting rule", p.x, p.y));
            continue;
        };
        let at = c.at(t);
        let across = c.tangent(t).left() * (width * 2.0).max(1.5);
        out.nicks.push(at);
        out.objects.push(on_layer(style, Layer::Structural, Geom::Curve(Curve::line(at - across, at + across))));
    }
}

/// Nicks at even distances on all rules that cut through, away from corners and bridges.
fn spread_nicks(project: &Project, a: AutoNicks, rules: &[Rule], bridges: &[Vec<f64>]) -> Vec<P2> {
    let cuts = |i: &usize| project.style(rules[*i].style).process == Process::Cut && rules[*i].style != style::STRIPPING;
    let on = |i: usize| {
        let c = &rules[i].curve;
        let len = c.len();
        if len < NICK_MIN {
            return vec![];
        }
        let off: Vec<f64> = touching(rules, i).into_iter().chain(bridges[i].iter().copied()).collect();
        let count = (len / a.every.max(10.0)).round().max(1.0) as usize;
        spread(len, count, a.width, &off).into_iter().map(|s| c.at(at_length(c, s))).collect()
    };
    (0..rules.len()).into_par_iter().filter(cuts).flat_map_iter(on).collect()
}

// ---------------------------------------------------------------- stripping knives

/// Knives from the boxes to the edge of the sheet, so the waste around the layout falls in
/// pieces. They start where a box comes nearest to the edge, which keeps them short.
///
/// The gripper side of a sheet gets none: the machine holds that strip and it leaves in one piece.
fn knives(project: &Project, lines: &[Object], rules: &[Rule], sheet: &BBox, gripper: bool) -> Vec<Rule> {
    let outlines: Vec<Region> = parts(project, lines).boxes.into_iter().map(|b| b.region).collect();
    let mut out = Vec::new();
    for outward in [pt(-1.0, 0.0), pt(1.0, 0.0), pt(0.0, 1.0), pt(0.0, -1.0)] {
        if gripper && outward.y < 0.0 {
            continue;
        }
        let along = outward.left();
        let edge = if outward.x + outward.y > 0.0 { sheet.max.dot(outward) } else { sheet.min.dot(outward) };
        let mut starts: Vec<P2> = outlines.iter().flat_map(|r| nearest_places(&r.outer, outward)).collect();
        starts.sort_by(|a, b| a.dot(along).total_cmp(&b.dot(along)));
        let mut last = f64::NEG_INFINITY;
        for p in starts {
            let len = edge - p.dot(outward);
            if len < RUBBER_MIN || p.dot(along) - last < KNIFE_STEP {
                continue;
            }
            let knife = Curve::line(p, p + outward * len);
            // Another box may be in between.
            let free = Curve::line(p + outward * 0.5, p + outward * len);
            let blocked = rules.iter().any(|r| r.curve.bbox().touches(&free.bbox()) && !free.intersect(&r.curve).is_empty());
            if !blocked {
                out.push(Rule { style: style::STRIPPING, curve: knife });
                last = p.dot(along);
            }
        }
    }
    out
}

/// Where an outline reaches furthest in a direction: the middle of its longest side there,
/// or two places when that side is long.
fn nearest_places(p: &[P2], outward: P2) -> Vec<P2> {
    let far = p.iter().map(|q| q.dot(outward)).fold(f64::NEG_INFINITY, f64::max);
    let there = |q: P2| far - q.dot(outward) < 0.1;
    let sides = (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).filter(|(a, b)| there(*a) && there(*b));
    match sides.max_by(|a, b| a.0.dist(a.1).total_cmp(&b.0.dist(b.1))) {
        Some((a, b)) if a.dist(b) > 3.5 * KNIFE_STEP => vec![a.lerp(b, 0.25), a.lerp(b, 0.75)],
        Some((a, b)) => vec![a.lerp(b, 0.5)],
        None => p.iter().copied().find(|q| there(*q)).into_iter().collect(),
    }
}

// ---------------------------------------------------------------- the board

fn add_board(die: &Dieboard, sheet: &BBox, found: &BBox, rules: &[Rule], out: &mut DieWork) {
    let half = pt(die.board.w, die.board.h) * 0.5;
    let c = sheet.center();
    let board = BBox { min: c - half, max: c + half };
    out.objects.extend(aux_box(style::SHEET, &board));
    out.objects.extend(aux_box(style::AXES, sheet));
    let m = die.board.margins;
    let usable = BBox { min: board.min + pt(m[1], m[0]), max: board.max - pt(m[3], m[2]) };
    let fits = usable.grow(0.01).contains_box(found);
    if !fits {
        // The board stays centred on the sheet, so the longer side of the layout counts twice.
        let reach = pt((c.x - found.min.x).max(found.max.x - c.x), (c.y - found.min.y).max(found.max.y - c.y));
        let need = (reach + pt(m[1].max(m[3]), m[0].max(m[2]))) * 2.0;
        out.problems.push(format!("The board is too small. With its margins it must be at least {:.0} x {:.0} mm", need.x.ceil(), need.y.ceil()));
    }
    if die.center_line {
        out.objects.push(aux_line(style::AXES, pt(c.x, board.min.y), pt(c.x, board.max.y)));
    }
    if die.chase_holes {
        let r = CHASE_HOLE * 0.5;
        let (x, y) = (half.x - HOLE_INSET, half.y - HOLE_INSET);
        for d in [pt(-x, -y), pt(0.0, -y), pt(x, -y), pt(x, 0.0), pt(x, y), pt(0.0, y), pt(-x, y), pt(-x, 0.0)] {
            let hole = c + d;
            let room = BBox::of([hole]).grow(r + 2.0);
            if rules.iter().any(|k| k.curve.bbox().touches(&room) && k.curve.nearest(hole).1 < r + 2.0) {
                if !fits {
                    continue;
                }
                out.problems.push(format!("There is no room for the chase hole at {:.0}, {:.0}", hole.x, hole.y));
            } else {
                out.objects.push(on_layer(style::SHEET, Layer::Auxiliary, Geom::Curve(Curve::circle(hole, r))));
            }
        }
    }
}

// ---------------------------------------------------------------- rubber

/// Strips on both sides of every rule that cuts. They push the board off the knives. A crease
/// gets none, because rubber on it would mark the box.
fn rubber(project: &Project, rules: &[Rule], width: f64) -> Vec<Region> {
    if width < RUBBER_MIN {
        return vec![];
    }
    let cuts = |r: &&Rule| !project.style(r.style).process.is_fold();
    let keep_off: Vec<Vec<Region>> = rules.par_iter().map(|r| around(&r.curve.flatten(0.05), RUBBER_GAP)).collect();
    let rough: Vec<Region> = rules
        .par_iter()
        .filter(cuts)
        .flat_map_iter(|r| [1.0, -1.0].map(|side| band(&r.curve, side * RUBBER_GAP, side * (RUBBER_GAP + width))))
        .flatten()
        .flat_map_iter(|b| {
            let room = poly::bbox(&b).grow(RUBBER_GAP);
            let near: Vec<Region> = (0..rules.len()).filter(|&j| rules[j].curve.bbox().touches(&room)).flat_map(|j| keep_off[j].clone()).collect();
            take_away(&[solid(b)], &near)
        })
        .collect();
    // Strips of neighbouring rules run into each other in corners. The first one keeps the place.
    let mut out: Vec<Region> = Vec::new();
    let mut boxes: Vec<BBox> = Vec::new();
    for r in rough {
        let b = poly::bbox(&r.outer);
        let near: Vec<Region> = (0..out.len()).filter(|&j| boxes[j].touches(&b)).map(|j| out[j].clone()).collect();
        let left = take_away(&[r], &near);
        for piece in left.into_iter().filter(wide_enough).flat_map(without_holes) {
            boxes.push(poly::bbox(&piece.outer));
            out.push(piece);
        }
    }
    out
}

fn wide_enough(r: &Region) -> bool {
    r.area() > 4.0 * RUBBER_MIN && !poly::offset(std::slice::from_ref(r), -RUBBER_MIN * 0.5 + 0.01).is_empty()
}

/// The strip between two parallels of a curve. `None` when it would be inside a tight arc.
fn band(c: &Curve, d0: f64, d1: f64) -> Option<Vec<P2>> {
    let shifted = |d: f64| -> Vec<P2> {
        let d = match *c {
            // The inner side of an arc can't go past its centre.
            Curve::Arc { r, sweep, .. } => {
                if sweep > 0.0 {
                    d.min(r - 0.1)
                } else {
                    d.max(0.1 - r)
                }
            }
            _ => d,
        };
        let n = c.flatten(0.05).len() - 1;
        (0..=n).map(|i| i as f64 / n as f64).map(|t| c.at(t) + c.tangent(t).left() * d).collect()
    };
    let (mut near, far) = (shifted(d0), shifted(d1));
    if near[0].dist(far[0]) < RUBBER_MIN {
        return None;
    }
    near.extend(far.into_iter().rev());
    Some(near)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{array, automatic, layout_objects};
    use crate::testing::{cut_shape, design, sheet};
    use tayya_library::{dieboard_defaults, sheets};
    use tayya_model::{Layout, Method, Nick, Pattern};

    fn bare() -> Dieboard {
        Dieboard { stripping_knives: false, rubber: false, chase_holes: false, center_line: false, ..dieboard_defaults(1) }
    }
    fn length(o: &[Object], style: StyleId) -> f64 {
        o.iter().filter(|o| o.style == style).filter_map(Object::as_curve).map(Curve::len).sum()
    }

    #[test]
    fn bridges_of_a_plain_rectangle() {
        // Sides of 300 and 100 mm get 3 and 2 bridges of 6 mm.
        let b = cut_shape(1, &[(0.0, 0.0), (300.0, 0.0), (300.0, 100.0), (0.0, 100.0)]);
        let w = dieboard(&Project::default(), &bare(), &b.objects);
        assert_eq!((w.bridges.len(), w.problems.len()), (10, 0));
        assert_eq!(w.rules, vec![RuleLine { style: style::CUTTING, name: "Cutting".into(), pt: 2.0, count: 4, len: 800.0, bent: 0.0 }]);
        assert!((length(&w.objects, style::CUTTING) - 740.0).abs() < 1e-6);
        let mut bottom: Vec<f64> = w.bridges.iter().filter(|p| p.y == 0.0).map(|p| p.x).collect();
        bottom.sort_by(f64::total_cmp);
        assert_eq!(bottom, vec![50.0, 150.0, 250.0]);
    }

    #[test]
    fn rules_with_too_little_wood_between_them_are_found() {
        // Two lines 2 mm apart, one 6 mm away, and a corner where lines meet as they should.
        let line = |a: (f64, f64), b: (f64, f64)| Object::curve(style::CUTTING, Curve::line(pt(a.0, a.1), pt(b.0, b.1)));
        let lines = [line((0.0, 0.0), (100.0, 0.0)), line((30.0, 2.0), (90.0, 2.0)), line((0.0, 8.0), (100.0, 8.0)), line((100.0, 0.0), (100.0, 80.0))];
        let w = dieboard(&Project::default(), &tayya_library::dieboard_defaults(1), &lines);
        assert_eq!(w.tight.len(), 1, "{:?}", w.tight);
        let t = &w.tight[0];
        assert!((t.gap - 2.0).abs() < 1e-9 && t.line.iter().all(|p| p.x > 30.0 && p.x < 90.0));
    }

    #[test]
    fn only_wood_between_boxes_is_called_thin() {
        // A box with a slot of 1.5 mm, and the same box again 2 mm beside it.
        let b = cut_shape(1, &[(0.0, 0.0), (49.0, 0.0), (49.0, 40.0), (50.5, 40.0), (50.5, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)]);
        let c = array(&b, &sheet(300.0, 200.0, 0.0), (2.0, 2.0), Pattern::Straight, false, Some((1, 2)));
        let l = Layout { sheet: c.sheet, gap_x: 2.0, gap_y: 2.0, method: Method::Manual, source: 1, placed: c.placed, run: 1, marks: false };
        let w = dieboard(&Project::default(), &bare(), &layout_objects(&l, &[b]).0);
        assert_eq!(w.tight.len(), 1, "{:?}", w.tight);
        assert!((w.tight[0].gap - 2.0).abs() < 1e-6);
    }

    #[test]
    fn a_common_knife_is_one_rule() {
        let b = cut_shape(1, &[(0.0, 0.0), (100.0, 0.0), (100.0, 50.0), (0.0, 50.0)]);
        let c = array(&b, &sheet(300.0, 200.0, 0.0), (0.0, 0.0), Pattern::Straight, false, Some((2, 3)));
        let l = Layout { sheet: c.sheet, gap_x: 0.0, gap_y: 0.0, method: Method::Manual, source: 1, placed: c.placed, run: 1, marks: false };
        let w = dieboard(&Project::default(), &bare(), &layout_objects(&l, &[b]).0);
        // 3 long rules of 300 mm and 4 of 100 mm hold six boxes.
        assert_eq!((w.rules[0].count, w.rules[0].len), (7, 1300.0));
    }

    #[test]
    fn bridges_keep_away_from_crossings() {
        let mut o = vec![Object::curve(style::CUTTING, Curve::line(pt(0.0, 0.0), pt(200.0, 0.0)))];
        for x in [30.0, 33.0, 100.0, 170.0] {
            o.push(Object::curve(style::CREASING, Curve::line(pt(x, 0.0), pt(x, 20.0))));
        }
        let w = dieboard(&Project::default(), &bare(), &o);
        assert_eq!(w.bridges.len(), 3);
        for p in &w.bridges {
            for x in [0.0, 30.0, 33.0, 100.0, 170.0, 200.0] {
                assert!((p.x - x).abs() >= CLEAR + 3.0 - 1e-9, "{p:?} is too near to {x}");
            }
        }
    }

    #[test]
    fn bridges_and_nicks_by_hand() {
        let b = cut_shape(1, &[(0.0, 0.0), (300.0, 0.0), (300.0, 100.0), (0.0, 100.0)]);
        let mut d = bare();
        d.no_bridges = vec![pt(151.0, 1.0)];
        d.extra_bridges = vec![pt(200.0, 102.0), pt(900.0, 900.0)];
        d.nicks = vec![Nick { at: pt(20.0, 0.5), width: 0.7 }];
        let w = dieboard(&Project::default(), &d, &b.objects);
        assert!(!w.bridges.iter().any(|p| p.dist(pt(150.0, 0.0)) < 1.0));
        assert!(w.bridges.iter().any(|p| p.dist(pt(200.0, 100.0)) < 1e-6));
        assert_eq!((w.bridges.len(), w.problems.len()), (10, 1));
        assert_eq!(w.nicks, vec![pt(20.0, 0.0)]);
        assert_eq!(w.objects.iter().filter(|o| o.style == style::NICK).count(), 1);
    }

    #[test]
    fn rubber_stays_off_every_rule() {
        let (p, b) = design("A20.20.03.01");
        let d = Dieboard { rubber: true, ..bare() };
        let w = dieboard(&p, &d, &b.objects);
        let strips: Vec<&Vec<P2>> = w.objects.iter().filter_map(|o| if let Geom::Hatch { outline, .. } = &o.geom { Some(outline) } else { None }).collect();
        assert!(!strips.is_empty());
        let rules = join(&p, &b.objects, Process::is_structural);
        for q in strips.iter().copied().flatten() {
            let d = rules.iter().map(|r| r.curve.nearest(*q).1).fold(f64::INFINITY, f64::min);
            assert!(d > RUBBER_GAP - 0.06, "{q:?} is {d} from a rule");
        }
        let area: f64 = strips.iter().map(|s| poly::area(s).abs()).sum();
        assert!((area - w.rubber_area).abs() < 0.1);
        // Two strips of 7 mm would be the most; corners and flaps take some of it.
        let most = 14.0 * w.rules.iter().find(|r| r.style == style::CUTTING).unwrap().len;
        assert!(w.rubber_area > 0.6 * most && w.rubber_area < most, "{} of {most}", w.rubber_area);
        for (i, a) in strips.iter().enumerate() {
            for b in &strips[i + 1..] {
                let shared: f64 = poly::intersection(&[solid(a.to_vec())], &[solid(b.to_vec())]).iter().map(Region::area).sum();
                assert!(shared < 0.05, "{shared}");
            }
        }
    }

    #[test]
    fn a_whole_die_for_a_full_sheet() {
        let (p, b) = design("A20.20.03.01");
        let c = automatic(&b, &sheets()[4..5], (4.0, 4.0), true).remove(0);
        let l = Layout { sheet: c.sheet, gap_x: 4.0, gap_y: 4.0, method: Method::Manual, source: 1, placed: c.placed, run: 1, marks: false };
        let lines = layout_objects(&l, std::slice::from_ref(&b)).0;
        let w = dieboard(&p, &dieboard_defaults(1), &lines);
        println!(
            "die: {} rules, {} bridges, rubber {:.0} cm2, {:?}",
            w.rules.iter().map(|r| r.count).sum::<usize>(),
            w.bridges.len(),
            w.rubber_area / 100.0,
            w.problems
        );
        assert!(w.problems.is_empty(), "{:?}", w.problems);
        assert!(w.objects.iter().enumerate().all(|(i, o)| o.id == i as u64 + 1));
        let ups = l.placed.len() as f64;
        let crease = w.rules.iter().find(|r| r.style == style::CREASING).unwrap();
        assert!((crease.len - ups * b.crease_len).abs() < 1.0);
        let cut = w.rules.iter().find(|r| r.style == style::CUTTING).unwrap();
        assert!((cut.len - ups * b.cut_len).abs() < 1.0);
        // Knives end on the sheet's edge, and none runs into the gripper side.
        let knives: Vec<&Curve> = w.objects.iter().filter(|o| o.style == style::STRIPPING).filter_map(Object::as_curve).collect();
        assert!(knives.len() >= 6, "{}", knives.len());
        assert!(knives.iter().all(|c| c.start().y > 1.0 && c.end().y > 1.0));
        for side in [0.0, 1000.0] {
            assert!(knives.iter().any(|c| (c.end().x - side).abs() < 1e-6), "no knife reaches {side}");
        }
        let holes = w.objects.iter().filter_map(Object::as_curve).filter(|c| c.is_closed()).count();
        assert_eq!(holes, 8);
    }

    #[test]
    fn a_rotary_die_is_shorter_around_the_cylinder() {
        let b = cut_shape(1, &[(0.0, 0.0), (300.0, 0.0), (300.0, 200.0), (0.0, 200.0)]);
        let r = Rotary { cylinder: 474.0, wood: 13.0, turn: 1600.0, ..Default::default() };
        let mut d = Dieboard { rotary: Some(r), ..bare() };
        let w = dieboard(&Project::default(), &d, &b.objects);
        assert_eq!(w.problems, Vec::<String>::new());
        // 500 mm across the wood is 1570.8 mm around it, for 1600 mm of board.
        let k = 500.0 * std::f64::consts::PI / 1600.0;
        let cuts = w.objects.iter().filter(|o| o.style == style::CUTTING).fold(BBox::EMPTY, |b, o| b.union(o.bbox()));
        assert!((cuts.w() - 300.0).abs() < 1e-6 && (cuts.h() - 200.0 * k).abs() < 1e-6, "{cuts:?}");
        assert_eq!((w.rules[0].len, w.rules[0].bent), (1000.0, 400.0));
        // A bridge that is taken away on the wood is the right one.
        d.no_bridges = vec![w.bridges[0]];
        let less = dieboard(&Project::default(), &d, &b.objects);
        assert_eq!(less.bridges[..], w.bridges[1..]);
        // Sideways, on a cylinder that is too small.
        d.rotary = Some(Rotary { turned: true, joint: Some(0.0), turn: 150.0, ..r });
        let bad = dieboard(&Project::default(), &d, &b.objects);
        assert!(bad.problems[0].contains("one turn"), "{:?}", bad.problems);
    }

    #[test]
    fn nicks_come_by_themselves() {
        let b = cut_shape(1, &[(0.0, 0.0), (300.0, 0.0), (300.0, 100.0), (0.0, 100.0)]);
        let mut d = Dieboard { auto_nicks: Some(AutoNicks { every: 100.0, width: 0.5 }), ..bare() };
        let w = dieboard(&Project::default(), &d, &b.objects);
        assert_eq!(w.nicks.len(), 8);
        for n in &w.nicks {
            assert!(w.bridges.iter().all(|b| b.dist(*n) > 7.0), "{n:?} is too near to a bridge");
        }
        d.no_nicks = vec![w.nicks[2]];
        assert_eq!(dieboard(&Project::default(), &d, &b.objects).nicks.len(), 7);
    }

    #[test]
    fn a_board_that_is_too_small_is_reported() {
        let b = cut_shape(1, &[(0.0, 0.0), (1050.0, 0.0), (1050.0, 100.0), (0.0, 100.0)]);
        let w = dieboard(&Project::default(), &bare(), &b.objects);
        assert_eq!(w.problems, vec!["The board is too small. With its margins it must be at least 1130 x 180 mm"]);
    }
}
