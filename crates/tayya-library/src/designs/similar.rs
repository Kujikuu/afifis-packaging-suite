//! Designs that are built like another one, to try the same product in another box.

use super::{designs, Design};
use crate::open_design;
use std::collections::BTreeMap;
use tayya_model::{DrawingId, Material, ParamTable, Project};

/// Every component of a design, and how often it is used.
fn parts(d: &Design) -> BTreeMap<&'static str, usize> {
    let mut out = BTreeMap::new();
    for u in &d.uses {
        *out.entry(u.component).or_default() += 1;
    }
    out
}

/// How much two designs have in common. The body counts most, because it makes the box what it is.
fn alike(a: &Design, b: &Design) -> f64 {
    let (pa, pb) = (parts(a), parts(b));
    let shared: usize = pa.iter().map(|(k, n)| (*n).min(pb.get(k).copied().unwrap_or(0))).sum();
    let all = pa.values().sum::<usize>() + pb.values().sum::<usize>();
    let body = a.uses.first().zip(b.uses.first()).is_some_and(|(x, y)| x.component == y.component);
    let top = |d: &Design| d.folder.split('/').next().unwrap_or_default().to_string();
    let words =
        |d: &Design| -> Vec<String> { d.title.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 3).map(String::from).collect() };
    let (wa, wb) = (words(a), words(b));
    let named = wa.iter().filter(|w| wb.contains(w)).count() as f64 / wa.len().max(1) as f64;
    2.0 * shared as f64 / all.max(1) as f64
        + f64::from(u8::from(body)) * 0.8
        + f64::from(u8::from(a.folder == b.folder)) * 0.4
        + f64::from(u8::from(top(a) == top(b))) * 0.3
        + f64::from(u8::from(a.board == b.board)) * 0.5
        + f64::from(u8::from(a.pieces == b.pieces)) * 0.3
        + named * 0.4
}

/// The designs that are most like this one, nearest first.
pub fn similar(d: &Design) -> Vec<&'static Design> {
    let mut found: Vec<(&'static Design, f64)> = designs().iter().filter(|o| o.code != d.code).map(|o| (o, alike(d, o))).filter(|x| x.1 > 1.3).collect();
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    found.into_iter().map(|x| x.0).take(48).collect()
}

/// Opens a design with the sizes of another box, as far as both have them. `None` when it can't be
/// made in that size.
pub fn open_like(d: &Design, material: Material, from: &ParamTable) -> Option<(Project, DrawingId)> {
    let (mut p, id) = open_design(d, material);
    // What a size is called says what it is. Its letter can differ from box to box.
    let main = |t: &ParamTable| -> Vec<(String, String)> {
        t.rows.iter().filter(|r| r.group == "Main" && !r.hidden && r.expr.parse::<f64>().is_ok()).map(|r| (r.note.clone(), r.expr.clone())).collect()
    };
    let have = main(from);
    for r in p.params.rows.iter_mut().filter(|r| r.group == "Main" && !r.hidden && r.expr.parse::<f64>().is_ok()) {
        if let Some((_, v)) = have.iter().find(|h| h.0 == r.note) {
            r.expr = v.clone();
        }
    }
    let ev = p.evaluate(id, &mut Default::default());
    (ev.problems.is_empty() && tayya_model::project::outline(&p, &ev.objects).len() == d.pieces).then_some((p, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board_for;

    fn design(code: &str) -> &'static Design {
        designs().iter().find(|d| d.code == code).unwrap()
    }

    #[test]
    fn the_nearest_ones_are_the_same_kind_of_box() {
        for (code, folder) in [("A20.20.03.03", "Folding cartons"), ("FEFCO 0201", "Corrugated"), ("FEFCO 0427", "Corrugated")] {
            let d = design(code);
            let top = |d: &Design| d.folder.split('/').next().unwrap().to_string();
            let near = similar(d);
            println!("{code} {}: {:?}", d.folder, near.iter().take(8).map(|d| format!("{} {}", d.code, d.title)).collect::<Vec<_>>());
            assert!(near.len() > 10, "{code} {folder}");
            assert!(near.iter().take(8).all(|n| top(n) == top(d) || n.board == d.board), "{code}");
            assert!(near.iter().all(|n| n.code != code));
        }
    }

    #[test]
    fn it_keeps_the_size_of_the_product() {
        let d = design("A20.20.03.03");
        let (mut p, _) = open_design(d, board_for(d.board));
        for (n, v) in [("A", "64"), ("B", "41"), ("H", "133")] {
            assert!(p.params.rows.iter().any(|r| r.name == n), "{:?}", p.params.rows.iter().map(|r| &r.name).collect::<Vec<_>>());
            p.params.set(n, v);
        }
        let near = similar(d);
        let made: Vec<_> = near.iter().filter_map(|n| open_like(n, board_for(n.board), &p.params)).collect();
        assert!(made.len() * 10 >= near.len() * 8, "{} of {}", made.len(), near.len());
        let has = |q: &Project, v: &str| q.params.rows.iter().any(|r| r.group == "Main" && r.expr == v);
        assert!(made.iter().filter(|m| has(&m.0, "133") && has(&m.0, "64")).count() * 10 >= made.len() * 8);
    }
}
