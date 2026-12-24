//! The state of a match, and how it moves forward one tick at a time.

use crate::{
    map::{Cell, Map},
    path,
    rules::{Rules, UnitType},
};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    hash::{Hash, Hasher},
};

/// Fixed-point scale: one cell is 1024 position units.
pub const UNIT: i32 = 1024;

pub type UnitId = u32;
pub type Player = u8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

impl Pos {
    pub fn center_of(c: Cell) -> Self {
        Self { x: c.x * UNIT + UNIT / 2, y: c.y * UNIT + UNIT / 2 }
    }

    pub fn cell(self) -> Cell {
        Cell { x: self.x.div_euclid(UNIT), y: self.y.div_euclid(UNIT) }
    }

    fn distance_squared(self, other: Self) -> i64 {
        let (dx, dy) = (i64::from(other.x - self.x), i64::from(other.y - self.y));
        dx * dx + dy * dy
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Unit {
    pub owner: Player,
    /// Index into [`Rules::units`].
    pub kind: usize,
    pub pos: Pos,
    pub health: i32,
    pub target: Option<UnitId>,
    path: VecDeque<Cell>,
    /// The path was chosen to reach the target, so it ends once in range.
    chasing: bool,
    cooldown: u32,
}

/// What a player asks for. `player` is checked against the unit's owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Move { player: Player, units: Vec<UnitId>, to: Cell },
    Attack { player: Player, units: Vec<UnitId>, target: UnitId },
}

/// What happened during a tick, for the client to draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Fired { shooter: UnitId, target: UnitId, from: Pos, to: Pos },
    Destroyed { id: UnitId, at: Pos },
}

pub struct World {
    pub map: Map,
    pub rules: Rules,
    // BTreeMap, not HashMap: it always iterates in the same order.
    units: BTreeMap<UnitId, Unit>,
    next_id: UnitId,
    tick: u64,
}

impl World {
    /// Creates the match with the units drawn on the map.
    pub fn new(map: Map, rules: Rules) -> Result<Self, String> {
        let spawns = map.spawns.clone();
        let mut world = Self { map, rules, units: BTreeMap::new(), next_id: 1, tick: 0 };
        for s in spawns {
            let kind = world
                .rules
                .by_letter(s.letter)
                .ok_or_else(|| format!("no unit for map letter '{}'", s.letter))?;
            world.spawn(u8::from(s.letter.is_ascii_lowercase()), kind, s.cell);
        }
        Ok(world)
    }

    pub fn spawn(&mut self, owner: Player, kind: usize, cell: Cell) -> UnitId {
        let id = self.next_id;
        self.next_id += 1;
        let unit = Unit {
            owner,
            kind,
            pos: Pos::center_of(cell),
            health: self.rules.units[kind].health,
            target: None,
            path: VecDeque::new(),
            chasing: false,
            cooldown: 0,
        };
        self.units.insert(id, unit);
        id
    }

    pub fn units(&self) -> impl Iterator<Item = (UnitId, &Unit)> {
        self.units.iter().map(|(&id, u)| (id, u))
    }

    pub fn unit(&self, id: UnitId) -> Option<&Unit> {
        self.units.get(&id)
    }

    pub fn type_of(&self, unit: &Unit) -> &UnitType {
        &self.rules.units[unit.kind]
    }

    /// The only player with units left, once the other side is gone.
    pub fn winner(&self) -> Option<Player> {
        let first = self.units.values().next()?.owner;
        self.units.values().all(|u| u.owner == first).then_some(first)
    }

    /// A fingerprint of the match. Two machines that disagree have desynced.
    pub fn checksum(&self) -> u64 {
        let mut hasher = Fnv(0xcbf2_9ce4_8422_2325);
        self.tick.hash(&mut hasher);
        self.units.hash(&mut hasher);
        hasher.finish()
    }

    /// Applies commands, then advances one tick.
    pub fn step(&mut self, commands: &[Command]) -> Vec<Event> {
        for command in commands {
            self.apply(command);
        }
        let ids: Vec<UnitId> = self.units.keys().copied().collect();
        let mut events = Vec::new();
        let mut hits = Vec::new();
        for id in ids {
            self.update_unit(id, &mut hits, &mut events);
        }
        // Damage lands after everyone has acted, so acting first is no advantage.
        for (target, damage) in hits {
            if let Some(unit) = self.units.get_mut(&target) {
                unit.health -= damage;
                if unit.health <= 0 {
                    events.push(Event::Destroyed { id: target, at: unit.pos });
                    self.units.remove(&target);
                }
            }
        }
        self.spread_out();
        self.tick += 1;
        events
    }

    fn apply(&mut self, command: &Command) {
        match command {
            Command::Move { player, units, to } => {
                let ids = self.owned(*player, units);
                // Each unit of a group gets its own cell to stop on.
                let goals = self.map.nearest_walkable(*to, ids.len());
                for (id, goal) in ids.into_iter().zip(goals) {
                    let Some(unit) = self.units.get_mut(&id) else {
                        continue;
                    };
                    if let Some(path) = path::find(&self.map, unit.pos.cell(), goal) {
                        unit.path = path.into();
                        unit.chasing = false;
                        unit.target = None;
                    }
                }
            }
            Command::Attack { player, units, target } => {
                if self.units.get(target).is_none_or(|t| t.owner == *player) {
                    return;
                }
                for id in self.owned(*player, units) {
                    if let Some(unit) = self.units.get_mut(&id) {
                        unit.target = Some(*target);
                        unit.path.clear();
                    }
                }
            }
        }
    }

    /// Units may pass through each other, but not stop in the same cell:
    /// a parked unit steps aside if a unit with a lower id is parked there too.
    fn spread_out(&mut self) {
        // A chaser heads for its target's cell but stops short of it, so that
        // cell is not reserved: otherwise the target would keep stepping away.
        let mut taken: BTreeSet<Cell> = self
            .units
            .values()
            .filter(|u| !u.chasing)
            .filter_map(|u| u.path.back().copied())
            .collect();
        let parked: Vec<UnitId> =
            self.units.iter().filter(|(_, u)| u.path.is_empty()).map(|(&id, _)| id).collect();
        for id in parked {
            let unit = &self.units[&id];
            let here = unit.pos.cell();
            if taken.insert(here) {
                continue;
            }
            let range = i64::from(self.rules.units[unit.kind].range).pow(2);
            let target = unit.target.and_then(|t| self.units.get(&t)).map(|t| t.pos);
            let in_range =
                |c: &Cell| target.is_none_or(|t| Pos::center_of(*c).distance_squared(t) <= range);
            let free: Vec<Cell> = self
                .map
                .nearest_walkable(here, 80)
                .into_iter()
                .filter(|c| !taken.contains(c))
                .collect();
            let Some(&goal) = free.iter().find(|c| in_range(c)).or(free.first()) else { continue };
            if let Some(path) = path::find(&self.map, here, goal)
                && let Some(unit) = self.units.get_mut(&id)
            {
                taken.insert(goal);
                unit.path = path.into();
                unit.chasing = false;
            }
        }
    }

    fn owned(&self, player: Player, ids: &[UnitId]) -> Vec<UnitId> {
        let mine = |id: &UnitId| self.units.get(id).is_some_and(|u| u.owner == player);
        ids.iter().copied().filter(mine).collect()
    }

    fn update_unit(&mut self, id: UnitId, hits: &mut Vec<(UnitId, i32)>, events: &mut Vec<Event>) {
        let Some(mut unit) = self.units.get(&id).cloned() else {
            return;
        };
        let kind = &self.rules.units[unit.kind];
        unit.cooldown = unit.cooldown.saturating_sub(1);

        // An ordered target is chased; otherwise shoot whoever is in range.
        let ordered = unit.target.and_then(|t| self.units.get_key_value(&t));
        if ordered.is_none() {
            unit.target = None;
        }
        let range = i64::from(kind.range).pow(2);
        let in_range = |other: &Unit| unit.pos.distance_squared(other.pos) <= range;
        let victim = match ordered {
            Some((&t, other)) => in_range(other).then_some((t, other.pos)),
            None => self
                .units
                .iter()
                .filter(|(_, other)| other.owner != unit.owner && in_range(other))
                .min_by_key(|(t, other)| (unit.pos.distance_squared(other.pos), **t))
                .map(|(&t, other)| (t, other.pos)),
        };
        if let Some((target, to)) = victim
            && unit.cooldown == 0
        {
            unit.cooldown = kind.reload;
            hits.push((target, kind.damage));
            events.push(Event::Fired { shooter: id, target, from: unit.pos, to });
        }

        if let Some((_, target)) = ordered {
            if victim.is_some() {
                if unit.chasing {
                    unit.path.clear();
                }
            } else if unit.path.back() != Some(&target.pos.cell()) {
                let route = path::find(&self.map, unit.pos.cell(), target.pos.cell());
                unit.path = route.unwrap_or_default().into();
                unit.chasing = true;
            }
        }
        advance(&mut unit, kind.speed);
        self.units.insert(id, unit);
    }
}

/// Moves along the path, spending `budget` distance.
fn advance(unit: &mut Unit, mut budget: i32) {
    while let Some(&next) = unit.path.front() {
        let goal = Pos::center_of(next);
        let distance = unit.pos.distance_squared(goal).isqrt() as i32;
        if distance > budget {
            unit.pos.x += (goal.x - unit.pos.x) * budget / distance;
            unit.pos.y += (goal.y - unit.pos.y) * budget / distance;
            return;
        }
        unit.pos = goal;
        budget -= distance;
        unit.path.pop_front();
    }
}

/// FNV-1a. The standard hasher may change between Rust versions; this will not.
struct Fnv(u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = include_str!("../../../assets/data/units.ini");
    const MAP: &str = include_str!("../../../assets/maps/saltpan.map");

    fn world(map: &str) -> World {
        World::new(Map::parse(map).unwrap(), Rules::parse(RULES).unwrap()).unwrap()
    }

    fn cell(x: i32, y: i32) -> Cell {
        Cell { x, y }
    }

    #[test]
    fn group_move_arrives_on_separate_cells() {
        let mut w = world("D.........\nD....#....\nD.........");
        w.step(&[Command::Move { player: 0, units: vec![1, 2, 3], to: cell(8, 1) }]);
        for _ in 0..200 {
            w.step(&[]);
            assert!(w.units().all(|(_, u)| w.map.walkable(u.pos.cell())));
        }
        let mut cells: Vec<Cell> = w.units().map(|(_, u)| u.pos.cell()).collect();
        assert!(cells.contains(&cell(8, 1)));
        cells.dedup();
        assert_eq!(cells.len(), 3);
    }

    #[test]
    fn cannot_command_the_enemy_or_attack_yourself() {
        let mut w = world("D...................d");
        w.step(&[
            Command::Move { player: 0, units: vec![2], to: cell(5, 0) },
            Command::Attack { player: 0, units: vec![1], target: 1 },
        ]);
        assert_eq!(w.unit(2).unwrap().pos.cell(), cell(20, 0));
        assert_eq!(w.unit(1).unwrap().target, None);
    }

    #[test]
    fn attack_order_chases_and_destroys() {
        let mut w = world("B...............d");
        let mut events = w.step(&[Command::Attack { player: 0, units: vec![1], target: 2 }]);
        for _ in 0..600 {
            events.extend(w.step(&[]));
        }
        assert!(events.iter().any(|e| matches!(e, Event::Destroyed { id: 2, .. })));
        assert_eq!(w.winner(), Some(0));
    }

    #[test]
    fn a_hunted_unit_stands_its_ground() {
        let mut w = world("D....................b");
        w.step(&[Command::Attack { player: 0, units: vec![1], target: 2 }]);
        for _ in 0..60 {
            w.step(&[]);
            assert_eq!(w.unit(2).unwrap().pos.cell(), cell(21, 0));
        }
    }

    #[test]
    fn attackers_do_not_stack_on_one_cell() {
        let mut w = world("BBB..................\nBBB..................\n....................b");
        w.step(&[Command::Attack { player: 0, units: (1..=6).collect(), target: 7 }]);
        for _ in 0..900 {
            w.step(&[]);
        }
        assert_eq!(w.winner(), Some(0));
        let cells: BTreeSet<Cell> = w.units().map(|(_, u)| u.pos.cell()).collect();
        assert_eq!(cells.len(), w.units().count());
    }

    #[test]
    fn same_commands_give_the_same_match() {
        let play = || {
            let mut w = world(MAP);
            let ids: Vec<UnitId> =
                w.units().filter(|(_, u)| u.owner == 0).map(|(id, _)| id).collect();
            w.step(&[Command::Move { player: 0, units: ids, to: cell(26, 13) }]);
            (0..900)
                .map(|_| {
                    w.step(&[]);
                    w.checksum()
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(play(), play());
    }
}
