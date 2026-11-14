//! Pixel-art scenes rendered with Bevy 2D sprites on a 512×384 canvas,
//! scaled 2× to the 1024×768 window. egui overlays (text, windows, dialogue)
//! are drawn on top by the `ui` module.

mod layout;

use bevy::prelude::*;
use bevy::sprite::Anchor;
use stardom_core::company::OfficeTier;
use stardom_core::location::LocationId;

use crate::game_bridge::GameWorld;
use crate::states::AppState;
use crate::ui::week_plan::{PlannedActivity, WeekPlan};

pub use layout::{Layouts, Rect4};

/// Canvas size in art pixels.
pub const CANVAS: Vec2 = Vec2::new(512.0, 384.0);
/// Screen points per art pixel.
pub const SCALE: f32 = 2.0;

/// Which place the player is looking at.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CurrentScene {
    #[default]
    Office,
    Map,
    Location(LocationId),
}

/// Portrait shown above the dialogue box (character slug), set by the dialogue UI.
#[derive(Resource, Default)]
pub struct PortraitState {
    pub slug: Option<String>,
    /// Darken the scene behind the portrait (office cut-scenes).
    pub dim: bool,
}

/// Secretary animation state, also read by the UI (talking while a hint is shown).
#[derive(Resource)]
pub struct Secretary {
    pub pose: SecretaryPose,
    timer: f32,
    frame: usize,
    pub talking: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SecretaryPose {
    Typing,
    Thinking,
    Smiling,
}

impl Default for Secretary {
    fn default() -> Self {
        Self {
            pose: SecretaryPose::Typing,
            timer: 3.0,
            frame: 0,
            talking: false,
        }
    }
}

/// Seated pose of an artist in the lounge (row in the seated sheet).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SeatPose {
    Idle = 0,
    Read = 1,
    Think = 2,
    Sleep = 3,
}

/// What an artist is doing this week, as shown in the lounge.
pub fn seat_pose(game: &GameWorld, plan: &WeekPlan, idx: usize) -> Option<SeatPose> {
    let artist = game.0.artists.get(idx)?;
    if artist.is_locked() {
        return None;
    }
    match plan.get(idx) {
        Some(PlannedActivity::Job(_))
        | Some(PlannedActivity::Gig(_))
        | Some(PlannedActivity::PhotoShoot(_))
        | Some(PlannedActivity::Trip(_)) => None,
        _ if artist.stats.stress >= 70 => Some(SeatPose::Think),
        Some(PlannedActivity::Training(_)) => Some(SeatPose::Read),
        Some(PlannedActivity::Rest) => Some(SeatPose::Sleep),
        None => Some(SeatPose::Idle),
    }
}

#[derive(Component, Clone, Copy)]
struct SceneEntity;

#[derive(Component)]
struct Seat(usize);

#[derive(Component)]
struct StickyNote(usize);

#[derive(Component)]
struct Magnet(usize);

#[derive(Component)]
struct Trophy(usize);

#[derive(Component)]
struct SecretarySprite;

#[derive(Component)]
struct PortraitSprite;

#[derive(Component)]
struct DimOverlay;

/// Convert a canvas position (top-left origin, y down) to world space.
pub fn canvas_to_world(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x - CANVAS.x / 2.0, CANVAS.y / 2.0 - y, z)
}

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Layouts::load())
            .init_resource::<CurrentScene>()
            .init_resource::<PortraitState>()
            .init_resource::<Secretary>()
            .add_systems(OnEnter(AppState::InGame), spawn_persistent)
            .add_systems(OnExit(AppState::InGame), despawn_all)
            .add_systems(
                Update,
                (
                    sync_scene,
                    animate_seats,
                    animate_secretary,
                    update_board,
                    update_portrait,
                )
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

fn top_left(image: Handle<Image>, x: f32, y: f32, z: f32) -> (Sprite, Anchor, Transform) {
    (
        Sprite::from_image(image),
        Anchor::TOP_LEFT,
        Transform::from_translation(canvas_to_world(x, y, z)),
    )
}

fn spawn_persistent(mut commands: Commands, mut portrait: ResMut<PortraitState>) {
    *portrait = PortraitState::default();
    commands.spawn((
        SceneEntity,
        PortraitSprite,
        Sprite::default(),
        Anchor::BOTTOM_CENTER,
        Transform::from_translation(canvas_to_world(CANVAS.x / 2.0, CANVAS.y - 70.0, 50.0)),
        Visibility::Hidden,
    ));
    commands.spawn((
        SceneEntity,
        DimOverlay,
        Sprite::from_color(Color::srgba(0.05, 0.04, 0.12, 0.45), CANVAS),
        Anchor::TOP_LEFT,
        Transform::from_translation(canvas_to_world(0.0, 0.0, 40.0)),
        Visibility::Hidden,
    ));
}

fn despawn_all(mut commands: Commands, q: Query<Entity, With<SceneEntity>>) {
    for e in &q {
        commands.entity(e).despawn();
    }
}

#[derive(Component, Clone, Copy)]
struct SceneContent;

/// Rebuild the scene sprites when the scene or the office tier changes.
#[allow(clippy::too_many_arguments)]
fn sync_scene(
    mut commands: Commands,
    scene: Res<CurrentScene>,
    game: Option<Res<GameWorld>>,
    layouts: Res<Layouts>,
    assets: Res<AssetServer>,
    mut atlases: ResMut<Assets<TextureAtlasLayout>>,
    mut images: ResMut<Assets<Image>>,
    content: Query<Entity, With<SceneContent>>,
    mut last: Local<Option<(CurrentScene, OfficeTier)>>,
) {
    let Some(game) = game else { return };
    let tier = game.0.company.office_tier;
    if *last == Some((*scene, tier)) && !content.is_empty() {
        return;
    }
    *last = Some((*scene, tier));
    for e in &content {
        commands.entity(e).despawn();
    }

    let tag = (SceneEntity, SceneContent);
    match *scene {
        CurrentScene::Office => {
            let office = &layouts.office;
            let t = office.tier(tier);
            commands.spawn((tag, top_left(assets.load(&t.background), 0.0, 0.0, 0.0)));
            // Desk props
            commands.spawn((
                tag,
                top_left(
                    assets.load("sprites/ui/prop-calendar.png"),
                    office.calendar.x,
                    office.calendar.y,
                    20.0,
                ),
            ));
            commands.spawn((
                tag,
                top_left(
                    assets.load("sprites/ui/prop-ledger.png"),
                    office.ledger.x,
                    office.ledger.y,
                    20.0,
                ),
            ));
            commands.spawn((
                tag,
                top_left(assets.load(&t.keys), office.keys.x, office.keys.y, 20.0),
            ));
            // Secretary
            let cell = UVec2::new(office.secretary_cell.0, office.secretary_cell.1);
            let layout = atlases.add(TextureAtlasLayout::from_grid(cell, 4, 2, None, None));
            commands.spawn((
                tag,
                SecretarySprite,
                Sprite::from_atlas_image(
                    assets.load("sprites/characters/secretary-sheet.png"),
                    TextureAtlas { layout, index: 0 },
                ),
                Anchor::BOTTOM_CENTER,
                Transform::from_translation(canvas_to_world(
                    office.secretary.0,
                    office.secretary.1,
                    15.0,
                )),
            ));
            // Lounge seats (artists are attached at runtime by `animate_seats`)
            let cell = UVec2::new(office.seated_cell.0, office.seated_cell.1);
            let seat_layout = atlases.add(TextureAtlasLayout::from_grid(cell, 2, 4, None, None));
            for (i, (x, y)) in t.seats.iter().enumerate() {
                commands.spawn((
                    tag,
                    Seat(i),
                    Sprite {
                        texture_atlas: Some(TextureAtlas {
                            layout: seat_layout.clone(),
                            index: 0,
                        }),
                        ..default()
                    },
                    Anchor::BOTTOM_CENTER,
                    Transform::from_translation(canvas_to_world(*x, *y, 5.0)),
                    Visibility::Hidden,
                ));
                commands.spawn((
                    tag,
                    StickyNote(i),
                    Sprite::from_color(Color::srgb(1.0, 0.86, 0.3), Vec2::new(7.0, 6.0)),
                    Anchor::CENTER,
                    Transform::from_translation(canvas_to_world(*x, *y - 9.0, 6.0)),
                    Visibility::Hidden,
                ));
            }
            // Glass tint over the lounge window
            let w = t.window;
            commands.spawn((
                tag,
                Sprite::from_color(Color::srgba(0.75, 0.9, 1.0, 0.12), Vec2::new(w.w, w.h)),
                Anchor::TOP_LEFT,
                Transform::from_translation(canvas_to_world(w.x, w.y, 7.0)),
            ));
            // Whiteboard magnets, one per artist row
            for (i, r) in t.whiteboard_rows.iter().enumerate() {
                commands.spawn((
                    tag,
                    Magnet(i),
                    Sprite::from_color(Color::WHITE, Vec2::new(r.w, r.h)),
                    Anchor::TOP_LEFT,
                    Transform::from_translation(canvas_to_world(r.x, r.y, 8.0)),
                    Visibility::Hidden,
                ));
            }
            // Trophies
            let trophy = images.add(trophy_image());
            for (i, (x, y)) in t.trophy_slots.iter().enumerate() {
                commands.spawn((
                    tag,
                    Trophy(i),
                    Sprite::from_image(trophy.clone()),
                    Anchor::BOTTOM_CENTER,
                    Transform::from_translation(canvas_to_world(*x, *y, 8.0)),
                    Visibility::Hidden,
                ));
            }
        }
        CurrentScene::Map => {
            commands.spawn((
                tag,
                top_left(assets.load(&layouts.map.background), 0.0, 0.0, 0.0),
            ));
        }
        CurrentScene::Location(id) => {
            if let Some(loc) = game.0.location_catalog.iter().find(|l| l.id == id) {
                let path = format!("sprites/backgrounds/location-{}.png", loc.slug);
                commands.spawn((tag, top_left(assets.load(path), 0.0, 0.0, 0.0)));
            }
        }
    }
}

/// A tiny gold cup drawn in code (8×10).
fn trophy_image() -> Image {
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    const ART: [&str; 10] = [
        "#oooooo#", "oyyyyyyo", "oyYyyyyo", ".oyyyyo.", "..oyyo..", "...oo...", "...yo...",
        "..oyyo..", ".oooooo.", ".oBBBBo.",
    ];
    let mut data = Vec::with_capacity(8 * 10 * 4);
    for row in ART {
        for ch in row.chars() {
            let px: [u8; 4] = match ch {
                'o' => [0x6a, 0x40, 0x10, 255],
                'y' => [0xff, 0xc8, 0x3a, 255],
                'Y' => [0xff, 0xf3, 0xb0, 255],
                'B' => [0x7a, 0x4a, 0x2a, 255],
                '#' => [0x6a, 0x40, 0x10, 255],
                _ => [0, 0, 0, 0],
            };
            data.extend_from_slice(&px);
        }
    }
    Image::new(
        Extent3d {
            width: 8,
            height: 10,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn animate_seats(
    time: Res<Time>,
    game: Option<Res<GameWorld>>,
    plan: Res<WeekPlan>,
    layouts: Res<Layouts>,
    assets: Res<AssetServer>,
    mut seats: Query<(&Seat, &mut Sprite, &mut Visibility), Without<StickyNote>>,
    mut notes: Query<(&StickyNote, &mut Visibility), Without<Seat>>,
) {
    let Some(game) = game else { return };
    let t = time.elapsed_secs();
    for (seat, mut sprite, mut vis) in &mut seats {
        let idx = seat.0;
        let slug = game
            .0
            .artists
            .get(idx)
            .and_then(|a| layouts.characters.slug(a.real_name()));
        match (seat_pose(&game, &plan, idx), slug) {
            (Some(pose), Some(slug)) => {
                let path = format!("sprites/characters/{slug}-seated.png");
                let handle: Handle<Image> = assets.load(path);
                if sprite.image != handle {
                    sprite.image = handle;
                }
                // Each seat blinks/breathes on its own rhythm.
                let period = if pose == SeatPose::Idle { 2.6 } else { 0.9 };
                let phase = (t + idx as f32 * 0.7) % period;
                let frame = if pose == SeatPose::Idle {
                    usize::from(phase > period - 0.18)
                } else {
                    usize::from(phase > period / 2.0)
                };
                if let Some(atlas) = sprite.texture_atlas.as_mut() {
                    atlas.index = pose as usize * 2 + frame;
                }
                *vis = Visibility::Inherited;
            }
            _ => *vis = Visibility::Hidden,
        }
    }
    for (note, mut vis) in &mut notes {
        let away =
            game.0.artists.get(note.0).is_some() && seat_pose(&game, &plan, note.0).is_none();
        *vis = if away {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

fn animate_secretary(
    time: Res<Time>,
    mut sec: ResMut<Secretary>,
    mut q: Query<&mut Sprite, With<SecretarySprite>>,
) {
    let dt = time.delta_secs();
    sec.timer -= dt;
    let t = time.elapsed_secs();
    if sec.timer <= 0.0 {
        // Pseudo-random from elapsed time; good enough for idle behaviour.
        let roll = ((t * 7919.0).sin() * 0.5 + 0.5).fract();
        let (next, dur) = match sec.pose {
            SecretaryPose::Smiling => {
                if roll < 0.65 {
                    (SecretaryPose::Typing, 4.0 + roll * 5.0)
                } else {
                    (SecretaryPose::Thinking, 2.5 + roll * 2.0)
                }
            }
            _ if roll < 0.3 => (SecretaryPose::Smiling, 1.4),
            SecretaryPose::Typing => (SecretaryPose::Thinking, 2.0 + roll * 3.0),
            SecretaryPose::Thinking => (SecretaryPose::Typing, 4.0 + roll * 4.0),
        };
        sec.pose = next;
        sec.timer = dur;
    }
    sec.frame = ((t * if sec.talking { 5.0 } else { 3.0 }) as usize) % 2;
    let index = if sec.talking {
        5 + sec.frame
    } else {
        match sec.pose {
            SecretaryPose::Typing => sec.frame,
            SecretaryPose::Thinking => 2 + ((t * 0.8) as usize % 2),
            SecretaryPose::Smiling => 4,
        }
    };
    for mut sprite in &mut q {
        if let Some(atlas) = sprite.texture_atlas.as_mut() {
            atlas.index = index;
        }
    }
}

/// Whiteboard magnets reflect this week's plan; trophies reflect awards won.
fn update_board(
    game: Option<Res<GameWorld>>,
    plan: Res<WeekPlan>,
    mut magnets: Query<(&Magnet, &mut Sprite, &mut Visibility), Without<Trophy>>,
    mut trophies: Query<(&Trophy, &mut Visibility), Without<Magnet>>,
) {
    let Some(game) = game else { return };
    for (m, mut sprite, mut vis) in &mut magnets {
        let Some(artist) = game.0.artists.get(m.0) else {
            *vis = Visibility::Hidden;
            continue;
        };
        let color = if artist.is_locked() {
            Color::srgb(1.0, 0.75, 0.25)
        } else {
            match plan.get(m.0) {
                Some(PlannedActivity::Training(_)) => Color::srgb(0.9, 0.35, 0.4),
                Some(PlannedActivity::Job(_)) => Color::srgb(0.95, 0.75, 0.2),
                Some(PlannedActivity::Gig(_)) => Color::srgb(1.0, 0.6, 0.75),
                Some(PlannedActivity::Rest) => Color::srgb(0.45, 0.65, 0.95),
                Some(PlannedActivity::PhotoShoot(_)) => Color::srgb(0.75, 0.55, 0.95),
                Some(PlannedActivity::Trip(_)) => Color::srgb(0.4, 0.85, 0.6),
                None => Color::srgb(0.75, 0.75, 0.78),
            }
        };
        sprite.color = color;
        *vis = Visibility::Inherited;
    }
    let won = game.0.awards_won.len();
    for (t, mut vis) in &mut trophies {
        *vis = if t.0 < won {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

type PortraitQuery<'w, 's> = Query<
    'w,
    's,
    (&'static mut Sprite, &'static mut Visibility),
    (With<PortraitSprite>, Without<DimOverlay>),
>;

fn update_portrait(
    state: Res<PortraitState>,
    assets: Res<AssetServer>,
    mut portrait: PortraitQuery,
    mut dim: Query<&mut Visibility, (With<DimOverlay>, Without<PortraitSprite>)>,
) {
    for (mut sprite, mut vis) in &mut portrait {
        match &state.slug {
            Some(slug) => {
                let handle: Handle<Image> =
                    assets.load(format!("sprites/characters/{slug}-portrait.png"));
                if sprite.image != handle {
                    sprite.image = handle;
                }
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
    }
    for mut vis in &mut dim {
        *vis = if state.dim {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}
