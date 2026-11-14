//! Gig mini-games. When the calendar is clicked and some gig wraps up this
//! week, each finishing gig is played as a short game before the week runs
//! (unless the secretary was told to auto-resolve). The rules live in
//! `stardom_core::minigame`; this module draws them and feeds keys in.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use stardom_core::game::{GameCommand, GameState};
use stardom_core::minigame::{
    self, Arrow, Buzzer, Judge, Key, Mark, MiniGame, MiniGameKind, Pose, Rhythm,
};
use stardom_core::types::ArtistId;

use crate::audio::{self, Sfx};
use crate::game_bridge::GameWorld;
use crate::prefs::Preferences;

use super::advance::start_week;
use super::theme::{self, *};
use super::week_plan::{PlannedActivity, WeekPlan};
use super::widgets;

/// One finishing gig to perform.
#[derive(Debug, Clone)]
pub struct Stage {
    pub artist: ArtistId,
    pub name: String,
    pub gig: String,
    pub kind: MiniGameKind,
    pub ease: f64,
}

/// The gigs that finish when the planned week runs: newly planned one-week
/// gigs and accepted gigs in their last week, in roster order.
pub fn finishing_stages(game: &GameState, plan: &WeekPlan) -> Vec<Stage> {
    game.artists
        .iter()
        .enumerate()
        .filter_map(|(i, a)| {
            let gig = match plan.assignments.get(&i) {
                Some(PlannedActivity::Gig(g)) if g.duration_weeks <= 1 => Some(g),
                _ => game.gig_finishing(i),
            }?;
            Some(Stage {
                artist: a.id,
                name: a.name.clone(),
                gig: gig.name.clone(),
                kind: MiniGameKind::for_category(gig.category),
                ease: minigame::ease(&gig.skill_weights, &a.skills),
            })
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Title card with the order; counts down.
    Intro(f64),
    Play,
    /// Result card; how long it has been up.
    Result(f64),
}

/// The mini-games in progress; the week runs once the last one is done.
#[derive(Resource)]
pub struct MiniGameRun {
    stages: Vec<Stage>,
    current: usize,
    game: MiniGame,
    phase: Phase,
    scores: Vec<(ArtistId, f64)>,
}

const INTRO: f64 = 1.6;

impl MiniGameRun {
    pub fn new(stages: Vec<Stage>) -> Option<Self> {
        let first = stages.first()?;
        let game = MiniGame::new(first.kind, seed(0), first.ease);
        Some(Self {
            stages,
            current: 0,
            game,
            phase: Phase::Intro(INTRO),
            scores: vec![],
        })
    }

    /// A run already under way (or at its result card), for the screenshot tour.
    pub fn playing(stage: Stage, game: MiniGame, result: bool) -> Self {
        Self {
            stages: vec![stage],
            current: 0,
            game,
            phase: if result {
                Phase::Result(0.0)
            } else {
                Phase::Play
            },
            scores: vec![],
        }
    }

    fn stage(&self) -> &Stage {
        &self.stages[self.current]
    }

    /// Record the current score (or none, when skipped) and move on.
    /// Returns false when there is no next stage.
    fn next(&mut self, score: Option<f64>) -> bool {
        if let Some(s) = score {
            self.scores.push((self.stage().artist, s));
        }
        self.current += 1;
        let Some(stage) = self.stages.get(self.current) else {
            return false;
        };
        self.game = MiniGame::new(stage.kind, seed(self.current), stage.ease);
        self.phase = Phase::Intro(INTRO);
        true
    }
}

fn seed(n: usize) -> u64 {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    t ^ (n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

fn rating(score: f64) -> (&'static str, Color32) {
    if score >= 0.8 {
        ("精彩演出！", GOLD)
    } else if score >= 0.5 {
        ("表現不錯", TEXT_HI)
    } else {
        ("有點失常……", DOWN)
    }
}

/// This frame's game keys. They are consumed, so the week show that starts
/// in the same frame does not see the press that closed the last result.
fn pressed_keys(ctx: &egui::Context) -> Vec<Key> {
    ctx.input_mut(|i| {
        let mut keys = vec![];
        for (k, a) in [
            (egui::Key::ArrowLeft, Arrow::Left),
            (egui::Key::ArrowDown, Arrow::Down),
            (egui::Key::ArrowUp, Arrow::Up),
            (egui::Key::ArrowRight, Arrow::Right),
        ] {
            if i.consume_key(egui::Modifiers::NONE, k) {
                keys.push(Key::Arrow(a));
            }
        }
        let space = i.consume_key(egui::Modifiers::NONE, egui::Key::Space);
        let enter = i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
        if space || enter {
            keys.push(Key::Action);
        }
        keys
    })
}

#[allow(clippy::too_many_arguments)]
pub fn minigame_ui(
    mut contexts: EguiContexts,
    run: Option<ResMut<MiniGameRun>>,
    mut commands: Commands,
    mut game: ResMut<GameWorld>,
    mut plan: ResMut<WeekPlan>,
    prefs: Res<Preferences>,
    time: Res<Time>,
) {
    let Some(mut run) = run else { return };
    let Ok(ctx) = contexts.ctx_mut() else { return };
    ctx.request_repaint();
    let dt = time.delta_secs_f64().min(0.1);
    let keys = pressed_keys(ctx);

    let screen = ctx.content_rect();
    let p = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("minigame"),
    ));
    widgets::paint_dither(&p, screen, INK, NAVY, 4.0);

    let stage = run.stage().clone();
    let kind = stage.kind;
    // Header
    p.text(
        egui::pos2(screen.center().x, 40.0),
        egui::Align2::CENTER_CENTER,
        format!("{}「{}」", stage.name, stage.gig),
        theme::font(FONT_HEADING),
        TEXT_HI,
    );
    p.text(
        egui::pos2(screen.center().x, 66.0),
        egui::Align2::CENTER_CENTER,
        format!("第 {} / {} 場", run.current + 1, run.stages.len()),
        theme::font(FONT_BODY),
        TEXT_DIM,
    );
    let board = egui::Rect::from_center_size(
        egui::pos2(screen.center().x, screen.center().y + 10.0),
        egui::vec2(640.0, 480.0),
    );
    p.rect_filled(board, 0.0, NAVY_MID);
    theme::paint_border(&p, board, FRAME_DARK, FRAME_LIGHT, GOLD);

    let mut finished = false;
    match run.phase {
        Phase::Intro(left) => {
            paint_intro(&p, board, kind);
            let left = left - dt;
            run.phase = if left <= 0.0 || keys.contains(&Key::Action) {
                Phase::Play
            } else {
                Phase::Intro(left)
            };
        }
        Phase::Play => {
            for k in &keys {
                let before = judge_count(&run.game);
                run.game.press(*k);
                if judge_count(&run.game) > before {
                    audio::play(ctx, Sfx::Blip);
                }
            }
            run.game.update(dt);
            paint_game(&p, board, &run.game, ctx.input(|i| i.time));
            if run.game.done() {
                audio::play(
                    ctx,
                    if run.game.score() >= 0.5 {
                        Sfx::Great
                    } else {
                        Sfx::Fail
                    },
                );
                run.phase = Phase::Result(0.0);
            }
        }
        Phase::Result(up) => {
            paint_result(&p, board, run.game.score());
            let up = up + dt;
            run.phase = Phase::Result(up);
            if up > 0.5 && keys.contains(&Key::Action) {
                let score = run.game.score();
                finished = !run.next(Some(score));
            }
        }
    }

    // Skip to auto-resolve (this gig only).
    if !matches!(run.phase, Phase::Result(_)) {
        egui::Area::new(egui::Id::new("minigame_skip"))
            .order(egui::Order::Tooltip)
            .fixed_pos(egui::pos2(board.right() - 120.0, board.bottom() + 12.0))
            .show(ctx, |ui| {
                if widgets::game_button(ui, "交給藝人", NAVY_LIGHT, true)
                    .on_hover_text("不玩這場，照藝人的實力自動判定")
                    .clicked()
                {
                    finished = !run.next(None);
                }
            });
    }

    if finished {
        for (artist, score) in std::mem::take(&mut run.scores) {
            game.command(GameCommand::PerformGig { artist, score });
        }
        commands.remove_resource::<MiniGameRun>();
        start_week(&mut commands, &mut game, &mut plan, prefs.week_show);
    }
}

/// Counts that change when a press registered (for the key sound).
fn judge_count(g: &MiniGame) -> usize {
    match g {
        MiniGame::Rhythm(r) => r.notes.iter().filter(|n| n.judge.is_some()).count(),
        MiniGame::Buzzer(b) => b.results.len(),
        MiniGame::Pose(p) => p.results.len() * 10 + p.entered,
        MiniGame::Mark(m) => m.results.len(),
    }
}

fn paint_intro(p: &egui::Painter, board: egui::Rect, kind: MiniGameKind) {
    p.text(
        board.center() - egui::vec2(0.0, 40.0),
        egui::Align2::CENTER_CENTER,
        format!("{}！", kind.title()),
        theme::font(FONT_HUGE),
        GOLD,
    );
    p.text(
        board.center() + egui::vec2(0.0, 30.0),
        egui::Align2::CENTER_CENTER,
        kind.instruction(),
        theme::font(FONT_HEADING),
        TEXT_HI,
    );
}

fn paint_result(p: &egui::Painter, board: egui::Rect, score: f64) {
    let (text, color) = rating(score);
    p.text(
        board.center() - egui::vec2(0.0, 40.0),
        egui::Align2::CENTER_CENTER,
        text,
        theme::font(FONT_HUGE),
        color,
    );
    p.text(
        board.center() + egui::vec2(0.0, 20.0),
        egui::Align2::CENTER_CENTER,
        format!("表現 {} 分", (score * 100.0).round() as i32),
        theme::font(FONT_HEADING),
        TEXT_HI,
    );
    p.text(
        board.center() + egui::vec2(0.0, 60.0),
        egui::Align2::CENTER_CENTER,
        "按空白鍵繼續",
        theme::font(FONT_BODY),
        TEXT_DIM,
    );
}

fn paint_game(p: &egui::Painter, board: egui::Rect, g: &MiniGame, t: f64) {
    match g {
        MiniGame::Rhythm(r) => paint_rhythm(p, board, r),
        MiniGame::Buzzer(b) => paint_buzzer(p, board, b, t),
        MiniGame::Pose(s) => paint_pose(p, board, s),
        MiniGame::Mark(m) => paint_mark(p, board, m),
    }
}

/// A solid arrow pointing `a`, filling `rect`: a triangle head on a stem.
fn paint_arrow(p: &egui::Painter, rect: egui::Rect, a: Arrow, fill: Color32) {
    let c = rect.center();
    let h = rect.width().min(rect.height()) / 2.0;
    let dir = match a {
        Arrow::Left => egui::vec2(-1.0, 0.0),
        Arrow::Right => egui::vec2(1.0, 0.0),
        Arrow::Up => egui::vec2(0.0, -1.0),
        Arrow::Down => egui::vec2(0.0, 1.0),
    };
    let side = egui::vec2(-dir.y, dir.x);
    let none = egui::Stroke::NONE;
    p.add(egui::Shape::convex_polygon(
        vec![c + dir * h, c + side * h, c - side * h],
        fill,
        none,
    ));
    let stem = h * 0.4;
    p.add(egui::Shape::convex_polygon(
        vec![
            c + side * stem,
            c - dir * h + side * stem,
            c - dir * h - side * stem,
            c - side * stem,
        ],
        fill,
        none,
    ));
}

const LANE_COLORS: [Color32; 4] = [ROSE, SKY, MINT, GOLD];

fn paint_rhythm(p: &egui::Painter, board: egui::Rect, r: &Rhythm) {
    let lane_w = 80.0;
    let left = board.center().x - lane_w * 2.0;
    let top = board.top() + 20.0;
    let hit_y = board.bottom() - 70.0;
    for (i, a) in Arrow::ALL.into_iter().enumerate() {
        let x = left + i as f32 * lane_w;
        let lane = egui::Rect::from_min_max(
            egui::pos2(x + 4.0, top),
            egui::pos2(x + lane_w - 4.0, board.bottom() - 20.0),
        );
        p.rect_filled(lane, 0.0, NAVY);
        // the hit-line target
        let target = egui::Rect::from_center_size(
            egui::pos2(lane.center().x, hit_y),
            egui::vec2(44.0, 44.0),
        );
        paint_arrow(p, target, a, FRAME_DARK);
    }
    p.hline(
        left..=left + lane_w * 4.0,
        hit_y + 26.0,
        egui::Stroke::new(2.0, GOLD),
    );
    let span = hit_y - top;
    for n in &r.notes {
        if n.judge.is_some() {
            continue;
        }
        let y = hit_y - ((n.time - r.time) / Rhythm::FALL) as f32 * span;
        if y < top - 20.0 || y > board.bottom() {
            continue;
        }
        let lane = n.arrow.lane();
        let x = left + lane as f32 * lane_w + lane_w / 2.0;
        let rect = egui::Rect::from_center_size(egui::pos2(x, y), egui::vec2(40.0, 40.0));
        paint_arrow(p, rect, n.arrow, LANE_COLORS[lane]);
    }
    if let Some((judge, at)) = r.last
        && r.time - at < 0.5
    {
        let (text, color) = match judge {
            Judge::Perfect => ("完美！", GOLD),
            Judge::Good => ("不錯", TEXT_HI),
            Judge::Miss => ("漏拍", DOWN),
        };
        p.text(
            egui::pos2(board.right() - 70.0, board.center().y),
            egui::Align2::CENTER_CENTER,
            text,
            theme::font(FONT_BIG),
            color,
        );
    }
}

/// Small round markers for finished rounds (gold full marks, dim nothing).
fn paint_rounds(p: &egui::Painter, center: egui::Pos2, scores: &[f64], total: usize) {
    for i in 0..total {
        let c = center + egui::vec2((i as f32 - (total as f32 - 1.0) / 2.0) * 28.0, 0.0);
        let fill = match scores.get(i) {
            Some(s) if *s >= 0.8 => GOLD,
            Some(s) if *s > 0.0 => TEXT,
            Some(_) => DOWN,
            None => FRAME_DARK,
        };
        p.circle_filled(c, 9.0, fill);
    }
}

fn paint_buzzer(p: &egui::Painter, board: egui::Rect, b: &Buzzer, t: f64) {
    let lamp = board.center() - egui::vec2(0.0, 30.0);
    let lit = b.lit();
    p.circle_filled(lamp + egui::vec2(0.0, 8.0), 92.0, INK);
    p.circle_filled(lamp, 90.0, if lit { ROSE } else { FRAME_DARK });
    if lit {
        // a flashing ring
        let pulse = ((t * 12.0).sin() * 0.5 + 0.5) as f32;
        p.circle_stroke(lamp, 100.0 + pulse * 8.0, egui::Stroke::new(4.0, GOLD));
        p.text(
            lamp,
            egui::Align2::CENTER_CENTER,
            "按！",
            theme::font(FONT_HUGE),
            TEXT_HI,
        );
    } else if b.time >= 0.0 {
        p.text(
            lamp,
            egui::Align2::CENTER_CENTER,
            "……",
            theme::font(FONT_BIG),
            TEXT_DIM,
        );
    }
    // feedback for the last round while pausing
    if b.time < 0.0
        && let Some(last) = b.results.last()
    {
        let text = match last {
            None => "太早或太慢！".to_string(),
            Some(r) => format!("{:.2} 秒", r),
        };
        let color = if b.round_score(*last) > 0.0 {
            GOLD
        } else {
            DOWN
        };
        p.text(
            lamp,
            egui::Align2::CENTER_CENTER,
            text,
            theme::font(FONT_BIG),
            color,
        );
    }
    let scores: Vec<f64> = b.results.iter().map(|r| b.round_score(*r)).collect();
    paint_rounds(
        p,
        egui::pos2(board.center().x, board.bottom() - 60.0),
        &scores,
        Buzzer::ROUNDS,
    );
}

fn paint_pose(p: &egui::Painter, board: egui::Rect, s: &Pose) {
    let center = board.center() - egui::vec2(0.0, 40.0);
    if let Some((_, a)) = s.showing() {
        p.text(
            egui::pos2(center.x, board.top() + 40.0),
            egui::Align2::CENTER_CENTER,
            "攝影師：「這樣擺！」",
            theme::font(FONT_HEADING),
            TEXT_HI,
        );
        paint_arrow(
            p,
            egui::Rect::from_center_size(center, egui::vec2(140.0, 140.0)),
            a,
            PINK,
        );
    } else if s.inputting() {
        p.text(
            egui::pos2(center.x, board.top() + 40.0),
            egui::Align2::CENTER_CENTER,
            "換你了！",
            theme::font(FONT_HEADING),
            GOLD,
        );
        // one slot per pose, filled as they are entered
        let round = s.results.len();
        let len = s.sequences[round].len();
        for i in 0..len {
            let c = center + egui::vec2((i as f32 - (len as f32 - 1.0) / 2.0) * 70.0, 0.0);
            let slot = egui::Rect::from_center_size(c, egui::vec2(60.0, 60.0));
            p.rect_filled(slot, 0.0, NAVY);
            p.rect_stroke(
                slot,
                0.0,
                egui::Stroke::new(2.0, FRAME_LIGHT),
                egui::StrokeKind::Inside,
            );
            if i < s.entered {
                paint_arrow(p, slot.shrink(10.0), s.sequences[round][i], MINT);
            }
        }
    } else if let Some(last) = s.results.last() {
        let (text, color) = if *last >= 1.0 {
            ("完美！", GOLD)
        } else {
            ("擺錯了", DOWN)
        };
        p.text(
            center,
            egui::Align2::CENTER_CENTER,
            text,
            theme::font(FONT_BIG),
            color,
        );
    }
    paint_rounds(
        p,
        egui::pos2(board.center().x, board.bottom() - 60.0),
        &s.results,
        s.sequences.len(),
    );
}

fn paint_mark(p: &egui::Painter, board: egui::Rect, m: &Mark) {
    let floor = egui::Rect::from_center_size(
        board.center() + egui::vec2(0.0, 40.0),
        egui::vec2(520.0, 24.0),
    );
    p.text(
        egui::pos2(board.center().x, board.top() + 40.0),
        egui::Align2::CENTER_CENTER,
        "導演：「走到記號上停住！」",
        theme::font(FONT_HEADING),
        TEXT_HI,
    );
    p.rect_filled(floor, 0.0, Color32::from_rgb(0x6a, 0x48, 0x30));
    let x_at = |v: f64| floor.left() + v as f32 * floor.width();
    // the tape mark: an X
    let mx = x_at(m.mark);
    let (top, bottom) = (floor.top() + 2.0, floor.bottom() - 2.0);
    let tape = egui::Stroke::new(3.0, GOLD);
    p.line_segment(
        [egui::pos2(mx - 10.0, top), egui::pos2(mx + 10.0, bottom)],
        tape,
    );
    p.line_segment(
        [egui::pos2(mx + 10.0, top), egui::pos2(mx - 10.0, bottom)],
        tape,
    );
    // the actor: a small figure above the floor
    let (pos, stopped) = if m.pause < 0.0 {
        (m.results.last().map_or(m.pos, |(s, _)| *s), true)
    } else {
        (m.pos, false)
    };
    let x = x_at(pos);
    let body =
        egui::Rect::from_center_size(egui::pos2(x, floor.top() - 34.0), egui::vec2(20.0, 44.0));
    p.rect_filled(body, 0.0, SKY);
    p.circle_filled(
        egui::pos2(x, body.top() - 12.0),
        12.0,
        Color32::from_rgb(0xf0, 0xc8, 0xa0),
    );
    p.line_segment(
        [
            egui::pos2(x, floor.top() - 8.0),
            egui::pos2(x, floor.bottom() + 12.0),
        ],
        egui::Stroke::new(2.0, TEXT_HI),
    );
    if stopped && let Some((_, s)) = m.results.last() {
        let (text, color) = if *s >= 0.8 {
            ("一次就過！", GOLD)
        } else if *s > 0.0 {
            ("差一點", TEXT_HI)
        } else {
            ("NG！", DOWN)
        };
        p.text(
            egui::pos2(board.center().x, floor.bottom() + 60.0),
            egui::Align2::CENTER_CENTER,
            text,
            theme::font(FONT_BIG),
            color,
        );
    }
    let scores: Vec<f64> = m.results.iter().map(|(_, s)| *s).collect();
    paint_rounds(
        p,
        egui::pos2(board.center().x, board.bottom() - 40.0),
        &scores,
        Mark::TAKES,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use stardom_core::artist::Artist;
    use stardom_core::attribute::BaseAttributes;
    use stardom_core::config::Settings;
    use stardom_core::gig::{GigCategory, GigDef};
    use stardom_core::stats::RecognitionTier;
    use stardom_core::types::GigId;

    fn gig(weeks: u32, category: GigCategory) -> GigDef {
        GigDef {
            id: GigId(1),
            name: "通告".to_string(),
            category,
            duration_weeks: weeks,
            required_recognition_tier: RecognitionTier::Unknown,
            skill_weights: vec![],
            base_pay: 0,
            recognition_reward: 0,
            reputation_reward: 0,
            stress_cost: 0,
            ideal_image_tags: vec![],
            conflicting_image_tags: vec![],
            personality_preference: None,
            skill_gains: vec![],
        }
    }

    #[test]
    fn only_gigs_ending_this_week_are_played() {
        let mut game = GameState::new(Settings::default());
        for i in 0..3 {
            let attrs = BaseAttributes::default();
            game.artists
                .push(Artist::new(ArtistId(i), format!("A{i}"), 18, attrs));
        }
        let mut plan = WeekPlan::default();
        plan.assign(0, PlannedActivity::Gig(gig(1, GigCategory::Variety)));
        plan.assign(1, PlannedActivity::Gig(gig(2, GigCategory::Music)));
        plan.assign(2, PlannedActivity::Rest);
        let stages = finishing_stages(&game, &plan);
        assert_eq!(stages.len(), 1);
        assert_eq!(stages[0].artist, ArtistId(0));
        assert_eq!(stages[0].kind, MiniGameKind::Buzzer);
    }
}
