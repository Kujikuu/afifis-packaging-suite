//! Corrugated boxes that FEFCO has no number for: mailers, boxes that turn into shelf trays,
//! moving and storage boxes, bottle shippers, produce trays and pallet boxes.

use super::blank::{piece, tray, Piece, Reach};
use super::{Board, Design};

const TOP: &[&str] = &["t0", "t1", "t2", "t3", "t4"];
const BOTTOM: &[&str] = &["b0", "b1", "b2", "b3", "b4"];

fn new(no: u32, title: &str, folder: &str) -> Design {
    Design::new(&format!("CR {no}"), title, &format!("Corrugated/{folder}"), Board::Corrugated)
}

pub(super) fn sized(d: Design, [l, b, h]: [i32; 3]) -> Design {
    d.set("L", l).set("B", b).set("H", h)
}

pub(super) fn body(no: u32, title: &str, folder: &str) -> Design {
    new(no, title, folder).base("base4c").on("glue_flap", 0, &["b0", "t0"]).set("GL", 30)
}

/// Closes an end of a body in one of the usual ways: slotted flaps, snap-lock, crash-lock.
pub(super) fn end(d: Design, component: &'static str, bottom: bool, panel: u8) -> Design {
    let d = d.on(component, 0, if bottom { BOTTOM } else { TOP });
    let d = if bottom { d.mirrored() } else { d };
    match component {
        "rsc_flaps" => d.with("FO", "(B+AS)/2").with("FI", "(B+AS)/2"),
        "cell_flaps" | "twin_handle" => d,
        _ => d.with("LP", panel),
    }
}

/// Mailers from one flat piece: number, title, sides, size. The end walls are double.
const MAILERS: &[(u32, &str, &str, [i32; 3])] = &[
    (
        101,
        "Mailer with a tear strip in the lid",
        "T wall=H {tab=70} lid=B+d() strip=B*0.3 {ear=H*0.35:r6:o2} front=H B wall=H {tab=70} L roll=H R roll=H",
        [260, 190, 70],
    ),
    (
        102,
        "Mailer with a glued front and a tear strip",
        "T wall=H {tab=60} lid=B+2*d() {ear=H*0.6:r8:o2} cover=H*0.7:o-1 strip=H*0.2 B wall=H {tab=60} L roll=H R roll=H",
        [280, 200, 80],
    ),
    (
        103,
        "Mailer with a glued front, tear strip and return strip",
        "T wall=H {tab=60} lid=B+2*d() strip=B*0.12 {ear=H*0.6:r8:o2} cover=H*0.8:o-1 strip=H*0.25 B wall=H {tab=60} L roll=H R roll=H",
        [280, 200, 90],
    ),
    (
        104,
        "Mailer with a window",
        "T wall=H {tab=70} lid=B+d() {ear=H*0.35:r6:o2} window=B*0.22 front=H B wall=H {tab=70} L roll=H R roll=H",
        [260, 190, 70],
    ),
    (
        105,
        "Mailer with hand holes in the end walls",
        "T wall=H {tab=70} lid=B+d() {ear=H*0.35:r6:o2} front=H B wall=H {tab=70} L roll=H hand=32 ~hand=32 R roll=H hand=32 ~hand=32",
        [340, 250, 120],
    ),
    (
        106,
        "Suitcase box with a handle",
        "T wall=H {tab=60} lid=B+d() {ear=H*0.5:r8:o2} tuck=H*0.8:r8 B wall=H {tab=60} pad=HA:a0:r14 hand=HA*0.45 L roll=H R roll=H",
        [360, 260, 80],
    ),
    (
        107,
        "Mailer with glued corners and dust flaps",
        "T wall=H {tab=45} lid=B+d() {ear=H*0.8:r10:o2} tuck=H*0.8:r8 B wall=H {tab=45} L wall=H dust=50 R wall=H dust=50",
        [260, 190, 80],
    ),
    (
        108,
        "Mailer that folds flat, glued corners",
        "T wall=H {tab=45} lid=B+d() {ear=H*0.8:r10:o2} front=H*0.9 B wall=H {tab=45} L wall=H {diag=1} R wall=H {diag=1}",
        [260, 190, 70],
    ),
    (
        109,
        "Mailer with cushions on four sides",
        "T hollow2=H {tab=20} B hollow2=H {tab=20} L hollow=H R hollow=H",
        [240, 180, 50],
    ),
    (
        110,
        "Wrap for books, four heights",
        "T pad=H*0.33 pad=H*0.33:a0 pad=H*0.34:a0 lid=B/2+30 B pad=H*0.33 pad=H*0.33:a0 pad=H*0.34:a0 lid=B/2+30:s10:o-1 L wall=H:s3 dust=60:s4 R wall=H:s3 dust=60:s4",
        [310, 220, 60],
    ),
    (
        111,
        "Record mailer with a glued flap",
        "T wall=H lid=B:s9 wall=H:s10 glue=45:s11:o-1 L wall=H:s3 dust=70:s4 R wall=H:s3 dust=70:s4",
        [325, 325, 20],
    ),
    (
        112,
        "Wrap with cushioned ends",
        "T wall=H lid=B:s9 wall=H:s10 glue=45:s11:o-1 L hollow=H-2*d() R hollow=H-2*d()",
        [310, 220, 40],
    ),
    (
        113,
        "Mailer that opens on the short side",
        "T wall=H {tab=min(60,H*0.85)} B wall=H {tab=min(60,H*0.85)} L roll=H R wall=H lid=L+d() {ear=H*0.35:r6:o2} front=H",
        [260, 190, 70],
    ),
    (
        114,
        "Mailer with a second bottom",
        "T wall=H {tab=60} lid=B+d() {ear=H*0.8:r10:o2} tuck=H+d():o1:s10:i1 cover=B-4*d():s11 B wall=H {tab=60} L roll=H R roll=H",
        [260, 190, 70],
    ),
];

fn mailers() -> Vec<Design> {
    let mut v = Vec::new();
    for (no, title, sides, size) in MAILERS {
        // Double walls take their thickness from the inside.
        let wide = if sides.contains("L roll") { "L+4*d()" } else { "L+2*d()" };
        let mut d = sized(tray(new(*no, title, "Mailers"), wide, "B+2*d()", sides), *size);
        if sides.contains("window") {
            d = d.set("WW", "L*0.65").set("WH", "B*0.55");
        }
        if sides.contains("HA") {
            d = d.set("HA", 55).note("HA is the height of the handle.");
        }
        if sides.contains("hollow") {
            d = d.set("BW", 25).set("BF", 18);
        }
        v.push(d);
    }
    v
}

/// Shipping boxes that open into a tray for the shelf.
fn shelf_ready() -> Vec<Design> {
    const PLACE: &str = "Shelf-ready boxes";
    let mut v = Vec::new();
    let bottoms = [("slotted bottom", "rsc_flaps"), ("snap-lock bottom", "snap_lock"), ("crash-lock bottom", "crash_lock")];
    let tears = [
        (200, "Tear-off front", "tear_front"),
        (210, "Tear-off hood", "tear_ring"),
        (220, "Tear-out shelf opening", "tear_u"),
        (230, "Tear strip around the box", "zip_strip"),
    ];
    for (no, name, tear) in tears {
        for (i, (bottom, component)) in bottoms.iter().enumerate() {
            let mut d = new(no + i as u32, &format!("{name}, {bottom}"), PLACE).base("base4c").set("A", "L");
            // The tear lines come before the glue flap, so that every part hangs on its own panel.
            d = if tear == "tear_u" { d.on(tear, 0, &["t1", "t2", "t3", "t4"]) } else { d.on(tear, 0, TOP) };
            d = d.on("glue_flap", 0, &["b0", "t0"]).set("GL", 30);
            d = end(end(d, component, true, 1), "rsc_flaps", false, 1);
            let front = match tear {
                "tear_front" => ["t1", "t2"],
                "tear_u" => ["t2", "t3"],
                _ => ["t0", "t1"],
            };
            v.push(sized(d.on("front_here", 0, &front), [300, 220, 220]));
        }
    }
    // One-piece trays with an open front, glued or locked.
    for (i, (name, back, front, side, wide)) in [
        ("glued corners", "wall=H {tab=60}", "wall=HF {tab=60}", "", "L+2*d()"),
        ("glued corners, folds flat", "wall=H {tab=60}", "wall=HF {tab=60}", "flat", "L+2*d()"),
        ("double front", "wall=H {tab=60}", "roll2=HF {tab=60}", "", "L+2*d()"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut d = tray(new(240 + i as u32, &format!("Shelf tray with sloping sides, {name}"), PLACE), wide, "B+2*d()", &format!("T {back} B {front}"));
        for (ends, high_left) in [(["tr", "br"], true), (["bl", "tl"], false)] {
            d = d.on("wall_curve", 0, &ends).with("SF", if high_left { "Yes" } else { "No" });
            if side == "flat" {
                // The creases sit in the low part at the front and in the high one at the back.
                let wall = d.last();
                for e in [["l0", "l1"], ["r1", "r0"]] {
                    d = d.on("fold_flat", wall, &e).with("BR", if e[0] == "r1" { "Yes" } else { "No" });
                }
            }
        }
        v.push(sized(d, [300, 390, 170]).set("HF", 70).note("HF is the height at the front."));
    }
    // A tray and a hood that goes over it.
    for (no, title, sides) in [
        (250, "Shelf tray with a hood, low front", "T wall=H {tab=60} B wall=HF {tab=60} L wall=HF R wall=HF"),
        (251, "Shelf tray with a hood, even walls", "T wall=HF {tab=60} B wall=HF {tab=60} L wall=HF R wall=HF"),
    ] {
        let (d, r) = piece(new(no, title, PLACE), None, &Piece { base: "panel", length: "L+2*d()", width: "B+2*d()", level: 0, upside_down: false, sides });
        let hood = "T wall=H+d() {tab=60} B wall=H+d() {tab=60} L wall=H+d() R wall=H+d()";
        let (d, _) = piece(d, Some(&r), &Piece { base: "panel", length: "L+5*d()+2", width: "B+5*d()+2", level: 1, upside_down: true, sides: hood });
        v.push(sized(d, [300, 390, 180]).set("HF", 60).note("HF is the height at the front."));
    }
    v
}

/// Boxes for moving house and for storage.
fn storage() -> Vec<Design> {
    const PLACE: &str = "Moving and storage";
    let mut v = Vec::new();
    let hand = |d: Design| d.on("hand_hole", 0, &["t1", "t2"]).on("hand_hole", 0, &["t3", "t4"]).set("HE", 65).set("HW", 90).set("HH", 30);
    for (i, (name, bottom, top)) in [
        ("slotted top and bottom", "rsc_flaps", "rsc_flaps"),
        ("crash-lock bottom", "crash_lock", "rsc_flaps"),
        ("snap-lock bottom", "snap_lock", "rsc_flaps"),
        ("claw lock top", "rsc_flaps", "claw_lock"),
        ("tongue lock top", "crash_lock", "tongue_tuck"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut d = end(end(body(300 + i as u32, &format!("Moving box with hand holes, {name}"), PLACE).set("A", "L"), bottom, true, 1), top, false, 1);
        if top == "tongue_tuck" {
            d = d.with("LD", "B+2*d()").with("FH2", 60).with("LT", 28).with("LW", "L*0.3");
        }
        v.push(sized(hand(d), [500, 330, 330]));
    }
    let d = end(end(body(310, "Wardrobe box with a door", PLACE), "rsc_flaps", true, 1), "rsc_flaps", false, 1);
    v.push(
        sized(
            d.on("open_door", 0, &["t0", "t1"]).on("hand_hole", 0, &["t1", "t2"]).on("hand_hole", 0, &["t3", "t4"]).on("front_here", 0, &["t0", "t1"]),
            [600, 500, 1100],
        )
        .set("HE", 90),
    );
    let d = end(end(body(311, "Box with a door for unpacking", PLACE), "rsc_flaps", true, 1), "rsc_flaps", false, 1);
    v.push(sized(d.on("open_door", 0, &["t0", "t1"]).with("DOT", 25).with("DOH", "H*0.6").on("front_here", 0, &["t0", "t1"]), [400, 300, 300]));
    // Storage boxes with a separate lid.
    for (no, title, ends, flat) in [
        (320, "Storage box with a lid, double end walls", "roll=H hand=60 ~hand=60", ""),
        (321, "Storage box with a lid, glued corners", "wall=H hand=60", ""),
        (322, "Storage box with a lid, folds flat", "wall=H {diag=1} hand=60", "flat"),
    ] {
        let tab = if flat.is_empty() { "tab=80" } else { "tab=90" };
        let room = if ends.contains("roll") { 4 } else { 2 };
        let base = format!("T wall=H {{{tab}}} B wall=H {{{tab}}} L {ends} R {ends}");
        let (d, r) = piece(
            new(no, title, PLACE),
            None,
            &Piece { base: "panel", length: &format!("L+{room}*d()"), width: "B+2*d()", level: 0, upside_down: false, sides: &base },
        );
        let lid = if room == 4 {
            "T wall=LH0 {tab=60} B wall=LH0 {tab=60} L roll=LH0 R roll=LH0"
        } else {
            "T wall=LH0 {tab=60} B wall=LH0 {tab=60} L wall=LH0 R wall=LH0"
        };
        let (d, _) = piece(
            d,
            Some(&r),
            &Piece {
                base: "panel",
                length: &format!("L+{}*d()+2", if room == 4 { 9 } else { 5 }),
                width: "B+5*d()+2",
                level: 1,
                upside_down: true,
                sides: lid,
            },
        );
        v.push(sized(d, [380, 300, if flat.is_empty() { 250 } else { 145 }]).set("LH0", 55).set("HW", 90).note("LH0 is the height of the lid."));
    }
    // Archive boxes for folders: the lid hangs on the back and tucks in at the front.
    // Archive boxes for folders: the lid hangs on the back and tucks in at the front.
    for (no, title, wide, tab, ends) in
        [(330, "Archive box with a tuck lid", 2, "B*0.48", "wall=H"), (331, "Archive box, double end walls", 4, "B*0.45", "roll=H")]
    {
        let sides = format!("T wall=H {{tab={tab}}} lid=B+d() {{ear=60:o2}} tuck=60:r12 B wall=H {{tab={tab}}} L {ends} R {ends}");
        // The hole for a finger is in the back of the file, near its top.
        let d = tray(new(no, title, PLACE), &format!("L+{wide}*d()"), "B+2*d()", &sides).on("round_hole", 0, &["br", "bl"]).with("RY", "H*0.6").with("RDM", 32);
        v.push(sized(d, [325, 100, 260]));
    }
    // Files for magazines are open at the top and low at the front.
    let mut d = new(340, "Magazine file, glued bottom", PLACE).base("slope_body").on("glue_flap", 0, &["b0", "t0"]).set("GL", 25);
    for (ends, depth, step) in [(["b0", "b1"], "A*0.9", 3), (["b2", "b3"], "A*0.9", 3), (["b1", "b2"], "A-2*d()", 4), (["b3", "b4"], "A-d()", 5)] {
        d = d.on("leaf", 0, &ends).mirrored().with("LH", depth).with("LS", step).with("LO", 5 - step).with("LI", 1).with("LN", 7);
    }
    let sizes = |d: Design, a: &'static str, b: &'static str| d.set(a, 80).set(b, 240).set("H", 310).set("HF", 120).note("HF is the height at the front.");
    v.push(sizes(d.on("round_hole", 0, &["t2", "t3"]).with("RY", -60).with("RDM", 25), "A", "B"));
    let mut d = tray(new(341, "Magazine file, glued corners", PLACE), "L+2*d()", "B+2*d()", "T wall=H {tab=40} B wall=HF {tab=40}");
    d = d.on("wall_curve", 0, &["tr", "br"]).with("SF", "Yes").on("wall_curve", 0, &["bl", "tl"]);
    v.push(sizes(d, "L", "B"));
    let sleeve = "T wall=H+3*d()+2 lid=B+6*d()+2 wall=H+4*d()+2:s10 glue=40:s11:o-1";
    let front = "T wall=H {tab=60} B wall=H {tab=60} L wall=H R wall=H hand=H*0.45";
    let (d, r) = piece(
        new(350, "Storage drawer in a sleeve", PLACE),
        None,
        &Piece { base: "panel", length: "L+2*d()", width: "B+2*d()", level: 0, upside_down: false, sides: front },
    );
    let (d, _) = piece(d, Some(&r), &Piece { base: "panel", length: "L+3*d()", width: "B+6*d()+2", level: 1, upside_down: false, sides: sleeve });
    v.push(sized(d, [350, 260, 110]));
    v
}

/// Shipping boxes for bottles: a box and what holds the bottles in it.
fn bottles() -> Vec<Design> {
    const PLACE: &str = "Bottle shippers";
    let mut v = Vec::new();
    // Platforms with holes at the bottom and at the neck.
    for (no, title, rows) in [(400, "Bottle shipper, one row, two platforms", 1), (401, "Bottle shipper, two rows, two platforms", 2)] {
        let mut d = new(no, title, PLACE);
        let mut before: Option<Reach> = None;
        for (level, hole, height) in [(1, "DM*0.94", "HB"), (2, "DM*0.42", "HN")] {
            let sides = format!("T pad={height} B pad={height} L pad={height} R pad={height}");
            let (next, r) = piece(d, before.as_ref(), &Piece { base: "panel", length: "L-2", width: "B-2", level, upside_down: true, sides: &sides });
            d = next.on("deck_holes", r.part, &["tl", "tr"]).with("DHR", hole).with("NR", rows).with("DPY", format!("(B-2)/{rows}"));
            before = Some(r);
        }
        let r = before.expect("two platforms");
        let d = d.on("beyond", r.part, &["tl", "tr"]).with("OFF", format!("{}+B/2+50", r.up));
        let line = d.last();
        let d = d.on("base4c", line, &["s", "e"]).with("PV", 0);
        let part = d.last();
        let mut d = d.on("glue_flap", part, &["b0", "t0"]).set("GL", 30).on("rsc_flaps", part, BOTTOM).mirrored().on("rsc_flaps", part, TOP);
        d.pieces += 1;
        d = d.set("DM", 82).set("NC", 3).set("L", "NC*(DM+12)").set("B", format!("{rows}*(DM+12)")).set("H", 340).set("HB", 60).set("HN", 85);
        v.push(d.note("DM is the diameter of a bottle, HB the height of the lower platform, HN of the one at the necks."));
    }
    // Slotted strips make a cell for each bottle.
    for (no, title, bottom, across, along) in [
        (410, "Bottle box with a divider, six cells", "rsc_flaps", 1, 2),
        (411, "Bottle box with a divider, twelve cells", "rsc_flaps", 2, 3),
        (412, "Bottle box with a divider, crash-lock bottom", "crash_lock", 1, 2),
    ] {
        let mut d = body(no, title, PLACE).set("A", "L");
        d.uses[0].binds.push(("PV", "0".into()));
        d = end(end(d, bottom, true, 1), "rsc_flaps", false, 1);
        let mut part = 0;
        for (length, slots, up, i) in [("L-1", along, "No", 0), ("B-1", across, "Yes", 1)] {
            d = d.on("beyond", part, if i == 0 { &["t0", "t1"] } else { &["l0", "r0"] }).with("OFF", if i == 0 { "B*0.5+40" } else { "DH2+30" });
            let line = d.last();
            d = d.on("divider", line, &["s", "e"]).with("DL", length).with("DN", slots).with("DU", up);
            part = d.last();
            d.pieces += 1;
        }
        v.push(d.set("L", (along + 1) * 88).set("B", (across + 1) * 88).set("H", 310).set("DH2", "H*0.6").note("DH2 is the height of the strips."));
    }
    v
}

/// Trays for fruit and vegetables, and big boxes for pallets.
fn trays_and_pallets() -> Vec<Design> {
    const PLACE: &str = "Produce trays";
    // The ends of the long walls fold into a post with three sides.
    let post = "{wall=PO:s1:o1|wall=PO*1.414:a135:s1|glue=PO*0.8:a135:s1:q4:o1}";
    let mut v = vec![
        sized(
            tray(
                new(500, "Tray with triangular corner posts", PLACE),
                "L+2*d()",
                "B+2*d()",
                &format!("T wall=H {post} B wall=H {post} L wall=H*0.6 R wall=H*0.6"),
            ),
            [560, 360, 130],
        )
        .set("PO", 55),
        sized(
            tray(
                new(501, "Tray with triangular corner posts and end rims", PLACE),
                "L+2*d()",
                "B+2*d()",
                &format!("T wall=H {post} B wall=H {post} L wall=H dust=45:q30:r0:o-1 R wall=H dust=45:q30:r0:o-1"),
            ),
            [560, 360, 130],
        )
        .set("PO", 55),
        sized(
            tray(
                new(502, "Tray with stacking tabs and double ends", PLACE),
                "L+4*d()",
                "B+2*d()",
                "T wall=H*0.7 {tab=70} B wall=H*0.7 {tab=70} L roll=H lug=12 ^notch=12 R roll=H lug=12 ^notch=12",
            ),
            [560, 360, 130],
        ),
        sized(
            tray(
                new(503, "Crate with air holes", PLACE),
                "L+4*d()",
                "B+2*d()",
                "T wall=H holes=70 {tab=70} B wall=H holes=70 {tab=70} L roll=H hand=35 ~hand=35 R roll=H hand=35 ~hand=35",
            ),
            [380, 280, 120],
        ),
        sized(
            tray(
                new(504, "Fruit punnet with a handle", PLACE),
                "L+2*d()",
                "B+2*d()",
                "T wall=H {tab=40} B wall=H {tab=40} L wall=H pad=120:a0:q12:r16 hand=30 R wall=H pad=120:a0:q12:r16 hand=30",
            ),
            [220, 150, 90],
        ),
        sized(
            tray(
                new(505, "Tray with a rim on two sides", PLACE),
                "L+2*d()",
                "B+2*d()",
                "T wall=H {tab=70} lid=40:q12 B wall=H {tab=70} lid=40:q12 L wall=H R wall=H",
            ),
            [380, 280, 90],
        ),
    ];
    let pallet = "Pallet boxes";
    // A deck on runners that are folded out of it.
    let runner = "pad=HR:a90 pad=BR:a-90 pad=HR:a-90 pad=BR-d():a-90 pad=HR-2*d():a-90";
    let deck = tray(new(600, "Pallet with folded runners", pallet), "L-2*BR", "B", &format!("R {runner} L {runner}"));
    v.push(deck.set("L", 1200).set("B", 800).set("HR", 100).set("BR", 120).note("HR is the height of the runners, BR their width."));
    let mut d = end(body(601, "Pallet box with a door, open top", pallet), "rsc_flaps", true, 1);
    d = d.on("open_door", 0, &["t0", "t1"]).with("DOT", 0).with("DOH", "H*0.5").with("DOI", 90).with("DOA", 130).on("front_here", 0, &["t0", "t1"]);
    v.push(sized(d, [1160, 760, 900]));
    let mut d = new(602, "Eight-sided bulk box", pallet).base("octo_strip").on("glue_flap", 0, &["s0", "s1"]).with("FA", 45);
    d.uses[0].binds.push(("PV", "-1".into()));
    v.push(sized(d, [1140, 760, 1000]).set("CC", 180).set("GL", 60).note("CC is the size of the cut corners. It stands on a pallet or in a tray."));
    let (d, r) = piece(
        new(603, "Pallet box: tray, sleeve and cap", pallet),
        None,
        &Piece {
            base: "panel",
            length: "L+4*d()+2",
            width: "B+4*d()+2",
            level: 0,
            upside_down: false,
            sides: "T wall=LH0 {tab=80} B wall=LH0 {tab=80} L wall=LH0 R wall=LH0",
        },
    );
    let (d, r) = piece(
        d,
        Some(&r),
        &Piece {
            base: "panel",
            length: "L+4*d()+2",
            width: "B+4*d()+2",
            level: 2,
            upside_down: true,
            sides: "T wall=LH0 {tab=80} B wall=LH0 {tab=80} L wall=LH0 R wall=LH0",
        },
    );
    let d = d.on("beyond", r.part, &["tl", "tr"]).with("OFF", format!("{}+60", r.up));
    let line = d.last();
    let mut d = d.on("base4c", line, &["s", "e"]).with("PV", 1);
    let part = d.last();
    d.pieces += 1;
    d = d
        .on("glue_flap", part, &["b0", "t0"])
        .set("GL", 50)
        .on("open_door", part, &["t0", "t1"])
        .with("DOT", 0)
        .with("DOH", "H*0.5")
        .with("DOI", 120)
        .with("DOA", 0);
    v.push(sized(d, [1160, 760, 900]).set("LH0", 120).note("LH0 is the height of the caps."));
    v
}

pub fn all() -> Vec<Design> {
    [mailers(), shelf_ready(), storage(), bottles(), trays_and_pallets()].concat()
}
