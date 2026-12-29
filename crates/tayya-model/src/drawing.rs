//! The kinds of drawings a project can hold, as plain data. The other crates work them out.

use crate::component::Instance;
use crate::material::Material;
use crate::object::{FoldInfo, ObjId, Object};
use crate::project::DrawingId;
use crate::relations::Relation;
use crate::style::StyleId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use tayya_geom::{Xf, P2};

/// The flat box: parametric components plus anything drawn by hand.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OneUp {
    pub material: Material,
    pub instances: Vec<Instance>,
    pub free: Vec<Object>,
    /// Component lines the person deleted.
    #[serde(default)]
    pub removed: BTreeSet<ObjId>,
    /// Component lines that got another style, or fold in another way.
    #[serde(default)]
    pub restyled: BTreeMap<ObjId, StyleId>,
    #[serde(default)]
    pub refolded: BTreeMap<ObjId, FoldInfo>,
    #[serde(default)]
    pub relations: Vec<Relation>,
    #[serde(default)]
    pub show_dims: bool,
    /// Bleed distance in mm. Zero means none.
    #[serde(default)]
    pub bleed: f64,
    #[serde(default)]
    pub show_glue: bool,
    /// How far glue stays from the edges of a flap, in mm. `None` is the usual 2 mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glue_gap: Option<f64>,
    /// Next id for hand-drawn objects and for components.
    pub next: u64,
    /// Sizes of its own, for the second part and all others. The first box uses those of the project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<crate::ParamTable>,
}

impl OneUp {
    pub fn glue_gap(&self) -> f64 {
        self.glue_gap.unwrap_or(2.0)
    }
}

/// Names a fold line: the crease it came from and its number along that crease.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct HingeKey(pub ObjId, pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    /// Degrees around the vertical axis and above the floor.
    pub yaw: f64,
    pub pitch: f64,
    /// 1 fits the model to the window.
    pub zoom: f64,
    pub pan: [f64; 2],
    pub perspective: bool,
}

impl Default for Camera {
    fn default() -> Self {
        Camera { yaw: -35.0, pitch: 24.0, zoom: 1.0, pan: [0.0, 0.0], perspective: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub name: String,
    /// Seconds.
    pub time: f64,
    pub folds: Vec<(HingeKey, f64)>,
    #[serde(default)]
    pub view: Option<Camera>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Phase {
    pub name: String,
    pub steps: Vec<Step>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shading {
    Solid,
    SolidWired,
    Transparent,
    Wireframe,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Model3D {
    pub source: DrawingId,
    /// Panel that stays still. `None` picks the best one.
    pub base: Option<u64>,
    /// Empty means: made from the crease information every time.
    pub phases: Vec<Phase>,
    pub names: BTreeMap<u64, String>,
    pub hidden: BTreeSet<u64>,
    pub camera: Camera,
    pub shading: Shading,
    pub show_images: bool,
    /// Distances measured between two panel corners: (panel, flat point) pairs.
    #[serde(default)]
    pub measures: Vec<[(u64, P2); 2]>,
    #[serde(default)]
    pub show_overall: bool,
    /// Products shown in the box.
    #[serde(default)]
    pub goods: Vec<crate::Goods>,
}

impl Model3D {
    pub fn new(source: DrawingId) -> Model3D {
        Model3D {
            source,
            base: None,
            phases: vec![],
            names: BTreeMap::new(),
            hidden: BTreeSet::new(),
            camera: Camera::default(),
            shading: Shading::SolidWired,
            show_images: true,
            measures: vec![],
            show_overall: false,
            goods: vec![],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sheet {
    pub name: String,
    pub w: f64,
    pub h: f64,
    /// Bottom, left, top, right.
    pub margins: [f64; 4],
    /// Set when the board comes from a roll. Then `w` is where it is cut, as short as the boxes allow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roll: Option<Roll>,
}

/// A roll of board that is cut into sheets, and slit into lanes when it is wide.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Roll {
    pub width: f64,
    /// Lengths that the machine can cut, in mm.
    pub shortest: f64,
    pub longest: f64,
    /// Sheets side by side.
    pub lanes: u32,
}

/// What a press or a die cutter takes: width along the gripper, then depth, in mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Machine {
    pub name: String,
    pub most: [f64; 2],
    pub least: [f64; 2],
}

impl Machine {
    /// Why a sheet can't run on it.
    pub fn refuses(&self, s: &Sheet) -> Option<String> {
        let size = [s.w, s.h];
        let past = |i: usize| size[i] > self.most[i] + 0.01;
        let short = |i: usize| size[i] < self.least[i] - 0.01;
        let say = |what: &str, limit: [f64; 2]| format!("The sheet is too {what} for {}. Its limit is {:.0} x {:.0} mm", self.name, limit[0], limit[1]);
        if past(0) || past(1) {
            Some(say("big", self.most))
        } else if short(0) || short(1) {
            Some(say("small", self.least))
        } else {
            None
        }
    }
}

impl Sheet {
    /// A roll with one lane, cut at its longest.
    pub fn from_roll(name: &str, roll: Roll, margins: [f64; 4]) -> Sheet {
        Sheet { name: name.into(), w: roll.longest, h: roll.width / f64::from(roll.lanes.max(1)), margins, roll: Some(roll) }
    }
    pub fn inner_w(&self) -> f64 {
        self.w - self.margins[1] - self.margins[3]
    }
    pub fn inner_h(&self) -> f64 {
        self.h - self.margins[0] - self.margins[2]
    }
}

impl Default for Sheet {
    fn default() -> Self {
        Sheet { name: "700 x 1000".into(), w: 1000.0, h: 700.0, margins: [12.0, 8.0, 8.0, 8.0], roll: None }
    }
}

/// The repeating pattern of an array layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pattern {
    /// All the same way round.
    Straight,
    /// Every second row turned by 180 degrees.
    TwoRows,
    /// Every second column turned by 180 degrees.
    TwoColumns,
}

impl Pattern {
    pub const ALL: [Pattern; 3] = [Pattern::Straight, Pattern::TwoRows, Pattern::TwoColumns];
    pub fn label(self) -> &'static str {
        match self {
            Pattern::Straight => "1x1",
            Pattern::TwoRows => "2 rows",
            Pattern::TwoColumns => "2 columns",
        }
    }
}

/// How the blanks were put on the sheet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Method {
    Array {
        pattern: Pattern,
        turned: bool,
        rows: u32,
        cols: u32,
        fit: bool,
    },
    /// Free nesting of one or more blanks, with how many of each.
    Nest {
        wanted: Vec<(DrawingId, u32)>,
        turns: bool,
    },
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placed {
    pub source: DrawingId,
    pub place: Xf,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub sheet: Sheet,
    pub gap_x: f64,
    pub gap_y: f64,
    pub method: Method,
    pub source: DrawingId,
    pub placed: Vec<Placed>,
    /// Boxes to make.
    pub run: u32,
    /// Marks for the press in the margins of the sheet.
    #[serde(default)]
    pub marks: bool,
}

/// Where varnish goes, in mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VarnishPlate {
    pub source: DrawingId,
    /// Past the edges of the box. Below zero it stays inside.
    pub over: f64,
    /// Kept free around glued places.
    pub glue_gap: f64,
    pub fill: bool,
}

/// How many bridges a rule gets, by its length.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BridgeRule {
    pub up_to: f64,
    pub count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Nick {
    pub at: P2,
    pub width: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dieboard {
    /// A layout, or a single one-up.
    pub source: DrawingId,
    pub board: Sheet,
    pub bridge_width: f64,
    pub bridge_rules: Vec<BridgeRule>,
    /// Added or removed by hand, as places on the board.
    pub extra_bridges: Vec<P2>,
    pub no_bridges: Vec<P2>,
    pub nicks: Vec<Nick>,
    pub stripping_knives: bool,
    pub rubber: bool,
    pub rubber_width: f64,
    pub chase_holes: bool,
    pub center_line: bool,
    /// A flat board when there is none.
    #[serde(default)]
    pub rotary: Option<Rotary>,
    #[serde(default)]
    pub auto_nicks: Option<AutoNicks>,
    /// Automatic nicks that were taken away by hand.
    #[serde(default)]
    pub no_nicks: Vec<P2>,
}

/// Nicks along every cutting rule, so the boxes stay in the sheet until they are stripped.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutoNicks {
    /// One nick for this much rule, in mm.
    pub every: f64,
    pub width: f64,
}

/// Wooden shells on a turning cylinder, in mm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rotary {
    /// Diameter of the bare cylinder.
    pub cylinder: f64,
    /// Length of the cylinder that can carry wood.
    pub across: f64,
    pub wood: f64,
    /// How much board passes in one turn.
    pub turn: f64,
    /// Shells around the cylinder.
    pub shells: u32,
    /// The sheet runs through sideways, so its width goes around.
    pub turned: bool,
    /// Where the first joint between shells is, from the edge of the drawing. Without a number
    /// it goes where it meets the fewest rules.
    pub joint: Option<f64>,
    /// Bolt holes: distance across, number around, and diameter. No holes when it is zero.
    pub bolt_step: f64,
    pub bolts_around: u32,
    pub bolt: f64,
}

impl Default for Rotary {
    fn default() -> Self {
        Rotary {
            cylinder: 487.0,
            across: 2500.0,
            wood: 13.0,
            turn: 1676.0,
            shells: 2,
            turned: false,
            joint: None,
            bolt_step: 100.0,
            bolts_around: 16,
            bolt: 11.0,
        }
    }
}

impl Rotary {
    /// Around the outside of the wood, where the slots are cut.
    pub fn around(&self) -> f64 {
        (self.cylinder + 2.0 * self.wood) * std::f64::consts::PI
    }
    /// The knives reach further out than the wood, so everything is a little shorter on the wood.
    pub fn shrink(&self) -> f64 {
        self.around() / self.turn.max(1.0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrippingDie {
    pub source: DrawingId,
    /// Gap left around the waste.
    pub male_offset: f64,
    pub female_offset: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Counterplate {
    pub source: DrawingId,
    pub thickness: f64,
    /// Zero works the channel out from the board thickness.
    pub channel_width: f64,
    pub edge_distance: f64,
    pub chamfer: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CamTool {
    pub number: u32,
    pub name: String,
    pub styles: Vec<StyleId>,
    pub speed: f64,
    pub depth: f64,
    pub on: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NcFormat {
    Hpgl,
    GCode,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cam {
    pub source: DrawingId,
    pub tools: Vec<CamTool>,
    pub format: NcFormat,
    pub repeat: u32,
    pub origin: P2,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Print {
    pub source: DrawingId,
    pub paper: String,
    pub landscape: bool,
    /// Zero fits the drawing to the page.
    pub scale: f64,
    pub show_dims: bool,
    pub show_table: bool,
    pub show_legend: bool,
    pub company: String,
    pub customer: String,
    pub job: String,
    pub remarks: String,
}

/// One row of the cost model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CostRow {
    pub name: String,
    pub expr: String,
    pub note: String,
    pub unit: String,
    /// Can be typed in directly. The others are formulas.
    pub input: bool,
}
