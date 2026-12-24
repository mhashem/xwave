//! Puts the units of the match on screen and animates them.
use crate::{
    Game, Selection,
    effects::{self, Kit},
    models::{self, Faction, Joint, Look},
};
use bevy::prelude::*;
use std::collections::HashMap;
use xwave_logic::{Event, Pos, UNIT, UnitId};

/// How long a turret keeps aiming after a shot.
const AIM_SECONDS: f32 = 1.8;

/// A unit on screen. It glides between the last two ticks, so movement looks
/// smooth even when the screen refreshes faster than the simulation.
#[derive(Component)]
pub struct UnitView {
    id: UnitId,
    look: Look,
    from: Vec3,
    to: Vec3,
    /// Distance walked so far, which drives the legs and the dust.
    walked: f32,
    aim: Option<Vec3>,
    aim_left: f32,
    /// Counts down once the unit is destroyed, until the shot lands.
    dying: Option<f32>,
}

/// A moving part of a unit. Its parent is the entity with the [`UnitView`].
#[derive(Component)]
pub struct JointView {
    joint: Joint,
}

/// Map position to 3D position: the map's y axis is the world's z axis.
pub fn to_world(pos: Pos) -> Vec3 {
    Vec3::new(pos.x as f32, 0.0, pos.y as f32) / UNIT as f32
}

/// A model part that is already on the graphics card, with its pivot.
type ReadyPart = (Handle<Mesh>, Handle<StandardMaterial>, Joint, Vec3);

/// Builds models once and hands out copies.
#[derive(Default)]
pub struct Workshop {
    paint: Option<Handle<StandardMaterial>>,
    ready: HashMap<(String, u8), Vec<ReadyPart>>,
}

impl Workshop {
    pub fn spawn_parts(
        &mut self,
        parent: &mut EntityCommands,
        name: &str,
        owner: u8,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) {
        let paint = self.paint.get_or_insert_with(|| {
            materials.add(StandardMaterial { perceptual_roughness: 0.62, ..default() })
        });
        let parts = self.ready.entry((name.into(), owner)).or_insert_with(|| {
            let side = Faction::of(owner);
            let glow = materials.add(StandardMaterial {
                base_color: Color::BLACK,
                emissive: side.glow(),
                ..default()
            });
            (models::look(name).build)(side)
                .into_iter()
                .map(|part| {
                    let material = if part.glows { glow.clone() } else { paint.clone() };
                    (meshes.add(part.shape.build()), material, part.joint, part.pivot)
                })
                .collect()
        });
        parent.with_children(|parent| {
            for (mesh, material, joint, pivot) in parts {
                parent.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_translation(*pivot),
                    JointView { joint: *joint },
                ));
            }
        });
    }
}

pub fn setup(
    mut commands: Commands,
    game: Res<Game>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut workshop = Workshop::default();
    let middle =
        Vec3::new(game.world.map.width() as f32, 0.0, game.world.map.height() as f32) / 2.0;
    for (id, unit) in game.world.units() {
        let at = to_world(unit.pos);
        let name = &game.world.type_of(unit).name;
        let view = UnitView {
            id,
            look: models::look(name),
            from: at,
            to: at,
            walked: id as f32, // so legs do not all swing together
            aim: None,
            aim_left: 0.0,
            dying: None,
        };
        let facing = Transform::from_translation(at).looking_at(middle.with_z(at.z), Vec3::Y);
        let mut entity = commands.spawn((view, facing, Visibility::default()));
        workshop.spawn_parts(&mut entity, name, unit.owner, &mut meshes, &mut materials);
    }
}

/// Advances the match one tick and records what changed.
pub fn tick(
    mut commands: Commands,
    mut game: ResMut<Game>,
    mut selection: ResMut<Selection>,
    kit: Res<Kit>,
    mut views: Query<(&mut UnitView, &Transform)>,
) {
    let owners: HashMap<UnitId, u8> = game.world.units().map(|(id, u)| (id, u.owner)).collect();
    let orders = std::mem::take(&mut game.orders);
    let events = game.world.step(&orders);
    for (mut view, _) in &mut views {
        view.from = view.to;
        if let Some(unit) = game.world.unit(view.id) {
            view.to = to_world(unit.pos);
        }
    }
    let mut hit_after: HashMap<UnitId, f32> = HashMap::new();
    for event in events {
        match event {
            Event::Fired { shooter, target, to, .. } => {
                let Some((mut view, transform)) = views.iter_mut().find(|(v, _)| v.id == shooter)
                else {
                    continue;
                };
                let to = to_world(to);
                view.aim = Some(to);
                view.aim_left = AIM_SECONDS;
                let flat = (to - transform.translation).with_y(0.0);
                let turn = Transform::IDENTITY.looking_to(flat.normalize_or(Vec3::NEG_Z), Vec3::Y);
                let muzzle = transform.translation + turn.rotation * view.look.muzzle;
                let weapon = view.look.weapon;
                kit.shoot(&mut commands, owners[&shooter], weapon, muzzle, to + Vec3::Y * 0.35);
                let delay = hit_after.entry(target).or_default();
                *delay = delay.max(effects::flight_time(weapon));
            }
            Event::Destroyed { id, .. } => {
                if let Some((mut view, _)) = views.iter_mut().find(|(v, _)| v.id == id) {
                    view.dying = Some(hit_after.get(&id).copied().unwrap_or(0.0));
                }
            }
        }
    }
    selection.0.retain(|&id| game.world.unit(id).is_some());
}

pub fn place_units(
    mut commands: Commands,
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    kit: Res<Kit>,
    mut views: Query<(Entity, &mut UnitView, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (entity, mut view, mut transform) in &mut views {
        if let Some(left) = view.dying {
            view.dying = Some(left - dt);
            if left <= 0.0 {
                kit.explode(&mut commands, transform.translation);
                commands.entity(entity).despawn();
                continue;
            }
        }
        let before = transform.translation;
        transform.translation = view.from.lerp(view.to, fixed.overstep_fraction());
        let step = before.distance(transform.translation);
        // Two and a half puffs of dust per cell travelled.
        if ((view.walked + step) * 2.5).floor() > (view.walked * 2.5).floor() {
            kit.dust(&mut commands, before, (view.walked * 100.0) as i32);
        }
        view.walked += step;
        view.aim_left -= dt;
        if view.aim_left <= 0.0 {
            view.aim = None;
        }
        if let Ok(direction) = Dir3::new(view.to - view.from) {
            let goal = Transform::IDENTITY.looking_to(direction, Vec3::Y).rotation;
            transform.rotation = transform.rotation.slerp(goal, (dt * 9.0).min(1.0));
        }
    }
}

pub fn move_joints(
    time: Res<Time>,
    units: Query<(&UnitView, &Transform), Without<JointView>>,
    mut joints: Query<(&JointView, &ChildOf, &mut Transform)>,
) {
    let turn = (time.delta_secs() * 10.0).min(1.0);
    for (view, parent, mut transform) in &mut joints {
        let Ok((unit, body)) = units.get(parent.parent()) else { continue };
        let goal = match view.joint {
            Joint::Fixed => continue,
            Joint::Turret => match unit.aim.map(|aim| (aim - body.translation).with_y(0.0)) {
                Some(flat) if flat.length_squared() > 0.01 => {
                    let world = Transform::IDENTITY.looking_to(flat.normalize(), Vec3::Y);
                    body.rotation.inverse() * world.rotation
                }
                _ => Quat::IDENTITY,
            },
            Joint::Leg { phase } => {
                let moving = unit.from != unit.to;
                let swing = (unit.walked * 7.0 + phase).sin() * f32::from(moving);
                Quat::from_rotation_x(swing * 0.33)
            }
        };
        transform.rotation = transform.rotation.slerp(goal, turn);
    }
}

pub fn draw_overlays(
    mut gizmos: Gizmos,
    game: Res<Game>,
    selection: Res<Selection>,
    camera: Single<&GlobalTransform, With<Camera3d>>,
    views: Query<(&UnitView, &Transform)>,
) {
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    // Bars lie across the view, whichever way the camera looks.
    let right = camera.right().as_vec3();
    for (view, transform) in &views {
        let Some(unit) = game.world.unit(view.id) else { continue };
        let at = transform.translation;
        let selected = selection.0.contains(&view.id);
        let color = Faction::of(unit.owner).bright();
        if selected {
            gizmos.circle(Isometry3d::new(at + Vec3::Y * 0.06, flat), 0.58, color);
        }
        let full = game.world.type_of(unit).health;
        if unit.health < full || selected {
            let left = at + Vec3::Y * view.look.height - right * 0.4;
            // Two segments side by side: overlapping lines would hide each other.
            let split = left + right * 0.8 * unit.health as f32 / full as f32;
            gizmos.line(left, split, color);
            gizmos.line(split, left + right * 0.8, Color::srgb(0.1, 0.06, 0.12));
        }
    }
}
