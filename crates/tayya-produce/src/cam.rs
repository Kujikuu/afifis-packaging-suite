//! Tool paths for sample cutters and plotters.

use crate::lines::{chains, join, Rule};
use crate::parts::parts;
use crate::shape::at_length;
use std::fmt::Write;
use tayya_geom::{Curve, P2};
use tayya_model::{Cam, CamTool, Object, Process, Project};

/// Everything one tool does before it is changed.
#[derive(Clone, Debug)]
pub struct Pass {
    pub tool: CamTool,
    /// Curves that follow each other without lifting the tool, in drawing coordinates.
    pub paths: Vec<Vec<Curve>>,
    /// Length on the board in mm.
    pub len: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub passes: Vec<Pass>,
    /// Length with the tool down, for all passes.
    pub cut_len: f64,
    /// Length with the tool up.
    pub travel: f64,
    pub seconds: f64,
}

/// Speed between the paths in mm/s, and seconds for lifting a tool and for changing it.
/// Ordinary values for a sample cutter; they are only used for the time estimate.
const TRAVEL_SPEED: f64 = 800.0;
const LIFT: f64 = 0.2;
const CHANGE: f64 = 4.0;
/// How far flattened curves may be off.
const FLAT: f64 = 0.02;

/// A tool for every way of making a line. Speeds are in mm/s and depths in mm.
pub fn default_tools(project: &Project) -> Vec<CamTool> {
    use Process::{Crease, Cut, CutCrease, HalfCut, Perforate, Plot};
    // A cut-crease line is creased all along and then perforated, so two tools have it.
    let kinds: [(&str, &[Process], f64, f64); 5] = [
        ("Pen", &[Plot], 500.0, 0.0),
        ("Creasing wheel", &[Crease, CutCrease], 400.0, 0.5),
        ("Half-cut knife", &[HalfCut], 300.0, 0.3),
        ("Perforating knife", &[Perforate, CutCrease], 200.0, 1.0),
        ("Cutting knife", &[Cut], 300.0, 1.0),
    ];
    kinds
        .iter()
        .enumerate()
        .map(|(i, (name, does, speed, depth))| CamTool {
            number: i as u32 + 1,
            name: name.to_string(),
            styles: project.styles.iter().filter(|s| does.contains(&s.process)).map(|s| s.id).collect(),
            speed: *speed,
            depth: *depth,
            on: true,
        })
        .collect()
}

/// Place of a tool in the order. The board has to stay in one piece for as long as possible.
fn turn(project: &Project, tool: &CamTool) -> usize {
    use Process::{Crease, Cut, CutCrease, HalfCut, Perforate, Strip};
    let one = |p: Process| match p {
        Crease | CutCrease => 1,
        HalfCut => 2,
        Perforate => 3,
        Cut | Strip => 4,
        _ => 0,
    };
    tool.styles.iter().map(|s| one(project.style(*s).process)).max().unwrap_or(0)
}

/// Works out one pass for every tool that is on and has something to do.
/// `repeat` in the settings makes the tool go over every path that many times.
pub fn plan(project: &Project, cam: &Cam, objects: &[Object]) -> Plan {
    let rules = join(project, objects, |p| p != Process::Auxiliary);
    let outer = outer_cuts(project, objects, &rules);
    let mut tools: Vec<&CamTool> = cam.tools.iter().filter(|t| t.on).collect();
    tools.sort_by_key(|t| turn(project, t));
    let mut at = cam.origin;
    let mut out = Plan::default();
    for tool in tools {
        let dashed = turn(project, tool) >= 3;
        let mine: Vec<usize> = (0..rules.len()).filter(|&i| tool.styles.contains(&rules[i].style)).collect();
        let mut paths = Vec::new();
        // Holes and slits first: once the outline is cut, the box can move.
        for last in [false, true] {
            let group: Vec<Rule> = mine.iter().filter(|&&i| outer[i] == last).map(|&i| rules[i]).collect();
            for path in in_order(&group, &mut at) {
                let s = project.style(path.0);
                if dashed && s.cut_len > 0.0 && s.gap_len > 0.0 {
                    paths.extend(path.1.iter().flat_map(|c| dashes(c, s.cut_len, s.gap_len)).map(|c| vec![c]));
                } else {
                    paths.push(path.1);
                }
            }
        }
        if !paths.is_empty() {
            let paths: Vec<Vec<Curve>> = paths.into_iter().map(|p| repeated(p, cam.repeat)).collect();
            let len = paths.iter().flatten().map(Curve::len).sum();
            out.passes.push(Pass { tool: tool.clone(), paths, len });
        }
    }
    measure(&mut out, cam.origin);
    out
}

/// Marks the cuts that free a box from the board around it.
fn outer_cuts(project: &Project, objects: &[Object], rules: &[Rule]) -> Vec<bool> {
    let found = parts(project, objects);
    let sides_of = |p: &[P2]| -> Vec<Curve> { (0..p.len()).map(|i| Curve::line(p[i], p[(i + 1) % p.len()])).collect() };
    let sides: Vec<Curve> = found.boxes.iter().flat_map(|b| sides_of(&b.region.outer)).collect();
    let on_border = |c: &Curve| {
        let q = c.mid();
        sides.iter().any(|s| s.bbox().grow(0.1).contains(q) && s.nearest(q).1 < 0.08)
    };
    rules.iter().map(|r| project.style(r.style).process.is_cut() && on_border(&r.curve)).collect()
}

fn is_loop(path: &[Curve]) -> bool {
    path[0].start().near(path[path.len() - 1].end(), 0.02)
}

/// Joins curves into paths and always goes on with the nearest one, from either end. A closed
/// path can start at any of its corners. `at` is where the tool is, before and after.
fn in_order(rules: &[Rule], at: &mut P2) -> Vec<(u16, Vec<Curve>)> {
    let turned = |(i, back): (usize, bool)| {
        if back {
            rules[i].curve.reversed()
        } else {
            rules[i].curve
        }
    };
    let mut left: Vec<(u16, Vec<Curve>)> = chains(rules).into_iter().map(|c| (rules[c[0].0].style, c.into_iter().map(turned).collect())).collect();
    let mut out = Vec::with_capacity(left.len());
    while !left.is_empty() {
        let mut best = (f64::INFINITY, 0, 0, false);
        for (i, (_, path)) in left.iter().enumerate() {
            let starts = if is_loop(path) { path.len() } else { 1 };
            for (k, c) in path.iter().take(starts).enumerate() {
                let d = c.start().dist(*at);
                if d < best.0 {
                    best = (d, i, k, false);
                }
            }
            let d = path[path.len() - 1].end().dist(*at);
            if d < best.0 {
                best = (d, i, 0, true);
            }
        }
        let (_, i, k, back) = best;
        let (style, mut path) = left.swap_remove(i);
        if back {
            path = path.iter().rev().map(Curve::reversed).collect();
        } else {
            path.rotate_left(k);
        }
        *at = path[path.len() - 1].end();
        out.push((style, path));
    }
    out
}

/// Cuts and gaps along a curve. It starts and ends with a cut, and the gaps are stretched a
/// little to make that come out.
fn dashes(c: &Curve, cut: f64, gap: f64) -> Vec<Curve> {
    let len = c.len();
    let n = ((len + gap) / (cut + gap)).round().max(1.0);
    if n < 2.0 {
        return vec![*c];
    }
    let step = (len - cut) / (n - 1.0);
    (0..n as usize)
        .map(|i| {
            let s = step * i as f64;
            c.sub(at_length(c, s), at_length(c, (s + cut).min(len)))
        })
        .collect()
}

/// The path gone over `times` times: round and round, or back and forth when it is open.
fn repeated(path: Vec<Curve>, times: u32) -> Vec<Curve> {
    let back: Vec<Curve> = if is_loop(&path) { path.clone() } else { path.iter().rev().map(Curve::reversed).collect() };
    (0..times.max(1)).flat_map(|i| if i % 2 == 0 { path.clone() } else { back.clone() }).collect()
}

fn measure(p: &mut Plan, origin: P2) {
    let mut at = origin;
    for pass in &p.passes {
        for path in &pass.paths {
            p.travel += at.dist(path[0].start());
            at = path[path.len() - 1].end();
        }
        p.cut_len += pass.len;
        p.seconds += CHANGE + LIFT * pass.paths.len() as f64 + pass.len / pass.tool.speed.max(1.0);
    }
    p.travel += at.dist(origin);
    p.seconds += p.travel / TRAVEL_SPEED;
}

/// HP-GL with 40 units for one millimetre.
pub fn hpgl(plan: &Plan, cam: &Cam) -> String {
    let xy = |p: P2| {
        let q = (p - cam.origin) * 40.0;
        format!("{},{}", q.x.round() as i64, q.y.round() as i64)
    };
    let mut s = String::from("IN;PA;\n");
    for pass in &plan.passes {
        // VS takes whole centimetres per second.
        let _ = writeln!(s, "SP{};VS{};", pass.tool.number, (pass.tool.speed / 10.0).round().clamp(1.0, 127.0));
        for path in &pass.paths {
            let points: Vec<String> = path.iter().flat_map(|c| c.flatten(FLAT).into_iter().skip(1)).map(&xy).collect();
            let _ = writeln!(s, "PU{};PD{};", xy(path[0].start()), points.join(","));
        }
    }
    s.push_str("PU0,0;SP0;\n");
    s
}

/// Tool height while it moves over the board.
const SAFE_Z: f64 = 5.0;

/// G-code in millimetres. The top of the board is Z0.
pub fn gcode(plan: &Plan, cam: &Cam) -> String {
    let mut s = String::from("G21 G90 G17\n");
    let xy = |p: P2| {
        let q = p - cam.origin;
        format!("X{} Y{}", num(q.x), num(q.y))
    };
    let _ = writeln!(s, "G0 Z{}", num(SAFE_Z));
    for pass in &plan.passes {
        let t = &pass.tool;
        // Brackets would end the comment too early.
        let name: String = t.name.chars().filter(|c| !matches!(c, '(' | ')' | '\n' | '\r')).collect();
        let feed = num(t.speed.max(1.0) * 60.0);
        let _ = writeln!(s, "({name})\nT{} M6", t.number);
        for path in &pass.paths {
            let _ = writeln!(s, "G0 {}\nG1 Z{} F{feed}", xy(path[0].start()), num(-t.depth.abs()));
            for c in path {
                write_curve(&mut s, c, &xy);
            }
            let _ = writeln!(s, "G0 Z{}", num(SAFE_Z));
        }
    }
    s.push_str("G0 X0 Y0\nM30\n");
    s
}

fn write_curve(s: &mut String, c: &Curve, xy: &impl Fn(P2) -> String) {
    match *c {
        Curve::Line { b, .. } => {
            let _ = writeln!(s, "G1 {}", xy(b));
        }
        Curve::Arc { c: center, r, sweep, .. } if r > 0.05 && r < 10_000.0 => {
            // Many controllers read an arc that ends where it starts as nothing at all.
            let n = if sweep.abs() > 6.0 { 2 } else { 1 };
            for i in 0..n {
                let part = c.sub(f64::from(i) / f64::from(n), f64::from(i + 1) / f64::from(n));
                let to_center = center - part.start();
                let word = if sweep > 0.0 { "G3" } else { "G2" };
                let _ = writeln!(s, "{word} {} I{} J{}", xy(part.end()), num(to_center.x), num(to_center.y));
            }
        }
        _ => {
            for p in c.flatten(FLAT).into_iter().skip(1) {
                let _ = writeln!(s, "G1 {}", xy(p));
            }
        }
    }
}

fn num(v: f64) -> String {
    tayya_model::expr::show(v, 3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{array, layout_objects};
    use crate::testing::{cut_shape, design, sheet};
    use tayya_geom::pt;
    use tayya_model::style::{CREASING, CUTTING, CUT_CREASE, PERFORATING};
    use tayya_model::{Layout, Method, NcFormat, Pattern};

    fn cam(p: &Project) -> Cam {
        Cam { source: 1, tools: default_tools(p), format: NcFormat::Hpgl, repeat: 1, origin: pt(0.0, 0.0) }
    }

    /// A 100 x 50 pad with a round hole and a crease.
    fn pad() -> Vec<Object> {
        let mut o = cut_shape(1, &[(0.0, 0.0), (100.0, 0.0), (100.0, 50.0), (0.0, 50.0)]).objects;
        o.push(Object::curve(CUTTING, Curve::circle(pt(75.0, 25.0), 10.0)));
        o.push(Object::curve(CREASING, Curve::line(pt(50.0, 0.0), pt(50.0, 50.0))));
        o
    }

    #[test]
    fn creases_come_first_and_the_outline_last() {
        let p = Project::default();
        let w = plan(&p, &cam(&p), &pad());
        let names: Vec<&str> = w.passes.iter().map(|p| p.tool.name.as_str()).collect();
        assert_eq!(names, ["Creasing wheel", "Cutting knife"]);
        let cut = &w.passes[1];
        assert_eq!(cut.paths.len(), 2);
        assert!(cut.paths[0][0].is_closed());
        assert_eq!(cut.paths[1].len(), 4);
        assert!((cut.len - (300.0 + 20.0 * std::f64::consts::PI)).abs() < 1e-6);
        // 0,0 > 50,0 crease 50,50 > hole at 85,25 > nearest corner 100,0 or 100,50 > home.
        let want = 50.0 + pt(35.0, -25.0).len() + pt(15.0, 25.0).len() + if cut.paths[1][0].start().y < 1.0 { 100.0 } else { pt(100.0, 50.0).len() };
        assert!((w.travel - want).abs() < 1e-6, "{} {want}", w.travel);
        assert!(w.seconds > 8.0 && w.seconds < 12.0, "{}", w.seconds);
    }

    #[test]
    fn a_common_knife_is_cut_once() {
        let b = cut_shape(1, &[(0.0, 0.0), (100.0, 0.0), (100.0, 50.0), (0.0, 50.0)]);
        let c = array(&b, &sheet(300.0, 200.0, 0.0), (0.0, 0.0), Pattern::Straight, false, Some((2, 3)));
        let l = Layout { sheet: c.sheet, gap_x: 0.0, gap_y: 0.0, method: Method::Manual, source: 1, placed: c.placed, run: 1, marks: false };
        let p = Project::default();
        let w = plan(&p, &cam(&p), &layout_objects(&l, &[b]).0);
        assert!((w.cut_len - 1300.0).abs() < 1e-6, "{}", w.cut_len);
    }

    #[test]
    fn a_real_box_is_cut_completely_and_with_little_travel() {
        let (p, b) = design("A60.20.00.03");
        let w = plan(&p, &cam(&p), &b.objects);
        println!(
            "cam: {:.0} mm down, {:.0} mm up, {:.1} s, paths {:?}",
            w.cut_len,
            w.travel,
            w.seconds,
            w.passes.iter().map(|p| p.paths.len()).collect::<Vec<_>>()
        );
        let cut = w.passes.iter().find(|p| p.tool.name == "Cutting knife").unwrap();
        assert!((cut.len - b.cut_len).abs() < 0.01);
        for path in w.passes.iter().flat_map(|p| &p.paths) {
            assert!(path.windows(2).all(|c| c[0].end().near(c[1].start(), 0.03)));
        }
        // Going through the lines as they were drawn, tool by tool, takes much more.
        let mut drawn = 0.0;
        let mut at = pt(0.0, 0.0);
        for t in default_tools(&p) {
            for c in b.objects.iter().filter(|o| t.styles.contains(&o.style)).filter_map(Object::as_curve) {
                drawn += at.dist(c.start());
                at = c.end();
            }
        }
        assert!(w.travel < 0.6 * drawn, "{} {drawn}", w.travel);
    }

    #[test]
    fn perforations_start_and_end_with_a_cut() {
        let p = Project::default();
        let line = |s| vec![Object::curve(s, Curve::line(pt(0.0, 0.0), pt(100.0, 0.0)))];
        let w = plan(&p, &cam(&p), &line(PERFORATING));
        // 3 mm cuts and 3 mm gaps: 17 cuts fill the 100 mm best.
        assert_eq!(w.passes[0].paths.len(), 17);
        assert!((w.passes[0].len - 51.0).abs() < 1e-9);
        let ends: Vec<f64> = w.passes[0].paths.iter().flatten().flat_map(|c| [c.start().x, c.end().x]).collect();
        assert!(ends.iter().any(|x| x.abs() < 1e-9) && ends.iter().any(|x| (x - 100.0).abs() < 1e-9));
        // A cut-crease line is creased whole and then cut in dashes of 5 mm.
        let w = plan(&p, &cam(&p), &line(CUT_CREASE));
        assert_eq!(w.passes.iter().map(|p| p.paths.len()).collect::<Vec<_>>(), [1, 11]);
        assert!((w.passes[1].len - 55.0).abs() < 1e-9);
    }

    #[test]
    fn hpgl_of_a_small_line() {
        let p = Project::default();
        let c = Cam { origin: pt(10.0, 5.0), ..cam(&p) };
        let o = [Object::curve(CUTTING, Curve::line(pt(10.0, 5.0), pt(20.0, 7.5)))];
        assert_eq!(hpgl(&plan(&p, &c, &o), &c), "IN;PA;\nSP5;VS30;\nPU0,0;PD400,100;\nPU0,0;SP0;\n");
    }

    #[test]
    fn gcode_writes_arcs_and_repeats() {
        let p = Project::default();
        let c = Cam { repeat: 2, ..cam(&p) };
        let o = [Object::curve(CUTTING, Curve::Arc { c: pt(0.0, 0.0), r: 10.0, start: 0.0, sweep: std::f64::consts::FRAC_PI_2 })];
        let w = plan(&p, &c, &o);
        let g = gcode(&w, &c);
        // The nearest end is taken first, and the second time the knife comes back.
        assert!(g.contains("T5 M6\nG0 X10 Y0\nG1 Z-1 F18000\nG3 X0 Y10 I-10 J0\nG2 X10 Y0 I0 J-10\nG0 Z5\n"), "{g}");
        assert!(g.starts_with("G21 G90") && g.ends_with("M30\n"));
        assert!((w.cut_len - 10.0 * std::f64::consts::PI).abs() < 1e-9);
        let circle = [Object::curve(CUTTING, Curve::circle(pt(0.0, 0.0), 10.0))];
        let g = gcode(&plan(&p, &cam(&p), &circle), &c);
        assert_eq!(g.matches("G3 ").count(), 2);
    }

    #[test]
    fn a_tool_that_is_off_does_nothing() {
        let p = Project::default();
        let mut c = cam(&p);
        c.tools[1].on = false;
        assert_eq!(plan(&p, &c, &pad()).passes.len(), 1);
    }
}
