//! Office (main screen) overlay: clickable desk props, the secretary, the
//! artists seen through the lounge window, and the windows they open.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use stardom_core::calendar::WEEKS_PER_YEAR;
use stardom_core::game::GameCommand;
use stardom_core::office;
use stardom_core::types::Activity;

use crate::data_loading::GameCatalogs;
use crate::game_bridge::{GameWorld, SaveSlots};
use crate::scene::{CurrentScene, Layouts, Rect4, SCALE, Secretary, seat_pose};

use super::advance::start_week;
use super::display::office_tier_text;
use super::ending::EndingCard;
use super::minigame::{MiniGameRun, finishing_stages, seed};
use super::panels;
use super::theme::{self, *};
use super::week_plan::WeekPlan;
use super::week_report::WeekReport;
use super::widgets;
use crate::prefs::Preferences;

/// Which office window is open.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum OfficeWindow {
    #[default]
    None,
    Artist(usize),
    Ledger,
    Secretary,
    ConfirmAdvance,
}

const WEEKDAYS: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];

pub fn weekday_text(day: u32) -> String {
    match day {
        1..=7 => format!("星期{}", WEEKDAYS[day as usize - 1]),
        _ => "週末".to_string(),
    }
}

/// Canvas rect → egui screen rect.
pub fn screen(r: Rect4) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(r.x * SCALE, r.y * SCALE),
        egui::vec2(r.w * SCALE, r.h * SCALE),
    )
}

/// Pulsing outline + name tag for a hovered hotspot.
pub fn paint_hover(painter: &egui::Painter, rect: egui::Rect, label: &str, t: f64) {
    let a = ((t * 5.0).sin() * 0.5 + 0.5) as f32;
    let col = theme::mix(GOLD_DEEP, Color32::WHITE, a * 0.6);
    painter.rect_stroke(
        rect.expand(2.0),
        0.0,
        egui::Stroke::new(2.0, col),
        egui::StrokeKind::Outside,
    );
    let galley = painter.layout_no_wrap(label.to_string(), theme::font(FONT_BODY), INK);
    let size = galley.size() + egui::vec2(12.0, 6.0);
    let mut tag = egui::Rect::from_min_size(
        egui::pos2(rect.center().x - size.x / 2.0, rect.top() - size.y - 6.0),
        size,
    );
    if tag.top() < 2.0 {
        tag = tag.translate(egui::vec2(0.0, rect.height() + size.y + 12.0));
    }
    let tag = tag.translate(egui::vec2(
        (2.0 - tag.left()).max(0.0) + (1022.0 - tag.right()).min(0.0),
        0.0,
    ));
    painter.rect_filled(tag, 0.0, GOLD);
    painter.rect_stroke(
        tag,
        0.0,
        egui::Stroke::new(1.0, INK),
        egui::StrokeKind::Inside,
    );
    painter.galley(tag.min + egui::vec2(6.0, 3.0), galley, INK);
}

/// Speech bubble anchored at a screen point (tail pointing down-left).
pub fn paint_bubble(painter: &egui::Painter, anchor: egui::Pos2, text: &str, max_w: f32) {
    let galley = painter.layout(text.to_string(), theme::font(FONT_BODY), INK, max_w);
    let size = galley.size() + egui::vec2(16.0, 10.0);
    let rect = egui::Rect::from_min_size(anchor - egui::vec2(10.0, size.y + 10.0), size);
    painter.add(egui::Shape::convex_polygon(
        vec![
            anchor,
            egui::pos2(anchor.x + 4.0, rect.bottom() - 1.0),
            egui::pos2(anchor.x + 14.0, rect.bottom() - 1.0),
        ],
        PAPER_LIGHT,
        egui::Stroke::NONE,
    ));
    painter.rect_filled(rect, 4.0, PAPER_LIGHT);
    painter.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0, INK),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.min + egui::vec2(8.0, 5.0), galley, INK);
}

const PAPER_LIGHT: Color32 = Color32::from_rgb(0xff, 0xfb, 0xee);

/// What the secretary says when idle: the most useful hint right now.
fn secretary_hint(game: &GameWorld, plan: &WeekPlan) -> String {
    let unplanned: Vec<_> = game
        .0
        .artists
        .iter()
        .enumerate()
        .filter(|(i, a)| !a.is_locked() && plan.get(*i).is_none())
        .map(|(_, a)| a.name.clone())
        .collect();
    let days_left = game.0.calendar.days_left();
    if !unplanned.is_empty() {
        format!(
            "{}這週還沒排行程喔。點窗外的人就能安排。",
            unplanned.join("、")
        )
    } else if days_left > 0 {
        format!("行程都排好了！這週還能出門 {days_left} 天，鑰匙在桌上。")
    } else {
        "這週辛苦了，翻一頁桌曆就進入下週囉。".to_string()
    }
}

/// Rumours about prospects, so the player knows where and when to go.
fn rumours(game: &GameWorld) -> Vec<String> {
    game.0
        .prospects
        .iter()
        .filter(|p| !p.is_locked(game.0.calendar.total_weeks_elapsed))
        .filter_map(|p| {
            let loc = game
                .0
                .location_catalog
                .iter()
                .find(|l| l.slug == p.location)?;
            Some(format!(
                "聽說{}的{}，常會出現一個讓人眼睛一亮的人……",
                weekday_text(p.available_day),
                loc.name
            ))
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub fn office_ui(
    mut commands: Commands,
    mut contexts: EguiContexts,
    mut game: ResMut<GameWorld>,
    mut scene: ResMut<CurrentScene>,
    layouts: Res<Layouts>,
    catalogs: Option<Res<GameCatalogs>>,
    mut plan: ResMut<WeekPlan>,
    mut window: ResMut<OfficeWindow>,
    mut secretary: ResMut<Secretary>,
    report: Option<Res<WeekReport>>,
    minigames: Option<Res<MiniGameRun>>,
    ending: Res<EndingCard>,
    mut save_note: Local<Option<String>>,
    mut save_slots: ResMut<SaveSlots>,
    mut prefs: ResMut<Preferences>,
) {
    if *scene != CurrentScene::Office {
        return;
    }
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    let t = ctx.input(|i| i.time);
    ctx.request_repaint();

    let office_layout = &layouts.office;
    let tier = office_layout.tier(game.0.company.office_tier);
    let cutscene = !game.0.script_queue.is_empty();
    let blocked = report.is_some()
        || minigames.is_some()
        || !game.0.active_crises.is_empty()
        || !game.0.pending_renewals.is_empty()
        || !game.0.pending_ceremonies.is_empty()
        || cutscene
        || ending.is_shown();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        egui::Id::new("office_overlay"),
    ));

    // ── Text drawn onto the props ──
    let cal = screen(office_layout.calendar);
    let cal_page = egui::Rect::from_min_max(
        egui::pos2(
            cal.left() + cal.width() * 0.12,
            cal.top() + cal.height() * 0.28,
        ),
        egui::pos2(
            cal.right() - cal.width() * 0.12,
            cal.bottom() - cal.height() * 0.1,
        ),
    );
    let c = &game.0.calendar;
    painter.text(
        egui::pos2(cal_page.center().x, cal_page.top() + 10.0),
        egui::Align2::CENTER_CENTER,
        format!("第{}年", c.year),
        theme::font(FONT_BODY),
        PAPER_TEXT,
    );
    painter.text(
        cal_page.center() + egui::vec2(0.0, 2.0),
        egui::Align2::CENTER_CENTER,
        format!("{}", c.week),
        theme::font(FONT_BIG),
        ROSE,
    );
    painter.text(
        egui::pos2(cal_page.center().x, cal_page.bottom() - 10.0),
        egui::Align2::CENTER_CENTER,
        weekday_text(c.day),
        theme::font(FONT_BODY),
        PAPER_TEXT,
    );
    let led = screen(office_layout.ledger);
    painter.text(
        // Left page of the ledger (the calculator sits on the right page).
        egui::pos2(
            led.left() + led.width() * 0.3,
            led.top() + led.height() * 0.4,
        ),
        egui::Align2::CENTER_CENTER,
        widgets::money(game.0.company.balance.0),
        theme::font(FONT_BODY),
        PAPER_TEXT,
    );

    // ── Secretary speech bubble ──
    let hint = secretary_hint(&game, &plan);
    let sec_hit = screen(office_layout.secretary_hit);
    if !blocked && *window == OfficeWindow::None {
        paint_bubble(
            &painter,
            egui::pos2(sec_hit.right() - 10.0, sec_hit.top() + 6.0),
            &hint,
            220.0,
        );
    }
    secretary.talking = false;

    // ── Hotspots ──
    let pointer = ctx.input(|i| i.pointer.hover_pos());
    let clicked = ctx.input(|i| i.pointer.primary_clicked());
    let over_ui = ctx.is_pointer_over_area();
    let interactive = !blocked && *window == OfficeWindow::None && !over_ui;

    enum Hit {
        Calendar,
        Ledger,
        Keys,
        Secretary,
        Seat(usize),
    }
    let mut spots: Vec<(Hit, egui::Rect, String)> = vec![
        (
            Hit::Calendar,
            cal,
            format!("桌曆｜推進到第 {} 週", (c.week % WEEKS_PER_YEAR) + 1),
        ),
        (Hit::Ledger, led, "帳簿｜公司經營".to_string()),
        (
            Hit::Keys,
            screen(office_layout.keys),
            format!("車鑰匙｜出門（剩 {} 天）", c.days_left()),
        ),
        (Hit::Secretary, sec_hit, "秘書 周曉雯".to_string()),
    ];
    let cell = office_layout.seated_cell;
    for (i, (x, y)) in tier.seats.iter().enumerate() {
        let Some(artist) = game.0.artists.get(i) else {
            continue;
        };
        let r = Rect4 {
            x: x - cell.0 as f32 / 2.0,
            y: y - cell.1 as f32,
            w: cell.0 as f32,
            h: cell.1 as f32,
        };
        let status = match seat_pose(&game, &plan, i) {
            None if artist.current_activity == Activity::Missing => "聯絡不上".to_string(),
            None if artist.is_locked() => format!("通告中，還要 {} 週", artist.locked_weeks),
            None => "外出工作中".to_string(),
            Some(_) => plan
                .get(i)
                .map(|p| p.label())
                .unwrap_or_else(|| "尚未安排".to_string()),
        };
        spots.push((
            Hit::Seat(i),
            screen(r),
            format!("{}｜{}", artist.name, status),
        ));
    }

    let mut action: Option<Hit> = None;
    if interactive
        && let Some(pos) = pointer
        && let Some((hit, rect, label)) = spots.into_iter().rev().find(|(_, r, _)| r.contains(pos))
    {
        paint_hover(&painter, rect, &label, t);
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        if matches!(hit, Hit::Secretary) {
            secretary.talking = true;
        }
        if clicked {
            action = Some(hit);
        }
    }

    let non_locked: Vec<usize> = game
        .0
        .artists
        .iter()
        .enumerate()
        .filter(|(_, a)| !a.is_locked())
        .map(|(i, _)| i)
        .collect();

    let mut advance = false;
    match action {
        Some(Hit::Calendar) => {
            if advance_prompt(game.0.artists.len(), plan.all_assigned(&non_locked)).is_some() {
                *window = OfficeWindow::ConfirmAdvance;
            } else {
                advance = true;
            }
        }
        Some(Hit::Ledger) => *window = OfficeWindow::Ledger,
        Some(Hit::Keys) => *scene = CurrentScene::Map,
        Some(Hit::Secretary) => *window = OfficeWindow::Secretary,
        Some(Hit::Seat(i)) => *window = OfficeWindow::Artist(i),
        None => {}
    }

    // ── Windows ──
    let current = *window;
    let mut close = false;
    match current {
        OfficeWindow::None => {}
        OfficeWindow::Artist(i) => {
            let name = game
                .0
                .artists
                .get(i)
                .map(|a| a.name.clone())
                .unwrap_or_default();
            let mut cancel_gig = false;
            close = !game_window_on(ctx, &name, egui::vec2(820.0, 640.0), WOOD, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        cancel_gig = panels::artist_panel(ui, &game, i, &catalogs, &mut plan);
                        ui.add_space(8.0);
                        outfit_picker(ui, &mut game, i);
                    });
            });
            if cancel_gig {
                game.command(GameCommand::CancelGig { artist_index: i });
            }
        }
        OfficeWindow::Ledger => {
            close = !game_window(
                ctx,
                "帳簿｜公司經營",
                egui::vec2(640.0, 460.0),
                |ui| {
                    ledger(ui, &mut game);
                },
            );
        }
        OfficeWindow::Secretary => {
            let rumours = rumours(&game);
            close = !game_window(ctx, "秘書 周曉雯", egui::vec2(560.0, 420.0), |ui| {
                ui.label(
                    egui::RichText::new(format!("「{hint}」"))
                        .font(theme::font(FONT_HEADING))
                        .color(TEXT_HI),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("存檔").color(GOLD));
                    let summaries = save_slots.get().to_vec();
                    let mut saved = None;
                    for (i, summary) in summaries.iter().enumerate() {
                        let hover = summary.as_deref().unwrap_or("（空）");
                        if widgets::game_button(ui, &format!(" {} ", i + 1), GOLD_DEEP, true)
                            .on_hover_text(hover)
                            .clicked()
                        {
                            saved = Some(i);
                        }
                    }
                    if let Some(i) = saved {
                        *save_note = Some(match game.save(i) {
                            Ok(()) => format!("存到第 {} 格了。", i + 1),
                            Err(e) => format!("存檔失敗：{e}"),
                        });
                        save_slots.0 = None;
                    }
                    if let Some(note) = save_note.as_deref() {
                        ui.label(egui::RichText::new(note).color(TEXT_DIM));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("本週行程").color(GOLD));
                    let mode = prefs.week_show;
                    if widgets::game_button(ui, mode.label(), NAVY_LIGHT, true)
                        .on_hover_text("點一下切換：逐位播放／一次全部")
                        .clicked()
                    {
                        prefs.week_show = mode.toggled();
                        prefs.save();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("通告").color(GOLD));
                    let label = if prefs.minigames {
                        "親自上場"
                    } else {
                        "自動判定"
                    };
                    if widgets::game_button(ui, label, NAVY_LIGHT, true)
                        .on_hover_text("通告結束那週要不要玩小遊戲")
                        .clicked()
                    {
                        prefs.minigames = !prefs.minigames;
                        prefs.save();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("音效").color(GOLD));
                    let label = if prefs.sound { "開" } else { "關" };
                    if widgets::game_button(ui, label, NAVY_LIGHT, true).clicked() {
                        prefs.sound = !prefs.sound;
                        prefs.save();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("音樂").color(GOLD));
                    let label = if prefs.music { "開" } else { "關" };
                    if widgets::game_button(ui, label, NAVY_LIGHT, true).clicked() {
                        prefs.music = !prefs.music;
                        prefs.save();
                    }
                });
                ui.add_space(6.0);
                if !rumours.is_empty() {
                    ui.label(egui::RichText::new("◆ 最近聽到的傳聞").color(GOLD));
                    for r in &rumours {
                        ui.label(egui::RichText::new(format!("・{r}")).color(TEXT));
                    }
                    ui.add_space(6.0);
                }
                ui.label(egui::RichText::new("◆ 工作日誌").color(GOLD));
                egui::Frame::new()
                    .fill(LOG_BG)
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                let log = &game.0.log;
                                for entry in log.iter().skip(log.len().saturating_sub(80)) {
                                    let col = if entry.starts_with("---") {
                                        GOLD
                                    } else {
                                        LOG_TEXT
                                    };
                                    ui.label(egui::RichText::new(entry).color(col));
                                }
                            });
                    });
            });
        }
        OfficeWindow::ConfirmAdvance => {
            let mut choice = None;
            let prompt = advance_prompt(game.0.artists.len(), plan.all_assigned(&non_locked))
                .unwrap_or_default();
            egui::Modal::new(egui::Id::new("confirm_advance"))
                .frame(
                    egui::Frame::new()
                        .fill(NAVY)
                        .inner_margin(egui::Margin::same(16)),
                )
                .show(ctx, |ui| {
                    ui.set_width(380.0);
                    ui.label(egui::RichText::new(prompt).color(TEXT_HI));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if widgets::game_button(ui, "推進一週", ROSE, true).clicked() {
                            choice = Some(true);
                        }
                        if widgets::game_button(ui, "再想想", NAVY_LIGHT, true).clicked() {
                            choice = Some(false);
                        }
                    });
                });
            if let Some(go) = choice {
                close = true;
                advance = go;
            }
        }
    }
    if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) && current != OfficeWindow::None {
        *window = OfficeWindow::None;
    }

    if advance {
        // Gigs wrapping up this week are played as mini-games first.
        let stages = if prefs.minigames {
            finishing_stages(&game.0, &plan, seed(0))
        } else {
            vec![]
        };
        if let Some(run) = MiniGameRun::new(stages) {
            commands.insert_resource(run);
        } else {
            start_week(&mut commands, &mut game, &mut plan, prefs.week_show);
        }
    }
}

/// A themed, centred, closable window. Returns false once the player closes it.
pub fn game_window(
    ctx: &egui::Context,
    title: &str,
    size: egui::Vec2,
    add: impl FnOnce(&mut egui::Ui),
) -> bool {
    game_window_on(ctx, title, size, NAVY, add)
}

/// [`game_window`] with a different background (e.g. the wooden desk under
/// the artist dossier).
pub fn game_window_on(
    ctx: &egui::Context,
    title: &str,
    size: egui::Vec2,
    fill: Color32,
    add: impl FnOnce(&mut egui::Ui),
) -> bool {
    let mut open = true;
    egui::Window::new(egui::RichText::new(title).color(GOLD))
        .id(egui::Id::new(("game_window", title)))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .fixed_size(size)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, -20.0))
        .frame(
            egui::Frame::new()
                .fill(fill)
                .stroke(egui::Stroke::new(2.0, FRAME_LIGHT))
                .inner_margin(egui::Margin::same(12)),
        )
        .show(ctx, add);
    open
}

/// Owned outfits the artist can change into.
fn outfit_picker(ui: &mut egui::Ui, game: &mut GameWorld, idx: usize) {
    let owned: Vec<_> = game
        .0
        .outfit_catalog
        .iter()
        .filter(|o| game.0.owned_outfits.contains(&o.id))
        .cloned()
        .collect();
    ui.label(egui::RichText::new("◆ 服裝").color(GOLD));
    if owned.is_empty() {
        ui.label(egui::RichText::new("還沒有服裝。可以到市區的服飾店買。").color(TEXT_DIM));
        return;
    }
    let equipped = game.0.artists.get(idx).and_then(|a| a.equipped_outfit);
    let mut cmd = None;
    ui.horizontal_wrapped(|ui| {
        for o in &owned {
            if equipped == Some(o.id) {
                widgets::chip(ui, &format!("◆ {}（穿著中）", o.name), CHIP_GOOD);
            } else if widgets::game_button(ui, &format!("換上{}", o.name), TEAL, true).clicked() {
                cmd = Some(GameCommand::EquipOutfit {
                    artist_index: idx,
                    outfit_id: o.id,
                });
            }
        }
    });
    if let Some(cmd) = cmd {
        game.command(cmd);
    }
}

/// Company finances, three-year goal and office upgrades.
fn ledger(ui: &mut egui::Ui, game: &mut GameWorld) {
    let c = game.0.calendar;
    let upkeep = office::get_weekly_upkeep(game.0.company.office_tier, &game.0.office_upgrades);
    let total = c.goal_years * WEEKS_PER_YEAR;
    ui.horizontal(|ui| {
        widgets::icon(ui, &widgets::ICON_COIN, 22.0, GOLD);
        ui.label(
            egui::RichText::new(widgets::money(game.0.company.balance.0))
                .font(theme::font(FONT_BIG))
                .color(GOLD),
        );
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(format!(
                "{}辦公室・每週開銷 {}",
                office_tier_text(game.0.company.office_tier),
                widgets::money(upkeep.0)
            ))
            .color(TEXT_DIM),
        );
    });
    ui.add_space(4.0);
    widgets::meter(
        ui,
        "三年目標",
        c.total_weeks_elapsed as f32,
        total as f32,
        &format!("{}/{} 週", c.total_weeks_elapsed, total),
        GOLD,
        600.0,
    );
    ui.label(
        egui::RichText::new(format!(
            "藝人 {}/{} 人・已獲得獎項 {} 座",
            game.0.artists.len(),
            game.0.company.max_artists,
            game.0.awards_won.len()
        ))
        .color(TEXT),
    );
    ui.add_space(8.0);
    panels::shop_panel(ui, game, None, true, false);
}

/// What the secretary asks before the week moves on, if anything: with no
/// artists signed yet, or with some artists left without a plan.
fn advance_prompt(artist_count: usize, all_assigned: bool) -> Option<&'static str> {
    if artist_count == 0 {
        Some("公司還沒有旗下藝人。拿車鑰匙到市區走走，說不定會遇到人選。還是這週先這樣過去？")
    } else if !all_assigned {
        Some("還有藝人沒排行程，這週就讓大家自由活動嗎？")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::advance_prompt;

    #[test]
    fn advancing_asks_first_without_artists_or_with_open_plans() {
        assert!(advance_prompt(0, true).unwrap().contains("還沒有旗下藝人"));
        assert!(advance_prompt(2, false).unwrap().contains("沒排行程"));
        assert_eq!(advance_prompt(2, true), None);
    }
}
