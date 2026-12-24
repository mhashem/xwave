//! The commander's camera and the evening light.
//! Arrows or WASD pan, the mouse wheel zooms.
use crate::{Game, LOCAL_PLAYER, view::to_world};
use bevy::{
    core_pipeline::tonemapping::Tonemapping, input::mouse::AccumulatedMouseScroll,
    light::CascadeShadowConfigBuilder, post_process::bloom::Bloom, prelude::*,
};

pub const HORIZON: Color = Color::srgb(0.62, 0.42, 0.48);
const PAN_SPEED: f32 = 14.0;
/// Direction from the point we look at towards the camera.
const OFFSET: Vec3 = Vec3::new(0.0, 0.8, 0.66);

#[derive(Component)]
pub struct Rig {
    focus: Vec3,
    distance: f32,
}

/// Haze, glow and colour response, shared by the match and the gallery.
pub fn sky() -> impl Bundle {
    (
        Tonemapping::TonyMcMapface,
        Bloom::NATURAL,
        DistanceFog {
            color: HORIZON,
            falloff: FogFalloff::Linear { start: 26.0, end: 60.0 },
            ..default()
        },
    )
}

pub fn light(mut commands: Commands) {
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.72, 0.68, 1.0),
        brightness: 330.0,
        ..default()
    });
    // A low sun, for long shadows across the salt.
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.86, 0.70),
            illuminance: 10_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder { maximum_distance: 45.0, ..default() }.build(),
        Transform::from_xyz(-6.0, 6.5, 3.5).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

pub fn setup(mut commands: Commands, game: Res<Game>) {
    // Start above the player's own units.
    let mine: Vec<Vec3> = game
        .world
        .units()
        .filter(|(_, u)| u.owner == LOCAL_PLAYER)
        .map(|(_, u)| to_world(u.pos))
        .collect();
    let focus = mine.iter().sum::<Vec3>() / mine.len().max(1) as f32 + Vec3::new(4.0, 0.0, 1.5);
    commands.spawn((
        Camera3d::default(),
        sky(),
        Rig { focus, distance: 13.0 },
        Transform::default(),
    ));
}

pub fn control(
    keys: Res<ButtonInput<KeyCode>>,
    scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
    game: Res<Game>,
    camera: Single<(&mut Rig, &mut Transform)>,
) {
    let (mut rig, mut transform) = camera.into_inner();
    let axis = |plus: [KeyCode; 2], minus: [KeyCode; 2]| {
        f32::from(keys.any_pressed(plus)) - f32::from(keys.any_pressed(minus))
    };
    let pan = Vec3::new(
        axis([KeyCode::ArrowRight, KeyCode::KeyD], [KeyCode::ArrowLeft, KeyCode::KeyA]),
        0.0,
        axis([KeyCode::ArrowDown, KeyCode::KeyS], [KeyCode::ArrowUp, KeyCode::KeyW]),
    );
    let limit = Vec3::new(game.world.map.width() as f32, 0.0, game.world.map.height() as f32);
    rig.focus = (rig.focus + pan * PAN_SPEED * time.delta_secs()).clamp(Vec3::ZERO, limit);
    rig.distance = (rig.distance - scroll.delta.y.clamp(-3.0, 3.0)).clamp(5.0, 26.0);
    *transform = Transform::from_translation(rig.focus + OFFSET * rig.distance)
        .looking_at(rig.focus, Vec3::Y);
}
