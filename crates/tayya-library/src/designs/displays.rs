//! Displays for shops: on the counter, on the floor and on pallets. The numbers are our own.

use super::blank::{piece, Piece, Reach};
use super::{Board, Design};

pub(super) const COUNTER: &str = "Displays/Counter displays";
pub(super) const FLOOR: &str = "Displays/Floor displays";
pub(super) const SIGNS: &str = "Displays/Signs and stands";
pub(super) const PALLET: &str = "Displays/Pallet displays";

pub(super) fn new(no: u32, title: &str, folder: &str) -> Design {
    Design::new(&format!("DS {no}"), title, folder, Board::Corrugated)
}

/// Tray with a header. Corners are glued with tabs on the back and the front.
fn counter(no: u32, title: &str, slanted: bool, double_front: bool, round: &str) -> Design {
    let mut d = new(no, title, COUNTER).base("panel").with("PL", "L+2*d()").with("PB", "B+2*d()").on("header", 0, &["tl", "tr"]);
    let back = d.last();
    let side = |d: Design, on: [&str; 2], high_left: bool| {
        if slanted {
            let d = d.on("slant_wall", 0, &on);
            if high_left {
                d.with("SF", "Yes")
            } else {
                d
            }
        } else {
            d.on("wall", 0, &on).with("H", "H2")
        }
    };
    d = side(d, ["tr", "br"], true);
    d = if double_front {
        d.on("roll_wall", 0, &["br", "bl"]).with("H", "H1").with("RS", 2).with("RK", 0)
    } else {
        d.on("wall", 0, &["br", "bl"]).with("H", "H1")
    };
    let front = d.last();
    d = side(d, ["bl", "tl"], false);
    for wall in [back, front] {
        d = d.on("corner_tab", wall, &["l0", "l1"]).on("corner_tab", wall, &["r1", "r0"]);
    }
    d.set("L", 240).set("B", 180).set("H1", 50).set("H2", if slanted { 140 } else { 90 }).set("CT", 22).set("HR", round)
}

/// The sides of a floor display, seen from beside it.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Sides {
    Straight,
    /// Deeper at the bottom, with a straight front edge.
    Sloping,
    /// Every shelf is less deep than the one below it.
    Stepped,
    /// Curved in between two shelves.
    Curved,
}

/// Floor display: a base box, a body with a back and two sides, shelves and a header.
pub(super) fn floor(no: u32, title: &str, shelves: usize, kind: Sides, header: bool) -> Design {
    let d = new(no, title, FLOOR);
    let base = "T wall=HB {tab=60} B wall=HB {tab=60} L wall=HB R wall=HB";
    let (d, r) = piece(d, None, &Piece { base: "panel", length: "L+6*d()+2", width: "B+6*d()+2", level: 0, upside_down: true, sides: base });
    let slits: String = (1..=shelves).map(|i| format!("slits={i}*HH/{shelves}-SL ")).collect();
    let straight = if kind == Sides::Straight { "R wall=B:s2 wall=40:a180:s3 L wall=B:s2 wall=40:a180:s3" } else { "" };
    let body = format!("T {slits} {straight}");
    let (mut d, r) = piece(d, Some(&r), &Piece { base: "frame", length: "L+4*d()", width: "HH", level: 1, upside_down: false, sides: &body });
    d.uses[r.part].binds.push(("PF", "Yes".into()));
    if kind != Sides::Straight {
        let component = if kind == Sides::Curved { "side_scallop" } else { "side_slope" };
        for (ends, left) in [(["tr", "br"], "No"), (["bl", "tl"], "Yes")] {
            d = d.on(component, r.part, &ends).with("SSN", shelves);
            if component == "side_slope" {
                d = d.with("SBL", left).with("SSC", if kind == Sides::Stepped { "Yes" } else { "No" });
            }
        }
    }
    let shelf = "T wall=SL {tab=40} tuck=45:a-90:s4:i(L-60)/2-60 B roll2=SL {tab=40} L wall=SL R wall=SL";
    let mut above = r;
    for i in 0..shelves {
        let depth = match kind {
            Sides::Sloping => format!("B-(B-BT)*{}/{shelves}-2*d()", i + 1),
            Sides::Stepped => format!("B-(B-BT)*{i}/{}-2*d()", (shelves - 1).max(1)),
            _ => "B-2*d()".into(),
        };
        let (next, reach) = piece(d, Some(&above), &Piece { base: "panel", length: "L", width: &depth, level: 1, upside_down: false, sides: shelf });
        // The shelf sits at its row of slits.
        let part = reach.part;
        d = next;
        d.uses[part].binds.push(("PU", format!("{i}*HH/{shelves}")));
        above = reach;
    }
    if header {
        d = piece(d, Some(&above), &Piece { base: "frame", length: "L+4*d()", width: "HT", level: 2, upside_down: false, sides: "B tuck=60:a0:i40" }).0;
        d = d.set("HT", 260);
    }
    d.set("L", 380).set("B", 280).set("HH", 1100).set("HB", 180).set("SL", 60).set("SN", 1).set("SX", 184).note(if header {
        "HH is the height of the body, HB of the base, SL of the shelf edges, HT of the header."
    } else {
        "HH is the height of the body, HB of the base, SL of the shelf edges."
    })
}

/// Column with equal sides and a lid.
pub(super) fn totem(no: u32, title: &str, sides: usize, side: i32) -> Design {
    let turn = 360.0 / sides as f64;
    let d = new(no, title, SIGNS).base("strip").with("N", sides).with("PW", "S").with("FA", turn);
    let mut d = d.on("glue_flap", 0, &["b1", "t1"]).with("FA", turn).set("GL", 35);
    d = d.on("poly_lid", 0, &["t2", if sides == 2 { "te" } else { "t3" }]).with("N", sides);
    let lid = d.last();
    let far = sides / 2;
    let ends = [format!("p{far}"), if far + 1 == sides { "pe".into() } else { format!("p{}", far + 1) }];
    d.on("lid_flap", lid, &ends).with("FT", 45).with("FQ", 25).set("S", side).set("H", 1600)
}

/// Card that stands on a glued leg.
fn standee(no: u32, title: &str, w: i32, h: i32) -> Design {
    let d = new(no, title, SIGNS).base("frame").with("PL", "W0").with("PB", "H").with("PV", -1);
    let d = d.on("beyond", 0, &["tl", "tr"]).with("OFF", 60);
    let line = d.last();
    let mut d = d.on("frame", line, &["s", "e"]).with("PL", "H*0.12").with("PB", "H*0.7").with("PV", -1);
    let strip = d.last();
    d = d.on("easel", strip, &["tr", "br"]).set("EA", 70);
    d.pieces = 2;
    d.set("W0", w).set("H", h).note("W0 is the width of the card. The strip of the leg is glued to its back.")
}

pub fn all() -> Vec<Design> {
    let mut v = vec![
        counter(101, "Counter display, slanted sides", true, false, "40"),
        counter(102, "Counter display, slanted sides, double front", true, true, "40"),
        counter(103, "Counter display, straight sides", false, false, "15"),
        counter(104, "Counter display, straight sides, double front", false, true, "15"),
        counter(105, "Counter display, round header", true, false, "min(L/2-1,BH-H2)"),
        counter(106, "Counter display, square header", true, false, "0"),
    ];
    // Steps inside a tray, so that the goods at the back stand higher.
    for (no, title, steps) in [
        (110, "Counter display with two steps", "T pad=SH pad=B/2-1:a-90:s3 B pad=SH*0.5:a-90"),
        (111, "Counter display with three steps", "T pad=SH pad=B/3-1:a-90:s3 pad=SH:s4 pad=B/3-1:a-90:s5 B pad=SH*0.5:a-90"),
    ] {
        let mut d = counter(no, title, true, false, "40");
        d.uses[0].binds.push(("PV", "0".into()));
        d = d.set("SH", 40);
        let r = Reach { part: 0, up: "BH".into() };
        let depth = if no == 110 { "B/2" } else { "B/3" };
        d = piece(d, Some(&r), &Piece { base: "panel", length: "L-2", width: depth, level: 0, upside_down: false, sides: steps }).0;
        let insert = d.uses.iter().rposition(|u| u.component == "panel").expect("just added");
        d.uses[insert].binds.push(("PU", "SH*0.5".into()));
        v.push(d.note("SH is the height of a step."));
    }
    let row = |no: u32, title: &str, folder: &str, base: &'static str, l: &str, b: &str, sides: &str, sizes: &[(&'static str, i32)]| {
        let mut d = piece(new(no, title, folder), None, &Piece { base, length: l, width: b, level: -1, upside_down: false, sides }).0;
        for (n, v) in sizes {
            d = d.set(n, v);
        }
        d
    };
    let holder = "B wall=B:s2 wall=HF:s3 {tab=B-1}";
    let front = |mut d: Design| {
        d.uses[0].binds.push(("PF", "Yes".into()));
        d
    };
    v.push(front(row(120, "Leaflet holder A4", COUNTER, "frame", "L", "H", holder, &[("L", 220), ("B", 35), ("H", 260), ("HF", 150)])));
    v.push(front(row(121, "Leaflet holder A5", COUNTER, "frame", "L", "H", holder, &[("L", 158), ("B", 35), ("H", 190), ("HF", 110)])));
    v.push(front(row(122, "Leaflet holder DL", COUNTER, "frame", "L", "H", holder, &[("L", 108), ("B", 35), ("H", 190), ("HF", 120)])));
    v.push(row(
        123,
        "Shelf-ready tray, low front",
        COUNTER,
        "panel",
        "L+2*d()",
        "B+2*d()",
        "T wall=H {tab=60} B wall=H*0.4 {tab=60} L wall=H R wall=H",
        &[("L", 300), ("B", 390), ("H", 120)],
    ));
    for (no, n) in [(201, 3), (202, 4), (203, 5)] {
        v.push(floor(no, &format!("Floor display with {n} shelves"), n, Sides::Straight, true));
    }
    // Bins: a tall tray that is open at the top.
    let mut bin = new(210, "Square bin with header", FLOOR)
        .base("base4c")
        .on("glue_flap", 0, &["b0", "t0"])
        .on("rsc_flaps", 0, &["b0", "b1", "b2", "b3", "b4"])
        .mirrored();
    bin = bin.on("leaf", 0, &["t2", "t3"]).with("LH", "HT").with("LA", 0).with("LR", 30).with("LN", 6);
    v.push(bin.set("L", 500).set("B", 500).set("H", 750).set("HT", 350).set("GL", 40).note("HT is the height of the header."));
    let mut hex = new(211, "Six-sided bin", FLOOR)
        .base("strip")
        .with("N", 6)
        .with("PW", "S")
        .with("FA", 60)
        .on("glue_flap", 0, &["b1", "t1"])
        .with("FA", 60)
        .set("GL", 40);
    for i in 1..=6 {
        let next = if i == 6 { "be".to_string() } else { format!("b{}", i + 1) };
        hex = hex.on("petal", 0, &[format!("b{i}"), next]).mirrored().with("PC", "S*0.866");
    }
    v.push(hex.set("S", 300).set("H", 750));
    v.push(totem(301, "Column with three sides", 3, 500));
    v.push(totem(302, "Column with four sides", 4, 400));
    v.push(totem(303, "Column with six sides", 6, 280));
    let mut oval = new(304, "Oval column", SIGNS).base("pillow").set("L", 600).set("H", 1700).set("PD", 110).set("PG", 40);
    oval.board = Board::Carton;
    v.push(oval.note("PD is the depth of the curve: a deeper one makes a rounder column."));
    v.push(standee(310, "Standing figure with easel back", 600, 1600));
    v.push(standee(311, "Counter card with easel back", 210, 297));
    let mut tent = row(
        320,
        "Table tent",
        SIGNS,
        "panel",
        "L",
        "B",
        "T pad=H:a180-acos(B/2/H) pad=H:a2*acos(B/2/H):s3 glue=B-4:a180-acos(B/2/H):s4",
        &[("L", 150), ("B", 60), ("H", 105)],
    );
    tent.board = Board::Carton;
    v.push(tent);
    v.push(row(321, "Three-panel table stand", SIGNS, "frame", "L", "H", "R pad=L:a60 L pad=L:a60", &[("L", 400), ("H", 600)]));
    v.push(row(401, "Pallet skirt, three sides", PALLET, "frame", "L", "H", "R wall=B L wall=B", &[("L", 1200), ("B", 800), ("H", 144)]));
    v.push(row(
        402,
        "Quarter pallet tray",
        PALLET,
        "panel",
        "L",
        "B",
        "T wall=H {tab=80} B wall=H*0.5 {tab=80} L wall=H R wall=H",
        &[("L", 600), ("B", 400), ("H", 200)],
    ));
    v.push(row(
        403,
        "Half pallet tray",
        PALLET,
        "panel",
        "L",
        "B",
        "T wall=H {tab=100} B wall=H*0.5 {tab=100} L wall=H R wall=H",
        &[("L", 800), ("B", 600), ("H", 250)],
    ));
    v.push(row(
        404,
        "Pallet hood",
        PALLET,
        "panel",
        "L+20",
        "B+20",
        "T wall=H {tab=100} B wall=H {tab=100} L wall=H R wall=H",
        &[("L", 1200), ("B", 800), ("H", 300)],
    ));
    v
}
