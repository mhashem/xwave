//! The commander's camera: arrows or WASD to pan, wheel to zoom.
use crate::Game;
use bevy::{input::mouse::AccumulatedMouseScroll, prelude::*};

const PAN_SPEED: f32 = 14.0;
/// Direction from the point we look at towards the camera.
const OFFSET: Vec3 = Vec3::new(0.0, 1.0, 0.62);

#[derive(Component)]
pub struct Rig {
    focus: Vec3,
    distance: f32,
}

pub fn setup(mut commands: Commands, game: Res<Game>) {
    let map = &game.world.map;
    let focus = Vec3::new(map.width() as f32 / 2.0, 0.0, map.height() as f32 / 2.0);
    commands.spawn((Camera3d::default(), Rig { focus, distance: 17.0 }, Transform::default()));
    commands.spawn((
        DirectionalLight { illuminance: 9_000.0, shadow_maps_enabled: true, ..default() },
        Transform::from_xyz(-4.0, 9.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y),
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
    rig.distance = (rig.distance - scroll.delta.y.clamp(-3.0, 3.0)).clamp(7.0, 30.0);
    *transform = Transform::from_translation(rig.focus + OFFSET * rig.distance)
        .looking_at(rig.focus, Vec3::Y);
}
