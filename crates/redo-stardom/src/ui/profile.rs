//! The artist's dossier: an open kraft folder with a clipped photo and
//! hand-filled details on the left, and a typewritten assessment sheet on
//! the right.

use bevy_egui::egui;
use egui::{Align2, Color32, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use stardom_core::artist::Artist;
use stardom_core::calendar::WEEKS_PER_YEAR;

use super::display::recognition_tier_text;
use super::theme::{self, FONT_BODY, FONT_HEADING};
use super::widgets;

const KRAFT: Color32 = Color32::from_rgb(0xb8, 0x89, 0x5a);
const KRAFT_DARK: Color32 = Color32::from_rgb(0x8a, 0x62, 0x38);
const KRAFT_LIGHT: Color32 = Color32::from_rgb(0xcf, 0xa4, 0x72);
const SHEET: Color32 = Color32::from_rgb(0xf1, 0xe6, 0xcc);
const SHEET_LINE: Color32 = Color32::from_rgb(0xcf, 0xbc, 0x98);
/// Printed labels.
const INK: Color32 = Color32::from_rgb(0x3a, 0x26, 0x1a);
/// Typewriter ribbon.
const TYPE_INK: Color32 = Color32::from_rgb(0x26, 0x30, 0x4a);
/// Ballpoint pen (hand-filled values).
const PEN: Color32 = Color32::from_rgb(0x2b, 0x4c, 0x9a);
const STAMP: Color32 = Color32::from_rgb(0xb8, 0x32, 0x3c);

pub const HEIGHT: f32 = 380.0;
const ROW: f32 = 18.0;

/// Paint the dossier for `artist`. `status` is this week's plan in words.
pub fn profile_sheet(
    ui: &mut egui::Ui,
    artist: &Artist,
    cloth: Option<Color32>,
    status: &str,
    file_no: usize,
) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), HEIGHT),
        egui::Sense::hover(),
    );
    let p = ui.painter();

    // Folder: a tab on top, the open cover behind two sheets.
    let tab = Rect::from_min_size(rect.min + Vec2::new(18.0, 0.0), Vec2::new(190.0, 24.0));
    p.rect_filled(tab, 4.0, KRAFT_LIGHT);
    p.text(
        tab.center(),
        Align2::CENTER_CENTER,
        format!("藝人檔案　No.{file_no:03}"),
        theme::font(FONT_BODY),
        INK,
    );
    let body = Rect::from_min_max(rect.min + Vec2::new(0.0, 20.0), rect.max);
    p.rect_filled(body, 4.0, KRAFT);
    p.rect_stroke(body, 4.0, Stroke::new(2.0, KRAFT_DARK), StrokeKind::Inside);
    // fold in the middle of the folder
    let fold_x = body.left() + 286.0;
    p.line_segment(
        [
            Pos2::new(fold_x, body.top() + 4.0),
            Pos2::new(fold_x, body.bottom() - 4.0),
        ],
        Stroke::new(2.0, KRAFT_DARK),
    );

    let left = Rect::from_min_max(
        body.min + Vec2::new(14.0, 12.0),
        Pos2::new(fold_x - 12.0, body.bottom() - 12.0),
    );
    let right = Rect::from_min_max(
        Pos2::new(fold_x + 12.0, body.top() + 12.0),
        body.max - Vec2::new(14.0, 12.0),
    );
    sheet(p, left);
    sheet(p, right);
    personal_page(p, left, artist, cloth, status);
    assessment_page(p, right, artist);
}

/// A sheet of paper with a drop shadow and faint ruled lines.
fn sheet(p: &egui::Painter, r: Rect) {
    p.rect_filled(r.translate(Vec2::new(3.0, 3.0)), 0.0, KRAFT_DARK);
    p.rect_filled(r, 0.0, SHEET);
    let mut y = r.top() + 30.0;
    while y < r.bottom() - 6.0 {
        p.line_segment(
            [Pos2::new(r.left() + 6.0, y), Pos2::new(r.right() - 6.0, y)],
            Stroke::new(1.0, SHEET_LINE.gamma_multiply(0.5)),
        );
        y += ROW;
    }
}

fn personal_page(p: &egui::Painter, r: Rect, a: &Artist, cloth: Option<Color32>, status: &str) {
    // Instant photo clipped to the page.
    let photo = Rect::from_min_size(r.min + Vec2::new(16.0, 16.0), Vec2::new(132.0, 152.0));
    // white border, wider at the bottom like an instant photo
    let mount = Rect::from_min_max(
        photo.min - Vec2::splat(6.0),
        photo.max + Vec2::new(6.0, 20.0),
    );
    p.rect_filled(mount.translate(Vec2::splat(2.0)), 0.0, SHEET_LINE);
    p.rect_filled(mount, 0.0, Color32::from_rgb(0xfb, 0xf8, 0xf0));
    widgets::paint_photo(p, photo, &a.name, a.stats.stress, cloth);
    paper_clip(p, Pos2::new(photo.left() + 18.0, mount.top() - 10.0));

    // Agency stamp over the photo's corner.
    let stamp_c = Pos2::new(mount.right() + 10.0, mount.bottom() - 18.0);
    rubber_stamp(p, stamp_c, 30.0, -0.3);

    // Hand-filled fields.
    let year = a.signed_week / WEEKS_PER_YEAR + 1;
    let week = a.signed_week % WEEKS_PER_YEAR + 1;
    let fields = [
        ("姓名", a.name.clone()),
        ("年齡", format!("{} 歲", a.age)),
        (
            "等級",
            format!("★{}", recognition_tier_text(a.stats.recognition_tier())),
        ),
        ("知名度", a.stats.recognition.to_string()),
        ("抽成", format!("{:.0}%", a.commission_rate * 100.0)),
        ("簽約", format!("第 {year} 年 第 {week} 週")),
        ("本週", status.to_string()),
    ];
    let mut y = mount.bottom() + 16.0;
    for (label, value) in fields {
        p.text(
            Pos2::new(r.left() + 16.0, y),
            Align2::LEFT_CENTER,
            label,
            theme::font(FONT_BODY),
            INK,
        );
        p.line_segment(
            [
                Pos2::new(r.left() + 66.0, y + 8.0),
                Pos2::new(r.right() - 14.0, y + 8.0),
            ],
            Stroke::new(1.0, SHEET_LINE),
        );
        let big = label == "姓名";
        p.text(
            Pos2::new(r.left() + 72.0, y - if big { 2.0 } else { 0.0 }),
            Align2::LEFT_CENTER,
            value,
            theme::font(if big { FONT_HEADING } else { FONT_BODY }),
            PEN,
        );
        y += if big { 24.0 } else { ROW + 2.0 };
    }
}

fn paper_clip(p: &egui::Painter, top: Pos2) {
    let steel = Stroke::new(2.0, Color32::from_rgb(0x8c, 0x95, 0xa3));
    let pts = [
        top + Vec2::new(0.0, 30.0),
        top + Vec2::new(0.0, 4.0),
        top + Vec2::new(4.0, 0.0),
        top + Vec2::new(8.0, 4.0),
        top + Vec2::new(8.0, 34.0),
        top + Vec2::new(12.0, 38.0),
        top + Vec2::new(16.0, 34.0),
        top + Vec2::new(16.0, 8.0),
    ];
    p.add(Shape::line(pts.to_vec(), steel));
}

/// Round red agency stamp, slightly crooked.
fn rubber_stamp(p: &egui::Painter, c: Pos2, r: f32, angle: f32) {
    let ink = STAMP.gamma_multiply(0.85);
    p.circle_stroke(c, r, Stroke::new(2.0, ink));
    p.circle_stroke(c, r - 4.0, Stroke::new(1.0, ink));
    for (text, dy) in [("REDÓ", -7.0), ("經紀", 8.0)] {
        let galley = p.layout_no_wrap(text.to_string(), theme::font(FONT_BODY), ink);
        // rotate the line about the stamp's centre
        let offset = Vec2::new(-galley.size().x / 2.0, dy - galley.size().y / 2.0);
        let (s, co) = angle.sin_cos();
        let rotated = Vec2::new(offset.x * co - offset.y * s, offset.x * s + offset.y * co);
        p.add(egui::epaint::TextShape::new(c + rotated, galley, ink).with_angle(angle));
    }
}

/// Skill grade bands (0–10,000): lower bound of each grade E–S.
const GRADES: [(i32, &str); 6] = [
    (0, "E"),
    (300, "D"),
    (1000, "C"),
    (2500, "B"),
    (4500, "A"),
    (7000, "S"),
];
const SKILL_MAX: i32 = 10_000;

/// Letter grade for a skill value.
fn grade(v: i32) -> &'static str {
    GRADES
        .iter()
        .rev()
        .find(|(lo, _)| v >= *lo)
        .map_or("E", |(_, g)| g)
}

/// Where `v` sits on a skill bar: each grade band gets an equal share, so an
/// early skill of a few hundred still shows.
fn skill_frac(v: i32) -> f32 {
    let n = GRADES.len();
    let i = GRADES.iter().rposition(|(lo, _)| v >= *lo).unwrap_or(0);
    let lo = GRADES[i].0;
    let hi = GRADES.get(i + 1).map_or(SKILL_MAX, |g| g.0);
    let within = ((v - lo) as f32 / (hi - lo) as f32).clamp(0.0, 1.0);
    (i as f32 + within) / n as f32
}

fn assessment_page(p: &egui::Painter, r: Rect, a: &Artist) {
    p.text(
        Pos2::new(r.center().x, r.top() + 16.0),
        Align2::CENTER_CENTER,
        "藝 人 評 估 表",
        theme::font(FONT_HEADING),
        TYPE_INK,
    );
    for dy in [28.0, 31.0] {
        p.line_segment(
            [
                Pos2::new(r.left() + 12.0, r.top() + dy),
                Pos2::new(r.right() - 12.0, r.top() + dy),
            ],
            Stroke::new(1.0, TYPE_INK),
        );
    }
    let col_w = (r.width() - 36.0) / 2.0;
    let mut a_col = Pos2::new(r.left() + 12.0, r.top() + 46.0);
    let mut b_col = Pos2::new(r.left() + 24.0 + col_w, r.top() + 46.0);

    let b = &a.base_attributes;
    heading(p, &mut a_col, "基礎屬性");
    for (label, v) in [
        ("體能", b.stamina),
        ("智識", b.intellect),
        ("共情", b.empathy),
        ("魅力", b.charm),
    ] {
        bar_row(
            p,
            &mut a_col,
            col_w,
            label,
            v as f32 / 100.0,
            TYPE_INK,
            &v.to_string(),
        );
    }
    a_col.y += 6.0;
    heading(p, &mut a_col, "專業技能");
    let s = &a.skills;
    for (label, v) in [
        ("歌藝", s.vocal),
        ("演技", s.acting),
        ("舞藝", s.dance),
        ("儀態", s.poise),
        ("口才", s.eloquence),
        ("創作", s.creativity),
    ] {
        skill_row(p, &mut a_col, col_w, label, v);
    }

    let img = &a.image;
    heading(p, &mut b_col, "形象");
    let tags = [
        ("清純", img.pure),
        ("性感", img.sexy),
        ("酷帥", img.cool),
        ("知性", img.intellectual),
        ("搞笑", img.funny),
        ("神秘", img.mysterious),
    ];
    let half = (col_w - 8.0) / 2.0;
    for pair in tags.chunks(2) {
        for (k, (label, v)) in pair.iter().enumerate() {
            let mut at = Pos2::new(b_col.x + k as f32 * (half + 8.0), b_col.y);
            bar_row(
                p,
                &mut at,
                half,
                label,
                *v as f32 / 100.0,
                TYPE_INK,
                &v.to_string(),
            );
        }
        b_col.y += ROW;
    }
    b_col.y += 6.0;
    heading(p, &mut b_col, "近況");
    let st = &a.stats;
    let t = &a.traits;
    for (label, frac, color, value) in [
        (
            "人氣",
            st.popularity as f32 / 100.0,
            TYPE_INK,
            st.popularity.to_string(),
        ),
        // stress is the one bar that is bad when full
        (
            "壓力",
            st.stress as f32 / 100.0,
            STAMP,
            st.stress.to_string(),
        ),
        (
            "風評",
            (st.reputation + 100) as f32 / 200.0,
            TYPE_INK,
            format!("{:+}", st.reputation),
        ),
        (
            "自信",
            t.confidence as f32 / 100.0,
            TYPE_INK,
            t.confidence.to_string(),
        ),
        (
            "叛逆",
            t.rebellion as f32 / 100.0,
            TYPE_INK,
            t.rebellion.to_string(),
        ),
    ] {
        bar_row(p, &mut b_col, col_w, label, frac, color, &value);
    }
    b_col.y += 6.0;
    heading(p, &mut b_col, "性格");
    let pe = &a.personality;
    for (l, rr, v) in [
        ("內斂", "外放", pe.social),
        ("直覺", "邏輯", pe.thinking),
        ("謹慎", "冒險", pe.action),
        ("隨和", "好勝", pe.stance),
    ] {
        scale_row(p, &mut b_col, col_w, l, rr, v);
    }
}

fn typed(p: &egui::Painter, pos: Pos2, text: &str, color: Color32) {
    p.text(
        pos,
        Align2::LEFT_CENTER,
        text,
        theme::font(FONT_BODY),
        color,
    );
}

fn heading(p: &egui::Painter, at: &mut Pos2, title: &str) {
    typed(p, *at, &format!("【{title}】"), TYPE_INK);
    at.y += ROW;
}

const LABEL_W: f32 = 44.0;
const VALUE_W: f32 = 30.0;
const BAR_H: f32 = 8.0;

/// A bar inked onto the sheet: outline, filled part, and optional ticks.
fn paper_bar(p: &egui::Painter, r: Rect, frac: f32, color: Color32, ticks: &[f32]) {
    p.rect_filled(r, 0.0, SHEET_LINE.gamma_multiply(0.35));
    let fill = Rect::from_min_size(
        r.min,
        Vec2::new(r.width() * frac.clamp(0.0, 1.0), r.height()),
    );
    p.rect_filled(fill, 0.0, color);
    for t in ticks {
        let x = r.left() + r.width() * t;
        p.line_segment(
            [Pos2::new(x, r.top()), Pos2::new(x, r.bottom())],
            Stroke::new(1.0, SHEET),
        );
    }
    p.rect_stroke(r, 0.0, Stroke::new(1.0, TYPE_INK), StrokeKind::Inside);
}

/// `體能 [█████░░░░]  60`
fn bar_row(
    p: &egui::Painter,
    at: &mut Pos2,
    w: f32,
    label: &str,
    frac: f32,
    color: Color32,
    value: &str,
) {
    typed(p, *at + Vec2::new(8.0, 0.0), label, INK);
    let bar = Rect::from_min_max(
        Pos2::new(at.x + LABEL_W, at.y - BAR_H / 2.0),
        Pos2::new(at.x + w - VALUE_W, at.y + BAR_H / 2.0),
    );
    paper_bar(p, bar, frac, color, &[]);
    p.text(
        Pos2::new(at.x + w, at.y),
        Align2::RIGHT_CENTER,
        value,
        theme::font(FONT_BODY),
        TYPE_INK,
    );
    at.y += ROW;
}

/// `歌藝 [██|█░|░░|░░|░░|░░] (C)`: one segment per grade, the grade circled
/// in red pen (the grade replaces the raw number).
fn skill_row(p: &egui::Painter, at: &mut Pos2, w: f32, label: &str, v: i32) {
    typed(p, *at + Vec2::new(8.0, 0.0), label, INK);
    let bar = Rect::from_min_max(
        Pos2::new(at.x + LABEL_W, at.y - BAR_H / 2.0),
        Pos2::new(at.x + w - VALUE_W, at.y + BAR_H / 2.0),
    );
    let n = GRADES.len() as f32;
    let ticks: Vec<f32> = (1..GRADES.len()).map(|i| i as f32 / n).collect();
    paper_bar(p, bar, skill_frac(v), TYPE_INK, &ticks);
    let c = Pos2::new(at.x + w - 10.0, at.y);
    p.circle_stroke(c, 7.5, Stroke::new(1.0, STAMP));
    p.text(
        c,
        Align2::CENTER_CENTER,
        grade(v),
        theme::font(FONT_BODY),
        STAMP,
    );
    at.y += ROW;
}

/// `內斂 ├───●──┤ 外放` with a pen dot.
fn scale_row(p: &egui::Painter, at: &mut Pos2, w: f32, left: &str, right: &str, v: i32) {
    typed(p, *at + Vec2::new(8.0, 0.0), left, INK);
    p.text(
        Pos2::new(at.x + w, at.y),
        Align2::RIGHT_CENTER,
        right,
        theme::font(FONT_BODY),
        INK,
    );
    let x0 = at.x + LABEL_W;
    let x1 = at.x + w - 34.0;
    let line = Stroke::new(1.0, TYPE_INK);
    p.line_segment([Pos2::new(x0, at.y), Pos2::new(x1, at.y)], line);
    for k in 0..=4 {
        let x = x0 + (x1 - x0) * k as f32 / 4.0;
        let h = if k == 2 { 5.0 } else { 3.0 };
        p.line_segment([Pos2::new(x, at.y - h), Pos2::new(x, at.y + h)], line);
    }
    let t = (v as f32 / 100.0).clamp(-1.0, 1.0) * 0.5 + 0.5;
    let x = x0 + (x1 - x0) * t;
    p.circle_filled(Pos2::new(x, at.y), 4.0, PEN);
    at.y += ROW;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_bar_gives_each_grade_an_equal_share() {
        assert_eq!(skill_frac(0), 0.0);
        assert!((skill_frac(150) - 0.5 / 6.0).abs() < 1e-6);
        assert!((skill_frac(300) - 1.0 / 6.0).abs() < 1e-6);
        assert_eq!(skill_frac(SKILL_MAX), 1.0);
        assert_eq!(grade(299), "E");
        assert_eq!(grade(7000), "S");
    }
}
