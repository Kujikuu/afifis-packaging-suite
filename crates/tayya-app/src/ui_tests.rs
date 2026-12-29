//! Runs the whole program without a window: clicks and types like a person and checks what
//! came out in the drawing.
use crate::app::App;
use crate::command::Cmd;
use crate::doc::Doc;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use std::sync::Once;
use tayya_geom::{pt, Curve, P2};
use tayya_model::{Geom, Object};

struct Run {
    h: Harness<'static, App>,
}

/// Settings of the tests stay away from the person's own.
fn own_folder() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let dir = std::env::temp_dir().join(format!("tayya-ui-tests-{}", std::process::id()));
        std::env::set_var("TAYYA_HOME", dir);
    });
}

impl Run {
    fn new() -> Run {
        own_folder();
        let h = Harness::builder().with_size([1440.0, 900.0]).with_max_steps(400).build_eframe(|cc| App::new(cc, vec![]));
        let mut r = Run { h };
        r.app().prefs.simple = false;
        r
    }
    /// The easy view with one box, as after a click on the start page.
    fn easy(code: &str) -> Run {
        let mut r = Run::new();
        r.app().prefs.simple = true;
        r.frames(2);
        let d = tayya_library::designs().iter().find(|d| d.code == code).unwrap();
        r.app().start_from(&crate::thumbs::Source::Library(d));
        r.frames(3);
        r
    }
    fn size(&mut self, name: &str) -> f64 {
        let d = self.doc();
        let root = d.root().unwrap();
        d.eval(root).values.vars[name]
    }
    /// An empty drawing at 4 pixels for a millimetre.
    fn blank() -> Run {
        let mut r = Run::new();
        let m = tayya_library::materials().remove(0);
        let (p, id) = tayya_model::project::blank_project("Test", m);
        r.app().add_doc(Doc::new(p, id));
        r.frames(3);
        let view = crate::doc::View2 { center: pt(100.0, 70.0), scale: 4.0 };
        r.doc().views.now.insert(id, view);
        r.frames(1);
        r
    }
    fn design(code: &str) -> Run {
        let mut r = Run::new();
        let d = tayya_library::designs().iter().find(|d| d.code == code).unwrap();
        r.open(d);
        r
    }
    fn open(&mut self, d: &tayya_library::Design) {
        let (mut p, id) = tayya_library::open_design(d, crate::thumbs::default_material(d.board));
        p.make_model(id);
        self.app().add_doc(Doc::new(p, id));
        self.frames(3);
    }
    fn app(&mut self) -> &mut App {
        self.h.state_mut()
    }
    fn doc(&mut self) -> &mut Doc {
        self.h.state_mut().doc_mut().expect("no project is open")
    }
    /// Opens a file and waits until it is there.
    fn read(&mut self, file: &std::path::Path) {
        self.app().open_path(file);
        while !self.app().jobs.list.is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(5));
            self.frames(1);
        }
        self.frames(3);
    }
    fn frames(&mut self, n: usize) {
        self.h.run_steps(n);
    }
    fn cmd(&mut self, c: Cmd) {
        assert!(self.app().can(c), "{c:?} is not available");
        self.app().queue.push(c);
        self.frames(2);
    }
    fn screen(&mut self, p: P2) -> Pos2 {
        let rect = self.app().canvas;
        let d = self.doc();
        crate::paint2d::Screen { rect, view: d.views.now[&d.active], rear: false }.to(p)
    }
    /// Clicks what has this name.
    fn button(&mut self, name: &str) {
        self.h.get_by_label(name).click();
        self.frames(3);
    }
    fn press(&mut self, at: Pos2, button: PointerButton, down: bool) {
        self.h.event(Event::PointerButton { pos: at, button, pressed: down, modifiers: Modifiers::NONE });
        self.frames(1);
    }
    fn move_to(&mut self, x: f64, y: f64) {
        let q = self.screen(pt(x, y));
        self.h.event(Event::PointerMoved(q));
        self.frames(1);
    }
    /// Clicks a place in the drawing, in millimetres.
    fn click(&mut self, x: f64, y: f64) {
        let q = self.screen(pt(x, y));
        self.h.event(Event::PointerMoved(q));
        self.frames(1);
        self.press(q, PointerButton::Primary, true);
        self.press(q, PointerButton::Primary, false);
        // Far apart in time, so that two clicks are never a double click.
        self.frames(12);
    }
    fn drag(&mut self, a: (f64, f64), b: (f64, f64)) {
        let (p, q) = (self.screen(pt(a.0, a.1)), self.screen(pt(b.0, b.1)));
        self.h.event(Event::PointerMoved(p));
        self.frames(1);
        self.press(p, PointerButton::Primary, true);
        for i in 1..=6 {
            self.h.event(Event::PointerMoved(p + (q - p) * (i as f32 / 6.0)));
            self.frames(1);
        }
        self.press(q, PointerButton::Primary, false);
        self.frames(12);
    }
    fn key(&mut self, k: Key) {
        self.h.key_press(k);
        self.frames(2);
    }
    /// Types all letters at once, faster than a person can.
    fn type_text(&mut self, t: &str) {
        for c in t.chars() {
            self.h.event(Event::Text(c.to_string()));
        }
        self.frames(2);
    }
    fn keys(&mut self, t: &str) {
        self.type_text(t);
        self.key(Key::Enter);
    }
    fn objects(&mut self) -> Vec<Object> {
        let d = self.doc();
        let id = d.active;
        d.eval(id).objects.iter().filter(|o| !o.hidden).cloned().collect()
    }
    fn curves(&mut self) -> Vec<Curve> {
        self.objects().iter().filter_map(|o| o.as_curve().cloned()).collect()
    }
    fn message(&mut self) -> String {
        self.app().message.as_ref().map_or(String::new(), |m| m.0.clone())
    }
}

fn near(a: P2, b: P2) -> bool {
    a.dist(b) < 1e-6
}
#[track_caller]
fn is_line(c: &Curve, a: P2, b: P2) {
    assert!(
        matches!(c, Curve::Line { .. }) && ((near(c.start(), a) && near(c.end(), b)) || (near(c.start(), b) && near(c.end(), a))),
        "{c:?} is not {a:?} to {b:?}"
    );
}
#[track_caller]
fn radius(c: &Curve) -> f64 {
    let Curve::Arc { r, .. } = c else { panic!("{c:?} is not an arc") };
    *r
}

#[test]
fn lines_by_clicks_and_by_typing() {
    let mut r = Run::blank();
    r.cmd(Cmd::Line);
    r.click(10.0, 10.0);
    r.click(60.0, 10.0);
    // A typed length keeps the direction of the mouse.
    r.click(60.0, 10.0);
    r.move_to(60.0, 40.0);
    r.keys("25.5");
    let c = r.curves();
    is_line(&c[0], pt(10.0, 10.0), pt(60.0, 10.0));
    is_line(&c[1], pt(60.0, 10.0), pt(60.0, 35.5));
    assert_eq!(c.len(), 2);
    r.cmd(Cmd::Undo);
    assert_eq!(r.curves().len(), 1);
    r.cmd(Cmd::Redo);
    assert_eq!(r.curves().len(), 2);
}

#[test]
fn connected_lines_end_with_esc() {
    let mut r = Run::blank();
    r.cmd(Cmd::LineConnected);
    for (x, y) in [(10.0, 10.0), (50.0, 10.0), (50.0, 40.0), (10.0, 40.0), (10.0, 10.0)] {
        r.click(x, y);
    }
    r.key(Key::Escape);
    assert_eq!(r.curves().len(), 4);
    is_line(&r.curves()[3], pt(10.0, 40.0), pt(10.0, 10.0));
}

#[test]
fn every_way_to_make_a_circle_or_an_arc() {
    let mut r = Run::blank();
    r.cmd(Cmd::Circle);
    r.click(50.0, 50.0);
    r.move_to(60.0, 50.0);
    r.keys("12");
    assert!((radius(&r.curves()[0]) - 12.0).abs() < 1e-9);
    r.cmd(Cmd::Circle2);
    r.click(80.0, 20.0);
    r.click(100.0, 20.0);
    assert!((radius(&r.curves()[1]) - 10.0).abs() < 1e-9);
    r.cmd(Cmd::Circle3);
    for (x, y) in [(120.0, 80.0), (140.0, 80.0), (130.0, 90.0)] {
        r.click(x, y);
    }
    assert!((radius(&r.curves()[2]) - 10.0).abs() < 1e-6);
    r.cmd(Cmd::Arc3);
    for (x, y) in [(10.0, 100.0), (30.0, 100.0), (20.0, 110.0)] {
        r.click(x, y);
    }
    r.cmd(Cmd::ArcHeight);
    r.click(50.0, 100.0);
    r.click(70.0, 100.0);
    r.move_to(60.0, 105.0);
    r.keys("10");
    r.cmd(Cmd::ArcCenter);
    for (x, y) in [(100.0, 100.0), (110.0, 100.0), (100.0, 110.0)] {
        r.click(x, y);
    }
    let c = r.curves();
    assert_eq!(c.len(), 6);
    for a in &c[3..5] {
        assert!((radius(a) - 10.0).abs() < 1e-6);
        assert!((a.len() - 10.0 * std::f64::consts::PI).abs() < 1e-6, "{a:?}");
    }
    assert!((c[5].len() - 5.0 * std::f64::consts::PI).abs() < 1e-6);
}

#[test]
fn rectangle_polygon_ellipse_spline() {
    let mut r = Run::blank();
    r.cmd(Cmd::Rectangle);
    r.click(10.0, 10.0);
    r.move_to(30.0, 30.0);
    r.type_text("80");
    r.key(Key::Tab);
    r.keys("50");
    let c = r.curves();
    assert_eq!(c.len(), 4);
    assert!((c.iter().map(Curve::len).sum::<f64>() - 260.0).abs() < 1e-9);
    r.cmd(Cmd::Polygon);
    r.click(150.0, 50.0);
    r.click(170.0, 50.0);
    assert_eq!(r.curves().len(), 10);
    r.cmd(Cmd::Ellipse);
    for (x, y) in [(150.0, 100.0), (170.0, 100.0), (150.0, 110.0)] {
        r.click(x, y);
    }
    let n = r.curves().len();
    assert!(n > 10);
    r.cmd(Cmd::Spline);
    for (x, y) in [(20.0, 90.0), (40.0, 110.0), (60.0, 90.0), (80.0, 110.0)] {
        r.click(x, y);
    }
    r.key(Key::Enter);
    assert!(r.curves().len() > n);
}

#[test]
fn fillet_chamfer_corner_trim_extend_break_parallel() {
    let mut r = Run::blank();
    r.cmd(Cmd::Rectangle);
    r.click(10.0, 10.0);
    r.click(90.0, 60.0);
    r.cmd(Cmd::Fillet);
    r.click(50.0, 10.0);
    r.click(10.0, 40.0);
    let arcs = |r: &mut Run| r.curves().into_iter().filter(|c| matches!(c, Curve::Arc { .. })).collect::<Vec<_>>();
    assert_eq!(arcs(&mut r).len(), 1);
    assert!((radius(&arcs(&mut r)[0]) - 5.0).abs() < 1e-9);
    r.cmd(Cmd::Chamfer);
    r.click(50.0, 60.0);
    r.click(90.0, 40.0);
    assert_eq!(r.curves().len(), 6);
    r.key(Key::Escape);

    // Two crossing lines: trim one arm off, then bring it back.
    let mut r = Run::blank();
    r.cmd(Cmd::Line);
    for (x, y) in [(10.0, 50.0), (110.0, 50.0), (60.0, 20.0), (60.0, 90.0)] {
        r.click(x, y);
    }
    r.cmd(Cmd::Trim);
    r.click(100.0, 50.0);
    is_line(&r.curves()[1], pt(10.0, 50.0), pt(60.0, 50.0));
    r.cmd(Cmd::Undo);
    r.cmd(Cmd::Break);
    r.click(60.0, 70.0);
    assert_eq!(r.curves().len(), 3);
    r.cmd(Cmd::Undo);
    r.cmd(Cmd::Parallel);
    r.click(30.0, 50.0);
    r.move_to(30.0, 65.0);
    r.keys("12");
    let c = r.curves();
    assert_eq!(c.len(), 3);
    is_line(&c[2], pt(10.0, 62.0), pt(110.0, 62.0));

    let mut r = Run::blank();
    r.cmd(Cmd::Line);
    for (x, y) in [(10.0, 50.0), (40.0, 50.0), (60.0, 20.0), (60.0, 90.0)] {
        r.click(x, y);
    }
    r.cmd(Cmd::Extend);
    r.click(38.0, 50.0);
    assert!(r.curves().iter().any(|c| (c.len() - 50.0).abs() < 1e-9), "{:?} {}", r.curves(), r.message());
    let mut r = Run::blank();
    r.cmd(Cmd::Line);
    for (x, y) in [(10.0, 50.0), (40.0, 50.0), (60.0, 60.0), (60.0, 90.0)] {
        r.click(x, y);
    }
    r.cmd(Cmd::Corner);
    r.click(20.0, 50.0);
    r.click(60.0, 80.0);
    let c = r.curves();
    assert!(c.iter().any(|c| (c.len() - 50.0).abs() < 1e-9) && c.iter().any(|c| (c.len() - 40.0).abs() < 1e-9), "{c:?}");
}

#[test]
fn move_turn_mirror_scale_and_arrays() {
    let mut r = Run::blank();
    r.cmd(Cmd::Line);
    r.click(20.0, 20.0);
    r.click(60.0, 20.0);
    r.cmd(Cmd::Select);
    r.click(40.0, 20.0);
    assert_eq!(r.doc().sel.len(), 1);
    r.cmd(Cmd::Translate);
    r.click(20.0, 20.0);
    r.click(30.0, 50.0);
    is_line(&r.curves()[0], pt(30.0, 50.0), pt(70.0, 50.0));
    r.cmd(Cmd::Rotate);
    r.click(30.0, 50.0);
    r.keys("90");
    is_line(&r.curves()[0], pt(30.0, 50.0), pt(30.0, 90.0));
    r.cmd(Cmd::Mirror);
    r.click(50.0, 10.0);
    r.click(50.0, 90.0);
    let c = r.curves();
    assert_eq!(c.len(), 2, "the mirror keeps the original");
    is_line(&c[1], pt(70.0, 50.0), pt(70.0, 90.0));
    r.cmd(Cmd::Select);
    r.click(30.0, 70.0);
    r.cmd(Cmd::Scale);
    r.click(30.0, 50.0);
    r.keys("0.5");
    assert!(r.curves().iter().any(|c| (c.len() - 20.0).abs() < 1e-9));
    r.cmd(Cmd::ArrayLinear);
    r.key(Key::Enter);
    assert_eq!(r.curves().len(), 2 + 5);
    r.cmd(Cmd::Undo);
    r.cmd(Cmd::ArrayPolar);
    r.click(100.0, 50.0);
    assert_eq!(r.curves().len(), 2 + 5);
}

#[test]
fn select_by_area_then_delete_copy_and_paste() {
    let mut r = Run::blank();
    r.cmd(Cmd::Rectangle);
    r.click(20.0, 20.0);
    r.click(60.0, 50.0);
    r.cmd(Cmd::Select);
    r.drag((10.0, 60.0), (70.0, 10.0));
    assert_eq!(r.doc().sel.len(), 4);
    r.cmd(Cmd::Copy);
    r.cmd(Cmd::Paste);
    r.click(100.0, 80.0);
    assert_eq!(r.curves().len(), 8);
    r.cmd(Cmd::Select);
    r.cmd(Cmd::SelectAll);
    r.key(Key::Delete);
    assert!(r.curves().is_empty());
}

#[test]
fn dragging_a_grip_changes_the_line() {
    let mut r = Run::blank();
    r.cmd(Cmd::Line);
    r.click(20.0, 20.0);
    r.click(60.0, 20.0);
    r.cmd(Cmd::Select);
    r.click(40.0, 20.0);
    r.drag((60.0, 20.0), (60.0, 55.0));
    is_line(&r.curves()[0], pt(20.0, 20.0), pt(60.0, 55.0));
    r.drag((40.0, 37.5), (50.0, 47.5));
    let c = r.curves();
    assert!((c[0].len() - pt(40.0, 35.0).len()).abs() < 1e-6, "moving the middle keeps the length: {c:?}");
}

#[test]
fn braille_is_checked_for_room_and_letters() {
    let mut r = Run::design("A20.20.03.03");
    let root = r.doc().root().unwrap();
    r.app().go_to_drawing(root);
    let mut found = |at: P2, text: &str| {
        let code = tayya_model::Code { kind: tayya_model::CodeKind::Braille, at, size: 2.5, data: text.into(), angle: 0.0 };
        r.app().with_doc(|_, d| {
            let o = crate::act::object(Geom::Code(code), tayya_model::style::CUTTING);
            assert_eq!(o.style, tayya_model::style::BRAILLE);
            d.change("Braille", |p| p.one_up_mut(root).unwrap().free = vec![Object { id: 900, ..o }]);
            crate::dialogs::small::check(d).into_iter().map(|f| f.text).filter(|t| t.contains("raille")).collect::<Vec<_>>()
        })
    };
    // The first side starts at (0, 0).
    assert_eq!(found(pt(12.0, 20.0), "ab").unwrap(), Vec::<String>::new());
    assert!(found(pt(3.0, 20.0), "ab").unwrap()[0].contains("needs 8 mm"));
    assert!(found(pt(12.0, 20.0), "a€").unwrap()[0].contains("no braille sign"));
}

#[test]
fn text_holes_codes_and_hatch() {
    let mut r = Run::blank();
    r.cmd(Cmd::Text);
    r.type_text("Front");
    r.click(20.0, 20.0);
    assert!(r.objects().iter().any(|o| matches!(&o.geom, Geom::Text { text, .. } if text == "Front")), "{:?}", r.objects());
    r.key(Key::Escape);
    r.cmd(Cmd::Hole);
    r.click(50.0, 50.0);
    assert!((radius(&r.curves()[0]) - 3.0).abs() < 1e-9);
    r.cmd(Cmd::EuroHole);
    r.click(90.0, 50.0);
    r.cmd(Cmd::Barcode);
    r.click(20.0, 80.0);
    r.cmd(Cmd::QrCode);
    r.click(80.0, 80.0);
    r.cmd(Cmd::Braille);
    r.click(20.0, 120.0);
    assert_eq!(r.objects().iter().filter(|o| matches!(o.geom, Geom::Code(_))).count(), 3);
    r.cmd(Cmd::Rectangle);
    r.click(120.0, 20.0);
    r.click(160.0, 60.0);
    r.cmd(Cmd::Hatch);
    r.click(140.0, 40.0);
    assert!(r.objects().iter().any(|o| matches!(o.geom, Geom::Hatch { .. })), "{}", r.message());
}

#[test]
fn dimensions_follow_what_they_measure() {
    let mut r = Run::blank();
    r.cmd(Cmd::Line);
    r.click(20.0, 20.0);
    r.click(60.0, 20.0);
    r.cmd(Cmd::DimLinear);
    r.click(20.0, 20.0);
    r.click(60.0, 20.0);
    r.click(40.0, 35.0);
    let value = |r: &mut Run| r.objects().iter().find_map(|o| if let Geom::Dim(d) = &o.geom { Some(d.shape(3.0).value) } else { None });
    assert!((value(&mut r).unwrap() - 40.0).abs() < 1e-9);
    r.cmd(Cmd::Select);
    r.click(30.0, 20.0);
    r.drag((60.0, 20.0), (80.0, 20.0));
    assert!((value(&mut r).unwrap() - 60.0).abs() < 1e-6, "{:?}", value(&mut r));
    r.cmd(Cmd::Circle);
    r.click(120.0, 60.0);
    r.click(130.0, 60.0);
    r.cmd(Cmd::DimRadius);
    r.click(110.0, 60.0);
    r.click(140.0, 80.0);
    r.cmd(Cmd::DimDiameter);
    r.click(110.0, 60.0);
    r.click(140.0, 40.0);
    assert_eq!(r.objects().iter().filter(|o| matches!(o.geom, Geom::Dim(_))).count(), 3);
}

#[test]
fn relations_hold() {
    let mut r = Run::blank();
    r.cmd(Cmd::Line);
    for (x, y) in [(20.0, 20.0), (60.0, 25.0), (20.0, 60.0), (70.0, 50.0)] {
        r.click(x, y);
    }
    r.cmd(Cmd::Select);
    r.click(40.0, 22.5);
    r.cmd(Cmd::RelHorizontal);
    let flat = |c: &Curve| (c.start().y - c.end().y).abs() < 1e-6;
    assert!(flat(&r.curves()[0]), "{:?}", r.curves());
    r.cmd(Cmd::SelectAll);
    r.cmd(Cmd::RelParallel);
    let c = r.curves();
    assert!(flat(&c[0]) && flat(&c[1]), "{c:?}");
    r.cmd(Cmd::RelEqual);
    let c = r.curves();
    assert!((c[0].len() - c[1].len()).abs() < 1e-6);
}

#[test]
fn chords_and_shortcuts_start_tools() {
    let mut r = Run::blank();
    r.h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    r.frames(1);
    r.h.key_press(Key::L);
    r.frames(2);
    assert_eq!(r.doc().tool.tool, crate::tools::Tool::Line);
    r.key(Key::Escape);
    assert_eq!(r.doc().tool.tool, crate::tools::Tool::Select);
    // Ctrl may stay down for the whole sequence.
    for k in [Key::D, Key::C, Key::Num2] {
        r.h.key_press_modifiers(Modifiers::COMMAND, k);
        r.frames(1);
    }
    r.frames(1);
    assert_eq!(r.doc().tool.tool, crate::tools::Tool::Circle2);
    r.key(Key::Escape);
    for k in [Key::C, Key::N] {
        r.h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, k);
        r.frames(2);
        assert!(r.app().dialog_open(), "Ctrl+Shift+{k:?}");
        r.key(Key::Escape);
        assert!(!r.app().dialog_open(), "Esc closes it");
    }
}

#[test]
fn a_box_goes_all_the_way_to_the_machine() {
    let mut r = Run::design("A20.20.03.03");
    for c in [Cmd::NewDieboard, Cmd::NewStripping, Cmd::NewVarnish, Cmd::NewCounterplate, Cmd::NewCam, Cmd::NewPrint] {
        let flat = r.doc().root().unwrap();
        r.app().go_to_drawing(flat);
        r.frames(2);
        r.cmd(c);
        let d = r.doc();
        let made = d.active;
        assert_ne!(made, flat);
        assert!(!d.derive(made).objects.is_empty(), "{c:?} is empty");
        r.frames(2);
    }
}

/// The designs are shared out over a few tests, so that they run side by side.
fn designs_open(part: usize) {
    let mut r = Run::new();
    for d in tayya_library::designs().iter().skip(part).step_by(4) {
        r.app().docs.clear();
        r.open(d);
        let one = r.doc().active;
        let three = r.doc().project.model_of(one).unwrap();
        r.app().go_to_drawing(three);
        r.frames(2);
        assert!(r.doc().fold(three).is_some(), "{} doesn't fold", d.code);
    }
}
#[test]
fn every_design_opens_flat_and_folded_1() {
    designs_open(0);
}
#[test]
fn every_design_opens_flat_and_folded_2() {
    designs_open(1);
}
#[test]
fn every_design_opens_flat_and_folded_3() {
    designs_open(2);
}
#[test]
fn every_design_opens_flat_and_folded_4() {
    designs_open(3);
}

/// Pixels of a small test picture: the left half red, the right half blue.
fn two_colors() -> Vec<u8> {
    let img = image::RgbImage::from_fn(200, 120, |x, _| if x < 100 { image::Rgb([220, 20, 20]) } else { image::Rgb([20, 20, 220]) });
    let mut out = std::io::Cursor::new(vec![]);
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("tayya-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

/// Puts a picture over the whole body of a straight tuck box.
fn box_with_artwork(picture: Vec<u8>, bottom: f64) -> Run {
    let file = temp(&format!("art-{:?}.png", std::thread::current().id()).replace(['(', ')'], ""));
    std::fs::write(&file, picture).unwrap();
    let mut r = Run::design("A20.20.03.03");
    r.read(&file);
    let i = r.doc().tool.fields.iter().position(|f| f.key == "Width").unwrap();
    let f = &mut r.doc().tool.fields[i];
    (f.text, f.value) = ("199.5".into(), Some(199.5));
    r.click(0.0, bottom);
    r
}

#[test]
fn artwork_reaches_the_folded_box() {
    let mut r = box_with_artwork(two_colors(), 0.0);
    assert!(r.objects().iter().any(|o| matches!(&o.geom, Geom::Picture(_))), "{}", r.message());
    let id = r.doc().project.drawings[1].id;
    r.app().go_to_drawing(id);
    r.frames(3);
    let d = r.doc();
    let (m, f) = (d.model(id).unwrap().clone(), d.fold(id).unwrap());
    let mut seen = [0, 0];
    for yaw in [-35.0, 145.0] {
        let cam = tayya_model::Camera { yaw, ..m.camera };
        let img = crate::view3d::picture(&m, &f, f64::INFINITY, 300, 300, Some([255; 3]), &cam);
        for p in img.rgba.chunks(4) {
            seen[0] += usize::from(p[0] > 90 && p[2] < 40);
            seen[1] += usize::from(p[2] > 90 && p[0] < 40);
        }
    }
    assert!(seen[0] > 3000 && seen[1] > 3000, "{seen:?}");
}

/// A template goes out, comes back as a design, and lies on the box line by line.
#[test]
fn a_design_drawn_on_the_template_lands_in_its_size() {
    let mut r = Run::easy("A20.20.03.03");
    let id = r.doc().active;
    let area = r.doc().eval(id).bbox();
    let o = tayya_io::Options { dims: false, artwork: false, ..Default::default() };
    let objects = r.doc().eval(id).objects.clone();
    let template = tayya_io::export(&r.doc().project, &objects, tayya_io::Format::Pdf, &o).unwrap();
    let file = temp("template.pdf");
    std::fs::write(&file, template).unwrap();
    r.read(&file);
    let all = r.objects();
    let p = all.iter().find_map(|o| if let Geom::Picture(p) = &o.geom { Some(p.clone()) } else { None }).unwrap_or_else(|| panic!("{}", r.message()));
    let m = p.master.as_ref().unwrap();
    let corner = p.place.apply(pt(m.trim.min.x / m.size.x, m.trim.min.y / m.size.y));
    assert!(corner.dist(area.min) < 0.05, "{corner:?} {area:?}");
    assert!((p.place.a - m.size.x).abs() < 0.01, "the page changed its size");

    // On the sheet the page stays a page, and every box shows its own part of it.
    let project = r.doc().project.clone();
    let outline = vec![vec![area.min, pt(area.center().x, area.min.y), pt(area.center().x, area.max.y), pt(area.min.x, area.max.y)]];
    let cut = tayya_produce::artwork(&project, &all, &outline, 0.0);
    let Some(Geom::Picture(part)) = cut.iter().map(|o| &o.geom).find(|g| matches!(g, Geom::Picture(_))) else { panic!() };
    let m = part.master.as_ref().unwrap();
    let whole = m.place.then(part.place);
    assert!((whole.a - p.place.a).abs() < 0.3 && whole.apply(pt(0.0, 0.0)).dist(p.place.apply(pt(0.0, 0.0))) < 0.3);
    let right = m.clip[0].iter().map(|q| p.place.apply(*q).x).fold(f64::MIN, f64::max);
    assert!((right - area.center().x).abs() < 0.01, "{right}");
}

#[test]
fn the_die_maker_gets_a_bending_list() {
    let mut r = Run::easy("A20.20.03.03");
    let id = r.doc().active;
    let list = crate::steel::of(r.doc(), id, crate::steel::LONGEST).unwrap();
    assert!(list.iter().any(|s| s.bends() > 4) && list.iter().all(|s| s.len <= crate::steel::LONGEST));
    // All steel together is as long as the rules of the die.
    let die = tayya_library::dieboard_defaults(id);
    let lines = r.doc().derive(id).objects.clone();
    let rules: f64 = tayya_produce::dieboard(&r.doc().project, &die, &lines).rules.iter().map(|l| l.len).sum();
    let steel: f64 = list.iter().map(|s| s.len * s.count as f64).sum();
    assert!((rules - steel).abs() < 0.5, "{rules} {steel}");
    let table = String::from_utf8(crate::steel::table(&list)).unwrap();
    assert_eq!(table.lines().count(), list.len() + 1);
    let pages = crate::steel::pages(&r.doc().project, &list);
    assert!(!pages.is_empty());
    for p in &pages {
        // The box around a text is only a guess, so lines are looked at.
        let outside = p
            .objects
            .iter()
            .filter(|o| o.as_curve().is_some())
            .find(|o| o.bbox().max.x > p.w || o.bbox().min.x < 0.0 || o.bbox().max.y > p.h || o.bbox().min.y < 0.0);
        assert!(outside.is_none(), "{outside:?}");
    }
}

#[test]
fn a_saved_project_opens_the_same() {
    let mut r = box_with_artwork(two_colors(), 0.0);
    r.cmd(Cmd::NewDieboard);
    let before = r.doc().project.clone();
    let file = temp("saved.tayya");
    assert!(r.app().save_to(&file));
    assert!(!r.doc().dirty);
    let mut again = Run::new();
    again.app().open_path(&file);
    again.frames(3);
    let after = &again.doc().project;
    assert_eq!(after.drawings, before.drawings);
    assert_eq!(after.params.rows, before.params.rows);
}

#[test]
fn a_component_is_attached_by_clicking_points() {
    let mut r = Run::blank();
    r.app().place("base4");
    r.frames(2);
    r.click(20.0, 20.0);
    r.key(Key::Escape);
    let n = r.curves().len();
    assert!(n > 6, "{}", r.message());
    // The flap goes on the first two corners at the bottom, and its size follows the panel.
    r.app().place("glue_flap");
    r.frames(2);
    r.click(20.0, 140.0);
    r.click(20.0, 20.0);
    r.key(Key::Escape);
    assert!(r.curves().len() > n, "{}", r.message());
    let left = |r: &mut Run| r.curves().iter().map(|c| c.bbox().min.x).fold(f64::MAX, f64::min);
    assert!(left(&mut r) < 20.0 - 5.0, "the flap sticks out on the left: {}", left(&mut r));
    r.doc().change("Height", |p| p.params.rows.iter_mut().find(|p| p.name == "H").unwrap().expr = "90".into());
    r.frames(2);
    let top = r.curves().iter().map(|c| c.bbox().max.y).fold(f64::MIN, f64::max);
    assert!((top - 110.0).abs() < 1e-6, "the box and its flap follow the new height: {top}");
    r.cmd(Cmd::New3D);
    let id = r.doc().active;
    let f = r.doc().fold(id).unwrap();
    assert_eq!(f.structure.panels.len(), 5);
    assert_eq!(f.structure.hinges.len(), 4);
}

#[test]
fn an_imported_drawing_folds() {
    let mut r = Run::design("A20.20.03.03");
    let id = r.doc().active;
    let objects = r.doc().derive(id).objects.clone();
    let project = r.doc().project.clone();
    let data = tayya_io::export(&project, &objects, tayya_io::Format::Dxf, &tayya_io::Options { dims: false, ..Default::default() }).unwrap();
    let file = temp("box.dxf");
    std::fs::write(&file, data).unwrap();
    let mut r = Run::new();
    r.read(&file);
    r.key(Key::Enter);
    assert!(!r.app().dialog_open(), "Enter imports");
    r.cmd(Cmd::New3D);
    let id = r.doc().active;
    let f = r.doc().fold(id).unwrap();
    assert_eq!((f.structure.panels.len(), f.structure.hinges.len()), (13, 12));
}

#[test]
fn turning_playing_and_picking_in_3d() {
    let mut r = Run::design("A20.20.03.03");
    let id = r.doc().project.drawings[1].id;
    r.app().go_to_drawing(id);
    r.frames(3);
    let middle = r.app().canvas.center();
    r.h.event(Event::PointerMoved(middle));
    r.frames(1);
    r.press(middle, PointerButton::Primary, true);
    r.press(middle, PointerButton::Primary, false);
    r.frames(3);
    assert!(r.doc().looks[&id].panel.is_some(), "a click picks the panel");
    let yaw = r.doc().model(id).unwrap().camera.yaw;
    r.press(middle, PointerButton::Primary, true);
    for i in 1..8 {
        r.h.event(Event::PointerMoved(middle + eframe::egui::vec2(12.0 * i as f32, 0.0)));
        r.frames(1);
    }
    r.press(middle + eframe::egui::vec2(84.0, 0.0), PointerButton::Primary, false);
    assert_ne!(r.doc().model(id).unwrap().camera.yaw, yaw, "a drag turns the box");
    r.cmd(Cmd::ToStart);
    assert_eq!(r.doc().looks[&id].time, 0.0);
    r.cmd(Cmd::StepAhead);
    let one = r.doc().looks[&id].time;
    r.cmd(Cmd::Play);
    r.frames(60);
    let now = r.doc().looks[&id].time;
    assert!(now > one || r.doc().looks[&id].speed == 0.0, "{one} {now}");
    r.cmd(Cmd::ToEnd);
    assert!(r.doc().looks[&id].time > 3.9);
}

/// A board display whose parts fit on no sheet together still gets a price, and a big box a big board.
#[test]
fn a_box_bigger_than_every_sheet() {
    let mut r = Run::easy("DS 204");
    r.app().go_to_step(crate::simple::Step::Sheet);
    r.frames(3);
    assert!(r.doc().is_one_up() && r.doc().cost().is_some());
    let mut r = Run::easy("DS 343");
    r.app().go_to_step(crate::simple::Step::Sheet);
    r.frames(3);
    let tayya_model::DrawingKind::Layout(l) = r.doc().kind().unwrap() else { panic!("no layout") };
    assert!(tayya_library::big_sheets().iter().any(|s| s.name == l.sheet.name), "{}", l.sheet.name);
}

/// In the smallest window the folders go on a second line, and the language stays in sight.
#[test]
fn the_start_page_fits_a_small_window() {
    let mut r = Run::new();
    r.h.set_size([980.0, 620.0].into());
    r.frames(4);
    let last = r.h.get_all_by_label("My designs").map(|n| n.rect().right()).fold(0.0, f32::max);
    assert!(last > 0.0 && last <= 980.0, "{last}");
    let picture = r.h.get_by_label_contains("A10.10.03.03").rect();
    assert!(picture.right() <= 980.0, "{picture:?}");
    r.app().prefs.simple = true;
    r.frames(4);
    let language = r.h.get_by_label("العربية").rect();
    assert!(language.bottom() <= 620.0, "{language:?}");
}

#[test]
fn nothing_is_drawn_while_nothing_happens() {
    let mut r = Run::design("A20.20.03.03");
    for i in 0..2 {
        let id = r.doc().project.drawings[i].id;
        r.app().go_to_drawing(id);
        // Pictures that are still being made may take a while on a busy computer.
        let mut quiet = false;
        for _ in 0..200 {
            r.frames(5);
            quiet = r.h.output().viewport_output[&eframe::egui::ViewportId::ROOT].repaint_delay.as_secs_f32() > 0.3;
            if quiet {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(quiet, "drawing {i} keeps asking for new frames");
    }
}

/// Writes a finished project for looking at in the real window: `TAYYA_DEMO=out.tayya`.
#[test]
fn demo_project() {
    let Ok(out) = std::env::var("TAYYA_DEMO") else { return };
    // The artwork also covers the lids, so it starts below the box.
    let mut r = box_with_artwork(std::fs::read(std::env::var("TAYYA_ART").unwrap()).unwrap(), -52.3);
    assert!(r.app().save_to(std::path::Path::new(&out)));
}

/// A model from a file stands in the box, and the box takes its size.
#[test]
fn a_product_gives_the_box_its_size() {
    let mut r = Run::design("A20.20.03.03");
    let one = r.doc().active;
    let three = r.doc().project.model_of(one).unwrap();
    r.app().go_to_drawing(three);
    r.frames(2);
    // The 3D file that this program writes is also a model that it can read.
    let (m, f) = (r.doc().model(three).unwrap().clone(), r.doc().fold(three).unwrap());
    let data = tayya_fold::export::glb(&f.structure, &f.setup, &f.phases, 0.4, [250; 3], [220; 3], None, None, "Box");
    let file = temp("product.glb");
    std::fs::write(&file, data).unwrap();
    let closed = |m: &tayya_model::Model3D, f: &crate::doc::Folded| {
        let b = crate::view3d::body_at(m, f, 1e3);
        let d = b.max - b.min;
        [d.x, d.y, d.z]
    };
    let empty = closed(&m, &f);
    r.read(&file);
    let goods = r.doc().model(three).unwrap().goods.clone();
    let size = tayya_model::goods::size_of(&goods[0].one());
    assert!((0..3).all(|i| (size[i] - empty[i]).abs() < 1.0), "{size:?} {empty:?}");
    r.h.get_by_label("Fit box to products").click();
    r.frames(3);
    let (m, f) = (r.doc().model(three).unwrap().clone(), r.doc().fold(three).unwrap());
    let full = closed(&m, &f);
    assert!((0..3).all(|i| full[i] > size[i] + 1.0 && full[i] < size[i] + 8.0), "{full:?} around {size:?}");
}

// ---- The easy view ----------------------------------------------------------------------------

#[test]
fn easy_sizes_are_typed_one_after_the_other() {
    let mut r = Run::easy("A20.20.03.03");
    // The cursor waits in the first size, and Tab goes on to the next.
    for (i, t) in ["90", "60", "150"].iter().enumerate() {
        if i > 0 {
            r.key(Key::Tab);
        }
        for c in t.chars() {
            r.type_text(&c.to_string());
            // A size that is only half typed never breaks the box.
            let d = r.doc();
            let id = d.active;
            assert!(d.eval(id).problems.is_empty(), "{:?} after {t}", d.eval(id).problems);
        }
    }
    r.key(Key::Enter);
    assert_eq!([r.size("A"), r.size("B"), r.size("H")], [90.0, 60.0, 150.0]);
    // One step back takes one size, not one letter.
    r.cmd(Cmd::Undo);
    assert_eq!([r.size("A"), r.size("B"), r.size("H")], [90.0, 60.0, 120.0]);
}

/// On a slow computer many keys arrive in one frame.
#[test]
fn easy_sizes_survive_fast_typing() {
    let mut r = Run::easy("A20.20.03.03");
    let key = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    for (i, t) in ["90", "60", "150"].iter().enumerate() {
        if i > 0 {
            r.h.event(key(Key::Tab, true));
            r.h.event(key(Key::Tab, false));
        }
        for c in t.chars() {
            r.h.event(Event::Text(c.to_string()));
        }
    }
    r.frames(12);
    assert_eq!([r.size("A"), r.size("B"), r.size("H")], [90.0, 60.0, 150.0]);
}

#[test]
fn easy_flaps_have_their_own_sizes() {
    let mut r = Run::easy("A20.20.03.03");
    let (a, b, h) = (r.size("A"), r.size("B"), r.size("H"));
    // The side of the box has no sizes of its own.
    r.click(a / 2.0, h / 2.0);
    assert_eq!(r.app().simple.part, None);
    r.click(a + b + a / 2.0, h + 10.0);
    assert!(r.app().simple.part.is_some());
    r.h.get_by_role_and_label(eframe::egui::accesskit::Role::TextInput, "Tuck height").click();
    r.frames(2);
    r.h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    r.frames(2);
    let before = r.objects().iter().fold(tayya_geom::BBox::EMPTY, |b, o| b.union(o.bbox())).h();
    r.keys("25");
    let after = r.objects().iter().fold(tayya_geom::BBox::EMPTY, |b, o| b.union(o.bbox())).h();
    assert!(after > before + 5.0, "{before} {after}");
}

#[test]
fn easy_artwork_covers_the_box_and_the_steps_follow() {
    use crate::simple::Step;
    let mut r = Run::easy("A20.20.03.03");
    let area = r.objects().iter().fold(tayya_geom::BBox::EMPTY, |b, o| b.union(o.bbox()));
    let mut png = std::io::Cursor::new(vec![]);
    image::RgbImage::from_pixel(40, 30, image::Rgb([200, 30, 30])).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let file = temp("artwork.png");
    std::fs::write(&file, png.into_inner()).unwrap();
    r.read(&file);
    assert!(r.app().simple.step == Step::Artwork);
    let p = r.objects().into_iter().find(|o| matches!(o.geom, Geom::Picture(_))).expect("no picture").bbox();
    assert!(p.min.x <= area.min.x + 1e-6 && p.min.y <= area.min.y + 1e-6 && p.max.x >= area.max.x - 1e-6 && p.max.y >= area.max.y - 1e-6);
    r.h.get_by_label("Next: 3D").click();
    r.frames(3);
    assert!(r.doc().is_3d());
    r.h.get_by_label("Next: Sheet and cost").click();
    r.frames(3);
    let d = r.doc();
    let id = d.active;
    let sheet = d.derive(id);
    let ups = sheet.stats.as_ref().map_or(0, |s| s.ups);
    assert!(ups > 0);
    // Every box on the sheet has its design, and none of it lies on the box beside it.
    let printed: Vec<_> = sheet.objects.iter().filter(|o| matches!(o.geom, Geom::Picture(_))).map(Object::bbox).collect();
    assert_eq!(printed.len(), ups as usize);
    assert!(printed.iter().all(|b| b.w().min(b.h()) < area.w().min(area.h()) + 6.1 && b.w().max(b.h()) < area.w().max(area.h()) + 6.1));
    r.h.get_by_label("Next: Files").click();
    r.frames(3);
    for name in ["One box with the artwork: PDF", "Cutting and creasing lines of the sheet: DXF", "The box in 3D: Web page"] {
        r.h.get_by_label(name);
    }
    // Back at the sizes, a click on a flap finds the flap and not the picture on it.
    r.app().go_to_step(Step::Size);
    r.frames(2);
    let (a, b, h) = (r.size("A"), r.size("B"), r.size("H"));
    r.click(a + b + a / 2.0, h + 10.0);
    assert!(r.app().simple.part.is_some() && r.doc().sel.is_empty());
    // A picture that covers the box still does when the box grows.
    r.app().simple.part = None;
    r.app().simple.focus = Some("A".into());
    r.frames(3);
    r.keys("140");
    let ev = {
        let d = r.doc();
        let id = d.active;
        d.eval(id)
    };
    let p = ev.objects.iter().find(|o| matches!(o.geom, Geom::Picture(_))).unwrap().bbox();
    assert!(p.w() >= ev.bbox().w() - 1e-6 && p.h() >= ev.bbox().h() - 1e-6 && (p.center() - ev.bbox().center()).len() < 1e-6);
    r.cmd(Cmd::Undo);
    assert_eq!(r.size("A"), a);
    // Everything is still there for people who know the trade.
    r.cmd(Cmd::ToggleSimple);
    assert_eq!(r.doc().project.drawings.len(), 3);
}

/// Two fingers move the drawing, the wheel zooms it.
#[test]
fn trackpad_and_wheel() {
    use eframe::egui::{vec2, MouseWheelUnit, TouchPhase};
    let mut r = Run::easy("A20.20.03.03");
    r.move_to(35.0, 60.0);
    let view = |r: &mut Run| {
        let d = r.doc();
        d.views.now[&d.active]
    };
    let before = view(&mut r);
    let roll = |r: &mut Run, unit, y| {
        r.h.event(Event::MouseWheel {
            unit,
            delta: vec2(0.0, y),
            phase: TouchPhase::Move,
            source: eframe::egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        });
        r.frames(30);
    };
    roll(&mut r, MouseWheelUnit::Point, 40.0);
    let moved = view(&mut r);
    assert!((moved.scale - before.scale).abs() < 1e-9 && moved.center.y > before.center.y + 1.0);
    roll(&mut r, MouseWheelUnit::Line, 2.0);
    let zoomed = view(&mut r);
    assert!(zoomed.scale > moved.scale * 1.05);
}

/// Files that are broken, empty or something else say so, and the program goes on.
#[test]
fn a_broken_file_only_gives_a_message() {
    let mut r = Run::blank();
    for (name, data) in [
        ("half.pdf", &b"%PDF-1.7 1 0 obj <</Type/Catalog/Pages 2 0 R"[..]),
        ("empty.dxf", b""),
        ("letters.dwg", b"not a drawing at all"),
        ("no.png", b"\x89PNG\r\n\x1a\n\0\0"),
        ("cut.step", b"ISO-10303-21; DATA; #1=(("),
        ("old.afbox", b"{\"drawings\": ["),
    ] {
        let file = temp(name);
        std::fs::write(&file, data).unwrap();
        r.app().message = None;
        r.read(&file);
        assert!(r.app().message.as_ref().is_some_and(|m| m.1), "{name} gave no message");
        assert!(!r.app().dialog_open(), "{name} opened something");
    }
}

/// A fault in the program itself: the work is saved, the person goes on, and a change that brings it
/// back with every picture of the window is undone.
#[test]
fn a_fault_loses_no_work() {
    let mut r = Run::blank();
    r.app().safety = Default::default();
    r.doc().add_objects("Line", vec![crate::act::object(Geom::Curve(Curve::line(pt(0.0, 0.0), pt(50.0, 0.0))), 1)]);
    let ctx = r.h.ctx.clone();
    let broken = |app: &mut App| {
        app.with_doc(|_, _| panic!("a fault for the test"));
    };
    r.app().guarded(&ctx, broken);
    assert_eq!(r.doc().eval(1).objects.len(), 1, "the project is still open");
    let copies = r.app().safety.copies();
    assert_eq!(copies.len(), 1);
    let p = crate::files::project(&std::fs::read(&copies[0]).unwrap()).unwrap();
    assert_eq!(p.evaluate(p.drawings[0].id, &mut Default::default()).objects.len(), 1);
    // While this program runs, its copies are not offered to another one.
    assert!(!crate::safety::left_over().contains(&copies[0]));
    r.app().guarded(&ctx, broken);
    r.app().guarded(&ctx, broken);
    let id = r.doc().active;
    assert_eq!(r.doc().eval(id).objects.len(), 0, "the change was undone");
    // Without the program its copies are left over, until they are not wanted.
    r.doc().dirty = true;
    r.app().save_copies();
    let copies = r.app().safety.copies();
    r.app().safety = Default::default();
    assert!(crate::safety::left_over().contains(&copies[0]));
    crate::safety::discard(&copies);
    assert!(!copies[0].parent().unwrap().exists());
}

/// Two projects with one name keep a copy each.
#[test]
fn copies_of_projects_with_the_same_name() {
    let mut r = Run::blank();
    let p = r.doc().project.clone();
    let id = r.doc().active;
    r.app().add_doc(Doc::new(p, id));
    for d in r.app().docs.iter_mut().flatten() {
        d.dirty = true;
    }
    r.app().save_copies();
    assert_eq!(r.app().safety.copies().len(), 2);
    r.doc().dirty = false;
    r.app().save_copies();
    assert_eq!(r.app().safety.copies().len(), 1);
    r.app().safety.clear();
}

/// How long a very big drawing takes: `TAYYA_BIG=file.dxf cargo test -p tayya big_drawing -- --ignored --nocapture`.
#[test]
#[ignore = "for measuring by hand"]
fn big_drawing() {
    let mut r = Run::new();
    let mut last = std::time::Instant::now();
    let mut say = |what: &str| {
        println!("{what}: {:?}", last.elapsed());
        last = std::time::Instant::now();
    };
    r.read(std::path::Path::new(&std::env::var("TAYYA_BIG").unwrap()));
    say("read");
    r.key(Key::Enter);
    say("taken in");
    r.frames(1);
    say("one picture");
    r.cmd(Cmd::SelectAll);
    say("select all, two pictures");
    r.cmd(Cmd::ZoomIn);
    say("zoom, two pictures");
    r.cmd(Cmd::Delete);
    say("delete");
    r.cmd(Cmd::Undo);
    say("undo");
    r.app().save_copies();
    say("safety copy");
    r.app().save_to(&temp("big.afbox"));
    say("save");
    r.cmd(Cmd::New3D);
    say("3D");
    r.frames(1);
    say("one picture in 3D");
}

/// Memory over a long day of work: `cargo test -p tayya long_session -- --ignored --nocapture`.
#[test]
#[ignore = "for measuring by hand"]
fn long_session() {
    let used = || {
        let pages: u64 = std::fs::read_to_string("/proc/self/statm").unwrap().split(' ').nth(1).unwrap().parse().unwrap();
        pages * 4 / 1024
    };
    println!("start: {} MB", used());
    let picture = temp("day.png");
    std::fs::write(&picture, two_colors()).unwrap();
    let mut r = Run::easy("A20.20.03.03");
    r.read(&picture);
    for round in 0..6 {
        for i in 0..150 {
            r.doc().change("Size", |p| {
                p.params.rows.iter_mut().find(|x| x.name == "A").unwrap().expr = format!("{}", 50 + i % 40);
            });
            r.frames(1);
        }
        for d in tayya_library::designs().iter().skip(round * 40).take(40) {
            r.app().start_from(&crate::thumbs::Source::Library(d));
            r.frames(2);
            r.doc().dirty = false;
            r.app().close_now();
        }
        r.frames(2);
        println!("after {} changes and {} boxes: {} MB", (round + 1) * 150, (round + 1) * 40, used());
    }
}

/// The check before print finds what is wrong, and shows it on the flat box and in 3D.
#[test]
fn the_print_check_shows_where_it_is() {
    let mut r = Run::easy("A20.20.03.01");
    r.app().go_to_step(crate::simple::Step::Artwork);
    // Written across the crease between two sides.
    let across =
        crate::act::object(tayya_model::Geom::Text { at: pt(55.0, 60.0), height: 6.0, angle: 0.0, text: "Fresh tea".into() }, tayya_model::style::ANNOTATION);
    r.app().with_doc(|_, d| d.add_objects("Text", vec![across]));
    r.frames(4);
    let report = r.app().simple.check.report().expect("no report").clone();
    assert_eq!(report.findings.iter().map(|f| f.kind).collect::<Vec<_>>(), [tayya_io::preflight::Kind::TextOnCrease]);
    r.button("Look at 1 problem");
    assert!(r.app().simple.check.open);
    let key = r.app().simple.check.key();
    assert!(key.contains("Fresh tea"));
    r.button("In 3D");
    r.frames(4);
    assert!(r.app().doc().unwrap().is_3d());
    assert_eq!(r.app().simple.check.key(), key, "the mark got lost in 3D");
    // Moved away from the crease, nothing is left to look at.
    r.button("On the flat box");
    let root = r.app().doc().unwrap().root().unwrap();
    r.app().with_doc(|_, d| {
        d.change("Move", |p| p.one_up_mut(root).unwrap().free.iter_mut().for_each(|o| *o = o.transformed(&tayya_geom::Xf::translate(pt(-45.0, 0.0))).remove(0)))
    });
    r.frames(4);
    assert!(r.app().simple.check.report().unwrap().findings.is_empty(), "{:?}", r.app().simple.check.report());
}

#[test]
fn a_picture_for_the_client_is_taken() {
    let mut r = Run::easy("FEFCO 0427");
    r.app().go_to_step(crate::simple::Step::Box3d);
    r.frames(3);
    r.cmd(Cmd::ClientPicture);
    let seen = |r: &mut Run| matches!(&r.app().dialog, Some(crate::dialogs::Dialog::Studio(s)) if s.has_picture());
    let wait = |r: &mut Run| {
        for _ in 0..400 {
            r.frames(1);
            if seen(r) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("no picture came");
    };
    wait(&mut r);
    for name in ["Open and closed", "Gloss", "Clear shadow", "Wide"] {
        r.button(name);
        r.frames(2);
        assert!(!seen(&mut r), "{name} changed nothing");
        wait(&mut r);
    }
    r.button("Cancel");
    r.frames(2);
    assert!(r.app().dialog.is_none());
}

#[test]
fn a_carton_holds_other_boxes_of_the_project() {
    use crate::dialogs::part::add;
    use tayya_model::goods::Spot;
    let mut r = Run::easy("FEFCO 0201");
    r.app().go_to_step(crate::simple::Step::Box3d);
    r.frames(3);
    let before = r.doc().project.clone();
    let tea = tayya_library::designs().iter().find(|d| d.code == "A20.20.03.03").unwrap();
    let (p, id) = tayya_library::open_design(tea, crate::thumbs::default_material(tea.board));
    assert!(add(r.doc(), p, id, "Tea"));
    let id = r.doc().active;
    assert_eq!(r.doc().goods(id)[0].spot, Spot::Inside, "it fits, so it stands inside");
    // It is in the picture, in its own colour, and in every file.
    let f = r.doc().fold(id).unwrap();
    let m = r.doc().model(id).unwrap().clone();
    let body = crate::view3d::body_at(&m, &f, f64::MAX);
    let part: Vec<_> = body.tris.iter().filter(|t| t.panel >= tayya_fold::goods::OTHERS).collect();
    assert!(!part.is_empty() && f.artwork.front.is_some(), "white board stands in a brown carton");
    let on_sheet = part.iter().filter(|t| t.surface != tayya_fold::Surface::Edge);
    assert!(on_sheet.flat_map(|t| t.uv).all(|q| q.x > 0.0 && f.artwork.area.grow(0.1).contains(q)));
    assert!(crate::view3d::web_page(&m, &f, "Carton").is_ok());
    // On top it starts where the carton ends, whatever size the carton gets.
    for h in ["200", "350"] {
        r.doc().change("Size", |p| p.params.set("H", h));
        r.frames(2);
        r.button("On top");
        let top = |r: &mut Run| {
            let (f, m) = (r.doc().fold(id).unwrap(), r.doc().model(id).unwrap().clone());
            let body = crate::view3d::body_at(&m, &f, f64::MAX);
            let z = |others: bool| body.tris.iter().filter(move |t| (t.panel >= tayya_fold::goods::OTHERS) == others).flat_map(|t| t.p).map(|p| p.z);
            (z(false).fold(f64::MIN, f64::max), z(true).fold(f64::MAX, f64::min))
        };
        let (carton, tea) = top(&mut r);
        assert!((carton - tea).abs() < 0.2, "the carton ends at {carton}, the tea box starts at {tea}");
        r.button("Inside");
    }
    r.frames(2);
    r.button("Its sizes and artwork");
    r.frames(3);
    let open = r.doc().root().unwrap();
    assert!(r.doc().project.one_up(open).unwrap().own.is_some(), "the tea box is open");
    assert_eq!(r.doc().table().get("A").unwrap().expr, "70");
    // Taking it out leaves the project as it was.
    r.app().go_to_part(1, crate::simple::Step::Box3d);
    r.frames(3);
    r.button("Take it out");
    assert_eq!(r.doc().project.drawings.len(), before.drawings.len());
}

#[test]
fn glue_shows_on_the_flat_box_in_3d_and_in_its_own_file() {
    let mut r = Run::easy("A20.20.03.03");
    r.app().go_to_step(crate::simple::Step::Box3d);
    r.frames(3);
    r.button("Show where glue goes");
    r.frames(3);
    let root = r.doc().root().unwrap();
    assert!(r.doc().project.one_up(root).unwrap().show_glue);
    let glue = r.doc().glue(root);
    assert_eq!((glue.len(), glue[0].to.len(), glue[0].on.front), (1, 1, true), "one flap, on its printed side");
    // More room at the edges leaves less glue.
    let before = glue[0].area();
    r.doc().change("Glue", |p| p.one_up_mut(root).unwrap().glue_gap = Some(4.0));
    assert!(r.doc().glue(root)[0].area() < before * 0.8);
    // Four lines and a word, on the layer of the glue.
    let lines = crate::glue::lines(&r.doc().glue(root));
    let curves = lines.iter().filter(|o| o.as_curve().is_some()).count();
    assert!(curves >= 4 && lines.iter().all(|o| o.style == tayya_model::style::GLUE), "{curves}");
    r.app().go_to_step(crate::simple::Step::Files);
    r.frames(3);
    r.h.get_by_label("Glue areas of one box: DXF");
    // The flaps that close a glued end keep varnish off the printed side that they stick to.
    let glued = tayya_library::designs().iter().find(|d| d.title.contains("glued ends")).unwrap();
    let mut r = Run::easy(&glued.code);
    let root = r.doc().root().unwrap();
    let names: Vec<_> = r.doc().glue(root).iter().map(|g| (g.on.front, g.to.first().map(|t| t.front))).collect();
    assert!(names.contains(&(false, Some(true))), "{names:?}");
}

#[test]
fn a_roll_and_a_machine_change_what_is_offered() {
    let mut r = Run::easy("A20.20.03.03");
    r.app().prefs.sheets.push(tayya_library::roll());
    r.app().go_to_step(crate::simple::Step::Sheet);
    r.frames(3);
    r.button("Roll 1000");
    let id = r.doc().active;
    let cut = r.doc().derive(id).stats.unwrap();
    let width = |r: &mut Run| match r.doc().kind() {
        Some(tayya_model::DrawingKind::Layout(l)) => l.sheet.w,
        _ => panic!("no layout is open"),
    };
    assert!(width(&mut r) < 1050.0 && cut.roll.is_some_and(|m| m > 10.0), "{cut:?}");
    // A bigger box moves the cut.
    let before = width(&mut r);
    r.doc().change("Size", |p| p.params.set("H", "171"));
    r.app().go_to_step(crate::simple::Step::Size);
    r.app().go_to_step(crate::simple::Step::Sheet);
    r.frames(3);
    crate::panels::details::refill(r.doc());
    assert_ne!(width(&mut r), before);
    // A small press doesn't take this sheet, and only what it takes is offered.
    let press = tayya_library::machines().remove(0);
    r.doc().change("Machine", |p| p.machine = Some(press));
    r.frames(3);
    assert!(r.doc().derive(id).problems.iter().any(|p| p.contains("too big for Press 370 x 520")));
    assert!(r.h.query_by_label("700 x 1000").is_none());
    r.button("350 x 500");
    assert!(r.doc().derive(id).problems.is_empty(), "{:?}", r.doc().derive(id).problems);
}

#[test]
fn similar_boxes_keep_the_size() {
    let mut r = Run::easy("A20.20.03.03");
    r.doc().change("Size", |p| p.params.set("H", "171"));
    r.frames(2);
    r.button("Similar boxes in this size");
    r.frames(3);
    let list = r.app().browser.list();
    let crate::thumbs::Source::Library(d) = &list[2] else { panic!("own designs aren't compared") };
    let made = r.app().browser.open(&list[2], None);
    r.app().start_with(&list[2].clone(), made);
    r.frames(3);
    let root = r.doc().root().unwrap();
    assert_eq!(r.doc().project.drawing(root).unwrap().name, d.code);
    assert!(r.doc().project.params.rows.iter().any(|p| p.name == "H" && p.expr == "171"));
}

#[test]
fn a_number_of_the_board_works_in_formulas_and_costs() {
    let mut r = Run::easy("A20.20.03.03");
    let root = r.doc().root().unwrap();
    r.doc().change("Material", |p| p.one_up_mut(root).unwrap().material.extra.push(("Play".into(), 1.5)));
    r.doc().change("Size", |p| p.params.set("H", "100+2*board_Play"));
    assert_eq!(r.doc().eval(root).values.vars["H"], 103.0);
    r.doc().change("Cost", |p| {
        let i = p.cost.iter().position(|c| c.name == "CostPerBox").unwrap();
        p.cost[i].expr = "board_Play*2".into();
    });
    r.app().go_to_step(crate::simple::Step::Sheet);
    r.frames(3);
    let table = r.doc().cost().unwrap();
    assert!(table.values.contains(&Ok(3.0)), "{:?}", table.values);
}
