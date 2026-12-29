//! Cartons that ECMA has no number for: other lids, windows, tear strips, handles, dividers and
//! bodies with cut corners or sloping tops. The numbers are our own.
//!
//! What is special about a box is one table and how its ends close is another one. Each pair is a
//! design, because the ends decide on the machine and on the weight that the box can carry.

use super::ecma_a::{close, closure, find, first_letter_up, Closure, BOTTOM, TOP};
use super::{Board, Design};

const FOLDER: &str = "Folding carton/Special cartons";

fn new(no: u32, title: &str, folder: &str) -> Design {
    Design::new(&format!("FC {no}"), title, &format!("{FOLDER}/{folder}"), Board::Carton)
}

/// Body with a glued seam.
fn body(no: u32, title: &str, folder: &str) -> Design {
    new(no, title, folder).base("base4").on("glue_flap", 0, &["b0", "t0"])
}

fn sized(d: Design, a: i32, b: i32, h: i32) -> Design {
    d.set("A", a).set("B", b).set("H", h)
}

/// Lids that are not in the standard.
const LIDS: &[Closure] = &[
    closure(1, "tuck end with tongue lock", 3, "tongue_tuck", &[("LD", "B+d()")]),
    closure(2, "seal end that closes again", 3, "cereal_top", &[("SD", "B*0.74")]),
    closure(3, "tuck end with a double hang tab", 3, "tuck_hang2", &[]),
    closure(4, "pyramid top for a ribbon", 0, "pyramid_top", &[]),
    closure(5, "house roof top", 0, "house_top", &[]),
    closure(6, "top with two handles", 0, "twin_handle", &[]),
    closure(7, "milk carton top", 0, "gable_top", &[("GO", "No"), ("GH", "14")]),
    closure(8, "tuck end with a hole for the neck", 3, "tuck_top", &[("DH", "A*0.5-RDM*0.5-3")]),
    closure(9, "tuck end with a tear tab", 3, "tuck_top", &[]),
    closure(10, "tuck end with header", 3, "tuck_top", &[]),
    closure(11, "tuck end with a carry handle", 3, "tuck_top", &[]),
    closure(12, "lid with a pointed flap over the front", 0, "", &[]),
];

/// Bottoms that suit those lids: number in ECMA A and the panel that they hang on.
const BOTTOMS: &[(u8, u8)] = &[(20, 3), (10, 3), (12, 3), (50, 1), (55, 1), (60, 1)];

fn lids() -> Vec<Design> {
    let mut v = Vec::new();
    for lid in LIDS {
        for (i, (bottom, panel)) in BOTTOMS.iter().enumerate() {
            if (lid.no, *bottom) == (2, 50) {
                continue;
            }
            let b = find(*bottom);
            let title = format!("{}, {} bottom", first_letter_up(lid.name), b.name);
            let mut d = close(body(100 + u32::from(lid.no) * 10 + i as u32, &title, "Other lids"), b, *panel, BOTTOM, true);
            if lid.no == 12 {
                v.push(sized(envelope_lid(d), 110, 40, 150));
                continue;
            }
            d = d.on(lid.component, 0, TOP);
            for (n, e) in lid.with {
                d = d.with(n, e);
            }
            if lid.panel > 0 {
                d = d.with("LP", lid.panel);
            }
            let top = d.last();
            d = match lid.no {
                8 => d.on("round_hole", top, &["lid0", "lid1"]).with("RY", "B/2").set("RDM", 30),
                9 => d.on("tear_tab", 0, &["t0", "t1"]),
                10 => d.on("header_panel", 0, &["t0", "t1"]),
                11 => {
                    // The front goes up and comes down again behind itself, with a grip in both layers.
                    d = d.on("leaf", 0, &["t0", "t1"]).with("LH", "HA").with("LA", 0).with("LN", 6).set("HA", 65);
                    let up = d.last();
                    d = d.on("leaf", up, &["l1", "r1"]).with("LH", "HA-1").with("LA", 180).with("LS", 6).with("LI", 1).with("LN", 5);
                    let down = d.last();
                    d.on("hand_hole", up, &["l1", "r1"])
                        .with("HE", "HA*0.45")
                        .on("hand_hole", down, &["r0", "l0"])
                        .with("HE", "HA*0.45")
                        .set("HW", 70)
                        .set("HH", 24)
                }
                _ => d,
            };
            d = d.on("front_here", 0, &["t0", "t1"]);
            v.push(match lid.no {
                2 => sized(d, 160, 55, 230),
                3 => sized(d, 80, 40, 120),
                4 => sized(d, 80, 80, 90),
                5 => sized(d, 110, 80, 80),
                6 | 7 if lid.no == 7 => sized(d, 80, 80, 150),
                6 => sized(d, 160, 90, 110),
                11 => sized(d, 170, 80, 200).note("HA is the height of the handle."),
                8 => sized(d, 80, 80, 260),
                _ => sized(d, 70, 45, 120),
            });
        }
    }
    v
}

/// The lid goes on over the front as a pointed flap, like an envelope. A sticker or a ribbon closes it.
fn envelope_lid(mut d: Design) -> Design {
    for ends in [["t1", "t2"], ["t3", "t4"]] {
        d = d.on("leaf", 0, &ends).with("LH", "min(B*0.8,A*0.45)").with("LS", 3).with("LO", 1).with("LQ", 5).with("LR", 4).with("LN", 4);
    }
    d = d.on("leaf", 0, &["t2", "t3"]).with("LH", "B+d()").with("LS", 5).with("LN", 1);
    let lid = d.last();
    d = d.on("point_flap", lid, &["l1", "r1"]).with("LA", 90).with("LS", 6).with("LO", -1).set("PFH", "min(A*0.55,H*0.6)");
    d.on("front_here", 0, &["t0", "t1"])
}

/// The usual pairs of ends: name, bottom and its panel, top and its panel.
const ENDS: &[(&str, (u8, u8), (u8, u8))] = &[
    ("straight tuck ends", (20, 3), (20, 3)),
    ("reverse tuck ends", (20, 1), (20, 3)),
    ("tuck top, snap-lock bottom", (55, 1), (20, 3)),
    ("tuck top, crash-lock bottom", (60, 1), (20, 3)),
    ("glued ends", (10, 3), (10, 3)),
    ("hang tab, tuck bottom", (20, 3), (21, 3)),
    ("tuck top, glued bottom", (10, 3), (20, 3)),
];

/// `turned` hangs the lids on the first panel, when the third one is the front.
fn close_both(d: Design, ends: usize, turned: bool) -> Design {
    let (_, b, t) = ENDS[ends];
    let on = |panel: u8| if turned { 4 - panel } else { panel };
    let d = close(d, find(b.0), on(b.1), BOTTOM, true);
    close(d, find(t.0), on(t.1), TOP, false)
}

/// What is cut into the body: number, name, folder, the ends it makes sense with, size.
type Feature = (u32, &'static str, &'static str, &'static [usize], [i32; 3]);

const FEATURES: &[Feature] = &[
    (300, "Window in the front", "Windows", &[0, 1, 2, 3, 4, 5, 6], [80, 45, 130]),
    (310, "Window around a corner", "Windows", &[0, 1, 2, 3, 4, 5, 6], [80, 60, 130]),
    (320, "Window in three panels", "Windows", &[0, 1, 2, 3, 4, 6], [80, 60, 130]),
    (330, "Window in the front and back", "Windows", &[0, 1, 2, 3, 4], [80, 45, 130]),
    (340, "Round window in the front", "Windows", &[0, 1, 2, 3, 4, 5, 6], [80, 45, 130]),
    (350, "Window with a round top in the front", "Windows", &[0, 1, 2, 3, 4, 5, 6], [80, 45, 130]),
    (360, "Oval window in the front", "Windows", &[0, 1, 2, 3, 5, 6], [80, 45, 130]),
    (370, "Heart window in the front", "Windows", &[0, 1, 2, 3, 6], [90, 45, 110]),
    (380, "Window in the lid", "Windows", &[0, 1, 2, 3, 6], [120, 90, 70]),
    (390, "Window over the front and the lid", "Windows", &[0, 1, 2, 3, 6], [110, 80, 90]),
    (400, "Tear strip around the box", "Tear strips and openings", &[2, 3, 4, 6], [90, 60, 180]),
    (410, "Perforated flip top", "Tear strips and openings", &[2, 3, 4, 6], [90, 40, 130]),
    (420, "Perforated opening in the front", "Tear strips and openings", &[0, 1, 2, 3, 4, 6], [80, 50, 140]),
    (430, "Pour spout in the side", "Tear strips and openings", &[2, 3, 4], [130, 60, 200]),
    (440, "Front and top tear off for the shelf", "Tear strips and openings", &[0, 2, 3, 4, 6], [120, 160, 150]),
    (450, "Coin slot in the lid", "Tear strips and openings", &[0, 1, 2, 3, 6], [80, 80, 100]),
    (460, "Tear-out corner at the bottom", "Tear strips and openings", &[0, 1, 2, 3, 4, 6], [90, 60, 180]),
    (470, "Air slots in the sides", "Tear strips and openings", &[0, 2, 3, 4, 6], [160, 110, 90]),
    (480, "Splits into two boxes", "Tear strips and openings", &[0, 2, 3, 4], [90, 50, 180]),
    (490, "Thumb cut in the front", "Tear strips and openings", &[0, 1, 2, 3, 6], [70, 25, 100]),
    (500, "Hand holes in the front and back", "Handles and hangers", &[2, 3, 4], [220, 110, 190]),
    (510, "Fifth panel with a hanger", "Handles and hangers", &[0, 2, 3, 4], [90, 40, 130]),
    (530, "Strap handle in the lid", "Handles and hangers", &[2, 3, 6], [200, 110, 130]),
    (520, "Built-in divider", "Dividers inside", &[0, 1, 2, 3, 4], [110, 60, 110]),
];

fn features() -> Vec<Design> {
    let mut v = Vec::new();
    for (no, name, folder, ends, [a, b, h]) in FEATURES {
        for e in ends.iter().copied() {
            let title = format!("{name}, {}", ENDS[e].0);
            // Lids that hang on the third panel tuck in at the first one, so that is the front.
            let mut d = if *no == 510 { new(no + e as u32, &title, folder).base("base4").with("B1", "B+d()") } else { body(no + e as u32, &title, folder) };
            if *no == 520 {
                // The seam goes on inside: along the side, along the back, then across the box.
                d.uses.pop();
                for (i, (depth, step)) in [("B-1", 1), ("A/2", 1), ("B-4*d()-1", 1)].into_iter().enumerate() {
                    let ends = if i == 0 { ["b0", "t0"] } else { ["l1", "r1"] };
                    d = d.on("leaf", i, &ends).with("LH", depth).with("LS", step).with("LI", if i == 0 { "d()+0.5" } else { "0" }).with("LO", 1).with("LN", 5);
                }
                d = d.on("leaf", 3, &["l1", "r1"]).with("LH", 12).with("LS", 1).with("LQ", 6).with("LN", 7);
            }
            d = close_both(d, e, matches!(no, 320 | 390));
            d = match no {
                300 | 330 => {
                    d = window(d, ["t0", "t1"]);
                    if *no == 330 {
                        window(d, ["t2", "t3"])
                    } else {
                        d
                    }
                }
                310 => d.on("window_two", 0, &["t0", "t1", "t2"]),
                320 => d.on("window_three", 0, &["t1", "t2", "t3", "t4"]),
                340 => d.on("round_hole", 0, &["t0", "t1"]).with("RY", "0-H*0.48").with("RDM", "min(A*0.7,H*0.6)"),
                350 => d.on("arch_window", 0, &["t0", "t1"]),
                360 => d.on("oval_window", 0, &["t0", "t1"]),
                370 => d.on("heart_window", 0, &["t0", "t1"]),
                380 | 450 | 530 => {
                    let lid = d.uses.iter().rposition(|u| u.component == "tuck_top").expect("a lid");
                    if *no == 380 {
                        d.uses[lid].binds.push(("DH", "A*0.13".into()));
                    }
                    match no {
                        380 => d.on("window", lid, &["lid1", "lid0"]).with("WW", "W*0.7").with("WH", "B*0.6").with("WY", "B*0.2"),
                        450 => d.on("coin_slot", lid, &["lid0", "lid1"]),
                        _ => d.on("strap", lid, &["lid1", "lid0"]).with("STY", "B/2"),
                    }
                }
                390 => {
                    // Short dust flaps stay out of the window.
                    d = d.with("DH", "A*0.18");
                    d.on("window_over", 0, &["t0", "t1"])
                }
                460 => d.on("corner_out", 0, &["t0", "t1", "t2"]),
                470 => d.on("vent_slots", 0, &["t1", "t2"]).on("vent_slots", 0, &["t3", "t4"]),
                480 => {
                    d = d.on("tear_ring", 0, TOP).with("TRY", "H/2");
                    let ring = d.uses.pop().expect("just added");
                    d.uses.insert(1, ring);
                    d
                }
                490 => d.on("thumb_cut", 0, &["t0", "t1"]),
                400 => {
                    // Before the glue flap, or the part above the strip would hang on that flap.
                    d = d.on("zip_strip", 0, TOP);
                    let strip = d.uses.pop().expect("just added");
                    d.uses.insert(1, strip);
                    d
                }
                410 => d.on("flip_perf", 0, TOP),
                420 => d.on("tear_open", 0, &["t0", "t1"]),
                430 => d.on("pour_spout", 0, &["t1", "t2"]),
                440 => d.on("tear_shelf", 0, TOP),
                500 => d.on("hand_hole", 0, &["t0", "t1"]).on("hand_hole", 0, &["t2", "t3"]).set("HE", 40).set("HW", 80),
                510 => d.on("fifth_panel", 0, &["t4", "b4"]),
                _ => d,
            };
            let front = match no {
                310 | 460 => ["t1", "t2"],
                320 | 430 | 510 => ["t2", "t3"],
                _ => ["t0", "t1"],
            };
            v.push(sized(d.on("front_here", 0, &front), *a, *b, *h));
        }
    }
    v
}

fn window(d: Design, on: [&str; 2]) -> Design {
    d.on("window", 0, &on).with("WW", "W*0.7").with("WH", "H*0.6").with("WY", "H*0.2")
}

/// Bodies that aren't rectangular: every lid has to follow the shape.
fn shapes() -> Vec<Design> {
    let mut v = Vec::new();
    for (i, (bottom, panel)) in BOTTOMS.iter().enumerate() {
        let b = find(*bottom);
        let d = new(600 + i as u32, &format!("Sloping top, {} bottom", b.name), "Shaped bodies").base("slope_body").on("glue_flap", 0, &["b0", "t0"]);
        let mut d = close(d, b, *panel, BOTTOM, true);
        // How far the lid leans, and its length down the slope.
        let (lean, long) = ("atan2(H-HF,B)", "sqrt(B^2+(H-HF)^2)-d()");
        for ends in [["t1", "t2"], ["t3", "t4"]] {
            d = d.on("leaf", 0, &ends).with("LH", "min(B*0.6,A*0.45)").with("LS", 3).with("LO", 1).with("LQ", 5).with("LR", 4).with("LN", 4);
        }
        d = d.on("leaf", 0, &["t2", "t3"]).with("LH", long).with("LA", format!("90+{lean}")).with("LS", 5).with("LN", 1);
        let lid = d.last();
        d = d.on("leaf", lid, &["l1", "r1"]).with("LH", 16).with("LA", format!("90-{lean}")).with("LS", 4).with("LR", 9).with("LN", 2);
        v.push(sized(d, 80, 60, 130).note("HF is the height at the front."));
    }
    for (i, (name, top, bottom)) in SHAPED_ENDS.iter().enumerate() {
        let both = [("t", *top, false), ("b", *bottom, true)];
        v.push(bevel(610 + i as u32, &format!("Four cut corners, {name}"), true, both));
        v.push(bevel(620 + i as u32, &format!("Two cut corners at the front, {name}"), false, both));
        v.push(trapezoid(630 + i as u32, &format!("Narrower at the back, {name}"), both));
    }
    v
}

/// Name, and whether the top and the bottom have a tuck. The others are glued.
const SHAPED_ENDS: &[(&str, bool, bool)] = &[("tuck ends", true, true), ("glued ends", false, false), ("tuck top, glued bottom", true, false)];

/// Letter of the points on that end, whether it has a tuck, whether it is the bottom.
type End = (&'static str, bool, bool);

fn yes(b: bool) -> &'static str {
    if b {
        "Yes"
    } else {
        "No"
    }
}

/// Puts a part on side `i` of an end.
fn on_side(d: Design, component: &'static str, (letter, _, down): End, i: usize) -> Design {
    let d = d.on(component, 0, &[format!("{letter}{i}"), format!("{letter}{}", i + 1)]);
    if down {
        d.mirrored()
    } else {
        d
    }
}

fn bevel(no: u32, title: &str, four: bool, ends: [End; 2]) -> Design {
    let mut d = new(no, title, "Shaped bodies").base("bevel_body").with("CN", if four { 4 } else { 2 });
    d = d.on("glue_flap", 0, &["b1", "t1"]).with("FA", 45);
    for e in ends {
        for side in [3, 7] {
            d = on_side(d, "leaf", e, side).with("LH", "min(B*0.5,A*0.4)").with("LS", 3).with("LO", 2).with("LQ", 6).with("LR", 4).with("LN", 4);
        }
        if !e.1 {
            d = on_side(d, "bevel_lid", e, 1).with("LSS", 4).with("LT", "No").with("KF", yes(four));
        }
        d = on_side(d, "bevel_lid", e, 5).with("LT", yes(e.1)).with("KN", yes(four));
    }
    sized(d, 90, 60, 130).set("CC", 14).note("CC is the size of the cut corners.")
}

fn trapezoid(no: u32, title: &str, ends: [End; 2]) -> Design {
    let mut d = new(no, title, "Shaped bodies").base("trap_body").on("glue_flap", 0, &["b0", "t0"]).with("FA", "180-atan2(B,(A-AK)/2)");
    for e in ends {
        for side in [1, 3] {
            // The front corners are sharp, so the flap leans away from them.
            let (sharp, blunt) = ("LH*(A-AK)/2/B+3", "3");
            let (left, right) = if side == 1 { (sharp, blunt) } else { (blunt, sharp) };
            d = on_side(d, "skew_flap", e, side).with("LH", "min(B*0.5,(A+AK)*0.17)").with("LO", 2).with("QL", left).with("QR", right);
        }
        d = on_side(d, "trap_lid", e, 0).with("WF", "AK-1").with("LT", yes(e.1));
        if !e.1 {
            d = on_side(d, "leaf", e, 2).with("LH", "B*0.6").with("LS", 4).with("LO", 1).with("LQ", 1).with("LN", 7);
        }
    }
    sized(d, 120, 80, 60).set("AK", "A*0.5").note("AK is the length at the back.")
}

pub fn all() -> Vec<Design> {
    [lids(), features(), shapes()].concat()
}
