//! Trays: ECMA group B with four sides, and group D with any number of sides.

use super::{Board, Design};

/// Every code of the public index of ECMA group B that this program builds:
/// walls, corners, dust flaps and lid.
const B_CODES: &str = "
10.01.00.00 10.02.00.00 10.04.00.00 11.02.00.00 11.04.00.00 14.02.00.00 14.04.00.00
15.06.00.00 15.06.00.50 15.06.00.53 15.06.00.55 15.06.00.60 15.07.82.00 15.07.82.50 15.07.82.51 15.11.00.00
20.01.00.00 20.01.00.50 20.01.00.55 20.02.00.00 20.02.00.50 20.02.00.53 20.02.00.55 20.03.00.00 20.03.00.50
20.03.00.55 20.04.00.00 20.05.00.00 20.05.00.50 20.05.00.55 20.06.00.00 20.06.00.50 20.06.00.53 20.06.00.55
20.06.00.60 20.07.82.00 20.08.00.00 30.01.00.00 30.02.00.00 30.04.00.00 31.02.00.00 31.04.00.00
40.20.00.00 40.20.00.60 40.20.82.50 40.20.82.55 40.20.83.53 40.20.83.60 40.20.84.00 40.21.00.00 40.21.00.54
40.21.84.00 40.22.00.00 40.22.00.50 40.22.00.53 40.22.00.55 40.22.00.61 40.22.84.00 40.23.00.00 40.23.00.54
40.23.84.00 42.20.00.00 42.20.00.50 42.20.82.50 42.20.83.00 42.21.00.00 42.21.83.00 42.22.00.00 42.22.83.00
42.23.00.00 42.23.83.00 44.20.00.00 44.20.00.50 44.20.00.55 44.20.82.00 44.21.00.00 44.21.82.00 44.22.00.00
44.22.82.00 44.23.00.00 44.23.82.00 44.25.00.00 44.25.00.50 44.25.00.55 46.20.00.00 46.20.00.50 46.20.81.00
46.21.00.00 46.21.81.00 46.22.00.00 46.22.81.00 46.23.00.00 46.23.81.00 48.02.00.00 48.20.00.00 48.21.00.00
48.22.00.00 48.23.00.00 49.20.00.00 49.21.00.00 49.21.00.51";

/// Group D: glued or not, number of sides with the kind of wall, corners, lid.
const D_CODES: &str = "
10.10.00.00 10.10.04.00 10.10.04.55 10.10.06.55 10.11.01.00 10.11.02.00 10.11.04.00 10.20.00.00 10.20.04.00
10.21.01.00 10.21.04.00 10.21.10.00 10.23.01.00 10.23.04.00 10.40.00.00 10.40.04.00 10.41.01.00 10.41.02.00
10.41.04.00 10.50.00.62 10.50.04.00 10.51.00.00 10.51.04.00 20.10.04.55 20.10.20.55 20.20.20.00 20.20.20.50
20.20.20.55 20.20.21.00 20.20.21.62 20.21.02.00 20.23.01.50 20.23.01.55 20.40.00.50 20.40.00.55 20.50.02.52
20.50.20.00 20.50.20.55";

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Wall {
    Single,
    /// Folded over itself: with its way of holding the inner wall down.
    Double(u8),
    Hollow,
}
use Wall::{Double, Hollow, Single};

impl Wall {
    /// What the wall takes from the room inside, measured from its crease, as the end of a formula.
    /// Cartons are measured from crease to crease, so a plain wall takes nothing.
    pub(super) fn inside(self) -> &'static str {
        match self {
            Single => "",
            Double(_) => "+2.5*d()+0.5",
            Hollow => "+BW+0.5*d()",
        }
    }
}

/// How two walls hold each other at a corner.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Corner {
    Open,
    /// Glued tab, or a tab that is caught in a double wall.
    Tab,
    Web,
    WebOutside,
    /// Long tabs from the front and the back that slide into each other.
    Slit,
    /// Tab with a hook, and a slit for it in the next wall.
    Hook,
}

/// Points of the two ends of a side: first end up, then second end down.
const LEFT: [&str; 2] = ["l0", "l1"];
const RIGHT: [&str; 2] = ["r1", "r0"];

/// Puts walls around part `base`, which has `points` on its corners in clockwise order.
/// Walls that carry the corners stand up first. Returns the part number of every wall.
pub(super) fn walls(mut d: Design, base: usize, points: &[String], kinds: &[Wall], corner: Corner, flat: bool) -> (Design, Vec<usize>) {
    let n = kinds.len();
    let mut part = Vec::new();
    // Every second wall carries the corners. With an odd number of sides, each one carries one.
    let carries = |i: usize| n % 2 == 1 || i % 2 == 0;
    for (i, k) in kinds.iter().enumerate() {
        let on = [points[i].clone(), points[(i + 1) % n].clone()];
        d = match k {
            Single => d.on("wall", base, &on),
            Double(lock) => d.on("roll_wall", base, &on).with("RK", lock).with("RS", if carries(i) { 2 } else { 5 }),
            Hollow => d.on("buffer_wall", base, &on).with("RS", if carries(i) { 2 } else { 5 }),
        };
        part.push(d.last());
    }
    let angle = format!("{}", 360.0 / n as f64);
    for i in 0..n {
        let next = (i + 1) % n;
        // The corner between wall i and the next one.
        let (from, ends, right) = if carries(i) { (i, RIGHT, true) } else { (next, LEFT, false) };
        let (to, back) = if from == i { (next, LEFT) } else { (i, RIGHT) };
        let yes = |b: bool| if b { "Yes" } else { "No" };
        d = match corner {
            Corner::Open => d,
            Corner::Tab => d.on("corner_tab", part[from], &ends).with("FA", &angle),
            Corner::Slit => d.on("corner_tab", part[from], &ends).with("CT", "B/2+4").with("CK", if (from == 0) == right { 1 } else { 2 }),
            Corner::Web | Corner::WebOutside => {
                d.on("web_corner", part[from], &ends).with("BR", yes(right)).with("XA", &angle).with("XI", yes(corner == Corner::Web))
            }
            Corner::Hook => {
                d.on("claw_tab", part[from], &ends).with("BR", yes(right)).with("FA", &angle).on("claw_slit", part[to], &back).with("BR", yes(!right))
            }
        };
        if flat {
            d = d.on("fold_flat", part[to], &back).with("BR", yes(!right));
        }
    }
    (d, part)
}

fn corner_name(no: u8) -> &'static str {
    match no {
        1 => "locking tabs",
        2 => "spreading ends",
        3 => "floor strips",
        4 => "webbed corners",
        5 => "slit lock",
        6 => "hook lock",
        7 => "hook lock with dust flaps",
        8 => "folded ends",
        10 => "open corners",
        11 => "webbed corners, no glue",
        20 => "glued corners",
        21 => "glued webbed corners",
        22 => "glued corners, folds flat",
        23 => "glued webbed corners, folds flat",
        25 => "webs outside, folds flat",
        _ => "open corners",
    }
}

fn lid_name(no: u8) -> &'static str {
    match no {
        50 => "tuck lid",
        51 => "tuck lid with double front",
        52 => "lid with two wings",
        53 => "lid with three flaps",
        54 => "lid with webbed corners",
        55 => "lid with tongue lock",
        60 => "lid glued over the front",
        61 => "lid glued over three sides",
        62 => "flat lid",
        _ => "",
    }
}

/// Lid on the back wall of a four-sided tray. `back` and `front` are part numbers.
pub(super) fn lid(mut d: Design, no: u8, back: usize, front: usize) -> Design {
    if no == 0 {
        return d;
    }
    d = d.on("lid_panel", back, &["l1", "r1"]);
    let lid = d.last();
    let (left, far, right) = (LEFT, ["l1", "r1"], RIGHT);
    match no {
        50 => d.on("tuck_flap", lid, &far),
        51 => d.on("double_front", lid, &far),
        52 => d.on("side_lug", lid, &left).on("side_lug", lid, &right),
        53 => d.on("tuck_flap", lid, &far).on("side_lug", lid, &left).on("side_lug", lid, &right),
        54 => {
            d = d.on("wall", lid, &far).with("H", "TH").with("ST", 8);
            let f = d.last();
            d = d.on("wall", lid, &left).with("H", "TH").with("ST", 8).on("wall", lid, &right).with("H", "TH").with("ST", 8);
            d.on("web_corner", f, &LEFT).with("BR", "No").on("web_corner", f, &RIGHT).with("BR", "Yes").set("TH", 14)
        }
        55 => d.on("lid_tongue", lid, &far).on("front_slit", front, &["l1", "r1"]),
        60 => d.on("tuck_flap", lid, &far).with("TR", 2).with("TI", "-1"),
        61 => d.on("tuck_flap", lid, &far).with("TR", 2).with("TI", "-1").on("lid_flap", lid, &left).with("PT", 8).on("lid_flap", lid, &right).with("PT", 8),
        _ => d,
    }
}

fn ecma_b(code: &str) -> Design {
    let n: Vec<u8> = code.split('.').map(|p| p.parse().expect("codes in this file")).collect();
    let (kind, corner, dust, cover) = (n[0], n[1], n[2], n[3]);
    let lock = match corner {
        1 => 0,
        2 => 1,
        3 => 2,
        4 if matches!(kind, 11 | 31) => 1,
        _ if kind >= 40 => 3,
        _ => 0,
    };
    let (dbl, one) = (Double(lock), Single);
    // Back, right, front, left.
    let (mut kinds, what) = match kind {
        10 | 11 => ([dbl; 4], "Four double walls"),
        30 | 31 => ([dbl; 4], "Four pre-glued double walls"),
        48 => ([dbl; 4], "Four double walls"),
        14 | 49 => ([Hollow; 4], "Four hollow walls"),
        20 | 44 => ([one, dbl, one, dbl], "Two double walls"),
        42 => ([one, one, dbl, one], "One double wall"),
        46 => ([one, dbl, dbl, dbl], "Three double walls"),
        _ => ([one; 4], "Single walls"),
    };
    if cover != 0 {
        kinds[0] = Single;
    }
    let join = match corner {
        4 | 11 | 21 | 23 => Corner::Web,
        25 => Corner::WebOutside,
        6 | 7 => Corner::Hook,
        2 if matches!(kind, 11 | 31) => Corner::Hook,
        5 => Corner::Slit,
        10 => Corner::Open,
        _ => Corner::Tab,
    };
    let mut title = format!("{what}, {}", corner_name(corner));
    if cover != 0 {
        title = format!("{title}, {}", lid_name(cover));
    }
    let mut d = Design::new(&format!("B{code}"), &title, &format!("Folding carton/ECMA B, trays/{what}"), Board::Carton).base("panel");
    let points = ["tl", "tr", "br", "bl"].map(String::from);
    let (next, part) = walls(d, 0, &points, &kinds, join, matches!(corner, 22 | 23 | 25));
    d = next;
    // Dust flaps lie on top of the goods: on the sides first, then the front, then the back.
    if dust > 80 {
        for i in [1, 3, 2, 0].into_iter().filter(|i| kinds[*i] == Single).take(dust as usize - 80) {
            d = d.on("dust_flap", part[i], &["l1", "r1"]);
        }
    }
    d = lid(d, cover, part[0], part[2]);
    let (across, along) = ([kinds[1].inside(), kinds[3].inside()].concat(), [kinds[0].inside(), kinds[2].inside()].concat());
    d = d.set("L", if cover == 0 { 160 } else { 150 }).set("B", 100).set("H", if cover == 0 { 32 } else { 40 }).set("CT", 13);
    d.set("PL", format!("L{across}")).set("PB", format!("B{along}"))
}

fn ecma_d(code: &str) -> Design {
    let n: Vec<u8> = code.split('.').map(|p| p.parse().expect("codes in this file")).collect();
    let (sides, name) = match n[1] / 10 {
        1 => (3, "Three"),
        2 => (4, "Four"),
        3 => (5, "Five"),
        4 => (6, "Six"),
        _ => (8, "Eight"),
    };
    let wall = match (n[1] % 10, n[2]) {
        (0, _) => Single,
        (3, _) => Hollow,
        (_, 2) => Double(1),
        (_, 4 | 10 | 0) => Double(3),
        _ => Double(0),
    };
    let join = match n[2] {
        4 | 21 => Corner::Web,
        6 => Corner::Hook,
        10 => Corner::Open,
        _ => Corner::Tab,
    };
    let mut title = format!("{name} sides, {}", corner_name(if n[2] == 0 { 20 } else { n[2] }));
    if n[3] != 0 {
        title = format!("{title}, {}", lid_name(n[3]));
    }
    let folder = format!("Folding carton/ECMA D, polygon trays/{name} sides");
    let points: Vec<String> = (1..=sides).map(|i| format!("p{i}")).collect();
    let mut d = Design::new(&format!("D{code}"), &title, &folder, Board::Carton).base("poly_base").with("N", sides);
    // A lid hangs on the wall at the back, which stays single for it.
    let mut kinds = vec![wall; sides];
    if n[3] != 0 {
        kinds[sides / 2] = Single;
    }
    let (next, part) = walls(d, 0, &points, &kinds, join, false);
    d = next;
    if n[3] != 0 {
        // It closes on the sides across from it.
        let back = part[sides / 2];
        d = d.on("poly_lid", back, &["l1", "r1"]).with("N", sides);
        let cover = d.last();
        let across: Vec<usize> = if sides % 2 == 0 { vec![sides / 2] } else { vec![1, 2] };
        for i in across {
            let ends = [format!("p{i}"), if i + 1 == sides { "pe".into() } else { format!("p{}", i + 1) }];
            d = match n[3] {
                55 if sides % 2 == 0 && wall == Single => d.on("lid_tongue", cover, &ends).on("front_slit", part[0], &["l1", "r1"]),
                62 => d,
                _ => d.on("lid_flap", cover, &ends).with("FT", 14).with("FQ", 20),
            };
        }
    }
    let s = match sides {
        3 => 140,
        4 => 110,
        6 => 75,
        _ => 58,
    };
    d.set("S", s).set("H", 34).set("CT", if sides == 8 { 10 } else { 12 })
}

pub fn four_sided() -> Vec<Design> {
    B_CODES.split_whitespace().map(ecma_b).collect()
}

pub fn many_sided() -> Vec<Design> {
    D_CODES.split_whitespace().map(ecma_d).collect()
}
