//! Resizable designs: which components a box is put together from, and its starting sizes.
//!
//! Every file holds one family. A design is a base with other components attached to its points,
//! and most families are built from tables: any bottom with any top, any corner with any lid.

mod blank;
mod cartons;
mod corrugated;
mod displays;
mod displays_more;
mod ecma_a;
mod fefco;
mod food;
mod inserts;
mod inside;
mod lidded;
mod paper;
mod printed;
mod prisms;
mod rigid;
mod sets;
mod shipping;
mod shipping_more;
mod signs;
mod similar;
mod sleeves;
mod stands;
mod stationery;
mod trays;
mod wraps;

pub use similar::{open_like, similar};
use std::sync::OnceLock;
use tayya_geom::pt;
use tayya_model::{DrawingId, Param, Placement, PointRef, Project};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Board {
    Carton,
    Corrugated,
}

#[derive(Clone, Debug)]
pub struct Design {
    pub code: String,
    pub title: String,
    /// Folder path in the standards library.
    pub folder: String,
    pub note: String,
    pub board: Board,
    /// Separate parts that the drawing holds. A lid and its base are two.
    pub pieces: usize,
    params: Vec<(&'static str, String)>,
    uses: Vec<Use>,
    /// Other boxes that come with it.
    pub(crate) set: Option<&'static sets::Set>,
}

#[derive(Clone, Debug)]
struct Use {
    component: &'static str,
    at: At,
    mirror: bool,
    binds: Vec<(&'static str, String)>,
}

#[derive(Clone, Debug)]
enum At {
    Origin,
    /// On the control points of an earlier part, counted from 0.
    On(usize, Vec<String>),
}

impl Design {
    fn new(code: &str, title: &str, folder: &str, board: Board) -> Design {
        Design { code: code.into(), title: title.into(), folder: folder.into(), note: String::new(), board, pieces: 1, params: vec![], uses: vec![], set: None }
    }
    fn note(mut self, t: &str) -> Self {
        self.note = t.into();
        self
    }
    fn set(mut self, name: &'static str, expr: impl ToString) -> Self {
        self.params.push((name, expr.to_string()));
        self
    }
    fn base(mut self, component: &'static str) -> Self {
        self.uses.push(Use { component, at: At::Origin, mirror: false, binds: vec![] });
        self
    }
    fn on<P: ToString>(mut self, component: &'static str, part: usize, points: &[P]) -> Self {
        let points = points.iter().map(|p| p.to_string()).collect();
        self.uses.push(Use { component, at: At::On(part, points), mirror: false, binds: vec![] });
        self
    }
    /// Number of the part that was added last.
    fn last(&self) -> usize {
        self.uses.len() - 1
    }
    fn mirrored(mut self) -> Self {
        if let Some(u) = self.uses.last_mut() {
            u.mirror = true;
        }
        self
    }
    fn with(mut self, name: &'static str, expr: impl ToString) -> Self {
        if let Some(u) = self.uses.last_mut() {
            u.binds.push((name, expr.to_string()));
        }
        self
    }

    /// Puts the parts of the design into a drawing.
    pub fn add_to(&self, p: &mut Project, drawing: DrawingId) {
        let mut ids = Vec::new();
        for u in &self.uses {
            let Some(def) = crate::component(u.component) else { continue };
            let place = match &u.at {
                At::Origin => Placement::Free { at: pt(0.0, 0.0), angle_deg: 0.0, mirror: u.mirror },
                At::On(i, points) => {
                    Placement::Attached { to: points.iter().map(|n| PointRef::Of { instance: ids[*i], point: n.to_string() }).collect(), mirror: u.mirror }
                }
            };
            let binds = u.binds.iter().map(|(n, e)| (n.to_string(), e.clone())).collect();
            ids.push(p.add_component(drawing, &def, binds, place).unwrap_or(0));
        }
        for (n, e) in &self.params {
            let table = p.table_mut(drawing);
            if table.get(n).is_some() {
                table.set(n, e);
            } else {
                table.add(Param { name: n.to_string(), group: "Main".into(), expr: e.clone(), hidden: *n == "A", ..Default::default() });
            }
        }
        crate::size_names::name_sizes(p.table_mut(drawing), Some(self));
        // Rows people change most come first.
        p.table_mut(drawing).rows.sort_by_key(|r| (r.group != "Main", 0));
    }
}

pub fn designs() -> &'static [Design] {
    static ALL: OnceLock<Vec<Design>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<Design> = [
            ecma_a::all(),
            cartons::all(),
            lidded::all(),
            shipping::all(),
            sleeves::all(),
            inserts::all(),
            inside::all(),
            stationery::all(),
            printed::all(),
            rigid::all(),
            signs::all(),
            stands::all(),
            displays_more::all(),
            corrugated::all(),
            shipping_more::all(),
            food::all(),
            trays::four_sided(),
            prisms::all(),
            trays::many_sided(),
            wraps::all(),
            fefco::all(),
            displays::all(),
            paper::all(),
        ]
        .concat();
        all.extend(sets::all(&all));
        all
    })
}

/// Boxes that most people start from, one of every kind.
pub fn popular() -> Vec<&'static Design> {
    const CODES: [&str; 30] = [
        "A20.20.03.03",
        "A20.20.03.01",
        "A55.20.01.03",
        "A60.20.00.03",
        "A10.10.03.03",
        "A10.75.03.03",
        "A20.80.03.03",
        "B20.02.00.55",
        "B15.06.00.55",
        "B10.02.00.00",
        "F40.71.00.00",
        "F40.62.00.00",
        "C10.40.60.20",
        "D10.21.04.00",
        "FEFCO 0201",
        "FEFCO 0427",
        "FEFCO 0426",
        "FEFCO 0711",
        "FEFCO 0300",
        "FEFCO 0215",
        "FEFCO 0759",
        "DS 101",
        "DS 110",
        "DS 203",
        "RB 101",
        "RB 104",
        "BG 101",
        "EN 102",
        "ST 101",
        "ST 103",
    ];
    CODES.iter().filter_map(|c| designs().iter().find(|d| d.code == *c)).collect()
}
