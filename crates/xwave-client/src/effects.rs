//! Shots, explosions and dust. Purely for show: damage is decided in the rules.
use crate::{
    models::{Faction, Weapon},
    sculpt::noise,
};
use bevy::{light::NotShadowCaster, prelude::*};

#[derive(Resource)]
pub struct Kit {
    ball: Handle<Mesh>,
    chunk: Handle<Mesh>,
    /// One unit long along z, so it can be stretched into a bolt or a beam.
    rod: Handle<Mesh>,
    glow: [Handle<StandardMaterial>; 2],
    fire: Handle<StandardMaterial>,
    dust: Handle<StandardMaterial>,
    smoke: Handle<StandardMaterial>,
}

#[derive(Component)]
pub struct Particle {
    velocity: Vec3,
    gravity: f32,
    age: f32,
    life: f32,
    size: f32,
    /// Size at the end of its life, compared with the start.
    growth: f32,
}

#[derive(Component)]
pub struct Projectile {
    from: Vec3,
    to: Vec3,
    /// How high the shot arcs.
    arc: f32,
    age: f32,
    life: f32,
}

#[derive(Component)]
pub struct Beam {
    left: f32,
}

const BEAM_WIDTH: f32 = 0.09;

/// Seconds from firing to impact, so that victims fall when they are hit.
pub fn flight_time(weapon: Weapon) -> f32 {
    match weapon {
        Weapon::Bolt => 0.12,
        Weapon::Shell => 0.4,
        Weapon::Beam => 0.0,
    }
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut lit = |glow: LinearRgba| {
        materials.add(StandardMaterial { base_color: Color::BLACK, emissive: glow, ..default() })
    };
    let glow = [Faction::Tidewright, Faction::Kiln].map(|f| lit(f.glow() * 2.0));
    let fire = lit(LinearRgba::rgb(14.0, 5.0, 0.9));
    let mut haze = |color: Color| {
        materials.add(StandardMaterial {
            base_color: color,
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 1.0,
            ..default()
        })
    };
    commands.insert_resource(Kit {
        ball: meshes.add(Sphere::new(0.5).mesh().uv(10, 6)),
        chunk: meshes.add(Cuboid::new(1.0, 0.6, 0.8)),
        rod: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        glow,
        fire,
        dust: haze(Color::srgba(0.93, 0.82, 0.78, 0.35)),
        smoke: haze(Color::srgba(0.16, 0.12, 0.18, 0.55)),
    });
}

/// A direction that differs for every `seed`, leaning upwards.
fn scatter(seed: i32, i: i32) -> Vec3 {
    let turn = noise(seed, i) * std::f32::consts::TAU;
    Vec3::new(turn.cos(), 0.3 + noise(i, seed) * 1.3, turn.sin())
}

impl Kit {
    fn puff(
        &self,
        commands: &mut Commands,
        mesh: &Handle<Mesh>,
        material: &Handle<StandardMaterial>,
        at: Vec3,
        particle: Particle,
    ) {
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(at).with_scale(Vec3::splat(particle.size)),
            NotShadowCaster,
            particle,
        ));
    }

    pub fn shoot(&self, commands: &mut Commands, owner: u8, weapon: Weapon, from: Vec3, to: Vec3) {
        let glow = &self.glow[usize::from(owner)];
        let aim = Transform::from_translation(from).looking_at(to, Vec3::Y);
        match weapon {
            Weapon::Beam => {
                let length = from.distance(to);
                commands.spawn((
                    Mesh3d(self.rod.clone()),
                    MeshMaterial3d(glow.clone()),
                    Transform::from_translation(from.midpoint(to))
                        .looking_at(to, Vec3::Y)
                        .with_scale(Vec3::new(BEAM_WIDTH, BEAM_WIDTH, length)),
                    NotShadowCaster,
                    Beam { left: 0.3 },
                ));
                self.impact(commands, to, 5);
            }
            Weapon::Bolt | Weapon::Shell => {
                let shell = weapon == Weapon::Shell;
                let (mesh, material, scale) = if shell {
                    (&self.ball, &self.fire, Vec3::splat(0.17))
                } else {
                    (&self.rod, glow, Vec3::new(0.035, 0.035, 0.42))
                };
                commands.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    aim.with_scale(scale),
                    NotShadowCaster,
                    Projectile {
                        from,
                        to,
                        arc: if shell { from.distance(to) * 0.28 } else { 0.0 },
                        age: 0.0,
                        life: flight_time(weapon),
                    },
                ));
            }
        }
        let flash = if weapon == Weapon::Shell { 0.38 } else { 0.16 };
        let flash = Particle {
            velocity: Vec3::ZERO,
            gravity: 0.0,
            age: 0.0,
            life: 0.09,
            size: flash,
            growth: 0.2,
        };
        self.puff(commands, &self.ball, &self.fire, from, flash);
    }

    fn impact(&self, commands: &mut Commands, at: Vec3, sparks: i32) {
        let seed = (at.x * 91.0 + at.z * 57.0) as i32;
        for i in 0..sparks {
            let spark = Particle {
                velocity: scatter(seed, i) * 1.8,
                gravity: 6.0,
                age: 0.0,
                life: 0.35,
                size: 0.055,
                growth: 0.1,
            };
            self.puff(commands, &self.ball, &self.fire, at, spark);
        }
    }

    pub fn explode(&self, commands: &mut Commands, at: Vec3) {
        let seed = (at.x * 91.0 + at.z * 57.0) as i32;
        let at = at + Vec3::Y * 0.35;
        for (material, count, speed, life, size, growth, gravity, chunk) in [
            (&self.fire, 5, 0.7, 0.32, 0.42, 1.5, -0.5, false),
            (&self.fire, 14, 3.4, 0.7, 0.07, 0.1, 7.0, false),
            (&self.smoke, 9, 0.7, 1.7, 0.35, 2.3, -0.6, false),
            (&self.dust, 9, 1.5, 1.2, 0.3, 2.6, 0.8, false),
            (&self.smoke, 9, 2.6, 1.0, 0.13, 0.7, 7.0, true),
        ] {
            for i in 0..count {
                let piece = Particle {
                    velocity: scatter(seed + (life * 100.0) as i32, i) * speed,
                    gravity,
                    age: 0.0,
                    life: life * (0.7 + noise(i, seed) * 0.5),
                    size,
                    growth,
                };
                let mesh = if chunk { &self.chunk } else { &self.ball };
                self.puff(commands, mesh, material, at, piece);
            }
        }
    }

    pub fn dust(&self, commands: &mut Commands, at: Vec3, seed: i32) {
        let puff = Particle {
            velocity: scatter(seed, 3) * 0.25,
            gravity: 0.0,
            age: 0.0,
            life: 0.7,
            size: 0.13,
            growth: 2.6,
        };
        self.puff(commands, &self.ball, &self.dust, at + Vec3::Y * 0.06, puff);
    }
}

pub fn animate_particles(
    mut commands: Commands,
    time: Res<Time>,
    mut particles: Query<(Entity, &mut Particle, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (entity, mut p, mut transform) in &mut particles {
        p.age += dt;
        if p.age >= p.life {
            commands.entity(entity).despawn();
            continue;
        }
        let gravity = p.gravity;
        p.velocity.y -= gravity * dt;
        transform.translation += p.velocity * dt;
        transform.translation.y = transform.translation.y.max(0.03);
        let t = p.age / p.life;
        // Shrink away during the last third instead of vanishing.
        let fade = ((1.0 - t) * 3.0).min(1.0);
        transform.scale = Vec3::splat(p.size * 1.0_f32.lerp(p.growth, t) * fade);
    }
}

pub fn animate_shots(
    mut commands: Commands,
    time: Res<Time>,
    kit: Res<Kit>,
    mut projectiles: Query<(Entity, &mut Projectile, &mut Transform), Without<Beam>>,
    mut beams: Query<(Entity, &mut Beam, &mut Transform), Without<Projectile>>,
) {
    for (entity, mut shot, mut transform) in &mut projectiles {
        shot.age += time.delta_secs();
        let t = (shot.age / shot.life).min(1.0);
        transform.translation =
            shot.from.lerp(shot.to, t) + Vec3::Y * shot.arc * 4.0 * t * (1.0 - t);
        if t >= 1.0 {
            kit.impact(&mut commands, shot.to, if shot.arc > 0.0 { 12 } else { 3 });
            commands.entity(entity).despawn();
        }
    }
    for (entity, mut beam, mut transform) in &mut beams {
        beam.left -= time.delta_secs();
        let width = BEAM_WIDTH * (beam.left / 0.3).max(0.0);
        (transform.scale.x, transform.scale.y) = (width, width);
        if beam.left <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}
