//! Corrugated boxes with their FEFCO numbers. The shapes follow the drawings of the public FEFCO
//! code; the allowances and the locks are our own.

use super::blank::{piece, tray, tray_for, Piece, Reach};
use super::trays::{walls, Corner, Wall};
use super::{Board, Design};

const F02: &str = "Corrugated/FEFCO 02, slotted boxes";
const F03: &str = "Corrugated/FEFCO 03, telescope boxes";
const F04: &str = "Corrugated/FEFCO 04, folders and trays";
const F05: &str = "Corrugated/FEFCO 05, slide boxes";
const F06: &str = "Corrugated/FEFCO 06, rigid boxes";
const F07: &str = "Corrugated/FEFCO 07, ready-glued";
const F09: &str = "Corrugated/FEFCO 09, inserts";

const TOP: &[&str] = &["t0", "t1", "t2", "t3", "t4"];
const BOTTOM: &[&str] = &["b0", "b1", "b2", "b3", "b4"];
const SEAM: &[&str] = &["b0", "t0"];

fn design(no: &str, title: &str, folder: &str) -> Design {
    Design::new(&format!("FEFCO {no}"), title, folder, Board::Corrugated)
}

fn sized(d: Design, l: i32, b: i32, h: i32) -> Design {
    d.set("L", l).set("B", b).set("H", h)
}

/// Body of a box with a glued seam.
fn body(no: &str, title: &str, folder: &str) -> Design {
    design(no, title, folder).base("base4c").on("glue_flap", 0, SEAM).set("GL", 30)
}

/// Slotted flaps on one end. `outer` and `inner` are depths.
fn flaps(d: Design, bottom: bool, outer: &str, inner: &str) -> Design {
    let d = d.on("rsc_flaps", 0, if bottom { BOTTOM } else { TOP });
    let d = if bottom { d.mirrored() } else { d };
    d.with("FO", outer).with("FI", inner)
}

/// Another way to close an end.
fn end(d: Design, component: &'static str, bottom: bool, panel: u8) -> Design {
    let d = d.on(component, 0, if bottom { BOTTOM } else { TOP });
    let d = if bottom { d.mirrored() } else { d };
    if component == "web_seal" {
        d
    } else {
        d.with("LP", panel)
    }
}

const HALF: &str = "(B+AS)/2";
const FULL: &str = "B+AS-2";

fn slotted() -> Vec<Design> {
    let rsc = |no: &str, title: &str, outer: &str, inner: &str| {
        let d = body(no, title, F02);
        // One pair of depths for both ends, so that they are easy to change.
        d.on("rsc_flaps", 0, BOTTOM).mirrored().on("rsc_flaps", 0, TOP).set("FO", outer).set("FI", inner)
    };
    let mut v = vec![
        body("0200", "Half slotted box, open top", F02).on("rsc_flaps", 0, BOTTOM).mirrored().set("AH", "d()"),
        rsc("0201", "Regular slotted box", HALF, HALF).note("The common shipping box. The outer flaps meet in the middle."),
        rsc("0202", "Overlap slotted box", "(B+AS+OV)/2", "(B+AS+OV)/2").set("OV", 40),
        rsc("0203", "Full overlap slotted box", FULL, FULL),
        rsc("0204", "All flaps meet", HALF, "(L+AS)/2"),
        rsc("0205", "Inner flaps meet", "(L+AS)/2", "(L+AS)/2"),
        rsc("0206", "Full overlap, inner flaps meet", FULL, "(L+AS)/2"),
        rsc("0209", "Short flaps with a gap", "(B+AS)*0.3", "(B+AS)*0.3"),
    ];
    let tuck = |d: Design| d.set("A", "L").set("LD", "B+AS-d()").set("TH", 32);
    let folded = body("0208", "Flaps folded in twice", F02)
        .on("double_flaps", 0, BOTTOM)
        .mirrored()
        .on("double_flaps", 0, TOP)
        .note("Every flap has a second fold, which makes a frame inside the box.");
    v.push(folded);
    v.push(tuck(end(end(body("0210", "Tuck lids on one panel", F02), "tuck_top", true, 1), "tuck_top", false, 1)));
    v.push(tuck(end(end(body("0211", "Tuck lids on opposite panels", F02), "tuck_top", true, 3), "tuck_top", false, 1)));
    v.push(tuck(end(flaps(body("0212", "Tuck top, slotted bottom", F02), true, HALF, HALF), "tuck_top", false, 1)));
    v.push(
        flaps(body("0214", "Open top with a folded rim", F02), true, HALF, HALF)
            .on("rim_flaps", 0, TOP)
            .note("The rim is folded inside and makes the top edge strong."),
    );
    v.push(sized(tuck(end(end(body("0215", "Tuck top, snap-lock bottom", F02), "snap_lock", true, 1), "tuck_top", false, 3)), 200, 140, 160));
    v.push(flaps(end(body("0216", "Slotted top, snap-lock bottom", F02).set("A", "L"), "snap_lock", true, 1), false, HALF, HALF));
    v.push(sized(end(end(body("0217", "Carrying box with gable top", F02).set("A", "L"), "snap_lock", true, 1), "gable_top", false, 3), 260, 150, 140));
    v.push(end(flaps(body("0218", "Claw lock top, slotted bottom", F02).set("A", "L"), true, HALF, HALF), "claw_lock", false, 1));
    v.push(end(end(body("0226", "Webbed ends, no cuts", F02), "web_seal", true, 3), "web_seal", false, 3).set("SF", 40));
    let both = |no: &str, title: &str, component: &'static str| body(no, title, F02).on(component, 0, BOTTOM).mirrored().on(component, 0, TOP);
    v.push(body("0207", "Bottom flaps make six cells", F02).on("cell_flaps", 0, BOTTOM).mirrored().on("rsc_flaps", 0, TOP).with("FO", HALF).with("FI", HALF));
    v.push(sized(
        body("0225", "Full double bottom with liners", F02).on("liner_flaps", 0, BOTTOM).mirrored().on("rsc_flaps", 0, TOP).with("FO", HALF).with("FI", HALF),
        300,
        200,
        180,
    ));
    v.push(sized(both("0227", "Full double lids, ears on the outer ones", "ear_flaps"), 240, 100, 320));
    v.push(
        both("0229", "Flaps stand up inside as rails", "double_flaps")
            .set("FO", "B*0.33")
            .set("FI", "B*0.33")
            .note("The flaps stop short of the middle and stand up inside the box."),
    );
    v.push(
        design("0228", "Box with a divider in the middle", F02)
            .base("base5c")
            .with("JL", "Yes")
            .on("split_flaps", 0, &["b0", "b1", "b2", "b3", "b4", "b5"])
            .mirrored()
            .on("split_flaps", 0, &["t0", "t1", "t2", "t3", "t4", "t5"])
            .on("leaf", 0, SEAM)
            .with("LH", "B-d()")
            .with("LN", 8)
            .with("LS", 1)
            .with("LI", 2)
            .on("leaf", 3, &["l1", "r1"])
            .with("LH", "GL")
            .with("LN", 7)
            .with("LS", 1)
            .set("GL", 30)
            .note("The seam goes on as a divider across the box and is glued to the other long side."),
    );
    for (no, title, on_length) in [("0230", "Seam in the middle of the long side", true), ("0231", "Seam in the middle of the short side", false)] {
        v.push(
            design(no, title, F02)
                .base("base5c")
                .with("JL", if on_length { "Yes" } else { "No" })
                .on("glue_flap", 0, SEAM)
                .with("FA", 0)
                .on("split_flaps", 0, &["b0", "b1", "b2", "b3", "b4", "b5"])
                .mirrored()
                .with("JL", if on_length { "Yes" } else { "No" })
                .on("split_flaps", 0, &["t0", "t1", "t2", "t3", "t4", "t5"])
                .with("JL", if on_length { "Yes" } else { "No" })
                .set("GL", 30),
        );
    }
    v
}

/// Lid and base with the same sides. The lid is bigger by the board that goes around the base.
fn lid_and_base(no: &str, title: &str, base: &str, lid: &str) -> Design {
    let d = design(no, title, F03);
    let (d, r) = piece(d, None, &Piece { base: "panel", length: "L+2*d()", width: "B+2*d()", level: 0, upside_down: false, sides: base });
    let (d, _) = piece(d, Some(&r), &Piece { base: "panel", length: "L+4*d()+2", width: "B+4*d()+2", level: 1, upside_down: true, sides: lid });
    sized(d, 300, 200, 80)
}

/// Lid and base with any corners.
fn cornered(no: &str, title: &str, kinds: [Wall; 4], corner: Corner, flat: bool, lid_height: &str) -> Design {
    let points = ["tl", "tr", "br", "bl"].map(String::from);
    let mut d = design(no, title, F03).base("panel").with("PL", "L+2*d()").with("PB", "B+2*d()").with("PV", 0);
    d = walls(d, 0, &points, &kinds, corner, flat).0;
    let lid = d.on("beyond", 0, &["tl", "tr"]).with("OFF", format!("H*2+2*({lid_height})+60"));
    let line = lid.last();
    // Webs outside lie on the walls of the base, two boards on each side.
    let (length, width) = if corner == Corner::WebOutside { ("L+5*d()+2", "B+8*d()+2") } else { ("L+4*d()+2", "B+4*d()+2") };
    let mut d = lid.on("panel", line, &["s", "e"]).with("PL", length).with("PB", width).with("PV", 1).with("PT", "Yes");
    let base = d.last();
    let first = d.uses.len();
    d = walls(d, base, &points, &kinds, corner, flat).0;
    if lid_height != "H" {
        for u in d.uses.iter_mut().skip(first).filter(|u| matches!(u.component, "wall" | "roll_wall")) {
            u.binds.push(("H", lid_height.into()));
        }
    }
    d.pieces = 2;
    sized(d.set("CT", 30), 300, 200, 80)
}

/// A sleeve that stands, as another piece of the box.
fn sleeve(d: Design, before: &Reach, level: i32, bottom: bool) -> Design {
    let down = if bottom { "B/2+20" } else { "10" };
    let d = d.on("beyond", before.part, &["tl", "tr"]).with("OFF", format!("{}+{down}+40", before.up));
    let line = d.last();
    let mut d = d.on("base4c", line, &["s", "e"]).with("PV", level);
    let part = d.last();
    d.pieces += 1;
    d = d.on("glue_flap", part, SEAM).set("GL", 30);
    if bottom {
        d = d.on("rsc_flaps", part, BOTTOM).mirrored();
    }
    d
}

/// Lid and base with double walls: the long ones on the base, the short ones on the lid.
fn doubled(no: &str, title: &str, long: &str, short: &str) -> Design {
    let base = format!("T {long} B {long} L wall=H {{tab=60}} R wall=H {{tab=60}}");
    let lid = format!("T wall=H {{tab=60}} B wall=H {{tab=60}} L {short} R {short}");
    let (d, r) =
        piece(design(no, title, F03), None, &Piece { base: "panel", length: "L+2*d()", width: "B+5*d()+1", level: 0, upside_down: false, sides: &base });
    let (d, _) = piece(d, Some(&r), &Piece { base: "panel", length: "L+8*d()+3", width: "B+7*d()+3", level: 1, upside_down: true, sides: &lid });
    sized(d, 300, 220, 100)
}

/// Deep base and low lid whose corners are webbed and lie between double walls.
fn webbed(no: &str, title: &str, plain: &str, carrying: &str) -> Design {
    let (web, rest) = carrying.split_once(' ').unwrap_or((carrying, ""));
    let lid = format!("T {web} {{web=1}} {rest} B {web} {{web=1}} {rest} L {plain} R {plain}");
    let base = lid.replace("LH0", "H");
    let (d, r) =
        piece(design(no, title, F03), None, &Piece { base: "panel", length: "L+5*d()+1", width: "B+5*d()+1", level: 0, upside_down: false, sides: &base });
    let (d, _) = piece(d, Some(&r), &Piece { base: "panel", length: "L+11*d()+4", width: "B+11*d()+4", level: 1, upside_down: true, sides: &lid });
    sized(d, 320, 200, 90).set("LH0", 40).note("LH0 is the height of the lid.")
}

fn telescopes() -> Vec<Design> {
    use Corner::*;
    use Wall::*;
    let one = [Single; 4];
    let mut v = vec![
        cornered("0300", "Lid and base, full depth", one, Tab, false, "H"),
        lid_and_base(
            "0301",
            "Lid and base, tabs on different walls",
            "T wall=H {tab=35} B wall=H {tab=35} L wall=H R wall=H",
            "T wall=H B wall=H L wall=H {tab=35} R wall=H {tab=35}",
        ),
        cornered("0302", "Lid and base, stitched or taped corners", one, Open, false, "H"),
        lid_and_base(
            "0303",
            "Lid and base, corners fold flat",
            "T wall=H {diag=1} B wall=H {diag=1} L wall=H {tab=35} R wall=H {tab=35}",
            "T wall=H {diag=1} B wall=H {diag=1} L wall=H {tab=35} R wall=H {tab=35}",
        )
        .note("The diagonal creases are in the long walls."),
        cornered("0304", "Lid and base, corners fold flat inwards", one, Tab, true, "H"),
        sized(cornered("0306", "Base with a low lid", one, Tab, false, "LH0"), 300, 200, 120).set("LH0", 45).note("LH0 is the height of the lid."),
        cornered("0307", "Lid and base, hook corners", one, Hook, false, "H"),
        cornered("0308", "Lid and base, webbed corners outside", one, WebOutside, false, "H"),
        cornered("0309", "Lid and base, webbed corners", one, Web, false, "H"),
        doubled("0330", "Lid and base, locked double walls", "roll=H", "roll=H"),
        doubled("0331", "Lid and base, double walls folded in", "wall=H inner=H-d()-1", "wall=H inner=H-d()-1"),
        webbed("0322", "Webbed corners, locked double walls", "roll=LH0", "roll2=LH0"),
        webbed("0323", "Webbed corners, walls folded in", "wall=LH0:s7 inner=LH0-d()-1:s8", "wall=LH0 inner=LH0-d()-1:s6"),
    ];
    let shallow = "T wall=LH0 B wall=LH0 L wall=LH0 {tab=35} R wall=LH0 {tab=35}";
    let cap = |upside_down: bool, level: i32| Piece { base: "panel", length: "L+4*d()+2", width: "B+4*d()+2", level, upside_down, sides: shallow };
    for (no, title, caps) in [("0310", "Sleeve with a base and a lid", 2), ("0312", "Half slotted box with a lid", 1)] {
        let (d, r) = piece(design(no, title, F03), None, &cap(caps == 1, if caps == 1 { 1 } else { 0 }));
        let mut d = if caps == 2 {
            let (d, r) = piece(d, Some(&r), &cap(true, 2));
            sleeve(d, &r, 1, false)
        } else {
            sleeve(d, &r, 0, true)
        };
        d = sized(d, 300, 200, if caps == 2 { 220 } else { 180 });
        v.push(d.set("LH0", 50).note("LH0 is the height of the lid."));
    }
    // Two caps and something that stands between them.
    let caps = |no: &str, title: &str, sides: &str, room: &str| {
        let (length, width) = (format!("L+{room}"), format!("B+{room}"));
        let cap = |level, upside_down| Piece { base: "panel", length: &length, width: &width, level, upside_down, sides };
        let (d, r) = piece(design(no, title, F03), None, &cap(0, false));
        let (d, r) = piece(d, Some(&r), &cap(2, true));
        let d = sized(sleeve(d, &r, 1, false), 300, 220, 240).note("LH0 is the height of the caps.");
        let part = d.last() - 1;
        (d, part)
    };
    let (d, part) = caps("0313", "Slotted box between two caps", shallow, "4*d()+2");
    // The flaps need room below the sleeve on the sheet.
    let mut d = d.on("rsc_flaps", part, BOTTOM).mirrored().on("rsc_flaps", part, TOP);
    for u in d.uses.iter_mut().filter(|u| u.component == "beyond") {
        for (n, e) in u.binds.iter_mut().filter(|(n, _)| *n == "OFF") {
            debug_assert_eq!(*n, "OFF");
            e.push_str("+B/2");
        }
    }
    v.push(d.set("LH0", "H/2-10"));
    let locked = "T wall=LH0 {tab=35} B wall=LH0 {tab=35} L roll=LH0 R roll=LH0";
    v.push(caps("0314", "Sleeve between two caps with double ends", locked, "8*d()+2").0.set("LH0", 45));
    let rims = "T wall=LH0 inner=LH0-12 B wall=LH0 inner=LH0-12 L wall=LH0 inner=LH0-12 R wall=LH0 inner=LH0-12";
    let (mut d, part) = caps("0325", "Sleeve hooked into two caps", rims, "10*d()+4");
    for ends in [["t0", "t1"], ["t1", "t2"], ["t2", "t3"], ["t3", "t4"], ["b1", "b0"], ["b2", "b1"], ["b3", "b2"], ["b4", "b3"]] {
        d = d.on("leaf", part, &ends).with("LH", "LH0-14").with("LA", -180).with("LS", 2).with("LI", 2).with("LQ", 2).with("LN", 3);
    }
    v.push(d.set("LH0", 55).note("The rims of the caps go in behind the flaps of the sleeve. LH0 is the height of the caps."));
    // Two half slotted boxes, one over the other.
    for (no, title, lock) in [
        ("0320", "Two half slotted boxes", "rsc_flaps"),
        ("0321", "Two boxes with snap-lock bottoms", "snap_lock"),
        ("0714", "Two crash-lock boxes, one over the other", "crash_lock"),
    ] {
        let mut d = body(no, title, if no == "0714" { F07 } else { F03 }).with("GL", 30);
        d.uses[0].binds.push(("PV", "0".into()));
        d = d.on(lock, 0, BOTTOM).mirrored();
        let d2 = d.on("beyond", 0, &["t0", "t1"]).with("OFF", "B*0.8+50");
        let line = d2.last();
        let mut d = d2.on("base4c", line, &["s", "e"]).with("L", "L+2*d()+2").with("B", "B+2*d()+2").with("PV", 1);
        let part = d.last();
        d = d.on("glue_flap", part, SEAM).on(lock, part, TOP);
        if lock == "rsc_flaps" {
            d.uses.last_mut().expect("just added").binds.extend([("FO", "(B+3*d()+2)/2".to_string()), ("FI", "(B+3*d()+2)/2".to_string())]);
        }
        d.pieces = 2;
        v.push(sized(d.set("A", "L"), 300, 200, 160));
    }
    // Drums with many corners: two trays and a sleeve.
    for (no, title, kinds) in [
        ("0350", "Eight-sided drum with lid and base", [Single; 8]),
        ("0351", "Eight-sided drum, corners locked without glue", [Single, Double(0), Single, Double(0), Single, Double(0), Single, Double(0)]),
    ] {
        // Eight sides are 2.41 times as wide as one of them. Room for the board of the sleeve and of the walls:
        // two boards for plain walls, six for locked ones.
        let side = if no == "0351" { "S+2.5*d()+1.5" } else { "S+0.83*d()+1" };
        let mut d = design(no, title, F03).base("poly_base").with("N", 8).with("S", side).with("PV", 0);
        let points: Vec<String> = (1..=8).map(|i| format!("p{i}")).collect();
        d = walls(d, 0, &points, &kinds, Tab, false).0;
        d = d.on("beyond", 0, &["p1", "p8"]).with("OFF", "S*3.7+4*LH0+60");
        let line = d.last();
        d = d.on("poly_base", line, &["s", "e"]).with("N", 8).with("S", side).with("PV", 2).with("PT", "Yes");
        let lid = d.last();
        d = walls(d, lid, &points, &kinds, Tab, false).0;
        for u in d.uses.iter_mut().filter(|u| u.component == "wall" || u.component == "roll_wall") {
            u.binds.push(("H", "LH0".into()));
        }
        d = d.on("beyond", lid, &["p1", "p8"]).with("OFF", "S*2.5+2*LH0+60");
        let line = d.last();
        d = d.on("strip", line, &["s", "e"]).with("N", 8).with("PW", "S").with("FA", 45).with("PV", 1);
        let part = d.last();
        d = d.on("glue_flap", part, &["b1", "t1"]).with("FA", 45);
        d.pieces = 3;
        v.push(d.set("S", 130).set("H", 320).set("LH0", 60).set("CT", 26).set("GL", 35).note("LH0 is the height of the lid and the base."));
    }
    // The same with a long body.
    let points: Vec<String> = (1..=8).map(|i| format!("p{i}")).collect();
    let kinds = [Single, Double(0), Single, Double(0), Single, Double(0), Single, Double(0)];
    let cap = |d: Design, level: i32| {
        let d = d.with("PL", "L+3*d()+3").with("PB", "B+3*d()+3").with("CC", "CC-2*d()").with("PV", level);
        let part = d.last();
        (walls(d, part, &points, &kinds, Tab, false).0, part)
    };
    let (d, base) = cap(design("0352", "Long drum with cut corners", F03).base("cut_base"), 0);
    let d = d.on("beyond", base, &["p1", "p2"]).with("OFF", "4*LH0+60");
    let line = d.last();
    let (mut d, lid) = cap(d.on("cut_base", line, &["s", "e"]).with("PT", "Yes"), 2);
    for u in d.uses.iter_mut().filter(|u| matches!(u.component, "wall" | "roll_wall")) {
        u.binds.push(("H", "LH0".into()));
    }
    let d = d.on("beyond", lid, &["p1", "p2"]).with("OFF", "2*LH0+60");
    let line = d.last();
    let d = d.on("octo_strip", line, &["s", "e"]).with("PV", 1);
    let part = d.last();
    let mut d = d.on("glue_flap", part, &["s0", "s1"]).with("FA", 45);
    d.pieces = 3;
    v.push(
        sized(d, 360, 260, 300)
            .set("CC", 70)
            .set("LH0", 60)
            .set("CT", 26)
            .set("GL", 35)
            .note("CC is the size of the cut corners, LH0 the height of the lid and the base."),
    );
    v
}

/// Trays and folders from one flat panel. Number, title, sides, then L, B and H.
const FOLDERS: &[(&str, &str, &str, [i32; 3])] = &[
    ("0400", "One-piece wrap with inner ends", "T wall=H lid=PB-d() tuck=H+d():o-1:s10:i0 cover=B:s11 L wall=H dust=45 R wall=H dust=45", [320, 200, 90]),
    (
        "0432",
        "Crate with round holes and hand holes",
        "T wall=H holes=95 {tab=70} lid=35 {ear=30:s10} B wall=H holes=95 {tab=70} lid=35 {ear=30:s10} L roll=H hand=40 ~hand=40 R roll=H hand=40 ~hand=40",
        [400, 280, 130],
    ),
    (
        "0434",
        "Tray with a rim and folded rim corners",
        "T wall=H {tab=40} lid=40 {web=1} B wall=H {tab=40} lid=40 {web=1} L wall=H hand=45 R wall=H hand=45",
        [380, 260, 140],
    ),
    ("0435", "Stacking tray, double end walls", "T wall=H {tab=70} B wall=H {tab=70} L roll=H lug=10 ^notch=10 R roll=H lug=10 ^notch=10", [380, 260, 110]),
    (
        "0436",
        "Tray with rims held by the ends",
        "T wall=H {tab=60} lid=45:s7 {ear=16:s8} B wall=H {tab=60} lid=45:s7 {ear=16:s8} L wall=H dust=14:s9:q0:r0:o-1 R wall=H dust=14:s9:q0:r0:o-1",
        [380, 280, 80],
    ),
    (
        "0440",
        "Wrap with a lid on the short side",
        "T wall=H B wall=H L wall=H {tab=H} dust=28:q0:r0 R wall=H {tab=H} lid=PL-d() {ear=H*0.6} tuck=28",
        [320, 200, 90],
    ),
    (
        "0442",
        "One-piece folder with hook locks",
        "T wall=H {ear=B*0.6:q0:r0|hook=30} lid=PB-d() {ear=H*0.9} tuck=H*0.7 B wall=H {ear=B*0.6:q0:r0:s4|hook=30} L wall=H:s6 R wall=H:s6",
        [320, 200, 110],
    ),
    (
        "0444",
        "Ends on the front and back wall, deep tuck",
        "T wall=H {wall=B-1:s5:o-1} lid=PB-d() tuck=H*0.5 B wall=H thumb=12 {wall=B-1:s4[ear=B*0.8:s3,ear=B*0.8:s6]}",
        [300, 140, 200],
    ),
    (
        "0445",
        "Tray with hooked ends and tuck lid",
        "T wall=H {ear=B*0.4:q0} lid=PB-d() tuck=40 B wall=H {ear=B*0.4:q0} L wall=H slots=60 dust=40 R wall=H slots=60 dust=40",
        [320, 200, 90],
    ),
    (
        "0446",
        "Can tray, holes in the lids",
        "T wall=H {tab=26} lid=B/2-1 holes=66:n2 tuck=H-2*d()-1:q0:r0 B wall=H {tab=26} lid=B/2-1 holes=66:n2 tuck=H-2*d()-1:q0:r0 L wall=H R wall=H",
        [330, 266, 40],
    ),
    (
        "0447",
        "Book wrap with tuck ends",
        "T wall=H {tab=40} lid=PB-d():s5 {thumb=10} tuck=H-3:s6 {tab=40} B wall=H {tab=40} L wall=H+d():s9 tuck=22:s10 R wall=H+d():s9 tuck=22:s10",
        [320, 220, 55],
    ),
    (
        "0480",
        "Stacking tray with corner flaps",
        "T wall=H B wall=H L wall=H {tab=90} dust=32:q0:r0 {ear=26:s7:o-1} R wall=H {tab=90} dust=32:q0:r0 {ear=26:s7:o-1}",
        [570, 370, 90],
    ),
    ("0401", "Five-panel folder, short side flaps", "T wall=H lid=B/2 B wall=H lid=B/2 L wall=H dust=L*0.25 R wall=H dust=L*0.25", [300, 220, 40]),
    ("0402", "Cross folder, lids on four sides", "T wall=H lid=B/2 B wall=H lid=B/2 L wall=H dust=L*0.45 R wall=H dust=L*0.45", [300, 220, 40]),
    ("0403", "Cross folder with hollow ends", "T wall=H lid=B/2 B wall=H lid=B/2 L hollow=H-d() R hollow=H-d()", [320, 220, 60]),
    ("0406", "Wrap-around box", "T wall=H {wall=60:s1:q3} lid=B {ear=60} glue=30:s10:o0 B wall=H {wall=60:s1:q3} L wall=H R wall=H", [300, 220, 180]),
    ("0409", "One-piece folder, tuck front", "T wall=H {tab=H} lid=PB-d() {ear=H} tuck=H-3 {tab=H-4} B wall=H {tab=H} L wall=H R wall=H", [320, 220, 60]),
    (
        "0410",
        "One-piece folder, double bottom",
        "T wall=H {tab=H} lid=PB-d() {ear=H} tuck=H+d():o-1:s10:i0 cover=B:s11 B wall=H {tab=H} L wall=H R wall=H",
        [320, 200, 60],
    ),
    ("0411", "One-piece folder, lids meet", "T wall=H {tab=H} lid=B/2 {ear=H} B wall=H {tab=H} lid=B/2 {ear=H} L wall=H R wall=H", [320, 200, 60]),
    ("0412", "Folder with long side tabs, lids meet", "T wall=H lid=B/2 B wall=H lid=B/2 L wall=H {tab=70} dust=20 R wall=H {tab=70} dust=20", [320, 220, 50]),
    (
        "0413",
        "Folder with long side tabs, full lid",
        "T wall=H lid=PB-d() tuck=H-4 B wall=H L wall=H {tab=70} dust=20 R wall=H {tab=70} dust=20",
        [320, 220, 50],
    ),
    ("0415", "Tray with side covers", "T wall=H {tab=40} lid=B/2 B wall=H {tab=40} lid=B/2 L wall=H dust=45 R wall=H dust=45", [340, 200, 60]),
    (
        "0416",
        "Tray with lids and ears",
        "T wall=H lid=B/2 {ear=H*0.75:r20} B wall=H lid=B/2 {ear=H*0.75:r20} L wall=H {tab=60} R wall=H {tab=60}",
        [340, 220, 90],
    ),
    ("0420", "Tuck lid tray with side flaps", "T wall=H {tab=55} lid=PB-d() tuck=40 B wall=H {tab=55} L wall=H dust=45 R wall=H dust=45", [320, 220, 100]),
    ("0421", "Tuck lid tray, double end walls", "T wall=H {tab=55} lid=PB-d() tuck=40 B wall=H {tab=55} L roll=H R roll=H", [320, 220, 100]),
    ("0422", "Tray with double end walls", "T wall=H {tab=70} B wall=H {tab=70} L roll=H R roll=H", [320, 220, 90]),
    ("0423", "Tray with double long walls", "T roll=H B roll=H L wall=H {tab=70} R wall=H {tab=70}", [320, 220, 90]),
    (
        "0424",
        "Tray with double long walls and inner tabs",
        "T roll=H {~ear=60:a-90:q2} B roll=H {~ear=60:a-90:q2} L wall=H {tab=60} R wall=H {tab=60}",
        [320, 220, 90],
    ),
    ("0425", "Tray with four double walls", "T roll2=H {tab=60} B roll2=H {tab=60} L roll=H R roll=H", [320, 220, 80]),
    (
        "0426",
        "Box with a lid on the short side",
        "T wall=H {tab=60} B wall=H {tab=60} L roll=H R wall=H lid=PL-d() {ear=H*0.8:r25} tuck=H-4:r25",
        [300, 220, 90],
    ),
    ("0427", "Mailer with locking lid", "T wall=H {tab=70} lid=B+d() {ear=H*0.35:r6} front=H B wall=H {tab=70} L roll=H R roll=H", [260, 190, 70]),
    (
        "0428",
        "Tray with lid and folded side flaps",
        "T wall=H {tab=60} lid=PB-d() tuck=40 B wall=H {tab=60} L wall=H dust=H*0.8:q0:r0 tuck=16:s7:q3 R wall=H dust=H*0.8:q0:r0 tuck=16:s7:q3",
        [320, 220, 100],
    ),
    ("0429", "Mailer with a deep lid", "T wall=H {tab=70} lid=PB-d() {ear=H-4} tuck=H*0.5 B wall=H {tab=70} L roll=H R roll=H", [300, 220, 80]),
    (
        "0430",
        "Crate with hand holes",
        "T wall=H inner=H*0.7 B wall=H inner=H*0.7 L wall=H hand=40 {tab=80} inner=18 R wall=H hand=40 {tab=80} inner=18",
        [400, 280, 120],
    ),
    (
        "0431",
        "Tray with a rim on four sides",
        "T wall=H {tab=60} lid=45 {ear=H-4:s10:q2} B wall=H {tab=60} lid=45 {ear=H-4:s10:q2} L wall=H dust=45:q0:r0 R wall=H dust=45:q0:r0",
        [380, 260, 90],
    ),
    (
        "0433",
        "Tray with a rim and wrapped ends",
        "T wall=H {tab=70} lid=40 B wall=H {tab=70} lid=40 L wall=H inner=H-d()-2 {ear=60:a-90:q2} R wall=H inner=H-d()-2 {ear=60:a-90:q2}",
        [380, 240, 90],
    ),
    (
        "0437",
        "Box with folded corners, lids meet",
        "T wall=H {wall=H*0.8:s3:o-1[-,inner=H*0.7:s8]} lid=B/2 B wall=H {wall=H*0.8:s3:o-1[-,inner=H*0.7:s8]} lid=B/2 L wall=H R wall=H",
        [320, 220, 80],
    ),
    ("0441", "Folder with a hinged lid and small ears", "T wall=H {tab=H} lid=PB-d() {ear=25} tuck=35 B wall=H {tab=H} L wall=H R wall=H", [320, 200, 90]),
    (
        "0443",
        "Ends on the front and back wall, tuck lid",
        "T wall=H {wall=B-1:s4[ear=B*0.8:s3,ear=B*0.8:s6]} lid=PB-d() tuck=40 B wall=H {wall=B-1:s5:o-1}",
        [300, 170, 220],
    ),
    ("0448", "Glued tray that folds flat, separate corners", "T wall=H {tab=H} B wall=H {tab=H} L wall=H {diag=1} R wall=H {diag=1}", [340, 220, 70]),
    ("0449", "Tray with webbed corners", "T wall=H {web=1} B wall=H {web=1} L wall=H R wall=H", [340, 220, 70]),
    ("0450", "Glued tray that folds flat inwards", "T wall=H {diag=1} B wall=H {diag=1} L wall=H {tab=35} R wall=H {tab=35}", [340, 220, 90]),
    ("0451", "Glued tray that folds flat, tabs on the long walls", "T wall=H {tab=35} B wall=H {tab=35} L wall=H {diag=1} R wall=H {diag=1}", [340, 220, 90]),
    ("0452", "Tray, tabs on the short walls", "T wall=H B wall=H L wall=H {tab=60} R wall=H {tab=60}", [320, 220, 70]),
    ("0453", "Tray, tabs on the long walls", "T wall=H {tab=60} B wall=H {tab=60} L wall=H R wall=H", [320, 220, 70]),
    ("0454", "Tray with folded end walls", "T wall=H B wall=H L wall=H {tab=60} inner=H-d()-1 R wall=H {tab=60} inner=H-d()-1", [320, 220, 80]),
    ("0455", "Tray with folded long wall and a flap", "T wall=H {tab=60} lid=B*0.4 B wall=H {tab=60} inner=H-d()-1 L wall=H R wall=H", [300, 240, 70]),
    ("0456", "Tray with four hollow walls", "T hollow2=H {tab=25} B hollow2=H {tab=25} L hollow=H R hollow=H", [340, 240, 70]),
    ("0458", "Tray, stitched or taped corners", "T wall=H B wall=H L wall=H R wall=H", [320, 220, 90]),
    ("0460", "Channel with short ends", "T wall=H {tab=30} B wall=H {tab=30} L wall=H*0.4 R wall=H*0.4", [380, 120, 130]),
    ("0470", "Box with tuck lid, folded long walls", "T wall=H {tab=70} lid=PB-d() tuck=40 B wall=H {tab=70} L roll=H R roll=H", [340, 170, 140]),
    ("0471", "Box with round-eared lid", "T wall=H {tab=70} lid=PB-d() {ear=H*0.55:r30} tuck=40 B wall=H {tab=70} L roll=H R roll=H", [340, 170, 140]),
    (
        "0472",
        "Box with two round-eared lids",
        "T wall=H {tab=70} lid=B/2 {ear=H*0.5:r30} B wall=H {tab=70} lid=B/2 {ear=H*0.5:r30} L roll=H R roll=H",
        [340, 200, 140],
    ),
];

fn folders() -> Vec<Design> {
    let mut v: Vec<Design> = FOLDERS
        .iter()
        .map(|(no, title, sides, [l, b, h])| {
            let mut d = sized(tray_for(design(no, title, F04), sides), *l, *b, *h);
            if sides.contains("hollow") {
                d = d.set("BW", 30).set("BF", 22);
            }
            d
        })
        .collect();
    let points = ["tl", "tr", "br", "bl"].map(String::from);
    let hook = design("0457", "Tray with hook corners", F04).base("panel").with("PL", "L+2*d()").with("PB", "B+2*d()");
    v.push(sized(walls(hook, 0, &points, &[Wall::Single; 4], Corner::Hook, false).0.set("CT", 40), 320, 220, 110));
    // Two strips that cross each other.
    let strip = |sides, level| Piece { base: "panel", length: "L+2*d()", width: "B+2*d()", level, upside_down: false, sides };
    let (d, r) = piece(design("0404", "Two crossed strips", F04), None, &strip("L wall=H lid=L/2 R wall=H lid=L/2", 0));
    let (d, _) = piece(d, Some(&r), &strip("T wall=H lid=B/2 B wall=H lid=B/2", 0));
    v.push(sized(d, 300, 220, 45));
    let outer = Piece { base: "panel", length: "L+4*d()", width: "B+2*d()", level: -1, upside_down: false, sides: "T wall=H lid=B/2 B wall=H lid=B/2" };
    let end = Piece { base: "panel", length: "B-1", width: "H-2*d()", level: -1, upside_down: false, sides: "T pad=60 B pad=60" };
    let (d, r) = piece(design("0405", "Wrap with two end pieces", F04), None, &outer);
    let (d, r) = piece(d, Some(&r), &end);
    let (d, _) = piece(d, Some(&r), &end);
    v.push(sized(d, 320, 220, 60).note("The end pieces stand inside the wrap."));
    // A tray whose corners are cut. The ends of the walls close them.
    let mut d = design("0459", "Tray with cut corners", F04).base("cut_base").with("PL", "L+2*d()").with("PB", "B+2*d()");
    for (i, side) in [["p1", "p2"], ["p3", "p4"], ["p5", "p6"], ["p7", "p8"]].iter().enumerate() {
        // The ends of the long walls close the corner. The others are glued to them.
        let reach = if i % 2 == 0 { "CC*1.41-2" } else { "CC*0.9" };
        d = d.on("wall", 0, side);
        let wall = d.last();
        for ends in [["l0", "l1"], ["r1", "r0"]] {
            d = d.on("leaf", wall, &ends).with("LH", reach).with("LA", 45).with("LS", 1).with("LQ", 2).with("LN", 7).with("LO", i % 2);
        }
    }
    v.push(sized(d, 400, 300, 45).set("CC", 50));
    v
}

fn slides() -> Vec<Design> {
    // The three sleeves that all the others are made of, each around another pair of sides.
    let turn = |no: &str, title: &str, l: &str, b: &str, h: &str| {
        let mut d = design(no, title, F05).base("base4c");
        d.uses[0].binds.extend([("L", l.to_string()), ("B", b.to_string()), ("H", h.to_string())]);
        d.on("glue_flap", 0, SEAM).set("GL", 30)
    };
    let mut v = vec![
        sized(turn("0501", "Sleeve around the height", "L", "B", "H"), 300, 200, 80),
        sized(turn("0502", "Sleeve around the width", "L", "H", "B"), 300, 200, 80),
        sized(turn("0503", "Sleeve around the length", "B", "H", "L"), 300, 200, 80),
    ];
    for (no, title, outer, inner) in [
        ("0504", "Two sleeves, rim and width", ["L", "B", "H"], ["L", "H", "B"]),
        ("0505", "Two sleeves, width and length", ["L", "H", "B"], ["B", "H", "L"]),
        ("0507", "Two sleeves, rim and length", ["L", "B", "H"], ["B", "H", "L"]),
        ("0509", "Two sleeves, one inside the other", ["B", "H", "L"], ["B", "H", "L"]),
    ] {
        let mut d = design(no, title, F05).base("base4c");
        let more = |e: &str| format!("{e}+2*d()+1");
        d.uses[0].binds.extend([("L", more(outer[0])), ("B", more(outer[1])), ("H", outer[2].to_string())]);
        d = d.on("glue_flap", 0, SEAM).on("beyond", 0, &["t0", "t1"]).with("OFF", 60);
        let line = d.last();
        d = d.on("base4c", line, &["s", "e"]).with("L", inner[0]).with("B", inner[1]).with("H", inner[2]);
        let part = d.last();
        d = d.on("glue_flap", part, SEAM).set("GL", 30);
        d.pieces = 2;
        v.push(sized(d, 300, 200, 80));
    }
    // A wrap and a ring around it.
    for (no, title) in [("0510", "Wrap with a ring"), ("0511", "Wrap with a ring that has end flaps")] {
        let wrap = Piece { base: "panel", length: "L", width: "B+2*d()", level: 0, upside_down: false, sides: "T wall=H lid=B+d() tuck=40 B wall=H" };
        let (mut d, r) = piece(design(no, title, F05), None, &wrap);
        d = d.on("beyond", r.part, &["tl", "tr"]).with("OFF", format!("{}+60", r.up));
        let line = d.last();
        d = d.on("base4c", line, &["s", "e"]).with("L", "L+3*d()").with("B", "B+4*d()+1").with("H", "H").with("PV", 1);
        let part = d.last();
        d = d.on("glue_flap", part, SEAM).set("GL", 30);
        if no == "0511" {
            // Flaps on the short sides only: they close the ends of the wrap.
            for ends in [["t1", "t2"], ["t3", "t4"]] {
                d = d.on("leaf", part, &ends).with("LH", 60).with("LN", 4).with("LS", 6);
            }
        }
        d.pieces = 2;
        v.push(sized(d, 300, 220, 140));
    }
    let wrap = Piece { base: "panel", length: "L", width: "B+2*d()", level: -1, upside_down: false, sides: "T wall=H lid=B+d() tuck=40 B glue=30" };
    let around = "T dust=30:q2:r0 B dust=30:q2:r0 L pad=B {dust=30:q2:r0} glue=30 R pad=B {dust=30:q2:r0} glue=30";
    let (d, r) = piece(design("0512", "Lid wrap and three walls with rims", F05), None, &wrap);
    let (d, _) = piece(d, Some(&r), &Piece { base: "frame", length: "L+2*d()", width: "H", level: -1, upside_down: false, sides: around });
    v.push(sized(d, 300, 200, 130));
    v
}

fn rigid() -> Vec<Design> {
    // Body, then the two ends. Every end stands inside or outside the body.
    let make = |no: &str, title: &str, body: &str, end: &str| {
        let d = design(no, title, F06);
        let (d, r) = piece(d, None, &Piece { base: "panel", length: "L+2*d()", width: "B+2*d()", level: -1, upside_down: false, sides: body });
        let ends = Piece { base: "panel", length: "B-1", width: "H-d()", level: -1, upside_down: false, sides: end };
        let (d, r) = piece(d, Some(&r), &ends);
        let (d, _) = piece(d, Some(&r), &ends);
        sized(d, 320, 200, 160).note("The body and two ends that are glued or stitched to it.")
    };
    // The body goes around the length and the width, and its ends are set in.
    let ring = |no: &str, title: &str, end: &str| {
        let d = design(no, title, F06).base("base4c").on("glue_flap", 0, SEAM).set("GL", 30);
        let mut d = d.on("beyond", 0, &["t0", "t1"]).with("OFF", 0);
        let mut before = Reach { part: d.last(), up: "0".into() };
        // The first end hangs on the line of the tube, the second one on the first.
        for (i, points) in [["s", "e"], ["tl", "tr"]].iter().enumerate() {
            d = d.on("beyond", before.part, points).with("OFF", format!("{}+110", before.up));
            let line = d.last();
            d = d.on("panel", line, &["s", "e"]).with("PL", "L-1").with("PB", "B-1");
            let part = d.last();
            let (next, up, _) = super::blank::sides(d, part, end);
            d = next;
            before = Reach { part, up };
            d.pieces = i + 2;
        }
        sized(d, 300, 200, 220).note("A tube and two ends that are glued or stitched into it.")
    };
    // Two equal parts. Each one has a long wall and an end with a hollow post.
    let end = "R pad=B-d() {dust=B/2:q0:r0} pad=PO {dust=B/2:q0:r0} pad=B-2*d() {dust=B/2:q0:r0} glue=30 T lid=B/2:s5 B lid=B/2:s5";
    let half = Piece { base: "frame", length: "L", width: "H", level: -1, upside_down: false, sides: end };
    let (d, r) = piece(design("0621", "Two halves with hollow posts at the ends", F06), None, &half);
    let (d, _) = piece(d, Some(&r), &half);
    let halves = sized(d, 420, 120, 240).set("PO", 60).note("Two equal parts that face each other. PO is the width of the posts.");
    vec![
        make("0601", "Body with a lid, ends with a top flap", "T wall=H {tab=30} lid=B B wall=H {tab=30} lid=30 L wall=30 R wall=30", "T dust=35:q0:r0"),
        make("0602", "Body with a tuck lid, ends with a top flap", "T wall=H {tab=30} lid=B tuck=40 B wall=H {tab=30} lid=30 L wall=30 R wall=30", "T dust=35"),
        make("0605", "Lids that meet, ends with flanges", "T wall=H lid=B/2 B wall=H lid=B/2", "T tuck=30 B tuck=30 L wall=30 R wall=30"),
        make("0606", "Body with flanges, lids that meet", "T wall=H {tab=30} lid=B/2 {ear=30} B wall=H {tab=30} lid=B/2 {ear=30} L wall=30 R wall=30", ""),
        make("0607", "Full lid, ends with flanges", "T wall=H lid=B B wall=H lid=30", "T wall=30 B wall=30 L wall=30 R wall=30"),
        make("0608", "Tuck lid, ends with flanges", "T wall=H lid=B tuck=40 B wall=H", "T wall=30 B wall=30 L wall=30 R wall=30"),
        make("0610", "Ends set in, flanges outwards", "T wall=H lid=B B wall=H lid=30", "T wall=30:a-90 B wall=30:a-90 L wall=30:a-90 R wall=30:a-90"),
        make("0620", "Slotted top, ends with top flaps", "T wall=H lid=B/2 B wall=H lid=B/2", "T dust=B/2:q0:r0 B wall=30 L wall=30 R wall=30"),
        ring(
            "0615",
            "Tube with ends set in, double flanges",
            "T wall=30:a-90 inner=28 B wall=30:a-90 inner=28 L wall=30:a-90 inner=28 R wall=30:a-90 inner=28",
        ),
        ring("0616", "Tube with ends set in", "T wall=30:a-90 B wall=30:a-90 L wall=30:a-90 R wall=30:a-90"),
        halves,
    ]
}

fn ready_glued() -> Vec<Design> {
    let crash = |no: &str, title: &str| end(body(no, title, F07), "crash_lock", true, 1).set("A", "L");
    let mut v = vec![
        sized(crash("0700", "Crash-lock tray, open top"), 300, 200, 100).set("AH", "d()"),
        crash("0701", "Crash-lock with cover flap, slotted top").with("CV", "Yes").on("rsc_flaps", 0, TOP),
        flaps(crash("0703", "Crash-lock with cover flap, full overlap top").with("CV", "Yes"), false, FULL, HALF),
        crash("0711", "Crash-lock bottom, slotted top").on("rsc_flaps", 0, TOP),
        flaps(crash("0712", "Crash-lock bottom, long inner flaps"), false, HALF, "(L+AS)*0.42"),
        sized(end(crash("0713", "Crash-lock bottom, tuck top"), "tuck_top", false, 1).set("LD", "B+AS-d()").set("TH", 35), 240, 160, 180),
    ];
    for (no, title, sides, [l, b, h]) in [
        (
            "0718",
            "Ready-glued tray with folded long walls",
            "T wall=H {tab=H*0.8} inner=H-d()-1 B wall=H {tab=H*0.8} inner=H-d()-1 L wall=H {diag=1} R wall=H {diag=1}",
            [340, 220, 80],
        ),
        (
            "0747",
            "Ready-glued box with tuck lid and ears",
            "T wall=H {tab=60} lid=PB-d() {ear=H*0.6} tuck=40 B wall=H {tab=60} L wall=H {diag=1} R wall=H {diag=1}",
            [320, 220, 90],
        ),
        (
            "0748",
            "Ready-glued box with tuck lid",
            "T wall=H {tab=60} lid=PB-d() tuck=40 B wall=H {tab=60} L wall=H {diag=1} dust=35 R wall=H {diag=1} dust=35",
            [320, 220, 90],
        ),
        (
            "0759",
            "Ready-glued box, lid as deep as the base",
            "T wall=H {web=1} lid=B+2*d() {wall=H-2:s8} tuck=H-2:o-1:i0 B wall=H {web=1} L wall=H {diag=1} R wall=H {diag=1}",
            [280, 200, 70],
        ),
        (
            "0761",
            "Ready-glued box with a cap lid",
            "T wall=H {tab=60} lid=B+2*d() {ear=35:o0} tuck=35:o-1:i0 B wall=H {tab=60} L wall=H {diag=1} R wall=H {diag=1}",
            [300, 220, 100],
        ),
    ] {
        v.push(sized(tray_for(design(no, title, F07), sides), l, b, h));
    }
    let standing = |no: &str, title: &str, cross: &str| body(no, title, F07).on("crash_divider", 0, BOTTOM).mirrored().with("CR", cross).set("CE", "H*0.6");
    v.push(sized(standing("0715", "Crash-lock bottom that makes six cells", "Yes"), 270, 180, 300).on("rsc_flaps", 0, TOP).with("FO", HALF).with("FI", HALF));
    let display = standing("0716", "Crash-lock box that becomes a display", "No").on("tear_front", 0, &["t0", "t1", "t2", "t3", "t4"]);
    let mut display = display.on("leaf", 0, &["t3", "t4"]).with("LH", "L*0.45").with("LN", 1).with("LS", 7).with("LI", 1);
    let lid = display.last();
    display = display.on("leaf", lid, &["l1", "r1"]).with("LH", "L*0.55").with("LN", 1).with("LA", 0).with("LS", 7);
    display = display.on("leaf", lid + 1, &["l1", "r1"]).with("LH", 30).with("LN", 2).with("LS", 8).with("LI", 1).with("LR", 8).with("LO", 1);
    for ends in [["t0", "t1"], ["t2", "t3"]] {
        display = display.on("leaf", 0, &ends).with("LH", 40).with("LN", 4).with("LS", 6).with("LI", 2).with("LQ", 5).with("LO", 1);
    }
    v.push(sized(display, 280, 220, 180).note("The part above the perforated line comes off, and the lid stands up behind the goods."));
    let cans = "T wall=H {tab=30} lid=B+d() holes=74:n3 {ear=H-4} glue=30:s10:o-1 B wall=H {tab=30} L wall=H R wall=H";
    v.push(sized(tray_for(design("0751", "Can tray, closed, with holes", F07), cans), 300, 225, 60));
    let cups = tray(design("0752", "Carrier strip with cups", F07), "L", "B", "T wall=H lid=B wall=H:s10 glue=B*0.8:s11:o0 ^cups=H");
    v.push(sized(cups, 420, 60, 62));
    for (no, title, sides) in [
        ("0773", "Crate with webbed ends, folded over", "T wall=H B wall=H L wall=H {web=1} inner=H-d()-1 R wall=H {web=1} inner=H-d()-1"),
        (
            "0774",
            "Crate with webbed ends and double long walls",
            "T wall=H inner=H-d()-1 B wall=H inner=H-d()-1 L wall=H hand=45 {web=1} inner=H*0.35 R wall=H hand=45 {web=1} inner=H*0.35",
        ),
    ] {
        v.push(sized(tray_for(design(no, title, F07), sides), 380, 280, 130));
    }
    // Produce trays with high corners.
    for (no, title, corner, flat) in [
        ("0770", "Produce tray with corner posts", Corner::Tab, false),
        ("0771", "Produce tray with webbed corner posts", Corner::Web, false),
        ("0772", "Produce tray that folds flat", Corner::Tab, true),
    ] {
        let points = ["tl", "tr", "br", "bl"].map(String::from);
        let mut d = design(no, title, F07).base("panel").with("PL", "L+2*d()").with("PB", "B+2*d()");
        let first = d.uses.len();
        d = walls(d, 0, &points, &[Wall::Single; 4], corner, flat).0;
        for u in d.uses.iter_mut().skip(first).filter(|u| u.component == "wall") {
            u.component = "post_wall";
        }
        v.push(sized(d.set("CT", 55).set("PO", "H"), 560, 360, 110));
    }
    v
}

/// Pads, frames and corner protectors: rows of panels. Number, title, base, sides, L, B, H.
const ROWS: &[(&str, &str, &str, &str, &str, &str, [i32; 3])] = &[
    ("0904", "Frame that closes in the middle", "frame", "L", "H", "R pad=B pad=L/2-1 L pad=B pad=L/2-1", [300, 200, 100]),
    ("0905", "Frame open at one corner", "frame", "L", "H", "R pad=B pad=L L pad=B", [300, 200, 100]),
    ("0906", "Frame with a short last side", "frame", "L", "H", "R pad=B pad=L*0.7 L pad=B", [300, 200, 100]),
    ("0907", "Liner, gap in the lid", "panel", "L", "B", "R wall=H lid=L*0.4 L wall=H lid=L*0.4", [300, 200, 120]),
    ("0908", "Frame with a gap", "frame", "L", "H", "R pad=B pad=L*0.4 L pad=B pad=L*0.4", [300, 200, 100]),
    ("0909", "Liner, gap in the long lid", "panel", "L", "B", "T wall=H lid=B*0.4 B wall=H lid=B*0.4", [300, 200, 120]),
    ("0910", "Liner, lids meet", "panel", "L", "B", "T wall=H lid=B/2-1 B wall=H lid=B/2-1", [300, 200, 120]),
    ("0911", "Loose tray insert", "panel", "L", "B", "T wall=H B wall=H L wall=H {tab=H} R wall=H {tab=H}", [280, 200, 50]),
    ("0913", "Six-sided liner with folded rims", "frame", "L", "H", "T inner=30 B inner=30 R pad=L:a60 {inner=30} pad=L:a60 {inner=30} L pad=L:a60 {inner=30} pad=L:a60 {inner=30} pad=L*0.7:a60 {inner=30}", [160, 100, 160]),
    ("0914", "Square tube with a double side", "panel", "L", "B", "T wall=B:s2 lid=B:s2 cover=B:s3 inner=B-2*d():a90:s3 ", [300, 80, 80]),
    ("0920", "Two cells with a double middle wall", "frame", "L", "H", "R pad=B pad=L/2-d() pad=B-2*d() pad=30:a-90 L pad=B pad=L/2-d() pad=B-2*d() pad=30:a-90", [300, 160, 160]),
    ("0921", "Two cells", "frame", "L", "H", "R pad=B pad=L/2-d() pad=B-2*d() L pad=B pad=L/2-d() pad=B-2*d()", [300, 160, 160]),
    ("0940", "Spacer with two hollow ends", "panel", "L", "B", "R pad=H pad=L/2-3*d() pad=H-d() pad=L/2-6*d() L pad=H pad=L/2-3*d() pad=H-d() pad=L/2-6*d()", [320, 160, 45]),
    ("0941", "Raised pad with hollow feet outside", "panel", "L", "B", "R pad=H:a90 pad=BW:a-90 pad=H:a-90 pad=BW-d():a-90 pad=H-2*d():a-90 L pad=H:a90 pad=BW:a-90 pad=H:a-90 pad=BW-d():a-90 pad=H-2*d():a-90", [220, 160, 50]),
    ("0942", "Pad with braced hollow feet", "panel", "L", "B", "R pad=H pad=BW pad=H*0.7 pad=BW*1.1:a125 L pad=H pad=BW pad=H*0.7 pad=BW*1.1:a125", [320, 160, 50]),
    ("0943", "Pad with zigzag ends", "panel", "L", "B", "R pad=H:a75 pad=H:a-150 pad=H:a150 pad=H:a-150 L pad=H:a75 pad=H:a-150 pad=H:a150 pad=H:a-150", [260, 160, 50]),
    ("0944", "Pad with triangular folds", "panel", "L", "B", "R pad=H:a120 pad=H*1.2:a-120 pad=H:a-120 pad=H:a120 L pad=H:a120 pad=H*1.2:a-120 pad=H:a-120 pad=H:a120", [220, 160, 45]),
    ("0945", "Pad with triangular feet", "panel", "L", "B", "R pad=H pad=H*1.35:a135 pad=H*0.7:a135 L pad=H pad=H*1.35:a135 pad=H*0.7:a135", [320, 160, 50]),
    ("0946", "Pad with hollow feet", "panel", "L", "B", "R pad=H pad=BW pad=H-d() pad=BW-2*d() L pad=H pad=BW pad=H-d() pad=BW-2*d()", [320, 160, 50]),
    ("0947", "Raised pad with spiral feet", "panel", "L", "B", "R pad=H:a90 pad=BW:a-90 pad=H:a-90 pad=BW-d():a-90 pad=H-2*d():a-90 pad=BW-3*d():a-90 L pad=H:a90 pad=BW:a-90 pad=H:a-90 pad=BW-d():a-90 pad=H-2*d():a-90 pad=BW-3*d():a-90", [220, 160, 50]),
    ("0948", "Pad with stepped ends", "panel", "L", "B", "R pad=H*0.4:a-90 pad=BW:a90 pad=H:a90 pad=BW-d():a90 pad=BW*0.8:a130 L pad=H*0.4:a-90 pad=BW:a90 pad=H:a90 pad=BW-d():a90 pad=BW*0.8:a130", [220, 160, 50]),
    ("0949", "Pad with folded ends", "panel", "L", "B", "R pad=3*d() pad=BW L pad=3*d() pad=BW", [320, 200, 30]),
    ("0950", "Pad with ends folded twice", "panel", "L", "B", "R pad=3*d() pad=BW pad=3*d():a-90 pad=BW:a-90 L pad=3*d() pad=BW pad=3*d():a-90 pad=BW:a-90", [320, 200, 30]),
    ("0951", "Channel", "panel", "L", "B", "R pad=H L pad=H", [320, 200, 60]),
    ("0965", "Glued block of layers", "panel", "L", "B", "R pad=L:a180 pad=L:a-180 L pad=L:a-180 pad=L:a180", [120, 160, 20]),
    ("0967", "Rolled block with a step", "panel", "L", "B", "R pad=H*0.35 pad=L*0.5 pad=H*0.65:a-90 pad=L*0.5-d() pad=H-d() pad=L*0.5-3*d() pad=H-4*d()", [160, 200, 120]),
    ("0966", "Block of layers", "panel", "L", "B", "R pad=L:a180 pad=L:a-180 pad=L:a180 pad=L:a-180", [120, 160, 20]),
    ("0970", "Edge protector", "panel", "L", "B", "R pad=L", [60, 300, 20]),
    ("0971", "Edge protector, double inside", "panel", "L", "B", "R pad=L pad=2*d():a90 pad=L-4*d():a90 L pad=2*d():a90 pad=L-4*d():a90", [70, 300, 20]),
    ("0972", "Edge protector, double outside", "panel", "L", "B", "R pad=L pad=2*d():a-90 pad=L:a-90 L pad=2*d():a-90 pad=L:a-90", [70, 300, 20]),
    ("0973", "Hollow edge protector with middle walls", "panel", "L", "B", "R pad=L pad=L*0.7:a135 pad=L*0.6:a90 L pad=L*0.7:a135 pad=L*0.6:a90", [90, 300, 20]),
    ("0974", "Star edge protector", "panel", "L", "B", "R pad=L pad=L*0.72:a145 pad=L*0.5:a80 L pad=L*0.72:a145 pad=L*0.5:a80", [90, 300, 20]),
    ("0975", "Corner post with double legs", "panel", "L", "B", "R pad=L pad=L*0.7:a-45 pad=(L*1.2-2*d())*1.414:a-135 pad=L*0.6-2*d():a-135 pad=L-6*d():a-45 L pad=L*0.7:a-45 pad=(L*1.2-2*d())*1.414:a-135 pad=L*0.6-2*d():a-135 pad=L-6*d():a-45", [70, 300, 20]),
    ("0976", "Edge protector, double on both sides", "panel", "L", "B", "R pad=L pad=2*d():a90 pad=L-4*d():a90 pad=2*d():a-90 pad=L-6*d():a-90 L pad=2*d():a90 pad=L-4*d():a90 pad=2*d():a-90 pad=L-6*d():a-90", [90, 300, 20]),
];

fn inserts() -> Vec<Design> {
    let mut v = vec![
        design("0900", "Pad for the top and bottom", F09).base("panel").set("L", 300).set("B", 200),
        design("0901", "Layer pad", F09).base("panel").set("L", 298).set("B", 198),
        design("0902", "Divider across", F09).base("panel").with("PL", "B").with("PB", "H").set("B", 200).set("H", 150),
        design("0903", "Divider along", F09).base("panel").with("PL", "L").with("PB", "H").set("L", 300).set("H", 150),
    ];
    for (no, title, base, length, width, sides, [l, b, h]) in ROWS {
        let mut d = piece(design(no, title, F09), None, &Piece { base, length, width, level: -1, upside_down: false, sides }).0;
        d = d.set("L", l).set("B", b);
        if sides.contains('H') || *width == "H" {
            d = d.set("H", h);
        }
        if sides.contains("BW") {
            d = d.set("BW", 45);
        }
        v.push(d);
    }
    // Strips with any number of panels.
    for n in 2..=19 {
        let turns = |count: usize| (0..count).map(|i| format!("pad=PW:a{} ", if (i + 1) % 4 < 2 { 90 } else { -90 })).collect::<String>();
        let sides = format!("R {} L {}", turns(n / 2), turns(n - 1 - n / 2));
        let strip = Piece { base: "panel", length: "PW", width: "B", level: -1, upside_down: false, sides: &sides };
        let d = piece(design(&format!("{:04}", 980 + n), &format!("Strip with {n} panels"), F09), None, &strip).0;
        v.push(d.set("PW", 50).set("B", 200).note("The fold angles can be changed one by one in 3D."));
    }
    // A sleeve part and a cross strip.
    let (d, r) = piece(
        design("0929", "Frame and a strip across it", F09),
        None,
        &Piece { base: "panel", length: "L", width: "B", level: -1, upside_down: false, sides: "L wall=H R wall=H" },
    );
    let (d, _) = piece(d, Some(&r), &Piece { base: "panel", length: "B-2", width: "H*0.9", level: -1, upside_down: false, sides: "T wall=L*0.4 B wall=L*0.4" });
    v.push(sized(d, 240, 160, 120));
    // Partitions: strips with slots half way that slide into each other.
    for (no, title, along, across) in [
        ("0930", "Cross divider, four cells", 1, 1),
        ("0931", "Divider, nine cells", 2, 2),
        ("0932", "Divider with folded ends", 2, 2),
        ("0933", "Divider, twelve cells", 3, 2),
        ("0934", "Divider, thirty-five cells", 6, 4),
        ("0935", "Divider, uneven cells", 3, 1),
    ] {
        let ends = no == "0932";
        let mut d = design(no, title, F09).base("divider").with("DL", "L").with("DN", along).with("DH2", "H");
        if ends {
            d = d.on("leaf", 0, &["l0", "l1"]).with("LH", "EL").with("LN", 8).on("leaf", 0, &["r1", "r0"]).with("LH", "EL").with("LN", 8).set("EL", 50);
        }
        d = d.on("beyond", 0, &["l0", "r0"]).with("OFF", "H+40");
        let line = d.last();
        d = d.on("divider", line, &["s", "e"]).with("DL", "B").with("DN", across).with("DH2", "H").with("DU", "Yes");
        let part = d.last();
        if ends {
            d = d.on("leaf", part, &["l0", "l1"]).with("LH", "EL").with("LN", 8).on("leaf", part, &["r1", "r0"]).with("LH", "EL").with("LN", 8);
        }
        d.pieces = 2;
        v.push(sized(d, 360, 240, 120).note(&format!("Cut {across} of the long strip and {along} of the short one.")));
    }
    v
}

pub fn all() -> Vec<Design> {
    [slotted(), telescopes(), folders(), slides(), rigid(), ready_glued(), inserts()].concat()
}
