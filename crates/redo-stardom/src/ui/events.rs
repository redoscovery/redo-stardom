use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use stardom_core::game::GameCommand;

use crate::game_bridge::GameWorld;

use super::theme::{self, *};
use super::week_report::WeekReport;
use super::widgets;

/// Crisis event shown as a dialogue scene: alarm banner, portrait, text box and choices.
/// Waits until the weekly report has been dismissed.
pub fn events_ui(
    mut contexts: EguiContexts,
    mut game: ResMut<GameWorld>,
    report: Option<Res<WeekReport>>,
) {
    if report.is_some() || game.0.active_crises.is_empty() || !game.0.pending_ceremonies.is_empty()
    {
        return;
    }
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };

    // Handle one crisis at a time.
    let (artist_idx, crisis) = game.0.active_crises[0].clone();
    crate::audio::play_once(
        ctx,
        (
            "crisis",
            crisis.id,
            artist_idx,
            game.0.calendar.total_weeks_elapsed,
        ),
        crate::audio::Sfx::Alarm,
    );
    let artist = game.0.artists.get(artist_idx);
    let artist_name = artist
        .map(|a| a.name.clone())
        .unwrap_or_else(|| "???".to_string());
    let stress = artist.map(|a| a.stats.stress).unwrap_or(80).max(70);

    let t = ctx.input(|i| i.time);
    ctx.request_repaint();
    let pulse = ((t * 4.0).sin() * 0.5 + 0.5) as f32;

    let mut pending_choice: Option<usize> = None;

    egui::Modal::new(egui::Id::new("crisis"))
        .backdrop_color(Color32::from_rgba_unmultiplied(
            0x40,
            0x00,
            0x10,
            (110.0 + pulse * 40.0) as u8,
        ))
        .frame(
            egui::Frame::new()
                .fill(INK)
                .inner_margin(egui::Margin::same(0)),
        )
        .show(ctx, |ui| {
            ui.set_width(620.0);
            ui.spacing_mut().item_spacing.y = 0.0;

            // Alarm banner
            let (banner, _) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 40.0), egui::Sense::hover());
            let p = ui.painter().with_clip_rect(banner);
            p.rect_filled(
                banner,
                0.0,
                theme::mix(theme::shade(ROSE, 0.6), ROSE, pulse),
            );
            // hazard stripes
            let mut x = banner.left() - 20.0;
            while x < banner.right() {
                for edge in [banner.top(), banner.bottom() - 5.0] {
                    p.add(egui::Shape::convex_polygon(
                        vec![
                            egui::pos2(x, edge + 5.0),
                            egui::pos2(x + 6.0, edge),
                            egui::pos2(x + 12.0, edge),
                            egui::pos2(x + 6.0, edge + 5.0),
                        ],
                        GOLD,
                        egui::Stroke::NONE,
                    ));
                }
                x += 14.0;
            }
            widgets::paint_icon(
                &p,
                egui::Rect::from_center_size(
                    egui::pos2(banner.left() + 28.0, banner.center().y),
                    egui::Vec2::splat(24.0),
                ),
                &widgets::ICON_WARNING,
                GOLD,
                INK,
            );
            p.text(
                egui::pos2(banner.left() + 50.0, banner.center().y),
                egui::Align2::LEFT_CENTER,
                format!("緊急事態｜{}", crisis.name),
                theme::font(FONT_BIG),
                Color32::WHITE,
            );

            egui::Frame::new()
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.horizontal_top(|ui| {
                        let (col, _) =
                            ui.allocate_exact_size(egui::vec2(120.0, 160.0), egui::Sense::hover());
                        widgets::inside(ui, col, |ui| {
                            widgets::portrait(
                                ui,
                                egui::vec2(120.0, 140.0),
                                &artist_name,
                                stress,
                                None,
                            );
                        });
                        ui.painter().text(
                            egui::pos2(col.center().x, col.bottom() - 6.0),
                            egui::Align2::CENTER_CENTER,
                            &artist_name,
                            theme::font(FONT_BODY),
                            TEXT_HI,
                        );

                        // Dialogue box with speaker plate
                        ui.vertical(|ui| {
                            let resp = egui::Frame::new()
                                .fill(NAVY)
                                .inner_margin(egui::Margin {
                                    left: 12,
                                    right: 12,
                                    top: 18,
                                    bottom: 12,
                                })
                                .outer_margin(egui::Margin {
                                    left: 0,
                                    right: 0,
                                    top: 8,
                                    bottom: 0,
                                })
                                .show(ui, |ui| {
                                    ui.set_width(430.0);
                                    ui.set_min_height(110.0);
                                    ui.label(
                                        egui::RichText::new("經紀人，出事了！")
                                            .font(theme::font(FONT_HEADING))
                                            .color(GOLD),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        egui::RichText::new(&crisis.description)
                                            .font(theme::font(FONT_HEADING))
                                            .color(TEXT_HI),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        egui::RichText::new("……該怎麼應對呢？").color(TEXT_DIM),
                                    );
                                });
                            let r = resp.response.rect;
                            theme::paint_border(ui.painter(), r, FRAME_DARK, FRAME_LIGHT, GOLD);
                            theme::title_plate(
                                ui.painter(),
                                egui::pos2(r.left() + 12.0, r.top()),
                                "公關助理",
                                ROSE,
                                Color32::WHITE,
                            );
                        });
                    });

                    ui.add_space(6.0);
                    for (i, choice) in crisis.choices.iter().enumerate() {
                        let (rect, resp) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 30.0),
                            egui::Sense::click(),
                        );
                        let hovered = resp.hovered();
                        let p = ui.painter();
                        p.rect_filled(rect, 0.0, if hovered { NAVY_LIGHT } else { NAVY_MID });
                        p.rect_stroke(
                            rect,
                            0.0,
                            egui::Stroke::new(1.0, if hovered { GOLD } else { FRAME_DARK }),
                            egui::StrokeKind::Inside,
                        );
                        if hovered && (t * 3.0) as i64 % 2 == 0 {
                            p.text(
                                egui::pos2(rect.left() + 8.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                "▶",
                                theme::font(FONT_BODY),
                                GOLD,
                            );
                        }
                        p.text(
                            egui::pos2(rect.left() + 24.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            &choice.label,
                            theme::font(FONT_BODY),
                            if hovered { Color32::WHITE } else { TEXT },
                        );
                        // effects, right-aligned
                        let mut x = rect.right() - 8.0;
                        for (label, v, good_when_up) in [
                            ("壓力", choice.stress_change, false),
                            ("人氣", choice.popularity_change, true),
                            ("風評", choice.reputation_change, true),
                        ] {
                            if v == 0 {
                                continue;
                            }
                            let good = (v > 0) == good_when_up;
                            let galley = p.layout_no_wrap(
                                format!("{label}{v:+}"),
                                theme::font(FONT_BODY),
                                if good { UP } else { DOWN },
                            );
                            x -= galley.size().x;
                            p.galley(
                                egui::pos2(x, rect.center().y - galley.size().y / 2.0),
                                galley,
                                TEXT,
                            );
                            x -= 12.0;
                        }
                        if resp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            pending_choice = Some(i);
                        }
                        ui.add_space(4.0);
                    }
                });
        });

    if let Some(choice) = pending_choice {
        game.command(GameCommand::RespondToCrisis {
            crisis_index: 0,
            choice,
        });
    }
}

/// Contract renewal talk: the artist states terms, the manager renews on
/// those terms, insists on the old ones, or lets the artist go.
/// Waits for the report, ceremonies and crises.
pub fn renewal_ui(
    mut contexts: EguiContexts,
    mut game: ResMut<GameWorld>,
    report: Option<Res<WeekReport>>,
) {
    if report.is_some() || !game.0.active_crises.is_empty() || !game.0.pending_ceremonies.is_empty()
    {
        return;
    }
    let Some(id) = game.0.pending_renewals.first().copied() else {
        return;
    };
    let Some(artist) = game.0.artists.iter().find(|a| a.id == id).cloned() else {
        return;
    };
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    let demand = stardom_core::recruitment::renewal_demand(&artist);
    let current = artist.commission_rate;
    let weeks = game.0.settings.contract_weeks;
    let line = if demand < current - 1e-3 {
        format!(
            "合約到期了。這{weeks}週我也算撐過來了……想繼續待在公司的話，抽成能不能降到 {:.0}%？",
            demand * 100.0
        )
    } else {
        format!(
            "合約到期了。我想繼續跟著經紀人，條件照舊（{:.0}%）就好。",
            current * 100.0
        )
    };

    let mut choice: Option<GameCommand> = None;
    egui::Modal::new(egui::Id::new("renewal"))
        .frame(
            egui::Frame::new()
                .fill(INK)
                .inner_margin(egui::Margin::same(0)),
        )
        .show(ctx, |ui| {
            ui.set_width(620.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            let (banner, _) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 40.0), egui::Sense::hover());
            let p = ui.painter();
            p.rect_filled(banner, 0.0, theme::shade(GOLD, 0.55));
            p.text(
                egui::pos2(banner.left() + 16.0, banner.center().y),
                egui::Align2::LEFT_CENTER,
                format!("續約談判｜{}", artist.name),
                theme::font(FONT_BIG),
                Color32::WHITE,
            );
            egui::Frame::new()
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.horizontal_top(|ui| {
                        widgets::portrait(
                            ui,
                            egui::vec2(120.0, 140.0),
                            &artist.name,
                            artist.stats.stress,
                            None,
                        );
                        ui.vertical(|ui| {
                            let resp = egui::Frame::new()
                                .fill(NAVY)
                                .inner_margin(egui::Margin {
                                    left: 12,
                                    right: 12,
                                    top: 18,
                                    bottom: 12,
                                })
                                .outer_margin(egui::Margin {
                                    left: 0,
                                    right: 0,
                                    top: 8,
                                    bottom: 0,
                                })
                                .show(ui, |ui| {
                                    ui.set_width(430.0);
                                    ui.set_max_width(430.0);
                                    ui.set_min_height(110.0);
                                    ui.label(
                                        egui::RichText::new(&line)
                                            .font(theme::font(FONT_HEADING))
                                            .color(TEXT_HI),
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "現在抽成 {:.0}%　→　要求 {:.0}%",
                                            current * 100.0,
                                            demand * 100.0
                                        ))
                                        .color(TEXT_DIM),
                                    );
                                });
                            let r = resp.response.rect;
                            theme::paint_border(ui.painter(), r, FRAME_DARK, FRAME_LIGHT, GOLD);
                            theme::title_plate(
                                ui.painter(),
                                egui::pos2(r.left() + 12.0, r.top()),
                                &artist.name,
                                PINK,
                                Color32::WHITE,
                            );
                        });
                    });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        if widgets::game_button(ui, "答應條件續約", GOLD, true).clicked() {
                            choice = Some(GameCommand::RenewContract {
                                artist: id,
                                accept_demand: true,
                            });
                        }
                        if demand < current - 1e-3
                            && widgets::game_button(
                                ui,
                                "堅持原條件（叛逆+10 壓力+5）",
                                NAVY_LIGHT,
                                true,
                            )
                            .clicked()
                        {
                            choice = Some(GameCommand::RenewContract {
                                artist: id,
                                accept_demand: false,
                            });
                        }
                        if widgets::game_button(ui, "不再續約", ROSE, true).clicked() {
                            choice = Some(GameCommand::ReleaseArtist { artist: id });
                        }
                    });
                });
        });
    if let Some(cmd) = choice {
        game.command(cmd);
    }
}
