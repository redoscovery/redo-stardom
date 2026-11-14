use bevy::prelude::*;
use bevy::window::WindowResolution;
use bevy_egui::{EguiContexts, EguiPlugin};

mod audio;
mod bgm;
mod data_loading;
mod dev_capture;
mod game_bridge;
mod glyphs;
mod practice;
mod prefs;
mod scene;
mod states;
mod ui;

use states::AppState;

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(ImagePlugin::default_nearest())
                // Data is loaded relative to the cwd (repo root); keep assets consistent.
                .set(AssetPlugin {
                    file_path: std::env::current_dir()
                        .map(|d| d.join("assets").to_string_lossy().into_owned())
                        .unwrap_or_else(|_| "assets".to_string()),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "REDÓ Stardom".to_string(),
                        resolution: WindowResolution::new(1024, 768),
                        resizable: false,
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins(EguiPlugin::default())
        .insert_resource(prefs::Preferences::load())
        .init_state::<AppState>()
        .add_plugins(scene::ScenePlugin)
        .add_plugins(ui::UiPlugin)
        .add_plugins(dev_capture::DevCapturePlugin)
        .add_plugins(practice::PracticePlugin)
        .add_systems(Startup, (setup_camera, audio::load_sfx, bgm::scan_bgm))
        .add_systems(
            Update,
            bgm::play_bgm.run_if(resource_exists::<bgm::BgmPlayer>),
        )
        .add_systems(bevy_egui::EguiPrimaryContextPass, audio::play_sfx)
        .add_systems(
            Update,
            configure_egui_fonts.run_if(resource_exists::<FontsNotConfigured>),
        )
        .init_resource::<FontsNotConfigured>()
        .run();
}

#[derive(Resource, Default)]
struct FontsNotConfigured;

fn setup_camera(mut commands: Commands) {
    // 512×384 pixel canvas shown at 2× in the 1024×768 window.
    commands.spawn((
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            scale: 1.0 / scene::SCALE,
            ..OrthographicProjection::default_2d()
        }),
    ));
}

fn configure_egui_fonts(mut contexts: EguiContexts, mut commands: Commands) {
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };

    let font_data = include_bytes!("../../../assets/fonts/fusion-pixel-12px-zh_hant.otf");

    let mut fonts = bevy_egui::egui::FontDefinitions::default();
    fonts.font_data.insert(
        "FusionPixel".to_string(),
        bevy_egui::egui::FontData::from_static(font_data).into(),
    );

    fonts
        .families
        .entry(bevy_egui::egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "FusionPixel".to_string());
    fonts
        .families
        .entry(bevy_egui::egui::FontFamily::Monospace)
        .or_default()
        .insert(0, "FusionPixel".to_string());

    ctx.set_fonts(fonts);
    ui::theme::apply_style(ctx);
    commands.remove_resource::<FontsNotConfigured>();
}
