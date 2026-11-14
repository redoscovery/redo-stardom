//! City map overlay: hover a landmark to see what is there today, click to go.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use stardom_core::game::GameCommand;
use stardom_core::location::LocationService;

use crate::game_bridge::GameWorld;
use crate::scene::{CurrentScene, Layouts};

use super::ending::EndingCard;
use super::office::{paint_hover, screen, weekday_text};
use super::theme::{self, *};
use super::widgets;

pub fn city_map_ui(
    mut contexts: EguiContexts,
    mut game: ResMut<GameWorld>,
    mut scene: ResMut<CurrentScene>,
    layouts: Res<Layouts>,
    ending: Res<EndingCard>,
) {
    if *scene != CurrentScene::Map || ending.is_shown() {
        return;
    }
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    let t = ctx.input(|i| i.time);
    let day = game.0.calendar.day;
    let days_left = game.0.calendar.days_left();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        egui::Id::new("map_overlay"),
    ));

    // Day banner
    let banner = egui::Rect::from_min_size(egui::pos2(352.0, 4.0), egui::vec2(320.0, 30.0));
    painter.rect_filled(banner, 0.0, theme::shade(NAVY, 0.9));
    theme::paint_border(&painter, banner, FRAME_DARK, FRAME_LIGHT, GOLD);
    let text = if days_left > 0 {
        format!("{}・這週還能出門 {} 天", weekday_text(day), days_left)
    } else {
        "這週的外出已經用完了，回公司吧".to_string()
    };
    painter.text(
        banner.center(),
        egui::Align2::CENTER_CENTER,
        text,
        theme::font(FONT_BODY),
        Color32::WHITE,
    );

    let pointer = ctx.input(|i| i.pointer.hover_pos());
    let clicked = ctx.input(|i| i.pointer.primary_clicked());
    let mut go: Option<String> = None;

    for spot in &layouts.map.spots {
        let rect = screen(spot.rect);
        // Status markers: someone around today / gigs on offer
        let loc = game.0.location_catalog.iter().find(|l| l.slug == spot.slug);
        let someone = game.0.prospects.iter().any(|p| {
            p.location == spot.slug
                && p.available_day == day
                && !p.is_locked(game.0.calendar.total_weeks_elapsed)
        });
        let gigs = loc.map(|l| game.0.gigs_at(l.id).len()).unwrap_or(0);
        let mut mx = rect.right() - 14.0;
        let bob = ((t * 3.0).sin() * 2.0) as f32;
        if someone && days_left > 0 {
            marker(&painter, egui::pos2(mx, rect.top() + 50.0 + bob), "!", ROSE);
            mx -= 24.0;
        }
        if gigs > 0 {
            marker(
                &painter,
                egui::pos2(mx, rect.top() + 50.0 + bob),
                "$",
                GOLD_DEEP,
            );
        }

        if pointer.is_some_and(|p| rect.contains(p)) && !ctx.is_pointer_over_area() {
            let label = match loc {
                _ if spot.slug == "office" => "經紀公司｜回辦公室".to_string(),
                Some(l) => {
                    let mut s = l.name.clone();
                    for svc in &l.services {
                        s.push_str(match svc {
                            LocationService::Gigs(_) => "｜接通告",
                            LocationService::Shop => "｜購物",
                            LocationService::Scout => "｜挖角",
                        });
                    }
                    if gigs > 0 {
                        s.push_str(&format!("・通告 {gigs} 件"));
                    }
                    if someone {
                        s.push_str("・好像有人在");
                    }
                    s
                }
                None => spot.slug.clone(),
            };
            paint_hover(&painter, rect, &label, t);
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            if clicked {
                go = Some(spot.slug.clone());
            }
        }
    }

    // Back to the office
    egui::Area::new(egui::Id::new("map_back"))
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-12.0, -12.0))
        .show(ctx, |ui| {
            if widgets::game_button(ui, "◀ 回辦公室", NAVY_LIGHT, true).clicked() {
                go = Some("office".to_string());
            }
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        go = Some("office".to_string());
    }

    match go.as_deref() {
        None => {}
        Some("office") => *scene = CurrentScene::Office,
        Some(slug) => {
            if days_left == 0 {
                return;
            }
            if let Some(id) = game
                .0
                .location_catalog
                .iter()
                .find(|l| l.slug == slug)
                .map(|l| l.id)
            {
                game.command(GameCommand::VisitLocation { location: id });
                *scene = CurrentScene::Location(id);
            }
        }
    }
}

fn marker(painter: &egui::Painter, center: egui::Pos2, text: &str, color: Color32) {
    let r = egui::Rect::from_center_size(center, egui::vec2(20.0, 20.0));
    painter.circle_filled(r.center(), 10.0, color);
    painter.circle_stroke(r.center(), 10.0, egui::Stroke::new(2.0, Color32::WHITE));
    painter.text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        text,
        theme::font(FONT_BODY),
        Color32::WHITE,
    );
}
