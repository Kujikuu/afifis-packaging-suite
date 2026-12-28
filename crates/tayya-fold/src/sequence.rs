use crate::structure::Structure;
use std::collections::{BTreeMap, HashMap};
use tayya_model::{HingeKey, Model3D, Phase, Step};

/// Angle of every fold line, in degrees.
pub type Angles = HashMap<HingeKey, f64>;

/// The folding order that the creases themselves suggest: lower steps first.
pub fn auto_phases(s: &Structure, names: &dyn Fn(usize) -> String) -> Vec<Phase> {
    let mut steps: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    for (i, h) in s.hinges.iter().enumerate() {
        if h.bends && h.info.angle.abs() > 0.01 {
            steps.entry(h.info.step).or_default().push(i);
        }
    }
    let roots = (0..s.pieces).filter_map(|p| s.best_root(p));
    let moves: HashMap<usize, usize> = roots.flat_map(|r| s.tree(r).links).map(|(child, hinge, _)| (hinge, child)).collect();
    let mut phases = vec![Phase { name: "Production".into(), steps: vec![] }, Phase { name: "Usage".into(), steps: vec![] }];
    for (n, (step, list)) in steps.iter().enumerate() {
        // The panel farther from the base is the one that moves.
        let mut moving: Vec<String> = list
            .iter()
            .map(|&i| {
                let h = &s.hinges[i];
                names(moves.get(&i).copied().unwrap_or(h.b))
            })
            .collect();
        moving.sort();
        moving.dedup();
        let what = tayya_model::naming::summary(&moving);
        let st = Step {
            name: format!("Step {}: {what}", n + 1),
            time: 1.0,
            folds: list.iter().map(|&i| (s.hinges[i].key, s.hinges[i].info.angle)).collect(),
            view: None,
        };
        phases[usize::from(*step > 1)].steps.push(st);
    }
    phases.retain(|p| !p.steps.is_empty());
    phases
}

/// The phases to show: the person's own, or the automatic ones.
pub fn phases_of(m: &Model3D, s: &Structure, names: &dyn Fn(usize) -> String) -> Vec<Phase> {
    if m.phases.is_empty() {
        auto_phases(s, names)
    } else {
        m.phases.clone()
    }
}

pub fn total_time(phases: &[Phase]) -> f64 {
    phases.iter().flat_map(|p| &p.steps).map(|s| s.time).sum()
}

/// Angles at a moment of the animation. Folds ease in and out.
pub fn state_at(phases: &[Phase], time: f64) -> Angles {
    let mut now = Angles::new();
    let mut t = time;
    for step in phases.iter().flat_map(|p| &p.steps) {
        if t <= 0.0 {
            break;
        }
        let k = if step.time <= 0.0 { 1.0 } else { (t / step.time).min(1.0) };
        let k = k * k * (3.0 - 2.0 * k);
        for (h, to) in &step.folds {
            let from = now.get(h).copied().unwrap_or(0.0);
            now.insert(*h, from + (to - from) * k);
        }
        t -= step.time;
    }
    now
}

/// Moment at which a step ends, counting steps over all phases.
pub fn end_of_step(phases: &[Phase], index: usize) -> f64 {
    phases.iter().flat_map(|p| &p.steps).take(index + 1).map(|s| s.time).sum()
}
