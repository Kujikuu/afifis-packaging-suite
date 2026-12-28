//! Measures boxes as FEFCO's recommendation 101 says, and checks that they have the inside size that was
//! asked for. On the open blank, the inside length and width are the distances between the upright creases
//! less one thickness of the board, and the inside height is the distance between the level creases less two.

use tayya_geom::Curve;
use tayya_library::{designs, materials, open_design};
use tayya_model::{project::DefCache, Material, Process};

/// Distances between every two lines.
fn distances(lines: &[f64]) -> Vec<f64> {
    let mut all = lines.to_vec();
    all.sort_by(f64::total_cmp);
    all.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    all.iter().enumerate().flat_map(|(i, a)| all[i + 1..].iter().map(move |b| b - a)).collect()
}

#[test]
fn slotted_boxes_measure_what_was_asked_for() {
    let board = materials().into_iter().find(Material::is_corrugated).unwrap();
    let mut wrong = vec![];
    let mut seen = 0;
    // Boxes whose body is four panels in a row. An open top has one level crease, and its edge is as high as
    // the goods. The outer one of two boxes and boxes that lie on a base are measured in other tests.
    let open = ["FEFCO 0200", "FEFCO 0700"];
    let row = |d: &&tayya_library::Design| (d.code.starts_with("FEFCO 02") || d.code.starts_with("FEFCO 07")) && d.pieces == 1;
    for d in designs().iter().filter(row) {
        // From thin E flute to double wall.
        for t in [1.6, 3.0, 4.0, 6.5] {
            let (p, id) = open_design(d, Material { thickness: t, real_thickness: t, ..board.clone() });
            let ev = p.evaluate(id, &mut DefCache::default());
            if !p.params.rows.iter().any(|r| r.name == "AS") {
                continue;
            }
            let main = |n: &str| ev.values.vars.get(n).copied().filter(|_| p.params.rows.iter().any(|r| r.group == "Main" && r.name == n));
            let (Some(l), Some(b), Some(h)) = (main("L"), main("B"), main("H")) else { continue };
            let (mut upright, mut level) = (vec![], vec![]);
            for o in &ev.objects {
                let Some(Curve::Line { a, b }) = o.as_curve() else { continue };
                if matches!(p.style(o.style).process, Process::Crease | Process::CutCrease) {
                    if (a.x - b.x).abs() < 1e-6 {
                        upright.push(a.x);
                    } else if (a.y - b.y).abs() < 1e-6 {
                        level.push(a.y);
                    }
                }
            }
            seen += 1;
            let mut ends = 2.0;
            if open.contains(&d.code.as_str()) {
                ends = 1.0;
                level.push(ev.objects.iter().filter_map(|o| o.as_curve()).map(|c| c.bbox().max.y).fold(f64::MIN, f64::max));
            }
            for (name, want, less, found) in [("length", l, t, &upright), ("width", b, t, &upright), ("height", h, ends * t, &level)] {
                let near = distances(found).into_iter().map(|x| x - less - want).min_by(|a, b| a.abs().total_cmp(&b.abs()));
                if near.is_none_or(|x| x.abs() > 0.51) {
                    wrong.push(format!("{} at {t} mm: inside {name} {want} is off by {near:?}", d.code));
                }
            }
        }
    }
    assert!(seen > 100, "only {seen} boxes");
    assert!(wrong.is_empty(), "{seen} boxes\n{}", wrong.join("\n"));
}
