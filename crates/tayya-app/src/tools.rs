//! Drawing tools: what each one asks for, how typed values hold the mouse, and what comes out.
//! The preview and the finished object are made by the same function, so they always match.

use tayya_geom::{arc_from_three_points, pt, region::rect_curves, Curve, P2};
use tayya_model::{edit, expr::show, Anchor, Code, CodeKind, Dim, DimKind, Geom, ObjId, Snap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Select,
    Pan,
    ZoomWindow,
    Point,
    Line,
    LineConnected,
    LineTangent,
    LineTangent2,
    AxisLine,
    Arc3,
    ArcHeight,
    ArcCenter,
    ArcTangent,
    Fillet,
    Chamfer,
    Circle,
    Circle2,
    Circle3,
    Ellipse,
    EllipseArc,
    Parallel,
    Rectangle,
    RectangleCenter,
    Polygon,
    Spline,
    Text,
    Hatch,
    Hole,
    EuroHole,
    Grain,
    Barcode,
    QrCode,
    Braille,
    PlaceImage,
    PasteAt,
    Measure,
    Translate,
    Rotate,
    Mirror,
    Scale,
    ArrayLinear,
    ArrayPolar,
    Extend,
    Trim,
    Break,
    Corner,
    ChangeStyle,
    DimLinear,
    DimAligned,
    DimRadius,
    DimDiameter,
    DimAngle,
    /// Puts a component on the drawing, one control point at a time.
    Component,
    Fold,
    Base,
    Measure3D,
    Bridge,
    Nick,
}

/// One click: the place, and the object that was caught there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub p: P2,
    pub on: Option<(ObjId, f64)>,
    pub snap: Snap,
}

impl Pick {
    pub fn at(p: P2) -> Pick {
        Pick { p, on: None, snap: Snap::Free }
    }
    pub fn anchor(&self) -> Anchor {
        // Only ends, middles and centres are worth following.
        Anchor { p: self.p, on: self.on.filter(|_| matches!(self.snap, Snap::End | Snap::Middle | Snap::OnLine)) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Follows the mouse until a value is typed.
    Live,
    /// Keeps its value from one use to the next.
    Setting,
    Text,
    Toggle,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub key: &'static str,
    pub kind: Kind,
    pub text: String,
    /// The person typed it, so the mouse no longer changes it.
    pub locked: bool,
    pub value: Option<f64>,
}

impl Field {
    pub fn on(&self) -> bool {
        self.text == "1"
    }
}

/// How a tool gets what it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    /// This many places.
    Points(usize),
    /// Places until Enter or a double click.
    Many,
    /// A place on each of this many objects.
    Objects(usize),
    /// First a selection, then this many places.
    Selection(usize),
    /// Has its own rules.
    Own,
}

impl Tool {
    pub fn needs(self) -> Needs {
        use Tool::*;
        match self {
            Point | Text | Hole | EuroHole | Grain | Barcode | QrCode | Braille | PlaceImage | Hatch | PasteAt => Needs::Points(1),
            Line | LineConnected | AxisLine | Circle | Circle2 | Rectangle | RectangleCenter | Polygon | ArcTangent | Measure => Needs::Points(2),
            Arc3 | ArcHeight | ArcCenter | Circle3 | Ellipse | DimLinear | DimAligned => Needs::Points(3),
            EllipseArc => Needs::Points(5),
            Spline => Needs::Many,
            Fillet | Chamfer | Corner | LineTangent2 => Needs::Objects(2),
            Extend | Trim | Break | ChangeStyle => Needs::Objects(1),
            Translate | Mirror => Needs::Selection(2),
            Rotate | Scale => Needs::Selection(3),
            ArrayPolar => Needs::Selection(1),
            ArrayLinear => Needs::Selection(0),
            LineTangent | Parallel | DimRadius | DimDiameter | DimAngle => Needs::Own,
            Select | Pan | ZoomWindow | Component | Fold | Base | Measure3D | Bridge | Nick => Needs::Own,
        }
    }

    pub fn is_3d(self) -> bool {
        matches!(self, Tool::Fold | Tool::Base | Tool::Measure3D)
    }
    /// Value boxes for the next click.
    pub fn fields(self, picks: usize) -> &'static [(&'static str, Kind, &'static str)] {
        use Kind::*;
        const XY: &[(&str, Kind, &str)] = &[("X", Live, ""), ("Y", Live, "")];
        const TO: &[(&str, Kind, &str)] = &[("dX", Live, ""), ("dY", Live, ""), ("Length", Live, ""), ("Angle", Live, "")];
        match (self, picks) {
            (Tool::Line | Tool::LineConnected | Tool::AxisLine | Tool::Measure | Tool::ArcTangent, 1) => TO,
            (Tool::Arc3 | Tool::ArcHeight, 1) => TO,
            (Tool::ArcHeight, 2) => &[("Height", Live, "")],
            (Tool::ArcCenter, 1) => &[("Radius", Live, ""), ("Angle", Live, "")],
            (Tool::ArcCenter, 2) => &[("Sweep", Live, "")],
            (Tool::Circle, 1) => &[("Radius", Live, "")],
            (Tool::Circle2, 1) => &[("Diameter", Live, ""), ("Angle", Live, "")],
            (Tool::Ellipse | Tool::EllipseArc, 1) => &[("Radius X", Live, ""), ("Angle", Live, "")],
            (Tool::Ellipse | Tool::EllipseArc, 2) => &[("Radius Y", Live, "")],
            (Tool::Rectangle | Tool::RectangleCenter, 1) => &[("Width", Live, ""), ("Height", Live, "")],
            (Tool::Polygon, 0) => &[("Sides", Setting, "6"), ("X", Live, ""), ("Y", Live, "")],
            (Tool::Polygon, _) => &[("Sides", Setting, "6"), ("Radius", Live, ""), ("Angle", Live, "")],
            (Tool::Fillet, _) => &[("Radius", Setting, "5")],
            (Tool::Chamfer, _) => &[("Distance 1", Setting, "5"), ("Distance 2", Setting, "5")],
            (Tool::Parallel, _) => &[("Distance", Live, ""), ("Whole contour", Toggle, "0")],
            (Tool::Hole, _) => &[("Diameter", Setting, "6"), ("X", Live, ""), ("Y", Live, "")],
            (Tool::EuroHole, _) => &[("Width", Setting, "32"), ("Height", Setting, "10"), ("X", Live, ""), ("Y", Live, "")],
            (Tool::Text, _) => &[("Text", Text, "Text"), ("Height", Setting, "5"), ("Angle", Setting, "0")],
            (Tool::Barcode, _) => &[("Number", Text, "622300000001"), ("Width", Setting, "35")],
            (Tool::QrCode, _) => &[("Content", Text, "https://"), ("Size", Setting, "20")],
            (Tool::Braille, _) => &[("Text", Text, "Text")],
            (Tool::Hatch, _) => &[("Spacing", Setting, "3"), ("Angle", Setting, "45")],
            (Tool::PlaceImage, _) => &[("Width", Setting, "50"), ("Back side", Toggle, "0")],
            (Tool::Grain, _) => &[("Length", Setting, "30")],
            (Tool::Translate, 0) => &[("Copy", Toggle, "0"), ("Copies", Setting, "1"), ("X", Live, ""), ("Y", Live, "")],
            (Tool::Translate, _) => {
                &[("Copy", Toggle, "0"), ("Copies", Setting, "1"), ("dX", Live, ""), ("dY", Live, ""), ("Length", Live, ""), ("Angle", Live, "")]
            }
            (Tool::Rotate, 0) => &[("Copy", Toggle, "0"), ("Copies", Setting, "1"), ("X", Live, ""), ("Y", Live, "")],
            (Tool::Rotate, _) => &[("Copy", Toggle, "0"), ("Copies", Setting, "1"), ("Rotation", Live, "")],
            (Tool::Mirror, _) => &[("Copy", Toggle, "1")],
            (Tool::Scale, 0) => &[("Copy", Toggle, "0"), ("X", Live, ""), ("Y", Live, "")],
            (Tool::Scale, _) => &[("Copy", Toggle, "0"), ("Factor", Live, "")],
            (Tool::ArrayLinear, _) => &[("Columns", Setting, "3"), ("Rows", Setting, "2"), ("dX", Setting, "50"), ("dY", Setting, "50")],
            (Tool::ArrayPolar, _) => &[("Number", Setting, "6"), ("Total angle", Setting, "360"), ("Turn copies", Toggle, "1")],
            (Tool::Extend, _) => &[("By length", Setting, "")],
            (Tool::DimLinear | Tool::DimAligned | Tool::DimRadius | Tool::DimDiameter | Tool::DimAngle, _) => &[("Label", Text, "")],
            (Tool::Component, 0) => &[("Mirror", Toggle, "0"), ("X", Live, ""), ("Y", Live, "")],
            (Tool::Component, _) => &[("Mirror", Toggle, "0")],
            (t, _) if matches!(t.needs(), Needs::Points(_) | Needs::Many) => XY,
            _ => &[],
        }
    }

    /// What to do next, for the status bar.
    pub fn hint(self, picks: usize) -> &'static str {
        use Tool::*;
        match (self, picks) {
            (Select, _) => "Click an object to select it. Hold Ctrl to select several. Drag to select an area.",
            (Pan, _) => "Drag to move the view.",
            (ZoomWindow, _) => "Drag around the area to see.",
            (Point | Hole | EuroHole | Text | Barcode | QrCode | Braille | Grain | PlaceImage | PasteAt, _) => {
                "Click the place, or type X and Y and press Enter."
            }
            (Line | LineConnected | AxisLine | Measure, 0) => "Click the first point.",
            (LineConnected, _) => "Click the next point. Esc ends the lines. Hold Shift to keep to 15 degrees.",
            (Line | AxisLine | Measure, _) => "Click the second point, or type a length. Hold Shift to keep to 15 degrees.",
            (LineTangent, 0) => "Click the point where the line starts.",
            (LineTangent, _) => "Click the arc or circle to touch.",
            (LineTangent2, _) => "Click two arcs or circles.",
            (Arc3 | ArcHeight, 0) => "Click where the arc begins.",
            (Arc3 | ArcHeight, 1) => "Click where the arc ends.",
            (Arc3, _) => "Click a point on the arc.",
            (ArcHeight, _) => "Move to set the height, then click.",
            (ArcCenter, 0) | (Circle, 0) | (Ellipse | EllipseArc, 0) | (Polygon, 0) | (RectangleCenter, 0) => "Click the center.",
            (ArcCenter, 1) => "Click where the arc begins.",
            (ArcCenter, _) => "Click where the arc ends.",
            (ArcTangent, 0) => "Click the end of a line or arc to continue from.",
            (ArcTangent, _) => "Click where the arc ends.",
            (Circle, _) => "Click a point on the circle, or type the radius.",
            (Circle2 | Circle3, _) => "Click points on the circle.",
            (Ellipse | EllipseArc, 1) => "Click the end of the first axis.",
            (Ellipse, _) | (EllipseArc, 2) => "Click the end of the second axis.",
            (EllipseArc, _) => "Click where the arc begins and ends.",
            (Polygon, _) => "Click a corner.",
            (Rectangle, 0) => "Click the first corner.",
            (Rectangle | RectangleCenter, _) => "Click the opposite corner, or type the size.",
            (Spline, _) => "Click the points of the curve. Enter finishes it.",
            (Hatch, _) => "Click inside a closed area.",
            (Fillet | Chamfer | Corner, _) => "Click the two objects that meet at the corner.",
            (Parallel, 0) => "Click the object to repeat.",
            (Parallel, _) => "Move to the side, or type the distance, then click.",
            (Translate, 0) => "Click a base point.",
            (Translate, _) => "Click the new place, or type the distances.",
            (Rotate, 0) => "Click the center of rotation.",
            (Rotate, 1) => "Click a reference direction, or type the angle.",
            (Rotate, _) => "Click the new direction.",
            (Mirror, _) => "Click two points of the mirror line.",
            (Scale, 0) => "Click the point that stays in place.",
            (Scale, 1) => "Click a reference distance, or type the factor.",
            (Scale, _) => "Click the new distance.",
            (ArrayLinear, _) => "Set the numbers and distances, then press Enter.",
            (ArrayPolar, _) => "Click the center of the array.",
            (Extend, _) => "Click near the end to extend. It goes to the next object, or by the typed length.",
            (Trim, _) => "Click the part to remove.",
            (Break, _) => "Click the place to break the object.",
            (ChangeStyle, _) => "Click objects to give them the current style.",
            (DimLinear | DimAligned, 0 | 1) => "Click the two points to measure.",
            (DimRadius | DimDiameter, 0) => "Click an arc or circle.",
            (DimAngle, 0 | 1) => "Click two lines.",
            (DimLinear | DimAligned | DimRadius | DimDiameter | DimAngle, _) => "Click the place of the dimension.",
            (Component, _) => "Click the control points one by one. Tab mirrors the component. Esc leaves.",
            (Fold, _) => "Click a panel, then set its angle in the bar above.",
            (Base, _) => "Click the panel that stays still.",
            (Measure3D, _) => "Click two corners of the model.",
            (Bridge, _) => "Click a rule to add a bridge. Click a bridge to remove it.",
            (Nick, _) => "Click a cutting rule to add a nick. Click a nick to remove it.",
        }
    }
}

/// The running tool: clicks so far and the values in the bar.
#[derive(Clone, Debug)]
pub struct ToolState {
    pub tool: Tool,
    pub picks: Vec<Pick>,
    pub fields: Vec<Field>,
    memory: Vec<(Tool, &'static str, String)>,
    /// The bar should put the cursor in this box.
    pub focus: Option<usize>,
}

impl Default for ToolState {
    fn default() -> Self {
        ToolState { tool: Tool::Select, picks: vec![], fields: vec![], memory: vec![], focus: None }
    }
}

impl ToolState {
    pub fn start(&mut self, tool: Tool) {
        self.keep_settings();
        self.tool = tool;
        self.picks.clear();
        self.load_fields();
    }
    pub fn push(&mut self, p: Pick) {
        self.picks.push(p);
        self.keep_settings();
        self.load_fields();
    }
    /// Starts the same tool again.
    pub fn again(&mut self) {
        self.start(self.tool);
    }
    fn keep_settings(&mut self) {
        for f in self.fields.iter().filter(|f| f.kind != Kind::Live) {
            self.memory.retain(|m| m.0 != self.tool || m.1 != f.key);
            self.memory.push((self.tool, f.key, f.text.clone()));
        }
    }
    fn load_fields(&mut self) {
        self.fields = self
            .tool
            .fields(self.picks.len())
            .iter()
            .map(|(key, kind, start)| {
                let text = self.memory.iter().find(|m| m.0 == self.tool && m.1 == *key).map_or(start.to_string(), |m| m.2.clone());
                Field { key, kind: *kind, value: text.parse().ok(), text, locked: false }
            })
            .collect();
        // Tools that write something are ready for typing at once.
        self.focus = self.fields.iter().position(|f| f.kind == Kind::Text && self.picks.is_empty() && !matches!(f.key, "Label"));
    }
    pub fn field(&self, key: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.key == key)
    }
    pub fn num(&self, key: &str) -> Option<f64> {
        self.field(key)?.value
    }
    pub fn text(&self, key: &str) -> &str {
        self.field(key).map_or("", |f| f.text.as_str())
    }
    pub fn is_on(&self, key: &str) -> bool {
        self.field(key).is_some_and(Field::on)
    }
    pub fn set(&mut self, key: &str, v: f64) {
        if let Some(f) = self.fields.iter_mut().find(|f| f.key == key) {
            (f.text, f.value) = (show(v, 2), Some(v));
        }
    }
    pub fn toggle(&mut self, key: &str) {
        if let Some(f) = self.fields.iter_mut().find(|f| f.key == key) {
            f.text = if f.on() { "0".into() } else { "1".into() };
        }
    }
    fn locked(&self, key: &str) -> Option<f64> {
        self.field(key).filter(|f| f.locked).and_then(|f| f.value)
    }
    pub fn any_locked(&self) -> bool {
        self.fields.iter().any(|f| f.locked && f.value.is_some())
    }

    /// Moves the mouse point so that it obeys the typed values, and Shift.
    pub fn hold(&self, mut p: P2, straight: bool) -> P2 {
        let Some(from) = self.reference() else {
            return pt(self.locked("X").unwrap_or(p.x), self.locked("Y").unwrap_or(p.y));
        };
        let mut d = p - from;
        if straight && d.len() > 0.0 {
            let step = 15f64.to_radians();
            let a = (d.angle() / step).round() * step;
            d = P2::polar(d.dot(P2::polar(1.0, a)), a);
        }
        if let Some(a) = self.locked("Angle") {
            let u = P2::polar(1.0, a.to_radians());
            d = u * d.dot(u).abs().max(1e-9);
        }
        if let Some(l) = self.locked("Length").or(self.locked("Radius")).or(self.locked("Diameter")).or(self.locked("Radius X")) {
            d = if d.len() < 1e-9 { pt(l, 0.0) } else { d.unit() * l };
        }
        let sign = |v: f64| if v < 0.0 { -1.0 } else { 1.0 };
        let half = if self.tool == Tool::RectangleCenter { 0.5 } else { 1.0 };
        if let Some(w) = self.locked("Width") {
            d.x = w * half * sign(d.x);
        }
        if let Some(h) = self.locked("Height").filter(|_| self.tool != Tool::ArcHeight) {
            d.y = h * half * sign(d.y);
        }
        if let Some(x) = self.locked("dX") {
            d.x = x;
        }
        if let Some(y) = self.locked("dY") {
            d.y = y;
        }
        p = from + d;
        match (self.tool, self.picks.as_slice()) {
            (Tool::ArcHeight, [a, b]) => {
                let (m, n) = (a.p.lerp(b.p, 0.5), (b.p - a.p).unit().left());
                let h = (p - m).dot(n);
                m + n * self.locked("Height").map_or(h, |v| v.abs() * sign(h))
            }
            (Tool::ArcCenter, [c, s]) => {
                let r = s.p.dist(c.p);
                let a0 = (s.p - c.p).angle();
                match self.locked("Sweep") {
                    Some(sw) => c.p + P2::polar(r, a0 + sw.to_radians()),
                    None => c.p + (p - c.p).unit() * r,
                }
            }
            (Tool::Ellipse | Tool::EllipseArc, [c, x]) => {
                let n = (x.p - c.p).unit().left();
                let h = (p - c.p).dot(n);
                c.p + n * self.locked("Radius Y").map_or(h, |v| v * sign(h))
            }
            _ => p,
        }
    }

    /// Point that the next one is measured from.
    fn reference(&self) -> Option<P2> {
        match (self.tool, self.picks.as_slice()) {
            (_, []) => None,
            (Tool::ArcHeight | Tool::Arc3, [a, _]) => Some(a.p),
            (Tool::Rotate | Tool::Scale | Tool::ArcCenter | Tool::Ellipse | Tool::EllipseArc | Tool::Polygon, [c, ..]) => Some(c.p),
            (_, [.., l]) => Some(l.p),
        }
    }

    /// Shows the values that belong to the current mouse point.
    pub fn follow(&mut self, p: P2) {
        let from = self.reference().unwrap_or_default();
        let d = p - from;
        let picks = self.picks.clone();
        let tool = self.tool;
        let half = if tool == Tool::RectangleCenter { 2.0 } else { 1.0 };
        for f in self.fields.iter_mut().filter(|f| f.kind == Kind::Live && !f.locked) {
            let v = match f.key {
                "X" => p.x,
                "Y" => p.y,
                "dX" => d.x,
                "dY" => d.y,
                "Length" | "Radius" | "Diameter" | "Radius X" => d.len(),
                "Radius Y" => d.len(),
                "Angle" => d.angle().to_degrees(),
                "Width" => d.x.abs() * half,
                "Height" if tool == Tool::ArcHeight && picks.len() == 2 => p.dist(picks[0].p.lerp(picks[1].p, 0.5)),
                "Height" => d.y.abs() * half,
                "Sweep" if picks.len() == 2 => ((p - picks[0].p).angle() - (picks[1].p - picks[0].p).angle()).to_degrees().rem_euclid(360.0),
                "Rotation" if picks.len() == 2 => ((p - picks[0].p).angle() - (picks[1].p - picks[0].p).angle()).to_degrees(),
                "Factor" if picks.len() == 2 => d.len() / picks[1].p.dist(picks[0].p).max(1e-9),
                "Rotation" => 0.0,
                "Factor" => 1.0,
                // Set by the tool itself.
                _ => continue,
            };
            f.value = Some(v);
            f.text = show(v, 2);
        }
    }
    pub fn set_live(&mut self, key: &str, v: f64) {
        if let Some(f) = self.fields.iter_mut().find(|f| f.key == key && !f.locked) {
            f.value = Some(v);
            f.text = show(v, 2);
        }
    }
}

fn code(kind: CodeKind, at: P2, size: f64, data: &str) -> Vec<Geom> {
    vec![Geom::Code(Code { kind, at, size, data: data.into(), angle: 0.0 })]
}

/// Shape made by the clicks so far plus the mouse. Used for the preview and for the result.
pub fn shape(s: &ToolState, p: &[P2], start_dir: Option<P2>) -> Vec<Geom> {
    let lines = |v: Vec<Curve>| v.into_iter().map(Geom::Curve).collect::<Vec<_>>();
    let ok = |c: Option<Curve>| lines(c.into_iter().filter(|c| c.len() > 1e-6).collect());
    match (s.tool, p) {
        (Tool::Point, [a]) => vec![Geom::Point(*a)],
        (Tool::Line | Tool::LineConnected | Tool::AxisLine | Tool::Measure, [a, b]) => ok(Some(Curve::line(*a, *b))),
        (Tool::Arc3 | Tool::ArcHeight | Tool::ArcCenter, [a, b]) => ok(Some(Curve::line(*a, *b))),
        (Tool::Arc3, [a, b, c]) | (Tool::ArcHeight, [a, b, c]) => ok(arc_from_three_points(*a, *c, *b)),
        (Tool::ArcCenter, [c, a, b]) => {
            // The sweep box can ask for a turn to the right.
            let ccw = s.num("Sweep").is_none_or(|v| v >= 0.0);
            ok(Some(Curve::arc_center(*c, *a, *b, ccw)))
        }
        (Tool::ArcTangent, [a, b]) => match start_dir {
            Some(d) => ok(tangent_arc(*a, d, *b)),
            None => ok(Some(Curve::line(*a, *b))),
        },
        (Tool::Circle, [c, q]) => ok(Some(Curve::circle(*c, c.dist(*q)))),
        (Tool::Circle2, [a, b]) => ok(Some(Curve::circle(a.lerp(*b, 0.5), a.dist(*b) / 2.0))),
        (Tool::Circle3, [a, b]) => ok(Some(Curve::line(*a, *b))),
        (Tool::Circle3, [a, b, c]) => match arc_from_three_points(*a, *b, *c) {
            Some(Curve::Arc { c, r, .. }) => lines(vec![Curve::circle(c, r)]),
            _ => vec![],
        },
        (Tool::Ellipse | Tool::EllipseArc, [c, x]) => ok(Some(Curve::line(*c, *x))),
        (Tool::Ellipse | Tool::EllipseArc, [c, x, y]) => lines(Curve::ellipse(*c, c.dist(*x), c.dist(*y), (*x - *c).angle())),
        (Tool::EllipseArc, [c, x, y, rest @ ..]) => {
            let all = Curve::ellipse(*c, c.dist(*x), c.dist(*y), (*x - *c).angle());
            let [from, to] = rest else { return lines(all) };
            lines(part_of_loop(&all, *from, *to))
        }
        (Tool::Rectangle, [a, b]) if (a.x - b.x).abs() > 1e-6 && (a.y - b.y).abs() > 1e-6 => {
            lines(rect_curves(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs()))
        }
        (Tool::Rectangle, [a, b]) => ok(Some(Curve::line(*a, *b))),
        (Tool::RectangleCenter, [c, q]) => {
            let d = pt((q.x - c.x).abs(), (q.y - c.y).abs());
            lines(rect_curves(c.x - d.x, c.y - d.y, d.x * 2.0, d.y * 2.0))
        }
        (Tool::Polygon, [c, q]) => lines(edit::polygon(*c, *q, s.num("Sides").unwrap_or(6.0).clamp(3.0, 120.0) as usize)),
        (Tool::Spline, p) if p.len() >= 2 => lines(edit::spline(p)),
        (Tool::Hole, [c]) => ok(Some(Curve::circle(*c, s.num("Diameter").unwrap_or(6.0).max(0.1) / 2.0))),
        (Tool::EuroHole, [c]) => lines(euro_hole(*c, s.num("Width").unwrap_or(32.0), s.num("Height").unwrap_or(10.0))),
        (Tool::Text, [a]) => vec![Geom::Text {
            at: *a,
            height: s.num("Height").unwrap_or(5.0).max(0.2),
            angle: s.num("Angle").unwrap_or(0.0).to_radians(),
            text: s.text("Text").to_string(),
        }],
        (Tool::Barcode, [a]) => code(CodeKind::Ean13, *a, s.num("Width").unwrap_or(35.0).max(5.0), s.text("Number")),
        (Tool::QrCode, [a]) => code(CodeKind::Qr, *a, s.num("Size").unwrap_or(20.0).max(3.0), s.text("Content")),
        (Tool::Braille, [a]) => code(CodeKind::Braille, *a, tayya_model::braille::PITCH, s.text("Text")),
        (Tool::DimLinear, [a, b]) | (Tool::DimAligned, [a, b]) => ok(Some(Curve::line(*a, *b))),
        (Tool::DimLinear, [_, _, place]) => {
            let (a, b) = (s.picks[0].anchor(), s.picks[1].anchor());
            // Beside the points it measures height, above or below it measures width.
            let (lo, hi) = (a.p.x.min(b.p.x), a.p.x.max(b.p.x));
            let flat = (a.p.x - b.p.x).abs() < 1e-6;
            let level = (a.p.y - b.p.y).abs() < 1e-6;
            let vertical = flat || (!level && (place.x < lo || place.x > hi));
            dim(DimKind::Linear { a, b, dir_deg: if vertical { 90.0 } else { 0.0 } }, *place, s)
        }
        (Tool::DimAligned, [_, _, place]) => dim(DimKind::Aligned { a: s.picks[0].anchor(), b: s.picks[1].anchor() }, *place, s),
        _ => vec![],
    }
}

pub fn dim(kind: DimKind, place: P2, s: &ToolState) -> Vec<Geom> {
    vec![Geom::Dim(Dim { kind, place, label: s.text("Label").to_string() })]
}

/// Arc that leaves `a` in direction `d` and ends in `b`.
pub fn tangent_arc(a: P2, d: P2, b: P2) -> Option<Curve> {
    let n = d.unit().left();
    let v = b - a;
    let k = 2.0 * v.dot(n);
    if k.abs() < 1e-9 {
        return Some(Curve::line(a, b));
    }
    let c = a + n * (v.dot(v) / k);
    Some(Curve::arc_center(c, a, b, k > 0.0))
}

/// The usual hanging hole: a wide slot with a round hump in the middle.
fn euro_hole(c: P2, w: f64, h: f64) -> Vec<Curve> {
    let slot = h * 0.5;
    let hump = h * 0.5;
    let (l, r) = (c.x - w / 2.0 + slot / 2.0, c.x + w / 2.0 - slot / 2.0);
    let (bottom, top) = (c.y - h / 2.0, c.y - h / 2.0 + slot);
    let reach = (hump * hump - (top - c.y) * (top - c.y)).max(0.01).sqrt();
    vec![
        Curve::line(pt(l, bottom), pt(r, bottom)),
        Curve::arc_center(pt(r, bottom + slot / 2.0), pt(r, bottom), pt(r, top), true),
        Curve::line(pt(r, top), pt(c.x + reach, top)),
        Curve::arc_center(c, pt(c.x + reach, top), pt(c.x - reach, top), true),
        Curve::line(pt(c.x - reach, top), pt(l, top)),
        Curve::arc_center(pt(l, bottom + slot / 2.0), pt(l, top), pt(l, bottom), true),
    ]
}

/// The stretch of a closed chain between the places nearest to two points.
fn part_of_loop(all: &[Curve], from: P2, to: P2) -> Vec<Curve> {
    let nearest = |q: P2| (0..all.len()).map(|i| (i, all[i].nearest(q))).min_by(|a, b| a.1 .1.total_cmp(&b.1 .1)).map(|(i, n)| (i, n.0));
    let (Some((i, t)), Some((j, u))) = (nearest(from), nearest(to)) else { return vec![] };
    if i == j && u > t {
        return vec![all[i].sub(t, u)];
    }
    let mut out = vec![all[i].sub(t, 1.0)];
    let mut k = (i + 1) % all.len();
    while k != j {
        out.push(all[k]);
        k = (k + 1) % all.len();
    }
    out.push(all[j].sub(0.0, u));
    out.retain(|c| c.len() > 1e-6);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(tool: Tool, picks: &[P2]) -> ToolState {
        let mut s = ToolState::default();
        s.start(tool);
        for p in picks {
            s.push(Pick::at(*p));
        }
        s
    }
    fn lock(s: &mut ToolState, key: &str, v: f64) {
        let f = s.fields.iter_mut().find(|f| f.key == key).unwrap();
        (f.locked, f.value) = (true, Some(v));
    }

    #[test]
    fn typed_length_and_angle_hold_the_mouse() {
        let mut s = state(Tool::Line, &[pt(10.0, 10.0)]);
        lock(&mut s, "Length", 50.0);
        assert!(s.hold(pt(20.0, 10.0), false).near(pt(60.0, 10.0), 1e-9));
        lock(&mut s, "Angle", 90.0);
        assert!(s.hold(pt(30.0, 25.0), false).near(pt(10.0, 60.0), 1e-9));
        assert!(state(Tool::Line, &[pt(0.0, 0.0)]).hold(pt(10.0, 1.0), true).y.abs() < 1e-9);
    }

    #[test]
    fn rectangle_takes_its_size_from_the_boxes() {
        let mut s = state(Tool::Rectangle, &[pt(0.0, 0.0)]);
        lock(&mut s, "Width", 80.0);
        lock(&mut s, "Height", 30.0);
        let p = s.hold(pt(-5.0, 5.0), false);
        assert!(p.near(pt(-80.0, 30.0), 1e-9));
        assert_eq!(shape(&s, &[pt(0.0, 0.0), p], None).len(), 4);
    }

    #[test]
    fn tangent_arc_leaves_in_the_right_direction() {
        let c = tangent_arc(pt(0.0, 0.0), pt(1.0, 0.0), pt(10.0, 10.0)).unwrap();
        assert!(c.tangent(0.0).near(pt(1.0, 0.0), 1e-9));
        assert!(c.end().near(pt(10.0, 10.0), 1e-9));
    }

    #[test]
    fn hanging_hole_is_closed() {
        let v = euro_hole(pt(0.0, 0.0), 32.0, 10.0);
        for i in 0..v.len() {
            assert!(v[i].end().near(v[(i + 1) % v.len()].start(), 1e-6), "{i}");
        }
    }
}
