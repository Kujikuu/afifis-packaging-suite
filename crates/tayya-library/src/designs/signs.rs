//! Signs, shelf and ceiling material, bins, and displays for pallets.

use super::blank::{piece, Piece, Reach};
use super::displays::{new, FLOOR, PALLET, SIGNS};
use super::{Board, Design};

const BOTTOM: &[&str] = &["b0", "b1", "b2", "b3", "b4"];

/// Sizes of a design, by the names of its parameters.
type Sizes = &'static [(&'static str, i32)];

fn sized(mut d: Design, sizes: Sizes) -> Design {
    for (n, v) in sizes {
        d = d.set(n, v);
    }
    d
}

/// One piece of thin board: number, title, whether it stands, length, width, sides, sizes.
const CARDS: &[(u32, &str, bool, &str, &str, &str, Sizes)] = &[
    (
        322,
        "Table tent with a tuck foot",
        false,
        "L",
        "B",
        "T pad=H:a180-acos(B/2/H) pad=H:a2*acos(B/2/H):s3 pad=B-1:a180-acos(B/2/H):s4:o1 tuck=20:a180-acos(B/2/H):s5",
        &[("L", 150), ("B", 60), ("H", 105)],
    ),
    (
        323,
        "Table tent with a pocket",
        false,
        "L",
        "B",
        "T pad=H:a180-acos(B/2/H) pad=H:a2*acos(B/2/H):s3 glue=B-4:a180-acos(B/2/H):s4 B pad=12:a0 pad=H*0.4:a180-acos(B/2/H):s5 {tab=11}",
        &[("L", 110), ("B", 70), ("H", 160)],
    ),
    (324, "Price card with a foot", true, "L", "H", "B pad=H*0.7:a-110", &[("L", 90), ("H", 60)]),
    (325, "Price card, folded over", true, "L", "H", "T pad=H:a150", &[("L", 90), ("H", 60)]),
    (326, "Shelf talker", true, "L", "H", "T pad=30:a-90", &[("L", 90), ("H", 120)]),
    (327, "Shelf strip with a fold", true, "L", "H", "T pad=12:a90 B pad=12:a90", &[("L", 900), ("H", 38)]),
    (328, "Shelf talker, double sided", true, "L", "H", "T pad=20:a90 pad=H:a90", &[("L", 100), ("H", 100)]),
    (332, "Hang strip with a header", true, "L", "H", "T bags=60 pad=60:a0:q-30:r12 euro=15", &[("L", 60), ("H", 600)]),
    (333, "Door hanger with a folded card", true, "L", "H", "T hanger=45 B pad=70:a150", &[("L", 95), ("H", 240)]),
    (334, "Door hanger with a folded card, open at the side", true, "L", "H", "T hanger=45 B pad=70:a150", &[("L", 95), ("H", 240)]),
    (336, "Bottle neck tag, folded", true, "L", "H", "T hanger=26 pad=H:a150", &[("L", 65), ("H", 110)]),
];

fn cards() -> Vec<Design> {
    let mut v = Vec::new();
    for (no, title, stands, length, width, sides, sizes) in CARDS {
        let base = if *stands { "frame" } else { "panel" };
        let mut d = piece(new(*no, title, SIGNS), None, &Piece { base, length, width, level: -1, upside_down: false, sides }).0;
        if sides.contains("a150") {
            // Both halves lean by the same angle.
            d.uses[0].binds.push(("PA", "15".into()));
        }
        d.board = Board::Carton;
        d = sized(d, sizes);
        d = match no {
            332 => d.set("SLN", 8),
            333 => d.set("HOD", 52),
            334 => d.set("HOD", 52).set("HOO", "Yes"),
            336 => d.set("HOD", 31),
            _ => d,
        };
        v.push(d);
    }
    // A pyramid without a bottom.
    let n = 4;
    let tilt = format!("(S1-S2)/2/tan({})/H", 180.0 / f64::from(n));
    let mut d = new(329, "Table pyramid with four sides", SIGNS).base("pyramid").with("N", n);
    d = d
        .on("glue_flap", 0, &["b1", "t1"])
        .with("FA", format!("acos((cos(90)+({tilt})^2)/(1+({tilt})^2))"))
        .with("GLB", format!("90-1.7*atan(S1/2/(H*sqrt(1+({tilt})^2)))"));
    d.board = Board::Carton;
    v.push(d.set("S1", 90).set("S2", 0).set("H", 140));
    let mut d = new(330, "Wobbler", SIGNS).base("wobbler");
    d.board = Board::Carton;
    v.push(d.set("DM", 100));
    v
}

fn boards() -> Vec<Design> {
    let mut v = Vec::new();
    // Boards that stand on something.
    // The crease in the middle is for the way to the shop.
    let half = Piece { base: "frame", length: "L", width: "H/2", level: -1, upside_down: false, sides: "T pad=H/2:a0" };
    let mut d = piece(new(340, "Standing board with two feet, folds in half", SIGNS), None, &half).0.on("foot_slits", 0, &["br", "bl"]);
    let (mut before, mut ends, mut off) = (0, ["tl", "tr"], "H/2+40");
    for _ in 0..2 {
        d = d.on("beyond", before, &ends).with("OFF", off);
        (before, ends, off) = (d.last(), ["s", "e"], "FTH+30");
        d = d.on("slot_foot", before, &ends);
        d.pieces += 1;
    }
    v.push(d.set("L", 700).set("H", 1600).set("FTH", 180).set("FTL", 420));
    let foot = "B pad=B:a90 pad=HF:a90 pad=B-d():a90 glue=HF*0.6:a90:o0";
    let d = piece(
        new(341, "Standing board with a box foot", SIGNS),
        None,
        &Piece { base: "frame", length: "L", width: "H", level: -1, upside_down: false, sides: foot },
    )
    .0;
    v.push(d.set("L", 600).set("B", 260).set("H", 1500).set("HF", 90).note("HF is the height of the foot."));
    let d = piece(
        new(342, "Standing board with folded sides", SIGNS),
        None,
        &Piece { base: "frame", length: "L", width: "H", level: -1, upside_down: false, sides: "L pad=B:a75:q0 R pad=B:a75:q0" },
    )
    .0;
    v.push(d.set("L", 800).set("B", 250).set("H", 1700));
    let d = piece(
        new(343, "Pavement sign, two boards", SIGNS),
        None,
        &Piece { base: "frame", length: "L", width: "H", level: -1, upside_down: false, sides: "T hand=60 pad=H:a150 ^hand=60" },
    )
    .0;
    let mut d = d;
    d.uses[0].binds.push(("PA", "15".into()));
    v.push(d.set("L", 600).set("H", 1000).set("HW", 100));
    // Frames that people look through, and one for a photo.
    let d = piece(
        new(344, "Selfie frame with folded sides", SIGNS),
        None,
        &Piece { base: "frame", length: "L", width: "H", level: -1, upside_down: false, sides: "T window=H*0.12 L pad=200:a75 R pad=200:a75" },
    )
    .0;
    v.push(d.set("L", 800).set("H", 1000).set("WW", "L*0.8").set("WH", "H*0.62").set("WR", 0));
    let d = piece(
        new(345, "Photo frame with an easel", SIGNS),
        None,
        &Piece { base: "frame", length: "L", width: "H", level: -1, upside_down: false, sides: "T window=H*0.12" },
    )
    .0;
    let d = d.on("beyond", 0, &["tl", "tr"]).with("OFF", 40);
    let line = d.last();
    let d = d.on("frame", line, &["s", "e"]).with("PL", "H*0.14").with("PB", "H*0.7").with("PV", -1);
    let strip = d.last();
    let mut d = d.on("easel", strip, &["tr", "br"]).set("EA", 70);
    d.pieces = 2;
    v.push(d.set("L", 180).set("H", 230).set("WW", "L*0.72").set("WH", "H*0.76").set("WR", 0));
    // A seat: a cube with a cross inside.
    let mut d = new(346, "Cube seat with a cross inside", SIGNS).base("base4c").on("glue_flap", 0, &["b0", "t0"]).set("GL", 35);
    d.uses[0].binds.push(("PV", "0".into()));
    d = d
        .on("rsc_flaps", 0, BOTTOM)
        .mirrored()
        .on("tuck_top", 0, &["t0", "t1", "t2", "t3", "t4"])
        .with("LP", 1)
        .with("LD", "B+AS-d()")
        .with("TH", 60)
        .set("A", "L");
    let mut part = 0;
    for i in 0..2 {
        d = d.on("beyond", part, &if i == 0 { ["t0", "t1"] } else { ["l0", "r0"] }).with("OFF", if i == 0 { "B+100" } else { "H+30" });
        let line = d.last();
        d = d
            .on("divider", line, &["s", "e"])
            .with("DL", if i == 0 { "L*1.414-8" } else { "B*1.414-8" })
            .with("DN", 1)
            .with("DH2", "H-4")
            .with("DU", if i == 0 { "No" } else { "Yes" });
        part = d.last();
        d.pieces += 1;
    }
    v.push(d.set("L", 350).set("B", 350).set("H", 420).note("The cross stands from corner to corner and carries the weight."));
    v
}

fn bins() -> Vec<Design> {
    let mut v = Vec::new();
    let square = |no: u32, title: &str| new(no, title, FLOOR).base("base4c").on("glue_flap", 0, &["b0", "t0"]).set("GL", 40);
    let sizes: Sizes = &[("L", 500), ("B", 500), ("H", 750)];
    let slotted = |no: u32, title: &str| square(no, title).on("rsc_flaps", 0, BOTTOM).mirrored();
    v.push(sized(slotted(213, "Bin with a lowered front").on("low_front", 0, &["t0", "t1"]).set("FRD", 180).on("front_here", 0, &["t0", "t1"]), sizes));
    let round = slotted(214, "Bin with a round header").on("high_back", 0, &["t2", "t3"]).set("BKH", 320).on("front_here", 0, &["t0", "t1"]);
    v.push(sized(round, sizes));
    // The goods lie on a second floor, so that a few of them fill the bin.
    let mut d = slotted(215, "Bin with a raised floor");
    d.uses[0].binds.push(("PV", "0".into()));
    let d = d.on("beyond", 0, &["t0", "t1"]).with("OFF", "HI+40");
    let line = d.last();
    let mut d = d.on("panel", line, &["s", "e"]).with("PL", "L-d()-1").with("PB", "B-d()-1").with("PV", 1).with("PT", "Yes");
    let part = d.last();
    d = super::blank::sides(d, part, "T pad=HI:a90 B pad=HI:a90 L pad=HI:a90 R pad=HI:a90").0;
    d.pieces = 2;
    v.push(sized(d, sizes).set("HI", 350).note("HI is the height of the second floor."));
    // Many sides: a strip with a petal below each one.
    for (no, title, n, side, header) in
        [(216, "Eight-sided bin", 8, 230, false), (217, "Three-sided bin", 3, 560, false), (218, "Six-sided bin with header", 6, 300, true)]
    {
        let turn = 360 / n;
        let mut d =
            new(no, title, FLOOR).base("strip").with("N", n).with("PW", "S").with("FA", turn).on("glue_flap", 0, &["b1", "t1"]).with("FA", turn).set("GL", 40);
        for i in 1..=n {
            let next = if i == n { "be".to_string() } else { format!("b{}", i + 1) };
            d = d.on("petal", 0, &[format!("b{i}"), next]).mirrored().with("PC", format!("S*{:.3}", 0.5 / (180.0 / f64::from(n)).to_radians().tan()));
        }
        if header {
            d = d.on("header_panel", 0, &["t4", "t5"]).with("HB", "HT").with("HBR", 30).set("HT", 330);
        }
        v.push(d.set("S", side).set("H", 750));
    }
    // A tray on a column.
    let d = new(219, "Tray on a column", FLOOR);
    let tray = "T wall=HL {tab=70} B wall=HF {tab=70} L wall=HF R wall=HF";
    let (d, r) = piece(d, None, &Piece { base: "panel", length: "L+2*d()", width: "B+2*d()", level: 1, upside_down: false, sides: tray });
    let d = d.on("beyond", r.part, &["tl", "tr"]).with("OFF", format!("{}+B*0.4+40", r.up));
    let line = d.last();
    let mut d = d.on("base4c", line, &["s", "e"]).with("L", "L*0.7").with("B", "B*0.7").with("H", "H").with("PV", 0);
    let part = d.last();
    d = d.on("glue_flap", part, &["b0", "t0"]).set("GL", 40);
    d = d
        .on("rsc_flaps", part, BOTTOM)
        .mirrored()
        .with("FO", "B*0.35")
        .with("FI", "B*0.35")
        .on("rsc_flaps", part, &["t0", "t1", "t2", "t3", "t4"])
        .with("FO", "B*0.35")
        .with("FI", "B*0.35");
    d.pieces = 2;
    v.push(d.set("L", 500).set("B", 400).set("H", 800).set("HL", 260).set("HF", 100).note("HL is the back of the tray, HF its front."));
    v
}

fn pallets() -> Vec<Design> {
    let mut v = Vec::new();
    let one = |no: u32, title: &str, sides: &str, sizes: Sizes| {
        sized(piece(new(no, title, PALLET), None, &Piece { base: "panel", length: "L+2*d()", width: "B+2*d()", level: -1, upside_down: false, sides }).0, sizes)
    };
    let post = "{wall=PO:s1:o1|wall=PO*1.414:a135:s1|glue=PO*0.8:a135:s1:q4:o1}";
    v.push(one(
        405,
        "Pallet tray with corner posts",
        &format!("T wall=H {post} B wall=H {post} L wall=HF R wall=HF"),
        &[("L", 780), ("B", 580), ("H", 300), ("HF", 100), ("PO", 70)],
    ));
    v.push(one(
        406,
        "Pallet tray with a high back",
        "T wall=H {tab=100} B wall=HF {tab=100} L wall=HF R wall=HF",
        &[("L", 780), ("B", 580), ("H", 700), ("HF", 120)],
    ));
    let mut d = new(407, "Pallet skirt, four sides", PALLET).base("base4c").on("glue_flap", 0, &["b0", "t0"]).set("GL", 50);
    d.uses[0].binds.push(("PV", "-1".into()));
    v.push(sized(d, &[("L", 1200), ("B", 800), ("H", 144)]));
    // Tray, walls on three sides, header.
    for (no, title, arms) in [
        (408, "Pallet display with three walls", "R wall=B-4*d():s2 L wall=B-4*d():s2"),
        (409, "Pallet display with a wall at the back", "R wall=B*0.25:s2 L wall=B*0.25:s2"),
    ] {
        let tray = "T wall=HB {tab=90} B wall=HB {tab=90} L wall=HB R wall=HB";
        let (d, r) =
            piece(new(no, title, PALLET), None, &Piece { base: "panel", length: "L+2*d()", width: "B+2*d()", level: 0, upside_down: false, sides: tray });
        let (mut d, r) = piece(d, Some(&r), &Piece { base: "frame", length: "L-2*d()", width: "H", level: 1, upside_down: false, sides: arms });
        d.uses[r.part].binds.push(("PF", "Yes".into()));
        let r = Reach { up: format!("max({},B*0)", r.up), ..r };
        let (d, _) = piece(d, Some(&r), &Piece { base: "frame", length: "L", width: "HT", level: 2, upside_down: false, sides: "B tuck=90:a0:i60" });
        v.push(sized(d, &[("L", 780), ("B", 580), ("H", 1200), ("HB", 150), ("HT", 300)]).note("HB is the height of the tray, HT of the header."));
    }
    // The column in the middle keeps the goods at the edge.
    let tray = "T wall=HB {tab=90} B wall=HB {tab=90} L wall=HB R wall=HB";
    let (d, r) = piece(
        new(410, "Pallet display with a hollow middle", PALLET),
        None,
        &Piece { base: "panel", length: "L+2*d()", width: "B+2*d()", level: 0, upside_down: false, sides: tray },
    );
    let d = d.on("beyond", r.part, &["tl", "tr"]).with("OFF", format!("{}+50", r.up));
    let line = d.last();
    let mut d = d.on("base4c", line, &["s", "e"]).with("L", "L*0.4").with("B", "B*0.4").with("PV", 1);
    let part = d.last();
    d = d.on("glue_flap", part, &["b0", "t0"]).set("GL", 40);
    d.pieces = 2;
    v.push(sized(d, &[("L", 780), ("B", 580), ("H", 900), ("HB", 150)]).note("HB is the height of the tray."));
    v
}

pub fn all() -> Vec<Design> {
    [cards(), boards(), bins(), pallets()].concat()
}
