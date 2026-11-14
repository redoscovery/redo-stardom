//! Visual theme: PC-98 inspired palette, global egui style, and framed containers.

pub use bevy_egui::egui::Color32;
use bevy_egui::egui::{
    self, CornerRadius, FontFamily, FontId, Margin, Pos2, Rect, Shape, Stroke, StrokeKind,
    TextStyle, Vec2,
};

// ── Palette (loosely based on the YU-NO PC-98 16-colour palette) ──

pub const INK: Color32 = Color32::from_rgb(0x0e, 0x0f, 0x1a);
pub const NAVY: Color32 = Color32::from_rgb(0x1c, 0x1f, 0x3a);
pub const NAVY_MID: Color32 = Color32::from_rgb(0x26, 0x2a, 0x4c);
pub const NAVY_LIGHT: Color32 = Color32::from_rgb(0x34, 0x39, 0x66);
pub const FRAME_DARK: Color32 = Color32::from_rgb(0x3b, 0x3f, 0x66);
pub const FRAME_LIGHT: Color32 = Color32::from_rgb(0x8a, 0x8f, 0xb8);

pub const GOLD: Color32 = Color32::from_rgb(0xff, 0xbb, 0x66);
pub const GOLD_DEEP: Color32 = Color32::from_rgb(0xc9, 0x8a, 0x3a);
pub const ROSE: Color32 = Color32::from_rgb(0xdd, 0x44, 0x55);
pub const PINK: Color32 = Color32::from_rgb(0xff, 0x99, 0xaa);
pub const TEAL: Color32 = Color32::from_rgb(0x33, 0x99, 0x88);
pub const MINT: Color32 = Color32::from_rgb(0x6f, 0xe0, 0xb8);
pub const SKY: Color32 = Color32::from_rgb(0xbb, 0xcc, 0xff);
pub const VIOLET: Color32 = Color32::from_rgb(0x9a, 0x6a, 0xd6);

pub const SKIN: Color32 = Color32::from_rgb(0xff, 0xdd, 0xcc);
pub const SKIN_SHADE: Color32 = Color32::from_rgb(0xee, 0xaa, 0x99);
pub const BROWN: Color32 = Color32::from_rgb(0x77, 0x33, 0x33);

// ── Text colours ──
//
// Every piece of text uses one of these roles, so a screen never reads as a
// patchwork. Accent colours (ROSE, MINT, SKY…) are for icons, buttons, chips
// and effects, not for text.
//
// On dark surfaces (navy, wood, ink):
//   TEXT_HI    names, card titles, hovered/selected items
//   TEXT       body text
//   TEXT_DIM   secondary info, hints, labels
//   TEXT_FAINT disabled
//   GOLD       window/section titles and money
//   UP / DOWN  good / bad changes and warnings
// On paper (report cards, dossier): PAPER_TEXT, PAPER_DIM, PAPER_UP, PAPER_DOWN.
//
// Chips (small tags) take their colour from what they mean, never from
// the subject: CHIP_INFO neutral facts, CHIP_REQ requirements and ranks,
// CHIP_GOOD gains and done states, CHIP_BAD costs and problems.
pub const CHIP_INFO: Color32 = FRAME_LIGHT;
pub const CHIP_REQ: Color32 = GOLD;
pub const CHIP_GOOD: Color32 = MINT;
pub const CHIP_BAD: Color32 = ROSE;
pub const TEXT_HI: Color32 = Color32::WHITE;
pub const TEXT: Color32 = Color32::from_rgb(0xec, 0xe6, 0xda);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x99, 0xaa, 0xbb);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(0x66, 0x70, 0x88);

// Parchment (week report / result cards)
pub const WOOD: Color32 = Color32::from_rgb(0x4a, 0x2c, 0x22);
pub const WOOD_LIGHT: Color32 = Color32::from_rgb(0x8b, 0x5e, 0x3c);
pub const PAPER: Color32 = Color32::from_rgb(0xc8, 0x9a, 0x6a);
pub const PAPER_DARK: Color32 = Color32::from_rgb(0x9a, 0x6c, 0x48);
pub const PAPER_TEXT: Color32 = Color32::from_rgb(0x2a, 0x16, 0x10);
pub const PAPER_DIM: Color32 = Color32::from_rgb(0x5e, 0x3a, 0x26);
pub const PAPER_UP: Color32 = Color32::from_rgb(0x1f, 0x6a, 0x2c);
pub const PAPER_DOWN: Color32 = Color32::from_rgb(0x9c, 0x1c, 0x24);

// Message window (game log)
pub const LOG_BG: Color32 = Color32::from_rgb(0x0f, 0x24, 0x20);
pub const LOG_TEXT: Color32 = Color32::from_rgb(0xb8, 0xf0, 0xd8);

pub const UP: Color32 = Color32::from_rgb(0x66, 0xdd, 0x77);
pub const DOWN: Color32 = Color32::from_rgb(0xff, 0x66, 0x66);

/// Font sizes that are integer multiples of the 12px pixel font's half-size,
/// so glyphs stay crisp on both 1x and 2x displays. One size per role:
/// - `FONT_HUGE`: title cards (main menu, ending, ceremony winner)
/// - `FONT_BIG`: window and modal titles
/// - `FONT_HEADING`: card titles, names, section titles
/// - `FONT_HEADING`: also dialogue lines (AVG box, crisis, renewal talk)
/// - `FONT_BODY`: everything else, numbers and money included
///
/// Title cards may use PINK for the small kicker line above the title.
pub const FONT_BODY: f32 = 12.0;
pub const FONT_HEADING: f32 = 18.0;
pub const FONT_BIG: f32 = 24.0;
pub const FONT_HUGE: f32 = 48.0;

/// Colour for a change that is `good` or not, on dark or on paper.
pub fn delta_color(good: bool, on_paper: bool) -> Color32 {
    match (good, on_paper) {
        (true, false) => UP,
        (false, false) => DOWN,
        (true, true) => PAPER_UP,
        (false, true) => PAPER_DOWN,
    }
}

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Install the global egui style. Called once after fonts are loaded.
pub fn apply_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();

    style.text_styles = [
        (TextStyle::Small, font(FONT_BODY)),
        (TextStyle::Body, font(FONT_BODY)),
        (TextStyle::Button, font(FONT_BODY)),
        (TextStyle::Heading, font(FONT_HEADING)),
        (TextStyle::Monospace, font(FONT_BODY)),
    ]
    .into();

    style.spacing.item_spacing = Vec2::new(6.0, 4.0);
    style.spacing.button_padding = Vec2::new(10.0, 4.0);
    style.spacing.window_margin = Margin::same(12);

    let v = &mut style.visuals;
    *v = egui::Visuals::dark();
    v.override_text_color = None;
    v.panel_fill = NAVY;
    v.window_fill = NAVY;
    v.extreme_bg_color = INK;
    v.faint_bg_color = NAVY_MID;
    v.window_stroke = Stroke::new(2.0, FRAME_LIGHT);
    v.window_corner_radius = CornerRadius::ZERO;
    v.menu_corner_radius = CornerRadius::ZERO;
    v.window_shadow = egui::Shadow::NONE;
    v.popup_shadow = egui::Shadow::NONE;
    v.selection.bg_fill = ROSE;
    v.selection.stroke = Stroke::new(1.0, TEXT);
    v.hyperlink_color = GOLD;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = NAVY;
    w.noninteractive.weak_bg_fill = NAVY;
    w.noninteractive.bg_stroke = Stroke::new(1.0, FRAME_DARK);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    w.noninteractive.corner_radius = CornerRadius::ZERO;

    w.inactive.bg_fill = NAVY_LIGHT;
    w.inactive.weak_bg_fill = NAVY_LIGHT;
    w.inactive.bg_stroke = Stroke::new(1.0, FRAME_LIGHT);
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    w.inactive.corner_radius = CornerRadius::ZERO;

    w.hovered.bg_fill = Color32::from_rgb(0x4a, 0x50, 0x88);
    w.hovered.weak_bg_fill = Color32::from_rgb(0x4a, 0x50, 0x88);
    w.hovered.bg_stroke = Stroke::new(2.0, GOLD);
    w.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    w.hovered.corner_radius = CornerRadius::ZERO;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = ROSE;
    w.active.weak_bg_fill = ROSE;
    w.active.bg_stroke = Stroke::new(2.0, GOLD);
    w.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    w.active.corner_radius = CornerRadius::ZERO;
    w.active.expansion = 0.0;

    w.open = w.active;

    ctx.set_style(style);
}

// ── Framed containers ──

/// A boxed region with a double border and gold corner studs, like the
/// carved frames around PC-98 status screens. Returns the inner response.
pub fn boxed<R>(
    ui: &mut egui::Ui,
    fill: Color32,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let resp = egui::Frame::new()
        .fill(fill)
        .inner_margin(Margin::same(10))
        .outer_margin(Margin::same(2))
        .show(ui, add_contents);
    paint_border(
        ui.painter(),
        resp.response.rect,
        FRAME_DARK,
        FRAME_LIGHT,
        GOLD,
    );
    resp
}

/// Like [`boxed`] but with a title plate on the top edge.
pub fn titled<R>(
    ui: &mut egui::Ui,
    title: &str,
    fill: Color32,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let resp = egui::Frame::new()
        .fill(fill)
        .inner_margin(Margin {
            left: 10,
            right: 10,
            top: 16,
            bottom: 10,
        })
        .outer_margin(Margin {
            left: 2,
            right: 2,
            top: 9,
            bottom: 2,
        })
        .show(ui, add_contents);
    let rect = resp.response.rect;
    let painter = ui.painter();
    paint_border(painter, rect, FRAME_DARK, FRAME_LIGHT, GOLD);
    title_plate(
        painter,
        Pos2::new(rect.left() + 14.0, rect.top()),
        title,
        NAVY_LIGHT,
        GOLD,
    );
    resp
}

/// Draw a small label plate centred vertically on `left_mid.y`.
pub fn title_plate(
    painter: &egui::Painter,
    left_mid: Pos2,
    title: &str,
    fill: Color32,
    text: Color32,
) {
    let galley = painter.layout_no_wrap(title.to_string(), font(FONT_BODY), text);
    let size = galley.size() + Vec2::new(16.0, 4.0);
    let rect = Rect::from_min_size(Pos2::new(left_mid.x, left_mid.y - size.y / 2.0), size);
    painter.rect_filled(rect, 0.0, fill);
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, GOLD_DEEP), StrokeKind::Inside);
    painter.galley(rect.min + Vec2::new(8.0, 2.0), galley, text);
}

/// Double border with diamond studs at the corners.
pub fn paint_border(
    painter: &egui::Painter,
    rect: Rect,
    outer: Color32,
    inner: Color32,
    stud: Color32,
) {
    painter.rect_stroke(rect, 0.0, Stroke::new(3.0, outer), StrokeKind::Inside);
    painter.rect_stroke(
        rect.shrink(3.0),
        0.0,
        Stroke::new(1.0, inner),
        StrokeKind::Inside,
    );
    for corner in [
        rect.left_top(),
        rect.right_top(),
        rect.left_bottom(),
        rect.right_bottom(),
    ] {
        diamond(painter, corner, 4.0, stud);
    }
}

pub fn diamond(painter: &egui::Painter, center: Pos2, r: f32, color: Color32) {
    painter.add(Shape::convex_polygon(
        vec![
            center + Vec2::new(0.0, -r),
            center + Vec2::new(r, 0.0),
            center + Vec2::new(0.0, r),
            center + Vec2::new(-r, 0.0),
        ],
        color,
        Stroke::new(1.0, INK),
    ));
}

/// Scale a colour's brightness (0.0 = black, 1.0 = unchanged).
pub fn shade(c: Color32, k: f32) -> Color32 {
    Color32::from_rgb(
        (c.r() as f32 * k).min(255.0) as u8,
        (c.g() as f32 * k).min(255.0) as u8,
        (c.b() as f32 * k).min(255.0) as u8,
    )
}

/// Linear interpolation between two colours.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}
