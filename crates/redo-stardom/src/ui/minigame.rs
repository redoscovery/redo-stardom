//! Gig mini-games. When the calendar is clicked and some gig wraps up this
//! week, each finishing gig is played as a short game before the week runs
//! (unless the secretary was told to auto-resolve). The rules live in
//! `stardom_core::minigame`; this module draws them and feeds keys in.
//!
//! Each game has a full-screen background (`sprites/minigames/mg-*.png`) and
//! the artist acts it out with their action sheet
//! (`sprites/characters/<slug>-action.png`, 3×4 frames, see [`Frame`]).
//! Missing art falls back to a painted backdrop and a drawn little figure.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiTextureHandle, egui};
use stardom_core::game::{GameCommand, GameState};
use stardom_core::minigame::{
    self, Aftermath, Arrow, Autograph, Buzzer, Dash, Dodge, Judge, Key, Mark, MiniGame,
    MiniGameKind, PRESS_KEYS, Pose, Press, Rhythm,
};
use stardom_core::types::ArtistId;

use crate::audio::{self, Sfx};
use crate::game_bridge::GameWorld;
use crate::prefs::Preferences;
use crate::scene::Layouts;

use super::advance::start_week;
use super::theme::{self, *};
use super::week_plan::{PlannedActivity, WeekPlan};
use super::widgets;

/// One finishing gig to perform.
#[derive(Debug, Clone)]
pub struct Stage {
    pub artist: ArtistId,
    /// Name shown (the stage name).
    pub name: String,
    /// Real name, for the art lookup.
    pub real_name: String,
    pub gig: String,
    pub kind: MiniGameKind,
    pub ease: f64,
}

/// The gigs that finish when the planned week runs: newly planned one-week
/// gigs and accepted gigs in their last week, in roster order. Each gets one
/// of its category's games, picked by `roll`.
pub fn finishing_stages(game: &GameState, plan: &WeekPlan, roll: u64) -> Vec<Stage> {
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
                real_name: a.real_name().to_string(),
                gig: gig.name.clone(),
                kind: MiniGameKind::for_category(gig.category, roll.wrapping_add(i as u64)),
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
    scores: Vec<(ArtistId, MiniGameKind, f64)>,
    /// Seconds of play in the current game.
    clock: f64,
    /// The last key that counted, and when (for the artist's reaction).
    last: Option<(Key, f64)>,
    /// Practice mode (`REDO_STARDOM_MINIGAME`): scores are thrown away and
    /// the games start over instead of running the week.
    practice: bool,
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
            clock: 0.0,
            last: None,
            practice: false,
        })
    }

    /// The same games over and over, without touching the game state.
    pub fn practice(stages: Vec<Stage>) -> Option<Self> {
        Self::new(stages).map(|run| Self {
            practice: true,
            ..run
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
            clock: 3.0,
            last: None,
            practice: false,
        }
    }

    /// The game being played right now (not its title or result card),
    /// which picks the music.
    pub fn playing_kind(&self) -> Option<MiniGameKind> {
        (self.phase == Phase::Play).then(|| self.stage().kind)
    }

    fn stage(&self) -> &Stage {
        &self.stages[self.current]
    }

    /// Record the current score (or none, when skipped) and move on.
    /// Returns false when there is no next stage.
    fn next(&mut self, score: Option<f64>) -> bool {
        if let Some(s) = score {
            self.scores
                .push((self.stage().artist, self.stage().kind, s));
        }
        self.current += 1;
        let Some(stage) = self.stages.get(self.current) else {
            return false;
        };
        self.game = MiniGame::new(stage.kind, seed(self.current), stage.ease);
        self.phase = Phase::Intro(INTRO);
        self.clock = 0.0;
        self.last = None;
        true
    }

    /// The key that counted within the last `secs`.
    fn recent(&self, secs: f64) -> Option<Key> {
        self.last
            .filter(|(_, at)| self.clock - at < secs)
            .map(|(k, _)| k)
    }
}

/// A fresh seed from the clock (also used to pick each gig's game).
pub fn seed(n: usize) -> u64 {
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

/// This frame's game keys, in order, without key-repeat (holding a key down
/// must not mash for you). They are taken out of egui's input, so the week
/// show that starts in the same frame does not see the press that closed the
/// last result.
fn pressed_keys(ctx: &egui::Context) -> Vec<Key> {
    let key = |k: egui::Key| match k {
        egui::Key::ArrowLeft => Some(Key::Arrow(Arrow::Left)),
        egui::Key::ArrowDown => Some(Key::Arrow(Arrow::Down)),
        egui::Key::ArrowUp => Some(Key::Arrow(Arrow::Up)),
        egui::Key::ArrowRight => Some(Key::Arrow(Arrow::Right)),
        egui::Key::Space | egui::Key::Enter => Some(Key::Action),
        _ => None,
    };
    ctx.input_mut(|i| {
        let mut keys = vec![];
        i.events.retain(|e| match e {
            egui::Event::Key {
                key: k,
                pressed,
                repeat,
                ..
            } => match key(*k) {
                Some(game_key) => {
                    if *pressed && !*repeat {
                        keys.push(game_key);
                    }
                    false
                }
                None => true,
            },
            _ => true,
        });
        // `key_pressed` reads `keys_down` too; clear ours so nothing else fires.
        for k in [
            egui::Key::ArrowLeft,
            egui::Key::ArrowDown,
            egui::Key::ArrowUp,
            egui::Key::ArrowRight,
            egui::Key::Space,
            egui::Key::Enter,
        ] {
            i.keys_down.remove(&k);
        }
        keys
    })
}

// ── Art ──

/// Background slug of each game (`sprites/minigames/<slug>.png`).
fn background(kind: MiniGameKind) -> &'static str {
    match kind {
        MiniGameKind::Rhythm => "mg-stage",
        MiniGameKind::Buzzer => "mg-quiz",
        MiniGameKind::Pose => "mg-studio",
        MiniGameKind::Mark => "mg-filmset",
        MiniGameKind::Autograph => "mg-signing",
        MiniGameKind::Press => "mg-press",
        MiniGameKind::Dodge => "mg-street",
        MiniGameKind::Dash => "mg-taxi",
    }
}

/// Props drawn in front of the artist, and the extras (`crowd`: fans,
/// paparazzi and reporters, see [`Extra`]).
const PROPS: [&str; 3] = ["prop-podium", "prop-table", "crowd"];

/// Cells of `sprites/minigames/crowd.png` (2 rows × 4 columns).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Extra {
    /// Four fans facing left (0..=3).
    Fan(usize),
    /// Aiming a camera to the right; `true` = the flash going off.
    Paparazzo(bool),
    Newspaper,
    TvReporter,
}

impl Extra {
    fn cell(self) -> usize {
        match self {
            Extra::Fan(i) => i % 4,
            Extra::Paparazzo(false) => 4,
            Extra::Paparazzo(true) => 5,
            Extra::Newspaper => 6,
            Extra::TvReporter => 7,
        }
    }
}

/// An extra with the feet at `feet`, at the art's own size (2×).
fn paint_extra(p: &egui::Painter, extra: Extra, feet: egui::Pos2, flip: bool) {
    let Some((texture, size)) = widgets::cg_texture("crowd") else {
        let seed = (extra.cell() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        paint_figure(p, feet, 120.0, Frame::Idle, flip, seed);
        return;
    };
    let cell = egui::vec2(size.x / 4.0, size.y / 2.0);
    let (col, row) = (extra.cell() % 4, extra.cell() / 4);
    let mut uv = egui::Rect::from_min_size(
        egui::pos2(col as f32 / 4.0, row as f32 / 2.0),
        egui::vec2(0.25, 0.5),
    );
    if flip {
        uv = egui::Rect::from_min_max(
            egui::pos2(uv.max.x, uv.min.y),
            egui::pos2(uv.min.x, uv.max.y),
        );
    }
    let rect =
        egui::Rect::from_min_size(feet - egui::vec2(cell.x * PX / 2.0, cell.y * PX), cell * PX);
    p.image(texture, rect, uv, Color32::WHITE);
}

/// Frames of a `<slug>-action.png` sheet (3 rows × 4 columns, row-major).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    Idle = 0,
    PointLeft = 1,
    Crouch = 2,
    Jump = 3,
    PointRight = 4,
    WalkA = 5,
    WalkB = 6,
    Slam = 7,
    SignA = 8,
    SignB = 9,
    Talk = 10,
    Hide = 11,
}

impl Frame {
    fn for_arrow(a: Arrow) -> Self {
        match a {
            Arrow::Left => Frame::PointLeft,
            Arrow::Down => Frame::Crouch,
            Arrow::Up => Frame::Jump,
            Arrow::Right => Frame::PointRight,
        }
    }
}

const SHEET_COLS: usize = 4;
const SHEET_ROWS: usize = 3;

type PendingArt = (String, Handle<Image>);

/// Load the mini-game backgrounds, props and the artists' action sheets that
/// exist on disk, and hand them to egui (under `cg:` keys) once loaded.
pub fn register_minigame_art(
    mut contexts: EguiContexts,
    layouts: Res<Layouts>,
    assets: Res<AssetServer>,
    images: Res<Assets<Image>>,
    mut pending: Local<Option<Vec<PendingArt>>>,
) {
    let list = pending.get_or_insert_with(|| {
        let mut paths: Vec<(String, String)> = MiniGameKind::ALL
            .iter()
            .map(|k| background(*k))
            .chain(PROPS)
            .map(|s| (s.to_string(), format!("sprites/minigames/{s}.png")))
            .collect();
        paths.extend(layouts.characters.0.iter().map(|(_, slug)| {
            (
                format!("action-{slug}"),
                format!("sprites/characters/{slug}-action.png"),
            )
        }));
        paths
            .into_iter()
            .filter(|(_, path)| std::path::Path::new("assets").join(path).exists())
            .map(|(key, path)| (key, assets.load(path)))
            .collect()
    });
    list.retain(|(key, handle)| {
        let Some(image) = images.get(handle) else {
            return true;
        };
        let size = egui::vec2(image.width() as f32, image.height() as f32);
        let texture = contexts.add_image(EguiTextureHandle::Strong(handle.clone()));
        widgets::register_cg(key, texture, size);
        false
    });
}

// ── The system ──

#[allow(clippy::too_many_arguments)]
pub fn minigame_ui(
    mut contexts: EguiContexts,
    run: Option<ResMut<MiniGameRun>>,
    mut commands: Commands,
    mut game: ResMut<GameWorld>,
    mut plan: ResMut<WeekPlan>,
    prefs: Res<Preferences>,
    layouts: Res<Layouts>,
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
    let stage = run.stage().clone();
    let kind = stage.kind;
    let actor = Actor {
        sheet: layouts
            .characters
            .slug(&stage.real_name)
            .and_then(|slug| widgets::cg_texture(&format!("action-{slug}"))),
        seed: widgets::name_seed(&stage.real_name),
    };
    paint_backdrop(&p, screen, kind);

    let mut finished = false;
    match run.phase {
        Phase::Intro(left) => {
            paint_scene(&p, screen, &run, &actor);
            paint_card(&p, screen, 180.0, |p, c| {
                p.text(
                    c - egui::vec2(0.0, 30.0),
                    egui::Align2::CENTER_CENTER,
                    format!("{}！", kind.title()),
                    theme::font(FONT_HUGE),
                    GOLD,
                );
                p.text(
                    c + egui::vec2(0.0, 30.0),
                    egui::Align2::CENTER_CENTER,
                    kind.instruction(),
                    theme::font(FONT_HEADING),
                    TEXT_HI,
                );
            });
            let left = left - dt;
            run.phase = if left <= 0.0 || keys.contains(&Key::Action) {
                Phase::Play
            } else {
                Phase::Intro(left)
            };
        }
        Phase::Play => {
            for k in &keys {
                let before = progress_count(&run.game);
                run.game.press(*k);
                if progress_count(&run.game) != before {
                    audio::play(ctx, Sfx::Blip);
                    run.last = Some((*k, run.clock));
                }
            }
            run.clock += dt;
            run.game.update(dt);
            paint_scene(&p, screen, &run, &actor);
            if run.clock < 0.7 {
                shout(
                    &p,
                    egui::pos2(screen.center().x, screen.top() + 90.0),
                    "開始！",
                    GOLD,
                );
            }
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
            paint_scene(&p, screen, &run, &actor);
            let score = run.game.score();
            let after = Aftermath::of(kind, score);
            paint_card(&p, screen, 250.0, |p, c| {
                let (text, color) = rating(score);
                p.text(
                    c - egui::vec2(0.0, 72.0),
                    egui::Align2::CENTER_CENTER,
                    text,
                    theme::font(FONT_HUGE),
                    color,
                );
                p.text(
                    c - egui::vec2(0.0, 22.0),
                    egui::Align2::CENTER_CENTER,
                    format!("表現 {} 分", (score * 100.0).round() as i32),
                    theme::font(FONT_HEADING),
                    TEXT_HI,
                );
                // what the score does: the gig on one line, the artist on the next
                let labels = after.labels();
                let split = if labels.iter().any(|l| l.starts_with("技能")) {
                    2
                } else {
                    1
                };
                for (i, line) in [&labels[..split], &labels[split..]].iter().enumerate() {
                    p.text(
                        c + egui::vec2(0.0, 18.0 + i as f32 * 26.0),
                        egui::Align2::CENTER_CENTER,
                        line.join("　"),
                        theme::font(FONT_HEADING),
                        if score >= 0.5 { UP } else { DOWN },
                    );
                }
                p.text(
                    c + egui::vec2(0.0, 92.0),
                    egui::Align2::CENTER_CENTER,
                    "按空白鍵繼續",
                    theme::font(FONT_BODY),
                    TEXT_DIM,
                );
            });
            let up = up + dt;
            run.phase = Phase::Result(up);
            if up > 0.5 && keys.contains(&Key::Action) {
                finished = !run.next(Some(score));
            }
        }
    }

    // Header: who, which gig, which round.
    let bar = egui::Rect::from_min_size(screen.min, egui::vec2(screen.width(), 40.0));
    p.rect_filled(bar, 0.0, Color32::from_black_alpha(170));
    p.text(
        egui::pos2(bar.left() + 16.0, bar.center().y),
        egui::Align2::LEFT_CENTER,
        format!("{}「{}」— {}", stage.name, stage.gig, kind.title()),
        theme::font(FONT_HEADING),
        TEXT_HI,
    );
    p.text(
        egui::pos2(bar.right() - 140.0, bar.center().y),
        egui::Align2::RIGHT_CENTER,
        format!("第 {} / {} 場", run.current + 1, run.stages.len()),
        theme::font(FONT_BODY),
        TEXT_DIM,
    );

    // Skip to auto-resolve (this gig only).
    if !matches!(run.phase, Phase::Result(_)) {
        egui::Area::new(egui::Id::new("minigame_skip"))
            .order(egui::Order::Tooltip)
            .fixed_pos(egui::pos2(bar.right() - 124.0, bar.top() + 6.0))
            .show(ctx, |ui| {
                let (label, hint) = if run.practice {
                    ("跳過", "換下一個小遊戲")
                } else {
                    ("交給藝人", "不玩這場，照藝人的實力自動判定")
                };
                if widgets::game_button(ui, label, NAVY_LIGHT, true)
                    .on_hover_text(hint)
                    .clicked()
                {
                    finished = !run.next(None);
                }
            });
    }

    if finished && run.practice {
        let stages = run.stages.clone();
        if let Some(again) = MiniGameRun::practice(stages) {
            *run = again;
        }
    } else if finished {
        for (artist, kind, score) in std::mem::take(&mut run.scores) {
            game.command(GameCommand::PerformGig {
                artist,
                kind,
                score,
            });
        }
        commands.remove_resource::<MiniGameRun>();
        start_week(&mut commands, &mut game, &mut plan, prefs.week_show);
    }
}

/// A number that changes whenever a press counted (for the key sound and
/// the artist's reaction).
fn progress_count(g: &MiniGame) -> usize {
    match g {
        MiniGame::Rhythm(r) => r
            .notes
            .iter()
            .filter(|n| matches!(n.judge, Some(Judge::Perfect | Judge::Good)))
            .count(),
        MiniGame::Buzzer(b) => b.results.len(),
        MiniGame::Pose(p) => p.results.len() * 10 + p.entered,
        MiniGame::Mark(m) => m.results.len(),
        MiniGame::Autograph(a) => (a.signed * 100 + a.strokes) as usize,
        MiniGame::Press(p) => p.results.len(),
        MiniGame::Dodge(d) => d.lane + 1,
        MiniGame::Dash(d) => d.results.len(),
    }
}

// ── Painting: shared ──

/// Canvas pixel → screen point: the 512×384 art fills the 1024×768 window.
const PX: f32 = 2.0;

fn paint_backdrop(p: &egui::Painter, screen: egui::Rect, kind: MiniGameKind) {
    let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
    if let Some((texture, _)) = widgets::cg_texture(background(kind)) {
        p.image(texture, screen, uv, Color32::WHITE);
        return;
    }
    // Painted stand-in: a wall in the game's colour over a wooden floor.
    let wall = match kind {
        MiniGameKind::Rhythm | MiniGameKind::Dodge => Color32::from_rgb(0x1c, 0x18, 0x3c),
        MiniGameKind::Buzzer => Color32::from_rgb(0x3a, 0x2a, 0x6a),
        MiniGameKind::Pose => Color32::from_rgb(0xd8, 0xd0, 0xe8),
        MiniGameKind::Mark => Color32::from_rgb(0x5a, 0x4a, 0x3a),
        MiniGameKind::Autograph => Color32::from_rgb(0x2a, 0x5a, 0x6a),
        MiniGameKind::Press => Color32::from_rgb(0x2a, 0x3a, 0x5a),
        MiniGameKind::Dash => Color32::from_rgb(0x6a, 0xa8, 0xd8),
    };
    let horizon = screen.top() + screen.height() * 0.62;
    p.rect_filled(
        egui::Rect::from_min_max(screen.min, egui::pos2(screen.right(), horizon)),
        0.0,
        wall,
    );
    widgets::paint_dither(
        p,
        egui::Rect::from_min_max(egui::pos2(screen.left(), horizon), screen.max),
        Color32::from_rgb(0x8a, 0x5a, 0x34),
        Color32::from_rgb(0x6a, 0x44, 0x28),
        4.0,
    );
}

/// A dark card in the middle of the screen for the title and the result.
fn paint_card(
    p: &egui::Painter,
    screen: egui::Rect,
    height: f32,
    add: impl FnOnce(&egui::Painter, egui::Pos2),
) {
    let card = egui::Rect::from_center_size(screen.center(), egui::vec2(600.0, height));
    p.rect_filled(
        card,
        0.0,
        Color32::from_rgba_unmultiplied(0x10, 0x10, 0x28, 250),
    );
    theme::paint_border(p, card, FRAME_DARK, FRAME_LIGHT, GOLD);
    add(p, card.center());
}

/// The artist's look: their action sheet, or a drawn figure.
struct Actor {
    sheet: Option<(egui::TextureId, egui::Vec2)>,
    seed: u64,
}

impl Actor {
    /// Draw `frame` with the feet at `feet`, about `height` points tall.
    fn paint(&self, p: &egui::Painter, feet: egui::Pos2, height: f32, frame: Frame, flip: bool) {
        if let Some((texture, size)) = self.sheet {
            let cell = egui::vec2(size.x / SHEET_COLS as f32, size.y / SHEET_ROWS as f32);
            // whole canvas pixels, like the rest of the art
            let scale = ((height / cell.y) / PX).round().max(1.0) * PX;
            let (col, row) = (frame as usize % SHEET_COLS, frame as usize / SHEET_COLS);
            let mut uv = egui::Rect::from_min_size(
                egui::pos2(
                    col as f32 / SHEET_COLS as f32,
                    row as f32 / SHEET_ROWS as f32,
                ),
                egui::vec2(1.0 / SHEET_COLS as f32, 1.0 / SHEET_ROWS as f32),
            );
            if flip {
                uv = egui::Rect::from_min_max(
                    egui::pos2(uv.max.x, uv.min.y),
                    egui::pos2(uv.min.x, uv.max.y),
                );
            }
            let rect = egui::Rect::from_min_size(
                feet - egui::vec2(cell.x * scale / 2.0, cell.y * scale),
                cell * scale,
            );
            p.image(texture, rect, uv, Color32::WHITE);
        } else {
            paint_figure(p, feet, height, frame, flip, self.seed);
        }
    }
}

/// A little chibi drawn from shapes, for artists without an action sheet.
fn paint_figure(p: &egui::Painter, feet: egui::Pos2, h: f32, frame: Frame, flip: bool, seed: u64) {
    const HAIR: [Color32; 4] = [
        Color32::from_rgb(0x2a, 0x1c, 0x18),
        Color32::from_rgb(0x5a, 0x34, 0x20),
        Color32::from_rgb(0x1a, 0x1a, 0x2a),
        Color32::from_rgb(0x7a, 0x4a, 0x2a),
    ];
    const CLOTHES: [Color32; 5] = [ROSE, SKY, MINT, GOLD, PINK];
    let hair = HAIR[(seed % 4) as usize];
    let cloth = CLOTHES[((seed >> 8) % 5) as usize];
    let skin = Color32::from_rgb(0xf4, 0xcc, 0xa4);
    let ink = Color32::from_rgb(0x20, 0x18, 0x28);
    let s = if flip { -1.0 } else { 1.0 };
    // limb angles from straight down (+ toward the image's right), in degrees:
    // (back arm, front arm, back leg, front leg), plus crouch and jump
    let (arms, legs, crouch, jump) = match frame {
        Frame::Idle => ((-12.0, 12.0), (-6.0, 6.0), 0.0, 0.0),
        Frame::PointLeft => ((-95.0, 20.0), (-12.0, 8.0), 0.0, 0.0),
        Frame::PointRight => ((-20.0, 95.0), (-8.0, 12.0), 0.0, 0.0),
        Frame::Crouch => ((-45.0, 45.0), (-40.0, 40.0), 0.14, 0.0),
        Frame::Jump => ((-155.0, 155.0), (-20.0, 20.0), 0.0, 0.14),
        Frame::WalkA => ((25.0, -25.0), (-28.0, 28.0), 0.0, 0.0),
        Frame::WalkB => ((-25.0, 25.0), (28.0, -28.0), 0.0, 0.0),
        Frame::Slam => ((-20.0, 70.0), (-10.0, 10.0), 0.05, 0.0),
        Frame::SignA => ((30.0, 55.0), (-6.0, 6.0), 0.0, 0.0),
        Frame::SignB => ((30.0, 75.0), (-6.0, 6.0), 0.0, 0.0),
        Frame::Talk => ((-12.0, 150.0), (-6.0, 6.0), 0.0, 0.0),
        Frame::Hide => ((140.0, 165.0), (-6.0, 10.0), 0.03, 0.0),
    };
    let dir = |deg: f32| {
        let r = deg.to_radians();
        egui::vec2(r.sin() * s, r.cos())
    };
    let base = feet - egui::vec2(0.0, h * jump);
    let hip = base - egui::vec2(0.0, h * (0.34 - crouch));
    let neck = hip - egui::vec2(0.0, h * 0.24);
    let r = h * 0.2;
    let head = neck - egui::vec2(0.0, r * 0.9);
    let limb = h * 0.08;
    let leg_len = (base.y - hip.y).max(h * 0.12);
    for deg in [legs.0, legs.1] {
        p.line_segment(
            [hip, hip + dir(deg) * leg_len],
            egui::Stroke::new(limb, ink),
        );
    }
    let body = egui::Rect::from_min_max(
        egui::pos2(neck.x - h * 0.13, neck.y),
        egui::pos2(neck.x + h * 0.13, hip.y + h * 0.04),
    );
    p.rect_filled(body.expand(1.5), 2.0, ink);
    p.rect_filled(body, 2.0, cloth);
    let shoulder = neck + egui::vec2(0.0, h * 0.04);
    for deg in [arms.0, arms.1] {
        let hand = shoulder + dir(deg) * h * 0.26;
        p.line_segment([shoulder, hand], egui::Stroke::new(limb, cloth));
        p.circle_filled(hand, limb * 0.6, skin);
    }
    p.circle_filled(head, r + 1.5, ink);
    p.circle_filled(head, r, skin);
    // hair cap and eyes
    p.add(egui::Shape::convex_polygon(
        (0..=12)
            .map(|i| {
                let a = std::f32::consts::PI * (1.0 + i as f32 / 12.0);
                head + egui::vec2(a.cos() * r, a.sin() * r * 1.05 + r * 0.15)
            })
            .collect(),
        hair,
        egui::Stroke::NONE,
    ));
    if frame != Frame::Hide {
        for dx in [-0.35, 0.35] {
            p.circle_filled(head + egui::vec2(dx * r, r * 0.3), r * 0.1, ink);
        }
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

fn shout(p: &egui::Painter, at: egui::Pos2, text: &str, color: Color32) {
    p.text(
        at + egui::vec2(2.0, 2.0),
        egui::Align2::CENTER_CENTER,
        text,
        theme::font(FONT_BIG),
        INK,
    );
    p.text(
        at,
        egui::Align2::CENTER_CENTER,
        text,
        theme::font(FONT_BIG),
        color,
    );
}

/// A speech bubble with `text` (wrapped to `width`) above `tail`.
fn bubble(p: &egui::Painter, tail: egui::Pos2, width: f32, text: &str, color: Color32) {
    let galley = p.layout(text.to_string(), theme::font(FONT_HEADING), INK, width);
    let size = galley.size() + egui::vec2(24.0, 16.0);
    let rect = egui::Rect::from_min_size(
        egui::pos2(tail.x - size.x / 2.0, tail.y - size.y - 12.0),
        size,
    );
    p.add(egui::Shape::convex_polygon(
        vec![
            tail,
            egui::pos2(tail.x - 10.0, rect.bottom() - 1.0),
            egui::pos2(tail.x + 10.0, rect.bottom() - 1.0),
        ],
        color,
        egui::Stroke::NONE,
    ));
    p.rect_filled(rect, 4.0, color);
    p.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(2.0, INK),
        egui::StrokeKind::Inside,
    );
    p.galley(rect.min + egui::vec2(12.0, 8.0), galley, INK);
}

/// Small round markers for finished rounds (gold full marks, red nothing).
fn paint_rounds(p: &egui::Painter, center: egui::Pos2, scores: &[f64], total: usize) {
    for i in 0..total {
        let c = center + egui::vec2((i as f32 - (total as f32 - 1.0) / 2.0) * 28.0, 0.0);
        let fill = match scores.get(i) {
            Some(s) if *s >= 0.8 => GOLD,
            Some(s) if *s > 0.0 => TEXT,
            Some(_) => DOWN,
            None => FRAME_DARK,
        };
        p.circle_filled(c, 10.0, INK);
        p.circle_filled(c, 8.0, fill);
    }
}

/// A timer bar along the bottom.
fn paint_timer(p: &egui::Painter, screen: egui::Rect, left: f64) {
    let bar = egui::Rect::from_min_size(
        egui::pos2(screen.left() + 112.0, screen.bottom() - 30.0),
        egui::vec2(screen.width() - 224.0, 12.0),
    );
    p.rect_filled(bar.expand(2.0), 0.0, INK);
    let frac = left.clamp(0.0, 1.0) as f32;
    let fill = if frac < 0.25 { DOWN } else { GOLD };
    p.rect_filled(
        egui::Rect::from_min_size(bar.min, egui::vec2(bar.width() * frac, bar.height())),
        0.0,
        fill,
    );
}

/// A prop in front of the artist, bottom centre at `at`.
fn paint_prop(p: &egui::Painter, key: &str, at: egui::Pos2) -> bool {
    let Some((texture, size)) = widgets::cg_texture(key) else {
        return false;
    };
    let rect =
        egui::Rect::from_min_size(at - egui::vec2(size.x * PX / 2.0, size.y * PX), size * PX);
    p.image(
        texture,
        rect,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    true
}

// ── Painting: each game ──

const ACTOR_H: f32 = 150.0;

fn paint_scene(p: &egui::Painter, screen: egui::Rect, run: &MiniGameRun, actor: &Actor) {
    let floor = screen.top() + screen.height() * 0.80;
    match &run.game {
        MiniGame::Rhythm(r) => paint_rhythm(p, screen, floor, r, run, actor),
        MiniGame::Buzzer(b) => paint_buzzer(p, screen, floor, b, run, actor),
        MiniGame::Pose(s) => paint_pose(p, screen, floor, s, run, actor),
        MiniGame::Mark(m) => paint_mark(p, screen, floor, m, actor),
        MiniGame::Autograph(a) => paint_autograph(p, screen, floor, a, run, actor),
        MiniGame::Press(q) => paint_press(p, screen, floor, q, run, actor),
        MiniGame::Dodge(d) => paint_dodge(p, screen, floor, d, run, actor),
        MiniGame::Dash(d) => paint_dash(p, screen, d, &run.stage().name),
    }
}

const LANE_COLORS: [Color32; 4] = [ROSE, SKY, MINT, GOLD];

fn paint_rhythm(
    p: &egui::Painter,
    screen: egui::Rect,
    floor: f32,
    r: &Rhythm,
    run: &MiniGameRun,
    actor: &Actor,
) {
    // the artist dances on the left half: each hit strikes that arrow's pose
    let frame = match run.recent(0.3) {
        Some(Key::Arrow(a)) => Frame::for_arrow(a),
        _ if (run.clock * 2.0) as i64 % 2 == 1 => Frame::Crouch,
        _ => Frame::Idle,
    };
    let stage_x = screen.left() + screen.width() * 0.3;
    actor.paint(p, egui::pos2(stage_x, floor), ACTOR_H, frame, false);

    // the note lanes on the right half
    let lane_w = 64.0;
    let left = screen.left() + screen.width() * 0.58;
    let top = screen.top() + 60.0;
    let hit_y = screen.bottom() - 110.0;
    let panel = egui::Rect::from_min_max(
        egui::pos2(left - 8.0, top - 8.0),
        egui::pos2(left + lane_w * 4.0 + 8.0, screen.bottom() - 60.0),
    );
    p.rect_filled(panel, 0.0, Color32::from_black_alpha(170));
    let struck = match run.recent(0.12) {
        Some(Key::Arrow(a)) => Some(a),
        _ => None,
    };
    for (i, a) in Arrow::ALL.into_iter().enumerate() {
        let x = left + i as f32 * lane_w + lane_w / 2.0;
        let target = egui::Rect::from_center_size(egui::pos2(x, hit_y), egui::vec2(40.0, 40.0));
        if struck == Some(a) {
            p.rect_filled(target.expand(10.0), 4.0, LANE_COLORS[i].gamma_multiply(0.5));
            paint_arrow(p, target, a, LANE_COLORS[i]);
        } else {
            paint_arrow(p, target, a, FRAME_DARK);
        }
    }
    p.hline(
        left..=left + lane_w * 4.0,
        hit_y + 24.0,
        egui::Stroke::new(2.0, GOLD),
    );
    let span = hit_y - top;
    for n in &r.notes {
        if n.judge.is_some() {
            continue;
        }
        let y = hit_y - ((n.time - r.time) / Rhythm::FALL) as f32 * span;
        if y < top || y > panel.bottom() {
            continue;
        }
        let lane = n.arrow.lane();
        let x = left + lane as f32 * lane_w + lane_w / 2.0;
        let rect = egui::Rect::from_center_size(egui::pos2(x, y), egui::vec2(38.0, 38.0));
        paint_arrow(p, rect.translate(egui::vec2(2.0, 2.0)), n.arrow, INK);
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
        shout(p, egui::pos2(stage_x, floor - ACTOR_H - 30.0), text, color);
    }
    // the hits in a row, counted back from the latest judged note
    let combo = r
        .notes
        .iter()
        .filter(|n| n.judge.is_some())
        .rev()
        .take_while(|n| n.judge != Some(Judge::Miss))
        .count();
    if combo >= 3 {
        shout(
            p,
            egui::pos2(panel.center().x, top + 20.0),
            &format!("{combo} 連擊！"),
            GOLD,
        );
    }
}

fn paint_buzzer(
    p: &egui::Painter,
    screen: egui::Rect,
    floor: f32,
    b: &Buzzer,
    run: &MiniGameRun,
    actor: &Actor,
) {
    let x = screen.center().x;
    let frame = if run.recent(0.35).is_some() {
        Frame::Slam
    } else {
        Frame::Idle
    };
    actor.paint(p, egui::pos2(x, floor - 30.0), ACTOR_H, frame, false);
    if !paint_prop(p, "prop-podium", egui::pos2(x, floor + 10.0)) {
        let podium = egui::Rect::from_min_max(
            egui::pos2(x - 80.0, floor - 90.0),
            egui::pos2(x + 80.0, floor + 10.0),
        );
        p.rect_filled(podium.expand(2.0), 0.0, INK);
        p.rect_filled(podium, 0.0, SKY);
        p.circle_filled(egui::pos2(x + 40.0, podium.top() - 4.0), 16.0, ROSE);
    }
    // the answer lamp hangs above
    let lamp = egui::pos2(x, screen.top() + 130.0);
    let lit = b.lit();
    p.circle_filled(lamp, 62.0, INK);
    p.circle_filled(lamp, 56.0, if lit { ROSE } else { FRAME_DARK });
    if lit {
        let pulse = ((run.clock * 12.0).sin() * 0.5 + 0.5) as f32;
        p.circle_stroke(lamp, 66.0 + pulse * 8.0, egui::Stroke::new(4.0, GOLD));
        p.text(
            lamp,
            egui::Align2::CENTER_CENTER,
            "按！",
            theme::font(FONT_HUGE),
            TEXT_HI,
        );
    }
    if b.time < 0.0
        && let Some(last) = b.results.last()
    {
        let (text, color) = match last {
            None if b.false_start => ("搶太快了！".to_string(), DOWN),
            None => ("太慢了！".to_string(), DOWN),
            Some(r) => (format!("{r:.2} 秒"), GOLD),
        };
        shout(p, lamp + egui::vec2(0.0, 90.0), &text, color);
    } else if !lit && !b.done() {
        shout(p, lamp + egui::vec2(0.0, 90.0), "預備……", TEXT_HI);
    }
    let scores: Vec<f64> = b.results.iter().map(|r| b.round_score(*r)).collect();
    paint_rounds(
        p,
        egui::pos2(x, screen.bottom() - 30.0),
        &scores,
        Buzzer::ROUNDS,
    );
}

fn paint_pose(
    p: &egui::Painter,
    screen: egui::Rect,
    floor: f32,
    s: &Pose,
    run: &MiniGameRun,
    actor: &Actor,
) {
    let x = screen.center().x;
    // the artist strikes each pose the player enters; the camera flashes
    let frame = match run.recent(0.4) {
        Some(Key::Arrow(a)) if s.inputting() || s.time < 0.0 => Frame::for_arrow(a),
        _ => Frame::Idle,
    };
    actor.paint(p, egui::pos2(x, floor), ACTOR_H, frame, false);
    if run.recent(0.12).is_some() {
        p.rect_filled(screen, 0.0, Color32::from_white_alpha(120));
    }
    let tail = egui::pos2(screen.left() + 150.0, screen.top() + 190.0);
    if let Some((_, a)) = s.showing() {
        bubble(
            p,
            tail,
            200.0,
            "這樣擺！",
            Color32::from_rgb(0xf8, 0xf0, 0xd8),
        );
        let card =
            egui::Rect::from_center_size(tail + egui::vec2(0.0, 60.0), egui::vec2(90.0, 90.0));
        p.rect_filled(card, 4.0, INK);
        paint_arrow(p, card.shrink(12.0), a, PINK);
    } else if s.inputting() {
        bubble(
            p,
            tail,
            200.0,
            "換你了！",
            Color32::from_rgb(0xf8, 0xf0, 0xd8),
        );
        let round = s.results.len();
        let len = s.sequences[round].len();
        let row = egui::pos2(x, screen.bottom() - 80.0);
        for i in 0..len {
            let c = row + egui::vec2((i as f32 - (len as f32 - 1.0) / 2.0) * 64.0, 0.0);
            let slot = egui::Rect::from_center_size(c, egui::vec2(54.0, 54.0));
            p.rect_filled(slot, 0.0, Color32::from_black_alpha(180));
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
        shout(p, egui::pos2(x, floor - ACTOR_H - 30.0), text, color);
    }
    paint_rounds(
        p,
        egui::pos2(x, screen.bottom() - 30.0),
        &s.results,
        s.sequences.len(),
    );
}

fn paint_mark(p: &egui::Painter, screen: egui::Rect, floor: f32, m: &Mark, actor: &Actor) {
    let (left, right) = (screen.left() + 140.0, screen.right() - 140.0);
    let x_at = |v: f64| left + v as f32 * (right - left);
    // the tape mark on the floor
    let mx = x_at(m.mark);
    let tape = egui::Stroke::new(5.0, GOLD);
    p.line_segment(
        [
            egui::pos2(mx - 16.0, floor - 8.0),
            egui::pos2(mx + 16.0, floor + 8.0),
        ],
        tape,
    );
    p.line_segment(
        [
            egui::pos2(mx + 16.0, floor - 8.0),
            egui::pos2(mx - 16.0, floor + 8.0),
        ],
        tape,
    );
    let stopped = m.pause < 0.0;
    let (pos, frame) = if stopped {
        (m.results.last().map_or(m.pos, |(s, _)| *s), Frame::Idle)
    } else if (m.elapsed * 6.0) as i64 % 2 == 0 {
        (m.pos, Frame::WalkA)
    } else {
        (m.pos, Frame::WalkB)
    };
    actor.paint(
        p,
        egui::pos2(x_at(pos), floor),
        ACTOR_H,
        frame,
        m.dir < 0.0 && !stopped,
    );
    bubble(
        p,
        egui::pos2(screen.left() + 120.0, screen.top() + 150.0),
        260.0,
        "走到記號上停住！",
        Color32::from_rgb(0xf8, 0xf0, 0xd8),
    );
    if stopped && let Some((_, s)) = m.results.last() {
        let (text, color) = if *s >= 0.8 {
            ("一次就過！", GOLD)
        } else if *s > 0.0 {
            ("差一點", TEXT_HI)
        } else {
            ("NG！", DOWN)
        };
        shout(
            p,
            egui::pos2(x_at(pos), floor - ACTOR_H - 30.0),
            text,
            color,
        );
    }
    let scores: Vec<f64> = m.results.iter().map(|(_, s)| *s).collect();
    paint_rounds(
        p,
        egui::pos2(screen.center().x, screen.bottom() - 30.0),
        &scores,
        Mark::TAKES,
    );
}

fn paint_autograph(
    p: &egui::Painter,
    screen: egui::Rect,
    floor: f32,
    a: &Autograph,
    run: &MiniGameRun,
    actor: &Actor,
) {
    let x = screen.left() + screen.width() * 0.38;
    let frame = if a.strokes.is_multiple_of(2) {
        Frame::SignA
    } else {
        Frame::SignB
    };
    actor.paint(p, egui::pos2(x, floor - 30.0), ACTOR_H, frame, false);
    if !paint_prop(p, "prop-table", egui::pos2(x, floor + 10.0)) {
        let table = egui::Rect::from_min_max(
            egui::pos2(x - 110.0, floor - 70.0),
            egui::pos2(x + 110.0, floor + 10.0),
        );
        p.rect_filled(table.expand(2.0), 0.0, INK);
        p.rect_filled(table, 0.0, SKY);
    }
    // the queue of fans, stepping up each time an autograph is done
    let step = (a.signed as f32 * 0.6).fract();
    // drawn back to front, so the fan at the table is on top
    for i in (0..5).rev() {
        let fx = x + 150.0 + i as f32 * 80.0 - step * 10.0;
        let fan = Extra::Fan(a.signed as usize + i);
        paint_extra(p, fan, egui::pos2(fx, floor + 4.0 - i as f32 * 6.0), false);
    }
    // progress: the pen strokes on this autograph, and the count
    let strokes = egui::pos2(x, floor - ACTOR_H - 40.0);
    for i in 0..a.per_sign {
        let c = strokes + egui::vec2((i as f32 - (a.per_sign as f32 - 1.0) / 2.0) * 22.0, 0.0);
        p.circle_filled(c, 8.0, INK);
        p.circle_filled(c, 6.0, if i < a.strokes { GOLD } else { FRAME_DARK });
    }
    shout(
        p,
        egui::pos2(screen.right() - 160.0, screen.top() + 90.0),
        &format!("簽名 {} / {}", a.signed, Autograph::TARGET),
        if a.signed >= Autograph::TARGET {
            GOLD
        } else {
            TEXT_HI
        },
    );
    if run.recent(0.2).is_some() && a.strokes == 0 && a.signed > 0 {
        shout(p, strokes - egui::vec2(0.0, 36.0), "謝謝！", GOLD);
    }
    paint_timer(p, screen, 1.0 - a.time / Autograph::DURATION);
}

fn paint_press(
    p: &egui::Painter,
    screen: egui::Rect,
    floor: f32,
    q: &Press,
    run: &MiniGameRun,
    actor: &Actor,
) {
    let x = screen.center().x;
    actor.paint(p, egui::pos2(x, floor - 60.0), ACTOR_H, Frame::Talk, false);
    // the reporters asking, nearer the camera
    paint_extra(
        p,
        Extra::Newspaper,
        egui::pos2(x - 330.0, floor - 8.0),
        false,
    );
    paint_extra(
        p,
        Extra::TvReporter,
        egui::pos2(x + 330.0, floor - 8.0),
        true,
    );
    // camera flashes from the reporters
    let flash = (run.clock * 3.7).fract() < 0.08;
    if flash {
        let fx = screen.left() + ((run.clock * 977.0) % screen.width() as f64) as f32;
        p.circle_filled(
            egui::pos2(fx, floor + 40.0),
            26.0,
            Color32::from_white_alpha(200),
        );
    }
    if q.time < 0.0 {
        // the reaction to the last answer
        if let Some((points, _)) = q.results.last() {
            let (text, color) = if *points >= 1.0 {
                ("記者們頻頻點頭", GOLD)
            } else if *points > 0.0 {
                ("場面有點冷", TEXT_HI)
            } else {
                ("全場一片譁然！", DOWN)
            };
            shout(p, egui::pos2(x, screen.top() + 120.0), text, color);
        }
    } else if let Some((question, order)) = q.current() {
        bubble(
            p,
            egui::pos2(x - 200.0, screen.top() + 180.0),
            420.0,
            &format!("記者：「{}」", question.ask),
            Color32::from_rgb(0xf8, 0xf0, 0xd8),
        );
        let w = 316.0;
        for (slot, key) in PRESS_KEYS.iter().enumerate() {
            let cx = x + (slot as f32 - 1.0) * (w + 12.0);
            let card = egui::Rect::from_center_size(
                egui::pos2(cx, screen.bottom() - 92.0),
                egui::vec2(w, 80.0),
            );
            p.rect_filled(
                card,
                0.0,
                Color32::from_rgba_unmultiplied(0x10, 0x10, 0x28, 250),
            );
            p.rect_stroke(
                card,
                0.0,
                egui::Stroke::new(2.0, FRAME_LIGHT),
                egui::StrokeKind::Inside,
            );
            paint_arrow(
                p,
                egui::Rect::from_min_size(
                    egui::pos2(card.left() + 12.0, card.center().y - 15.0),
                    egui::vec2(30.0, 30.0),
                ),
                *key,
                GOLD,
            );
            let galley = p.layout(
                question.answers[order[slot]].0.to_string(),
                theme::font(FONT_HEADING),
                TEXT_HI,
                w - 68.0,
            );
            let at = egui::pos2(card.left() + 54.0, card.center().y - galley.size().y / 2.0);
            p.galley(at, galley, TEXT_HI);
        }
        paint_timer(p, screen, 1.0 - q.time / q.limit);
    }
    let scores: Vec<f64> = q.results.iter().map(|(s, _)| *s).collect();
    paint_rounds(
        p,
        egui::pos2(x, screen.top() + 64.0),
        &scores,
        Press::ROUNDS,
    );
}

fn paint_dodge(
    p: &egui::Painter,
    screen: egui::Rect,
    floor: f32,
    d: &Dodge,
    run: &MiniGameRun,
    actor: &Actor,
) {
    let lane_w = 220.0;
    let lane_x = |l: usize| screen.center().x + (l as f32 - 1.0) * lane_w;
    let aimed = d.aimed();
    // a paparazzo at the edge for each aimed lane; flash for a moment after
    let flashing = d
        .flashes
        .iter()
        .any(|f| f.caught.is_some() && d.time - f.time < 0.25);
    let mut left_taken = false;
    for l in &aimed {
        let on_left = *l == 0 || (*l == 1 && !left_taken);
        left_taken |= on_left;
        let (px, flip) = if on_left {
            (screen.left() + 70.0, false)
        } else {
            (screen.right() - 70.0, true)
        };
        paint_extra(
            p,
            Extra::Paparazzo(flashing),
            egui::pos2(px, floor + 40.0),
            flip,
        );
    }
    for l in 0..Dodge::LANES {
        let x = lane_x(l);
        if aimed.contains(&l) {
            // a lens catching the light, and a target on the pavement
            let ring = egui::pos2(x, floor - 70.0);
            let blink = (run.clock * 10.0) as i64 % 2 == 0;
            let c = if blink { DOWN } else { GOLD };
            p.circle_stroke(ring, 70.0, egui::Stroke::new(4.0, c));
            p.line_segment(
                [ring - egui::vec2(84.0, 0.0), ring + egui::vec2(84.0, 0.0)],
                egui::Stroke::new(2.0, c),
            );
            p.line_segment(
                [ring - egui::vec2(0.0, 84.0), ring + egui::vec2(0.0, 84.0)],
                egui::Stroke::new(2.0, c),
            );
        }
    }
    // a flash that just went off
    let recent = d
        .flashes
        .iter()
        .filter(|f| f.caught.is_some() && d.time - f.time < 0.25)
        .flat_map(|f| f.lanes.iter().copied());
    for l in recent {
        let col = egui::Rect::from_center_size(
            egui::pos2(lane_x(l), screen.center().y),
            egui::vec2(lane_w, screen.height()),
        );
        p.rect_filled(col, 0.0, Color32::from_white_alpha(150));
    }
    let caught_now = d
        .flashes
        .iter()
        .any(|f| f.caught == Some(true) && d.time - f.time < 0.5);
    let frame = if caught_now {
        Frame::Hide
    } else if (run.clock * 5.0) as i64 % 2 == 0 {
        Frame::WalkA
    } else {
        Frame::WalkB
    };
    let flip = matches!(run.recent(0.3), Some(Key::Arrow(Arrow::Left)));
    actor.paint(p, egui::pos2(lane_x(d.lane), floor), ACTOR_H, frame, flip);
    if caught_now {
        shout(
            p,
            egui::pos2(lane_x(d.lane), floor - ACTOR_H - 30.0),
            "被拍到了！",
            DOWN,
        );
    }
    let scores: Vec<f64> = d
        .flashes
        .iter()
        .map(|f| match f.caught {
            Some(false) => 1.0,
            Some(true) => 0.0,
            None => -1.0,
        })
        .take_while(|s| *s >= 0.0)
        .collect();
    paint_rounds(
        p,
        egui::pos2(screen.center().x, screen.bottom() - 30.0),
        &scores,
        Dodge::FLASHES,
    );
}

fn paint_dash(p: &egui::Painter, screen: egui::Rect, d: &Dash, name: &str) {
    let center = egui::pos2(screen.center().x, screen.top() + screen.height() * 0.42);
    // the artist in the back seat, urging the driver on
    let face = egui::Rect::from_min_size(
        egui::pos2(screen.left() + 24.0, screen.bottom() - 184.0),
        egui::vec2(120.0, 140.0),
    );
    widgets::paint_portrait_card(p, face, name, 40, None);
    let line = match d.results.last() {
        Some((points, _)) if d.time < 0.0 && *points < 1.0 => "司機大哥，走錯了啦！",
        Some(_) if d.time < 0.0 => "好險，趕上了！",
        _ if d.sign() == Some(Arrow::Down) => "紅燈！停車停車！",
        _ => "快一點，要遲到了！",
    };
    bubble(
        p,
        egui::pos2(face.right() + 40.0, face.top() + 30.0),
        320.0,
        line,
        Color32::from_rgb(0xf8, 0xf0, 0xd8),
    );
    if d.time >= 0.0
        && let Some(sign) = d.sign()
    {
        // the crossroads sign grows as the taxi gets closer
        let size = 50.0 + 130.0 * d.progress() as f32;
        let board = egui::Rect::from_center_size(center, egui::vec2(size, size));
        p.rect_filled(board.expand(4.0), 4.0, INK);
        if sign == Arrow::Down {
            // a red light: brake
            p.rect_filled(board, 4.0, Color32::from_rgb(0x30, 0x30, 0x30));
            p.circle_filled(board.center(), size * 0.32, DOWN);
        } else {
            p.rect_filled(board, 4.0, Color32::from_rgb(0x2a, 0x6a, 0xc8));
            paint_arrow(p, board.shrink(size * 0.18), sign, TEXT_HI);
        }
        p.line_segment(
            [
                egui::pos2(center.x, board.bottom() + 4.0),
                egui::pos2(center.x, board.bottom() + 40.0),
            ],
            egui::Stroke::new(6.0, INK),
        );
        paint_timer(p, screen, 1.0 - d.progress());
    } else if let Some((points, key)) = d.results.last() {
        let (text, color) = match (points >= &1.0, key) {
            (true, _) => ("趕上了！", GOLD),
            (false, None) => ("錯過路口了！", DOWN),
            (false, Some(_)) => ("走錯路了！", DOWN),
        };
        shout(p, center, text, color);
    }
    let scores: Vec<f64> = d.results.iter().map(|(s, _)| *s).collect();
    paint_rounds(
        p,
        egui::pos2(screen.center().x, screen.top() + 64.0),
        &scores,
        Dash::CROSSROADS,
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
        let stages = finishing_stages(&game, &plan, 0);
        assert_eq!(stages.len(), 1);
        assert_eq!(stages[0].artist, ArtistId(0));
        assert!(MiniGameKind::choices(GigCategory::Variety).contains(&stages[0].kind));
    }

    #[test]
    fn held_keys_do_not_repeat_and_are_taken_from_egui() {
        let ctx = egui::Context::default();
        let key = |k, repeat| egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: egui::Modifiers::NONE,
        };
        let input = egui::RawInput {
            events: vec![
                key(egui::Key::Space, false),
                key(egui::Key::Space, true),
                key(egui::Key::ArrowLeft, false),
                key(egui::Key::A, false),
            ],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            assert_eq!(
                pressed_keys(ctx),
                vec![Key::Action, Key::Arrow(Arrow::Left)]
            );
            // later systems no longer see the game keys, but others survive
            assert!(!ctx.input(|i| i.key_pressed(egui::Key::Space)));
            assert!(ctx.input(|i| i.key_pressed(egui::Key::A)));
        });
    }
}
