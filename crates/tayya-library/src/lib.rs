//! What comes with the program: components, resizable designs, boards, sheets and the cost model.

mod catalog;
mod describe;
mod designs;
pub mod size_names;
mod uses;

pub use catalog::{big_sheets, cost_model, dieboard_defaults, machines, materials, roll, sheets};
pub use describe::{open_for, Entry, Wish};
pub use designs::{designs, open_like, popular, similar, Board, Design};
pub use uses::{Use, USES};

use std::sync::{Arc, OnceLock};
use tayya_model::{ComponentDef, DrawingId, DrawingKind, Material, OneUp, Project};

/// Every built-in component, read once.
pub fn components() -> &'static [Arc<ComponentDef>] {
    static ALL: OnceLock<Vec<Arc<ComponentDef>>> = OnceLock::new();
    ALL.get_or_init(|| {
        [
            include_str!("../components/bases.txt"),
            include_str!("../components/closures.txt"),
            include_str!("../components/closures_more.txt"),
            include_str!("../components/cartons.txt"),
            include_str!("../components/cartons_more.txt"),
            include_str!("../components/printed.txt"),
            include_str!("../components/food.txt"),
            include_str!("../components/paper.txt"),
            include_str!("../components/inserts.txt"),
            include_str!("../components/displays.txt"),
            include_str!("../components/corrugated.txt"),
            include_str!("../components/parts.txt"),
        ]
        .iter()
        .flat_map(|f| read_components(f).expect("built-in components are checked by a test"))
        .collect()
    })
}

/// Reads a component file. Components in it are separated by a line with `===`.
pub fn read_components(text: &str) -> Result<Vec<Arc<ComponentDef>>, String> {
    text.split("\n===").map(|t| ComponentDef::parse(t.trim_matches(|c| c == '\n' || c == '\r')).map(Arc::new)).collect()
}

pub fn component(id: &str) -> Option<Arc<ComponentDef>> {
    components().iter().find(|c| c.id == id).cloned()
}

/// Makes a new project from a resizable design.
pub fn open_design(d: &Design, material: Material) -> (Project, DrawingId) {
    let mut p = Project { name: d.code.clone(), ..Default::default() };
    p.info.title = format!("{} {}", d.code, d.title);
    p.cost = cost_model();
    let id = p.add_drawing(&d.code, DrawingKind::OneUp(OneUp { material, show_dims: true, ..Default::default() }));
    d.add_to(&mut p, id);
    if let Some(s) = d.set {
        s.fill(&mut p, id);
    }
    (p, id)
}

/// The board that a design of that kind starts with.
pub fn board_for(b: Board) -> Material {
    let name = if b == Board::Corrugated { "B flute" } else { "GC1 300" };
    materials().into_iter().find(|m| m.name == name).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tayya_model::project::{outline, DefCache};

    fn board(d: &Design) -> Material {
        materials().into_iter().find(|m| m.is_corrugated() == (d.board == Board::Corrugated)).unwrap()
    }

    #[test]
    fn every_design_opens_without_problems_and_is_one_piece() {
        let mut cache = DefCache::default();
        let mut bad = Vec::new();
        for d in designs() {
            let (p, id) = open_design(d, board(d));
            let ev = p.evaluate(id, &mut cache);
            let n = outline(&p, &ev.objects).len();
            if !ev.problems.is_empty() || n != d.pieces {
                bad.push(format!("{}: {n} pieces, {:?}", d.code, ev.problems));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn every_design_can_be_resized() {
        let mut cache = DefCache::default();
        let mut bad = Vec::new();
        for d in designs() {
            let (mut p, id) = open_design(d, board(d));
            let before = p.evaluate(id, &mut cache).bbox();
            // A set follows the sizes of what stands in it. Small numbers there say how many.
            let is_size = |name: &str| matches!(name, "A" | "B" | "H" | "L" | "DL" | "S" | "S1" | "S2" | "PW" | "DM");
            for row in p.params.rows.iter_mut().filter(|r| r.group == "Main" && (d.set.is_some() || is_size(&r.name))) {
                let Some(v) = row.expr.parse::<f64>().ok().filter(|v| d.set.is_none() || *v > 12.0) else { continue };
                row.expr = (v * 1.5).to_string();
            }
            let ev = p.evaluate(id, &mut cache);
            let n = outline(&p, &ev.objects).len();
            if !ev.problems.is_empty() || n != d.pieces || ev.bbox().w() < before.w() * 1.15 {
                bad.push(format!("{}: {n} pieces, {:?}, width {} to {}", d.code, ev.problems, before.w(), ev.bbox().w()));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// Every size that a person sees has a name, does something, and the box has all of its own sizes.
    #[test]
    fn every_size_has_a_name_and_a_use() {
        let mut cache = DefCache::default();
        let mut bad = Vec::new();
        for d in designs() {
            let (mut p, id) = open_design(d, board(d));
            let shape = |ev: &tayya_model::project::Evaluated| format!("{:?}", ev.objects.iter().map(|o| (&o.geom, &o.fold)).collect::<Vec<_>>());
            let ev = p.evaluate(id, &mut cache);
            let before = shape(&ev);
            for (i, v) in ev.rows.iter().enumerate() {
                let r = p.params.rows[i].clone();
                let unused = size_names::is_unused(&r.name, d);
                let main = matches!(r.group.as_str(), "Main" | "Details") && !r.hidden || unused;
                if main && !unused && r.note.is_empty() && matches!(r.name.as_str(), "L" | "B" | "H") {
                    bad.push(format!("{} {}: {} has no name", d.code, d.title, r.name));
                }
                let (true, false, Ok(v)) = (main && (unused || !r.note.is_empty()), r.yes_no || d.set.is_some(), v) else { continue };
                p.params.rows[i].expr = if r.note.starts_with("Number") {
                    v + 1.0
                } else if *v == 0.0 {
                    5.0
                } else {
                    v * 0.96
                }
                .to_string();
                let same = shape(&p.evaluate(id, &mut cache)) == before;
                if same != unused {
                    bad.push(format!("{} {}: {} ({}) changes {}", d.code, d.title, r.name, r.note, if same { "nothing" } else { "the box" }));
                }
                p.params.rows[i] = r;
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn codes_are_unique() {
        let mut c: Vec<_> = designs().iter().map(|d| &d.code).collect();
        let n = c.len();
        c.sort();
        c.dedup();
        assert_eq!(n, c.len());
    }
}
