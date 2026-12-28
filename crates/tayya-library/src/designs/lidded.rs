//! Carton trays with lids of every kind: hinged, separate, or a sleeve that they slide into.
//! The numbers are our own. A tray is a row in one table and a lid a row in another one.

use super::blank::{piece, tray, Piece, Reach};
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

fn drawers() -> Vec<Design> {
    let mut v = Vec::new();
    for (i, k) in KINDS.iter().enumerate() {
        for (j, (name, top)) in
            [("plain sleeve", ""), ("sleeve with a window", "window=BO*0.2"), ("sleeve with thumb cuts", "{thumb=10}")].into_iter().enumerate()
        {
            let d = new(300 + 10 * i as u32 + j as u32, &format!("Drawer box, {}, {name}", k.name), "Drawers");
            let (mut d, r) = add_tray(d, None, k, "", "H", 0);
            if j == 0 {
                d = d.on("round_hole", 0, &["bl", "tl"]).with("RY", "0-H*0.5").with("RDM", "min(14,H*0.45)");
            }
            let sides = format!("T wall=H+2*d()+0.5 lid=BO {top} wall=H+3*d()+0.5:s10 glue=15:s11:o-1");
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
    for (n, name, side) in [(3, "Three", 130), (5, "Five", 75), (6, "Six", 65), (8, "Eight", 48)] {
        for (j, (corner, how)) in [(Corner::Tab, "glued corners"), (Corner::Web, "webbed corners")].into_iter().enumerate() {
            let d = new(400 + 10 * n + j as u32, &format!("{name}-sided lid and base, {how}"), "Separate lids");
            let points: Vec<String> = (1..=n).map(|i| format!("p{i}")).collect();
            // From the middle to a side and to a corner, for each millimetre of the side.
            let half = 180.0 / f64::from(n);
            let (short, long) = (0.5 / half.to_radians().tan(), 0.5 / half.to_radians().sin());
            // Webbed corners reach out farther than the walls.
            let reach = if j == 0 { 1.1 } else { 1.0 / half.to_radians().cos() };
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
            d.pieces = 2;
            v.push(d.set("S", side).set("H", 50).set("LH0", 22).set("CT", if n == 8 { 8 } else { 11 }).note("LH0 is the height of the lid."));
        }
    }
    v
}

pub fn all() -> Vec<Design> {
    [hinged(), separate(), drawers(), polygons()].concat()
}
