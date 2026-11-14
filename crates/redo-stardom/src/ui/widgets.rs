//! Reusable game-styled widgets: pixel icons, meters, radar charts,
//! procedural portraits, menu tiles and painted backdrops.

use bevy_egui::egui::{
    self, Align2, Color32, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Vec2,
};

use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};

use super::theme::{self, *};

// ── Character portraits ──

/// Painted portraits registered with egui, keyed by display name (texture, pixel size).
static PORTRAITS: LazyLock<RwLock<HashMap<String, (egui::TextureId, Vec2)>>> =
    LazyLock::new(Default::default);

pub fn register_portrait(name: &str, texture: egui::TextureId, size: Vec2) {
    if let Ok(mut map) = PORTRAITS.write() {
        map.insert(name.to_string(), (texture, size));
    }
}

fn portrait_texture(name: &str) -> Option<(egui::TextureId, Vec2)> {
    PORTRAITS.read().ok()?.get(name).copied()
}

// ── Formatting ──

/// `1234567` → `$1,234,567`, negative values keep the sign in front.
pub fn money(v: i64) -> String {
    let digits = v.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if v < 0 {
        format!("-${out}")
    } else {
        format!("${out}")
    }
}

/// Deterministic 64-bit hash of a string (FNV-1a), used to derive looks from names.
pub fn name_seed(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

// ── Pixel icons (9×9 bitmaps: '#' = main colour, '+' = highlight) ──

pub type Icon = [&'static str; 9];

pub const ICON_PLANE: Icon = [
    "....#....",
    "...###...",
    "...###...",
    ".#######.",
    "#########",
    "...###...",
    "...###...",
    "..#####..",
    ".........",
];
pub const ICON_NOTE: Icon = [
    "....###..",
    "....#.##.",
    "....#..#.",
    "....#....",
    "....#....",
    "..###....",
    ".####....",
    ".###.....",
    ".........",
];
pub const ICON_DUMBBELL: Icon = [
    ".........",
    ".#.....#.",
    "##.....##",
    "##.....##",
    "#########",
    "##.....##",
    "##.....##",
    ".#.....#.",
    ".........",
];
pub const ICON_COIN: Icon = [
    "..#####..",
    ".#+++++#.",
    "#++###++#",
    "#++#++++#",
    "#++###++#",
    "#++++#++#",
    "#++###++#",
    ".#+++++#.",
    "..#####..",
];
pub const ICON_MOON: Icon = [
    "..####...",
    ".##+.....",
    "##+......",
    "##+......",
    "##+......",
    "##+......",
    ".##+.....",
    "..####...",
    ".........",
];
pub const ICON_STAR: Icon = [
    "....#....",
    "....#....",
    "...###...",
    "#########",
    ".#######.",
    "..#####..",
    "..##.##..",
    ".##...##.",
    "#.......#",
];
pub const ICON_PERSON: Icon = [
    "...###...",
    "..#####..",
    "..#####..",
    "...###...",
    ".#######.",
    "#########",
    "#########",
    "#########",
    ".........",
];
pub const ICON_BAG: Icon = [
    "...###...",
    "..#...#..",
    "..#...#..",
    "#########",
    "#+++++++#",
    "#+++++++#",
    "#+++++++#",
    "#########",
    ".........",
];
pub const ICON_HEART: Icon = [
    ".##...##.",
    "####.####",
    "#########",
    "#########",
    ".#######.",
    "..#####..",
    "...###...",
    "....#....",
    ".........",
];
pub const ICON_CAMERA: Icon = [
    ".........",
    "######...",
    "#++++#.##",
    "#++++####",
    "#++++####",
    "#++++#.##",
    "######...",
    ".#...#...",
    "#.....#..",
];
pub const ICON_DRESS: Icon = [
    "..#...#..",
    "..##.##..",
    "...###...",
    "..#####..",
    "...###...",
    "..#####..",
    ".#######.",
    "#########",
    ".........",
];
pub const ICON_PEN: Icon = [
    ".......##",
    "......###",
    ".....###.",
    "....###..",
    "...###...",
    "..###....",
    ".##......",
    "#........",
    ".........",
];
pub const ICON_MIC: Icon = [
    "..###....",
    ".#+++#...",
    ".#+++#...",
    ".#+++#...",
    "..###....",
    "...#.....",
    "...#.....",
    "..###....",
    ".........",
];
pub const ICON_WARNING: Icon = [
    "....#....",
    "...###...",
    "...#+#...",
    "..##+##..",
    "..##+##..",
    ".###.###.",
    ".###+###.",
    "#########",
    ".........",
];

/// Paint a pixel icon filling `rect` (kept square, centred).
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: &Icon, main: Color32, light: Color32) {
    let side = rect.width().min(rect.height());
    let cell = (side / 9.0).floor().max(1.0);
    let origin = rect.center() - Vec2::splat(cell * 4.5);
    for (y, row) in icon.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            let color = match ch {
                '#' => main,
                '+' => light,
                _ => continue,
            };
            let min = origin + Vec2::new(x as f32 * cell, y as f32 * cell);
            painter.rect_filled(Rect::from_min_size(min, Vec2::splat(cell)), 0.0, color);
        }
    }
}

/// Allocate space for an icon inline with text.
pub fn icon(ui: &mut egui::Ui, icon: &Icon, size: f32, main: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon(
        ui.painter(),
        rect,
        icon,
        main,
        theme::mix(main, Color32::WHITE, 0.5),
    );
    resp
}

// ── Meters ──

/// Segmented pixel meter: `label [▮▮▮▮▮▯▯▯] value`.
pub fn meter(
    ui: &mut egui::Ui,
    label: &str,
    value: f32,
    max: f32,
    text: &str,
    color: Color32,
    width: f32,
) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [44.0, 14.0],
            egui::Label::new(egui::RichText::new(label).color(TEXT_DIM)),
        );
        let bar_w = (width - 44.0 - 52.0).max(40.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 12.0), Sense::hover());
        paint_meter(ui.painter(), rect, (value / max).clamp(0.0, 1.0), color);
        ui.add_sized(
            [44.0, 14.0],
            egui::Label::new(egui::RichText::new(text).color(TEXT)),
        );
    });
}

pub fn paint_meter(painter: &egui::Painter, rect: Rect, frac: f32, color: Color32) {
    painter.rect_filled(rect, 0.0, INK);
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, FRAME_DARK), StrokeKind::Inside);
    let inner = rect.shrink(2.0);
    let seg = 4.0;
    let n = (inner.width() / seg).floor() as usize;
    let lit = (frac * n as f32).round() as usize;
    for i in 0..n {
        let x = inner.left() + i as f32 * seg;
        let r = Rect::from_min_size(
            Pos2::new(x, inner.top()),
            Vec2::new(seg - 1.0, inner.height()),
        );
        if i < lit {
            painter.rect_filled(r, 0.0, color);
            // top highlight row for a bevelled look
            painter.rect_filled(
                Rect::from_min_size(r.min, Vec2::new(r.width(), 1.0)),
                0.0,
                theme::mix(color, Color32::WHITE, 0.45),
            );
        } else {
            painter.rect_filled(r, 0.0, theme::shade(color, 0.18));
        }
    }
}

/// Bipolar spectrum bar for −100..100 values with labels at both ends.
pub fn spectrum(ui: &mut egui::Ui, left: &str, right: &str, value: i32, width: f32) {
    ui.horizontal(|ui| {
        let lw = 30.0;
        let left_col = if value < 0 { TEXT } else { TEXT_FAINT };
        let right_col = if value > 0 { TEXT } else { TEXT_FAINT };
        ui.add_sized(
            [lw, 14.0],
            egui::Label::new(egui::RichText::new(left).color(left_col)),
        );
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(width - lw * 2.0 - 12.0, 12.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 0.0, INK);
        p.rect_stroke(rect, 0.0, Stroke::new(1.0, FRAME_DARK), StrokeKind::Inside);
        let mid = rect.center().x;
        let t = (value as f32 / 100.0).clamp(-1.0, 1.0);
        let x = mid + t * (rect.width() / 2.0 - 3.0);
        let fill_rect = Rect::from_x_y_ranges(mid.min(x)..=mid.max(x), rect.shrink(3.0).y_range());
        p.rect_filled(fill_rect, 0.0, if value < 0 { SKY } else { PINK });
        p.line_segment(
            [Pos2::new(mid, rect.top()), Pos2::new(mid, rect.bottom())],
            Stroke::new(1.0, FRAME_LIGHT),
        );
        theme::diamond(p, Pos2::new(x, rect.center().y), 5.0, GOLD);
        ui.add_sized(
            [lw, 14.0],
            egui::Label::new(egui::RichText::new(right).color(right_col)),
        );
    });
}

// ── Radar chart ──

/// Radar ("spider") chart. Values are fractions 0..=1.
pub fn radar(
    ui: &mut egui::Ui,
    size: f32,
    axes: &[(&str, f32, String)],
    color: Color32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let r = size / 2.0 - 30.0;
    let n = axes.len();
    let dir = |i: usize| {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / n as f32;
        Vec2::new(a.cos(), a.sin())
    };

    // backdrop rings
    for ring in 1..=4 {
        let k = ring as f32 / 4.0;
        let pts: Vec<Pos2> = (0..n).map(|i| c + dir(i) * r * k).collect();
        if ring == 4 {
            p.add(Shape::convex_polygon(
                pts.clone(),
                theme::shade(color, 0.16),
                Stroke::NONE,
            ));
        }
        p.add(Shape::closed_line(
            pts,
            Stroke::new(1.0, theme::shade(color, 0.45)),
        ));
    }
    for i in 0..n {
        p.line_segment(
            [c, c + dir(i) * r],
            Stroke::new(1.0, theme::shade(color, 0.35)),
        );
    }

    // value polygon as a triangle fan (shape may be concave)
    let pts: Vec<Pos2> = axes
        .iter()
        .enumerate()
        .map(|(i, (_, v, _))| c + dir(i) * r * v.clamp(0.04, 1.0))
        .collect();
    let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 150);
    for i in 0..n {
        p.add(Shape::convex_polygon(
            vec![c, pts[i], pts[(i + 1) % n]],
            fill,
            Stroke::NONE,
        ));
    }
    p.add(Shape::closed_line(
        pts.clone(),
        Stroke::new(2.0, theme::mix(color, Color32::WHITE, 0.4)),
    ));
    for pt in &pts {
        p.rect_filled(
            Rect::from_center_size(*pt, Vec2::splat(4.0)),
            0.0,
            Color32::WHITE,
        );
    }

    // labels
    for (i, (label, _, value)) in axes.iter().enumerate() {
        let d = dir(i);
        let pos = c + d * (r + 10.0);
        let anchor = if d.x > 0.3 {
            Align2::LEFT_CENTER
        } else if d.x < -0.3 {
            Align2::RIGHT_CENTER
        } else {
            Align2::CENTER_CENTER
        };
        p.text(
            pos - Vec2::new(0.0, 6.0),
            anchor,
            *label,
            theme::font(FONT_SMALL),
            TEXT,
        );
        p.text(
            pos + Vec2::new(0.0, 7.0),
            anchor,
            value,
            theme::font(FONT_SMALL),
            theme::mix(color, Color32::WHITE, 0.5),
        );
    }
    resp
}

// ── Procedural pixel portrait ──

const HAIR_COLORS: [Color32; 8] = [
    Color32::from_rgb(0x2a, 0x22, 0x30),
    Color32::from_rgb(0x5a, 0x34, 0x28),
    Color32::from_rgb(0xe0, 0x6a, 0x90),
    Color32::from_rgb(0xe8, 0xc0, 0x60),
    Color32::from_rgb(0x50, 0x60, 0xb0),
    Color32::from_rgb(0x9a, 0x50, 0x3a),
    Color32::from_rgb(0xc8, 0xc8, 0xd8),
    Color32::from_rgb(0x30, 0x80, 0x70),
];
const EYE_COLORS: [Color32; 5] = [
    Color32::from_rgb(0x40, 0x50, 0xb0),
    Color32::from_rgb(0x70, 0x40, 0x30),
    Color32::from_rgb(0x30, 0x90, 0x70),
    Color32::from_rgb(0xb0, 0x40, 0x70),
    Color32::from_rgb(0x50, 0x40, 0x60),
];
const CLOTH_COLORS: [Color32; 6] = [
    Color32::from_rgb(0xf0, 0xf0, 0xf0),
    Color32::from_rgb(0x30, 0x3a, 0x70),
    Color32::from_rgb(0xc0, 0x40, 0x50),
    Color32::from_rgb(0x40, 0x90, 0x80),
    Color32::from_rgb(0x30, 0x30, 0x38),
    Color32::from_rgb(0xe0, 0xa0, 0x50),
];

/// Clothing colour for an outfit, derived from its name.
pub fn outfit_color(name: &str) -> Color32 {
    CLOTH_COLORS[(name_seed(name) % CLOTH_COLORS.len() as u64) as usize]
}

#[derive(Clone, Copy, PartialEq)]
enum Px {
    Empty,
    HairBack,
    Skin,
    SkinShade,
    Hair,
    HairLight,
    Eye,
    EyeLight,
    Blush,
    Mouth,
    Cloth,
    ClothShade,
    Collar,
}

/// Draw a 24×28 pixel bust whose look is derived from `seed`.
/// `stress` (0..100) changes the expression; `cloth` overrides the outfit colour.
pub fn paint_portrait(
    painter: &egui::Painter,
    rect: Rect,
    seed: u64,
    stress: i32,
    cloth: Option<Color32>,
) {
    const W: usize = 24;
    const H: usize = 28;
    let hair = HAIR_COLORS[(seed % 8) as usize];
    let eye = EYE_COLORS[((seed >> 8) % 5) as usize];
    let cloth = cloth.unwrap_or(CLOTH_COLORS[((seed >> 16) % 6) as usize]);
    let long_hair = !(seed >> 24).is_multiple_of(3);
    let side_tail = (seed >> 28).is_multiple_of(4);

    let mut g = [[Px::Empty; W]; H];
    let inside = |x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32| {
        let dx = (x - cx) / rx;
        let dy = (y - cy) / ry;
        dx * dx + dy * dy <= 1.0
    };

    for (y, row) in g.iter_mut().enumerate() {
        for (x, px) in row.iter_mut().enumerate() {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // body / shoulders
            if fy >= 22.0 && inside(fx, fy, 12.0, 30.0, 11.5, 9.0) {
                *px = if !(8.0..=16.0).contains(&fx) {
                    Px::ClothShade
                } else {
                    Px::Cloth
                };
                if (fy < 24.0) && (9.0..15.0).contains(&fx) {
                    *px = Px::Collar;
                }
            }
            // back hair
            if inside(fx, fy, 12.0, 11.0, 8.5, 9.0)
                || (long_hair
                    && fy > 10.0
                    && fy < 25.0
                    && ((3.5..7.0).contains(&fx) || (17.0..20.5).contains(&fx)))
                || (side_tail && inside(fx, fy, 20.5, 13.0, 2.5, 6.0))
            {
                *px = Px::HairBack;
            }
            // neck
            if (10.0..14.0).contains(&fx) && (17.0..23.0).contains(&fy) {
                *px = Px::SkinShade;
            }
            // face
            if inside(fx, fy, 12.0, 12.5, 6.2, 7.0) {
                *px = if fx > 16.0 { Px::SkinShade } else { Px::Skin };
            }
            // bangs: jagged fringe across the top of the face
            let fringe = 8.0 + [0.0, 1.0, 2.0, 1.0][x % 4];
            if inside(fx, fy, 12.0, 8.0, 7.6, 5.2) && fy < fringe {
                *px = if (y == 3 || y == 4) && (8..12).contains(&x) {
                    Px::HairLight
                } else {
                    Px::Hair
                };
            }
        }
    }
    // face features
    for (ex, ey) in [(8usize, 12usize), (14, 12)] {
        g[ey][ex] = Px::Eye;
        g[ey][ex + 1] = Px::Eye;
        g[ey + 1][ex] = Px::Eye;
        g[ey + 1][ex + 1] = Px::Eye;
        g[ey][ex] = Px::EyeLight;
    }
    if stress < 60 {
        g[15][7] = Px::Blush;
        g[15][16] = Px::Blush;
    }
    if stress >= 70 {
        // frown
        g[16][11] = Px::Mouth;
        g[16][12] = Px::Mouth;
        g[17][10] = Px::Mouth;
        g[17][13] = Px::Mouth;
    } else if stress >= 40 {
        g[17][11] = Px::Mouth;
        g[17][12] = Px::Mouth;
    } else {
        // smile
        g[16][10] = Px::Mouth;
        g[17][11] = Px::Mouth;
        g[17][12] = Px::Mouth;
        g[16][13] = Px::Mouth;
    }

    let color = |px: Px| match px {
        Px::Empty => Color32::TRANSPARENT,
        Px::HairBack => theme::shade(hair, 0.7),
        Px::Hair => hair,
        Px::HairLight => theme::mix(hair, Color32::WHITE, 0.45),
        Px::Skin => SKIN,
        Px::SkinShade => SKIN_SHADE,
        Px::Eye => eye,
        Px::EyeLight => Color32::WHITE,
        Px::Blush => PINK,
        Px::Mouth => BROWN,
        Px::Cloth => cloth,
        Px::ClothShade => theme::shade(cloth, 0.75),
        Px::Collar => Color32::WHITE,
    };

    let cell = (rect.width() / W as f32).min(rect.height() / H as f32);
    let origin = rect.center() - Vec2::new(cell * W as f32, cell * H as f32) / 2.0;
    let outline = theme::shade(hair, 0.3);
    for y in 0..H {
        for x in 0..W {
            let px = g[y][x];
            let min = origin + Vec2::new(x as f32 * cell, y as f32 * cell);
            let r = Rect::from_min_size(min, Vec2::splat(cell + 0.5));
            if px == Px::Empty {
                // 1-pixel outline around the silhouette
                let neighbour = [(0i32, 1i32), (0, -1), (1, 0), (-1, 0)]
                    .iter()
                    .any(|(dx, dy)| {
                        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                        nx >= 0
                            && ny >= 0
                            && (nx as usize) < W
                            && (ny as usize) < H
                            && g[ny as usize][nx as usize] != Px::Empty
                    });
                if neighbour {
                    painter.rect_filled(r, 0.0, outline);
                }
                continue;
            }
            painter.rect_filled(r, 0.0, color(px));
        }
    }
    // sweat drop when stressed
    if stress >= 70 {
        let d = origin + Vec2::new(19.0 * cell, 7.0 * cell);
        painter.rect_filled(
            Rect::from_min_size(d, Vec2::new(cell, cell * 2.0)),
            0.0,
            SKY,
        );
    }
}

/// Dithered backdrop behind a portrait (50% checkerboard of two colours).
pub fn paint_dither(painter: &egui::Painter, rect: Rect, a: Color32, b: Color32, cell: f32) {
    painter.rect_filled(rect, 0.0, a);
    let cols = (rect.width() / cell).ceil() as usize;
    let rows = (rect.height() / cell).ceil() as usize;
    for y in 0..rows {
        for x in 0..cols {
            if (x + y) % 2 == 0 {
                continue;
            }
            let min = rect.min + Vec2::new(x as f32 * cell, y as f32 * cell);
            let r = Rect::from_min_size(min, Vec2::splat(cell)).intersect(rect);
            painter.rect_filled(r, 0.0, b);
        }
    }
}

/// A framed portrait card. Returns the response of the whole card.
pub fn portrait(
    ui: &mut egui::Ui,
    size: Vec2,
    name: &str,
    stress: i32,
    cloth: Option<Color32>,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    let seed = name_seed(name);
    let bg = [
        NAVY_LIGHT,
        Color32::from_rgb(0x4a, 0x2a, 0x4a),
        Color32::from_rgb(0x22, 0x40, 0x48),
    ][(seed >> 32) as usize % 3];
    let dither_cell = (size.x / 48.0).max(2.0).round();
    paint_dither(p, rect, bg, theme::shade(bg, 0.7), dither_cell);
    let inner = rect.shrink(size.x * 0.04);
    if let Some((tex, px)) = portrait_texture(name) {
        // Head-and-shoulders crop of the full bust, keeping the frame's aspect.
        let v = ((inner.height() / inner.width()) * (px.x / px.y)).min(1.0);
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, v));
        p.image(tex, inner, uv, Color32::WHITE);
    } else {
        paint_portrait(p, inner, seed, stress, cloth);
    }
    theme::paint_border(p, rect, FRAME_DARK, FRAME_LIGHT, GOLD);
    resp
}

// ── Menu tiles & chips ──

/// A large square-ish menu tile with a pixel icon and a caption, in the style of
/// PC-98 command menus. Returns the click response.
#[allow(clippy::too_many_arguments)]
pub fn tile(
    ui: &mut egui::Ui,
    size: Vec2,
    icon: &Icon,
    label: &str,
    sub: &str,
    accent: Color32,
    selected: bool,
    enabled: bool,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let p = ui.painter();
    let hovered = enabled && resp.hovered();
    let bg = if !enabled {
        theme::shade(NAVY_MID, 0.8)
    } else if selected {
        theme::shade(accent, 0.45)
    } else if hovered {
        NAVY_LIGHT
    } else {
        NAVY_MID
    };
    p.rect_filled(rect, 0.0, bg);
    let edge = if selected || hovered {
        GOLD
    } else {
        FRAME_DARK
    };
    p.rect_stroke(rect, 0.0, Stroke::new(2.0, edge), StrokeKind::Inside);
    if selected {
        p.rect_stroke(
            rect.shrink(4.0),
            0.0,
            Stroke::new(1.0, accent),
            StrokeKind::Inside,
        );
    }
    let icon_col = if enabled { accent } else { TEXT_FAINT };
    let icon_size = (size.y * 0.42).min(36.0);
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 8.0 + icon_size / 2.0),
        Vec2::splat(icon_size),
    );
    paint_icon(
        p,
        icon_rect,
        icon,
        icon_col,
        theme::mix(icon_col, Color32::WHITE, 0.5),
    );
    let text_col = if enabled { TEXT } else { TEXT_FAINT };
    p.text(
        Pos2::new(rect.center().x, icon_rect.bottom() + 6.0),
        Align2::CENTER_TOP,
        label,
        theme::font(FONT_BODY),
        text_col,
    );
    if !sub.is_empty() {
        p.text(
            Pos2::new(rect.center().x, icon_rect.bottom() + 21.0),
            Align2::CENTER_TOP,
            sub,
            theme::font(FONT_SMALL),
            if enabled { TEXT_DIM } else { TEXT_FAINT },
        );
    }
    if hovered {
        // blinking selection cursor
        let t = ui.input(|i| i.time);
        if (t * 3.0) as i64 % 2 == 0 {
            p.text(
                Pos2::new(rect.left() + 4.0, rect.center().y),
                Align2::LEFT_CENTER,
                "▶",
                theme::font(FONT_SMALL),
                GOLD,
            );
        }
        ui.ctx().request_repaint();
    }
    resp.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::NotAllowed
    })
}

/// A small filled tag, e.g. `清純 70`.
pub fn chip(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(theme::shade(color, 0.35))
        .stroke(Stroke::new(1.0, color))
        .inner_margin(egui::Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).color(theme::mix(color, Color32::WHITE, 0.55)));
        });
}

/// Game-style push button: chunky, bordered, with a `▶` cursor on hover.
pub fn game_button(ui: &mut egui::Ui, text: &str, accent: Color32, enabled: bool) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), theme::font(FONT_BODY), TEXT);
    let size = galley.size() + Vec2::new(36.0, 12.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let p = ui.painter();
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let base = if !enabled {
        NAVY_MID
    } else if hovered {
        theme::mix(accent, Color32::WHITE, 0.15)
    } else {
        accent
    };
    let r = if pressed {
        rect.translate(Vec2::new(0.0, 1.0))
    } else {
        rect
    };
    // drop shadow + body + bevel
    p.rect_filled(rect.translate(Vec2::new(0.0, 2.0)), 0.0, INK);
    p.rect_filled(r, 0.0, base);
    p.rect_filled(
        Rect::from_min_size(r.min, Vec2::new(r.width(), 2.0)),
        0.0,
        theme::mix(base, Color32::WHITE, 0.35),
    );
    p.rect_stroke(
        r,
        0.0,
        Stroke::new(
            1.0,
            if hovered {
                GOLD
            } else {
                theme::shade(base, 0.5)
            },
        ),
        StrokeKind::Inside,
    );
    let text_col = if enabled { Color32::WHITE } else { TEXT_FAINT };
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        text,
        theme::font(FONT_BODY),
        text_col,
    );
    if hovered {
        p.text(
            Pos2::new(r.left() + 6.0, r.center().y),
            Align2::LEFT_CENTER,
            "▶",
            theme::font(FONT_SMALL),
            GOLD,
        );
    }
    resp.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::NotAllowed
    })
}

// ── Painted backdrops ──

/// Night-time city skyline with stars and sweeping searchlights.
/// `t` is the elapsed time in seconds, used for twinkle and beam motion.
pub fn paint_night_city(painter: &egui::Painter, rect: Rect, t: f64) {
    // banded, dithered sky gradient
    let bands = [
        Color32::from_rgb(0x08, 0x08, 0x18),
        Color32::from_rgb(0x10, 0x10, 0x2a),
        Color32::from_rgb(0x1a, 0x16, 0x3a),
        Color32::from_rgb(0x2a, 0x1c, 0x48),
        Color32::from_rgb(0x44, 0x22, 0x50),
        Color32::from_rgb(0x66, 0x2a, 0x50),
    ];
    let band_h = rect.height() * 0.75 / bands.len() as f32;
    for (i, c) in bands.iter().enumerate() {
        let r = Rect::from_min_size(
            rect.min + Vec2::new(0.0, i as f32 * band_h),
            Vec2::new(rect.width(), band_h + 1.0),
        );
        painter.rect_filled(r, 0.0, *c);
        if let Some(next) = bands.get(i + 1) {
            // dithered transition row
            let dr = Rect::from_min_size(
                Pos2::new(r.left(), r.bottom() - 6.0),
                Vec2::new(r.width(), 6.0),
            );
            paint_dither(painter, dr, *c, *next, 3.0);
        }
    }
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(rect.left(), rect.top() + band_h * bands.len() as f32),
            rect.max,
        ),
        0.0,
        *bands.last().unwrap(),
    );

    // stars
    let mut s: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut rnd = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    for i in 0..90 {
        let x = rect.left() + (rnd() % 1000) as f32 / 1000.0 * rect.width();
        let y = rect.top() + (rnd() % 1000) as f32 / 1000.0 * rect.height() * 0.55;
        let phase = (rnd() % 628) as f64 / 100.0;
        let tw = ((t * 1.7 + phase).sin() * 0.5 + 0.5) as f32;
        let size = if i % 9 == 0 { 3.0 } else { 2.0 };
        let c = theme::mix(Color32::from_rgb(0x55, 0x5a, 0x88), Color32::WHITE, tw);
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(x, y), Vec2::splat(size)),
            0.0,
            c,
        );
    }

    // moon
    let moon = Pos2::new(
        rect.right() - rect.width() * 0.16,
        rect.top() + rect.height() * 0.16,
    );
    painter.circle_filled(moon, 30.0, Color32::from_rgb(0xff, 0xf0, 0xd0));
    painter.circle_filled(moon + Vec2::new(10.0, -6.0), 27.0, bands[1]);

    // searchlight beams
    let ground = rect.bottom() - rect.height() * 0.18;
    for (k, base_x) in [0.3f32, 0.68].iter().enumerate() {
        let ang = (t * 0.35 + k as f64 * 2.1).sin() as f32 * 0.45;
        let origin = Pos2::new(rect.left() + rect.width() * base_x, ground);
        let len = rect.height();
        let tip = origin + Vec2::new(ang.sin(), -ang.cos()) * len;
        let side = Vec2::new(ang.cos(), ang.sin()) * 55.0;
        painter.add(Shape::convex_polygon(
            vec![origin, tip - side, tip + side],
            Color32::from_rgba_unmultiplied(0xff, 0xe8, 0xb0, 18),
            Stroke::NONE,
        ));
    }

    // skyline: two layers of buildings with lit windows
    for (layer, (col, h_scale, seed)) in [
        (Color32::from_rgb(0x1a, 0x14, 0x2e), 0.42f32, 7u64),
        (Color32::from_rgb(0x0c, 0x0a, 0x18), 0.30f32, 13u64),
    ]
    .into_iter()
    .enumerate()
    {
        let mut s = seed;
        let mut rnd = || {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (s >> 33) as u32
        };
        let mut x = rect.left() - 10.0;
        while x < rect.right() {
            let w = 40.0 + (rnd() % 70) as f32;
            let h = rect.height() * h_scale * (0.45 + (rnd() % 100) as f32 / 180.0);
            let b = Rect::from_min_max(
                Pos2::new(x, rect.bottom() - h),
                Pos2::new(x + w, rect.bottom()),
            );
            painter.rect_filled(b, 0.0, col);
            // windows
            let win = 4.0;
            let mut wy = b.top() + 8.0;
            while wy < b.bottom() - 8.0 {
                let mut wx = b.left() + 6.0;
                while wx < b.right() - 6.0 {
                    let r = rnd();
                    if r % 5 == 0 {
                        let warm = if layer == 0 {
                            Color32::from_rgb(0x8a, 0x70, 0x50)
                        } else {
                            Color32::from_rgb(0xff, 0xcc, 0x77)
                        };
                        // a few windows flicker
                        let lit = r % 47 != 0 || !((t * 2.0) as u32 + r).is_multiple_of(3);
                        if lit {
                            painter.rect_filled(
                                Rect::from_min_size(Pos2::new(wx, wy), Vec2::new(win, win + 1.0)),
                                0.0,
                                warm,
                            );
                        }
                    }
                    wx += win + 4.0;
                }
                wy += win + 6.0;
            }
            // occasional neon sign
            if rnd() % 4 == 0 && layer == 1 {
                let neon = [PINK, MINT, GOLD, SKY][(rnd() % 4) as usize];
                let sign = Rect::from_min_size(
                    Pos2::new(b.left() + 4.0, b.top() + 10.0),
                    Vec2::new(8.0, (h * 0.4).min(60.0)),
                );
                let glow = ((t * 3.0 + x as f64).sin() * 0.25 + 0.75) as f32;
                painter.rect_stroke(
                    sign,
                    0.0,
                    Stroke::new(2.0, theme::shade(neon, glow)),
                    StrokeKind::Inside,
                );
            }
            x += w + 2.0;
        }
    }
}

// ── Layout helpers ──

/// Lay out `count` fixed-size cards in a grid filling the available width.
/// `add_card` receives a child `Ui` bounded (and clipped) to the card rect.
pub fn card_grid(
    ui: &mut egui::Ui,
    count: usize,
    cols: usize,
    card_h: f32,
    mut add_card: impl FnMut(&mut egui::Ui, usize, Rect),
) {
    if count == 0 {
        return;
    }
    let gap = 8.0;
    let w = ui.available_width();
    let card_w = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    let rows = count.div_ceil(cols);
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(w, rows as f32 * card_h + (rows as f32 - 1.0) * gap),
        Sense::hover(),
    );
    for i in 0..count {
        let (row, col) = (i / cols, i % cols);
        let r = Rect::from_min_size(
            rect.min + Vec2::new(col as f32 * (card_w + gap), row as f32 * (card_h + gap)),
            Vec2::new(card_w, card_h),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(r)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.set_clip_rect(r.intersect(ui.clip_rect()));
        add_card(&mut child, i, r);
    }
}

/// Run `add_contents` in a child `Ui` confined to `rect`.
pub fn inside<R>(
    ui: &mut egui::Ui,
    rect: Rect,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    add_contents(&mut child)
}
