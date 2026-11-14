//! Gig mini-games: short WarioWare-style rounds the player can play when a
//! gig wraps up. Each game is a pure state machine driven by `update(dt)` and
//! `press(key)`, so the presentation only draws it and feeds keys in.
//!
//! A finished game gives a score in 0..=1; [`Aftermath`] turns it into what
//! the gig and the artist get out of it (no score = auto-resolve, no change).
//! The artist's skill (`ease`, 0..=1) widens timing windows and slows things
//! down, so a strong artist is easier to play well.

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use serde::{Deserialize, Serialize};

use crate::attribute::ProfessionalSkills;
use crate::gig::GigCategory;
use crate::training::SkillTarget;
use crate::types::ArtistId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MiniGameKind {
    /// 打歌: arrow notes fall to a hit line.
    Rhythm,
    /// 搶答: hit the buzzer as soon as the lamp lights.
    Buzzer,
    /// 擺姿勢: repeat the photographer's pose sequence.
    Pose,
    /// 走位: stop the sliding marker on the tape mark.
    Mark,
    /// 簽名會: mash to sign for as many fans as possible.
    Autograph,
    /// 記者會: pick the right answer to each reporter's question.
    Press,
    /// 閃避狗仔: step out of the lane before the camera flashes.
    Dodge,
    /// 趕場: tell the taxi driver which way to go at each crossroads.
    Dash,
}

impl MiniGameKind {
    pub const ALL: [MiniGameKind; 8] = [
        MiniGameKind::Rhythm,
        MiniGameKind::Buzzer,
        MiniGameKind::Pose,
        MiniGameKind::Mark,
        MiniGameKind::Autograph,
        MiniGameKind::Press,
        MiniGameKind::Dodge,
        MiniGameKind::Dash,
    ];

    /// The game with this [`slug`](Self::slug).
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.slug() == slug)
    }

    /// Short English name for file names (screenshots, music).
    pub fn slug(self) -> &'static str {
        match self {
            MiniGameKind::Rhythm => "rhythm",
            MiniGameKind::Buzzer => "buzzer",
            MiniGameKind::Pose => "pose",
            MiniGameKind::Mark => "mark",
            MiniGameKind::Autograph => "autograph",
            MiniGameKind::Press => "press",
            MiniGameKind::Dodge => "dodge",
            MiniGameKind::Dash => "dash",
        }
    }

    /// The games a gig category can be played as.
    pub fn choices(category: GigCategory) -> &'static [MiniGameKind] {
        use MiniGameKind::*;
        match category {
            GigCategory::Music => &[Rhythm, Dash],
            GigCategory::Creative => &[Rhythm, Press],
            GigCategory::Variety => &[Buzzer, Press],
            GigCategory::Modeling => &[Pose, Dodge],
            GigCategory::Endorsement => &[Autograph, Pose],
            GigCategory::FilmTv => &[Mark, Dodge],
        }
    }

    /// One of the category's games, picked by `roll`.
    pub fn for_category(category: GigCategory, roll: u64) -> Self {
        let choices = Self::choices(category);
        choices[(roll % choices.len() as u64) as usize]
    }

    pub fn title(self) -> &'static str {
        match self {
            MiniGameKind::Rhythm => "打歌",
            MiniGameKind::Buzzer => "搶答",
            MiniGameKind::Pose => "擺姿勢",
            MiniGameKind::Mark => "走位",
            MiniGameKind::Autograph => "簽名會",
            MiniGameKind::Press => "記者會",
            MiniGameKind::Dodge => "閃避狗仔",
            MiniGameKind::Dash => "趕場",
        }
    }

    /// The one-line order shown before the game starts.
    pub fn instruction(self) -> &'static str {
        match self {
            MiniGameKind::Rhythm => "音符落到線上時按方向鍵！",
            MiniGameKind::Buzzer => "燈一亮就按空白鍵！",
            MiniGameKind::Pose => "記住攝影師的指示，照順序按方向鍵！",
            MiniGameKind::Mark => "在記號上按空白鍵停住！",
            MiniGameKind::Autograph => "狂按空白鍵，幫排隊的歌迷簽名！",
            MiniGameKind::Press => "用方向鍵挑最得體的回答！",
            MiniGameKind::Dodge => "用左右鍵閃開閃光燈！",
            MiniGameKind::Dash => "照路牌按方向鍵，紅燈按下！",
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

/// A played mini-game, waiting for its gig to finish.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Performance {
    pub artist: ArtistId,
    pub kind: MiniGameKind,
    /// 0..=1
    pub score: f64,
}

/// What a mini-game's score does to its gig and the artist (design in
/// `docs/backlog/minigame-polish.md`). A score of 0.5 is the same as leaving
/// the gig to the artist: no change at all.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aftermath {
    /// × the gig's success ratio.
    pub ratio: f64,
    /// × the gig's skill gains.
    pub skill: f64,
    pub confidence: i32,
    pub stress: i32,
    pub popularity: i32,
    pub reputation: i32,
}

impl Aftermath {
    /// The gig was not played.
    pub const NONE: Self = Self {
        ratio: 1.0,
        skill: 1.0,
        confidence: 0,
        stress: 0,
        popularity: 0,
        reputation: 0,
    };

    pub fn of(kind: MiniGameKind, score: f64) -> Self {
        let s = score.clamp(0.0, 1.0);
        let r = |x: f64| x.round() as i32;
        let stress = if s >= 0.8 {
            -3
        } else if s < 0.3 {
            3
        } else {
            0
        };
        let (popularity, reputation) = match kind {
            MiniGameKind::Rhythm => (r(4.0 * (s - 0.5)), 0),
            MiniGameKind::Autograph => (r(3.0 * s), 0),
            MiniGameKind::Press => (0, r(10.0 * (s - 0.5))),
            MiniGameKind::Dodge => (0, r(8.0 * (s - 0.5)).min(0)),
            _ => (0, 0),
        };
        Self {
            ratio: 0.7 + 0.6 * s,
            skill: 0.6 + 0.8 * s,
            confidence: r(10.0 * (s - 0.5)),
            stress,
            popularity,
            reputation,
        }
    }

    /// The effects as short labels, for the result card ("自信 +3").
    pub fn labels(&self) -> Vec<String> {
        let mut out = vec![format!("成功率 ×{:.2}", self.ratio)];
        if (self.skill - 1.0).abs() >= 0.005 {
            out.push(format!("技能成長 ×{:.2}", self.skill));
        }
        for (name, v) in [
            ("自信", self.confidence),
            ("壓力", self.stress),
            ("人氣", self.popularity),
            ("風評", self.reputation),
        ] {
            if v != 0 {
                out.push(format!("{name} {v:+}"));
            }
        }
        out
    }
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
    /// The last round was lost by pressing before the lamp lit.
    pub false_start: bool,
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
            false_start: false,
            slow: 0.55 + 0.25 * ease,
            rng,
        }
    }

    pub fn lit(&self) -> bool {
        self.time >= self.lit_at && !self.done()
    }

    fn finish_round(&mut self, result: Option<f64>) {
        self.false_start = false;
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
            self.finish_round(None);
            self.false_start = true;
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
    /// Walking direction: 1 toward the right, -1 back.
    pub dir: f64,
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

// ── 簽名會 ──

#[derive(Debug, Clone)]
pub struct Autograph {
    pub time: f64,
    /// Presses on the autograph being signed now.
    pub strokes: u32,
    pub signed: u32,
    /// Presses per autograph.
    pub per_sign: u32,
}

impl Autograph {
    pub const DURATION: f64 = 8.0;
    /// Autographs for full marks.
    pub const TARGET: u32 = 10;

    pub fn new(ease: f64) -> Self {
        Self {
            time: 0.0,
            strokes: 0,
            signed: 0,
            per_sign: 5 - (2.0 * ease).round() as u32,
        }
    }

    pub fn update(&mut self, dt: f64) {
        self.time += dt;
    }

    pub fn press(&mut self) {
        if self.done() {
            return;
        }
        self.strokes += 1;
        if self.strokes >= self.per_sign {
            self.strokes = 0;
            self.signed += 1;
        }
    }

    pub fn done(&self) -> bool {
        self.time >= Self::DURATION
    }

    pub fn score(&self) -> f64 {
        (self.signed as f64 / Self::TARGET as f64).min(1.0)
    }
}

// ── 記者會 ──

/// A reporter's question and three answers with their points.
pub struct Question {
    pub ask: &'static str,
    pub answers: [(&'static str, f64); 3],
}

pub const QUESTIONS: [Question; 8] = [
    Question {
        ask: "聽說你最近和某位歌手走得很近？",
        answers: [
            ("我們只是好朋友，一起為工作努力。", 1.0),
            ("這是私事，不方便回答。", 0.5),
            ("關你什麼事！", 0.0),
        ],
    },
    Question {
        ask: "這次的新作品有什麼賣點？",
        answers: [
            ("每個細節都是用心準備的，請大家多多支持！", 1.0),
            ("看了就知道。", 0.5),
            ("我也不太清楚，去問公司吧。", 0.0),
        ],
    },
    Question {
        ask: "有人說你只是靠外表走紅？",
        answers: [
            ("我會用作品證明自己。", 1.0),
            ("謝謝誇獎我好看。", 0.5),
            ("說這種話的人是在嫉妒吧。", 0.0),
        ],
    },
    Question {
        ask: "出道到現在，最辛苦的是什麼？",
        answers: [
            ("每天練到很晚，但看到大家的支持就值得了。", 1.0),
            ("都還好啦。", 0.5),
            ("最辛苦的是應付你們記者。", 0.0),
        ],
    },
    Question {
        ask: "對其他新人有什麼看法？",
        answers: [
            ("大家都很優秀，我要向他們學習。", 1.0),
            ("沒什麼特別的看法。", 0.5),
            ("他們根本不是我的對手。", 0.0),
        ],
    },
    Question {
        ask: "今年有什麼目標？",
        answers: [
            ("希望能站上年底的頒獎典禮！", 1.0),
            ("走一步算一步吧。", 0.5),
            ("目標？我從來沒想過。", 0.0),
        ],
    },
    Question {
        ask: "傳聞你要跳槽到別家公司？",
        answers: [
            ("我很感謝公司的照顧，沒有這個打算。", 1.0),
            ("合約的事我不清楚。", 0.5),
            ("條件好的話也不是不行。", 0.0),
        ],
    },
    Question {
        ask: "可以說說你的理想對象嗎？",
        answers: [
            ("現在只想專心工作。", 1.0),
            ("個性好的人吧。", 0.5),
            ("不會問這種問題的人。", 0.0),
        ],
    },
];

/// Answer slots, left to right, and the keys that pick them.
pub const PRESS_KEYS: [Arrow; 3] = [Arrow::Left, Arrow::Up, Arrow::Right];

#[derive(Debug, Clone)]
pub struct Press {
    /// Indices into [`QUESTIONS`].
    pub questions: Vec<usize>,
    /// For each question, which answer sits in each slot.
    pub orders: Vec<[usize; 3]>,
    /// Points per answered question, and the slot picked (None = ran out of time).
    pub results: Vec<(f64, Option<usize>)>,
    /// Time on the current question; negative while pausing.
    pub time: f64,
    pub limit: f64,
}

impl Press {
    pub const ROUNDS: usize = 3;

    pub fn new(seed: u64, ease: f64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut questions: Vec<usize> = (0..QUESTIONS.len()).collect();
        for i in (1..questions.len()).rev() {
            questions.swap(i, rng.random_range(0..=i));
        }
        questions.truncate(Self::ROUNDS);
        let orders = (0..Self::ROUNDS)
            .map(|_| {
                let mut o = [0, 1, 2];
                for i in (1..3).rev() {
                    o.swap(i, rng.random_range(0..=i));
                }
                o
            })
            .collect();
        Self {
            questions,
            orders,
            results: vec![],
            time: 0.0,
            limit: 6.0 + 3.0 * ease,
        }
    }

    /// The question being asked and its answers in slot order.
    pub fn current(&self) -> Option<(&'static Question, [usize; 3])> {
        let i = self.results.len();
        Some((&QUESTIONS[*self.questions.get(i)?], self.orders[i]))
    }

    fn answer(&mut self, slot: Option<usize>) {
        let Some((q, order)) = self.current() else {
            return;
        };
        let points = slot.map_or(0.0, |s| q.answers[order[s]].1);
        self.results.push((points, slot));
        self.time = -PAUSE * 1.5;
    }

    pub fn update(&mut self, dt: f64) {
        if self.done() {
            return;
        }
        self.time += dt;
        if self.time > self.limit {
            self.answer(None);
        }
    }

    pub fn press(&mut self, arrow: Arrow) {
        if self.done() || self.time < 0.0 {
            return;
        }
        if let Some(slot) = PRESS_KEYS.iter().position(|k| *k == arrow) {
            self.answer(Some(slot));
        }
    }

    pub fn done(&self) -> bool {
        self.results.len() >= Self::ROUNDS
    }

    pub fn score(&self) -> f64 {
        self.results.iter().map(|(p, _)| p).sum::<f64>() / Self::ROUNDS as f64
    }
}

// ── 閃避狗仔 ──

#[derive(Debug, Clone)]
pub struct Flash {
    /// When the camera fires.
    pub time: f64,
    /// Lanes aimed at; chosen when the warning starts (the artist's lane,
    /// and with `second` another one too).
    pub lanes: Vec<usize>,
    second: Option<usize>,
    /// Whether the artist got caught (once fired).
    pub caught: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct Dodge {
    pub time: f64,
    /// The artist's lane, 0..LANES.
    pub lane: usize,
    pub flashes: Vec<Flash>,
    /// Seconds of warning before a flash.
    pub warning: f64,
}

impl Dodge {
    pub const LANES: usize = 3;
    pub const FLASHES: usize = 10;

    pub fn new(seed: u64, ease: f64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut t = 1.5;
        let flashes = (0..Self::FLASHES)
            .map(|i| {
                // later on, two photographers fire at once
                let second = (i >= 5).then(|| rng.random_range(1..Self::LANES));
                let f = Flash {
                    time: t,
                    lanes: vec![],
                    second,
                    caught: None,
                };
                t += rng.random_range(0.8..1.1);
                f
            })
            .collect();
        Self {
            time: 0.0,
            lane: 1,
            flashes,
            warning: 0.55 + 0.35 * ease,
        }
    }

    /// Lanes being aimed at right now (warning shown).
    pub fn aimed(&self) -> Vec<usize> {
        self.flashes
            .iter()
            .filter(|f| f.caught.is_none() && self.time >= f.time - self.warning)
            .flat_map(|f| f.lanes.iter().copied())
            .collect()
    }

    pub fn update(&mut self, dt: f64) {
        self.time += dt;
        for f in &mut self.flashes {
            // the photographers aim where the artist is when they spot them
            if f.lanes.is_empty() && self.time >= f.time - self.warning {
                f.lanes.push(self.lane);
                if let Some(off) = f.second {
                    f.lanes.push((self.lane + off) % Self::LANES);
                }
            }
            if f.caught.is_none() && self.time >= f.time {
                f.caught = Some(f.lanes.contains(&self.lane));
            }
        }
    }

    pub fn press(&mut self, arrow: Arrow) {
        match arrow {
            Arrow::Left => self.lane = self.lane.saturating_sub(1),
            Arrow::Right => self.lane = (self.lane + 1).min(Self::LANES - 1),
            _ => {}
        }
    }

    pub fn done(&self) -> bool {
        self.flashes
            .last()
            .is_some_and(|f| self.time > f.time + 0.6)
    }

    pub fn score(&self) -> f64 {
        let dodged = self
            .flashes
            .iter()
            .filter(|f| f.caught == Some(false))
            .count();
        dodged as f64 / Self::FLASHES as f64
    }
}

// ── 趕場 ──

#[derive(Debug, Clone)]
pub struct Dash {
    /// The sign at each crossroads: a turn, straight on, or Down for a red light.
    pub signs: Vec<Arrow>,
    /// Points per crossroads passed and the key given (None = said nothing).
    pub results: Vec<(f64, Option<Arrow>)>,
    /// Time approaching the current crossroads; negative while pausing.
    pub time: f64,
    /// Seconds from seeing the sign to reaching the crossroads.
    pub approach: f64,
}

impl Dash {
    pub const CROSSROADS: usize = 6;

    pub fn new(seed: u64, ease: f64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let signs = (0..Self::CROSSROADS)
            .map(|_| Arrow::random(&mut rng))
            .collect();
        Self {
            signs,
            results: vec![],
            time: 0.0,
            approach: 1.3 + 0.7 * ease,
        }
    }

    pub fn sign(&self) -> Option<Arrow> {
        self.signs.get(self.results.len()).copied()
    }

    /// How close the taxi is to the crossroads, 0..=1.
    pub fn progress(&self) -> f64 {
        (self.time / self.approach).clamp(0.0, 1.0)
    }

    fn pass(&mut self, key: Option<Arrow>) {
        let points = if key.is_some() && key == self.sign() {
            1.0
        } else {
            0.0
        };
        self.results.push((points, key));
        self.time = -PAUSE;
    }

    pub fn update(&mut self, dt: f64) {
        if self.done() {
            return;
        }
        self.time += dt;
        if self.time >= self.approach {
            self.pass(None);
        }
    }

    pub fn press(&mut self, arrow: Arrow) {
        if self.done() || self.time < 0.0 {
            return;
        }
        self.pass(Some(arrow));
    }

    pub fn done(&self) -> bool {
        self.results.len() >= Self::CROSSROADS
    }

    pub fn score(&self) -> f64 {
        self.results.iter().map(|(p, _)| p).sum::<f64>() / Self::CROSSROADS as f64
    }
}

// ── Any game ──

#[derive(Debug, Clone)]
pub enum MiniGame {
    Rhythm(Rhythm),
    Buzzer(Buzzer),
    Pose(Pose),
    Mark(Mark),
    Autograph(Autograph),
    Press(Press),
    Dodge(Dodge),
    Dash(Dash),
}

impl MiniGame {
    pub fn new(kind: MiniGameKind, seed: u64, ease: f64) -> Self {
        let ease = ease.clamp(0.0, 1.0);
        match kind {
            MiniGameKind::Rhythm => MiniGame::Rhythm(Rhythm::new(seed, ease)),
            MiniGameKind::Buzzer => MiniGame::Buzzer(Buzzer::new(seed, ease)),
            MiniGameKind::Pose => MiniGame::Pose(Pose::new(seed, ease)),
            MiniGameKind::Mark => MiniGame::Mark(Mark::new(seed, ease)),
            MiniGameKind::Autograph => MiniGame::Autograph(Autograph::new(ease)),
            MiniGameKind::Press => MiniGame::Press(Press::new(seed, ease)),
            MiniGameKind::Dodge => MiniGame::Dodge(Dodge::new(seed, ease)),
            MiniGameKind::Dash => MiniGame::Dash(Dash::new(seed, ease)),
        }
    }

    pub fn kind(&self) -> MiniGameKind {
        match self {
            MiniGame::Rhythm(_) => MiniGameKind::Rhythm,
            MiniGame::Buzzer(_) => MiniGameKind::Buzzer,
            MiniGame::Pose(_) => MiniGameKind::Pose,
            MiniGame::Mark(_) => MiniGameKind::Mark,
            MiniGame::Autograph(_) => MiniGameKind::Autograph,
            MiniGame::Press(_) => MiniGameKind::Press,
            MiniGame::Dodge(_) => MiniGameKind::Dodge,
            MiniGame::Dash(_) => MiniGameKind::Dash,
        }
    }

    pub fn update(&mut self, dt: f64) {
        match self {
            MiniGame::Rhythm(g) => g.update(dt),
            MiniGame::Buzzer(g) => g.update(dt),
            MiniGame::Pose(g) => g.update(dt),
            MiniGame::Mark(g) => g.update(dt),
            MiniGame::Autograph(g) => g.update(dt),
            MiniGame::Press(g) => g.update(dt),
            MiniGame::Dodge(g) => g.update(dt),
            MiniGame::Dash(g) => g.update(dt),
        }
    }

    pub fn press(&mut self, key: Key) {
        match (self, key) {
            (MiniGame::Rhythm(g), Key::Arrow(a)) => g.press(a),
            (MiniGame::Pose(g), Key::Arrow(a)) => g.press(a),
            (MiniGame::Buzzer(g), Key::Action) => g.press(),
            (MiniGame::Mark(g), Key::Action) => g.press(),
            (MiniGame::Autograph(g), Key::Action) => g.press(),
            (MiniGame::Press(g), Key::Arrow(a)) => g.press(a),
            (MiniGame::Dodge(g), Key::Arrow(a)) => g.press(a),
            (MiniGame::Dash(g), Key::Arrow(a)) => g.press(a),
            _ => {}
        }
    }

    pub fn done(&self) -> bool {
        match self {
            MiniGame::Rhythm(g) => g.done(),
            MiniGame::Buzzer(g) => g.done(),
            MiniGame::Pose(g) => g.done(),
            MiniGame::Mark(g) => g.done(),
            MiniGame::Autograph(g) => g.done(),
            MiniGame::Press(g) => g.done(),
            MiniGame::Dodge(g) => g.done(),
            MiniGame::Dash(g) => g.done(),
        }
    }

    pub fn score(&self) -> f64 {
        match self {
            MiniGame::Rhythm(g) => g.score(),
            MiniGame::Buzzer(g) => g.score(),
            MiniGame::Pose(g) => g.score(),
            MiniGame::Mark(g) => g.score(),
            MiniGame::Autograph(g) => g.score(),
            MiniGame::Press(g) => g.score(),
            MiniGame::Dodge(g) => g.score(),
            MiniGame::Dash(g) => g.score(),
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
            for roll in 0..4 {
                let kind = MiniGameKind::for_category(c, roll);
                assert!(MiniGameKind::choices(c).contains(&kind));
            }
        }
        // and every game turns up for some category
        for kind in MiniGameKind::ALL {
            assert!(
                GigCategory::ALL
                    .iter()
                    .any(|c| MiniGameKind::choices(*c).contains(&kind)),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn slugs_round_trip() {
        for kind in MiniGameKind::ALL {
            assert_eq!(MiniGameKind::from_slug(kind.slug()), Some(kind));
        }
        assert_eq!(MiniGameKind::from_slug("tetris"), None);
    }

    #[test]
    fn half_marks_change_nothing_and_the_ends_go_both_ways() {
        // 0.5 is the same as leaving the gig to the artist
        for kind in MiniGameKind::ALL {
            let mid = Aftermath::of(kind, 0.5);
            assert!((mid.ratio - 1.0).abs() < 1e-9 && (mid.skill - 1.0).abs() < 1e-9);
            assert_eq!(
                (mid.confidence, mid.stress, mid.reputation),
                (0, 0, 0),
                "{kind:?}"
            );
            let (flop, best) = (Aftermath::of(kind, 0.0), Aftermath::of(kind, 1.0));
            assert!((flop.ratio - 0.7).abs() < 1e-9 && (best.ratio - 1.3).abs() < 1e-9);
            assert!((flop.skill - 0.6).abs() < 1e-9 && (best.skill - 1.4).abs() < 1e-9);
            assert_eq!((flop.confidence, flop.stress), (-5, 3));
            assert_eq!((best.confidence, best.stress), (5, -3));
        }
        // the signature effects
        assert_eq!(Aftermath::of(MiniGameKind::Press, 0.0).reputation, -5);
        assert_eq!(Aftermath::of(MiniGameKind::Press, 1.0).reputation, 5);
        assert_eq!(Aftermath::of(MiniGameKind::Dodge, 1.0).reputation, 0);
        assert_eq!(Aftermath::of(MiniGameKind::Dodge, 0.0).reputation, -4);
        assert_eq!(Aftermath::of(MiniGameKind::Autograph, 0.0).popularity, 0);
        assert_eq!(Aftermath::of(MiniGameKind::Autograph, 1.0).popularity, 3);
        assert_eq!(Aftermath::of(MiniGameKind::Rhythm, 0.0).popularity, -2);
        assert_eq!(Aftermath::of(MiniGameKind::Pose, 1.0).popularity, 0);
        assert_eq!(
            Aftermath::of(MiniGameKind::Press, 1.0).labels(),
            vec![
                "成功率 ×1.30",
                "技能成長 ×1.40",
                "自信 +5",
                "壓力 -3",
                "風評 +5"
            ]
        );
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
        assert!(b.false_start);
        // pressing during the pause does nothing
        b.press();
        assert_eq!(b.results.len(), 1);
        // a fast reaction
        b.update(PAUSE);
        b.update(b.lit_at + 0.2);
        assert!(b.lit());
        b.press();
        assert!(b.round_score(b.results[1]) == 1.0);
        assert!(!b.false_start);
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
    fn autograph_counts_signatures_and_stops_at_the_bell() {
        let mut a = Autograph::new(0.0);
        // five strokes an autograph for a novice
        for _ in 0..10 {
            a.press();
        }
        assert_eq!(a.signed, 2);
        a.update(Autograph::DURATION);
        a.press();
        assert_eq!(a.strokes, 0);
        assert!((a.score() - 0.2).abs() < 1e-9);
        // a star needs fewer strokes per autograph
        assert!(Autograph::new(1.0).per_sign < Autograph::new(0.0).per_sign);
    }

    #[test]
    fn press_scores_the_answer_in_the_picked_slot() {
        let mut p = Press::new(11, 0.0);
        let (q, order) = p.current().unwrap();
        let best = (0..3).find(|s| q.answers[order[*s]].1 == 1.0).unwrap();
        p.press(PRESS_KEYS[best]);
        assert_eq!(p.results[0].0, 1.0);
        // ignored while the reaction shows
        p.press(Arrow::Left);
        assert_eq!(p.results.len(), 1);
        // the worst answer scores nothing; silence too
        p.update(PAUSE * 1.5);
        let (q, order) = p.current().unwrap();
        let worst = (0..3).find(|s| q.answers[order[*s]].1 == 0.0).unwrap();
        p.press(PRESS_KEYS[worst]);
        p.update(PAUSE * 1.5);
        p.update(p.limit + 0.01);
        assert_eq!(p.results.len(), 3);
        assert!((p.score() - 1.0 / 3.0).abs() < 1e-9);
        // three different questions
        let mut qs = p.questions.clone();
        qs.dedup();
        assert_eq!(qs.len(), 3);
    }

    #[test]
    fn every_question_has_one_best_and_one_worst_answer() {
        for q in &QUESTIONS {
            let mut pts: Vec<f64> = q.answers.iter().map(|a| a.1).collect();
            pts.sort_by(f64::total_cmp);
            assert_eq!(pts, vec![0.0, 0.5, 1.0], "{}", q.ask);
        }
    }

    #[test]
    fn dodge_catches_only_the_artist_in_the_aimed_lane() {
        let mut d = Dodge::new(3, 0.0);
        let first = d.flashes[0].time;
        d.lane = 2;
        d.update(first - d.warning);
        assert_eq!(d.aimed(), vec![2]);
        d.update(d.warning);
        assert_eq!(d.flashes[0].caught, Some(true));
        // later flashes: always stand where none is aimed
        let mut g = MiniGame::Dodge(d);
        run_until(&mut g, |g| {
            if let MiniGame::Dodge(d) = g {
                let aimed = d.aimed();
                if let Some(safe) = (0..Dodge::LANES).find(|l| !aimed.contains(l)) {
                    d.lane = safe;
                }
            }
        });
        assert!((g.score() - 0.9).abs() < 1e-9, "{}", g.score());
    }

    #[test]
    fn dodge_stepping_aside_in_time_escapes() {
        let mut d = Dodge::new(3, 0.0);
        let first = d.flashes[0].time;
        d.update(first - d.warning + 0.01);
        assert_eq!(d.aimed(), vec![1]);
        d.press(Arrow::Left);
        d.update(d.warning);
        assert_eq!(d.flashes[0].caught, Some(false));
    }

    #[test]
    fn dodge_moves_one_lane_and_stays_on_the_street() {
        let mut d = Dodge::new(3, 0.0);
        d.press(Arrow::Left);
        d.press(Arrow::Left);
        assert_eq!(d.lane, 0);
        d.press(Arrow::Right);
        d.press(Arrow::Right);
        d.press(Arrow::Right);
        assert_eq!(d.lane, Dodge::LANES - 1);
    }

    #[test]
    fn dash_scores_the_right_call_at_each_crossroads() {
        let mut d = Dash::new(8, 0.0);
        let sign = d.sign().unwrap();
        d.press(sign);
        assert_eq!(d.results[0].0, 1.0);
        d.update(PAUSE);
        let wrong = Arrow::ALL
            .into_iter()
            .find(|a| Some(*a) != d.sign())
            .unwrap();
        d.press(wrong);
        assert_eq!(d.results[1].0, 0.0);
        d.update(PAUSE);
        d.update(d.approach);
        assert_eq!(d.results[2], (0.0, None));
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
