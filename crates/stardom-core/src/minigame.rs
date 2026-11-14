//! Gig mini-games: short WarioWare-style rounds the player can play when a
//! gig wraps up. Each game is a pure state machine driven by `update(dt)` and
//! `press(key)`, so the presentation only draws it and feeds keys in.
//!
//! A finished game gives a score in 0..=1; [`performance_factor`] turns it
//! into a multiplier on the gig's success ratio (no score = auto-resolve, ×1).
//! The artist's skill (`ease`, 0..=1) widens timing windows and slows things
//! down, so a strong artist is easier to play well.

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::attribute::ProfessionalSkills;
use crate::gig::GigCategory;
use crate::training::SkillTarget;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MiniGameKind {
    /// 打歌: arrow notes fall to a hit line.
    Rhythm,
    /// 搶答: hit the buzzer as soon as the lamp lights.
    Buzzer,
    /// 擺姿勢: repeat the photographer's pose sequence.
    Pose,
    /// 走位: stop the sliding marker on the tape mark.
    Mark,
}

impl MiniGameKind {
    pub const ALL: [MiniGameKind; 4] = [
        MiniGameKind::Rhythm,
        MiniGameKind::Buzzer,
        MiniGameKind::Pose,
        MiniGameKind::Mark,
    ];

    pub fn for_category(category: GigCategory) -> Self {
        match category {
            GigCategory::Music | GigCategory::Creative => MiniGameKind::Rhythm,
            GigCategory::Variety => MiniGameKind::Buzzer,
            GigCategory::Modeling | GigCategory::Endorsement => MiniGameKind::Pose,
            GigCategory::FilmTv => MiniGameKind::Mark,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            MiniGameKind::Rhythm => "打歌",
            MiniGameKind::Buzzer => "搶答",
            MiniGameKind::Pose => "擺姿勢",
            MiniGameKind::Mark => "走位",
        }
    }

    /// The one-line order shown before the game starts.
    pub fn instruction(self) -> &'static str {
        match self {
            MiniGameKind::Rhythm => "音符落到線上時按方向鍵！",
            MiniGameKind::Buzzer => "燈一亮就按空白鍵！",
            MiniGameKind::Pose => "記住攝影師的指示，照順序按方向鍵！",
            MiniGameKind::Mark => "在記號上按空白鍵停住！",
        }
    }
}

/// How easy the game plays for the gig's main skill (the heaviest of its
/// `skill_weights`): 0 = novice, 1 = star.
pub fn ease(skill_weights: &[(SkillTarget, f64)], skills: &ProfessionalSkills) -> f64 {
    let main = skill_weights
        .iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0, |(target, _)| skills.get(*target));
    (main as f64 / 6000.0).clamp(0.0, 1.0)
}

/// Multiplier on the gig's success ratio: 0.7 for a flop, 1.3 for a perfect
/// run, 1.0 when the gig was left to auto-resolve.
pub fn performance_factor(score: Option<f64>) -> f64 {
    score.map_or(1.0, |s| 0.7 + 0.6 * s.clamp(0.0, 1.0))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrow {
    Left,
    Down,
    Up,
    Right,
}

impl Arrow {
    pub const ALL: [Arrow; 4] = [Arrow::Left, Arrow::Down, Arrow::Up, Arrow::Right];

    pub fn lane(self) -> usize {
        self as usize
    }

    fn random(rng: &mut StdRng) -> Self {
        Self::ALL[rng.random_range(0..4)]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Arrow(Arrow),
    /// Space / Enter.
    Action,
}

/// Seconds between rounds, while the last result is shown.
pub const PAUSE: f64 = 0.7;

// ── 打歌 ──

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judge {
    Perfect,
    Good,
    Miss,
}

#[derive(Debug, Clone)]
pub struct Note {
    /// When the note reaches the hit line.
    pub time: f64,
    pub arrow: Arrow,
    pub judge: Option<Judge>,
}

#[derive(Debug, Clone)]
pub struct Rhythm {
    pub notes: Vec<Note>,
    pub time: f64,
    /// The latest judgement and when it happened (for the pop-up text).
    pub last: Option<(Judge, f64)>,
    perfect: f64,
    good: f64,
}

impl Rhythm {
    /// Seconds a note takes to fall from the top to the hit line.
    pub const FALL: f64 = 1.6;
    pub const NOTES: usize = 16;

    pub fn new(seed: u64, ease: f64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut notes = Vec::with_capacity(Self::NOTES);
        let mut t = Self::FALL + 0.4;
        let mut half = false;
        for _ in 0..Self::NOTES {
            notes.push(Note {
                time: t,
                arrow: Arrow::random(&mut rng),
                judge: None,
            });
            // mostly quarter notes (0.5 s), sometimes an eighth, never two in a row
            half = !half && rng.random_bool(0.3);
            t += if half { 0.25 } else { 0.5 };
        }
        Self {
            notes,
            time: 0.0,
            last: None,
            perfect: 0.05 * (1.0 + ease),
            good: 0.11 * (1.0 + ease),
        }
    }

    pub fn update(&mut self, dt: f64) {
        self.time += dt;
        for n in &mut self.notes {
            if n.judge.is_none() && self.time > n.time + self.good {
                n.judge = Some(Judge::Miss);
                self.last = Some((Judge::Miss, self.time));
            }
        }
    }

    pub fn press(&mut self, arrow: Arrow) {
        let now = self.time;
        let near = self
            .notes
            .iter_mut()
            .filter(|n| n.judge.is_none() && n.arrow == arrow)
            .min_by(|a, b| (a.time - now).abs().total_cmp(&(b.time - now).abs()));
        if let Some(n) = near {
            let off = (n.time - now).abs();
            let judge = if off <= self.perfect {
                Judge::Perfect
            } else if off <= self.good {
                Judge::Good
            } else {
                return; // too early for any note: ignore the press
            };
            n.judge = Some(judge);
            self.last = Some((judge, now));
        }
    }

    pub fn done(&self) -> bool {
        self.notes.iter().all(|n| n.judge.is_some()) && self.time > self.end() + 0.5
    }

    fn end(&self) -> f64 {
        self.notes.last().map_or(0.0, |n| n.time)
    }

    pub fn score(&self) -> f64 {
        let points: f64 = self
            .notes
            .iter()
            .map(|n| match n.judge {
                Some(Judge::Perfect) => 1.0,
                Some(Judge::Good) => 0.6,
                _ => 0.0,
            })
            .sum();
        points / self.notes.len().max(1) as f64
    }
}

// ── 搶答 ──

#[derive(Debug, Clone)]
pub struct Buzzer {
    /// Reaction time of each finished round; `None` = false start or too slow.
    pub results: Vec<Option<f64>>,
    /// Time in the current round; negative while pausing after the last one.
    pub time: f64,
    /// When the lamp lights in this round.
    pub lit_at: f64,
    slow: f64,
    rng: StdRng,
}

impl Buzzer {
    pub const ROUNDS: usize = 3;
    /// Fastest human reaction we count as a full point.
    const FAST: f64 = 0.25;
    /// After this long with the lamp lit the round is lost.
    pub const TIMEOUT: f64 = 1.0;

    pub fn new(seed: u64, ease: f64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let lit_at = rng.random_range(1.0..2.5);
        Self {
            results: vec![],
            time: 0.0,
            lit_at,
            slow: 0.55 + 0.25 * ease,
            rng,
        }
    }

    pub fn lit(&self) -> bool {
        self.time >= self.lit_at && !self.done()
    }

    fn finish_round(&mut self, result: Option<f64>) {
        self.results.push(result);
        self.time = -PAUSE;
        self.lit_at = self.rng.random_range(0.8..2.5);
    }

    pub fn update(&mut self, dt: f64) {
        if self.done() {
            return;
        }
        self.time += dt;
        if self.time > self.lit_at + Self::TIMEOUT {
            self.finish_round(None);
        }
    }

    pub fn press(&mut self) {
        if self.done() || self.time < 0.0 {
            return;
        }
        if self.time < self.lit_at {
            self.finish_round(None); // false start
        } else {
            self.finish_round(Some(self.time - self.lit_at));
        }
    }

    pub fn done(&self) -> bool {
        self.results.len() >= Self::ROUNDS
    }

    /// One round's points: full under 0.25 s, nothing at `slow` or later.
    pub fn round_score(&self, reaction: Option<f64>) -> f64 {
        reaction.map_or(0.0, |t| {
            (1.0 - (t - Self::FAST) / (self.slow - Self::FAST)).clamp(0.0, 1.0)
        })
    }

    pub fn score(&self) -> f64 {
        self.results
            .iter()
            .map(|r| self.round_score(*r))
            .sum::<f64>()
            / Self::ROUNDS as f64
    }
}

// ── 擺姿勢 ──

#[derive(Debug, Clone)]
pub struct Pose {
    pub sequences: Vec<Vec<Arrow>>,
    /// Points of each finished round (correct prefix / length).
    pub results: Vec<f64>,
    /// Arrows entered in the current round.
    pub entered: usize,
    /// Time in the current round; negative while pausing.
    pub time: f64,
    step: f64,
}

impl Pose {
    pub const LENGTHS: [usize; 3] = [3, 4, 5];
    /// Seconds to enter the sequence once it has been shown.
    pub const INPUT_TIME: f64 = 5.0;

    pub fn new(seed: u64, ease: f64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let sequences = Self::LENGTHS
            .iter()
            .map(|&n| (0..n).map(|_| Arrow::random(&mut rng)).collect())
            .collect();
        Self {
            sequences,
            results: vec![],
            entered: 0,
            time: 0.0,
            step: 0.45 + 0.3 * ease,
        }
    }

    fn sequence(&self) -> Option<&Vec<Arrow>> {
        self.sequences.get(self.results.len())
    }

    fn show_time(&self) -> f64 {
        self.sequence().map_or(0.0, |s| s.len() as f64 * self.step)
    }

    /// The pose the photographer is showing now, with its position.
    pub fn showing(&self) -> Option<(usize, Arrow)> {
        if self.time < 0.0 {
            return None;
        }
        let i = (self.time / self.step) as usize;
        // a short gap at the end of each step so repeats read as two poses
        if self.time - i as f64 * self.step > self.step * 0.8 {
            return None;
        }
        self.sequence()?.get(i).map(|a| (i, *a))
    }

    /// The player's turn to repeat the sequence.
    pub fn inputting(&self) -> bool {
        !self.done() && self.time >= self.show_time()
    }

    fn finish_round(&mut self, points: f64) {
        self.results.push(points);
        self.entered = 0;
        self.time = -PAUSE;
    }

    pub fn update(&mut self, dt: f64) {
        if self.done() {
            return;
        }
        self.time += dt;
        if self.time > self.show_time() + Self::INPUT_TIME {
            let len = self.sequence().map_or(1, Vec::len);
            self.finish_round(self.entered as f64 / len as f64);
        }
    }

    pub fn press(&mut self, arrow: Arrow) {
        if !self.inputting() {
            return;
        }
        let Some(seq) = self.sequence() else { return };
        let len = seq.len();
        if seq[self.entered] == arrow {
            self.entered += 1;
            if self.entered == len {
                self.finish_round(1.0);
            }
        } else {
            self.finish_round(self.entered as f64 / len as f64);
        }
    }

    pub fn done(&self) -> bool {
        self.results.len() >= self.sequences.len()
    }

    pub fn score(&self) -> f64 {
        self.results.iter().sum::<f64>() / self.sequences.len().max(1) as f64
    }
}

// ── 走位 ──

#[derive(Debug, Clone)]
pub struct Mark {
    /// Marker position on the floor, 0..=1.
    pub pos: f64,
    /// The tape mark of the current take.
    pub mark: f64,
    /// Where each finished take stopped and its points.
    pub results: Vec<(f64, f64)>,
    /// Negative while pausing after a take.
    pub pause: f64,
    /// Seconds into the current take.
    pub elapsed: f64,
    dir: f64,
    speed: f64,
    tolerance: f64,
    rng: StdRng,
}

impl Mark {
    pub const TAKES: usize = 3;
    /// A take not stopped within this many seconds scores nothing.
    pub const TAKE_TIME: f64 = 4.0;

    pub fn new(seed: u64, ease: f64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let mark = rng.random_range(0.25..0.75);
        Self {
            pos: 0.0,
            mark,
            results: vec![],
            pause: 0.0,
            elapsed: 0.0,
            dir: 1.0,
            speed: 1.5 - 0.5 * ease,
            tolerance: 0.12 + 0.08 * ease,
            rng,
        }
    }

    pub fn update(&mut self, dt: f64) {
        if self.done() {
            return;
        }
        if self.pause < 0.0 {
            self.pause += dt;
            if self.pause >= 0.0 {
                self.pos = 0.0;
                self.elapsed = 0.0;
                self.dir = 1.0;
                self.mark = self.rng.random_range(0.25..0.75);
            }
            return;
        }
        self.elapsed += dt;
        if self.elapsed > Self::TAKE_TIME {
            self.results.push((self.pos, 0.0));
            self.pause = -PAUSE;
            return;
        }
        self.pos += self.dir * self.speed * dt;
        if self.pos >= 1.0 {
            self.pos = 2.0 - self.pos;
            self.dir = -1.0;
        } else if self.pos <= 0.0 {
            self.pos = -self.pos;
            self.dir = 1.0;
        }
    }

    pub fn take_score(&self, stop: f64) -> f64 {
        (1.0 - (stop - self.mark).abs() / self.tolerance).clamp(0.0, 1.0)
    }

    pub fn press(&mut self) {
        if self.done() || self.pause < 0.0 {
            return;
        }
        self.results.push((self.pos, self.take_score(self.pos)));
        self.pause = -PAUSE;
    }

    pub fn done(&self) -> bool {
        self.results.len() >= Self::TAKES
    }

    pub fn score(&self) -> f64 {
        self.results.iter().map(|(_, s)| s).sum::<f64>() / Self::TAKES as f64
    }
}

// ── Any game ──

#[derive(Debug, Clone)]
pub enum MiniGame {
    Rhythm(Rhythm),
    Buzzer(Buzzer),
    Pose(Pose),
    Mark(Mark),
}

impl MiniGame {
    pub fn new(kind: MiniGameKind, seed: u64, ease: f64) -> Self {
        let ease = ease.clamp(0.0, 1.0);
        match kind {
            MiniGameKind::Rhythm => MiniGame::Rhythm(Rhythm::new(seed, ease)),
            MiniGameKind::Buzzer => MiniGame::Buzzer(Buzzer::new(seed, ease)),
            MiniGameKind::Pose => MiniGame::Pose(Pose::new(seed, ease)),
            MiniGameKind::Mark => MiniGame::Mark(Mark::new(seed, ease)),
        }
    }

    pub fn kind(&self) -> MiniGameKind {
        match self {
            MiniGame::Rhythm(_) => MiniGameKind::Rhythm,
            MiniGame::Buzzer(_) => MiniGameKind::Buzzer,
            MiniGame::Pose(_) => MiniGameKind::Pose,
            MiniGame::Mark(_) => MiniGameKind::Mark,
        }
    }

    pub fn update(&mut self, dt: f64) {
        match self {
            MiniGame::Rhythm(g) => g.update(dt),
            MiniGame::Buzzer(g) => g.update(dt),
            MiniGame::Pose(g) => g.update(dt),
            MiniGame::Mark(g) => g.update(dt),
        }
    }

    pub fn press(&mut self, key: Key) {
        match (self, key) {
            (MiniGame::Rhythm(g), Key::Arrow(a)) => g.press(a),
            (MiniGame::Pose(g), Key::Arrow(a)) => g.press(a),
            (MiniGame::Buzzer(g), Key::Action) => g.press(),
            (MiniGame::Mark(g), Key::Action) => g.press(),
            _ => {}
        }
    }

    pub fn done(&self) -> bool {
        match self {
            MiniGame::Rhythm(g) => g.done(),
            MiniGame::Buzzer(g) => g.done(),
            MiniGame::Pose(g) => g.done(),
            MiniGame::Mark(g) => g.done(),
        }
    }

    pub fn score(&self) -> f64 {
        match self {
            MiniGame::Rhythm(g) => g.score(),
            MiniGame::Buzzer(g) => g.score(),
            MiniGame::Pose(g) => g.score(),
            MiniGame::Mark(g) => g.score(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 60.0;

    fn run_until(game: &mut MiniGame, mut each_frame: impl FnMut(&mut MiniGame)) {
        for _ in 0..60 * 60 {
            if game.done() {
                return;
            }
            each_frame(game);
            game.update(DT);
        }
        panic!("game never finished");
    }

    #[test]
    fn every_category_has_a_game() {
        for c in GigCategory::ALL {
            let kind = MiniGameKind::for_category(c);
            assert!(MiniGameKind::ALL.contains(&kind));
        }
    }

    #[test]
    fn performance_factor_spans_flop_to_perfect() {
        assert_eq!(performance_factor(None), 1.0);
        assert!((performance_factor(Some(0.0)) - 0.7).abs() < 1e-9);
        assert!((performance_factor(Some(1.0)) - 1.3).abs() < 1e-9);
        assert!((performance_factor(Some(0.5)) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn idle_player_scores_zero_in_every_game() {
        for kind in MiniGameKind::ALL {
            let mut g = MiniGame::new(kind, 1, 0.5);
            run_until(&mut g, |_| {});
            assert_eq!(g.score(), 0.0, "{kind:?}");
        }
    }

    #[test]
    fn rhythm_on_beat_is_perfect_and_off_beat_is_ignored() {
        let mut r = Rhythm::new(3, 0.0);
        let first = r.notes[0].clone();
        // far too early: nothing judged
        r.press(first.arrow);
        assert!(r.notes[0].judge.is_none());
        // hit every note on time
        let mut g = MiniGame::Rhythm(r);
        run_until(&mut g, |g| {
            if let MiniGame::Rhythm(r) = g {
                let due: Vec<Arrow> = r
                    .notes
                    .iter()
                    .filter(|n| n.judge.is_none() && (n.time - r.time).abs() < DT / 2.0 + 1e-9)
                    .map(|n| n.arrow)
                    .collect();
                for a in due {
                    r.press(a);
                }
            }
        });
        assert!((g.score() - 1.0).abs() < 1e-9, "score {}", g.score());
    }

    #[test]
    fn rhythm_good_hits_count_partly() {
        let mut r = Rhythm::new(5, 0.0);
        let n = r.notes[0].clone();
        r.time = n.time - 0.09; // inside good (0.11), outside perfect (0.05)
        r.press(n.arrow);
        assert_eq!(r.notes[0].judge, Some(Judge::Good));
    }

    #[test]
    fn skill_widens_the_rhythm_window() {
        let mut novice = Rhythm::new(5, 0.0);
        let mut star = Rhythm::new(5, 1.0);
        for r in [&mut novice, &mut star] {
            let n = r.notes[0].clone();
            r.time = n.time - 0.08;
            r.press(n.arrow);
        }
        assert_eq!(novice.notes[0].judge, Some(Judge::Good));
        assert_eq!(star.notes[0].judge, Some(Judge::Perfect));
    }

    #[test]
    fn buzzer_rewards_fast_presses_and_punishes_false_starts() {
        let mut b = Buzzer::new(9, 0.0);
        // false start
        b.update(0.1);
        b.press();
        assert_eq!(b.results, vec![None]);
        // pressing during the pause does nothing
        b.press();
        assert_eq!(b.results.len(), 1);
        // a fast reaction
        b.update(PAUSE);
        b.update(b.lit_at + 0.2);
        assert!(b.lit());
        b.press();
        assert!(b.round_score(b.results[1]) == 1.0);
        // a slow one gets fewer points
        b.update(PAUSE);
        b.update(b.lit_at + 0.45);
        b.press();
        let slow = b.round_score(b.results[2]);
        assert!(slow > 0.0 && slow < 1.0, "{slow}");
        assert!(b.done());
    }

    #[test]
    fn pose_scores_the_correct_prefix() {
        let mut p = Pose::new(4, 0.0);
        // the sequence is shown first: input is ignored
        p.press(p.sequences[0][0]);
        assert_eq!(p.entered, 0);
        // round 1: all correct
        p.update(p.show_time());
        assert!(p.inputting());
        for a in p.sequences[0].clone() {
            p.press(a);
        }
        assert_eq!(p.results, vec![1.0]);
        // round 2 (4 poses): two right, then a wrong one
        p.update(PAUSE + p.show_time());
        let seq = p.sequences[1].clone();
        p.press(seq[0]);
        p.press(seq[1]);
        let wrong = Arrow::ALL.into_iter().find(|a| *a != seq[2]).unwrap();
        p.press(wrong);
        assert_eq!(p.results, vec![1.0, 0.5]);
    }

    #[test]
    fn pose_shows_each_step_in_order() {
        let p = Pose::new(4, 0.0);
        let mut seen = vec![];
        let mut q = p.clone();
        while !q.inputting() {
            if let Some((i, a)) = q.showing()
                && seen.last().map(|(j, _)| *j) != Some(i)
            {
                seen.push((i, a));
            }
            q.update(DT);
        }
        let shown: Vec<Arrow> = seen.into_iter().map(|(_, a)| a).collect();
        assert_eq!(shown, p.sequences[0]);
    }

    #[test]
    fn mark_scores_by_distance_and_bounces() {
        let mut m = Mark::new(2, 0.0);
        assert_eq!(m.take_score(m.mark), 1.0);
        assert_eq!(m.take_score(m.mark + 0.5), 0.0);
        // the marker bounces back at the far end
        m.update(0.9);
        assert!(m.pos <= 1.0 && m.pos >= 0.0);
        m.press();
        assert_eq!(m.results.len(), 1);
        // no second stop during the pause
        m.press();
        assert_eq!(m.results.len(), 1);
    }

    #[test]
    fn ease_follows_the_gigs_main_skill() {
        let weights = [(SkillTarget::Dance, 0.3), (SkillTarget::Vocal, 0.7)];
        let mut skills = ProfessionalSkills {
            vocal: 3000,
            dance: 9000,
            ..Default::default()
        };
        assert!((ease(&weights, &skills) - 0.5).abs() < 1e-9);
        skills.vocal = 9000;
        assert_eq!(ease(&weights, &skills), 1.0);
    }
}
