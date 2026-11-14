//! Adventure-game style dialogue: story scripts (in the office or on location)
//! and the location menu (gigs, shop, scouting, leave).

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use stardom_core::game::GameCommand;
use stardom_core::location::LocationService;
use stardom_core::narrative::{ScriptId, ScriptTrigger};

use crate::game_bridge::GameWorld;
use crate::scene::{CurrentScene, Layouts, PortraitState};

use super::ending::EndingCard;
use super::office::game_window;
use super::panels;
use super::theme::{self, *};
use super::week_plan::WeekPlan;
use super::week_report::WeekReport;
use super::widgets;

/// Characters per second for the typewriter effect.
const TEXT_SPEED: f32 = 45.0;

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum LocationPanel {
    #[default]
    Menu,
    Gigs,
    Shop,
    Recruit,
}

#[derive(Resource, Default)]
pub struct Dialogue {
    script: Option<ScriptId>,
    node: Option<u32>,
    shown: f32,
    /// Last non-player speaker, kept on screen while the manager talks.
    portrait: Option<String>,
    pub panel: LocationPanel,
    gig_artist: Option<usize>,
}

impl Dialogue {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

struct Line<'a> {
    speaker: &'a str,
    text: &'a str,
    choices: Vec<String>,
}

#[allow(clippy::too_many_arguments)]
pub fn avg_ui(
    mut contexts: EguiContexts,
    mut game: ResMut<GameWorld>,
    mut scene: ResMut<CurrentScene>,
    layouts: Res<Layouts>,
    mut dlg: ResMut<Dialogue>,
    mut portrait: ResMut<PortraitState>,
    mut plan: ResMut<WeekPlan>,
    time: Res<Time>,
    report: Option<Res<WeekReport>>,
    mut ending: ResMut<EndingCard>,
) {
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    let busy = report.is_some()
        || !game.0.active_crises.is_empty()
        || !game.0.pending_renewals.is_empty()
        || !game.0.pending_ceremonies.is_empty()
        || ending.is_shown();
    let location = match *scene {
        CurrentScene::Location(id) => game.0.location_catalog.iter().find(|l| l.id == id).cloned(),
        _ => None,
    };

    // ── Story script ──
    if !busy && let Some(&sid) = game.0.script_queue.first() {
        let Some(def) = game.0.script_catalog.iter().find(|s| s.id == sid).cloned() else {
            game.command(GameCommand::FinishScript { script_id: sid });
            return;
        };
        if dlg.script != Some(sid) {
            dlg.script = Some(sid);
            dlg.node = def.nodes.first().map(|n| n.id);
            dlg.shown = 0.0;
        }
        let Some(node) = dlg.node.and_then(|id| def.get_node(id)) else {
            game.command(GameCommand::FinishScript { script_id: sid });
            dlg.script = None;
            return;
        };
        // `{name}` in any_artist events becomes the cast artist's name.
        // Scripts name artists by their real name (or, via `{name}`, by the
        // name shown); the box shows the stage name, the portrait follows
        // the real name.
        let speaker = game.0.script_text(sid, &node.speaker);
        let real = game.0.real_name_of(&speaker);
        let speaker = game.0.speaker_name(&real);
        let text = game.0.script_text(sid, &node.text);
        let choices: Vec<String> = node
            .choices
            .iter()
            .map(|c| game.0.script_text(sid, &c.label))
            .collect();
        if let Some(slug) = layouts.characters.slug(&real) {
            dlg.portrait = Some(slug.to_string());
        }
        // An event picture replaces the standing portrait.
        let cg = def.cg.as_deref().and_then(widgets::cg_texture);
        portrait.slug = if cg.is_some() {
            None
        } else {
            dlg.portrait.clone()
        };
        portrait.dim = *scene == CurrentScene::Office;
        if let Some((texture, size)) = cg {
            paint_cg(ctx, texture, size);
        }

        dlg.shown += time.delta_secs() * TEXT_SPEED;
        let line = Line {
            speaker: &speaker,
            text: &text,
            choices,
        };
        let (advance, choice) = dialogue_box(ctx, &line, &mut dlg.shown);
        if let Some(i) = choice {
            crate::audio::play(ctx, crate::audio::Sfx::Confirm);
            game.command(GameCommand::ChooseDialogue {
                script_id: sid,
                node_id: node.id,
                choice: i,
            });
            dlg.node = node.choices[i].next_node;
            dlg.shown = 0.0;
        } else if advance && node.choices.is_empty() {
            crate::audio::play(ctx, crate::audio::Sfx::Blip);
            dlg.node = node.next;
            dlg.shown = 0.0;
        }
        if dlg.node.is_none() {
            game.command(GameCommand::FinishScript { script_id: sid });
            dlg.script = None;
            dlg.portrait = None;
            // The ending card waits until the epilogues queued after the ending finish.
            let epilogue_next = game.0.script_queue.first().is_some_and(|next| {
                game.0
                    .script_catalog
                    .iter()
                    .any(|s| s.id == *next && s.trigger == ScriptTrigger::Epilogue)
            });
            match def.trigger {
                ScriptTrigger::Ending if epilogue_next => ending.hold(&def.name),
                ScriptTrigger::Ending => ending.show(&def.name),
                ScriptTrigger::Epilogue if !epilogue_next => ending.release(),
                _ => {}
            }
        }
        return;
    }

    // ── Location menu ──
    let Some(loc) = location else {
        portrait.slug = None;
        portrait.dim = false;
        return;
    };
    if busy {
        return;
    }
    let host_slug = loc
        .host
        .as_deref()
        .and_then(|h| layouts.characters.slug(h))
        .map(str::to_string);
    portrait.slug = if dlg.panel == LocationPanel::Menu {
        host_slug
    } else {
        None
    };
    portrait.dim = false;

    let present = game.0.present_prospects();
    let mut options: Vec<(String, LocationPanel)> = Vec::new();
    for svc in &loc.services {
        match svc {
            LocationService::Gigs(_) => options.push(("接通告".into(), LocationPanel::Gigs)),
            LocationService::Shop => options.push(("看看衣服".into(), LocationPanel::Shop)),
            LocationService::Scout => {}
        }
    }
    for &i in &present {
        let name = &game.0.prospects[i].definition.name;
        options.push((format!("邀請{name}加入"), LocationPanel::Recruit));
    }
    let leave = options.len();
    let mut labels: Vec<String> = options.iter().map(|(l, _)| l.clone()).collect();
    labels.push("離開".into());

    match dlg.panel {
        LocationPanel::Menu => {
            dlg.shown += time.delta_secs() * TEXT_SPEED;
            let speaker = loc.host.clone().unwrap_or_else(|| loc.name.clone());
            let line = Line {
                speaker: &speaker,
                text: &loc.greeting,
                choices: labels,
            };
            let (_, choice) = dialogue_box(ctx, &line, &mut dlg.shown);
            match choice {
                Some(i) if i == leave => {
                    game.command(GameCommand::LeaveLocation);
                    dlg.reset();
                    *scene = CurrentScene::Map;
                }
                Some(i) => dlg.panel = options[i].1,
                None => {}
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                game.command(GameCommand::LeaveLocation);
                dlg.reset();
                *scene = CurrentScene::Map;
            }
        }
        LocationPanel::Gigs => {
            let gigs: Vec<_> = game.0.gigs_at(loc.id).into_iter().cloned().collect();
            let mut pick = dlg.gig_artist;
            let open = game_window(
                ctx,
                &format!("{}｜通告", loc.name),
                egui::vec2(760.0, 520.0),
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new("派誰去？").color(TEXT_DIM));
                        for (i, a) in game.0.artists.iter().enumerate() {
                            if a.is_locked() {
                                continue;
                            }
                            let sel = pick == Some(i);
                            if widgets::game_button(
                                ui,
                                &a.name,
                                if sel { ROSE } else { NAVY_LIGHT },
                                true,
                            )
                            .clicked()
                            {
                                pick = Some(i);
                            }
                        }
                    });
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            panels::gig_panel(ui, &game, &gigs, pick, &mut plan)
                        });
                },
            );
            dlg.gig_artist = pick;
            if !open {
                dlg.panel = LocationPanel::Menu;
            }
        }
        LocationPanel::Shop => {
            let open = game_window(
                ctx,
                &format!("{}｜服裝", loc.name),
                egui::vec2(640.0, 480.0),
                |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            panels::shop_panel(ui, &mut game, None, false, true)
                        });
                },
            );
            if !open {
                dlg.panel = LocationPanel::Menu;
            }
        }
        LocationPanel::Recruit => {
            let open = game_window(ctx, "簽約", egui::vec2(380.0, 400.0), |ui| {
                panels::recruit_panel(ui, &mut game, &present);
            });
            if !open || game.0.present_prospects().is_empty() {
                dlg.panel = LocationPanel::Menu;
            }
        }
    }
}

/// Bottom message window with a name plate, typewriter text and an optional
/// choice menu. Returns (advance requested, chosen option).
fn dialogue_box(ctx: &egui::Context, line: &Line, shown: &mut f32) -> (bool, Option<usize>) {
    let total = line.text.chars().count() as f32;
    let full = *shown >= total;
    let t = ctx.input(|i| i.time);
    let screen = ctx.content_rect();
    let rect = egui::Rect::from_min_max(
        egui::pos2(screen.left() + 16.0, screen.bottom() - 148.0),
        egui::pos2(screen.right() - 16.0, screen.bottom() - 14.0),
    );
    let mut advance = false;
    let mut choice = None;

    egui::Area::new(egui::Id::new("dialogue_box"))
        .fixed_pos(rect.min)
        .order(egui::Order::Middle)
        .fade_in(false)
        .show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(rect.size(), egui::Sense::click());
            let p = ui.painter();
            p.rect_filled(
                r,
                0.0,
                Color32::from_rgba_unmultiplied(0x14, 0x16, 0x30, 235),
            );
            theme::paint_border(p, r, FRAME_DARK, FRAME_LIGHT, GOLD);
            theme::title_plate(
                p,
                egui::pos2(r.left() + 16.0, r.top()),
                line.speaker,
                ROSE,
                Color32::WHITE,
            );
            let visible: String = line.text.chars().take(*shown as usize).collect();
            let galley = p.layout(
                visible,
                theme::font(FONT_HEADING),
                Color32::WHITE,
                r.width() - 48.0,
            );
            p.galley(r.min + egui::vec2(24.0, 22.0), galley, Color32::WHITE);
            if full && line.choices.is_empty() && (t * 2.0) as i64 % 2 == 0 {
                p.text(
                    egui::pos2(r.right() - 22.0, r.bottom() - 16.0),
                    egui::Align2::CENTER_CENTER,
                    "▼",
                    theme::font(FONT_BODY),
                    GOLD,
                );
            }
            if resp.clicked() {
                advance = true;
            }
        });

    if full && !line.choices.is_empty() {
        let row_h = 30.0;
        let w = 300.0;
        let h = row_h * line.choices.len() as f32 + 16.0;
        let menu = egui::Rect::from_min_size(
            egui::pos2(rect.right() - w, rect.top() - h - 8.0),
            egui::vec2(w, h),
        );
        egui::Area::new(egui::Id::new("dialogue_choices"))
            .fixed_pos(menu.min)
            .order(egui::Order::Foreground)
            .fade_in(false)
            .show(ctx, |ui| {
                let (r, _) = ui.allocate_exact_size(menu.size(), egui::Sense::hover());
                ui.painter().rect_filled(r, 0.0, NAVY);
                theme::paint_border(ui.painter(), r, FRAME_DARK, FRAME_LIGHT, GOLD);
                for (i, label) in line.choices.iter().enumerate() {
                    let row = egui::Rect::from_min_size(
                        r.min + egui::vec2(8.0, 8.0 + i as f32 * row_h),
                        egui::vec2(w - 16.0, row_h - 2.0),
                    );
                    let resp = ui.interact(row, ui.id().with(("choice", i)), egui::Sense::click());
                    let hovered = resp.hovered();
                    let p = ui.painter();
                    if hovered {
                        p.rect_filled(row, 0.0, NAVY_LIGHT);
                        p.text(
                            egui::pos2(row.left() + 8.0, row.center().y),
                            egui::Align2::LEFT_CENTER,
                            "▶",
                            theme::font(FONT_BODY),
                            GOLD,
                        );
                    }
                    p.text(
                        egui::pos2(row.left() + 26.0, row.center().y),
                        egui::Align2::LEFT_CENTER,
                        label,
                        theme::font(FONT_BODY),
                        if hovered { Color32::WHITE } else { TEXT },
                    );
                    if resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        choice = Some(i);
                    }
                }
            });
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)) {
        advance = true;
    }
    if advance && !full {
        *shown = total;
        advance = false;
    }
    (advance, choice)
}

/// Event picture in a frame above the dialogue box, over a dimmed scene.
fn paint_cg(ctx: &egui::Context, texture: egui::TextureId, size: egui::Vec2) {
    let screen = ctx.content_rect();
    let p = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        egui::Id::new("event_cg"),
    ));
    p.rect_filled(screen, 0.0, Color32::from_black_alpha(150));
    // About 480×360: 1.5× the 320×240 source, rounded so each source pixel
    // covers a whole number of screen pixels (3×3 on a 2× display).
    let ppp = ctx.pixels_per_point();
    let fit = (480.0 / size.x).min(360.0 / size.y);
    let scale = ((fit * ppp).floor() / ppp).max(1.0 / ppp);
    let rect = egui::Rect::from_center_size(
        // centred in the room above the dialogue box
        egui::pos2(screen.center().x, screen.top() + 290.0),
        size * scale,
    );
    p.image(
        texture,
        rect,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    theme::paint_border(&p, rect.expand(4.0), FRAME_DARK, FRAME_LIGHT, GOLD);
}
