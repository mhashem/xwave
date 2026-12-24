//! Shows the match: terrain, units, shots, health bars.
//! Everything is built from simple shapes until we have real models.
use crate::{Game, Selection};
use bevy::prelude::*;
use std::collections::HashMap;
use xwave_logic::{Event, Pos, Terrain, UNIT, UnitId};

const TEAM_COLORS: [Color; 2] = [Color::srgb(0.10, 0.62, 0.60), Color::srgb(0.90, 0.36, 0.26)];
const SHOT_SECONDS: f32 = 0.12;

/// A unit on screen. It glides between the last two ticks, so movement looks
/// smooth even when the screen refreshes faster than the simulation.
#[derive(Component)]
pub struct UnitView {
    id: UnitId,
    from: Vec3,
    to: Vec3,
}

#[derive(Component)]
pub struct Shot {
    from: Vec3,
    to: Vec3,
    left: f32,
}

/// Map position to 3D position: the map's y axis is the world's z axis.
pub fn to_world(pos: Pos) -> Vec3 {
    Vec3::new(pos.x as f32, 0.0, pos.y as f32) / UNIT as f32
}

pub fn setup(
    mut commands: Commands,
    game: Res<Game>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut paint = |color: Color| {
        materials.add(StandardMaterial {
            base_color: color,
            perceptual_roughness: 0.9,
            ..default()
        })
    };
    let tile = meshes.add(Cuboid::new(1.0, 0.2, 1.0));
    let rock = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let salt = [paint(Color::srgb(0.80, 0.74, 0.70)), paint(Color::srgb(0.77, 0.71, 0.67))];
    let (basalt, brine) =
        (paint(Color::srgb(0.27, 0.23, 0.33)), paint(Color::srgb(0.52, 0.30, 0.46)));
    for (cell, terrain) in game.world.map.cells() {
        let center = to_world(Pos::center_of(cell));
        let (mesh, material, y) = match terrain {
            Terrain::Ground => (&tile, &salt[((cell.x + cell.y) % 2) as usize], -0.1),
            Terrain::Water => (&tile, &brine, -0.2),
            Terrain::Rock => (&rock, &basalt, 0.1 + ((cell.x * 7 + cell.y * 5) % 4) as f32 * 0.1),
        };
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(center.with_y(y)),
        ));
    }

    // Each unit type is a list of parts: shape, offset, painted in team colour?
    let skimmer = [
        (meshes.add(Capsule3d::new(0.16, 0.5)), Vec3::new(0.0, 0.32, 0.0), true),
        (meshes.add(Cuboid::new(0.8, 0.05, 0.22)), Vec3::new(0.0, 0.3, 0.12), false),
    ];
    let crawler = [
        (meshes.add(Cylinder::new(0.42, 0.3)), Vec3::new(0.0, 0.2, 0.0), false),
        (meshes.add(Sphere::new(0.28)), Vec3::new(0.0, 0.4, 0.0), true),
        (meshes.add(Cuboid::new(0.12, 0.12, 0.6)), Vec3::new(0.0, 0.45, -0.4), false),
    ];
    let teams = TEAM_COLORS.map(&mut paint);
    let metal = paint(Color::srgb(0.22, 0.23, 0.28));
    for (id, unit) in game.world.units() {
        let at = to_world(unit.pos);
        let scout = game.world.type_of(unit).name == "Dustrunner";
        let parts = if scout { &skimmer[..] } else { &crawler[..] };
        commands
            .spawn((
                UnitView { id, from: at, to: at },
                Transform::from_translation(at),
                Visibility::default(),
            ))
            .with_children(|parent| {
                for (mesh, offset, team) in parts {
                    let material = if *team { &teams[usize::from(unit.owner)] } else { &metal };
                    let mut transform = Transform::from_translation(*offset);
                    if scout && *team {
                        transform.rotate_x(std::f32::consts::FRAC_PI_2); // lay the hull flat
                    }
                    parent.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(material.clone()),
                        transform,
                    ));
                }
            });
    }
}

/// Advances the match one tick and records what changed.
pub fn tick(
    mut commands: Commands,
    mut game: ResMut<Game>,
    mut selection: ResMut<Selection>,
    mut views: Query<(Entity, &mut UnitView)>,
    mut window: Single<&mut Window>,
) {
    let orders = std::mem::take(&mut game.orders);
    for event in game.world.step(&orders) {
        if let Event::Fired { from, to } = event {
            let lift = Vec3::Y * 0.45;
            commands.spawn(Shot {
                from: to_world(from) + lift,
                to: to_world(to) + lift,
                left: SHOT_SECONDS,
            });
        }
    }
    for (entity, mut view) in &mut views {
        match game.world.unit(view.id) {
            Some(unit) => {
                view.from = view.to;
                view.to = to_world(unit.pos);
            }
            None => commands.entity(entity).despawn(),
        }
    }
    selection.0.retain(|&id| game.world.unit(id).is_some());
    if let Some(winner) = game.world.winner() {
        let title = if winner == crate::LOCAL_PLAYER { "XWave: victory" } else { "XWave: defeat" };
        if window.title != title {
            window.title = title.into();
        }
    }
}

pub fn place_units(time: Res<Time<Fixed>>, mut views: Query<(&UnitView, &mut Transform)>) {
    for (view, mut transform) in &mut views {
        transform.translation = view.from.lerp(view.to, time.overstep_fraction());
        if let Ok(direction) = Dir3::new(view.to - view.from) {
            transform.look_to(direction, Vec3::Y);
        }
    }
}

pub fn draw_overlays(
    mut commands: Commands,
    mut gizmos: Gizmos,
    time: Res<Time>,
    game: Res<Game>,
    selection: Res<Selection>,
    views: Query<(&UnitView, &Transform)>,
    mut shots: Query<(Entity, &mut Shot)>,
) {
    let positions: HashMap<UnitId, Vec3> =
        views.iter().map(|(v, t)| (v.id, t.translation)).collect();
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    for (id, unit) in game.world.units() {
        let Some(&at) = positions.get(&id) else { continue };
        if selection.0.contains(&id) {
            gizmos.circle(Isometry3d::new(at + Vec3::Y * 0.04, flat), 0.55, Color::WHITE);
        }
        let full = game.world.type_of(unit).health;
        if unit.health < full || selection.0.contains(&id) {
            let left = at + Vec3::new(-0.45, 1.0, 0.0);
            let fill = 0.9 * unit.health as f32 / full as f32;
            let color = TEAM_COLORS[usize::from(unit.owner)];
            // Two segments side by side: overlapping lines would hide each other.
            let split = left + Vec3::X * fill;
            gizmos.line(left, split, color);
            gizmos.line(split, left + Vec3::X * 0.9, Color::BLACK);
        }
    }
    for (entity, mut shot) in &mut shots {
        gizmos.line(shot.from, shot.to, Color::srgb(1.0, 0.95, 0.6));
        shot.left -= time.delta_secs();
        if shot.left <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}
