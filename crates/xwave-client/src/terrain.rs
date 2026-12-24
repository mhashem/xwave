//! The dried sea floor: cracked salt, brine pools, basalt and old wrecks.
use crate::{
    Game,
    sculpt::{Sculpt, noise},
    view::to_world,
};
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use xwave_logic::{Cell, Map, Pos, Terrain};

/// Ground vertices per cell, and how many cells of desert surround the map.
const DETAIL: i32 = 6;
const MARGIN: i32 = 18;

const WOOD: Color = Color::srgb(0.36, 0.25, 0.23);
const BASALT: Color = Color::srgb(0.25, 0.21, 0.31);
const QUARTZ: Color = Color::srgb(1.0, 0.90, 0.92);

pub fn setup(
    mut commands: Commands,
    game: Res<Game>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let map = &game.world.map;
    let matte = materials.add(StandardMaterial { perceptual_roughness: 0.92, ..default() });
    commands.spawn((
        Mesh3d(meshes.add(ground(map))),
        MeshMaterial3d(matte.clone()),
        NotShadowCaster,
    ));
    commands.spawn((
        Mesh3d(meshes.add(scenery(map).build())),
        MeshMaterial3d(materials.add(StandardMaterial { perceptual_roughness: 0.7, ..default() })),
    ));
    let (w, h) = (map.width() as f32, map.height() as f32);
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(w, h))),
        MeshMaterial3d(materials.add(StandardMaterial {
            // See-through, so the pool darkens as its floor drops away.
            base_color: Color::srgba(0.30, 0.07, 0.27, 0.72),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.12,
            reflectance: 0.7,
            ..default()
        })),
        Transform::from_xyz(w / 2.0, -0.13, h / 2.0),
        NotShadowCaster,
    ));
}

/// How deep in a brine pool a point is: 0 on land, 1 in open water.
fn wetness(map: &Map, x: f32, z: f32) -> f32 {
    // Blend the four nearest cell centres, so pools get round shores.
    let (gx, gz) = (x - 0.5, z - 0.5);
    let (cx, cz) = (gx.floor(), gz.floor());
    let wet = |dx: i32, dz: i32| {
        let cell = Cell { x: cx as i32 + dx, y: cz as i32 + dz };
        f32::from(map.terrain(cell) == Some(Terrain::Water))
    };
    let (tx, tz) = (gx - cx, gz - cz);
    wet(0, 0).lerp(wet(1, 0), tx).lerp(wet(0, 1).lerp(wet(1, 1), tx), tz)
}

/// Smooth hills of noise, from 0 to 1.
fn hills(x: f32, z: f32) -> f32 {
    let (cx, cz) = (x.floor(), z.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, tz) = (ease(x - cx), ease(z - cz));
    let at = |dx: i32, dz: i32| noise(cx as i32 + dx, cz as i32 + dz);
    at(0, 0).lerp(at(1, 0), tx).lerp(at(0, 1).lerp(at(1, 1), tx), tz)
}

/// Salt dries into polygons with raised rims. Returns 1 on a rim.
fn salt_rim(x: f32, z: f32) -> f32 {
    let (cx, cz) = (x.floor() as i32, z.floor() as i32);
    let (mut first, mut second) = (f32::MAX, f32::MAX);
    for i in cx - 1..=cx + 1 {
        for j in cz - 1..=cz + 1 {
            let seed = Vec2::new(i as f32 + noise(i, j), j as f32 + noise(j + 71, i));
            let d = seed.distance(Vec2::new(x, z));
            if d < first {
                (first, second) = (d, first);
            } else if d < second {
                second = d;
            }
        }
    }
    1.0 - ((second - first) / 0.13).min(1.0)
}

fn ground(map: &Map) -> Mesh {
    let columns = (map.width() + 2 * MARGIN) * DETAIL + 1;
    let rows = (map.height() + 2 * MARGIN) * DETAIL + 1;
    let (mut positions, mut colors) = (Vec::new(), Vec::new());
    let cream = Color::srgb(0.88, 0.79, 0.73).to_linear();
    let rose = Color::srgb(0.78, 0.58, 0.57).to_linear();
    let white = Color::srgb(0.98, 0.94, 0.91).to_linear();
    let mud = Color::srgb(0.30, 0.10, 0.26).to_linear();
    for row in 0..rows {
        for column in 0..columns {
            let x = column as f32 / DETAIL as f32 - MARGIN as f32;
            let z = row as f32 / DETAIL as f32 - MARGIN as f32;
            let wobble = (hills(x * 2.3, z * 2.3) - 0.5) * 0.35;
            let wet = wetness(map, x + wobble, z - wobble);
            let rim = salt_rim(x * 0.8, z * 0.8) * (1.0 - wet);
            // Beyond the map the pan rises into dunes.
            let outside = Vec2::new(
                (-x).max(x - map.width() as f32).max(0.0),
                (-z).max(z - map.height() as f32).max(0.0),
            )
            .length();
            let dunes = (outside / 9.0).powi(2) * hills(x * 0.22, z * 0.3) * 1.6;
            positions.push([x, rim * 0.035 - wet * 0.42 + dunes, z]);

            let tint = hills(x * 0.35 + 9.0, z * 0.35) * 0.7 + hills(x * 1.7, z * 1.7) * 0.3;
            let mut color = cream.mix(&rose, (tint * 1.5 - 0.4).clamp(0.0, 1.0));
            color = color.mix(&white, rim * 0.75);
            let shore = 1.0 - ((wet - 0.18).abs() / 0.14).min(1.0);
            color = color.mix(&white, shore * 0.9);
            color = color.mix(&mud, ((wet - 0.25) * 3.0).clamp(0.0, 1.0));
            colors.push([color.red, color.green, color.blue, 1.0]);
        }
    }
    let mut indices = Vec::new();
    for row in 0..rows - 1 {
        for column in 0..columns - 1 {
            let a = (row * columns + column) as u32;
            let (b, below) = (a + 1, a + columns as u32);
            indices.extend([a, below, b, b, below, below + 1]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices));
    mesh.compute_smooth_normals();
    mesh
}

fn scenery(map: &Map) -> Sculpt {
    let mut s = Sculpt::default();
    for (cell, terrain) in map.cells() {
        let center = to_world(Pos::center_of(cell));
        match terrain {
            Terrain::Rock => basalt(&mut s, cell, center),
            Terrain::Ground if noise(cell.x, cell.y + 500) < 0.1 => {
                crystals(&mut s, cell, center, 0.16);
            }
            _ => {}
        }
    }
    for x in -MARGIN + 2..map.width() + MARGIN - 2 {
        for y in -MARGIN + 2..map.height() + MARGIN - 2 {
            let cell = Cell { x, y };
            let near = (-1..=map.width()).contains(&x) && (-1..=map.height()).contains(&y);
            if !near && noise(x, y + 900) < 0.05 {
                crystals(&mut s, cell, Vec3::new(x as f32, 0.0, y as f32), 0.8);
            }
        }
    }
    for (corner, size) in wrecks(map) {
        wreck(&mut s, corner, size);
    }
    s
}

fn basalt(s: &mut Sculpt, cell: Cell, center: Vec3) {
    for i in 0..7 {
        let seed = cell.x * 131 + cell.y * 17;
        let spot = |k: i32| (noise(seed + k, i) - 0.5) * 0.66;
        let height = 0.35 + noise(seed, i + 40) * 1.05;
        let shade = 0.85 + noise(seed + 5, i) * 0.5;
        let color = Color::from(BASALT.to_linear() * shade);
        s.crystal(center + Vec3::new(spot(1), 0.0, spot(2)), 0.21, height, 0.05, color);
    }
    let crust = center + Vec3::new(0.3, 0.0, 0.32);
    s.crystal(crust, 0.09, 0.2, 0.5, QUARTZ);
}

fn crystals(s: &mut Sculpt, cell: Cell, center: Vec3, size: f32) {
    for i in 0..4 {
        let spot = |k: i32| (noise(cell.x * 7 + k, cell.y * 3 + i) - 0.5) * size * 2.2;
        let height = size * (0.7 + noise(cell.x + i, cell.y + 60) * 1.2);
        let at = center + Vec3::new(spot(1), 0.0, spot(2));
        s.crystal(at, size * 0.24, height, 0.45, QUARTZ);
    }
}

/// Finds each rectangle of wreck cells: its corner and its size.
fn wrecks(map: &Map) -> Vec<(Vec3, Vec3)> {
    let is_wreck = |x: i32, y: i32| map.terrain(Cell { x, y }) == Some(Terrain::Wreck);
    map.cells()
        .filter(|&(c, _)| is_wreck(c.x, c.y) && !is_wreck(c.x - 1, c.y) && !is_wreck(c.x, c.y - 1))
        .map(|(c, _)| {
            let w = (c.x..).take_while(|&x| is_wreck(x, c.y)).count();
            let d = (c.y..).take_while(|&y| is_wreck(c.x, y)).count();
            (Vec3::new(c.x as f32, 0.0, c.y as f32), Vec3::new(w as f32, 0.0, d as f32))
        })
        .collect()
}

/// A ship's skeleton lying along the x axis: keel, ribs and a few planks.
fn wreck(s: &mut Sculpt, corner: Vec3, size: Vec3) {
    let mid = corner + size / 2.0;
    let half = size / 2.0;
    let bow = Vec3::new(corner.x + size.x - 0.1, 1.5, mid.z);
    let keel = Vec3::new(bow.x - 0.9, 0.12, mid.z);
    s.tube(Vec3::new(corner.x + 0.1, 0.1, mid.z), keel, 0.13, 0.13, WOOD);
    s.tube(keel, bow, 0.13, 0.05, WOOD);
    let count = (size.x * 1.7) as i32;
    for i in 0..count {
        let t = i as f32 / (count - 1) as f32;
        let x = corner.x + 0.3 + t * (size.x - 1.3);
        let beam = half.z * 0.95 * (1.0 - (t - 0.35).powi(2) * 1.4).max(0.3); // widest near the stern
        for side in [-1.0, 1.0] {
            // Some ribs snapped off long ago.
            let joints = if noise(i, side as i32 + 3) < 0.3 { 2 } else { 4 };
            let curve = |k: usize| {
                let (out, up) =
                    [(0.0, 0.1), (0.72, 0.18), (1.0, 0.62), (0.92, 1.12), (0.72, 1.4)][k];
                Vec3::new(x, up, mid.z + side * beam * out)
            };
            for k in 0..joints {
                let thick = 0.075 - k as f32 * 0.012;
                s.tube(curve(k), curve(k + 1), thick, thick - 0.012, WOOD);
            }
        }
    }
    for (i, y) in [0.42_f32, 0.62, 0.82].into_iter().enumerate() {
        let side = if i == 1 { 1.0 } else { -1.0 };
        let z = mid.z + side * half.z * 0.93;
        let from = corner.x + 0.5 + i as f32 * 0.5;
        let plank = [
            Vec3::new(from, y - 0.08, z),
            Vec3::new(from + 1.7, y - 0.06, z),
            Vec3::new(from + 1.6, y + 0.08, z),
            Vec3::new(from, y + 0.08, z),
        ];
        s.plate(&plank, Vec3::Z * 0.05, WOOD.lighter(0.06));
    }
    for (i, x) in [0.2, 0.55, 0.8].into_iter().enumerate() {
        let at = Vec3::new(corner.x + size.x * x, 0.0, mid.z + 0.35);
        s.crystal(at, 0.1, 0.35 + i as f32 * 0.1, 0.45, QUARTZ);
    }
}
