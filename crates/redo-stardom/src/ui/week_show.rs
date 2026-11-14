//! "This week" presentation: after the calendar is clicked, every artist's
//! week plays out day by day on a little stage (Princess Maker style) before
//! the week report. Reads the day logs the core wrote into `last_week`.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use egui::{Align2, Color32, Pos2, Rect, Vec2};
use stardom_core::daily::{ArtistWeek, DAYS_PER_WEEK, DayResult, Delta, WeekKind};
use stardom_core::game::GameState;
use stardom_core::gig::{GigCategory, GigOutcome};
use stardom_core::training::SkillTarget;

use super::display::skill_text;
use super::theme::{self, *};
use super::widgets;
use crate::audio::Sfx;
use crate::prefs::WeekShowMode;

/// Activity scene pictures in `assets/sprites/events/` (loaded with the event CGs).
pub const SCENES: [&str; 16] = [
    "act-vocal",
    "act-acting",
    "act-dance",
    "act-class",
    "act-store",
    "act-adshoot",
    "act-variety",
    "act-stage",
    "act-filmset",
    "act-runway",
    "act-studio",
    "act-photo",
    "act-travel",
    "act-bedroom",
    "act-missing",
    "act-idle",
];

/// Seconds before Monday starts, and per day.
const LEAD: f64 = 0.6;
const DAY: f64 = 0.8;
const TOTAL: f64 = LEAD + DAY * DAYS_PER_WEEK as f64;

const WEEKDAYS: [&str; DAYS_PER_WEEK] = ["一", "二", "三", "四", "五", "六", "日"];

struct Stage {
    name: String,
    stress: i32,
    week: ArtistWeek,
}

#[derive(Resource)]
pub struct WeekShow {
    title: String,
    stages: Vec<Stage>,
    /// Time the show started (egui clock), set on the first frame.
    started: Option<f64>,
    /// Start this many seconds in (dev screenshots).
    skip: f64,
    /// Play one artist at a time (`current`) instead of everyone at once.
    one_by_one: bool,
    current: usize,
}

impl WeekShow {
    /// Build the show from the week the core just resolved.
    pub fn from_game(game: &GameState, title: String, mode: WeekShowMode) -> Option<Self> {
        let stages: Vec<Stage> = game
            .last_week
            .iter()
            .filter_map(|w| {
                let a = game.artists.iter().find(|a| a.id == w.artist)?;
                Some(Stage {
                    name: a.name.clone(),
                    stress: a.stats.stress,
                    week: w.clone(),
                })
            })
            .collect();
        (!stages.is_empty()).then_some(Self {
            title,
            stages,
            started: None,
            skip: 0.0,
            one_by_one: mode == WeekShowMode::OneByOne,
            current: 0,
        })
    }

    /// Start the show part-way through `day` (0 = Monday), for screenshots.
    pub fn skip_to_day(&mut self, day: f64) {
        self.skip = LEAD + DAY * day;
    }
}

/// Particle effect played over a stage.
#[derive(Clone, Copy, PartialEq)]
enum Fx {
    Notes,
    Sweat,
    Flash,
    Exclaim,
    Hearts,
    Zzz,
    Rain,
    Calm,
}

fn scene_of(kind: WeekKind) -> (&'static str, Fx) {
    match kind {
        WeekKind::Training(SkillTarget::Vocal) => ("act-vocal", Fx::Notes),
        WeekKind::Training(SkillTarget::Acting) => ("act-acting", Fx::Exclaim),
        WeekKind::Training(SkillTarget::Dance) => ("act-dance", Fx::Sweat),
        WeekKind::Training(SkillTarget::Poise) => ("act-class", Fx::Sweat),
        WeekKind::Training(SkillTarget::Eloquence) => ("act-class", Fx::Exclaim),
        WeekKind::Training(SkillTarget::Creativity) => ("act-studio", Fx::Notes),
        WeekKind::Job(_) => ("act-store", Fx::Sweat),
        WeekKind::Gig(GigCategory::Music) => ("act-stage", Fx::Notes),
        WeekKind::Gig(GigCategory::FilmTv) => ("act-filmset", Fx::Exclaim),
        WeekKind::Gig(GigCategory::Modeling) => ("act-runway", Fx::Flash),
        WeekKind::Gig(GigCategory::Variety) => ("act-variety", Fx::Exclaim),
        WeekKind::Gig(GigCategory::Endorsement) => ("act-adshoot", Fx::Flash),
        WeekKind::Gig(GigCategory::Creative) => ("act-studio", Fx::Notes),
        WeekKind::PhotoShoot => ("act-photo", Fx::Flash),
        WeekKind::Trip(_) => ("act-travel", Fx::Hearts),
        WeekKind::Rest => ("act-bedroom", Fx::Zzz),
        WeekKind::Missing => ("act-missing", Fx::Rain),
        WeekKind::Idle => ("act-idle", Fx::Calm),
    }
}

/// One line of narration for the day.
fn caption(week: &ArtistWeek, day: usize, name: &str) -> String {
    let result = week.days[day].result;
    let last = day + 1 == week.days.len();
    let lines: &[&str] = match (week.kind, result) {
        (WeekKind::Training(_), DayResult::Great) => &[
            "{name}今天狀態絕佳，老師連連點頭！",
            "抓到訣竅了！進步得特別快。",
        ],
        (WeekKind::Training(_), DayResult::Fail) => &[
            "{name}今天怎麼也抓不到感覺……",
            "被老師糾正了好幾次，有點沮喪。",
        ],
        (WeekKind::Training(_), _) => &[
            "{name}認真上完了今天的課。",
            "一點一滴地累積實力。",
            "練習比昨天順手了一些。",
        ],
        (WeekKind::Job(_), DayResult::Great) => &["客人稱讚{name}服務周到，店長很滿意！"],
        (WeekKind::Job(_), DayResult::Fail) => &["{name}出了差錯，被店長念了一頓……"],
        (WeekKind::Job(_), _) => &["{name}今天也努力打工。", "忙了一整天，總算下班了。"],
        (WeekKind::Gig(_), _) if last && week.gig_outcome.is_some() => match week.gig_outcome {
            Some(GigOutcome::Great) => &["{name}的表現讓全場驚艷！"],
            Some(GigOutcome::Success) => &["通告順利完成，大家都很滿意。"],
            Some(GigOutcome::Mediocre) => &["通告完成，表現普普通通。"],
            _ => &["現場狀況頻頻，結果不太理想……"],
        },
        (WeekKind::Gig(_), _) => &[
            "通告進行中，{name}在現場待命。",
            "排練、走位、再排練。",
            "工作人員忙進忙出。",
        ],
        (WeekKind::PhotoShoot, _) => &["鎂光燈此起彼落。", "{name}換了好幾套造型。"],
        (WeekKind::Trip(_), _) => &["{name}好好放鬆了一下。", "看看不一樣的風景。"],
        (WeekKind::Rest, _) => &["{name}在家好好休息。", "睡到自然醒的一天。"],
        (WeekKind::Missing, _) => &["電話打過去，沒有人接……", "{name}到底去哪裡了？"],
        (WeekKind::Idle, _) => &["{name}在公司待命。", "翻翻雜誌，等待下一個機會。"],
    };
    lines[day % lines.len()].replace("{name}", name)
}

/// The sound for a day's stamp, if it has one.
fn day_sfx(week: &ArtistWeek, day: usize) -> Option<Sfx> {
    let last = day + 1 == week.days.len();
    if last && let Some(outcome) = week.gig_outcome {
        return Some(match outcome {
            GigOutcome::Great | GigOutcome::Success => Sfx::Great,
            GigOutcome::Mediocre => Sfx::Stamp,
            GigOutcome::Failure => Sfx::Fail,
        });
    }
    match week.days[day].result {
        DayResult::Great => Some(Sfx::Great),
        DayResult::Good => Some(Sfx::Stamp),
        DayResult::Fail => Some(Sfx::Fail),
        DayResult::Plain => None,
    }
}

/// The stamp shown for a day, if any.
fn stamp(week: &ArtistWeek, day: usize) -> Option<(&'static str, Color32)> {
    let last = day + 1 == week.days.len();
    if last && let Some(outcome) = week.gig_outcome {
        let color = match outcome {
            GigOutcome::Great => GOLD,
            GigOutcome::Success => MINT,
            GigOutcome::Mediocre => SKY,
            GigOutcome::Failure => DOWN,
        };
        return Some((outcome.label(), color));
    }
    match week.days[day].result {
        DayResult::Great => Some(("大成功", GOLD)),
        DayResult::Good => Some(("成功", MINT)),
        DayResult::Fail => Some(("失敗", DOWN)),
        DayResult::Plain => None,
    }
}

fn delta_text(d: &Delta) -> (String, bool) {
    match *d {
        Delta::Skill(s, v) => (format!("{}{v:+}", skill_text(s)), v >= 0),
        Delta::Stress(v) => (format!("壓力{v:+}"), v <= 0),
        Delta::Money(v) => (
            format!("{}{}", if v >= 0 { "+" } else { "" }, widgets::money(v)),
            v >= 0,
        ),
        Delta::Recognition(v) => (format!("知名度{v:+}"), v >= 0),
        Delta::Popularity(v) => (format!("人氣{v:+}"), v >= 0),
        Delta::Reputation(v) => (format!("風評{v:+}"), v >= 0),
        Delta::Confidence(v) => (format!("自信{v:+}"), v >= 0),
    }
}

/// Sum a week's deltas into one line per kind of number.
fn week_totals(week: &ArtistWeek) -> Vec<Delta> {
    let mut out: Vec<Delta> = vec![];
    for d in week.days.iter().flat_map(|l| &l.deltas) {
        let merged = out.iter_mut().find_map(|o| match (o, d) {
            (Delta::Skill(s, a), Delta::Skill(t, b)) if s == t => {
                *a += b;
                Some(())
            }
            (Delta::Stress(a), Delta::Stress(b))
            | (Delta::Popularity(a), Delta::Popularity(b))
            | (Delta::Reputation(a), Delta::Reputation(b))
            | (Delta::Confidence(a), Delta::Confidence(b)) => {
                *a += b;
                Some(())
            }
            (Delta::Money(a), Delta::Money(b)) | (Delta::Recognition(a), Delta::Recognition(b)) => {
                *a += b;
                Some(())
            }
            _ => None,
        });
        if merged.is_none() {
            out.push(*d);
        }
    }
    out.retain(|d| match *d {
        Delta::Skill(_, v)
        | Delta::Stress(v)
        | Delta::Popularity(v)
        | Delta::Reputation(v)
        | Delta::Confidence(v) => v != 0,
        Delta::Money(v) | Delta::Recognition(v) => v != 0,
    });
    out
}

pub fn week_show_ui(
    mut contexts: EguiContexts,
    show: Option<ResMut<WeekShow>>,
    mut commands: Commands,
) {
    let Some(mut show) = show else {
        return;
    };
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    let now = ctx.input(|i| i.time);
    let skip = show.skip;
    let started = *show.started.get_or_insert(now - skip);
    let t = now - started;
    let finished = t >= TOTAL;
    ctx.request_repaint();

    let screen = ctx.content_rect();
    let p = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("week_show"),
    ));
    widgets::paint_dither(&p, screen, INK, NAVY, 4.0);

    // Header: title and the day ribbon.
    let day = (((t - LEAD) / DAY).floor().max(-1.0) as i64).min(DAYS_PER_WEEK as i64 - 1);
    // One sound as each day comes up: that day's result on the big stage,
    // a plain stamp for the grid.
    if day >= 0 {
        let sfx = if show.one_by_one {
            day_sfx(&show.stages[show.current].week, day as usize)
        } else {
            Some(Sfx::Stamp)
        };
        if let Some(sfx) = sfx {
            let key = (
                "week_show_day",
                show.started.map(f64::to_bits),
                show.current,
                day,
            );
            crate::audio::play_once(ctx, key, sfx);
        }
    }
    p.text(
        Pos2::new(screen.center().x, screen.top() + 26.0),
        Align2::CENTER_CENTER,
        if show.one_by_one && show.stages.len() > 1 {
            format!(
                "— {}（{}／{}）—",
                show.title,
                show.current + 1,
                show.stages.len()
            )
        } else {
            format!("— {} —", show.title)
        },
        theme::font(FONT_BIG),
        GOLD,
    );
    let ribbon_w = 56.0;
    let ribbon_x = screen.center().x - ribbon_w * DAYS_PER_WEEK as f32 / 2.0;
    for (i, wd) in WEEKDAYS.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(ribbon_x + i as f32 * ribbon_w, screen.top() + 46.0),
            Vec2::new(ribbon_w - 4.0, 22.0),
        );
        let (fill, text) = match (i as i64).cmp(&day) {
            std::cmp::Ordering::Less => (NAVY_LIGHT, TEXT_DIM),
            std::cmp::Ordering::Equal => (ROSE, TEXT),
            std::cmp::Ordering::Greater => (NAVY_MID, TEXT_FAINT),
        };
        p.rect_filled(r, 0.0, fill);
        p.rect_stroke(
            r,
            0.0,
            egui::Stroke::new(1.0, FRAME_LIGHT),
            egui::StrokeKind::Inside,
        );
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            format!("星期{wd}"),
            theme::font(FONT_BODY),
            text,
        );
    }

    // Stages in a grid, or the current artist on one big stage.
    let shown: Vec<(usize, &Stage)> = if show.one_by_one {
        vec![(show.current, &show.stages[show.current])]
    } else {
        show.stages.iter().enumerate().collect()
    };
    let n = shown.len();
    let cols = match n {
        1 => 1,
        2..=4 => 2,
        _ => 3,
    };
    let rows = n.div_ceil(cols);
    let mut area = Rect::from_min_max(
        Pos2::new(screen.left() + 16.0, screen.top() + 78.0),
        Pos2::new(screen.right() - 16.0, screen.bottom() - 52.0),
    );
    if n == 1 {
        area = Rect::from_center_size(area.center(), Vec2::new(720.0, area.height()));
    }
    let cell = Vec2::new(area.width() / cols as f32, area.height() / rows as f32);
    for (slot_index, (i, stage)) in shown.into_iter().enumerate() {
        let (c, r) = (slot_index % cols, slot_index / cols);
        let slot = Rect::from_min_size(
            area.min + Vec2::new(c as f32 * cell.x, r as f32 * cell.y),
            cell,
        )
        .shrink(6.0);
        paint_stage(&p, slot, stage, t, i);
    }

    // Footer prompt.
    let more = show.one_by_one && show.current + 1 < show.stages.len();
    let hint = if finished && more {
        "按 Enter 或點一下畫面，看下一位"
    } else if finished {
        "按 Enter 或點一下畫面，查看本週結算"
    } else {
        "按 Enter 跳過"
    };
    let blink = if finished && (now * 2.0) as i64 % 2 == 0 {
        GOLD
    } else {
        TEXT_DIM
    };
    p.text(
        Pos2::new(screen.center().x, screen.bottom() - 26.0),
        Align2::CENTER_CENTER,
        hint,
        theme::font(FONT_BODY),
        blink,
    );

    // Swallow clicks so nothing behind the show reacts.
    let clicked = egui::Area::new(egui::Id::new("week_show_input"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.allocate_response(screen.size(), egui::Sense::click())
                .clicked()
        })
        .inner;
    let key = ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
    if (key || clicked) && !show.is_added() {
        if finished && more {
            show.current += 1;
            show.started = Some(now);
        } else if finished {
            commands.remove_resource::<WeekShow>();
        } else {
            show.started = Some(now - TOTAL);
        }
    }
}

/// One artist's framed stage at time `t` since the show started.
fn paint_stage(p: &egui::Painter, slot: Rect, stage: &Stage, t: f64, index: usize) {
    let week = &stage.week;
    let header_h = 24.0;
    let strip_h = 26.0;
    let footer_h = 40.0;
    // The stage fills the slot; the 4:3 picture is cropped to cover it.
    let stage_size = Vec2::new(slot.width(), slot.height() - header_h - strip_h - footer_h);
    let frame = slot;
    p.rect_filled(frame, 0.0, WOOD);

    // Header: name and activity.
    let header = Rect::from_min_size(frame.min, Vec2::new(frame.width(), header_h));
    p.text(
        header.left_center() + Vec2::new(10.0, 0.0),
        Align2::LEFT_CENTER,
        &stage.name,
        theme::font(FONT_HEADING),
        GOLD,
    );
    p.text(
        header.right_center() - Vec2::new(10.0, 0.0),
        Align2::RIGHT_CENTER,
        &week.title,
        theme::font(FONT_BODY),
        TEXT,
    );

    // Stage picture.
    let stage_rect = Rect::from_min_size(header.left_bottom(), stage_size);
    let (default_scene, fx) = scene_of(week.kind);
    let scene = week.scene.as_deref().unwrap_or(default_scene);
    if let Some((tex, _)) = widgets::cg_texture(scene) {
        p.image(
            tex,
            stage_rect,
            cover_uv(stage_size, 4.0 / 3.0),
            Color32::WHITE,
        );
    } else {
        widgets::paint_dither(p, stage_rect, NAVY_MID, NAVY, 4.0);
    }

    let day_f = (t - LEAD) / DAY;
    let day = day_f.floor() as i64;
    let started = day >= 0;
    let done = day >= DAYS_PER_WEEK as i64;
    let d = day.clamp(0, DAYS_PER_WEEK as i64 - 1) as usize;
    let phase = if done { 1.0 } else { day_f.fract() as f32 };
    let result = week.days[d].result;
    let failing = started && !done && result == DayResult::Fail;

    // The artist: a bust in the lower left, bobbing while at work.
    let bust_h = (stage_size.y * 0.55).min(190.0);
    let bust = Vec2::new(bust_h * 52.0 / 60.0, bust_h);
    let speed = match fx {
        Fx::Zzz | Fx::Calm | Fx::Rain => 2.0,
        _ => 9.0,
    };
    let seed = index as f64 * 1.7;
    let mut bob = ((t * speed + seed).sin() * 3.0) as f32;
    if failing && phase < 0.4 {
        bob = 0.0;
    }
    let shake = if failing && phase < 0.4 {
        ((t * 60.0).sin() * 3.0) as f32
    } else {
        0.0
    };
    let bust_rect = Rect::from_min_size(
        Pos2::new(
            stage_rect.left() + 10.0 + shake,
            stage_rect.bottom() - bust.y - 8.0 + bob,
        ),
        bust,
    );
    if week.kind != WeekKind::Missing {
        widgets::paint_portrait_card(p, bust_rect, &stage.name, stage.stress, None);
    }
    let head = Pos2::new(bust_rect.center().x, bust_rect.top() + 6.0);

    if started && !done {
        paint_fx(p, stage_rect, head, fx, t, index);
        match result {
            DayResult::Great => paint_sparkles(p, bust_rect, t),
            DayResult::Fail => paint_gloom(p, head, t),
            _ => {}
        }
    }

    // Day stamp pops in, then the numbers float up.
    if started && let Some((label, color)) = stamp(week, d) {
        let pop = (phase / 0.15).min(1.0);
        let fade = if done {
            1.0
        } else {
            1.0 - ((phase - 0.75) / 0.25).clamp(0.0, 1.0)
        };
        if fade > 0.0 && !done {
            let center = Pos2::new(
                stage_rect.right() - stage_size.x * 0.28,
                stage_rect.top() + stage_size.y * 0.3 - (1.0 - pop) * 16.0,
            );
            let galley = p.layout_no_wrap(label.to_string(), theme::font(FONT_BIG), color);
            let r = Rect::from_center_size(center, galley.size() + Vec2::new(20.0, 10.0));
            let alpha = (fade * pop * 255.0) as u8;
            p.rect_filled(r, 2.0, Color32::from_black_alpha(alpha.min(200)));
            p.rect_stroke(
                r,
                2.0,
                egui::Stroke::new(2.0, color.gamma_multiply(fade * pop)),
                egui::StrokeKind::Inside,
            );
            p.galley(
                r.center() - galley.size() / 2.0,
                galley,
                color.gamma_multiply(fade * pop),
            );
        }
    }
    if started && !done {
        for (k, delta) in week.days[d].deltas.iter().enumerate() {
            let rise = (phase - 0.2 - k as f32 * 0.08).clamp(0.0, 1.0);
            if rise <= 0.0 {
                continue;
            }
            let (text, good) = delta_text(delta);
            let color = if good { UP } else { DOWN };
            let pos = Pos2::new(
                bust_rect.right() + 8.0,
                bust_rect.top() + 20.0 + k as f32 * 16.0 - rise * 22.0,
            );
            let alpha = 1.0 - ((rise - 0.7) / 0.3).clamp(0.0, 1.0);
            let galley = p.layout_no_wrap(text.clone(), theme::font(FONT_BODY), color);
            let backing = Rect::from_min_size(
                pos - Vec2::new(4.0, galley.size().y / 2.0 + 2.0),
                galley.size() + Vec2::new(8.0, 4.0),
            );
            p.rect_filled(
                backing,
                2.0,
                Color32::from_black_alpha((alpha * 170.0) as u8),
            );
            p.text(
                pos + Vec2::splat(1.0),
                Align2::LEFT_CENTER,
                &text,
                theme::font(FONT_BODY),
                INK.gamma_multiply(alpha),
            );
            p.text(
                pos,
                Align2::LEFT_CENTER,
                &text,
                theme::font(FONT_BODY),
                color.gamma_multiply(alpha),
            );
        }
    }

    // Day strip: one mark per day so far.
    let strip = Rect::from_min_size(stage_rect.left_bottom(), Vec2::new(frame.width(), strip_h));
    let w = strip.width() / DAYS_PER_WEEK as f32;
    for (i, weekday) in WEEKDAYS.iter().enumerate() {
        let r = Rect::from_min_size(
            strip.min + Vec2::new(i as f32 * w, 0.0),
            Vec2::new(w, strip_h),
        )
        .shrink(2.0);
        let shown = started && (i as i64) <= day;
        let current = !done && i as i64 == day;
        p.rect_filled(r, 0.0, if current { WOOD_LIGHT } else { PAPER_DARK });
        let (mark, color) = if !shown {
            (weekday.to_string(), PAPER)
        } else {
            match stamp(week, i) {
                Some(("大成功", c)) => ("◎".into(), c),
                Some(("失敗", c)) => ("×".into(), c),
                Some((_, c)) => ("○".into(), c),
                None => ("・".into(), SKIN),
            }
        };
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            mark,
            theme::font(FONT_BODY),
            if shown { color } else { PAPER_TEXT },
        );
    }

    // Footer: today's narration, then the week's totals.
    let footer = Rect::from_min_size(strip.left_bottom(), Vec2::new(frame.width(), footer_h));
    p.rect_filled(footer.shrink(2.0), 0.0, PAPER);
    let text = if done {
        let totals = week_totals(week);
        if totals.is_empty() {
            "本週沒有明顯變化".to_string()
        } else {
            totals
                .iter()
                .map(|d| delta_text(d).0)
                .collect::<Vec<_>>()
                .join("　")
        }
    } else if started {
        caption(week, d, &stage.name)
    } else {
        String::new()
    };
    let galley = p.layout(
        text,
        theme::font(FONT_BODY),
        PAPER_TEXT,
        footer.width() - 20.0,
    );
    p.galley(
        Pos2::new(
            footer.left() + 10.0,
            footer.center().y - galley.size().y / 2.0,
        ),
        galley,
        PAPER_TEXT,
    );

    theme::paint_border(p, frame, FRAME_DARK, FRAME_LIGHT, GOLD);
}

/// UV rect that crops a picture of `aspect` (w/h) to cover `size`, centred.
fn cover_uv(size: Vec2, aspect: f32) -> Rect {
    let target = size.x / size.y;
    if target > aspect {
        let v = aspect / target;
        Rect::from_min_max(
            Pos2::new(0.0, (1.0 - v) / 2.0),
            Pos2::new(1.0, (1.0 + v) / 2.0),
        )
    } else {
        let u = target / aspect;
        Rect::from_min_max(
            Pos2::new((1.0 - u) / 2.0, 0.0),
            Pos2::new((1.0 + u) / 2.0, 1.0),
        )
    }
}

/// Cheap deterministic noise in 0..1.
fn hash(n: u64) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 32;
    (x % 10_000) as f32 / 10_000.0
}

fn paint_fx(p: &egui::Painter, stage: Rect, head: Pos2, fx: Fx, t: f64, index: usize) {
    let seed = index as u64 * 101;
    match fx {
        Fx::Notes | Fx::Hearts => {
            let icon = if fx == Fx::Notes {
                &widgets::ICON_NOTE
            } else {
                &widgets::ICON_HEART
            };
            let color = if fx == Fx::Notes { SKY } else { PINK };
            for k in 0..3u64 {
                let life = ((t * 0.7 + k as f64 / 3.0) % 1.0) as f32;
                let x = head.x + 30.0 + hash(seed + k) * 50.0 + (life * 9.0).sin() * 6.0;
                let y = head.y + 20.0 - life * 60.0;
                let r = Rect::from_center_size(Pos2::new(x, y), Vec2::splat(18.0));
                let c = color.gamma_multiply(1.0 - life);
                widgets::paint_icon(
                    p,
                    r.intersect(stage),
                    icon,
                    c,
                    Color32::WHITE.gamma_multiply(1.0 - life),
                );
            }
        }
        Fx::Sweat => {
            for k in 0..3u64 {
                let life = ((t * 1.5 + k as f64 / 3.0) % 1.0) as f32;
                let dir = if k % 2 == 0 { 1.0 } else { -1.0 };
                let x = head.x + dir * (16.0 + life * 24.0);
                let y = head.y + 4.0 - life * 14.0 + life * life * 30.0;
                if stage.contains(Pos2::new(x, y)) {
                    p.rect_filled(
                        Rect::from_center_size(Pos2::new(x, y), Vec2::new(4.0, 6.0)),
                        0.0,
                        SKY.gamma_multiply(1.0 - life),
                    );
                }
            }
        }
        Fx::Flash => {
            let tick = (t * 3.0) as u64;
            let life = (t * 3.0).fract() as f32;
            if life < 0.3 {
                let x = stage.left() + hash(seed + tick) * stage.width();
                let y = stage.top() + hash(seed + tick + 7) * stage.height() * 0.6;
                let a = 1.0 - life / 0.3;
                p.circle_filled(
                    Pos2::new(x, y),
                    10.0 + life * 30.0,
                    Color32::WHITE.gamma_multiply(a * 0.8),
                );
                p.rect_filled(stage, 0.0, Color32::WHITE.gamma_multiply(a * 0.12));
            }
        }
        Fx::Exclaim => {
            let life = (t * 1.2).fract() as f32;
            let pop = (life / 0.2).min(1.0);
            let text = if ((t * 1.2) as u64).is_multiple_of(2) {
                "！"
            } else {
                "♪"
            };
            p.text(
                Pos2::new(head.x + 34.0, head.y - 6.0 - pop * 8.0),
                Align2::CENTER_CENTER,
                text,
                theme::font(FONT_BIG),
                GOLD.gamma_multiply(1.0 - life * 0.6),
            );
        }
        Fx::Zzz => {
            for k in 0..3u64 {
                let life = ((t * 0.5 + k as f64 / 3.0) % 1.0) as f32;
                p.text(
                    Pos2::new(head.x + 30.0 + life * 30.0, head.y - life * 40.0),
                    Align2::CENTER_CENTER,
                    "Z",
                    theme::font(if k == 0 { FONT_HEADING } else { FONT_BODY }),
                    SKY.gamma_multiply(1.0 - life),
                );
            }
        }
        Fx::Rain => {
            for k in 0..24u64 {
                let x0 = hash(seed + k) * stage.width();
                let y = ((hash(seed + k + 50) + t as f32 * 1.6) % 1.0) * stage.height();
                let a = stage.min + Vec2::new(x0, y);
                p.line_segment(
                    [a, a + Vec2::new(-4.0, 10.0)],
                    egui::Stroke::new(1.0, SKY.gamma_multiply(0.6)),
                );
            }
        }
        Fx::Calm => {}
    }
}

fn paint_sparkles(p: &egui::Painter, around: Rect, t: f64) {
    for k in 0..4u64 {
        let life = ((t * 1.3 + k as f64 / 4.0) % 1.0) as f32;
        let x = around.left() + hash(k * 13 + (t * 1.3) as u64) * around.width();
        let y = around.top() + hash(k * 31 + (t * 1.3) as u64) * around.height() * 0.6;
        let s = 14.0 * (1.0 - (life - 0.5).abs() * 2.0);
        widgets::paint_icon(
            p,
            Rect::from_center_size(Pos2::new(x, y), Vec2::splat(s.max(1.0))),
            &widgets::ICON_STAR,
            GOLD,
            Color32::WHITE,
        );
    }
}

fn paint_gloom(p: &egui::Painter, head: Pos2, t: f64) {
    let drift = ((t * 2.0).sin() * 2.0) as f32;
    let c = Pos2::new(head.x + drift, head.y - 18.0);
    for (dx, r) in [(-10.0, 8.0), (0.0, 10.0), (10.0, 8.0)] {
        p.circle_filled(
            c + Vec2::new(dx, 0.0),
            r,
            Color32::from_gray(90).gamma_multiply(0.85),
        );
    }
    for k in 0..3 {
        let x = c.x - 8.0 + k as f32 * 8.0;
        let y = c.y + 12.0 + ((t * 4.0 + k as f64).fract() as f32) * 10.0;
        p.line_segment(
            [Pos2::new(x, y), Pos2::new(x - 1.0, y + 4.0)],
            egui::Stroke::new(1.0, SKY),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stardom_core::daily::DayLog;
    use stardom_core::types::ArtistId;

    #[test]
    fn day_sound_follows_the_result_and_the_gig_outcome() {
        let mut w = ArtistWeek::plain(ArtistId(1), WeekKind::Rest, "休息");
        assert_eq!(day_sfx(&w, 0), None);
        w.days[0].result = DayResult::Great;
        w.days[1].result = DayResult::Fail;
        w.days[2].result = DayResult::Good;
        assert_eq!(day_sfx(&w, 0), Some(Sfx::Great));
        assert_eq!(day_sfx(&w, 1), Some(Sfx::Fail));
        assert_eq!(day_sfx(&w, 2), Some(Sfx::Stamp));
        // the gig's outcome decides the last day
        w.gig_outcome = Some(GigOutcome::Failure);
        assert_eq!(day_sfx(&w, 6), Some(Sfx::Fail));
    }

    #[test]
    fn totals_merge_same_kind_and_drop_zero() {
        let mut w = ArtistWeek::plain(ArtistId(1), WeekKind::Rest, "休息");
        w.days[0].deltas = vec![Delta::Stress(-3), Delta::Skill(SkillTarget::Vocal, 4)];
        w.days[1] = DayLog {
            result: DayResult::Good,
            deltas: vec![Delta::Stress(-2), Delta::Skill(SkillTarget::Vocal, 6)],
        };
        w.days[2].deltas = vec![Delta::Popularity(0)];
        assert_eq!(
            week_totals(&w),
            vec![Delta::Stress(-5), Delta::Skill(SkillTarget::Vocal, 10)]
        );
    }
}
