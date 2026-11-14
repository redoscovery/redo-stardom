//! Award night: stage, nominee list, then the envelope is opened.
//! Shown after the weekly report closes, before crises.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use stardom_core::game::GameCommand;

use crate::game_bridge::GameWorld;

use super::theme::{self, *};
use super::week_report::WeekReport;
use super::widgets;

/// Seconds until "得獎的是……" and until the winner is revealed.
const SUSPENSE_AT: f64 = 2.0;
const REVEAL_AT: f64 = 3.5;

const CURTAIN: Color32 = Color32::from_rgb(0x6a, 0x10, 0x22);
const CURTAIN_DARK: Color32 = Color32::from_rgb(0x3a, 0x06, 0x14);

/// When the current ceremony started showing (reset on dismiss).
#[derive(Resource, Default)]
pub struct CeremonyClock {
    started: Option<f64>,
    /// Jump straight to the reveal on the next frame (screenshot tour).
    pub skip: bool,
}

pub fn ceremony_ui(
    mut contexts: EguiContexts,
    mut game: ResMut<GameWorld>,
    report: Option<Res<WeekReport>>,
    mut clock: ResMut<CeremonyClock>,
) {
    if report.is_some() {
        return;
    }
    let Some(c) = game.0.pending_ceremonies.first().cloned() else {
        return;
    };
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    ctx.request_repaint();
    let t = ctx.input(|i| i.time);
    if std::mem::take(&mut clock.skip) {
        clock.started = Some(t - REVEAL_AT);
    }
    let start = *clock.started.get_or_insert(t);
    let elapsed = t - start;
    let revealed = elapsed >= REVEAL_AT;
    let key = ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
    let screen = ctx.content_rect();
    let mut clicked = false;

    egui::Area::new(egui::Id::new("ceremony"))
        .fixed_pos(screen.min)
        .order(egui::Order::Foreground)
        .fade_in(false)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            clicked = resp.clicked();
            let p = ui.painter().clone();
            paint_stage(&p, rect, t);

            let cx = rect.center().x;
            let top = rect.top() + 70.0;
            p.text(
                egui::pos2(cx, top),
                egui::Align2::CENTER_CENTER,
                "AWARD NIGHT",
                theme::font(FONT_HEADING),
                PINK,
            );
            for (off, col) in [(egui::vec2(3.0, 3.0), INK), (egui::Vec2::ZERO, GOLD)] {
                p.text(
                    egui::pos2(cx, top + 44.0) + off,
                    egui::Align2::CENTER_CENTER,
                    format!("― {} ―", c.award),
                    theme::font(FONT_HUGE),
                    col,
                );
            }

            // Nominees: ours plus the AI front-runner.
            let mut list: Vec<&str> = c.nominees.iter().map(|(n, _)| n.as_str()).collect();
            let rival = if c.rival.is_empty() {
                "其他入圍者"
            } else {
                &c.rival
            };
            list.push(rival);
            p.text(
                egui::pos2(cx, top + 110.0),
                egui::Align2::CENTER_CENTER,
                "◆ 入圍名單 ◆",
                theme::font(FONT_BODY),
                TEXT_DIM,
            );
            p.text(
                egui::pos2(cx, top + 138.0),
                egui::Align2::CENTER_CENTER,
                list.join("　"),
                theme::font(FONT_HEADING),
                Color32::WHITE,
            );

            let mid = top + 230.0;
            if elapsed >= SUSPENSE_AT && !revealed {
                let dots = "．".repeat(((elapsed - SUSPENSE_AT) * 3.0) as usize % 4);
                p.text(
                    egui::pos2(cx, mid),
                    egui::Align2::CENTER_CENTER,
                    format!("得獎的是{dots}"),
                    theme::font(FONT_BIG),
                    TEXT,
                );
            }
            if revealed {
                let sfx = if c.winner.is_some() {
                    crate::audio::Sfx::Fanfare
                } else {
                    crate::audio::Sfx::Fail
                };
                crate::audio::play_once(ui.ctx(), ("ceremony", start.to_bits()), sfx);
                let (name, colour, sub) = match &c.winner {
                    Some(w) => (w.as_str(), GOLD, "恭喜！"),
                    None => (rival, TEXT_DIM, "這次差了一點。明年再來！"),
                };
                if let Some(w) = &c.winner {
                    let size = egui::vec2(120.0, 140.0);
                    let r = egui::Rect::from_center_size(egui::pos2(cx, mid + 10.0), size);
                    ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                        widgets::portrait(ui, size, w, 0, None);
                    });
                }
                let name_y = mid + if c.winner.is_some() { 110.0 } else { 0.0 };
                for (off, col) in [(egui::vec2(3.0, 3.0), INK), (egui::Vec2::ZERO, colour)] {
                    p.text(
                        egui::pos2(cx, name_y) + off,
                        egui::Align2::CENTER_CENTER,
                        name,
                        theme::font(FONT_HUGE),
                        col,
                    );
                }
                p.text(
                    egui::pos2(cx, name_y + 44.0),
                    egui::Align2::CENTER_CENTER,
                    sub,
                    theme::font(FONT_HEADING),
                    PINK,
                );
                let blink = (t * 1.5) as i64 % 2 == 0;
                if blink {
                    p.text(
                        egui::pos2(cx, rect.bottom() - 40.0),
                        egui::Align2::CENTER_CENTER,
                        "▼ 按一下繼續",
                        theme::font(FONT_BODY),
                        TEXT_DIM,
                    );
                }
            }
        });

    if clicked || key {
        if revealed {
            game.command(GameCommand::DismissCeremony);
            clock.started = None;
        } else {
            // Skip the suspense.
            clock.started = Some(t - REVEAL_AT);
        }
    }
}

/// Red curtains, a dark stage and sweeping spotlights; the stage art
/// (`ceremony-stage`) replaces the painted curtains when present.
fn paint_stage(p: &egui::Painter, rect: egui::Rect, t: f64) {
    let art = widgets::paint_backdrop_art(p, rect, "ceremony-stage");
    if art {
        // Dim it, and darker still behind the text column, so the white
        // and gold names stay readable over the trophy.
        p.rect_filled(rect, 0.0, Color32::from_black_alpha(80));
        let column = egui::Rect::from_center_size(
            rect.center(),
            egui::vec2(560.0_f32.min(rect.width()), rect.height()),
        );
        p.rect_filled(column, 0.0, Color32::from_black_alpha(120));
    } else {
        p.rect_filled(rect, 0.0, INK);
    }
    let floor = egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 150.0), rect.max);
    if !art {
        p.rect_filled(floor, 0.0, theme::shade(WOOD, 0.8));
        p.rect_filled(
            egui::Rect::from_min_size(floor.min, egui::vec2(rect.width(), 6.0)),
            0.0,
            GOLD_DEEP,
        );
    }
    // Spotlights from the top corners, swaying.
    for (k, x0) in [rect.left() + 120.0, rect.right() - 120.0]
        .into_iter()
        .enumerate()
    {
        let sway = ((t * 0.8 + k as f64 * 2.0).sin() * 140.0) as f32;
        let target = egui::pos2(rect.center().x + sway, floor.top() + 40.0);
        let src = egui::pos2(x0, rect.top());
        p.add(egui::Shape::convex_polygon(
            vec![
                src,
                target + egui::vec2(-110.0, 0.0),
                target + egui::vec2(110.0, 0.0),
            ],
            Color32::from_rgba_unmultiplied(0xff, 0xee, 0xbb, 22),
            egui::Stroke::NONE,
        ));
    }
    if art {
        return;
    }
    // Curtains with pixel folds
    let w = 90.0;
    for left in [true, false] {
        let x = if left { rect.left() } else { rect.right() - w };
        let r = egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(w, rect.height()));
        p.rect_filled(r, 0.0, CURTAIN);
        for i in 0..5 {
            let fx = x + 8.0 + i as f32 * 18.0;
            p.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(fx, rect.top()),
                    egui::vec2(6.0, rect.height()),
                ),
                0.0,
                CURTAIN_DARK,
            );
        }
    }
    let valance = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 34.0));
    p.rect_filled(valance, 0.0, CURTAIN);
    p.rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(rect.left(), valance.bottom()),
            egui::vec2(rect.width(), 4.0),
        ),
        0.0,
        GOLD_DEEP,
    );
}
