use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};

use crate::game_bridge::{GameWorld, SaveSlots};
use crate::states::AppState;

use super::theme::{self, *};
use super::widgets;

pub struct MainMenuPlugin;

impl Plugin for MainMenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SaveSlots>().add_systems(
            EguiPrimaryContextPass,
            main_menu_ui.run_if(in_state(AppState::MainMenu)),
        );
    }
}

fn main_menu_ui(
    mut contexts: EguiContexts,
    mut next_state: ResMut<NextState<AppState>>,
    mut commands: Commands,
    mut save_slots: ResMut<SaveSlots>,
    mut picking: Local<bool>,
) {
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    let t = ctx.input(|i| i.time);
    ctx.request_repaint();

    let mut start = !*picking && ctx.input(|i| i.key_pressed(egui::Key::Enter));
    let mut quit = false;
    let mut resume: Option<usize> = None;
    let slots = save_slots.get();
    let has_save = slots.iter().any(Option::is_some);

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(INK))
        .show(ctx, |ui| {
            let screen = ui.max_rect();
            let p = ui.painter().clone();
            widgets::paint_title_backdrop(&p, screen, t);

            // Title logo with a hard drop shadow and a gentle float
            let float = ((t * 1.2).sin() * 3.0) as f32;
            let title_pos = egui::pos2(
                screen.center().x,
                screen.top() + screen.height() * 0.24 + float,
            );
            for (off, col) in [(egui::vec2(4.0, 4.0), INK), (egui::vec2(2.0, 2.0), ROSE)] {
                p.text(
                    title_pos + off,
                    egui::Align2::CENTER_CENTER,
                    "REDÓ Stardom",
                    theme::font(FONT_HUGE),
                    col,
                );
            }
            p.text(
                title_pos,
                egui::Align2::CENTER_CENTER,
                "REDÓ Stardom",
                theme::font(FONT_HUGE),
                GOLD,
            );
            p.text(
                title_pos + egui::vec2(0.0, 44.0),
                egui::Align2::CENTER_CENTER,
                "― 明星經紀模擬 ―",
                theme::font(FONT_HEADING),
                PINK,
            );
            // sparkle stars around the logo
            for (k, dx) in [-230.0f32, 236.0, -180.0, 190.0].iter().enumerate() {
                let tw = ((t * 2.5 + k as f64).sin() * 0.5 + 0.5) as f32;
                let pos = title_pos + egui::vec2(*dx, if k < 2 { -18.0 } else { 26.0 });
                p.text(
                    pos,
                    egui::Align2::CENTER_CENTER,
                    "★",
                    theme::font(FONT_BIG),
                    theme::mix(INK, GOLD, tw),
                );
            }

            // Menu box
            let menu_rect = egui::Rect::from_center_size(
                egui::pos2(screen.center().x, screen.top() + screen.height() * 0.56),
                if *picking {
                    egui::vec2(360.0, 196.0)
                } else {
                    egui::vec2(240.0, 140.0)
                },
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(menu_rect), |ui| {
                theme::boxed(
                    ui,
                    Color32::from_rgba_unmultiplied(0x1c, 0x1f, 0x3a, 235),
                    |ui| {
                        ui.set_width(menu_rect.width() - 28.0);
                        ui.vertical_centered(|ui| {
                            ui.add_space(6.0);
                            if *picking {
                                for (i, summary) in slots.iter().enumerate() {
                                    let label = match summary {
                                        Some(s) => format!("{}　{s}", i + 1),
                                        None => format!("{}　（空）", i + 1),
                                    };
                                    if widgets::game_button(
                                        ui,
                                        &label,
                                        NAVY_LIGHT,
                                        summary.is_some(),
                                    )
                                    .clicked()
                                    {
                                        resume = Some(i);
                                    }
                                    ui.add_space(6.0);
                                }
                                ui.add_space(4.0);
                                if widgets::game_button(ui, "  返回  ", ROSE, true).clicked() {
                                    *picking = false;
                                }
                                return;
                            }
                            if widgets::game_button(ui, "    新的開始    ", ROSE, true).clicked()
                            {
                                start = true;
                            }
                            ui.add_space(10.0);
                            if widgets::game_button(ui, "    繼續遊戲    ", NAVY_LIGHT, has_save)
                                .clicked()
                            {
                                *picking = true;
                            }
                            ui.add_space(10.0);
                            if widgets::game_button(ui, "    結束遊戲    ", NAVY_LIGHT, true)
                                .clicked()
                            {
                                quit = true;
                            }
                            ui.add_space(4.0);
                        });
                    },
                );
            });

            let blink = (t * 1.5) as i64 % 2 == 0;
            if blink {
                p.text(
                    egui::pos2(screen.center().x, menu_rect.bottom() + 40.0),
                    egui::Align2::CENTER_CENTER,
                    "PRESS ENTER",
                    theme::font(FONT_BODY),
                    TEXT,
                );
            }
            p.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(screen.left(), screen.bottom() - 28.0),
                    screen.max,
                ),
                0.0,
                Color32::from_black_alpha(200),
            );
            p.text(
                screen.center_bottom() - egui::vec2(0.0, 8.0),
                egui::Align2::CENTER_BOTTOM,
                "REDÓSCOVERY 系列  v0.1.1",
                theme::font(FONT_BODY),
                TEXT_DIM,
            );
        });

    if start {
        let (game_world, catalogs) = GameWorld::new_game();
        commands.insert_resource(game_world);
        commands.insert_resource(catalogs);
        next_state.set(AppState::InGame);
    }
    if let Some(slot) = resume {
        match GameWorld::load(slot) {
            Ok((game_world, catalogs)) => {
                commands.insert_resource(game_world);
                commands.insert_resource(catalogs);
                next_state.set(AppState::InGame);
            }
            Err(e) => eprintln!("Warning: failed to load save: {e}"),
        }
    }
    if quit {
        std::process::exit(0);
    }
}
