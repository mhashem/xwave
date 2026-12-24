//! Left click or drag selects; right click moves, or attacks an enemy.
use crate::{Game, LOCAL_PLAYER, Selection, view::to_world};
use bevy::prelude::*;
use xwave_logic::{Cell, Command, UnitId};

/// How close (in cells) a click must be to hit a unit.
const PICK_RADIUS: f32 = 0.7;
/// Shorter drags (in pixels) count as a click.
const DRAG_START: f32 = 8.0;

fn ground_point(camera: &Camera, at: &GlobalTransform, cursor: Vec2) -> Option<Vec3> {
    let ray = camera.viewport_to_world(at, cursor).ok()?;
    ray.plane_intersection_point(Vec3::ZERO, InfinitePlane3d::new(Vec3::Y))
}

fn unit_at(game: &Game, point: Vec3, mine: bool) -> Option<UnitId> {
    game.world
        .units()
        .filter(|(_, u)| (u.owner == LOCAL_PLAYER) == mine)
        .map(|(id, u)| (id, to_world(u.pos).distance(point)))
        .filter(|&(_, distance)| distance < PICK_RADIUS)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

pub fn select(
    buttons: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform)>,
    game: Res<Game>,
    mut selection: ResMut<Selection>,
    mut drag_from: Local<Option<Vec2>>,
    mut gizmos: Gizmos,
) {
    let (camera, at) = *camera;
    let Some(cursor) = window.cursor_position() else { return };
    if buttons.just_pressed(MouseButton::Left) {
        *drag_from = Some(cursor);
    }
    let Some(from) = *drag_from else { return };
    let area = Rect::from_corners(from, cursor);
    let dragging = area.size().max_element() > DRAG_START;

    if buttons.just_released(MouseButton::Left) {
        *drag_from = None;
        selection.0 = if dragging {
            let inside =
                |pos| camera.world_to_viewport(at, to_world(pos)).is_ok_and(|p| area.contains(p));
            game.world
                .units()
                .filter(|(_, u)| u.owner == LOCAL_PLAYER && inside(u.pos))
                .map(|(id, _)| id)
                .collect()
        } else {
            let point = ground_point(camera, at, cursor);
            point.and_then(|p| unit_at(&game, p, true)).into_iter().collect()
        };
    } else if dragging {
        let corners = [
            area.min,
            Vec2::new(area.max.x, area.min.y),
            area.max,
            Vec2::new(area.min.x, area.max.y),
            area.min,
        ];
        let lift = Vec3::Y * 0.05;
        let outline = corners.into_iter().filter_map(|c| ground_point(camera, at, c));
        gizmos.linestrip(outline.map(|p| p + lift), Color::srgb(0.05, 0.35, 0.36));
    }
}

pub fn order(
    buttons: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform)>,
    selection: Res<Selection>,
    mut game: ResMut<Game>,
) {
    if !buttons.just_pressed(MouseButton::Right) || selection.0.is_empty() {
        return;
    }
    let (camera, at) = *camera;
    let Some(point) = window.cursor_position().and_then(|c| ground_point(camera, at, c)) else {
        return;
    };
    let (player, units) = (LOCAL_PLAYER, selection.0.clone());
    let order = match unit_at(&game, point, false) {
        Some(target) => Command::Attack { player, units, target },
        None => {
            let to = Cell { x: point.x.floor() as i32, y: point.z.floor() as i32 };
            Command::Move { player, units, to }
        }
    };
    game.orders.push(order);
}
