//! Line styles. A style says how a line looks and which tool makes it.

use serde::{Deserialize, Serialize};

pub type StyleId = u16;

/// How a line is made in production.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Process {
    Cut,
    HalfCut,
    Crease,
    Perforate,
    CutCrease,
    Nick,
    Strip,
    Plot,
    Bleed,
    Glue,
    /// Never reaches a machine: dimensions, axes, notes, the sheet.
    Auxiliary,
}

impl Process {
    pub const ALL: [Process; 11] = [
        Process::Cut,
        Process::HalfCut,
        Process::Crease,
        Process::Perforate,
        Process::CutCrease,
        Process::Nick,
        Process::Strip,
        Process::Plot,
        Process::Bleed,
        Process::Glue,
        Process::Auxiliary,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Process::Cut => "Cutting knife",
            Process::HalfCut => "Half cut",
            Process::Crease => "Creasing wheel",
            Process::Perforate => "Perforating knife",
            Process::CutCrease => "Cut-crease rule",
            Process::Nick => "Nick",
            Process::Strip => "Stripping knife",
            Process::Plot => "Plotting pen",
            Process::Bleed => "Bleed contour",
            Process::Glue => "Glue area contour",
            Process::Auxiliary => "Auxiliary",
        }
    }
    /// Goes through the board, so it can bound a panel.
    pub fn is_cut(self) -> bool {
        self == Process::Cut
    }
    /// The board bends along it.
    pub fn is_fold(self) -> bool {
        matches!(self, Process::Crease | Process::CutCrease)
    }
    /// Part of the box itself.
    pub fn is_structural(self) -> bool {
        matches!(self, Process::Cut | Process::HalfCut | Process::Crease | Process::Perforate | Process::CutCrease)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub id: StyleId,
    pub name: String,
    pub parent: Option<StyleId>,
    pub color: [u8; 3],
    /// Width on screen, in pixels.
    pub weight: f32,
    /// Dash and gap lengths on screen, in pixels. Empty means solid.
    pub pattern: Vec<f32>,
    pub process: Process,
    /// Rule thickness in points (1 pt = 0.35 mm).
    pub rule_pt: f64,
    /// For perforating and cut-crease rules: cut length and gap length in mm.
    pub cut_len: f64,
    pub gap_len: f64,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub note: String,
    /// Came with the program, so it can be changed but not deleted.
    #[serde(default)]
    pub system: bool,
}

fn yes() -> bool {
    true
}

/// Not a real style: a component line with it only opens the edge below it.
pub const ERASE: StyleId = 0;
pub const PLOTTING: StyleId = 1;
pub const DIMENSIONS: StyleId = 2;
pub const AXES: StyleId = 3;
pub const SHEET: StyleId = 4;
pub const NICK: StyleId = 5;
pub const CUTTING: StyleId = 10;
pub const HALF_CUTTING: StyleId = 11;
pub const STRIPPING: StyleId = 12;
pub const COMPENSATING: StyleId = 13;
pub const CREASING: StyleId = 20;
pub const REVERSE_CREASING: StyleId = 21;
pub const PERFORATING: StyleId = 30;
pub const CUT_CREASE: StyleId = 40;
pub const BLEED: StyleId = 50;
pub const GLUE: StyleId = 51;
pub const COUNTERPLATE: StyleId = 52;
pub const ANNOTATION: StyleId = 53;
pub const VARNISH: StyleId = 54;
pub const MARKS: StyleId = 55;
pub const BRAILLE: StyleId = 56;

/// The styles every new project starts with.
pub fn system_styles() -> Vec<Style> {
    let s = |id, name: &str, parent, color, weight, pattern: &[f32], process, rule_pt, cut_len, gap_len| Style {
        id,
        name: name.into(),
        parent,
        color,
        weight,
        pattern: pattern.to_vec(),
        process,
        rule_pt,
        cut_len,
        gap_len,
        visible: true,
        note: String::new(),
        system: true,
    };
    use Process as P;
    vec![
        s(PLOTTING, "Plotting", None, [40, 40, 40], 1.2, &[], P::Plot, 1.0, 0.0, 0.0),
        s(DIMENSIONS, "Dimensions", None, [140, 40, 150], 1.0, &[], P::Auxiliary, 0.5, 0.0, 0.0),
        s(AXES, "Axes", None, [0, 140, 140], 1.0, &[8.0, 4.0, 2.0, 4.0], P::Auxiliary, 0.5, 0.0, 0.0),
        s(SHEET, "Sheet", None, [120, 125, 130], 1.2, &[], P::Auxiliary, 0.5, 0.0, 0.0),
        s(NICK, "Nick 0.7 mm", None, [30, 30, 170], 3.0, &[], P::Nick, 2.0, 0.7, 0.0),
        s(CUTTING, "Cutting", None, [226, 0, 26], 1.4, &[], P::Cut, 2.0, 0.0, 0.0),
        s(HALF_CUTTING, "Half Cutting", Some(CUTTING), [240, 110, 0], 1.4, &[], P::HalfCut, 2.0, 0.0, 0.0),
        s(STRIPPING, "Stripping", Some(CUTTING), [170, 60, 30], 1.4, &[], P::Strip, 2.0, 0.0, 0.0),
        s(COMPENSATING, "Compensating", Some(CUTTING), [220, 160, 40], 1.4, &[], P::Strip, 2.0, 0.0, 0.0),
        s(CREASING, "Creasing", None, [0, 165, 60], 1.4, &[], P::Crease, 2.0, 0.0, 0.0),
        s(REVERSE_CREASING, "Reverse Creasing", Some(CREASING), [0, 110, 90], 1.4, &[10.0, 4.0], P::Crease, 2.0, 0.0, 0.0),
        s(PERFORATING, "Perforating", None, [150, 140, 0], 1.4, &[6.0, 4.0], P::Perforate, 2.0, 3.0, 3.0),
        s(CUT_CREASE, "Cut-Crease", None, [0, 120, 200], 1.4, &[9.0, 3.0], P::CutCrease, 2.0, 5.0, 5.0),
        s(BLEED, "Bleed", None, [200, 0, 140], 1.0, &[4.0, 3.0], P::Bleed, 0.5, 0.0, 0.0),
        s(GLUE, "Glue area", None, [90, 90, 210], 1.0, &[3.0, 3.0], P::Glue, 0.5, 0.0, 0.0),
        s(COUNTERPLATE, "Counterplate", None, [30, 60, 180], 1.2, &[], P::Plot, 1.0, 0.0, 0.0),
        s(ANNOTATION, "Annotation", None, [60, 65, 72], 1.0, &[], P::Auxiliary, 0.5, 0.0, 0.0),
        s(VARNISH, "Varnish", None, [196, 132, 60], 1.2, &[], P::Plot, 1.0, 0.0, 0.0),
        s(MARKS, "Print marks", None, [20, 20, 20], 0.8, &[], P::Auxiliary, 0.5, 0.0, 0.0),
        s(BRAILLE, "Braille", None, [90, 70, 190], 0.8, &[], P::Auxiliary, 0.5, 0.0, 0.0),
    ]
}
