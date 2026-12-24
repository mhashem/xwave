//! A* pathfinding: explores the cells that look closest to the goal first.

use crate::map::{Cell, Map};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap},
};

const STRAIGHT: i32 = 10;
const DIAGONAL: i32 = 14; // about 10 * sqrt(2)
const NEIGHBOURS: [(i32, i32); 8] =
    [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

/// Cells to walk through, without the start. `None` if there is no way.
pub fn find(map: &Map, start: Cell, goal: Cell) -> Option<Vec<Cell>> {
    if !map.walkable(goal) {
        return None;
    }
    let mut best: BTreeMap<Cell, (i32, Cell)> = BTreeMap::from([(start, (0, start))]);
    let mut queue = BinaryHeap::from([Reverse((estimate(start, goal), 0, start))]);
    while let Some(Reverse((_, cost, cell))) = queue.pop() {
        if cell == goal {
            return Some(rebuild(&best, start, goal));
        }
        if cost > best[&cell].0 {
            continue; // a shorter way here was found meanwhile
        }
        for (dx, dy) in NEIGHBOURS {
            let next = Cell { x: cell.x + dx, y: cell.y + dy };
            // A diagonal step may not cut the corner of an obstacle.
            let clear = map.walkable(next)
                && map.walkable(Cell { x: next.x, y: cell.y })
                && map.walkable(Cell { x: cell.x, y: next.y });
            if !clear {
                continue;
            }
            let cost = cost + if dx != 0 && dy != 0 { DIAGONAL } else { STRAIGHT };
            if best.get(&next).is_none_or(|&(old, _)| cost < old) {
                best.insert(next, (cost, cell));
                queue.push(Reverse((cost + estimate(next, goal), cost, next)));
            }
        }
    }
    None
}

fn estimate(a: Cell, b: Cell) -> i32 {
    let (dx, dy) = ((a.x - b.x).abs(), (a.y - b.y).abs());
    STRAIGHT * (dx.max(dy) - dx.min(dy)) + DIAGONAL * dx.min(dy)
}

fn rebuild(best: &BTreeMap<Cell, (i32, Cell)>, start: Cell, goal: Cell) -> Vec<Cell> {
    let mut path = Vec::new();
    let mut cell = goal;
    while cell != start {
        path.push(cell);
        cell = best[&cell].1;
    }
    path.reverse();
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(x: i32, y: i32) -> Cell {
        Cell { x, y }
    }

    #[test]
    fn goes_around_walls_without_cutting_corners() {
        let map = Map::parse("...\n.#.\n...").unwrap();
        let path = find(&map, c(0, 1), c(2, 1)).unwrap();
        assert_eq!(path.len(), 4);
        assert!(path.iter().all(|&p| map.walkable(p)));
        assert_eq!(path.last(), Some(&c(2, 1)));
    }

    #[test]
    fn diagonal_in_the_open_and_none_when_sealed() {
        assert_eq!(find(&Map::parse("...\n...\n...").unwrap(), c(0, 0), c(2, 2)).unwrap().len(), 2);
        assert_eq!(find(&Map::parse(".#.").unwrap(), c(0, 0), c(2, 0)), None);
        assert_eq!(find(&Map::parse("...").unwrap(), c(1, 0), c(1, 0)), Some(vec![]));
    }
}
