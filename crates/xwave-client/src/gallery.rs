//! A turntable for looking at the models: `cargo run -p xwave-client -- gallery`.
use crate::{Game, models::Faction, view::Workshop};
use bevy::prelude::*;

#[derive(Component)]
pub struct Turntable;

pub fn setup(
    mut commands: Commands,
    game: Res<Game>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let floor = meshes.add(Plane3d::default().mesh().size(60.0, 60.0));
    let plinth = meshes.add(Cylinder::new(0.75, 0.1));
    let mut paint = |color| {
        materials.add(StandardMaterial {
            base_color: color,
            perceptual_roughness: 0.9,
            ..default()
        })
    };
    let salt = paint(Color::srgb(0.82, 0.69, 0.66));
    let teams = [0, 1].map(|owner| paint(Faction::of(owner).color()));
    commands.spawn((Mesh3d(floor), MeshMaterial3d(salt)));
    let mut workshop = Workshop::default();
    for owner in 0..2_u8 {
        for (i, kind) in game.world.rules.units.iter().enumerate() {
            let at = Vec3::new(
                i as f32 * 2.2 - 2.2 + f32::from(owner) * 0.9 - 0.45,
                0.0,
                f32::from(owner) * 2.3 - 1.0,
            );
            commands.spawn((
                Mesh3d(plinth.clone()),
                MeshMaterial3d(teams[usize::from(owner)].clone()),
                Transform::from_translation(at + Vec3::Y * 0.05),
            ));
            let mut unit = commands.spawn((
                Turntable,
                Transform::from_translation(at + Vec3::Y * 0.1)
                    .with_rotation(Quat::from_rotation_y(2.5)),
                Visibility::default(),
            ));
            workshop.spawn_parts(&mut unit, &kind.name, owner, &mut meshes, &mut materials);
        }
    }
    commands.spawn((
        Camera3d::default(),
        crate::camera::sky(),
        Transform::from_xyz(0.0, 3.4, 5.6).looking_at(Vec3::new(0.0, 0.45, 0.2), Vec3::Y),
    ));
}

pub fn spin(time: Res<Time>, mut tables: Query<&mut Transform, With<Turntable>>) {
    for mut transform in &mut tables {
        transform.rotate_y(time.delta_secs() * 0.5);
    }
}
