//! Boxes for takeaway food, and carriers for bottles, cans and cups. The numbers are our own.

use super::blank::{piece, tray, Piece};
use super::ecma_a::{BOTTOM, TOP};
use super::{Board, Design};

const FOOD: &str = "Folding carton/Takeaway food";
const CARRY: &str = "Folding carton/Bottle and cup carriers";

fn food(no: u32, title: &str) -> Design {
    Design::new(&format!("FB {no}"), title, FOOD, Board::Carton)
}

/// How a box with leaning sides closes at one end.
#[derive(Clone, Copy, PartialEq)]
enum End {
    Open,
    Glued,
    Tuck,
    /// Four flaps that meet, with holes for a cord or a wire in the sides.
    Meet,
    Wavy,
    /// High at the back and low at the front, for fries.
    Reach,
}

/// Puts a part on side `i` of an end, counted from 1.
fn on(d: Design, component: &'static str, bottom: bool, i: usize) -> Design {
    let p = if bottom { "b" } else { "t" };
    let d = d.on(component, 0, &[format!("{p}{i}"), format!("{p}{}", i + 1)]);
    if bottom {
        d.mirrored()
    } else {
        d
    }
}

fn close(mut d: Design, end: End, bottom: bool) -> Design {
    // The sides lean, so no flap folds by exactly 90 degrees.
    let sign = if bottom { "-" } else { "+" };
    let (long, wide) = if bottom { ("A", "B") } else { ("A2", "B2") };
    let main = format!("90{sign}atan((B2-B)/2/H)");
    let side = format!("90{sign}atan((A2-A)/2/H)");
    let flap = |d: Design, i: usize, depth: &str, step: u8, name: u8| {
        let angle = if i % 2 == 1 { &main } else { &side };
        // Beside sides that lean, the flaps come closer to each other.
        let slant = if name == 4 { format!("3+({depth})*tan(atan(abs(A2-A)/2/H)+atan(abs(B2-B)/2/H))") } else { "0".into() };
        on(d, "leaf", bottom, i).with("LH", depth).with("LA", angle).with("LS", step).with("LN", name).with("LQ", slant).with("LO", 5 - step).with("LI", 0.5)
    };
    match end {
        End::Open => return d,
        End::Wavy => {
            for i in 1..=4 {
                d = on(d, "wave_edge", bottom, i);
            }
            return d;
        }
        End::Reach => return on(on(d, "low_front", bottom, 1), "high_back", bottom, 3),
        _ => {}
    }
    let dust = format!("min({long}*0.45,{wide}*0.8)");
    d = flap(d, 2, &dust, 3, 4);
    d = flap(d, 4, &dust, 3, 4);
    match end {
        End::Glued => flap(flap(d, 1, &format!("{wide}-1"), 4, 7), 3, &format!("{wide}-d()"), 5, 7),
        End::Meet => flap(flap(d, 1, &format!("{wide}/2-0.5"), 5, 1), 3, &format!("{wide}/2-0.5"), 5, 1)
            .on("round_hole", 0, &["t2", "t3"])
            .with("RY", -10)
            .with("RDM", 5)
            .on("round_hole", 0, &["t4", "t5"])
            .with("RY", -10)
            .with("RDM", 5),
        _ => {
            d = flap(d, 3, &format!("{wide}-d()"), 5, 1);
            let lid = d.last();
            let lean = format!("90{}atan((B2-B)/2/H)", if bottom { "-" } else { "+" });
            d = d.on("leaf", lid, &["l1", "r1"]);
            let d = if bottom { d.mirrored() } else { d };
            d.with("LH", 16).with("LA", lean).with("LS", 4).with("LR", 9).with("LN", 2)
        }
    }
}

/// Number, title, top, bottom, then length and width below, length and width above, height.
type Taper = (u32, &'static str, End, End, [i32; 5]);

const TAPERS: &[Taper] = &[
    (101, "Popcorn box, wavy edge, glued bottom", End::Wavy, End::Glued, [90, 90, 125, 125, 170]),
    (102, "Popcorn box, wavy edge, tuck bottom", End::Wavy, End::Tuck, [90, 90, 125, 125, 170]),
    (103, "Fries box, raised back, glued bottom", End::Reach, End::Glued, [80, 40, 105, 55, 95]),
    (104, "Fries box, raised back, tuck bottom", End::Reach, End::Tuck, [80, 40, 105, 55, 95]),
    (105, "Noodle box, tuck top, glued bottom", End::Tuck, End::Glued, [75, 60, 100, 85, 100]),
    (106, "Noodle box, lids that meet, glued bottom", End::Meet, End::Glued, [75, 60, 100, 85, 100]),
    (107, "Flower pot cover, glued bottom", End::Open, End::Glued, [90, 90, 125, 125, 110]),
    (108, "Flower pot cover, tuck bottom", End::Open, End::Tuck, [90, 90, 125, 125, 110]),
    (109, "Tower box, narrower at the top, tuck ends", End::Tuck, End::Tuck, [90, 90, 60, 60, 150]),
    (110, "Tower box, narrower at the top, glued bottom", End::Tuck, End::Glued, [90, 90, 60, 60, 150]),
    (111, "Box that leans at the front and the back, tuck ends", End::Tuck, End::Tuck, [120, 40, 120, 80, 100]),
    (114, "Bucket with a cord, glued bottom", End::Open, End::Glued, [110, 90, 140, 120, 130]),
    (115, "Popcorn box with hand holes", End::Open, End::Glued, [120, 100, 170, 140, 190]),
    (116, "Noodle box with a window", End::Tuck, End::Glued, [75, 60, 100, 85, 100]),
];

fn tapers() -> Vec<Design> {
    let mut v = Vec::new();
    for (no, title, top, bottom, [a, b, a2, b2, h]) in TAPERS {
        let mut d = food(*no, title).base("taper_body");
        let turn = "acos((A2-A)*(B2-B)/4/sqrt((H^2+(A2-A)^2/4)*(H^2+(B2-B)^2/4)))";
        d = d.on("glue_flap", 0, &["b1", "t1"]).with("FA", turn);
        d = close(close(d, *bottom, true), *top, false);
        d = match no {
            114 => {
                for i in [2, 4] {
                    d = on(d, "round_hole", false, i).with("RY", -12).with("RDM", 6);
                }
                d
            }
            115 => on(on(d, "hand_hole", false, 2), "hand_hole", false, 4).set("HE", 25).set("HW", 70),
            116 => on(d, "window", false, 1).with("WW", "W*0.55").with("WH", "H*0.5").with("WY", "H*0.25"),
            _ => d,
        };
        // Sizes at the top follow the ones below.
        d = d.set("A", a).set("B", b).set("H", h).set("A2", format!("A*{:.3}", f64::from(*a2) / f64::from(*a)));
        v.push(d.set("B2", format!("B*{:.3}", f64::from(*b2) / f64::from(*b))).note("A2 and B2 are the sizes at the top."));
    }
    v
}

/// Boxes for one slice of pizza or cake.
fn slices() -> Vec<Design> {
    let mut v = Vec::new();
    for (no, title, lid) in [(201, "Slice tray, open", false), (202, "Slice box with a lid", true), (203, "Slice box with a window", true)] {
        // Half of the pointed angle.
        let half = "atan(B/2/L)";
        let mut d = food(no, title).base("wedge_base");
        for (side, step) in [(["p1", "p2"], 3), (["p2", "p3"], 3), (["p3", "p1"], 2)] {
            d = d.on("wall", 0, &side).with("ST", step);
        }
        let (back, left) = (3, 1);
        for ends in [["l0", "l1"], ["r1", "r0"]] {
            d = d.on("corner_tab", back, &ends).with("FA", format!("90+{half}")).with("CA", 25);
        }
        d = d.on("corner_tab", left, &["r1", "r0"]).with("FA", format!("180-2*{half}")).with("CA", 25).set("CT", 13);
        if lid {
            d = d.on("wedge_lid", back, &["l1", "r1"]);
            let top = d.last();
            for ends in [["q1", "q2"], ["q2", "q3"]] {
                d = d.on("lid_flap", top, &ends).with("FT", 14).with("FQ", 65);
            }
            if no == 203 {
                d = d.on("round_hole", top, &["q3", "q1"]).with("RY", "0-L*0.36").with("RDM", "min(B*0.4,L*0.38)");
            }
        }
        v.push(d.set("L", 220).set("B", 190).set("H", 38));
    }
    for (no, title, open) in [(210, "Sandwich wedge with a window", true), (211, "Sandwich wedge with a tear strip", false)] {
        // The base and the back are the short sides, the front leans between them.
        let front = if open { "window=B*0.12" } else { "strip=B*0.25" };
        let mut d = tray(food(no, title), "L", "B", &format!("T wall=B:s3 lid=B*sqrt(2)-2*d():a135:s4 {front} glue=18:a135:s5:o-1"));
        for (ends, left) in [(["bl", "tl"], "No"), (["tr", "br"], "Yes")] {
            d = d.on("right_triangle", 0, &ends).with("SF", left).with("TRH", "B").with("LS", 2);
        }
        v.push(d.set("L", 75).set("B", 125).set("WW", "L*0.72").set("WH", "B"));
    }
    // Up and down in turn. The first and the last panel lie on the table.
    let zigzag = format!("pad=H:a75 {}pad=H:a-150", "pad=H:a-150 pad=H:a150 ".repeat(2));
    let d = tray(food(220, "Taco holder, three places"), "L", "B", &format!("R {zigzag} pad=20:a75"));
    v.push(d.set("L", "20").set("B", 110).set("H", 55).note("H is the length of a slope."));
    v
}

/// A tray with something to put in it.
fn with_insert(d: Design, outer: &str, length: &str, width: &str, inner: &str) -> Design {
    let (d, r) = piece(d, None, &Piece { base: "panel", length: "L", width: "B", level: 0, upside_down: false, sides: outer });
    piece(d, Some(&r), &Piece { base: "panel", length, width, level: 1, upside_down: true, sides: inner }).0
}

fn inserts() -> Vec<Design> {
    let lidded = "T wall=H {tab=20} lid=B-d() {ear=30:r9:o2} window=B*0.2 tuck=30:r9 B wall=H {tab=20} L wall=H R wall=H";
    let open = "T wall=H {tab=20} B wall=H {tab=20} L wall=H R wall=H";
    let holes = |rows: u8| format!("T holes=DM:n{rows} pad=HI:a90 B pad=HI:a90 L pad=HI:a90 R pad=HI:a90");
    let round = |d: Design, note: &str| d.set("WW", "L*0.7").set("WH", "B*0.6").set("DM", 80).set("ND", "DM*0.68").set("HI", 25).note(note);
    let words = "DM is the room for one cake, ND its hole, HI the height of the insert.";
    let mut v = vec![
        round(
            with_insert(food(301, "Cupcake box, one row, with insert"), lidded, "L-2", "B-2", &holes(1)).set("L", "3*DM").set("B", "DM+5").set("H", 95),
            words,
        ),
        round(
            with_insert(food(302, "Cupcake box, two rows, with insert"), lidded, "L-2", "B-2", &holes(2)).set("L", "3*DM").set("B", "2*DM").set("H", 95),
            words,
        ),
        round(
            with_insert(food(303, "Cupcake box, three rows, with insert"), lidded, "L-2", "B-2", &holes(3)).set("L", "4*DM").set("B", "3*DM").set("H", 95),
            words,
        ),
        round(with_insert(food(304, "Cone tray with holes"), open, "L-2", "B-2", &holes(2)).set("L", "3*DM").set("B", "2*DM").set("H", 60), words)
            .set("DM", 60)
            .set("ND", "DM*0.47")
            .set("HI", 55),
    ];
    for (no, title, inner, l, b) in [
        (310, "Food tray with two compartments", "T pad=H-3:a90 B pad=H-3:a90", "14", "B-2"),
        (311, "Food box with a raised platform", "T pad=HI:a90 B pad=HI:a90", "L-2", "B-2"),
    ] {
        let outer = if no == 310 { open } else { lidded };
        let mut d = with_insert(food(no, title), outer, l, b, inner);
        d = d.set("L", 200).set("B", 140).set("H", if no == 310 { 45 } else { 70 });
        v.push(if no == 311 { d.set("HI", 18).set("WW", "L*0.7").set("WH", "B*0.6").note("HI is the height of the platform.") } else { d });
    }
    v
}

fn carrier(no: u32, title: &str) -> Design {
    Design::new(&format!("BC {no}"), title, CARRY, Board::Carton)
}

/// Goods in rows: how many, their diameter, and their height where it matters.
fn rows(d: Design, count: i32, diameter: i32) -> Design {
    d.set("NC", count).set("DM", diameter)
}

fn carriers() -> Vec<Design> {
    let top = |no: u32, title: &str, width: &str, sides: &str| {
        piece(carrier(no, title), None, &Piece { base: "panel", length: "NC*DM", width, level: -1, upside_down: true, sides }).0
    };
    let skirt = "pad=HS:s2 {tab=16}";
    let mut v = vec![
        rows(top(101, "Neck carrier, one row", "DM", &format!("T holes=DM {skirt} B {skirt} L pad=HS R pad=HS")), 3, 65).set("ND", "DM*0.45").set("HS", 32),
        rows(top(102, "Neck carrier, two rows", "2*DM", &format!("T holes=DM:n2 {skirt} B {skirt} L pad=HS R pad=HS")), 3, 65)
            .set("ND", "DM*0.45")
            .set("HS", 32),
        rows(top(103, "Neck carrier with a handle", "DM", "T holes=DM pad=HA:a-90:s2:r12 hand=HA*0.45 B pad=HS:s2 {tab=16} L pad=HS R pad=HS"), 3, 65)
            .set("ND", "DM*0.45")
            .set("HS", 32)
            .set("HA", 60),
    ];
    let neck = "ND is the size of the holes for the necks, HS the height of the edges.";
    v = v.into_iter().map(|d| d.note(neck)).collect();
    // A tray, and a folded wall with a handle that stands in it.
    let low = "T wall=HW {tab=25} B wall=HW {tab=25} L wall=HW R wall=HW";
    let ends = "T wall=HW {tab=25} B wall=HW {tab=25} L wall=H*0.62:r14 R wall=H*0.62:r14";
    for (no, title, sides, doors) in [
        (110, "Bottle basket with a handle", low, false),
        (111, "Bottle basket with a handle and dividers", low, true),
        (112, "Bottle basket with high ends and dividers", ends, true),
    ] {
        let (d, r) = piece(carrier(no, title), None, &Piece { base: "panel", length: "NC*DM+2", width: "2*DM+4*d()+2", level: 0, upside_down: false, sides });
        let (cells, second) = if doors { ("doors=H*0.5", "^hand=28 ^doors=H*0.5") } else { ("", "^hand=28") };
        let wall = format!("T {cells} hand=28 inner=H:s1:o0 {second} pad=DM-1:a-90:s2 B pad=DM-1:a-90:s2");
        let (d, _) = piece(d, Some(&r), &Piece { base: "frame", length: "NC*DM-1", width: "H", level: 1, upside_down: false, sides: &wall });
        v.push(rows(d, 3, 66).set("H", 250).set("HW", 80).note("HW is the height of the tray, H the height of the wall with the handle."));
    }
    let single = "T wall=H {tab=25} hand=28 B wall=HW {tab=25} L wall=HW R wall=HW";
    let d = piece(
        carrier(113, "Bottle basket with a handle at the back"),
        None,
        &Piece { base: "panel", length: "NC*DM+2", width: "DM+2", level: -1, upside_down: false, sides: single },
    )
    .0;
    v.push(rows(d.set("CT", 25), 3, 66).set("H", 250).set("HW", 80).note("HW is the height of the tray, H the height of the back."));
    // Sleeves with round holes in the upper panel.
    let sleeve = |r: &str| format!("T wall=HC lid={r}*DM holes=DM:n{r} wall=HC:s10 glue=18:s11:o-1");
    for (no, title, r) in [(130, "Cup carrier, one row", "1"), (131, "Cup carrier, two rows", "2")] {
        let d = piece(
            carrier(no, title),
            None,
            &Piece { base: "panel", length: "NC*DM", width: &format!("{r}*DM"), level: -1, upside_down: false, sides: &sleeve(r) },
        )
        .0;
        v.push(rows(d, 2, 100).set("ND", "DM*0.78").set("HC", 60).note("DM is the room for one cup, ND its hole, HC the height."));
    }
    let raised = "T holes=DM:n1 wall=HA:a-90:r14 hand=30 B wall=HC:s2 pad=DM:s3 L wall=HC R wall=HC";
    let d = piece(
        carrier(132, "Cup carrier with a handle"),
        None,
        &Piece { base: "panel", length: "NC*DM", width: "DM", level: -1, upside_down: true, sides: raised },
    )
    .0;
    v.push(rows(d, 2, 100).set("ND", "DM*0.78").set("HC", 60).set("HA", 95).note("DM is the room for one cup, ND its hole, HA the height of the handle."));
    v.extend(bottle_boxes());
    v
}

/// Boxes with a glued seam for bottles.
fn bottle_boxes() -> Vec<Design> {
    let body = |no: u32, title: &str| carrier(no, title).base("base4").on("glue_flap", 0, &["b0", "t0"]);
    let bottle = |d: Design, a: i32, b: i32, h: i32| d.on("front_here", 0, &["t0", "t1"]).set("A", a).set("B", b).set("H", h);
    let mut v = Vec::new();
    for (no, title, bottom, panel) in [
        (140, "Box for one bottle with a handle, crash-lock bottom", "crash_lock", 1),
        (141, "Box for one bottle with a handle, snap-lock bottom", "snap_lock", 1),
    ] {
        let d = body(no, title).on(bottom, 0, BOTTOM).mirrored().with("LP", panel).on("twin_handle", 0, TOP).with("GW", "A*0.6").with("GD", "B*0.62");
        v.push(bottle(d, 90, 90, 330));
    }
    for (no, title, bottom) in [
        (142, "Box for two bottles with a divider, crash-lock bottom", "crash_lock"),
        (143, "Box for two bottles with a divider, snap-lock bottom", "snap_lock"),
    ] {
        let mut d = carrier(no, title).base("base4");
        for (i, depth) in ["B-1", "A/2", "B-4*d()-1"].into_iter().enumerate() {
            let ends = if i == 0 { ["b0", "t0"] } else { ["l1", "r1"] };
            d = d.on("leaf", i, &ends).with("LH", depth).with("LS", 1).with("LI", if i == 0 { "H*0.06" } else { "0" }).with("LO", 1).with("LN", 5);
        }
        d = d.on("leaf", 3, &["l1", "r1"]).with("LH", 14).with("LS", 1).with("LQ", 6).with("LN", 7);
        d = d.on(bottom, 0, BOTTOM).mirrored().with("LP", 1).on("twin_handle", 0, TOP).with("GD", "B*0.62");
        v.push(bottle(d, 180, 90, 330));
    }
    let mut d = Design::new("BC 150", "Carry box with six cells", CARRY, Board::Corrugated).base("base4c").on("glue_flap", 0, &["b0", "t0"]).set("GL", 30);
    d = d.on("cell_flaps", 0, BOTTOM).mirrored();
    for ends in [["t1", "t2"], ["t3", "t4"]] {
        d = d.on("hand_hole", 0, &ends);
    }
    v.push(d.set("L", 210).set("B", 140).set("H", 230).set("HE", 30));
    let mut d = Design::new("BC 151", "Carry box with six cells and a high handle", CARRY, Board::Corrugated)
        .base("base4c")
        .on("glue_flap", 0, &["b0", "t0"])
        .set("GL", 30);
    d = d.on("cell_flaps", 0, BOTTOM).mirrored();
    for ends in [["t1", "t2"], ["t3", "t4"]] {
        d = d.on("leaf", 0, &ends).with("LH", 70).with("LA", 0).with("LQ", 25).with("LR", 14).with("LN", 6);
        let grip = d.last();
        d = d.on("hand_hole", grip, &["l1", "r1"]).with("HW", 70);
    }
    v.push(d.set("L", 210).set("B", 160).set("H", 170).set("HE", 28));
    v
}

pub fn all() -> Vec<Design> {
    [tapers(), slices(), inserts(), carriers()].concat()
}
