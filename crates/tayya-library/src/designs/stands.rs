//! More displays for the counter and the floor: other sides, backs, bottoms, inserts and trays
//! that stand on each other. `displays.rs` has the first ones.

use super::blank::{piece, sides, Piece, Reach};
use super::displays::{floor, new, Sides, COUNTER, FLOOR};
use super::Design;

/// The side walls of a counter display.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Side {
    Straight,
    Slanted,
    Curved,
    Steps,
}

/// Tray with a back that goes up as a header, or without one. HF is the front, H the sides.
pub(super) fn open_tray(no: u32, title: &str, side: Side, double: bool, header: Option<&str>) -> Design {
    let mut d = new(no, title, COUNTER).base("panel").with("PL", "L+2*d()").with("PB", "B+2*d()");
    d.uses[0].binds.push(("PV", "0".into()));
    d = match header {
        Some(round) => d.on("header", 0, &["tl", "tr"]).with("HR", round),
        None => d.on("wall", 0, &["tl", "tr"]),
    };
    let back = d.last();
    d = if double { d.on("roll_wall", 0, &["br", "bl"]).with("H", "HF").with("RS", 2).with("RK", 0) } else { d.on("wall", 0, &["br", "bl"]).with("H", "HF") };
    let front = d.last();
    for (ends, high_left) in [(["tr", "br"], "Yes"), (["bl", "tl"], "No")] {
        d = match side {
            Side::Straight => d.on("wall", 0, &ends),
            Side::Slanted => d.on("slant_wall", 0, &ends).with("H1", "HF").with("H2", "H").with("HF", "W*0.35").with("SF", high_left),
            Side::Curved => d.on("wall_curve", 0, &ends).with("SF", high_left),
            Side::Steps => d.on("stair_wall", 0, &ends).with("SF", high_left),
        };
    }
    for wall in [back, front] {
        d = d.on("corner_tab", wall, &["l0", "l1"]).on("corner_tab", wall, &["r1", "r0"]);
    }
    d.set("L", 240)
        .set("B", 180)
        .set("H", 130)
        .set("HF", 50)
        .set("CT", 24)
        .set("H2", "H")
        .note("HF is the height at the front, H the height of the sides at the back.")
}

fn trays() -> Vec<Design> {
    let mut v = Vec::new();
    for (i, (side, name)) in
        [(Side::Curved, "curved sides"), (Side::Steps, "sides with steps"), (Side::Slanted, "slanted sides"), (Side::Straight, "straight sides")]
            .into_iter()
            .enumerate()
    {
        for (j, (double, header, what)) in [
            (false, Some("40"), "round header"),
            (true, Some("40"), "double front"),
            (false, Some("min(L/2-1,BH-H)"), "arched header"),
            (false, None, "no header"),
        ]
        .into_iter()
        .enumerate()
        {
            // The first displays already have slanted and straight sides with a header.
            if i > 1 && header.is_some() {
                continue;
            }
            let no = if i > 1 { 154 + i as u32 } else { 130 + 10 * i as u32 + j as u32 };
            v.push(open_tray(no, &format!("Counter display, {name}, {what}"), side, double, header));
        }
    }
    v
}

/// Glued boxes that stand up by themselves.
fn glued() -> Vec<Design> {
    let mut v = Vec::new();
    for (i, (name, component)) in
        [("crash-lock bottom", "crash_lock"), ("snap-lock bottom", "snap_lock"), ("tuck bottom", "tuck_top"), ("glued bottom", "seal_end")]
            .into_iter()
            .enumerate()
    {
        let d = new(170 + i as u32, &format!("Counter display with a glued seam, {name}"), COUNTER)
            .base("display_body")
            .on("glue_flap", 0, &["b0", "t0"])
            .set("GL", 20);
        v.push(
            d.on(component, 0, &["b0", "b1", "b2", "b3", "b4"])
                .mirrored()
                .with("LP", if component == "tuck_top" { 3 } else { 1 })
                .note("HF is the height at the front, HS of the sides, BH of the back."),
        );
    }
    // For hanging goods and for one kind of goods in a tower.
    let d = new(174, "Counter display with hooks", COUNTER).base("display_body").on("glue_flap", 0, &["b0", "t0"]).set("GL", 20);
    let d = d.on("crash_lock", 0, &["b0", "b1", "b2", "b3", "b4"]).mirrored().with("LP", 1).on("hook_rows", 0, &["k0", "k1"]).with("HKR", 2).with("HKP", 100);
    v.push(d.set("BH", 380).set("HF", 40).set("HS", 90).note("The hooks go into the small holes of the back."));
    v
}

/// What stands in a tray.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Insert {
    /// A stair with so many steps.
    Steps(usize),
    /// A floor that lifts the goods up.
    Raised,
    /// The same with rows of holes.
    Holes,
    /// Two steps with a row of holes each.
    StepsWithHoles,
    /// Two combs that make cells.
    Cells,
}

/// A tray for the counter with something inside.
pub(super) fn filled_tray(no: u32, title: &str, side: Side, double: bool, header: Option<&str>, what: Insert) -> Design {
    let mut d = open_tray(no, title, side, double, header);
    let back = if header.is_some() { "BH" } else { "H" };
    if what == Insert::Cells {
        let mut part = 0;
        for (i, (length, slots, up)) in [("L-1", 3, "No"), ("B-1", 1, "Yes")].into_iter().enumerate() {
            d = d.on("beyond", part, &if i == 0 { ["tl", "tr"] } else { ["l0", "r0"] }).with("OFF", if i == 0 { format!("{back}+40") } else { "HF+25".into() });
            let line = d.last();
            d = d.on("divider", line, &["s", "e"]).with("DL", length).with("DN", slots).with("DH2", "HF-2").with("DU", up);
            part = d.last();
            d.pieces += 1;
        }
        return d;
    }
    let (width, text, down, rows) = match what {
        Insert::Steps(n) => {
            let mut t = format!("T pad=SH pad=B/{n}-1-d():a-90:s3");
            for i in 1..n - 1 {
                t += &format!(" pad=SH:s{} pad=B/{n}-1-d():a-90:s{}", 2 + 2 * i, 3 + 2 * i);
            }
            (format!("B/{n}"), t + " B pad=SH*0.5:a-90", false, 0)
        }
        Insert::StepsWithHoles => ("B/2".into(), "T pad=SH pad=B/2-1:a-90:s3 B pad=SH*0.5:a-90".into(), false, 1),
        _ => ("B-2".into(), "T pad=SH:a90 B pad=SH:a90 L pad=SH:a90 R pad=SH:a90".into(), true, if what == Insert::Holes { 3 } else { 0 }),
    };
    let r = Reach { part: 0, up: back.into() };
    let (mut d, r) = piece(d, Some(&r), &Piece { base: "panel", length: "L-2", width: &width, level: 0, upside_down: down, sides: &text });
    if !down {
        d.uses[r.part].binds.push(("PU", "SH*0.5".into()));
    }
    if rows > 0 {
        let holes = |d: Design, part: usize, on: [&str; 2]| {
            d.on("deck_holes", part, &on)
                .with("NC", 6)
                .with("NR", rows)
                .with("DM", "L/6")
                .with("DHR", "DH1")
                .with("DPY", if rows == 3 { "(B-2)/3" } else { "B/2" })
        };
        d = holes(d, r.part, ["tl", "tr"]);
        if what == Insert::StepsWithHoles {
            // The upper step has holes too.
            d = holes(d, r.part + 2, ["l1", "r1"]);
        }
        d = d.set("DH1", 24);
    }
    d.set("SH", if down { 40 } else { 30 }).note(if rows > 0 {
        "SH is the height of a step, DH1 the size of the holes."
    } else {
        "SH is the height of a step."
    })
}

fn inserts() -> Vec<Design> {
    [
        (150, "Counter display with four steps", Side::Slanted, Insert::Steps(4)),
        (151, "Counter display with a raised floor", Side::Slanted, Insert::Raised),
        (152, "Counter display with holes for tubes", Side::Slanted, Insert::Holes),
        (153, "Counter display with two steps and holes", Side::Slanted, Insert::StepsWithHoles),
        (158, "Counter display with compartments", Side::Slanted, Insert::Cells),
        (159, "Counter display with compartments, curved sides", Side::Curved, Insert::Cells),
    ]
    .into_iter()
    .map(|(no, title, side, what)| filled_tray(no, title, side, false, Some("40"), what))
    .collect()
}

/// Boxes for the way to the shop whose lid becomes the header.
fn lid_headers() -> Vec<Design> {
    let mut v = Vec::new();
    for (no, title, back) in [
        (160, "Display box, lid stands up as header", "T wall=H {tab=40} lid=B+d():a0:r25"),
        (161, "Display box, lid folds back and down", "T wall=H {tab=40} pad=HT:a0 inner=HT-2:s3"),
    ] {
        let mut d = new(no, title, COUNTER).base("panel").with("PL", "L+2*d()").with("PB", "B+2*d()");
        d = sides(d, 0, &format!("{back} B wall=HF {{tab=40}}")).0;
        for (ends, high) in [(["tr", "br"], "Yes"), (["bl", "tl"], "No")] {
            d = d.on("wall_curve", 0, &ends).with("SF", high);
        }
        d = d.set("L", 220).set("B", 160).set("H", 110).set("HF", 45);
        v.push(if no == 161 {
            d.set("HT", 90).note("HT is the height of the header, HF the height at the front.")
        } else {
            d.note("HF is the height at the front.")
        });
    }
    v
}

/// Holders for leaflets.
fn leaflets() -> Vec<Design> {
    let holder = |no: u32, title: &str, sides: &str, l: i32, b: i32, h: i32, hf: i32| {
        let mut d = piece(new(no, title, COUNTER), None, &Piece { base: "frame", length: "L", width: "H", level: -1, upside_down: false, sides }).0;
        d.uses[0].binds.push(("PF", "Yes".into()));
        d.set("L", l).set("B", b).set("H", h).set("HF", hf).note("HF is the height at the front.")
    };
    let plain = "B wall=B:s2 wall=HF:s3 {tab=B-1}";
    let mut v = vec![
        holder(180, "Leaflet holder for the wall", &format!("T euro=16 {plain}"), 220, 30, 300, 150),
        holder(181, "Leaflet holder with a high header", &format!("T pad=HT:a0:r25 {plain}"), 220, 35, 260, 150).set("HT", 90),
        holder(182, "Leaflet holder with a leg", plain, 158, 35, 200, 110),
        holder(183, "Leaflet holder with a window", "B wall=B:s2 wall=HF:s3 {tab=B-1} window=HF*0.25", 220, 35, 260, 170)
            .set("WW", "L*0.6")
            .set("WH", "HF*0.5"),
    ];
    // The leg is glued to the back, like the one of a standing card.
    let leg = v.remove(2);
    let d = leg.on("beyond", 0, &["tl", "tr"]).with("OFF", 60);
    let line = d.last();
    let mut d = d.on("frame", line, &["s", "e"]).with("PL", "H*0.14").with("PB", "H*0.7").with("PV", -1);
    let strip = d.last();
    d = d.on("easel", strip, &["tr", "br"]).set("EA", 70);
    d.pieces = 2;
    v.insert(2, d);
    // Several pockets: side by side with a wall between them, or one behind the other on a stair.
    for (no, title, count) in [(184, "Leaflet holder, two side by side", 2), (185, "Leaflet holder, three side by side", 3)] {
        let mut d = holder(no, title, plain, if count == 2 { 320 } else { 330 }, 35, 260, 150);
        let wall = Piece { base: "frame", length: "B-1", width: "H*0.8", level: -1, upside_down: false, sides: "L glue=15 R glue=15" };
        let mut r = Reach { part: 0, up: "0".into() };
        for _ in 1..count {
            let (next, reach) = piece(d, Some(&r), &wall);
            d = next;
            r = reach;
        }
        v.push(d);
    }
    for (no, title, count) in
        [(186, "Leaflet holder with two tiers", 2), (187, "Leaflet holder with three tiers", 3), (188, "Leaflet holder with four tiers", 4)]
    {
        let mut d = holder(no, title, plain, 220, 0, 0, 120).set("B", format!("{count}*BP")).set("H", format!("HP+{}*SH", count - 1));
        let mut r = Reach { part: 0, up: "0".into() };
        // Every wall is higher than the one in front of it, and has a floor behind it.
        for i in 1..count {
            let floor = "B glue=15:a-90 T pad=BP-1:a90 tuck=15:a-90:s3 L glue=12 R glue=12";
            let height = format!("HF+{i}*SH-HF*0.45");
            let (next, reach) = piece(d, Some(&r), &Piece { base: "frame", length: "L-1", width: &height, level: -1, upside_down: false, sides: floor });
            d = next;
            r = reach;
        }
        v.push(d.set("BP", 32).set("HP", 240).set("SH", 60).note("BP is the depth of one pocket, SH how much each one is higher than the one in front."));
    }
    v
}

/// Floor displays with other sides, and trays that stand on each other.
fn floors() -> Vec<Design> {
    let mut v = vec![
        floor(204, "Floor display with 2 shelves", 2, Sides::Straight, true),
        floor(205, "Floor display with 6 shelves", 6, Sides::Straight, true).set("HH", 1300),
    ];
    for (i, (kind, name)) in [(Sides::Sloping, "sloping sides"), (Sides::Stepped, "sides with steps"), (Sides::Curved, "curved sides")].into_iter().enumerate()
    {
        for n in [3, 4, 5] {
            let d = floor(210 + 10 * (i as u32 + 1) + n, &format!("Floor display with {n} shelves, {name}"), n as usize, kind, true);
            v.push(if kind == Sides::Curved { d } else { d.set("BT", "B*0.6").set("B", 340) });
        }
    }
    for (no, n) in [(251, 3), (252, 4)] {
        v.push(floor(no, &format!("Floor display with {n} shelves, no header"), n, Sides::Straight, false));
    }
    // A back with hooks.
    let d = new(260, "Floor display with hooks", FLOOR);
    let base = "T wall=HB {tab=60} B wall=HB {tab=60} L wall=HB R wall=HB";
    let (d, r) = piece(d, None, &Piece { base: "panel", length: "L+6*d()+2", width: "B+6*d()+2", level: 0, upside_down: true, sides: base });
    let back = "T hooks=80 pad=HT:a0:r30 R wall=B:s2 wall=40:s3 L wall=B:s2 wall=40:s3";
    let (mut d, r) = piece(d, Some(&r), &Piece { base: "frame", length: "L+4*d()", width: "HH", level: 1, upside_down: false, sides: back });
    d.uses[r.part].binds.push(("PF", "Yes".into()));
    v.push(
        d.set("L", 420)
            .set("B", 180)
            .set("HH", 1150)
            .set("HB", 220)
            .set("HT", 180)
            .set("HKC", 3)
            .set("HKR", 5)
            .set("HKP", 210)
            .note("HH is the height of the body, HB of the base, HT of the header. The hooks go into the small holes."),
    );
    // Trays with high corners carry each other.
    for (no, n) in [(270, 3), (271, 4), (272, 5)] {
        let mut d = new(no, &format!("Stacked trays, {n} trays and a header"), FLOOR);
        let tray = "T wall=HL {wall=PO:s1:o1|wall=PO*1.414:a135:s1|glue=PO*0.8:a135:s1:q4:o1} B wall=HF {tab=PO} L wall=HL R wall=HL";
        let mut r: Option<Reach> = None;
        let foot = Piece {
            base: "panel",
            length: "L+2*d()",
            width: "B+2*d()",
            level: 0,
            upside_down: true,
            sides: "T wall=HB {tab=60} B wall=HB {tab=60} L wall=HB R wall=HB",
        };
        let (next, reach) = piece(d, r.as_ref(), &foot);
        d = next;
        r = Some(reach);
        for i in 1..=n {
            let (next, reach) = piece(d, r.as_ref(), &Piece { base: "panel", length: "L+2*d()", width: "B+2*d()", level: i, upside_down: false, sides: tray });
            d = next;
            r = Some(reach);
        }
        let (d, _) = piece(d, r.as_ref(), &Piece { base: "frame", length: "L", width: "HT", level: n + 1, upside_down: false, sides: "B tuck=60:a0:i40" });
        v.push(
            d.set("L", 560)
                .set("B", 360)
                .set("HL", 190)
                .set("HF", 70)
                .set("HB", 130)
                .set("HT", 280)
                .set("PO", 45)
                .note("HL is the height of a tray, HF of its front, PO the width of its corner posts."),
        );
    }
    v
}

pub fn all() -> Vec<Design> {
    [trays(), glued(), inserts(), lid_headers(), leaflets(), floors()].concat()
}
