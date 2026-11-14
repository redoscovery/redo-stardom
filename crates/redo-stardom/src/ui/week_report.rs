use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use super::theme::{self, *};
use super::widgets;

#[derive(Clone, Debug)]
pub struct ReportEntry {
    pub artist_name: String,
    pub stress: i32,
    pub activity: String,
    pub stat_changes: Vec<(String, String)>,
}

#[derive(Resource)]
pub struct WeekReport {
    pub title: String,
    pub entries: Vec<ReportEntry>,
    pub total_income: i64,
    pub total_expenses: i64,
}

/// Seconds between each artist card appearing.
const REVEAL_STEP: f64 = 0.35;

/// Weekly settlement shown over a night-city backdrop; cards slide in one by one.
pub fn week_report_ui(
    mut contexts: EguiContexts,
    report: Option<Res<WeekReport>>,
    mut commands: Commands,
) {
    let Some(report) = report else {
        return;
    };
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };

    let now = ctx.input(|i| i.time);
    let opened_id = egui::Id::new("week_report_opened");
    // A freshly inserted report resets the reveal timer.
    if report.is_added() {
        ctx.data_mut(|d| d.insert_temp(opened_id, now));
    }
    let opened: f64 = ctx.data(|d| d.get_temp(opened_id)).unwrap_or(now);
    let elapsed = now - opened;
    let total_steps = report.entries.len() as f64 + 1.0;
    let finished = elapsed >= total_steps * REVEAL_STEP;
    if !finished {
        ctx.request_repaint();
    }

    // Backdrop: the city at night behind the report board
    let screen = ctx.content_rect();
    let bg = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Middle,
        egui::Id::new("report_bg"),
    ));
    widgets::paint_night_city(&bg, screen, now);
    ctx.request_repaint();

    let mut close = false;
    egui::Modal::new(egui::Id::new("week_report"))
        .backdrop_color(Color32::from_black_alpha(60))
        .frame(
            egui::Frame::new()
                .fill(WOOD)
                .stroke(egui::Stroke::new(3.0, WOOD_LIGHT))
                .inner_margin(egui::Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.set_width(460.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new(format!("— {} —", report.title))
                        .font(theme::font(FONT_BIG))
                        .color(GOLD),
                );
            });
            ui.add_space(8.0);

            for (n, entry) in report.entries.iter().enumerate() {
                let t = ((elapsed - n as f64 * REVEAL_STEP) / REVEAL_STEP).clamp(0.0, 1.0) as f32;
                if t <= 0.0 {
                    // reserve nothing yet; cards appear in sequence
                    continue;
                }
                let slide = (1.0 - t) * 30.0;
                ui.add_space(2.0);
                let resp = egui::Frame::new()
                    .fill(PAPER)
                    .stroke(egui::Stroke::new(2.0, PAPER_DARK))
                    .inner_margin(egui::Margin::same(8))
                    .outer_margin(egui::Margin {
                        left: slide as i8,
                        right: 0,
                        top: 0,
                        bottom: 0,
                    })
                    .multiply_with_opacity(t)
                    .show(ui, |ui| {
                        ui.set_width(440.0 - slide);
                        ui.horizontal_top(|ui| {
                            widgets::portrait(
                                ui,
                                egui::vec2(52.0, 60.0),
                                &entry.artist_name,
                                entry.stress,
                                None,
                            );
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(&entry.artist_name)
                                            .font(theme::font(FONT_HEADING))
                                            .color(PAPER_TEXT),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!("・{}", entry.activity))
                                            .color(BROWN),
                                    );
                                });
                                if entry.stat_changes.is_empty() {
                                    ui.label(egui::RichText::new("沒有明顯變化").color(BROWN));
                                }
                                ui.horizontal_wrapped(|ui| {
                                    for (stat, change) in &entry.stat_changes {
                                        let up = change.starts_with('+');
                                        // for stress, going up is bad news
                                        let good = if stat == "壓力" { !up } else { up };
                                        let (arrow, col) = match (up, good) {
                                            (true, true) => {
                                                ("▲", Color32::from_rgb(0x1f, 0x7a, 0x2a))
                                            }
                                            (true, false) => {
                                                ("▲", Color32::from_rgb(0xa8, 0x20, 0x20))
                                            }
                                            (false, true) => {
                                                ("▼", Color32::from_rgb(0x1f, 0x7a, 0x2a))
                                            }
                                            (false, false) => {
                                                ("▼", Color32::from_rgb(0xa8, 0x20, 0x20))
                                            }
                                        };
                                        ui.label(
                                            egui::RichText::new(format!("{stat}{arrow}{change}"))
                                                .color(col),
                                        );
                                        ui.add_space(4.0);
                                    }
                                });
                            });
                        });
                    });
                theme::diamond(ui.painter(), resp.response.rect.left_top(), 3.0, GOLD);
                theme::diamond(ui.painter(), resp.response.rect.right_top(), 3.0, GOLD);
            }

            // Totals count up once all cards are in
            let totals_t = ((elapsed - report.entries.len() as f64 * REVEAL_STEP) / REVEAL_STEP)
                .clamp(0.0, 1.0);
            let count = |v: i64| (v as f64 * totals_t) as i64;
            ui.add_space(10.0);
            let net = report.total_income - report.total_expenses;
            ui.horizontal(|ui| {
                widgets::icon(ui, &widgets::ICON_COIN, 18.0, GOLD_DEEP);
                ui.label(
                    egui::RichText::new(format!(
                        "收入 {}",
                        widgets::money(count(report.total_income))
                    ))
                    .color(SKIN),
                );
                ui.label(egui::RichText::new("｜").color(WOOD_LIGHT));
                ui.label(
                    egui::RichText::new(format!(
                        "支出 {}",
                        widgets::money(count(report.total_expenses))
                    ))
                    .color(SKIN),
                );
                ui.label(egui::RichText::new("｜").color(WOOD_LIGHT));
                let net_col = if net >= 0 { UP } else { DOWN };
                ui.label(
                    egui::RichText::new(format!("淨額 {}", widgets::money(count(net))))
                        .font(theme::font(FONT_HEADING))
                        .color(net_col),
                );
            });
            ui.add_space(10.0);
            ui.vertical_centered(|ui| {
                if widgets::game_button(ui, "  確定  ", WOOD_LIGHT, true).clicked() {
                    close = true;
                }
            });
        });

    let key = ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
    if key && !report.is_added() {
        if finished {
            close = true;
        } else {
            // skip the animation
            ctx.data_mut(|d| d.insert_temp(opened_id, now - total_steps * REVEAL_STEP));
        }
    }

    if close {
        commands.remove_resource::<WeekReport>();
    }
}
