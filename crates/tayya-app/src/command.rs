//! Every action of the program in one table. Menus, toolbars, shortcuts and the
//! preferences page all read from here, so an action looks the same everywhere.

use crate::tools::Tool;
use serde::{Deserialize, Serialize};

macro_rules! commands {
    ($($id:ident $label:literal $icon:literal $keys:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum Cmd { $($id,)* }
        impl Cmd {
            pub const ALL: &'static [Cmd] = &[$(Cmd::$id,)*];
            pub fn label(self) -> &'static str { match self { $(Cmd::$id => $label,)* } }
            pub fn icon(self) -> &'static str { match self { $(Cmd::$id => $icon,)* } }
            /// Shortcut it comes with. `Ctrl+D L` means: hold Ctrl, press D, then L.
            pub fn default_keys(self) -> &'static str { match self { $(Cmd::$id => $keys,)* } }
        }
    };
}

commands! {
    // File
    New "New project..." "new" "Ctrl+N";
    Library "Design library..." "library" "Ctrl+Shift+N";
    Open "Open..." "open" "Ctrl+O";
    Save "Save" "save" "Ctrl+S";
    SaveAs "Save as..." "" "Ctrl+Shift+S";
    SaveTemplate "Save to my designs" "save-template" "";
    Import "Import..." "import" "Ctrl+I";
    Export "Export..." "export" "Ctrl+E";
    PrintFile "Print..." "print" "Ctrl+P";
    ProjectProps "Project properties..." "project" "";
    MaterialProps "Material..." "material" "";
    CloseProject "Close project" "close" "Ctrl+W";
    Quit "Exit" "" "Ctrl+Q";
    // Edit
    Undo "Undo" "undo" "Ctrl+Z";
    Redo "Redo" "redo" "Ctrl+Y";
    CutSel "Cut" "cut" "Ctrl+X";
    Copy "Copy" "copy" "Ctrl+C";
    Paste "Paste" "paste" "Ctrl+V";
    Delete "Delete" "delete" "Delete";
    SelectAll "Select all" "select" "Ctrl+A";
    SelectNone "Clear selection" "" "";
    SelectInvert "Invert selection" "" "";
    SelectConnected "Select connected" "connected" "Ctrl+Shift+A";
    FindObjects "Find objects" "search" "Ctrl+F";
    Properties "Object properties..." "properties" "Alt+Enter";
    // View
    ZoomIn "Zoom in" "zoom-in" "F2";
    ZoomOut "Zoom out" "zoom-out" "F3";
    ZoomFit "Zoom to fit" "zoom-fit" "F4";
    ZoomWindow "Zoom window" "zoom-window" "";
    ZoomSelected "Zoom to selection" "zoom-selected" "Shift+F4";
    ZoomPrevious "Previous zoom" "zoom-previous" "Alt+F5";
    Redraw "Refresh" "refresh" "F5";
    Pan "Pan" "pan" "";
    ToggleGrid "Grid" "grid" "F7";
    ToggleSnapGrid "Snap to grid" "" "Shift+F7";
    ToggleSnap "Snap to objects" "snap" "F8";
    ToggleAxes "Axes" "" "";
    TogglePoints "Control points" "points" "";
    ToggleDims "Component dimensions" "dims" "";
    ToggleGlue "Glue areas" "glue" "";
    ToggleSide "Rear side" "side" "";
    ToggleTables "Tables" "tables" "Ctrl+H";
    ToggleDark "Dark colours" "" "";
    ToggleSimple "Easy view" "" "";
    // Selection modes
    PickCrossing "Select touched objects" "select-crossing" "";
    PickInside "Select inside only" "select-inside" "";
    PickOutside "Select outside" "select-outside" "";
    PickLasso "Lasso" "select-lasso" "";
    Select "Select" "select" "";
    // Objects
    Point "Point" "point" "Ctrl+D P";
    Line "Line" "line" "Ctrl+D L";
    LineConnected "Connected lines" "line-connected" "Ctrl+D N";
    LineTangent "Tangent line" "line-tangent" "Ctrl+D T T";
    LineTangent2 "Line tangent to two arcs" "line-tangent2" "Ctrl+D T L";
    AxisLine "Axis" "axis" "Ctrl+D X";
    Arc3 "Arc by edges" "arc3" "Ctrl+D A 3";
    ArcHeight "Arc by begin, end and height" "arc-height" "Ctrl+D A H";
    ArcCenter "Arc by center" "arc-center" "Ctrl+D A C B";
    ArcTangent "Tangent arc" "arc-tangent" "Ctrl+D A T";
    Fillet "Fillet" "fillet" "Ctrl+D F";
    Chamfer "Chamfer" "chamfer" "Ctrl+D C H";
    Circle "Circle by center" "circle" "Ctrl+D C C";
    Circle2 "Circle by two points" "circle2" "Ctrl+D C 2";
    Circle3 "Circle by three points" "circle3" "Ctrl+D C 3";
    Ellipse "Ellipse" "ellipse" "Ctrl+D E E";
    EllipseArc "Elliptic arc" "ellipse-arc" "Ctrl+D E A";
    Parallel "Parallel line" "parallel" "Ctrl+D R L";
    Rectangle "Rectangle" "rectangle" "Ctrl+D R R";
    RectangleCenter "Rectangle by center" "rectangle-center" "Ctrl+D R C";
    Polygon "Polygon" "polygon" "Ctrl+D G";
    Spline "Spline" "spline" "Ctrl+D S";
    Contour "Contour around selection" "contour" "Ctrl+D O";
    Text "Text" "text" "Ctrl+D W";
    Hatch "Hatch" "hatch" "Ctrl+D H";
    Image "Image..." "image" "Ctrl+D I";
    Hole "Hole" "hole" "Ctrl+D K";
    EuroHole "Hanging hole" "euro-hole" "Ctrl+D U";
    Grain "Grain direction" "grain" "";
    Barcode "Barcode" "barcode" "";
    QrCode "QR code" "qr" "";
    Braille "Braille" "braille" "";
    Measure "Measure" "measure" "Ctrl+M E";
    // Transformations
    Translate "Translate" "translate" "Ctrl+T T";
    Rotate "Rotate" "rotate" "Ctrl+T R";
    Mirror "Mirror" "mirror" "Ctrl+T M";
    Scale "Scale" "scale" "Ctrl+T S";
    ArrayLinear "Rectangular array" "array" "Ctrl+T A";
    ArrayPolar "Polar array" "array-polar" "Ctrl+T P";
    Extend "Extend" "extend" "Ctrl+T E";
    Trim "Trim" "trim" "Ctrl+T I";
    Break "Break" "break" "Ctrl+T B";
    Corner "Join corner" "corner" "Ctrl+T C";
    Join "Join lines" "join" "Ctrl+T J";
    ChangeStyle "Change style" "change-style" "Ctrl+T Y";
    AlignLeft "Align left" "align-left" "Ctrl+T L 1";
    AlignCenterH "Align centers" "align-center-h" "Ctrl+T L 2";
    AlignRight "Align right" "align-right" "Ctrl+T L 3";
    AlignTop "Align top" "align-top" "Ctrl+T L 4";
    AlignCenterV "Align middles" "align-center-v" "Ctrl+T L 5";
    AlignBottom "Align bottom" "align-bottom" "Ctrl+T L 6";
    Explode "Break component into lines" "explode" "";
    // Dimensions
    DimLinear "Linear dimension" "dim-linear" "Ctrl+M L";
    DimAligned "Aligned dimension" "dim-aligned" "Ctrl+M A";
    DimRadius "Radius" "dim-radius" "Ctrl+M R";
    DimDiameter "Diameter" "dim-diameter" "Ctrl+M D";
    DimAngle "Angle" "dim-angle" "Ctrl+M N";
    DimAuto "Overall dimensions" "dim-auto" "Ctrl+M O";
    // Relations
    RelCoincident "Coincident" "rel-coincident" "Ctrl+R C";
    RelHorizontal "Horizontal" "rel-horizontal" "Ctrl+R H";
    RelVertical "Vertical" "rel-vertical" "Ctrl+R V";
    RelParallel "Parallel" "rel-parallel" "Ctrl+R P";
    RelPerpendicular "Perpendicular" "rel-perpendicular" "Ctrl+R N";
    RelEqual "Equal" "rel-equal" "Ctrl+R E";
    RelTangent "Tangent" "rel-tangent" "Ctrl+R T";
    RelConcentric "Concentric" "rel-concentric" "Ctrl+R O";
    RelFix "Fix in place" "rel-fix" "Ctrl+R F";
    RelLength "Length or radius" "rel-length" "Ctrl+R L";
    RelDistance "Distance" "rel-distance" "Ctrl+R D";
    RelAngle "Angle between lines" "dim-angle" "Ctrl+R A";
    // 3D
    New3D "New 3D drawing" "box3d" "Ctrl+3 N";
    ImportModel "Add 3D product..." "product" "";
    FoldPanel "Fold" "fold" "";
    SetBase "Set base panel" "base" "";
    AutoPhases "Generate folding steps" "phase" "";
    Measure3D "Measure in 3D" "measure" "";
    ViewIso "Isometric" "view-iso" "";
    ViewFront "Front" "view-front" "";
    ViewBack "Back" "view-back" "";
    ViewTop "Top" "view-top" "";
    ViewBottom "Bottom" "view-bottom" "";
    ViewLeft "Left" "view-left" "";
    ViewRight "Right" "view-right" "";
    ShadeSolid "Solid" "shade-solid" "";
    ShadeWired "Solid wired" "shade-wired" "";
    ShadeTransparent "Transparent" "shade-transparent" "";
    ShadeWire "Wireframe" "shade-wire" "";
    ShowImages "Show images" "images" "";
    Perspective "Perspective" "perspective" "";
    ToStart "To the start" "start" "";
    StepBack "Step back" "back-step" "";
    PlayBack "Play backwards" "reverse" "";
    Play "Play" "play" "";
    PauseAnim "Pause" "pause" "";
    StepAhead "Step forward" "step" "";
    ToEnd "To the end" "end" "";
    ExportVideo "Export animation..." "video" "";
    ClientPicture "Picture for the client..." "image" "";
    AddPart "Another box or part..." "library" "";
    // Layout
    NewLayout "New layout..." "layout" "Ctrl+L N";
    AutoLayout "Automatic layout..." "layout-auto" "Ctrl+L A";
    NestLayout "Nesting..." "nest" "Ctrl+L E";
    PlanRun "Plan a run..." "plan" "Ctrl+L R";
    TurnPlaced "Turn 180 degrees" "turn-180" "";
    // Die making
    NewDieboard "New dieboard" "dieboard" "Ctrl+B N";
    BridgeTool "Add or remove bridges" "bridge" "";
    NickTool "Add or remove nicks" "nick" "";
    NewStripping "New stripping dies" "strip" "";
    NewVarnish "New varnish plate" "varnish" "";
    NewCounterplate "New counterplate" "counterplate" "";
    // CAM
    NewCam "New tool path" "cam" "";
    ExportNc "Generate NC file..." "path" "Ctrl+G N";
    // Print
    NewPrint "New print drawing" "page" "";
    ExportPdf "Export PDF..." "pdf" "";
    // Tools
    CheckDesign "Check design" "inspect" "Ctrl+Shift+C";
    ComponentEditor "Component editor..." "components" "";
    CostCalc "Cost estimator" "cost" "";
    Preferences "Preferences..." "settings" "Ctrl+G O";
    Guide "Guide" "help" "F1";
    Shortcuts "Keyboard shortcuts" "" "";
    News "What's new" "" "";
    About "About" "" "";
}

impl Cmd {
    /// The label without the dots that say a window follows.
    pub fn name(self) -> &'static str {
        self.label().trim_end_matches("...")
    }

    /// One sentence on what it does, for tooltips.
    pub fn about(self) -> &'static str {
        match self {
            Cmd::New => "Starts a box from a resizable design, a file or an empty drawing.",
            Cmd::Library => "Shows every ready design with its flat drawing and sizes.",
            Cmd::Open => "Opens a project or an imported format.",
            Cmd::Save => "Saves the whole project in one file.",
            Cmd::SaveTemplate => "Keeps this box as a resizable design of your own.",
            Cmd::PrintFile => "Prints the open drawing.",
            Cmd::Export => "Writes the open drawing for another program or a machine.",
            Cmd::Redraw => "Works everything out again.",
            Cmd::ZoomFit => "Shows the whole drawing.",
            Cmd::ZoomSelected => "Shows only what is selected.",
            Cmd::ZoomPrevious => "Goes back to the view before.",
            Cmd::ToggleTables => "Shows or hides the tables on the right.",
            Cmd::ToggleSimple => "Five steps with only what they need.",
            Cmd::ToggleSnap => "Clicks catch ends, middles, centers and crossings.",
            Cmd::Undo => "Takes back the last change.",
            Cmd::Redo => "Does the last change again.",
            Cmd::PickCrossing => "Areas select everything they touch.",
            Cmd::PickInside => "Areas select only what is fully inside.",
            Cmd::PickOutside => "Areas select what is outside.",
            Cmd::PickLasso => "Draw a free outline around the objects.",
            Cmd::Contour => "Draws a line around the selected objects at a distance.",
            Cmd::Image => "Puts a picture on the box. It shows in 3D too.",
            Cmd::Text => "Writes a text. Arabic works too.",
            Cmd::Barcode => "Adds an EAN barcode.",
            Cmd::QrCode => "Adds a QR code.",
            Cmd::Braille => "Adds a text in braille, in English or Arabic letters.",
            Cmd::Hole => "Cuts a round hole.",
            Cmd::EuroHole => "Cuts the standard hole for a shop hook.",
            Cmd::Grain => "Marks the direction of the grain or flute.",
            Cmd::Measure => "Measures between two points.",
            Cmd::Join => "Makes one line of selected lines that continue each other.",
            Cmd::AlignLeft | Cmd::AlignCenterH | Cmd::AlignRight | Cmd::AlignTop | Cmd::AlignCenterV | Cmd::AlignBottom => {
                "Lines the selected objects up with the last one picked."
            }
            Cmd::Explode => "Turns components into plain lines. They stop following the parameters.",
            Cmd::DimAuto => "Adds the overall width and height.",
            Cmd::FindObjects => "Counts and measures lines by style and length, and selects them.",
            Cmd::ToggleGlue => "Shows where glue goes and what it sticks to, on the flat box and in 3D.",
            Cmd::ToggleDims => "Shows or hides the dimensions of components.",
            Cmd::RelCoincident => "Two ends stay on the same point.",
            Cmd::RelHorizontal => "The selected lines stay horizontal.",
            Cmd::RelVertical => "The selected lines stay vertical.",
            Cmd::RelParallel => "Two lines keep the same direction.",
            Cmd::RelPerpendicular => "Two lines stay at 90 degrees.",
            Cmd::RelEqual => "Two objects keep the same length or radius.",
            Cmd::RelTangent => "A line and an arc keep touching smoothly.",
            Cmd::RelConcentric => "Two arcs keep the same center.",
            Cmd::RelFix => "The object can't move.",
            Cmd::RelLength => "Ties a length or radius to a value or parameter.",
            Cmd::RelDistance => "Ties a distance to a value or parameter.",
            Cmd::RelAngle => "Ties the angle between two lines to a value or parameter.",
            Cmd::ImportModel => "Puts a 3D model of the product in the box. Opens STEP, IGES, STL, OBJ, GLB, PLY and 3MF.",
            Cmd::New3D => "Folds the flat drawing in 3D.",
            Cmd::ExportVideo => "Saves the folding as a moving picture.",
            Cmd::ClientPicture => "Shows the box in a photo studio, with real light and shadows.",
            Cmd::AddPart => "Puts a tray, a divider or whole boxes in this box, on it or beside it.",
            Cmd::AutoPhases => "Makes the folding order from the creases again.",
            Cmd::ViewIso | Cmd::ViewFront | Cmd::ViewBack | Cmd::ViewTop | Cmd::ViewBottom | Cmd::ViewLeft | Cmd::ViewRight => "Turns the model to this side.",
            Cmd::Perspective => "Far things look smaller. Off keeps edges parallel.",
            Cmd::ShowImages => "Shows the artwork on the box.",
            Cmd::ShadeSolid => "Shows faces only.",
            Cmd::ShadeWired => "Shows faces with their edges.",
            Cmd::ShadeTransparent => "Lets you see inside the box.",
            Cmd::ShadeWire => "Shows edges only.",
            Cmd::ToStart => "Back to the flat box.",
            Cmd::StepBack => "One folding step back.",
            Cmd::PlayBack => "Unfolds the box.",
            Cmd::Play => "Folds the box step by step.",
            Cmd::PauseAnim => "Stops where it is.",
            Cmd::StepAhead => "One folding step forward.",
            Cmd::ToEnd => "To the finished box.",
            Cmd::NewLayout => "Repeats the box on a sheet in rows.",
            Cmd::AutoLayout => "Tries every sheet and pattern and puts the least waste first.",
            Cmd::NestLayout => "Fits different boxes freely on one sheet.",
            Cmd::PlanRun => "Puts several boxes on shared sheets and compares what every way costs.",
            Cmd::TurnPlaced => "Turns the selected blanks upside down.",
            Cmd::Delete => "Removes what is selected.",
            Cmd::CostCalc => "Shows what the job costs.",
            Cmd::NewDieboard => "Makes the dieboard with rules, bridges and rubber.",
            Cmd::NewStripping => "Makes the upper and lower stripping boards.",
            Cmd::NewVarnish => "Shows where varnish goes, and keeps glued places free.",
            Cmd::NewCounterplate => "Makes the counterplate with its crease channels.",
            Cmd::NewCam => "Plans the way of the knife or laser.",
            Cmd::ExportNc => "Writes the tool path as HPGL or G-code.",
            Cmd::NewPrint => "Puts the drawing on paper with a title block and sizes.",
            Cmd::ExportPdf => "Saves the open drawing as a PDF.",
            c => c.tool().map_or("", |t| t.hint(0)),
        }
    }

    /// Commands that switch to a drawing tool.
    pub fn tool(self) -> Option<Tool> {
        Some(match self {
            Cmd::Select => Tool::Select,
            Cmd::Pan => Tool::Pan,
            Cmd::ZoomWindow => Tool::ZoomWindow,
            Cmd::Point => Tool::Point,
            Cmd::Line => Tool::Line,
            Cmd::LineConnected => Tool::LineConnected,
            Cmd::LineTangent => Tool::LineTangent,
            Cmd::LineTangent2 => Tool::LineTangent2,
            Cmd::AxisLine => Tool::AxisLine,
            Cmd::Arc3 => Tool::Arc3,
            Cmd::ArcHeight => Tool::ArcHeight,
            Cmd::ArcCenter => Tool::ArcCenter,
            Cmd::ArcTangent => Tool::ArcTangent,
            Cmd::Fillet => Tool::Fillet,
            Cmd::Chamfer => Tool::Chamfer,
            Cmd::Circle => Tool::Circle,
            Cmd::Circle2 => Tool::Circle2,
            Cmd::Circle3 => Tool::Circle3,
            Cmd::Ellipse => Tool::Ellipse,
            Cmd::EllipseArc => Tool::EllipseArc,
            Cmd::Parallel => Tool::Parallel,
            Cmd::Rectangle => Tool::Rectangle,
            Cmd::RectangleCenter => Tool::RectangleCenter,
            Cmd::Polygon => Tool::Polygon,
            Cmd::Spline => Tool::Spline,
            Cmd::Text => Tool::Text,
            Cmd::Hatch => Tool::Hatch,
            Cmd::Hole => Tool::Hole,
            Cmd::EuroHole => Tool::EuroHole,
            Cmd::Grain => Tool::Grain,
            Cmd::Barcode => Tool::Barcode,
            Cmd::QrCode => Tool::QrCode,
            Cmd::Braille => Tool::Braille,
            Cmd::Measure => Tool::Measure,
            Cmd::Translate => Tool::Translate,
            Cmd::Rotate => Tool::Rotate,
            Cmd::Mirror => Tool::Mirror,
            Cmd::Scale => Tool::Scale,
            Cmd::ArrayLinear => Tool::ArrayLinear,
            Cmd::ArrayPolar => Tool::ArrayPolar,
            Cmd::Extend => Tool::Extend,
            Cmd::Trim => Tool::Trim,
            Cmd::Break => Tool::Break,
            Cmd::Corner => Tool::Corner,
            Cmd::ChangeStyle => Tool::ChangeStyle,
            Cmd::DimLinear => Tool::DimLinear,
            Cmd::DimAligned => Tool::DimAligned,
            Cmd::DimRadius => Tool::DimRadius,
            Cmd::DimDiameter => Tool::DimDiameter,
            Cmd::DimAngle => Tool::DimAngle,
            Cmd::FoldPanel => Tool::Fold,
            Cmd::SetBase => Tool::Base,
            Cmd::Measure3D => Tool::Measure3D,
            Cmd::BridgeTool => Tool::Bridge,
            Cmd::NickTool => Tool::Nick,
            _ => return None,
        })
    }
}

/// Whether to show and use the keys of a Mac. TAYYA_MAC shows them elsewhere too, for trying out.
pub fn is_mac() -> bool {
    static MAC: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *MAC.get_or_init(|| cfg!(target_os = "macos") || (cfg!(debug_assertions) && std::env::var_os("TAYYA_MAC").is_some()))
}

/// Keys the way a Mac writes them: "Ctrl+Shift+S" is ⇧⌘S.
pub fn mac_keys(text: &str) -> String {
    let (first, rest) = text.split_once(' ').map_or((text, ""), |(a, b)| (a, b));
    let has = |k: &str| first.split('+').any(|p| p == k);
    let mut out = String::new();
    for (k, sign) in [("Alt", "⌥"), ("Shift", "⇧"), ("Ctrl", "⌘")] {
        if has(k) {
            out += sign;
        }
    }
    let key = first.split('+').find(|p| !matches!(*p, "Alt" | "Shift" | "Ctrl")).unwrap_or_default();
    out += match key {
        "Delete" => "⌫",
        "Enter" => "↩",
        k => k,
    };
    if !rest.is_empty() {
        out += " ";
        out += rest;
    }
    out
}

/// Keys of a shortcut, read from its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    /// Pressed one after the other while Ctrl stays down.
    pub list: Vec<String>,
}

impl Cmd {
    /// The keys that a new user gets. A Mac has its own habits for some of them.
    pub fn usual_keys(self) -> &'static str {
        match self {
            Cmd::Redo if is_mac() => "Ctrl+Shift+Z",
            Cmd::ZoomFit if is_mac() => "Ctrl+0",
            Cmd::ZoomIn if is_mac() => "Ctrl+=",
            Cmd::ZoomOut if is_mac() => "Ctrl+-",
            Cmd::Preferences if is_mac() => "Ctrl+,",
            _ => self.default_keys(),
        }
    }
}

impl Keys {
    pub fn parse(text: &str) -> Option<Keys> {
        let mut k = Keys { ctrl: false, shift: false, alt: false, list: vec![] };
        let mut parts = text.split_whitespace();
        for w in parts.next()?.split('+') {
            match w {
                "Ctrl" | "Cmd" => k.ctrl = true,
                "Shift" => k.shift = true,
                "Alt" => k.alt = true,
                "" => return None,
                key => k.list.push(key.to_string()),
            }
        }
        k.list.extend(parts.map(String::from));
        (!k.list.is_empty()).then_some(k)
    }
    /// The way it is shown in menus.
    pub fn show(text: &str) -> String {
        if is_mac() {
            mac_keys(text)
        } else {
            text.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_of_a_mac() {
        for (from, to) in [("Ctrl+S", "⌘S"), ("Ctrl+Shift+S", "⇧⌘S"), ("Ctrl+D L", "⌘D L"), ("Alt+Enter", "⌥↩"), ("Delete", "⌫"), ("F4", "F4")] {
            assert_eq!(mac_keys(from), to);
        }
    }

    #[test]
    fn every_icon_exists_and_shortcuts_dont_clash() {
        let mut seen: Vec<(Keys, Cmd)> = vec![];
        for c in Cmd::ALL {
            assert!(c.icon().is_empty() || crate::icons::exists(c.icon()), "{:?} has no icon {}", c, c.icon());
            if c.default_keys().is_empty() {
                continue;
            }
            assert!(Keys::parse(c.usual_keys()).is_some());
            let k = Keys::parse(c.default_keys()).unwrap();
            for (o, d) in &seen {
                let same_start = o.ctrl == k.ctrl && o.shift == k.shift && o.alt == k.alt && (o.list.starts_with(&k.list) || k.list.starts_with(&o.list));
                assert!(!same_start, "{c:?} and {d:?} share a shortcut");
            }
            seen.push((k, *c));
        }
    }
}
