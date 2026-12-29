//! More corrugated boxes: mailers with openings and inserts, shipping boxes that open into a
//! tray, boxes for moving and storage, bottle shippers and trays for fruit.

use super::blank::{piece, tray, tray_for, Piece, Reach};
use super::corrugated::{body, end, new, sized};
use super::Design;

/// Number, title, sides, room inside, more sizes.
type Row = (u32, &'static str, &'static str, [i32; 3], &'static [(&'static str, &'static str)]);

#[rustfmt::skip]
const MAILERS: &[Row] = &[
    (120, "Mailer with a round window", "T wall=H {tab=70} lid=B+d() round=B*0.55:yB*0.5 {ear=H*0.35:r6:o2} front=H B wall=H {tab=70} L roll=H R roll=H", [260, 190, 70], &[]),
    (121, "Mailer with a heart window", "T wall=H {tab=70} lid=B+d() heart=B*0.25:wB*0.5 {ear=H*0.35:r6:o2} front=H B wall=H {tab=70} L roll=H R roll=H", [260, 190, 70], &[]),
    (122, "Mailer with air slots in the lid", "T wall=H {tab=70} lid=B+d() vents=B*0.3:hB*0.3 {ear=H*0.35:r6:o2} front=H B wall=H {tab=70} L roll=H R roll=H", [260, 190, 70], &[]),
    (123, "Mailer with a coin slot", "T wall=H {tab=55} lid=B+d() coin=B*0.5 {ear=H*0.35:r6:o2} front=H B wall=H {tab=55} L roll=H R roll=H", [220, 160, 90], &[]),
    (124, "Mailer with a handle strap in the lid", "T wall=H {tab=70} lid=B+d() strap=B*0.5 {ear=H*0.35:r6:o2} front=H B wall=H {tab=70} L roll=H R roll=H", [320, 230, 90], &[]),
    (125, "Mailer with a tear-out opening in the lid", "T wall=H {tab=70} lid=B+d() slot=0-B*0.5 {ear=H*0.35:r6:o2} front=H B wall=H {tab=70} L roll=H R roll=H", [260, 190, 70], &[]),
    (127, "Mailer with cushions at both ends", "T wall=H {tab=60} lid=PB-d() {ear=H*0.5:r8:o2} tuck=H*0.8:r8 B wall=H {tab=60} L hollow=H R hollow=H", [240, 180, 60], &[("BW", "25"), ("BF", "18")]),
    (128, "Mailer with two lids that meet", "T wall=H {tab=60} lid=PB/2-1 {ear=H*0.6:r8:o2} B wall=H {tab=60} lid=PB/2-1 {ear=H*0.6:r8:o2} L roll=H R roll=H", [300, 220, 90], &[]),
    (129, "Mailer with a glued front, tear strip and window", "T wall=H {tab=60} lid=B+2*d() window=B*0.25 {ear=H*0.6:r8:o2} cover=H*0.7:o-1 strip=H*0.2 B wall=H {tab=60} L roll=H R roll=H", [280, 200, 80], &[("WW", "L*0.55"), ("WH", "B*0.45")]),
    (130, "Wrap with a tear strip across the top", "T wall=H lid=B+2*d():s9 strip=B*0.45 wall=H:s10 glue=45:s11:o-1 L wall=H:s3 dust=70:s4 R wall=H:s3 dust=70:s4", [310, 220, 30], &[]),
    (131, "Wrap for one book, folds from four sides", "T wall=H lid=B*0.55:s9 B wall=H lid=B*0.55:s10:o-1 L wall=H:s3 dust=L*0.35:s4 R wall=H:s3 dust=L*0.35:s4", [250, 180, 30], &[]),
    (132, "Flat mailer for a picture, double layers", "T wall=H lid=B+d():s9 wall=H:s10 pad=B-2:s11:o-1 L wall=H:s3 dust=80:s4 R wall=H:s3 dust=80:s4", [500, 400, 25], &[]),
    (133, "Mailer for a laptop, high cushions", "T hollow2=H {tab=30} B hollow2=H {tab=30} L hollow=H R hollow=H", [360, 260, 60], &[("BW", "45"), ("BF", "25")]),
];

/// A mailer and what lies in it.
fn mailers() -> Vec<Design> {
    const PLACE: &str = "Mailers";
    let mut v = Vec::new();
    for (no, title, sides, size, more) in MAILERS {
        let mut d = sized(tray_for(new(*no, title, PLACE), sides), *size);
        for (n, e) in *more {
            d = d.set(n, e);
        }
        v.push(d);
    }
    let outer = "T wall=H {tab=70} lid=B+4*d() {ear=H*0.35:r6:o2} front=H B wall=H {tab=70} L roll=H R roll=H";
    for (no, title, inner) in [
        (140, "Mailer with a platform for jars", "holes"),
        (141, "Mailer with a raised floor", "floor"),
        (142, "Mailer with a tray inside", "tray"),
        (143, "Mailer with cells", "cells"),
    ] {
        let mut d = new(no, title, PLACE);
        let r;
        (d, r) = piece(d, None, &Piece { base: "panel", length: "L+5*d()", width: "B+3*d()", level: 0, upside_down: false, sides: outer });
        let legs = "T pad=HI:a90 B pad=HI:a90 L pad=HI:a90 R pad=HI:a90";
        let low = "T wall=H*0.5 {tab=30} B wall=H*0.5 {tab=30} L wall=H*0.5 R wall=H*0.5";
        if inner == "cells" {
            let mut before = r;
            for (length, slots, up) in [("L-1", 3, "No"), ("B-1", 2, "Yes")] {
                let ends = if up == "No" { ["tl", "tr"] } else { ["l0", "r0"] };
                d = d.on("beyond", before.part, &ends).with("OFF", if up == "No" { format!("{}+30", before.up) } else { "H+20".into() });
                let line = d.last();
                d = d.on("divider", line, &["s", "e"]).with("DL", length).with("DN", slots).with("DH2", "H-4").with("DU", up);
                before = Reach { part: d.last(), up: "0".into() };
                d.pieces += 1;
            }
        } else {
            let down = inner != "tray";
            let text = if down { legs } else { low };
            let (length, width) = if down { ("L-2", "B-2") } else { ("L-2*d()-2", "B-2*d()-2") };
            let (next, r) = piece(d, Some(&r), &Piece { base: "panel", length, width, level: 1, upside_down: down, sides: text });
            d = next;
            if inner == "holes" {
                d = d
                    .on("deck_holes", r.part, &["tl", "tr"])
                    .with("NC", 3)
                    .with("NR", 2)
                    .with("DM", "L/3")
                    .with("DHR", "DH1")
                    .with("DPY", "(B-2)/2")
                    .set("DH1", "min(L/3,B/2)*0.7");
            }
        }
        d = sized(d, [280, 190, 90]);
        v.push(if matches!(inner, "holes" | "floor") { d.set("HI", 35).note("HI is the height of the platform.") } else { d });
    }
    v
}

fn shelf_ready() -> Vec<Design> {
    const PLACE: &str = "Shelf-ready boxes";
    let mut v = Vec::new();
    let tears =
        [("Tear-off front", "tear_front"), ("Tear-off hood", "tear_ring"), ("Tear-out shelf opening", "tear_u"), ("Tear strip around the box", "zip_strip")];
    let ends = [
        ("tongue lock top, crash-lock bottom", "tongue_tuck", "crash_lock"),
        ("claw lock top, crash-lock bottom", "claw_lock", "crash_lock"),
        ("glued top and bottom", "seal_end", "seal_end"),
    ];
    for (i, (name, tear)) in tears.into_iter().enumerate() {
        for (j, (what, top, bottom)) in ends.into_iter().enumerate() {
            let mut d = new(260 + 5 * i as u32 + j as u32, &format!("{name}, {what}"), PLACE).base("base4c").set("A", "L");
            d = if tear == "tear_u" { d.on(tear, 0, &["t1", "t2", "t3", "t4"]) } else { d.on(tear, 0, &["t0", "t1", "t2", "t3", "t4"]) };
            d = d.on("glue_flap", 0, &["b0", "t0"]).set("GL", 30);
            d = end(end(d, bottom, true, 1), top, false, 1);
            if top == "tongue_tuck" {
                d = d.with("LD", "B+2*d()").with("FH2", 50).with("LT", 24).with("LW", "L*0.3");
            }
            let front = match tear {
                "tear_front" => ["t1", "t2"],
                "tear_u" => ["t2", "t3"],
                _ => ["t0", "t1"],
            };
            v.push(sized(d.on("front_here", 0, &front), [300, 220, 220]));
        }
    }
    // Trays with other sides.
    for (no, title, side, front) in [
        (243, "Shelf tray with stepped sides", "stair_wall", "wall=HF {tab=60}"),
        (244, "Shelf tray with stepped sides, double front", "stair_wall", "roll2=HF {tab=60}"),
        (245, "Shelf tray with slanted sides", "slant_wall", "wall=HF {tab=60}"),
        (246, "Shelf tray with slanted sides, double front", "slant_wall", "roll2=HF {tab=60}"),
    ] {
        let room = super::blank::between("B", &format!("T wall=H {{tab=60}} B {front}"), ["T", "B"]);
        let mut d = tray(new(no, title, PLACE), "L+2*d()", &room, &format!("T wall=H {{tab=60}} B {front}"));
        for (ends, high) in [(["tr", "br"], "Yes"), (["bl", "tl"], "No")] {
            d = d.on(side, 0, &ends).with("SF", high);
            if side == "slant_wall" {
                d = d.with("H1", "HF").with("H2", "H").with("HF", "W*0.35");
            }
        }
        v.push(sized(d, [300, 390, 170]).set("HF", 70).note("HF is the height at the front."));
    }
    for (no, title, sides) in [
        (252, "Shelf tray with a hood, window in the front", "T wall=H {tab=60} B wall=HF {tab=60} L wall=HF R wall=HF"),
        (253, "Shelf tray with a hood, double end walls", "T wall=HF {tab=60} B wall=HF {tab=60} L roll=HF R roll=HF"),
    ] {
        let double = no == 253;
        let length = if double { "L+5*d()" } else { "L+2*d()" };
        let (d, r) = piece(new(no, title, PLACE), None, &Piece { base: "panel", length, width: "B+2*d()", level: 0, upside_down: false, sides });
        let front = if double { "" } else { "arch=H*0.2:wL*0.5:hH*0.55" };
        let hood = format!("T wall=H+d() {{tab=60}} B wall=H+d() {front} {{tab=60}} L wall=H+d() R wall=H+d()");
        let around = if double { "L+8*d()+2" } else { "L+5*d()+2" };
        let (d, _) = piece(d, Some(&r), &Piece { base: "panel", length: around, width: "B+5*d()+2", level: 1, upside_down: true, sides: &hood });
        v.push(sized(d, [300, 390, 180]).set("HF", 60).note("HF is the height at the front."));
    }
    // One-piece trays with something in the front wall.
    #[rustfmt::skip]
    const TRAYS: &[Row] = &[
        (254, "Shelf tray with a thumb cut in the front", "T wall=H {tab=60} B wall=H thumb=40 {tab=60} L wall=H R wall=H", [300, 390, 110], &[]),
        (255, "Shelf tray with a window in the front", "T wall=H {tab=60} B wall=H window=H*0.2 {tab=60} L wall=H R wall=H", [300, 390, 130], &[("WW", "L*0.6"), ("WH", "H*0.5")]),
        (256, "Shelf tray with a rim and stacking tabs", "T wall=H {tab=60} lug=10 ^notch=10 B wall=H {tab=60} lug=10 ^notch=10 L wall=H R wall=H", [300, 390, 110], &[]),
        (257, "Shelf tray with locking corners, low front", "T wall=H {tab=60} B wall=H*0.4 {tab=60} L roll=H R roll=H", [300, 390, 110], &[]),
        (258, "Shelf tray with webbed corners", "T wall=H {web=1} B wall=H {web=1} L wall=H R wall=H", [300, 390, 90], &[]),
    ];
    v.extend(TRAYS.iter().map(|r| row(r, PLACE)));
    v
}

fn row(r: &Row, place: &str) -> Design {
    let mut d = sized(tray_for(new(r.0, r.1, place), r.2), r.3);
    for (n, e) in r.4 {
        d = d.set(n, e);
    }
    d
}

fn storage() -> Vec<Design> {
    const PLACE: &str = "Moving and storage";
    #[rustfmt::skip]
    const ROWS: &[Row] = &[
        (360, "Shelf bin with a low front", "T wall=H {tab=60} B wall=H*0.4 {tab=60} L wall=H R wall=H", [150, 380, 160], &[]),
        (361, "Shelf bin with double side walls", "T wall=H {tab=60} B wall=H*0.4 {tab=60} L roll=H R roll=H", [180, 380, 140], &[]),
        (362, "Shelf bin with a finger hole and a label window", "T wall=H {tab=60} B wall=H*0.7 thumb=20 {tab=60} L wall=H R wall=H", [150, 300, 150], &[]),
        (363, "Box for under a bed, folds shut at the top", "T wall=H {tab=100} lid=PB/2-1 B wall=H {tab=100} lid=PB/2-1 L roll=H hand=60 ~hand=60 R roll=H hand=60 ~hand=60", [780, 480, 150], &[("HW", "110")]),
        (364, "Storage box with a hinged lid and hand holes", "T wall=H {tab=80} lid=PB-d() {ear=60:o2} tuck=60:r12 B wall=H {tab=80} L wall=H hand=60 R wall=H hand=60", [400, 300, 220], &[("HW", "95")]),
        (365, "Toy box with round windows and hand holes", "T wall=H round=H*0.45:yH*0.5 {tab=80} B wall=H round=H*0.45:yH*0.5 {tab=80} L roll=H hand=60 ~hand=60 R roll=H hand=60 ~hand=60", [500, 350, 280], &[("HW", "95")]),
        (366, "Laundry box with air slots", "T wall=H vents=H*0.3:hH*0.4 {tab=80} B wall=H vents=H*0.3:hH*0.4 {tab=80} L wall=H hand=60 R wall=H hand=60", [420, 320, 480], &[("HW", "100")]),
        (367, "Document box with a window for a label", "T wall=H {tab=60} B wall=H window=H*0.35 {tab=60} L wall=H hand=50 R wall=H hand=50", [330, 250, 260], &[("HW", "90"), ("WW", "80"), ("WH", "45")]),
    ];
    let mut v: Vec<Design> = ROWS.iter().map(|r| row(r, PLACE)).collect();
    let slotted = |no: u32, title: &str| end(end(body(no, title, PLACE), "rsc_flaps", true, 1), "rsc_flaps", false, 1);
    let hands = |d: Design| d.on("hand_hole", 0, &["t1", "t2"]).on("hand_hole", 0, &["t3", "t4"]).set("HE", 65).set("HW", 90).set("HH", 30);
    v.push(sized(
        hands(slotted(370, "Moving box with a window for a label")).on("window", 0, &["t0", "t1"]).with("WW", 110).with("WH", 60).with("WY", "H*0.35"),
        [500, 330, 330],
    ));
    // A tall box for lamps or plants, with air slots, and a low one for a television.
    v.push(sized(
        slotted(371, "Plant box with air slots and a window")
            .on("window", 0, &["t0", "t1"])
            .with("WW", "W*0.6")
            .with("WH", "H*0.5")
            .with("WY", "H*0.2")
            .on("vent_slots", 0, &["t1", "t2"])
            .with("VSY", "H*0.1")
            .with("VSH", "H*0.1")
            .on("vent_slots", 0, &["t3", "t4"])
            .with("VSY", "H*0.1")
            .with("VSH", "H*0.1"),
        [250, 250, 600],
    ));
    v.push(sized(hands(slotted(372, "Television box, flat and wide")).set("HE", 130), [1200, 160, 750]));
    // Two drawers in one sleeve, and a drawer with a window.
    for (no, title, front) in
        [(351, "Storage drawer with a window, in a sleeve", "wall=H window=H*0.3"), (352, "Storage drawer with a thumb cut, in a sleeve", "wall=H thumb=22")]
    {
        let sleeve = "T wall=H+3*d()+2 lid=B+6*d()+2 wall=H+3*d()+2:s10 glue=40:s11:o-1";
        let sides = format!("T wall=H {{tab=60}} B wall=H {{tab=60}} L wall=H R {front}");
        let (d, r) =
            piece(new(no, title, PLACE), None, &Piece { base: "panel", length: "L+2*d()", width: "B+2*d()", level: 0, upside_down: false, sides: &sides });
        let (d, _) = piece(d, Some(&r), &Piece { base: "panel", length: "L+3*d()", width: "B+6*d()+2", level: 1, upside_down: false, sides: sleeve });
        v.push(sized(d, [350, 260, 110]).set("WW", "B*0.5").set("WH", "H*0.4"));
    }
    // Storage boxes with a lid and something more.
    for (no, title, front, lid) in [
        (323, "Storage box with a lid and a window for a label", "wall=H window=H*0.35 {tab=80}", ""),
        (324, "Storage box with a lid, round window in the lid", "wall=H {tab=80}", "round=B*0.5:yB*0.5"),
        (325, "Storage box with a full depth lid", "wall=H {tab=80}", "full"),
    ] {
        let sides = format!("T wall=H {{tab=80}} B {front} L wall=H R wall=H");
        let (d, r) =
            piece(new(no, title, PLACE), None, &Piece { base: "panel", length: "L+2*d()", width: "B+2*d()", level: 0, upside_down: false, sides: &sides });
        let h = if lid == "full" { "H" } else { "LH0" };
        let top = format!("T wall={h} {{tab=60}} B wall={h} {{tab=60}} L wall={h} R wall={h}");
        let (mut d, r) = piece(d, Some(&r), &Piece { base: "panel", length: "L+5*d()+4", width: "B+5*d()+2", level: 1, upside_down: true, sides: &top });
        if lid.starts_with("round") {
            d = d.on("round_hole", r.part, &["tl", "tr"]).with("RDM", "B*0.5").with("RY", "0-(B+5*d()+2)/2");
        }
        d = sized(d, [380, 300, 250]).set("WW", 100).set("WH", 60);
        v.push(if lid == "full" { d } else { d.set("LH0", 55).note("LH0 is the height of the lid.") });
    }
    v
}

fn bottles() -> Vec<Design> {
    const PLACE: &str = "Bottle shippers";
    let mut v = Vec::new();
    for (no, title, bottom, across, along, hands) in [
        (420, "Bottle box with a divider, four cells", "rsc_flaps", 1, 1, false),
        (421, "Bottle box with a divider, eight cells", "rsc_flaps", 1, 3, false),
        (422, "Bottle box with a divider, nine cells", "rsc_flaps", 2, 2, false),
        (423, "Bottle box with a divider, fifteen cells", "rsc_flaps", 2, 4, false),
        (424, "Bottle box with a divider, twenty cells", "rsc_flaps", 3, 4, false),
        (425, "Bottle box with a divider, twenty-four cells", "rsc_flaps", 3, 5, false),
        (426, "Bottle box with a divider and hand holes, six cells", "rsc_flaps", 1, 2, true),
        (427, "Bottle box with a divider and hand holes, twelve cells", "rsc_flaps", 2, 3, true),
        (428, "Bottle box with a divider, crash-lock bottom, twelve cells", "crash_lock", 2, 3, false),
        (429, "Bottle box with a divider, snap-lock bottom, six cells", "snap_lock", 1, 2, false),
    ] {
        let mut d = body(no, title, PLACE).set("A", "L");
        d.uses[0].binds.push(("PV", "0".into()));
        d = end(end(d, bottom, true, 1), "rsc_flaps", false, 1);
        if hands {
            d = d.on("hand_hole", 0, &["t1", "t2"]).on("hand_hole", 0, &["t3", "t4"]).set("HE", 60).set("HW", 85).set("HH", 28);
        }
        let mut part = 0;
        for (length, slots, up, i) in [("L-1", along, "No", 0), ("B-1", across, "Yes", 1)] {
            d = d.on("beyond", part, if i == 0 { &["t0", "t1"] } else { &["l0", "r0"] }).with("OFF", if i == 0 { "B*0.5+40" } else { "DH2+30" });
            let line = d.last();
            d = d.on("divider", line, &["s", "e"]).with("DL", length).with("DN", slots).with("DU", up);
            part = d.last();
            d.pieces += 1;
        }
        v.push(d.set("L", (along + 1) * 85).set("B", (across + 1) * 85).set("H", 310).set("DH2", "H*0.6").note("DH2 is the height of the strips."));
    }
    // Platforms at the bottom and at the neck, for one bottle and for three rows.
    for (no, title, rows, count, bottom) in [
        (402, "Bottle shipper for one bottle, two platforms", 1, 1, "rsc_flaps"),
        (403, "Bottle shipper, three rows, two platforms", 3, 4, "rsc_flaps"),
        (404, "Bottle shipper, one row, crash-lock bottom", 1, 2, "crash_lock"),
    ] {
        let mut d = new(no, title, PLACE).set("A", "L");
        let mut before: Option<Reach> = None;
        for (level, hole, height) in [(1, "DM*0.94", "HB"), (2, "DM*0.42", "HN")] {
            let sides = format!("T pad={height} B pad={height} L pad={height} R pad={height}");
            let (next, r) = piece(d, before.as_ref(), &Piece { base: "panel", length: "L-d()-1", width: "B-d()-1", level, upside_down: true, sides: &sides });
            d = next.on("deck_holes", r.part, &["tl", "tr"]).with("NC", "NC").with("DHR", hole).with("NR", rows).with("DPY", format!("(B-d()-1)/{rows}"));
            before = Some(r);
        }
        let r = before.expect("two platforms");
        d = d.on("beyond", r.part, &["tl", "tr"]).with("OFF", format!("{}+B/2+50", r.up));
        let line = d.last();
        d = d.on("base4c", line, &["s", "e"]).with("PV", 0);
        let part = d.last();
        d = d.on("glue_flap", part, &["b0", "t0"]).set("GL", 30).on(bottom, part, &["b0", "b1", "b2", "b3", "b4"]).mirrored();
        d = if bottom == "crash_lock" { d.with("LP", 1) } else { d };
        d = d.on("rsc_flaps", part, &["t0", "t1", "t2", "t3", "t4"]);
        d.pieces += 1;
        d = d.set("DM", 82).set("NC", count).set("L", "NC*(DM+12)").set("B", format!("{rows}*(DM+12)")).set("H", 340).set("HB", 60).set("HN", 85);
        v.push(d.note("DM is the diameter of a bottle, HB the height of the lower platform, HN of the one at the necks."));
    }
    v
}

fn produce() -> Vec<Design> {
    const PLACE: &str = "Produce trays";
    #[rustfmt::skip]
    const ROWS: &[Row] = &[
        (510, "Fruit tray with air slots", "T wall=H vents=H*0.25:hH*0.45 {tab=70} B wall=H vents=H*0.25:hH*0.45 {tab=70} L wall=H R wall=H", [380, 280, 100], &[]),
        (511, "Fruit tray with air slots and a lid", "T wall=H vents=H*0.25:hH*0.45 {tab=70} lid=PB-d() {ear=50:o2} tuck=40:r10 B wall=H vents=H*0.25:hH*0.45 {tab=70} L wall=H R wall=H", [380, 280, 110], &[]),
        (512, "Fruit punnet, webbed corners", "T wall=H {web=1} B wall=H {web=1} L wall=H R wall=H", [180, 120, 70], &[]),
        (513, "Fruit punnet with round holes", "T wall=H holes=28 {tab=35} B wall=H holes=28 {tab=35} L wall=H R wall=H", [200, 130, 80], &[]),
        (514, "Fruit tray with high ends and hand holes", "T wall=H*0.6 {tab=60} B wall=H*0.6 {tab=60} L roll=H hand=35 ~hand=35 R roll=H hand=35 ~hand=35", [560, 360, 170], &[]),
        (515, "Vegetable crate with hand holes, double long walls", "T roll=H {tab=70} B roll=H {tab=70} L wall=H hand=35 R wall=H hand=35", [560, 360, 180], &[]),
        (516, "Flower tray with holes for pots", "T pad=H:a90 B pad=H:a90 L pad=H:a90 R pad=H:a90", [420, 280, 70], &[]),
        (517, "Mushroom tray with a rim turned in", "T wall=H {tab=50} lid=35:q35 B wall=H {tab=50} lid=35:q35 L wall=H lid=35:q35:s10:o1 R wall=H lid=35:q35:s10:o1", [380, 280, 90], &[]),
    ];
    let mut v: Vec<Design> = Vec::new();
    for r in ROWS {
        if r.0 == 516 {
            // It lies the other way up: the pots hang in the holes.
            let d = piece(new(r.0, r.1, PLACE), None, &Piece { base: "panel", length: "L", width: "B", level: -1, upside_down: true, sides: r.2 }).0;
            let d = d.on("deck_holes", 0, &["tl", "tr"]).with("NC", 3).with("NR", 2).with("DM", "L/3").with("DHR", "DH1").with("DPY", "B/2");
            v.push(sized(d, r.3).set("DH1", "min(L/3,B/2)*0.7").note("DH1 is the size of the holes."));
        } else {
            v.push(row(r, PLACE));
        }
    }
    v
}

pub fn all() -> Vec<Design> {
    [mailers(), shelf_ready(), storage(), bottles(), produce()].concat()
}
