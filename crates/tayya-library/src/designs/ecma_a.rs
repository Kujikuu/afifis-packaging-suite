//! ECMA group A: cartons with one long glue seam. Any bottom goes with any top.

use super::{Board, Design};

pub(super) const TOP: &[&str] = &["t0", "t1", "t2", "t3", "t4"];
pub(super) const BOTTOM: &[&str] = &["b0", "b1", "b2", "b3", "b4"];

/// One way to close an end of the carton.
pub(super) struct Closure {
    /// Its number in the ECMA code.
    pub no: u8,
    pub name: &'static str,
    /// Panel that the last flap hangs on, as the code writes it. 0 when there isn't one.
    pub panel: u8,
    pub component: &'static str,
    /// What sets it apart from the other closures made with the same component.
    pub with: &'static [(&'static str, &'static str)],
}

pub(super) const fn closure(no: u8, name: &'static str, panel: u8, component: &'static str, with: &'static [(&'static str, &'static str)]) -> Closure {
    Closure { no, name, panel, component, with }
}

/// Lids that have a tuck or are glued hang on the third panel, the others on the first one.
const CLOSURES: &[Closure] = &[
    closure(1, "open", 0, "", &[]),
    closure(10, "full overlap seal end", 3, "seal_end", &[]),
    closure(11, "seal end with a short inner flap", 3, "seal_end", &[("SN", "B*0.45")]),
    closure(12, "seal end with four short flaps", 3, "seal_end", &[("SD", "B*0.5+7"), ("SN", "B*0.5+7"), ("SI", "min(B*0.45,A*0.4)")]),
    closure(15, "seal end with header", 3, "seal_hang", &[]),
    closure(20, "tuck end", 3, "tuck_top", &[]),
    closure(21, "tuck end with hang tab", 3, "tuck_hang", &[]),
    closure(30, "tuck end with slit lock", 3, "tuck_scissor", &[]),
    closure(40, "winged lid", 3, "wing_top", &[("WM", "0")]),
    closure(41, "winged lid with dust flaps", 3, "wing_top", &[("WM", "1"), ("WX", "min(12,B*0.25)")]),
    closure(45, "winged lid with dustproof flap", 1, "wing_top", &[("WM", "2")]),
    closure(50, "claw lock", 1, "claw_lock", &[]),
    closure(55, "snap-lock", 1, "snap_lock", &[]),
    closure(56, "full flap with claw lock", 1, "claw_lock", &[("KY", "B*0.55"), ("KD", "B-d()")]),
    closure(60, "crash-lock", 0, "crash_lock", &[]),
    closure(61, "crash-lock with cover flap", 1, "crash_lock", &[("CV", "Yes")]),
    closure(70, "sealed webbed end", 0, "web_seal", &[]),
    closure(75, "gable top with handle", 3, "gable_top", &[]),
    closure(80, "recessed tuck end", 3, "recess_tuck", &[]),
    closure(82, "rosette", 0, "petal", &[]),
];

/// These have no number of their own as a bottom.
const TOP_ONLY: &[u8] = &[15, 21, 75];
/// Pairs that the standard doesn't list.
const NOT_LISTED: &[(u8, u8)] = &[(1, 82), (12, 56), (56, 55), (56, 80), (56, 82), (60, 56), (60, 60), (60, 61), (80, 11), (80, 56), (82, 56)];

pub(super) fn find(no: u8) -> &'static Closure {
    CLOSURES.iter().find(|c| c.no == no).expect("closure numbers in this file")
}

pub(super) fn first_letter_up(t: &str) -> String {
    let mut s = t.to_string();
    s[..1].make_ascii_uppercase();
    s
}

fn title(b: &Closure, t: &Closure) -> String {
    match (b.no, t.no) {
        (1, 1) => "Sleeve".into(),
        (20, 20) if b.panel == t.panel => "Straight tuck end".into(),
        (20, 20) => "Reverse tuck end".into(),
        (_, 1) => format!("Open top, {} bottom", b.name),
        (1, _) => format!("{}, open bottom", first_letter_up(t.name)),
        (x, y) if x == y => format!("{}, top and bottom", first_letter_up(t.name)),
        _ => format!("{}, {} bottom", first_letter_up(t.name), b.name),
    }
}

/// Adds one closed end to the carton.
pub(super) fn close(mut d: Design, c: &Closure, panel: u8, ends: &'static [&'static str], bottom: bool) -> Design {
    let finish = |mut d: Design| {
        if bottom {
            d = d.mirrored();
        }
        for (n, v) in c.with {
            d = d.with(n, v);
        }
        d
    };
    if c.component.is_empty() {
        return d;
    }
    if c.no == 82 {
        // One petal on each panel.
        for i in 0..4 {
            d = finish(d.on(c.component, 0, &ends[i..i + 2])).with("PC", if i % 2 == 0 { "B/2" } else { "A/2" });
        }
        return d;
    }
    d = finish(d.on(c.component, 0, ends));
    if matches!(c.no, 70 | 75) {
        return d;
    }
    d.with("LP", if panel == 3 { 3 } else { 1 })
}

fn carton(b: &Closure, t: &Closure, bottom_panel: u8, top_panel: u8) -> Design {
    let code = format!("A{:02}.{:02}.{bottom_panel:02}.{top_panel:02}", b.no, t.no);
    let name = if (b.no, t.no) == (20, 20) && bottom_panel != top_panel { "Reverse tuck end".into() } else { title(b, t) };
    let folder = format!("Folding carton/ECMA A, long seam/{}", if t.no == 1 { "Open top".into() } else { first_letter_up(t.name) });
    let mut d = Design::new(&code, &name, &folder, Board::Carton).base("base4").on("glue_flap", 0, &["b0", "t0"]);
    d = close(d, b, bottom_panel, BOTTOM, true);
    d = close(d, t, top_panel, TOP, false);
    let (x, y, z) = match t.no {
        75 => (160, 90, 110),
        10..=15 => (120, 50, 170),
        21 => (75, 35, 110),
        _ if b.no >= 50 => (90, 60, 140),
        _ => (70, 45, 120),
    };
    d.set("A", x).set("B", y).set("H", z)
}

pub fn all() -> Vec<Design> {
    let mut v = Vec::new();
    for t in CLOSURES {
        for b in CLOSURES.iter().filter(|b| !TOP_ONLY.contains(&b.no) && !NOT_LISTED.contains(&(b.no, t.no))) {
            v.push(carton(b, t, b.panel, t.panel));
        }
        // The same boxes with the lids on other panels.
        for (b, bp, tp) in match t.no {
            20 => vec![(20, 1, 1), (20, 1, 3), (20, 3, 1), (10, 3, 1), (55, 1, 1), (60, 0, 1)],
            21 => vec![(20, 3, 1), (55, 1, 1)],
            50 => vec![(20, 3, 3), (50, 3, 3), (55, 1, 3), (60, 0, 3)],
            10 => vec![(20, 1, 3), (10, 1, 3)],
            _ => vec![],
        } {
            v.push(carton(find(b), t, bp, tp));
        }
    }
    v
}
