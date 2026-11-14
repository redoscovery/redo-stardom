use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, EguiTextureHandle, egui};

use crate::game_bridge::GameWorld;
use crate::scene::{CurrentScene, Layouts};
use crate::states::AppState;

pub mod advance;
pub mod avg;
pub mod ceremony;
pub mod city_map;
pub mod display;
pub mod ending;
pub mod events;
pub mod main_menu;
pub mod minigame;
pub mod office;
pub mod panels;
pub mod profile;
pub mod theme;
pub mod transition;
pub mod week_plan;
pub mod week_report;
pub mod week_show;
pub mod widgets;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<week_plan::WeekPlan>()
            .init_resource::<office::OfficeWindow>()
            .init_resource::<avg::Dialogue>()
            .init_resource::<ending::EndingCard>()
            .init_resource::<ceremony::CeremonyClock>();

        // Main menu (only in MainMenu state)
        app.add_plugins(main_menu::MainMenuPlugin);
        app.add_systems(OnEnter(AppState::InGame), reset_session);
        app.add_systems(
            Update,
            (
                register_portraits,
                alias_stage_names,
                register_event_cgs,
                register_backdrops,
                minigame::register_minigame_art,
            ),
        );

        // InGame overlays on top of the pixel scene. Each system returns early
        // when its scene is not active; modals (events, week report) come last.
        app.add_systems(
            EguiPrimaryContextPass,
            (
                office::office_ui,
                city_map::city_map_ui,
                avg::avg_ui,
                ending::ending_ui,
                ceremony::ceremony_ui,
                events::events_ui,
                events::renewal_ui,
                minigame::minigame_ui,
                week_show::week_show_ui,
                week_report::week_report_ui,
                transition::transition_ui,
            )
                .chain()
                .run_if(in_state(AppState::InGame)),
        );
    }
}

/// Fresh UI state for a new game.
fn reset_session(
    mut scene: ResMut<CurrentScene>,
    mut plan: ResMut<week_plan::WeekPlan>,
    mut window: ResMut<office::OfficeWindow>,
    mut dialogue: ResMut<avg::Dialogue>,
    mut ending: ResMut<ending::EndingCard>,
) {
    *scene = CurrentScene::Office;
    *plan = default();
    *window = default();
    dialogue.reset();
    *ending = default();
}

/// Hand the painted portraits to egui once they have loaded, so windows can
/// show the same faces as the scenes.
/// Display name and its portrait image, waiting to finish loading.
type PendingPortrait = (String, Handle<Image>);

fn register_portraits(
    mut contexts: EguiContexts,
    layouts: Res<Layouts>,
    assets: Res<AssetServer>,
    images: Res<Assets<Image>>,
    // Strong handles keep the images loading/loaded between frames.
    mut pending: Local<Option<Vec<PendingPortrait>>>,
) {
    let list = pending.get_or_insert_with(|| {
        layouts
            .characters
            .0
            .iter()
            .map(|(name, slug)| {
                let path = format!("sprites/characters/{slug}-portrait.png");
                (name.clone(), assets.load(path))
            })
            .collect()
    });
    list.retain(|(name, handle)| {
        let Some(image) = images.get(handle) else {
            return true;
        };
        let size = egui::vec2(image.width() as f32, image.height() as f32);
        let texture = contexts.add_image(EguiTextureHandle::Strong(handle.clone()));
        widgets::register_portrait(name, texture, size);
        false
    });
}

/// Full-screen backgrounds drawn by egui screens (title, award night), under
/// `cg:` keys; a missing file leaves the painted stand-in in place.
fn register_backdrops(
    mut contexts: EguiContexts,
    assets: Res<AssetServer>,
    images: Res<Assets<Image>>,
    mut pending: Local<Option<Vec<PendingPortrait>>>,
) {
    let list = pending.get_or_insert_with(|| {
        widgets::BACKDROPS
            .iter()
            .map(|key| (key.to_string(), format!("sprites/backgrounds/{key}.png")))
            .filter(|(_, path)| std::path::Path::new("assets").join(path).exists())
            .map(|(key, path)| (key, assets.load(path)))
            .collect()
    });
    list.retain(|(key, handle)| {
        let Some(image) = images.get(handle) else {
            return true;
        };
        let size = egui::vec2(image.width() as f32, image.height() as f32);
        let texture = contexts.add_image(EguiTextureHandle::Strong(handle.clone()));
        widgets::register_cg(key, texture, size);
        false
    });
}

/// Artists signed under a stage name show their real-name portrait.
fn alias_stage_names(game: Option<Res<GameWorld>>) {
    let Some(game) = game else { return };
    for a in &game.0.artists {
        if a.name != a.real_name() {
            widgets::alias_portrait(&a.name, a.real_name());
        }
    }
}

/// Hand the event pictures named by the script catalog, and the weekly
/// activity scenes, to egui once loaded.
fn register_event_cgs(
    mut contexts: EguiContexts,
    game: Option<Res<GameWorld>>,
    catalogs: Option<Res<crate::data_loading::GameCatalogs>>,
    assets: Res<AssetServer>,
    images: Res<Assets<Image>>,
    mut pending: Local<Option<Vec<PendingPortrait>>>,
) {
    if pending.is_none() {
        let Some(game) = game else { return };
        let mut slugs: Vec<String> = game
            .0
            .script_catalog
            .iter()
            .filter_map(|s| s.cg.clone())
            .collect();
        slugs.extend(week_show::SCENES.iter().map(|s| s.to_string()));
        if let Some(c) = catalogs {
            slugs.extend(c.jobs.iter().filter_map(|j| j.scene.clone()));
        }
        slugs.sort();
        slugs.dedup();
        *pending = Some(
            slugs
                .into_iter()
                .map(|slug| {
                    let handle = assets.load(format!("sprites/events/{slug}.png"));
                    (slug, handle)
                })
                .collect(),
        );
    }
    let Some(list) = pending.as_mut() else { return };
    list.retain(|(slug, handle)| {
        let Some(image) = images.get(handle) else {
            return true;
        };
        let size = egui::vec2(image.width() as f32, image.height() as f32);
        let texture = contexts.add_image(EguiTextureHandle::Strong(handle.clone()));
        widgets::register_cg(slug, texture, size);
        false
    });
}
