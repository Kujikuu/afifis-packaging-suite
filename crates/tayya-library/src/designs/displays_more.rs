//! The rest of the displays: every side of a counter tray with every header and insert, floor
//! displays without a header, bins with other bottoms, signs, holders and pallets.

use super::blank::{piece, Piece, Reach};
use super::displays::{floor, new, Sides, COUNTER, FLOOR, PALLET, SIGNS};
use super::ecma_a::{BOTTOM, TOP};
use super::stands::{filled_tray, open_tray, Insert, Side};
use super::{Board, Design};

const SIDES: [(Side, &str); 4] =
    [(Side::Slanted, "slanted sides"), (Side::Curved, "curved sides"), (Side::Steps, "sides with steps"), (Side::Straight, "straight sides")];
const ARCH: &str = "min(L/2-1,BH-H)";

fn counter() -> Vec<Design> {
    let mut v = Vec::new();
    for (i, (side, name)) in SIDES.into_iter().enumerate() {
        let no = 500 + 20 * i as u32;
        for (j, (double, header, what)) in
            [(true, Some(ARCH), "double front, arched header"), (true, None, "double front, no header"), (false, Some("0"), "square header")]
                .into_iter()
                .enumerate()
        {
            // The first displays have these two.
            if j == 2 && side == Side::Slanted {
                continue;
            }
            v.push(open_tray(no + j as u32, &format!("Counter display, {name}, {what}"), side, double, header));
        }
        if side == Side::Straight {
            v.push(open_tray(no + 3, "Counter display, straight sides, arched header", side, false, Some(ARCH)));
        }
        for (j, (what, text)) in [
            (Insert::Steps(2), "two steps"),
            (Insert::Steps(3), "three steps"),
            (Insert::Steps(4), "four steps"),
            (Insert::Raised, "a raised floor"),
            (Insert::Holes, "holes for tubes"),
            (Insert::StepsWithHoles, "two steps and holes"),
            (Insert::Cells, "compartments"),
        ]
        .into_iter()
        .enumerate()
        {
            // The ones with slanted sides are among the first displays.
            if side == Side::Slanted || (side == Side::Curved && what == Insert::Cells) {
                continue;
            }
            v.push(filled_tray(no + 5 + j as u32, &format!("Counter display with {text}, {name}"), side, false, Some("40"), what));
        }
        // Tubes and jars are often sold without a header, and next to the till.
        for (j, (what, text)) in
            [(Insert::Holes, "holes for tubes"), (Insert::Cells, "compartments"), (Insert::Steps(3), "three steps")].into_iter().enumerate()
        {
            v.push(filled_tray(no + 13 + j as u32, &format!("Counter display with {text}, {name}, no header"), side, false, None, what));
        }
    }
    v
}

fn floors() -> Vec<Design> {
    let mut v = Vec::new();
    let kinds = [(Sides::Sloping, "sloping sides"), (Sides::Stepped, "sides with steps"), (Sides::Curved, "curved sides")];
    let fit = |d: Design, kind: Sides| if kind == Sides::Curved || kind == Sides::Straight { d } else { d.set("BT", "B*0.6").set("B", 340) };
    for (i, (kind, name)) in kinds.into_iter().enumerate() {
        let no = 600 + 10 * i as u32;
        for n in [2, 6] {
            let d = floor(no + n, &format!("Floor display with {n} shelves, {name}"), n as usize, kind, true);
            v.push(fit(if n == 6 { d.set("HH", 1300) } else { d.set("HH", 800) }, kind));
        }
        for n in [3, 4, 5] {
            v.push(fit(floor(no + n, &format!("Floor display with {n} shelves, {name}, no header"), n as usize, kind, false), kind));
        }
    }
    for n in [2, 5, 6] {
        let d = floor(630 + n, &format!("Floor display with {n} shelves, no header"), n as usize, Sides::Straight, false);
        v.push(match n {
            2 => d.set("HH", 800),
            6 => d.set("HH", 1300),
            _ => d,
        });
    }
    v
}

/// Number, title, sides, bottom, top.
const BINS: &[(u32, &str, usize, &str, &str)] = &[
    (640, "Bin with a crash-lock bottom", 4, "crash_lock", ""),
    (641, "Bin with a crash-lock bottom and a lowered front", 4, "crash_lock", "low"),
    (642, "Bin with a crash-lock bottom and a round header", 4, "crash_lock", "round"),
    (643, "Bin with a snap-lock bottom and a header", 4, "snap_lock", "header"),
    (644, "Bin with a slotted bottom, open top", 4, "rsc_flaps", ""),
    (645, "Bin with hand holes", 4, "rsc_flaps", "hands"),
    (646, "Bin with a window in the front", 4, "rsc_flaps", "window"),
    (647, "Bin with a tuck lid and a round opening", 4, "rsc_flaps", "lid"),
    (650, "Three-sided bin with a header", 3, "petal", "header"),
    (651, "Six-sided bin with a round header", 6, "petal", "round"),
    (652, "Eight-sided bin with a header", 8, "petal", "header"),
    (653, "Five-sided bin", 5, "petal", ""),
];

fn bins() -> Vec<Design> {
    let mut v = Vec::new();
    for &(no, title, n, bottom, top) in BINS {
        let mut d = new(no, title, FLOOR);
        let (front, back) = if n == 4 {
            d = d.base("base4c").on("glue_flap", 0, &["b0", "t0"]).on(bottom, 0, BOTTOM).mirrored();
            d = if bottom == "rsc_flaps" { d } else { d.with("LP", 1) };
            (["t0", "t1"], ["t2", "t3"])
        } else {
            let turn = 360.0 / n as f64;
            d = d.base("strip").with("N", n).with("PW", "S").with("FA", turn).on("glue_flap", 0, &["b1", "t1"]).with("FA", turn);
            for i in 1..=n {
                let next = if i == n { "be".to_string() } else { format!("b{}", i + 1) };
                d = d.on("petal", 0, &[format!("b{i}"), next]).mirrored().with("PC", format!("S*{:.3}", 0.5 / (180.0 / n as f64).to_radians().tan()));
            }
            (["t1", "t2"], if n == 3 { ["t2", "t3"] } else { ["t4", "t5"] })
        };
        d = match top {
            "low" => d.on("low_front", 0, &front).set("FRD", 180),
            "round" => d.on("high_back", 0, &back).set("BKH", 320),
            "header" => d.on("header_panel", 0, &back).with("HB", "HT").with("HBR", 30).set("HT", 330),
            "hands" => d.on("hand_hole", 0, &["t1", "t2"]).with("HE", 90).on("hand_hole", 0, &["t3", "t4"]).with("HE", 90).set("HW", 110).set("HH", 35),
            "window" => d.on("window", 0, &front).with("WW", "W*0.6").with("WH", "H*0.3").with("WY", "H*0.15"),
            "lid" => {
                d = d.on("tuck_top", 0, TOP).with("LP", 3).with("TH", 70).with("DH", "B*0.3");
                d.on("round_hole", 0, &["t2", "t3"]).with("RDM", 220).with("RY", "B/2")
            }
            _ => d,
        };
        d = d.on("front_here", 0, &front);
        d = if n == 4 { d.set("A", "L").set("L", 500).set("B", 450) } else { d.set("S", [0, 0, 0, 560, 0, 340, 300, 0, 230][n]) };
        v.push(d.set("H", 750).set("GL", 40));
    }
    v
}

/// One standing board or card with others around it: number, title, folder, length, height, sides, sizes.
type Row = (u32, &'static str, &'static str, &'static str, &'static str, &'static str, &'static [(&'static str, &'static str)]);

const ROWS: &[Row] = &[
    (
        700,
        "Standing board with folded sides and a window",
        SIGNS,
        "L",
        "H",
        "T window=H*0.15 L pad=B:a75:q0 R pad=B:a75:q0",
        &[("L", "800"), ("B", "250"), ("H", "1700"), ("WW", "L*0.7"), ("WH", "H*0.35")],
    ),
    (
        701,
        "Photo board with a hole for the face",
        SIGNS,
        "L",
        "H",
        "T oval=H*0.12:wL*0.32:hH*0.17 L pad=B:a75:q0 R pad=B:a75:q0",
        &[("L", "800"), ("B", "250"), ("H", "1700")],
    ),
    (703, "Screen with three boards", SIGNS, "L", "H", "R pad=L:a50 L pad=L:a50", &[("L", "700"), ("H", "1800")]),
    (704, "Screen with four boards, zigzag", SIGNS, "L", "H", "R pad=L:a60 pad=L:a-60 L pad=L:a-60", &[("L", "600"), ("H", "1800")]),
    (705, "Table front with two sides", SIGNS, "L", "H", "T pad=120:a90 pad=80:a90 R pad=L*0.5:a90 L pad=L*0.5:a90", &[("L", "900"), ("H", "1500")]),
    (
        706,
        "Sign with a round top and a box foot",
        SIGNS,
        "L",
        "H",
        "T dome=L*0.5 B pad=B:a90 pad=HF:a90 pad=B-d():a90 glue=HF*0.6:a90:o0",
        &[("L", "500"), ("B", "240"), ("H", "1200"), ("HF", "90")],
    ),
    (707, "Ceiling sign with a fold at the top", SIGNS, "L", "H", "T cords=20 pad=60:a90", &[("L", "600"), ("H", "300"), ("CPX", "L*0.8")]),
    (708, "Ceiling sign, folded in half", SIGNS, "L", "H", "T cords=20 pad=H:a180", &[("L", "600"), ("H", "300"), ("CPX", "L*0.8")]),
    (709, "Shelf divider", SIGNS, "L", "H", "B pad=60:a90", &[("L", "300"), ("H", "120")]),
    (710, "Shelf divider with a flag at the front", SIGNS, "L", "H", "B pad=60:a90 R pad=70:a90:r8", &[("L", "300"), ("H", "160")]),
    (711, "Shelf talker with a window", SIGNS, "L", "H", "T window=H*0.2 pad=30:a-90", &[("L", "90"), ("H", "120"), ("WW", "L*0.7"), ("WH", "H*0.5")]),
    (712, "Shelf talker with a round end", SIGNS, "L", "H", "T pad=30:a-90 B dome=L*0.5", &[("L", "90"), ("H", "80")]),
    (713, "Price rail with a pocket", SIGNS, "L", "H", "T pad=12:a90 B pad=H*0.6:a175 {glue=8:a180:s1}", &[("L", "400"), ("H", "45")]),
    (720, "Holder for business cards", COUNTER, "L", "H", "B wall=B:s2 wall=HF:s3 {tab=B-1}", &[("L", "95"), ("B", "25"), ("H", "65"), ("HF", "35")]),
    (721, "Holder for a phone", COUNTER, "L", "H", "B pad=B:a90 pad=18:a90:s3 T pad=H:a150", &[("L", "80"), ("B", "20"), ("H", "120")]),
    (
        722,
        "Holder for one leaflet and business cards",
        COUNTER,
        "L",
        "H",
        "B wall=B:s2 wall=HF:s3 {tab=B-1}",
        &[("L", "220"), ("B", "35"), ("H", "260"), ("HF", "150")],
    ),
    (
        723,
        "Leaflet holder with a window with a round top",
        COUNTER,
        "L",
        "H",
        "B wall=B:s2 wall=HF:s3 {tab=B-1} arch=HF*0.2:wL*0.55:hHF*0.55",
        &[("L", "220"), ("B", "35"), ("H", "260"), ("HF", "170")],
    ),
    (
        724,
        "Leaflet holder with a thumb cut",
        COUNTER,
        "L",
        "H",
        "B wall=B:s2 wall=HF:s3 {tab=B-1} thumb=25",
        &[("L", "220"), ("B", "35"), ("H", "260"), ("HF", "170")],
    ),
    (
        725,
        "Leaflet holder with a round header",
        COUNTER,
        "L",
        "H",
        "T dome=L*0.45 B wall=B:s2 wall=HF:s3 {tab=B-1}",
        &[("L", "220"), ("B", "35"), ("H", "240"), ("HF", "150")],
    ),
];

fn boards() -> Vec<Design> {
    let mut v = Vec::new();
    for &(no, title, folder, length, width, sides, sizes) in ROWS {
        let mut d = piece(new(no, title, folder), None, &Piece { base: "frame", length, width, level: -1, upside_down: false, sides }).0;
        // Pockets are in front of the board, so it is drawn from its back.
        if folder == COUNTER && no != 721 {
            d.uses[0].binds.push(("PF", "Yes".into()));
        }
        if matches!(no, 721) {
            d.uses[0].binds.push(("PA", "15".into()));
        }
        if matches!(no, 711..=713 | 720) {
            d.board = Board::Carton;
        }
        for (n, e) in sizes {
            d = d.set(n, e);
        }
        v.push(match no {
            // The front is the third panel: board, bottom, front.
            722 => d.on("card_slits", 2, &["l1", "r1"]).with("BCW", 86).with("BCH", 55).with("BCY", 40),
            _ => d,
        });
    }
    // Columns and cubes.
    for (no, title, n, side) in [(730, "Column with five sides", 5, 320), (731, "Column with eight sides", 8, 220)] {
        v.push(super::displays::totem(no, title, n, side));
    }
    let cube = |no: u32, title: &str, tuck: i32| {
        let d = new(no, title, SIGNS).base("base4c").on("glue_flap", 0, &["b0", "t0"]).on("tuck_top", 0, BOTTOM).mirrored().with("LP", 3).with("TH", tuck);
        d.on("tuck_top", 0, TOP).with("LP", 1).with("TH", tuck)
    };
    let sized = |d: Design, l: i32, b: i32, h: i32, gl: i32| d.set("A", "L").set("L", l).set("B", b).set("H", h).set("GL", gl);
    v.push(sized(cube(732, "Display cube", 60), 400, 400, 400, 35));
    let d = cube(733, "Ceiling cube with holes for a cord", 50).on("cord_pair", 0, &["t0", "t1"]).with("CPY", "0-B/2").with("CPX", "W*0.5");
    v.push(sized(d, 300, 300, 300, 30));
    let d = cube(734, "Table cube for a menu", 16);
    let mut d = sized(d, 100, 100, 150, 15);
    d.board = Board::Carton;
    v.push(d);
    let mut d = new(735, "Table pyramid with three sides", SIGNS).base("pyramid").with("N", 3);
    let tilt = "S1/2/tan(60)/H";
    d = d
        .on("glue_flap", 0, &["b1", "t1"])
        .with("FA", format!("acos((cos(120)+({tilt})^2)/(1+({tilt})^2))"))
        .with("GLB", format!("90-1.7*atan(S1/2/(H*sqrt(1+({tilt})^2)))"));
    d.board = Board::Carton;
    v.push(d.set("S1", 120).set("S2", 0).set("H", 150));
    v
}

fn pallets() -> Vec<Design> {
    let mut v = Vec::new();
    let tray = |no: u32, title: &str, sides: &str, sizes: &[(&'static str, i32)]| {
        let mut d = piece(new(no, title, PALLET), None, &Piece { base: "panel", length: "L+2*d()", width: "B+2*d()", level: -1, upside_down: false, sides }).0;
        for (n, e) in sizes {
            d = d.set(n, e);
        }
        d
    };
    v.push(tray(750, "Pallet tray with double walls", "T roll=H {tab=100} B roll=H {tab=100} L wall=H R wall=H", &[("L", 780), ("B", 580), ("H", 200)]));
    v.push(tray(
        751,
        "Pallet tray with a low front and hand holes",
        "T wall=H {tab=100} B wall=HF {tab=100} L wall=H hand=40 R wall=H hand=40",
        &[("L", 580), ("B", 380), ("H", 220), ("HF", 100), ("HW", 110)],
    ));
    v.push(tray(
        752,
        "Pallet tray that stacks",
        "T wall=H {tab=100} lug=10 ^notch=10 B wall=H {tab=100} lug=10 ^notch=10 L wall=H R wall=H",
        &[("L", 580), ("B", 380), ("H", 180)],
    ));
    // Sleeves around the goods on a pallet.
    for (no, title, door) in [(753, "Pallet sleeve", false), (754, "Pallet sleeve with a door", true)] {
        let mut d = new(no, title, PALLET).base("base4c").on("glue_flap", 0, &["b0", "t0"]);
        d.uses[0].binds.push(("PV", "-1".into()));
        if door {
            d = d.on("open_door", 0, &["t0", "t1"]).with("DOT", 0).with("DOI", 150);
        }
        v.push(d.set("L", 1200).set("B", 800).set("H", 1000).set("GL", 50));
    }
    // A pallet with a sleeve between two caps.
    let cap = "T wall=HB {tab=100} B wall=HB {tab=100} L wall=HB R wall=HB";
    let mut d = new(755, "Pallet box: tray, sleeve and lid", PALLET);
    let mut r: Option<Reach> = None;
    for (level, down) in [(0, false), (2, true)] {
        let (next, reach) = piece(d, r.as_ref(), &Piece { base: "panel", length: "L+4*d()+4", width: "B+4*d()+4", level, upside_down: down, sides: cap });
        d = next;
        r = Some(reach);
    }
    let r = r.expect("two caps");
    d = d.on("beyond", r.part, &["tl", "tr"]).with("OFF", format!("{}+60", r.up));
    let line = d.last();
    d = d.on("base4c", line, &["s", "e"]).with("PV", 1);
    let part = d.last();
    d = d.on("glue_flap", part, &["b0", "t0"]).set("GL", 50);
    d.pieces = 3;
    v.push(d.set("L", 1180).set("B", 780).set("H", 900).set("HB", 120).note("HB is the height of the tray and of the lid."));
    v
}

pub fn all() -> Vec<Design> {
    [counter(), floors(), bins(), boards(), pallets()].concat()
}
