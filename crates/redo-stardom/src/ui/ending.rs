//! End-of-game title card, shown after an ending script has played.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use stardom_core::calendar::WEEKS_PER_YEAR;
use stardom_core::game::GamePhase;

use crate::game_bridge::GameWorld;
use crate::states::AppState;

use super::theme::{self, *};
use super::week_report::WeekReport;
use super::widgets;

/// Title of the ending being shown, if any. `pending` holds the title while
/// the per-artist epilogues that follow the ending script are still playing.
#[derive(Resource, Default)]
pub struct EndingCard {
    title: Option<String>,
    pending: Option<String>,
}

impl EndingCard {
    /// The title card is up (or about to be).
    pub fn showing(&self) -> bool {
        self.title.is_some() || self.pending.is_some()
    }

    pub fn show(&mut self, title: &str) {
        self.title = Some(title.to_string());
    }

    /// Remember the title; `release` shows it once the epilogues are done.
    pub fn hold(&mut self, title: &str) {
        self.pending = Some(title.to_string());
    }

    pub fn release(&mut self) {
        if let Some(title) = self.pending.take() {
            self.title = Some(title);
        }
    }

    pub fn is_shown(&self) -> bool {
        self.title.is_some()
    }
}

pub fn ending_ui(
    mut contexts: EguiContexts,
    game: Res<GameWorld>,
    mut card: ResMut<EndingCard>,
    mut next_state: ResMut<NextState<AppState>>,
    report: Option<Res<WeekReport>>,
) {
    // Game over without an ending script (or after it played): still close the game.
    if card.title.is_none()
        && card.pending.is_none()
        && game.0.phase == GamePhase::GameOver
        && game.0.script_queue.is_empty()
        && report.is_none()
    {
        card.show("遊戲結束");
    }
    let Some(title) = card.title.clone() else {
        return;
    };
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    let t = ctx.input(|i| i.time);
    let screen = ctx.content_rect();
    let game_over = game.0.phase == GamePhase::GameOver;
    let mut back_to_title = false;
    let mut carry_on = false;

    egui::Area::new(egui::Id::new("ending_card"))
        .fixed_pos(screen.min)
        .order(egui::Order::Foreground)
        .fade_in(false)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            let p = ui.painter().clone();
            widgets::paint_title_backdrop(&p, rect, t);

            let top = rect.top() + rect.height() * 0.2;
            p.text(
                egui::pos2(rect.center().x, top),
                egui::Align2::CENTER_CENTER,
                "ENDING",
                theme::font(FONT_HEADING),
                PINK,
            );
            for (off, col) in [(egui::vec2(3.0, 3.0), INK), (egui::Vec2::ZERO, GOLD)] {
                p.text(
                    egui::pos2(rect.center().x, top + 48.0) + off,
                    egui::Align2::CENTER_CENTER,
                    format!("― {title} ―"),
                    theme::font(FONT_HUGE),
                    col,
                );
            }

            let weeks = game.0.calendar.total_weeks_elapsed;
            let names: Vec<&str> = game.0.artists.iter().map(|a| a.name.as_str()).collect();
            let lines = [
                format!(
                    "經營期間　{} 年 {} 週",
                    weeks / WEEKS_PER_YEAR,
                    weeks % WEEKS_PER_YEAR
                ),
                format!("獲得獎項　{} 座", game.0.awards_won.len()),
                format!("旗下藝人　{}", names.join("、")),
                format!("公司資金　{}", widgets::money(game.0.company.balance.0)),
            ];
            for (i, line) in lines.iter().enumerate() {
                p.text(
                    egui::pos2(rect.center().x, top + 130.0 + i as f32 * 30.0),
                    egui::Align2::CENTER_CENTER,
                    line,
                    theme::font(FONT_HEADING),
                    Color32::WHITE,
                );
            }

            let buttons = egui::Rect::from_center_size(
                egui::pos2(rect.center().x, top + 300.0),
                egui::vec2(360.0, 40.0),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(buttons), |ui| {
                ui.horizontal_centered(|ui| {
                    if !game_over && widgets::game_button(ui, "  繼續經營  ", ROSE, true).clicked()
                    {
                        carry_on = true;
                    }
                    ui.add_space(16.0);
                    if widgets::game_button(ui, "  回到標題  ", NAVY_LIGHT, true).clicked() {
                        back_to_title = true;
                    }
                });
            });
        });

    if carry_on {
        card.title = None;
    }
    if back_to_title {
        card.title = None;
        next_state.set(AppState::MainMenu);
    }
}
