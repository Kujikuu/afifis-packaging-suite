//! Colours, fonts and spacing of the whole program.

use crate::brand::{BLACK, LIGHT, STONE};
use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Vec2, Visuals};
use std::sync::{Arc, OnceLock};

/// The four sizes of text: beside something, in tables and dialogs, in the easy view, over a part.
pub const NOTE: f32 = 12.0;
pub const TEXT: f32 = 13.0;
pub const LARGE: f32 = 14.0;
pub const HEAD: f32 = 16.0;

pub struct Palette {
    /// Behind toolbars and menus.
    pub chrome: Color32,
    /// Tables and dialogs.
    pub panel: Color32,
    /// Where drawings are.
    pub canvas: Color32,
    pub canvas3d: [u8; 3],
    pub field: Color32,
    /// Thin lines between areas.
    pub line: Color32,
    pub grid: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub accent: Color32,
    /// Text and ticks on the accent.
    pub on_accent: Color32,
    /// Behind what is chosen in a list or a row of tools.
    pub accent_soft: Color32,
    /// What is selected or being drawn.
    pub pick: Color32,
    /// A band behind selected lines. It tells them apart from lines that are black by themselves.
    pub halo: Color32,
    pub hover: Color32,
    /// Buttons, except for the one main button.
    pub button: Color32,
    pub good: Color32,
    pub bad: Color32,
    pub warn: Color32,
}

const fn grey(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Black, stone and light, as in the logo. What is chosen is black or stone; colour is left for
/// the lines of the box and for what is wrong.
fn light() -> Palette {
    Palette {
        chrome: grey(247, 247, 245),
        panel: grey(255, 255, 255),
        canvas: grey(255, 255, 255),
        canvas3d: [LIGHT.r(), LIGHT.g(), LIGHT.b()],
        field: grey(255, 255, 255),
        line: grey(221, 221, 217),
        grid: grey(238, 238, 235),
        ink: BLACK,
        muted: grey(92, 92, 88),
        accent: BLACK,
        on_accent: grey(255, 255, 255),
        accent_soft: grey(214, 214, 209),
        pick: BLACK,
        halo: STONE,
        hover: grey(240, 240, 237),
        button: LIGHT,
        good: grey(20, 128, 74),
        bad: grey(196, 43, 28),
        warn: grey(168, 98, 0),
    }
}

fn dark() -> Palette {
    Palette {
        chrome: grey(40, 40, 39),
        panel: grey(30, 30, 29),
        canvas: grey(23, 23, 22),
        canvas3d: [50, 50, 48],
        field: grey(20, 20, 19),
        line: grey(66, 66, 63),
        grid: grey(37, 37, 35),
        ink: LIGHT,
        muted: grey(166, 166, 161),
        accent: LIGHT,
        on_accent: BLACK,
        accent_soft: grey(84, 84, 80),
        pick: grey(255, 255, 255),
        halo: grey(96, 96, 91),
        hover: grey(56, 56, 54),
        button: grey(54, 54, 52),
        good: grey(92, 196, 138),
        bad: grey(244, 118, 104),
        warn: grey(232, 172, 82),
    }
}

pub fn pal(ui: &egui::Ui) -> &'static Palette {
    of(ui.visuals().dark_mode)
}

pub fn of(dark: bool) -> &'static Palette {
    static BOTH: OnceLock<[Palette; 2]> = OnceLock::new();
    &BOTH.get_or_init(|| [light(), self::dark()])[usize::from(dark)]
}

/// Colour of a drawing style on this background. Very dark lines are lightened on the dark canvas.
pub fn drawing_color(c: [u8; 3], dark: bool) -> Color32 {
    if !dark {
        return Color32::from_rgb(c[0], c[1], c[2]);
    }
    let lift = |v: u8| (90.0 + f32::from(v) * 0.65) as u8;
    Color32::from_rgb(lift(c[0]), lift(c[1]), lift(c[2]))
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    let add = |f: &mut FontDefinitions, name: &str, data: &'static [u8]| {
        f.font_data.insert(name.into(), Arc::new(FontData::from_static(data)));
    };
    add(&mut f, "latin", tayya_text::LATIN);
    add(&mut f, "latin-strong", include_bytes!("../assets/Geist-SemiBold.ttf"));
    add(&mut f, "digits", include_bytes!("../assets/Geist-Digits.ttf"));
    add(&mut f, "arabic", tayya_text::ARABIC);
    add(&mut f, "arabic-strong", tayya_text::ARABIC_STRONG);
    // These two help out with what the others don't have.
    add(&mut f, "more-latin", tayya_text::MORE_LATIN);
    add(&mut f, "more-arabic", tayya_text::MORE_ARABIC);
    let last = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let list = |first: &[&str]| -> Vec<String> {
        let ours = first.iter().copied().chain(["latin", "arabic", "more-latin", "more-arabic"]);
        ours.map(String::from).chain(last.iter().cloned()).collect()
    };
    f.families.insert(FontFamily::Proportional, list(&[]));
    f.families.insert(strong_family(), list(&["latin-strong", "arabic-strong"]));
    f.families.insert(FontFamily::Name("figures".into()), list(&["digits"]));
    add(&mut f, "icons", crate::icons::FONT);
    f.families.insert(crate::icons::family(), vec!["icons".into()]);
    f.families.entry(FontFamily::Monospace).or_default().push("arabic".into());
    ctx.set_fonts(f);
}

pub fn strong_family() -> FontFamily {
    FontFamily::Name("strong".into())
}

/// For boxes with numbers: all digits are equally wide, so they line up and don't move while typing.
pub fn figures(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("figures".into()))
}

/// Heavier text for titles and table heads.
pub fn strong(size: f32) -> FontId {
    FontId::new(size, strong_family())
}

/// For boxes with text to type in: they have an edge, and it darkens under the mouse.
pub fn field<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let p = pal(ui);
    let edge = |ui: &mut egui::Ui, line: Stroke, over: Stroke| {
        let w = &mut ui.visuals_mut().widgets;
        (w.inactive.bg_stroke, w.hovered.bg_stroke) = (line, over);
    };
    edge(ui, Stroke::new(1.0, p.line), Stroke::new(1.0, p.muted));
    let r = add(ui);
    edge(ui, Stroke::NONE, Stroke::NONE);
    r
}

/// For sliders: the part that is done is black, and so is the edge of the handle.
pub fn slider(ui: &mut egui::Ui, s: egui::Slider<'_>) -> egui::Response {
    let p = pal(ui);
    let old = ui.visuals().clone();
    let v = ui.visuals_mut();
    v.selection.bg_fill = p.accent;
    v.widgets.inactive.bg_fill = p.line;
    v.override_text_color = Some(p.ink);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
        w.fg_stroke = Stroke::new(2.0, p.accent);
    }
    (v.widgets.hovered.bg_fill, v.widgets.active.bg_fill) = (p.panel, p.panel);
    let r = ui.add(s);
    *ui.visuals_mut() = old;
    r
}

pub fn apply(ctx: &egui::Context, dark: bool) {
    let p = of(dark);
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    let mut v = if dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = p.chrome;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.field;
    v.faint_bg_color = if dark { grey(37, 37, 36) } else { grey(250, 250, 249) };
    v.window_stroke = Stroke::new(1.0, p.line);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(6);
    let shadow = |a| Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(a) };
    v.window_shadow = shadow(if dark { 120 } else { 36 });
    v.popup_shadow = Shadow { offset: [0, 3], blur: 12, spread: 0, color: Color32::from_black_alpha(if dark { 110 } else { 28 }) };
    v.selection.bg_fill = p.accent_soft;
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.hyperlink_color = p.accent;
    v.override_text_color = None;
    v.indent_has_left_vline = false;
    v.button_frame = true;
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    let w = &mut v.widgets;
    let r = CornerRadius::same(6);
    for x in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        x.corner_radius = r;
        x.expansion = 0.0;
        x.fg_stroke = Stroke::new(1.0, p.ink);
        x.bg_stroke = Stroke::new(1.0, p.line);
    }
    w.noninteractive.bg_fill = p.panel;
    w.noninteractive.weak_bg_fill = p.panel;
    w.inactive.bg_fill = if dark { grey(74, 74, 71) } else { STONE };
    // Buttons are grey areas without an edge. Only boxes for typing have one, see `field`.
    let over = if dark { grey(68, 68, 65) } else { grey(225, 225, 221) };
    w.inactive.weak_bg_fill = p.button;
    w.hovered.bg_fill = over;
    w.hovered.weak_bg_fill = over;
    for x in [&mut w.inactive, &mut w.hovered, &mut w.open] {
        x.bg_stroke = Stroke::NONE;
    }
    w.active.bg_fill = p.accent_soft;
    w.active.weak_bg_fill = p.accent_soft;
    w.active.bg_stroke = Stroke::NONE;
    w.open.bg_fill = over;
    w.open.weak_bg_fill = over;
    ctx.set_visuals(v);

    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = Vec2::new(6.0, 5.0);
        s.spacing.button_padding = Vec2::new(9.0, 3.0);
        s.spacing.interact_size = Vec2::new(24.0, 24.0);
        s.spacing.menu_margin = Margin::same(5);
        s.spacing.window_margin = Margin::same(0);
        s.spacing.icon_width = 15.0;
        s.spacing.icon_width_inner = 9.0;
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.spacing.scroll.bar_width = 9.0;
        s.spacing.scroll.floating = false;
        s.spacing.text_edit_width = 90.0;
        s.interaction.tooltip_delay = 0.35;
        s.interaction.selectable_labels = false;
        s.visuals.text_cursor.stroke.width = crate::mirror::CURSOR;
        s.text_styles = [
            (TextStyle::Small, FontId::proportional(NOTE)),
            (TextStyle::Body, FontId::proportional(TEXT)),
            (TextStyle::Button, FontId::proportional(TEXT)),
            (TextStyle::Monospace, FontId::monospace(TEXT)),
            (TextStyle::Heading, strong(HEAD)),
        ]
        .into();
    });
}
