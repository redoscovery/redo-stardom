use bevy::prelude::*;
use bevy_egui::egui;
use stardom_core::artist::Artist;
use stardom_core::company::OfficeTier;
use stardom_core::game::GameCommand;
use stardom_core::gig::{GigCategory, GigDef, GigOutcome};
use stardom_core::office;
use stardom_core::persona::ImageTag;

use crate::data_loading::GameCatalogs;
use crate::game_bridge::GameWorld;

use super::display::{
    gig_category_text, image_tag_text, office_tier_text, recognition_tier_text, skill_text,
};
use super::theme::{self, *};
use super::week_plan::{PlannedActivity, WeekPlan};
use super::widgets::{self, Icon};

/// Which activity sub-menu is open on the artist page.
#[derive(Clone, Copy, PartialEq, Default)]
enum ActivityMenu {
    #[default]
    None,
    Training,
    Job,
    PhotoShoot,
    Trip,
}

/// Large centred placeholder message with an icon.
fn empty_state(ui: &mut egui::Ui, icon: &Icon, text: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(120.0);
        widgets::icon(ui, icon, 54.0, FRAME_LIGHT);
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(text)
                .color(TEXT_DIM)
                .font(theme::font(FONT_HEADING)),
        );
    });
}

fn section_title(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 14.0), egui::Sense::hover());
        theme::diamond(ui.painter(), r.center(), 4.0, color);
        ui.label(egui::RichText::new(text).color(color));
    });
}

fn tag_color(tag: ImageTag) -> Color32 {
    match tag {
        ImageTag::Pure => SKY,
        ImageTag::Sexy => ROSE,
        ImageTag::Cool => BLUE,
        ImageTag::Intellectual => MINT,
        ImageTag::Funny => GOLD,
        ImageTag::Mysterious => VIOLET,
    }
}

fn category_style(cat: GigCategory) -> (&'static Icon, Color32) {
    match cat {
        GigCategory::Music => (&widgets::ICON_NOTE, PINK),
        GigCategory::FilmTv => (&widgets::ICON_CAMERA, SKY),
        GigCategory::Modeling => (&widgets::ICON_DRESS, VIOLET),
        GigCategory::Variety => (&widgets::ICON_MIC, GOLD),
        GigCategory::Endorsement => (&widgets::ICON_BAG, MINT),
        GigCategory::Creative => (&widgets::ICON_PEN, SKIN_SHADE),
    }
}

fn artist_cloth(game: &GameWorld, artist: &Artist) -> Option<Color32> {
    artist
        .equipped_outfit
        .and_then(|id| game.0.outfit_catalog.iter().find(|o| o.id == id))
        .map(|o| widgets::outfit_color(&o.name))
}

// ── Tab 0: Artist Detail ──

/// Artist profile with stats and this week's schedule picker.
pub(crate) fn artist_panel(
    ui: &mut egui::Ui,
    game: &GameWorld,
    idx: usize,
    catalogs: &Option<Res<GameCatalogs>>,
    week_plan: &mut WeekPlan,
) -> bool {
    let Some(artist) = game.0.artists.get(idx).cloned() else {
        empty_state(ui, &widgets::ICON_PERSON, "選擇無效");
        return false;
    };
    let mut cancel_gig = false;
    let shoot_defs = catalogs
        .as_ref()
        .map(|c| c.photo_shoots.clone())
        .unwrap_or_default();
    let trip_defs = catalogs
        .as_ref()
        .map(|c| c.trips.clone())
        .unwrap_or_default();

    let training_defs = catalogs
        .as_ref()
        .map(|c| c.training.clone())
        .unwrap_or_default();
    let job_defs = catalogs
        .as_ref()
        .map(|c| c.jobs.clone())
        .unwrap_or_default();

    let mut new_plan: Option<PlannedActivity> = None;
    let mut cancel_plan = false;

    let attrs = &artist.base_attributes;
    let img = &artist.image;
    let st = &artist.stats;

    // ── Row 1: portrait | base radar | image radar | status ──
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            widgets::portrait(
                ui,
                egui::vec2(150.0, 176.0),
                &artist.name,
                st.stress,
                artist_cloth(game, &artist),
            );
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(&artist.name)
                    .font(theme::font(FONT_BIG))
                    .color(Color32::WHITE),
            );
            ui.horizontal(|ui| {
                widgets::chip(ui, &format!("{}歲", artist.age), FRAME_LIGHT);
                widgets::chip(
                    ui,
                    &format!("★{}", recognition_tier_text(st.recognition_tier())),
                    GOLD,
                );
            });
        });

        ui.vertical(|ui| {
            section_title(ui, "基礎屬性", ROSE);
            widgets::radar(
                ui,
                180.0,
                &[
                    (
                        "體能",
                        attrs.stamina as f32 / 100.0,
                        attrs.stamina.to_string(),
                    ),
                    (
                        "智識",
                        attrs.intellect as f32 / 100.0,
                        attrs.intellect.to_string(),
                    ),
                    (
                        "共情",
                        attrs.empathy as f32 / 100.0,
                        attrs.empathy.to_string(),
                    ),
                    ("魅力", attrs.charm as f32 / 100.0, attrs.charm.to_string()),
                ],
                ROSE,
            );
        });

        ui.vertical(|ui| {
            section_title(ui, "形象標籤", TEAL);
            widgets::radar(
                ui,
                180.0,
                &[
                    ("清純", img.pure as f32 / 100.0, img.pure.to_string()),
                    ("性感", img.sexy as f32 / 100.0, img.sexy.to_string()),
                    ("酷帥", img.cool as f32 / 100.0, img.cool.to_string()),
                    (
                        "知性",
                        img.intellectual as f32 / 100.0,
                        img.intellectual.to_string(),
                    ),
                    ("搞笑", img.funny as f32 / 100.0, img.funny.to_string()),
                    (
                        "神秘",
                        img.mysterious as f32 / 100.0,
                        img.mysterious.to_string(),
                    ),
                ],
                TEAL,
            );
        });

        ui.vertical(|ui| {
            let w = ui.available_width().min(220.0);
            section_title(ui, "市場狀態", GOLD);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("知名度").color(TEXT_DIM));
                ui.label(
                    egui::RichText::new(st.recognition.to_string())
                        .font(theme::font(FONT_HEADING))
                        .color(GOLD),
                );
            });
            widgets::meter(
                ui,
                "人氣",
                st.popularity as f32,
                100.0,
                &st.popularity.to_string(),
                PINK,
                w,
            );
            widgets::meter(
                ui,
                "壓力",
                st.stress as f32,
                100.0,
                &st.stress.to_string(),
                ROSE,
                w,
            );
            widgets::meter(
                ui,
                "風評",
                (st.reputation + 100) as f32,
                200.0,
                &format!("{:+}", st.reputation),
                SKY,
                w,
            );
            ui.add_space(6.0);
            section_title(ui, "內在特質", VIOLET);
            widgets::meter(
                ui,
                "自信",
                artist.traits.confidence as f32,
                100.0,
                &artist.traits.confidence.to_string(),
                VIOLET,
                w,
            );
            widgets::meter(
                ui,
                "叛逆",
                artist.traits.rebellion as f32,
                100.0,
                &artist.traits.rebellion.to_string(),
                GOLD_DEEP,
                w,
            );
        });
    });

    ui.add_space(4.0);

    // ── Row 2: skills (2 columns) + personality spectrums ──
    let half = (ui.available_width() - 16.0) / 2.0;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(half);
            section_title(ui, "專業技能", MINT);
            let s = &artist.skills;
            let skills = [
                ("歌藝", s.vocal),
                ("演技", s.acting),
                ("舞藝", s.dance),
                ("儀態", s.poise),
                ("口才", s.eloquence),
                ("創作", s.creativity),
            ];
            egui::Grid::new("skills")
                .num_columns(2)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
                    for pair in skills.chunks(2) {
                        for (name, val) in pair {
                            widgets::meter(
                                ui,
                                name,
                                *val as f32,
                                10_000.0,
                                &val.to_string(),
                                MINT,
                                half / 2.0 - 4.0,
                            );
                        }
                        ui.end_row();
                    }
                });
        });
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.set_width(half);
            section_title(ui, "性格光譜", SKY);
            let p = &artist.personality;
            widgets::spectrum(ui, "內斂", "外放", p.social, half);
            widgets::spectrum(ui, "直覺", "邏輯", p.thinking, half);
            widgets::spectrum(ui, "謹慎", "冒險", p.action, half);
            widgets::spectrum(ui, "隨和", "好勝", p.stance, half);
        });
    });

    ui.add_space(6.0);

    // ── Row 3: this week's schedule ──
    let menu_id = egui::Id::new(("activity_menu", idx));
    let mut menu: ActivityMenu = ui.data(|d| d.get_temp(menu_id)).unwrap_or_default();

    theme::titled(ui, "本週行程", NAVY_MID, |ui| {
        ui.set_width(ui.available_width());
        if artist.is_locked() {
            ui.horizontal(|ui| {
                widgets::icon(ui, &widgets::ICON_STAR, 28.0, GOLD);
                ui.label(
                    egui::RichText::new(format!("通告拍攝中……還需要 {} 週", artist.locked_weeks))
                        .font(theme::font(FONT_HEADING))
                        .color(SKY),
                );
                let pending = game.0.pending_gigs.iter().find(|(i, _)| *i == idx);
                if let Some((_, gig)) = pending {
                    let penalty = stardom_core::game::gig_cancel_penalty(gig);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let label =
                            format!("取消通告（違約金 {}・風評-5）", widgets::money(penalty));
                        if widgets::game_button(ui, &label, theme::shade(ROSE, 0.6), true).clicked()
                        {
                            cancel_gig = true;
                        }
                    });
                }
            });
            return;
        }
        if let Some(plan) = week_plan.get(idx) {
            ui.horizontal(|ui| {
                let (icon, col) = match plan {
                    PlannedActivity::Training(_) => (&widgets::ICON_DUMBBELL, ROSE),
                    PlannedActivity::Job(_) => (&widgets::ICON_COIN, GOLD),
                    PlannedActivity::Gig(_) => (&widgets::ICON_STAR, GOLD),
                    PlannedActivity::PhotoShoot(_) => (&widgets::ICON_CAMERA, VIOLET),
                    PlannedActivity::Trip(_) => (&widgets::ICON_PLANE, MINT),
                    PlannedActivity::Rest => (&widgets::ICON_MOON, SKY),
                };
                widgets::icon(ui, icon, 28.0, col);
                ui.label(
                    egui::RichText::new(plan.label())
                        .font(theme::font(FONT_HEADING))
                        .color(Color32::WHITE),
                );
                widgets::chip(ui, "已排定", MINT);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::game_button(ui, "重新安排", NAVY_LIGHT, true).clicked() {
                        cancel_plan = true;
                    }
                });
            });
            return;
        }

        let tier = st.recognition_tier();
        ui.horizontal(|ui| {
            let size = egui::vec2(84.0, 80.0);
            if widgets::tile(
                ui,
                size,
                &widgets::ICON_DUMBBELL,
                "訓練",
                "提升技能",
                ROSE,
                menu == ActivityMenu::Training,
                true,
            )
            .clicked()
            {
                menu = if menu == ActivityMenu::Training {
                    ActivityMenu::None
                } else {
                    ActivityMenu::Training
                };
            }
            if widgets::tile(
                ui,
                size,
                &widgets::ICON_COIN,
                "打工",
                "賺取收入",
                GOLD,
                menu == ActivityMenu::Job,
                true,
            )
            .clicked()
            {
                menu = if menu == ActivityMenu::Job {
                    ActivityMenu::None
                } else {
                    ActivityMenu::Job
                };
            }
            for (menu_kind, icon, title, sub, col) in [
                (
                    ActivityMenu::PhotoShoot,
                    &widgets::ICON_CAMERA,
                    "寫真",
                    "人氣與形象",
                    VIOLET,
                ),
                (
                    ActivityMenu::Trip,
                    &widgets::ICON_PLANE,
                    "旅遊",
                    "放鬆與見聞",
                    MINT,
                ),
            ] {
                if widgets::tile(ui, size, icon, title, sub, col, menu == menu_kind, true).clicked()
                {
                    menu = if menu == menu_kind {
                        ActivityMenu::None
                    } else {
                        menu_kind
                    };
                }
            }
            let _ = widgets::tile(
                ui,
                size,
                &widgets::ICON_STAR,
                "通告",
                "到市區接案",
                PINK,
                false,
                false,
            );
            if widgets::tile(
                ui,
                size,
                &widgets::ICON_MOON,
                "休息",
                "紓解壓力",
                SKY,
                false,
                true,
            )
            .clicked()
            {
                new_plan = Some(PlannedActivity::Rest);
            }
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.add_space(8.0);
                let hint = match menu {
                    ActivityMenu::None => "這週要安排什麼行程呢？",
                    ActivityMenu::Training => "選擇訓練課程：",
                    ActivityMenu::Job => "選擇打工地點：",
                    ActivityMenu::PhotoShoot => "選擇寫真企劃（穿著的服裝會加深形象）：",
                    ActivityMenu::Trip => "選擇旅遊行程：",
                };
                ui.label(egui::RichText::new(hint).color(TEXT_DIM));
            });
        });

        match menu {
            ActivityMenu::None => {}
            ActivityMenu::Training => {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for training in &training_defs {
                        let current = artist.skills.get(training.skill);
                        let tier_idx = training.best_tier_index(current);
                        let eff =
                            training.calculate_effect(tier_idx, &artist.base_attributes, st.stress);
                        let text = format!(
                            "{}  Lv{}  {}+{}  壓力+{}  {}",
                            training.name,
                            tier_idx + 1,
                            skill_text(training.skill),
                            eff.skill_gain,
                            eff.stress_increase,
                            widgets::money(eff.cost)
                        );
                        if widgets::game_button(ui, &text, theme::shade(ROSE, 0.6), true).clicked()
                        {
                            new_plan = Some(PlannedActivity::Training(training.clone()));
                        }
                    }
                });
            }
            ActivityMenu::Job => {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for job in &job_defs {
                        let ok = job.is_available(tier);
                        let text = if ok {
                            format!(
                                "{}  +{}  壓力{:+}",
                                job.name,
                                widgets::money(job.pay),
                                job.stress_change
                            )
                        } else {
                            format!(
                                "{}  需要★{}",
                                job.name,
                                recognition_tier_text(job.required_recognition_tier)
                            )
                        };
                        if widgets::game_button(ui, &text, theme::shade(GOLD_DEEP, 0.7), ok)
                            .clicked()
                        {
                            new_plan = Some(PlannedActivity::Job(job.clone()));
                        }
                    }
                });
            }
            ActivityMenu::PhotoShoot => {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for shoot in &shoot_defs {
                        let ok = tier >= shoot.required_recognition_tier;
                        let text = if ok {
                            format!(
                                "{}  人氣+{}  知名度+{}  {}",
                                shoot.name,
                                shoot.popularity,
                                shoot.recognition,
                                widgets::money(shoot.cost)
                            )
                        } else {
                            format!(
                                "{}  需要★{}",
                                shoot.name,
                                recognition_tier_text(shoot.required_recognition_tier)
                            )
                        };
                        if widgets::game_button(ui, &text, theme::shade(VIOLET, 0.6), ok).clicked()
                        {
                            new_plan = Some(PlannedActivity::PhotoShoot(shoot.clone()));
                        }
                    }
                });
            }
            ActivityMenu::Trip => {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for trip in &trip_defs {
                        let text = format!(
                            "{}  壓力-{}  {}",
                            trip.name,
                            trip.stress_relief,
                            widgets::money(trip.cost)
                        );
                        if widgets::game_button(ui, &text, theme::shade(MINT, 0.5), true).clicked()
                        {
                            new_plan = Some(PlannedActivity::Trip(trip.clone()));
                        }
                    }
                });
            }
        }
    });

    if new_plan.is_some() || cancel_plan {
        menu = ActivityMenu::None;
    }
    ui.data_mut(|d| d.insert_temp(menu_id, menu));

    if cancel_plan {
        week_plan.cancel(idx);
    } else if let Some(activity) = new_plan {
        week_plan.assign(idx, activity);
    }
    cancel_gig
}

// ── Gig board ──

/// Gig offers available at a location; `artist` is the one to send.
pub(crate) fn gig_panel(
    ui: &mut egui::Ui,
    game: &GameWorld,
    gigs: &[GigDef],
    artist: Option<usize>,
    week_plan: &mut WeekPlan,
) {
    let artist = artist.and_then(|i| game.0.artists.get(i).map(|a| (i, a)));

    ui.horizontal(|ui| {
        widgets::icon(ui, &widgets::ICON_STAR, 22.0, GOLD);
        ui.label(
            egui::RichText::new("通告板")
                .font(theme::font(FONT_HEADING))
                .color(GOLD),
        );
        ui.with_layout(
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| match artist {
                Some((_, a)) => {
                    widgets::chip(
                        ui,
                        &format!("★{}", recognition_tier_text(a.stats.recognition_tier())),
                        GOLD,
                    );
                    ui.label(egui::RichText::new(format!("派遣對象：{}", a.name)).color(TEXT));
                }
                None => {
                    ui.label(egui::RichText::new("請先選擇要派遣的藝人").color(GOLD_DEEP));
                }
            },
        );
    });
    ui.add_space(4.0);

    if gigs.is_empty() {
        empty_state(
            ui,
            &widgets::ICON_STAR,
            "這一檔期沒有適合的案子，過兩週再來看看",
        );
        return;
    }

    widgets::card_grid(ui, gigs.len(), 2, 128.0, |ui, n, rect| {
        let gig = &gigs[n];
        let taken_by = week_plan.assignments.iter().find_map(|(i, p)| match p {
            PlannedActivity::Gig(g) if g.id == gig.id && Some(*i) != artist.map(|(a, _)| a) => {
                game.0.artists.get(*i).map(|a| a.name.clone())
            }
            _ => None,
        });
        let (icon, accent) = category_style(gig.category);
        let p = ui.painter().clone();
        p.rect_filled(rect, 0.0, NAVY_MID);
        // category stripe with icon
        let stripe = egui::Rect::from_min_size(rect.min, egui::vec2(52.0, rect.height()));
        p.rect_filled(stripe, 0.0, theme::shade(accent, 0.35));
        widgets::paint_icon(
            &p,
            egui::Rect::from_center_size(
                stripe.center() - egui::vec2(0.0, 8.0),
                egui::Vec2::splat(30.0),
            ),
            icon,
            accent,
            theme::mix(accent, Color32::WHITE, 0.5),
        );
        p.text(
            stripe.center() + egui::vec2(0.0, 18.0),
            egui::Align2::CENTER_CENTER,
            gig_category_text(gig.category),
            theme::font(FONT_SMALL),
            accent,
        );
        p.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.0, accent),
            egui::StrokeKind::Inside,
        );

        let body = egui::Rect::from_min_max(
            rect.min + egui::vec2(62.0, 8.0),
            rect.max - egui::vec2(10.0, 8.0),
        );
        widgets::inside(ui, body, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(&gig.name)
                        .font(theme::font(FONT_HEADING))
                        .color(Color32::WHITE),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    widgets::chip(
                        ui,
                        &format!(
                            "需★{}",
                            recognition_tier_text(gig.required_recognition_tier)
                        ),
                        GOLD,
                    );
                });
            });
            ui.horizontal(|ui| {
                widgets::chip(ui, &format!("工期{}週", gig.duration_weeks), FRAME_LIGHT);
                widgets::chip(ui, &format!("壓力+{}", gig.stress_cost), ROSE);
                widgets::chip(ui, &format!("知名度+{}", gig.recognition_reward), GOLD_DEEP);
            });
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("適合").color(TEXT_DIM));
                for (tag, _) in &gig.ideal_image_tags {
                    widgets::chip(ui, image_tag_text(*tag), tag_color(*tag));
                }
                // Expected outcome for the chosen artist (outfit and stress included).
                if let Some((idx, _)) = artist {
                    let outcome = GigOutcome::from_ratio(game.0.gig_ratio(idx, gig));
                    let col = match outcome {
                        GigOutcome::Great => GOLD,
                        GigOutcome::Success => TEAL,
                        GigOutcome::Mediocre => FRAME_LIGHT,
                        GigOutcome::Failure => ROSE,
                    };
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        widgets::chip(ui, &format!("預估：{}", outcome.label()), col);
                    });
                }
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                let pay = artist.map(|(_, a)| gig.calculate_pay(a.stats.popularity)).unwrap_or(gig.base_pay);
                widgets::icon(ui, &widgets::ICON_COIN, 16.0, GOLD_DEEP);
                ui.label(egui::RichText::new(widgets::money(pay)).font(theme::font(FONT_HEADING)).color(GOLD));
                if let Some((_, a)) = artist {
                    let cut = stardom_core::game::company_cut(pay, a.commission_rate);
                    ui.label(egui::RichText::new(format!("公司抽成 {}", widgets::money(cut))).color(TEXT_DIM));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let Some((idx, a)) = artist else {
                        widgets::game_button(ui, "未選擇藝人", NAVY_LIGHT, false);
                        return;
                    };
                    let planned_here = matches!(week_plan.get(idx), Some(PlannedActivity::Gig(g)) if g.id == gig.id);
                    if let Some(name) = &taken_by {
                        widgets::game_button(ui, &format!("{name}已接下"), NAVY_LIGHT, false);
                    } else if a.is_locked() {
                        widgets::game_button(ui, "通告進行中", NAVY_LIGHT, false);
                    } else if !gig.is_available(a.stats.recognition_tier()) {
                        widgets::game_button(ui, "知名度不足", NAVY_LIGHT, false);
                    } else if planned_here {
                        if widgets::game_button(ui, "◆ 已安排・取消", TEAL, true).clicked() {
                            week_plan.cancel(idx);
                        }
                    } else if widgets::game_button(ui, &format!("派{}接下", a.name), ROSE, true).clicked() {
                        week_plan.assign(idx, PlannedActivity::Gig(gig.clone()));
                    }
                });
            });
        });
    });
}

// ── Office + Outfits ──

/// Pixel building whose height grows with the office tier.
fn paint_office(painter: &egui::Painter, rect: egui::Rect, tier: OfficeTier) {
    widgets::paint_dither(
        painter,
        rect,
        Color32::from_rgb(0x1a, 0x16, 0x3a),
        Color32::from_rgb(0x2a, 0x1c, 0x48),
        3.0,
    );
    let floors = match tier {
        OfficeTier::Starter => 2,
        OfficeTier::Standard => 3,
        OfficeTier::Premium => 4,
        OfficeTier::Luxury => 5,
    };
    let floor_h = (rect.height() - 24.0) / 5.0;
    let w = rect.width() * (0.4 + floors as f32 * 0.08);
    let b = egui::Rect::from_min_max(
        egui::pos2(
            rect.center().x - w / 2.0,
            rect.bottom() - floors as f32 * floor_h - 6.0,
        ),
        egui::pos2(rect.center().x + w / 2.0, rect.bottom() - 6.0),
    );
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 6.0), rect.max),
        0.0,
        INK,
    );
    painter.rect_filled(b, 0.0, Color32::from_rgb(0x4a, 0x4e, 0x7a));
    painter.rect_filled(
        egui::Rect::from_min_size(b.min, egui::vec2(b.width(), 3.0)),
        0.0,
        FRAME_LIGHT,
    );
    for f in 0..floors {
        let y = b.top() + 8.0 + f as f32 * floor_h;
        let mut x = b.left() + 8.0;
        while x < b.right() - 12.0 {
            painter.rect_filled(
                egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(8.0, floor_h * 0.45)),
                0.0,
                GOLD,
            );
            x += 16.0;
        }
    }
    // door + sign
    painter.rect_filled(
        egui::Rect::from_center_size(
            egui::pos2(b.center().x, b.bottom() - 8.0),
            egui::vec2(12.0, 16.0),
        ),
        0.0,
        BROWN,
    );
    if tier >= OfficeTier::Premium {
        theme::diamond(painter, egui::pos2(b.center().x, b.top() - 8.0), 6.0, PINK);
    }
}

/// Office upgrade card (`office`) and/or outfit shop (`outfits`); `wearer` gets the equip buttons.
pub(crate) fn shop_panel(
    ui: &mut egui::Ui,
    game: &mut GameWorld,
    wearer: Option<usize>,
    office: bool,
    outfits: bool,
) {
    let office_tier = game.0.company.office_tier;
    let balance = game.0.company.balance;
    let office_upgrades = game.0.office_upgrades.clone();
    let outfit_catalog = game.0.outfit_catalog.clone();
    let owned_outfits = game.0.owned_outfits.clone();
    let wearer = wearer.and_then(|i| game.0.artists.get(i).cloned().map(|a| (i, a)));

    let mut pending_cmd: Option<GameCommand> = None;

    ui.horizontal_top(|ui| {
        // Office card
        if office {
            ui.vertical(|ui| {
                ui.set_width(230.0);
                theme::titled(ui, "辦公室", NAVY_MID, |ui| {
                    ui.set_width(206.0);
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(206.0, 120.0), egui::Sense::hover());
                    paint_office(ui.painter(), r, office_tier);
                    ui.label(
                        egui::RichText::new(format!(
                            "目前：{}辦公室",
                            office_tier_text(office_tier)
                        ))
                        .font(theme::font(FONT_HEADING))
                        .color(Color32::WHITE),
                    );
                    ui.add_space(4.0);
                    if let Some(next) = office::next_upgrade(office_tier, &office_upgrades) {
                        ui.label(
                            egui::RichText::new(format!(
                                "升級至「{}」",
                                office_tier_text(next.tier)
                            ))
                            .color(GOLD),
                        );
                        widgets::chip(ui, &format!("藝人名額 +{}", next.max_artists_bonus), MINT);
                        widgets::chip(
                            ui,
                            &format!("訓練費 -{}%", next.training_cost_discount_pct),
                            SKY,
                        );
                        ui.add_space(4.0);
                        let ok = office::can_afford(balance, next);
                        let label = if ok {
                            format!("升級 {}", widgets::money(next.cost.0))
                        } else {
                            format!("資金不足 {}", widgets::money(next.cost.0))
                        };
                        if widgets::game_button(ui, &label, ROSE, ok).clicked() {
                            pending_cmd = Some(GameCommand::UpgradeOffice);
                        }
                    } else {
                        ui.label(egui::RichText::new("★ 已達最高等級！").color(GOLD));
                    }
                    if office_tier > OfficeTier::Starter {
                        ui.add_space(4.0);
                        let refund = office::downgrade_refund(office_tier, &office_upgrades);
                        if widgets::game_button(
                            ui,
                            &format!("降級（退 {}）", widgets::money(refund.0)),
                            NAVY_LIGHT,
                            true,
                        )
                        .clicked()
                        {
                            pending_cmd = Some(GameCommand::DowngradeOffice);
                        }
                    }
                });
            });
        }
        // Outfit shop
        if outfits {
            ui.vertical(|ui| {
                let w = ui.available_width();
                theme::titled(ui, "服裝店", NAVY_MID, |ui| {
                    ui.set_width(w - 24.0);
                    if outfit_catalog.is_empty() {
                        ui.label("商店沒有服裝。");
                    }
                    widgets::card_grid(ui, outfit_catalog.len(), 2, 116.0, |ui, n, r| {
                        let outfit = &outfit_catalog[n];
                        let owned = owned_outfits.contains(&outfit.id);
                        let cloth = widgets::outfit_color(&outfit.name);
                        ui.painter().rect_filled(r, 0.0, NAVY);
                        ui.painter().rect_stroke(
                            r,
                            0.0,
                            egui::Stroke::new(1.0, if owned { MINT } else { FRAME_DARK }),
                            egui::StrokeKind::Inside,
                        );
                        widgets::inside(ui, r.shrink(6.0), |ui| {
                            ui.horizontal_top(|ui| {
                                // mannequin preview: selected artist (or a stand-in) wearing it
                                let name = wearer
                                    .as_ref()
                                    .map(|(_, a)| a.name.as_str())
                                    .unwrap_or("服裝模特");
                                widgets::portrait(ui, egui::vec2(60.0, 70.0), name, 0, Some(cloth));
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(&outfit.name).color(Color32::WHITE),
                                    );
                                    ui.label(
                                        egui::RichText::new(widgets::money(outfit.cost.0))
                                            .color(GOLD),
                                    );
                                    ui.horizontal_wrapped(|ui| {
                                        for (tag, val) in &outfit.image_modifiers {
                                            let c = if *val >= 0 {
                                                tag_color(*tag)
                                            } else {
                                                FRAME_LIGHT
                                            };
                                            widgets::chip(
                                                ui,
                                                &format!("{}{:+}", image_tag_text(*tag), val),
                                                c,
                                            );
                                        }
                                    });
                                });
                            });
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if owned {
                                    let wearing = wearer
                                        .as_ref()
                                        .is_some_and(|(_, a)| a.equipped_outfit == Some(outfit.id));
                                    if wearing {
                                        widgets::chip(ui, "◆ 穿戴中", MINT);
                                    } else if let Some((idx, a)) = &wearer {
                                        if widgets::game_button(
                                            ui,
                                            &format!("讓{}穿上", a.name),
                                            TEAL,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            pending_cmd = Some(GameCommand::EquipOutfit {
                                                artist_index: *idx,
                                                outfit_id: outfit.id,
                                            });
                                        }
                                    } else {
                                        widgets::chip(ui, "已擁有", MINT);
                                    }
                                } else {
                                    let ok = balance.0 >= outfit.cost.0;
                                    if widgets::game_button(ui, "購買", ROSE, ok).clicked() {
                                        pending_cmd = Some(GameCommand::PurchaseOutfit {
                                            outfit_id: outfit.id,
                                        });
                                    }
                                }
                            });
                        });
                    });
                });
            });
        }
    });

    if let Some(cmd) = pending_cmd {
        game.command(cmd);
    }
}

// ── Recruitment ──

/// Contract cards for the prospects at `indices` (indices into `GameState::prospects`).
pub(crate) fn recruit_panel(ui: &mut egui::Ui, game: &mut GameWorld, indices: &[usize]) {
    let prospects = game.0.prospects.clone();
    let total_weeks = game.0.calendar.total_weeks_elapsed;
    let artist_count = game.0.artists.len();
    let max_artists = game.0.company.max_artists as usize;

    ui.horizontal(|ui| {
        widgets::icon(ui, &widgets::ICON_HEART, 22.0, SKY);
        ui.label(
            egui::RichText::new("星探筆記")
                .font(theme::font(FONT_HEADING))
                .color(SKY),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            widgets::chip(
                ui,
                &format!("名額 {}/{}", artist_count, max_artists),
                if artist_count < max_artists {
                    MINT
                } else {
                    ROSE
                },
            );
        });
    });
    ui.add_space(4.0);

    if indices.is_empty() {
        empty_state(ui, &widgets::ICON_HEART, "今天這裡沒有遇到適合的人");
        return;
    }

    let mut pending_cmd: Option<GameCommand> = None;
    widgets::card_grid(ui, indices.len(), 3, 344.0, |ui, n, r| {
        let i = indices[n];
        let prospect = &prospects[i];
        let def = &prospect.definition;
        ui.painter().rect_filled(r, 0.0, NAVY_MID);
        ui.painter().rect_stroke(
            r,
            0.0,
            egui::Stroke::new(1.0, FRAME_LIGHT),
            egui::StrokeKind::Inside,
        );
        let w = r.width() - 16.0;
        widgets::inside(ui, r.shrink(8.0), |ui| {
            ui.vertical_centered(|ui| {
                widgets::portrait(ui, egui::vec2(110.0, 128.0), &def.name, 20, None);
                ui.label(
                    egui::RichText::new(&def.name)
                        .font(theme::font(FONT_HEADING))
                        .color(Color32::WHITE),
                );
                ui.label(egui::RichText::new(format!("{}歲", def.starting_age)).color(TEXT_DIM));
            });
            ui.add_space(4.0);
            let a = &def.base_attributes;
            widgets::meter(
                ui,
                "體能",
                a.stamina as f32,
                100.0,
                &a.stamina.to_string(),
                ROSE,
                w,
            );
            widgets::meter(
                ui,
                "智識",
                a.intellect as f32,
                100.0,
                &a.intellect.to_string(),
                SKY,
                w,
            );
            widgets::meter(
                ui,
                "共情",
                a.empathy as f32,
                100.0,
                &a.empathy.to_string(),
                MINT,
                w,
            );
            widgets::meter(
                ui,
                "魅力",
                a.charm as f32,
                100.0,
                &a.charm.to_string(),
                PINK,
                w,
            );

            // two strongest image tags
            let img = &def.image;
            let mut tags = [
                (ImageTag::Pure, img.pure),
                (ImageTag::Sexy, img.sexy),
                (ImageTag::Cool, img.cool),
                (ImageTag::Intellectual, img.intellectual),
                (ImageTag::Funny, img.funny),
                (ImageTag::Mysterious, img.mysterious),
            ];
            tags.sort_by_key(|(_, v)| -v);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("形象").color(TEXT_DIM));
                for (tag, _) in &tags[..2] {
                    widgets::chip(ui, image_tag_text(*tag), tag_color(*tag));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "抽成 {}%",
                            (prospect.base_commission * 100.0) as i32
                        ))
                        .color(GOLD),
                    );
                });
            });
            ui.add_space(4.0);
            ui.vertical_centered(|ui| {
                if prospect.is_locked(total_weeks) {
                    widgets::game_button(ui, "暫時無法接觸", NAVY_LIGHT, false);
                } else if artist_count >= max_artists {
                    widgets::game_button(ui, "名額已滿", NAVY_LIGHT, false);
                } else if widgets::game_button(ui, "♥ 簽約", ROSE, true).clicked() {
                    pending_cmd = Some(GameCommand::SignArtist {
                        prospect_index: i,
                        commission_adjustment: 0,
                    });
                }
            });
        });
    });

    if let Some(cmd) = pending_cmd {
        game.command(cmd);
    }
}
