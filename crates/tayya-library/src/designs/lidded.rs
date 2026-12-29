//! Carton trays with lids of every kind: hinged, separate, or a sleeve that they slide into.
//! The numbers are our own. A tray is a row in one table and a lid a row in another one.

use super::blank::{piece, tray, tray_for, Piece, Reach};
use super::trays::{walls, Corner, Wall};
use super::{Board, Design};

fn new(no: u32, title: &str, folder: &str) -> Design {
    Design::new(&format!("TR {no}"), title, &format!("Folding carton/Boxes with lids/{folder}"), Board::Carton)
}

fn sized(d: Design, l: i32, b: i32, h: i32) -> Design {
    d.set("L", l).set("B", b).set("H", h)
}

/// One-piece trays: name, back wall, the other walls.
const BODIES: &[(&str, &str, &str)] = &[
    ("glued corners", "wall=H {tab=14}", "B wall=H {tab=14} L wall=H@ R wall=H@"),
    ("glued corners, folds flat", "wall=H {tab=min(H*0.8,B*0.45)}", "B wall=H {tab=min(H*0.8,B*0.45)} L wall=H {diag=1}@ R wall=H {diag=1}@"),
    ("webbed corners", "wall=H {web=1}", "B wall=H {web=1} L wall=H@ R wall=H@"),
    ("double side walls", "wall=H {tab=40}", "B wall=H {tab=40} L roll=H R roll=H"),
];

/// Lids that hang on the back wall: name, panels, what stands on the front and the side walls.
const HINGED: &[(&str, &str, &str, &str)] = &[
    ("tuck lid with a window", "lid=B-d() window=B*0.2 tuck=16:r9", "", ""),
    ("lid with three flaps and a window", "lid=B-d() {ear=H*0.7:r9:o2} window=B*0.2 tuck=H*0.7:r9", "", ""),
    ("lid with a perforated opening", "lid=B-d() {ear=H*0.7:r9:o2} ^slot=B/2 tuck=H*0.7:r9", "", ""),
    ("two lids with a handle", "lid=B/2 pad=HA:a-90:r12 hand=HA*0.5", " lid=B/2 pad=HA:a-90:r12 hand=HA*0.5", " dust=L*0.22"),
    ("lid with a hang tab", "wall=34:a0:r8 euro=12", " lid=B-d() tuck=14:r8", " dust=25"),
];

fn hinged() -> Vec<Design> {
    let mut v = Vec::new();
    for (i, (body, back, rest)) in BODIES.iter().enumerate() {
        for (j, (lid, panels, front, side)) in HINGED.iter().enumerate() {
            let rest = rest.replace('@', side).replacen("} L", &format!("}}{front} L"), 1);
            let title = format!("Box with {}, {lid}", body);
            let wide = if rest.contains("roll") { "L+5*d()+1" } else { "L" };
            let d = tray(new(100 + 10 * i as u32 + j as u32, &title, "Hinged lids"), wide, "B", &format!("T {back} {panels} {rest}"));
            let mut d = match j {
                3 => sized(d, 220, 160, 75).set("HA", 45).note("HA is the height of the handle."),
                4 => sized(d, 120, 80, 30),
                _ => sized(d, 200, 150, 70),
            };
            if j < 2 {
                d = d.set("WW", "L*0.7").set("WH", "B*0.6");
            }
            v.push(d);
        }
    }
    for (no, title, lid) in [
        (150, "Mailer carton, ears go into the side walls", "lid=B+d() {ear=H*0.35:r6:o2} front=H"),
        (151, "Mailer carton with a window", "lid=B+d() {ear=H*0.35:r6:o2} window=B*0.2 front=H"),
        (152, "Mailer carton with a tear strip", "lid=B+d() {ear=H*0.35:r6:o2} strip=B*0.2 front=H"),
    ] {
        let d = tray(new(no, title, "Hinged lids"), "L+5*d()+1", "B", &format!("T wall=H {{tab=50}} {lid} B wall=H {{tab=50}} L roll=H R roll=H"));
        v.push(sized(d, 200, 140, 45).set("WW", "L*0.7").set("WH", "B*0.6"));
    }
    v
}

/// More lids for the same bodies: name, panels, what stands on the front and the side walls.
const MORE_LIDS: &[(&str, &str, &str, &str)] = &[
    ("lid with a round window", "lid=B-d() {ear=H*0.7:r9:o2} round=min(L,B)*0.62:yB/2 tuck=H*0.7:r9", "", ""),
    ("lid with a heart window", "lid=B-d() {ear=H*0.7:r9:o2} heart=B*0.2:wmin(L,B)*0.62 tuck=H*0.7:r9", "", ""),
    ("lid glued over the front", "lid=B+d() {ear=H*0.7:r9:o2} cover=H*0.8:a90:o-1", "", ""),
    ("pointed flap over the front", "lid=B+d() {ear=H*0.7:r9:o2} point=min(H*0.85,L*0.3)", "", ""),
    ("two lids that meet", "lid=B/2-0.5:r5", " lid=B/2-0.5:r5", " dust=L*0.22"),
];

/// Hollow walls at the sides make a small box look solid.
const HOLLOW_SIDES: (&str, &str, &str) = ("hollow side walls", "wall=H {tab=min(40,B*0.4)}", "B wall=H {tab=min(40,B*0.4)} L hollow=H R hollow=H");

fn more_hinged() -> Vec<Design> {
    let mut v = Vec::new();
    let build = |no: u32, (body, back, rest): (&str, &str, &str), (lid, panels, front, side): (&str, &str, &str, &str)| {
        let rest = rest.replace('@', side).replacen("} L", &format!("}}{front} L"), 1);
        let d = tray_for(new(no, &format!("Box with {body}, {lid}"), "Hinged lids"), &format!("T {back} {panels} {rest}"));
        let d = if panels.contains("window=") { d.set("WW", "L*0.7").set("WH", "B*0.6") } else { d };
        let d = if panels.contains("HA") { d.set("HA", 45).note("HA is the height of the handle.") } else { d };
        sized(d, 200, 150, 70)
    };
    for (i, body) in BODIES.iter().enumerate() {
        for (j, lid) in MORE_LIDS.iter().enumerate() {
            // Double side walls leave no room for flaps that hang on them.
            if !(body.2.contains("roll") && lid.3.contains("dust")) {
                v.push(build(600 + 10 * i as u32 + j as u32, *body, *lid));
            }
        }
    }
    let lids = [HINGED[0], HINGED[1], HINGED[2], ("lid with three flaps", "lid=B-d() {ear=H*0.7:r9:o2} tuck=H*0.7:r9", "", "")];
    for (j, lid) in lids.iter().chain(&MORE_LIDS[..4]).enumerate() {
        v.push(build(640 + j as u32, HOLLOW_SIDES, *lid).set("BW", 14));
    }
    v
}

/// How the four walls of a separate tray are made.
struct Kind {
    name: &'static str,
    wall: Wall,
    corner: Corner,
    flat: bool,
}

const KINDS: &[Kind] = &[
    Kind { name: "glued corners", wall: Wall::Single, corner: Corner::Tab, flat: false },
    Kind { name: "glued corners, folds flat", wall: Wall::Single, corner: Corner::Tab, flat: true },
    Kind { name: "webbed corners", wall: Wall::Single, corner: Corner::Web, flat: false },
    Kind { name: "hook lock", wall: Wall::Single, corner: Corner::Hook, flat: false },
    Kind { name: "double walls, no glue", wall: Wall::Double(0), corner: Corner::Tab, flat: false },
    Kind { name: "hollow walls", wall: Wall::Hollow, corner: Corner::Tab, flat: false },
];

impl Kind {
    /// What a tray of this kind needs between its creases, more than what goes inside.
    fn room(&self) -> String {
        self.wall.inside().repeat(2)
    }
}

/// Adds a tray of that kind. `grow` is what it is bigger than the goods, `height` its walls.
fn add_tray(d: Design, before: Option<&Reach>, k: &Kind, grow: &str, height: &str, level: i32) -> (Design, Reach) {
    let (length, width) = (format!("L{}{grow}", k.room()), format!("B{}{grow}", k.room()));
    // The walls go up around the panel, so the next part has to stay clear of them.
    let up = if k.wall != Wall::Single { format!("2.4*({height})+20") } else { format!("({height})+4") };
    let mut d = d;
    if let Some(b) = before {
        d = d.on("beyond", b.part, &["tl", "tr"]).with("OFF", format!("{}+{up}+15", b.up));
        let line = d.last();
        d = d.on("panel", line, &["s", "e"]);
        d.pieces += 1;
    } else {
        d = d.base("panel");
    }
    d = d.with("PL", length).with("PB", width).with("PV", level).with("PT", if level > 0 { "Yes" } else { "No" });
    let part = d.last();
    let points = ["tl", "tr", "br", "bl"].map(String::from);
    let first = d.uses.len();
    d = walls(d, part, &points, &[k.wall; 4], k.corner, k.flat).0;
    for u in d.uses.iter_mut().skip(first).filter(|u| matches!(u.component, "wall" | "roll_wall" | "buffer_wall")) {
        u.binds.push(("H", height.into()));
    }
    (d, Reach { part, up })
}

fn separate() -> Vec<Design> {
    let mut v = Vec::new();
    for (i, k) in KINDS.iter().enumerate() {
        for (j, (lid, height)) in [("low lid", "LH0"), ("full depth lid", "H"), ("lid with a window", "LH0")].into_iter().enumerate() {
            let d = new(200 + 10 * i as u32 + j as u32, &format!("Lid and base, {}, {lid}", k.name), "Separate lids");
            let (d, r) = add_tray(d, None, k, "", "H", 0);
            // The lid goes around the base. Around hollow walls, a lid with double walls is enough.
            let grow = format!("{}+3*d()+0.6", k.room());
            let lid = if k.wall == Wall::Hollow { &KINDS[4] } else { k };
            let (mut d, r) = add_tray(d, Some(&r), lid, &grow, height, 1);
            if j == 2 {
                d = d.on("window", r.part, &["tl", "tr"]).with("WW", "W*0.7").with("WH", "B*0.6").with("WY", "B*0.2");
            }
            let mut d = sized(d, 160, 110, 50).set("CT", 13);
            if j != 1 {
                d = d.set("LH0", 22).note("LH0 is the height of the lid.");
            }
            v.push(d);
        }
    }
    v
}

/// The same trays with other lids, and with something inside.
fn more_separate() -> Vec<Design> {
    let mut v = Vec::new();
    for (i, k) in KINDS.iter().enumerate() {
        for (j, name) in ["lid with a round window", "lid with a heart window", "lid with thumb cuts", "neck inside", "platform with holes", "divider inside"]
            .into_iter()
            .enumerate()
        {
            // Only a plain wall has an edge that a thumb cut can go into.
            if j == 2 && k.wall != Wall::Single {
                continue;
            }
            let mut d = new(203 + 10 * i as u32 + j as u32, &format!("Lid and base, {}, {name}", k.name), "Separate lids");
            let room = k.room();
            let base_height = if j == 3 { "H*0.55" } else { "H" };
            let mut r;
            (d, r) = add_tray(d, None, k, "", base_height, 0);
            match j {
                3 => {
                    // The neck stands in the base, and the lid ends on the rim of the base.
                    let ring = "R pad=B-2*d() pad=L-2*d()-1.2 L pad=B-2*d() glue=min(15,B*0.4)";
                    (d, r) = piece(d, Some(&r), &Piece { base: "frame", length: "L-2*d()-0.4", width: "H*0.85", level: 0, upside_down: false, sides: ring });
                }
                4 => {
                    let legs = "T pad=HI:a90 B pad=HI:a90 L pad=HI:a90 R pad=HI:a90";
                    (d, r) = piece(d, Some(&r), &Piece { base: "panel", length: "L-2", width: "B-2", level: 1, upside_down: true, sides: legs });
                    d = d.on("deck_holes", r.part, &["tl", "tr"]).with("NC", 4).with("NR", 3).with("DM", "L/4").with("DHR", "DH1").with("DPY", "(B-2)/3");
                    d = d.set("DH1", "min(L/4,B/3)*0.75").set("HI", "H*0.55");
                }
                _ => {}
            }
            let level = if j == 4 { 2 } else { 1 };
            let (grow, height, lid_kind) = match (j, k.wall == Wall::Hollow) {
                (3, _) => (String::new(), "H*0.45", k),
                (_, true) => (format!("{room}+3*d()+0.6"), "LH0", &KINDS[4]),
                _ => (format!("{room}+3*d()+0.6"), "LH0", k),
            };
            let first = d.uses.len();
            (d, r) = add_tray(d, Some(&r), lid_kind, &grow, height, level);
            d = match j {
                0 => d
                    .on("round_hole", r.part, &["tl", "tr"])
                    .with("RY", "0-W2/2".replace("W2", &format!("(B{}{grow})", lid_kind.room())))
                    .with("RDM", "min(L,B)*0.65"),
                1 => d.on("heart_window", r.part, &["tl", "tr"]).with("HTW", "min(L,B)*0.65").with("HTY", "B*0.2"),
                2 => {
                    let ends: Vec<usize> =
                        d.uses.iter().enumerate().skip(first).filter(|(_, u)| u.component == "wall").map(|(n, _)| n).skip(1).step_by(2).collect();
                    ends.into_iter().fold(d, |d, w| d.on("thumb_cut", w, &["l1", "r1"]).with("TC", "min(11,LH0*0.6)"))
                }
                5 => {
                    for (n, (length, slots, up)) in [("L-1", 3, "No"), ("B-1", 2, "Yes")].into_iter().enumerate() {
                        let (ends, gap) = if n == 0 { (["tl", "tr"], format!("{}+20", r.up)) } else { (["l0", "r0"], "H+15".into()) };
                        d = d.on("beyond", r.part, &ends).with("OFF", gap);
                        let line = d.last();
                        d = d.on("divider", line, &["s", "e"]).with("DL", length).with("DN", slots).with("DH2", "H-3").with("DU", up);
                        r = Reach { part: d.last(), up: "H".into() };
                        d.pieces += 1;
                    }
                    d
                }
                _ => d,
            };
            let d = sized(d, 160, 110, 50).set("CT", 13);
            v.push(match j {
                3 => d.set("H", 70).note("The neck is a third part. It is glued into the base and guides the lid."),
                4 => d.set("LH0", 22).note("LH0 is the height of the lid, HI of the platform, DH1 the size of the holes."),
                _ => d.set("LH0", 22).note("LH0 is the height of the lid."),
            });
        }
    }
    v
}

fn drawers() -> Vec<Design> {
    let mut v = Vec::new();
    for (i, k) in KINDS.iter().enumerate() {
        for (j, (name, top)) in [
            ("plain sleeve", ""),
            ("sleeve with a window", "window=BO*0.2"),
            ("sleeve with thumb cuts", "{thumb=10}"),
            ("sleeve closed at the back", ""),
            ("sleeve with a round window", "round=min(L,B)*0.6:yBO/2"),
            ("sleeve with a heart window", "heart=BO*0.2:wmin(L,B)*0.6"),
        ]
        .into_iter()
        .enumerate()
        {
            let d = new(300 + 10 * i as u32 + j as u32, &format!("Drawer box, {}, {name}", k.name), "Drawers");
            let (mut d, r) = add_tray(d, None, k, "", "H", 0);
            if j == 0 || j == 3 {
                d = d.on("round_hole", 0, &["bl", "tl"]).with("RY", "0-H*0.5").with("RDM", "min(14,H*0.45)");
            }
            let sides = format!("T wall=H+2*d()+0.5 lid=BO {top} wall=H+3*d()+0.5:s10 glue=15:s11:o-1");
            let sides = if j == 3 { format!("{sides} R wall=H+2*d():s12:i1 tuck=14:s13") } else { sides };
            let (d, _) = piece(d, Some(&r), &Piece { base: "panel", length: "L+LX", width: "BO", level: 1, upside_down: false, sides: &sides });
            let mut d = sized(d, 130, 80, 30).set("CT", 12).set("BO", format!("B{}+2*d()+1", k.room())).set("LX", format!("0{}", k.room()));
            if j == 1 {
                d = d.set("WW", "L*0.65").set("WH", "B*0.6");
            }
            v.push(d);
        }
    }
    v
}

/// Boxes with many corners: a lid over a base.
fn polygons() -> Vec<Design> {
    let mut v = Vec::new();
    let ways = [
        (Corner::Tab, "glued corners"),
        (Corner::Web, "webbed corners"),
        (Corner::Tab, "glued corners, full depth lid"),
        (Corner::Tab, "glued corners, lid with a round window"),
        (Corner::Web, "webbed corners, full depth lid"),
        (Corner::Web, "webbed corners, lid with a round window"),
    ];
    for (n, name, side) in [(3, "Three", 130), (5, "Five", 75), (6, "Six", 65), (8, "Eight", 48), (12, "Twelve", 34)] {
        for (j, (corner, how)) in ways.into_iter().enumerate() {
            // Webs between twelve walls would be too narrow to fold.
            if n == 12 && corner == Corner::Web {
                continue;
            }
            let (deep, web) = (matches!(j, 2 | 4), corner == Corner::Web);
            let no = if n == 12 { 520 } else { 400 + 10 * n };
            let d = new(no + j as u32, &format!("{name}-sided lid and base, {how}"), "Separate lids");
            let points: Vec<String> = (1..=n).map(|i| format!("p{i}")).collect();
            // From the middle to a side and to a corner, for each millimetre of the side.
            let half = 180.0 / f64::from(n);
            let (short, long) = (0.5 / half.to_radians().tan(), 0.5 / half.to_radians().sin());
            // Webbed corners reach out farther than the walls.
            let reach = if !web { 1.1 } else { 1.0 / half.to_radians().cos() };
            let mut d = d.base("poly_base").with("N", n).with("PV", 0);
            d = walls(d, 0, &points, &vec![Wall::Single; n as usize], corner, false).0;
            d = d.on("beyond", 0, &["p1", &points[n as usize - 1]]).with("OFF", format!("S*{:.3}+(H+LH0)*{reach}+30", short + 2.0 * long));
            let line = d.last();
            d = d
                .on("poly_base", line, &["s", "e"])
                .with("N", n)
                .with("S", format!("S+(2.5*d()+0.6)*{:.3}", 2.0 * half.to_radians().tan()))
                .with("PV", 1)
                .with("PT", "Yes");
            let lid = d.last();
            let first = d.uses.len();
            d = walls(d, lid, &points, &vec![Wall::Single; n as usize], corner, false).0;
            for u in d.uses.iter_mut().skip(first).filter(|u| u.component == "wall") {
                u.binds.push(("H", "LH0".into()));
            }
            if matches!(j, 3 | 5) {
                // From the first side to the middle.
                d = d.on("round_hole", lid, &["p1", "p2"]).with("RY", format!("0-W*{short:.4}")).with("RDM", format!("W*{:.4}", short * 1.3));
            }
            d.pieces = 2;
            d = d.set("S", side).set("H", 50).set("LH0", if deep { "H" } else { "22" }).set(
                "CT",
                if n > 8 {
                    "S*0.22"
                } else if n == 8 {
                    "8"
                } else {
                    "11"
                },
            );
            v.push(d.note("LH0 is the height of the lid."));
        }
    }
    v
}

pub fn all() -> Vec<Design> {
    [hinged(), more_hinged(), separate(), more_separate(), drawers(), polygons()].concat()
}
