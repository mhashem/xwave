//! A tiny modelling kit: every model in the game is built from these shapes,
//! in code, so there are no model files to load.
//!
//! Faces are flat-shaded and carry their own colour, which means one material
//! can draw everything.
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Mesh, PrimitiveTopology},
    prelude::*,
};
use std::f32::consts::TAU;

/// A repeatable "random" number from 0 to 1 for a pair of integers.
pub fn noise(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// Points around an ellipse that faces along the z axis.
pub fn ring_z(center: Vec3, rx: f32, ry: f32, sides: usize) -> Vec<Vec3> {
    (0..sides)
        .map(|i| {
            let (sin, cos) = (i as f32 / sides as f32 * TAU).sin_cos();
            center + Vec3::new(cos * rx, sin * ry, 0.0)
        })
        .collect()
}

/// Points around an ellipse that lies flat on the ground.
pub fn ring_y(center: Vec3, rx: f32, rz: f32, sides: usize) -> Vec<Vec3> {
    (0..sides)
        .map(|i| {
            let (sin, cos) = (i as f32 / sides as f32 * TAU).sin_cos();
            center + Vec3::new(cos * rx, 0.0, sin * rz)
        })
        .collect()
}

#[derive(Default)]
pub struct Sculpt {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl Sculpt {
    /// Adds a triangle that faces away from `inside`.
    fn face(&mut self, [a, mut b, mut c]: [Vec3; 3], inside: Vec3, color: Color) {
        let mut normal = (b - a).cross(c - a).normalize_or_zero();
        if normal == Vec3::ZERO {
            return;
        }
        if normal.dot((a + b + c) / 3.0 - inside) < 0.0 {
            (b, c) = (c, b);
            normal = -normal;
        }
        // Vary each face a little, so large shapes do not look like plastic.
        let shade = 0.93 + 0.14 * noise((a.x * 97.0 + b.z * 31.0) as i32, (c.y * 89.0) as i32);
        let paint = color.to_linear() * shade;
        for p in [a, b, c] {
            self.positions.push(p.to_array());
            self.normals.push(normal.to_array());
            self.colors.push([paint.red, paint.green, paint.blue, 1.0]);
        }
    }

    /// Skins a row of rings, like planks over a ship's ribs. Ends are closed.
    pub fn loft(&mut self, rings: &[Vec<Vec3>], color: Color) -> &mut Self {
        let middle = |r: &[Vec3]| r.iter().sum::<Vec3>() / r.len() as f32;
        for pair in rings.windows(2) {
            let inside = (middle(&pair[0]) + middle(&pair[1])) / 2.0;
            let n = pair[0].len();
            for i in 0..n {
                let j = (i + 1) % n;
                self.face([pair[0][i], pair[0][j], pair[1][j]], inside, color);
                self.face([pair[0][i], pair[1][j], pair[1][i]], inside, color);
            }
        }
        if let [first, .., last] = rings {
            let inside = (middle(first) + middle(last)) / 2.0;
            for cap in [first, last] {
                for i in 1..cap.len() - 1 {
                    self.face([cap[0], cap[i], cap[i + 1]], inside, color);
                }
            }
        }
        self
    }

    /// A straight limb or barrel, with a radius for each end.
    pub fn tube(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, color: Color) -> &mut Self {
        let turn = Quat::from_rotation_arc(Vec3::Z, (b - a).normalize_or(Vec3::Z));
        let ring = |center: Vec3, r: f32| -> Vec<Vec3> {
            ring_z(Vec3::ZERO, r, r, 6).into_iter().map(|p| center + turn * p).collect()
        };
        self.loft(&[ring(a, ra), ring(b, rb)], color)
    }

    /// The upper part of an egg shape, from `floor` (-1 bottom, 0 middle) up.
    pub fn dome(&mut self, center: Vec3, size: Vec3, floor: f32, color: Color) -> &mut Self {
        let bands = 5;
        let rings: Vec<_> = (0..=bands)
            .map(|i| {
                let up = floor + (0.985 - floor) * i as f32 / bands as f32;
                let wide = (1.0 - up * up).sqrt();
                ring_y(center + Vec3::Y * up * size.y, size.x * wide, size.z * wide, 10)
            })
            .collect();
        self.loft(&rings, color)
    }

    /// A flat convex outline given a thickness: fins, sails and planks.
    pub fn plate(&mut self, outline: &[Vec3], thickness: Vec3, color: Color) -> &mut Self {
        let side = |s: f32| outline.iter().map(|&p| p + thickness * s).collect::<Vec<_>>();
        self.loft(&[side(-0.5), side(0.5)], color)
    }

    /// A six-sided column with a pointed or flat top.
    pub fn crystal(&mut self, base: Vec3, r: f32, h: f32, tip: f32, color: Color) -> &mut Self {
        let lean = Vec3::new(noise((base.x * 53.0) as i32, 1) - 0.5, 0.0, 0.1) * h * 0.12;
        let shoulder = base + Vec3::Y * h * (1.0 - tip) + lean * (1.0 - tip);
        self.loft(
            &[
                ring_y(base - Vec3::Y * 0.1, r, r, 6),
                ring_y(shoulder, r * 0.92, r * 0.92, 6),
                ring_y(
                    base + Vec3::Y * h + lean,
                    r * (0.9 - tip).max(0.05),
                    r * (0.9 - tip).max(0.05),
                    6,
                ),
            ],
            color,
        )
    }

    pub fn build(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
    }
}
