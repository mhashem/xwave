//! The terrain grid, loaded from a plain text drawing.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cell {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Terrain {
    Ground,
    Rock,
    Water,
    /// An old ship's skeleton: blocks the way like rock.
    Wreck,
}

/// A starting unit drawn on the map: upper case is player 0, lower case player 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spawn {
    pub letter: char,
    pub cell: Cell,
}

#[derive(Debug, Clone)]
pub struct Map {
    width: i32,
    height: i32,
    cells: Vec<Terrain>,
    pub spawns: Vec<Spawn>,
}

impl Map {
    /// `.` ground, `#` rock, `~` water, `%` shipwreck, letters are starting units.
    pub fn parse(text: &str) -> Result<Self, String> {
        let rows: Vec<&str> = text.lines().filter(|l| !l.is_empty()).collect();
        let width = rows.first().ok_or("the map is empty")?.chars().count();
        let mut cells = Vec::new();
        let mut spawns = Vec::new();
        for (y, row) in rows.iter().enumerate() {
            if row.chars().count() != width {
                return Err(format!("map row {} is not {width} cells wide", y + 1));
            }
            for (x, c) in row.chars().enumerate() {
                cells.push(match c {
                    '.' => Terrain::Ground,
                    '#' => Terrain::Rock,
                    '~' => Terrain::Water,
                    '%' => Terrain::Wreck,
                    c if c.is_ascii_alphabetic() => {
                        spawns.push(Spawn { letter: c, cell: Cell { x: x as i32, y: y as i32 } });
                        Terrain::Ground
                    }
                    c => return Err(format!("unknown map symbol '{c}' in row {}", y + 1)),
                });
            }
        }
        Ok(Self { width: width as i32, height: rows.len() as i32, cells, spawns })
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    /// `None` outside the map.
    pub fn terrain(&self, c: Cell) -> Option<Terrain> {
        let inside = (0..self.width).contains(&c.x) && (0..self.height).contains(&c.y);
        inside.then(|| self.cells[(c.y * self.width + c.x) as usize])
    }

    pub fn walkable(&self, c: Cell) -> bool {
        self.terrain(c) == Some(Terrain::Ground)
    }

    pub fn cells(&self) -> impl Iterator<Item = (Cell, Terrain)> + '_ {
        self.cells.iter().enumerate().map(|(i, &t)| {
            let i = i as i32;
            (Cell { x: i % self.width, y: i / self.width }, t)
        })
    }

    /// Up to `count` walkable cells, closest to `center` first.
    pub fn nearest_walkable(&self, center: Cell, count: usize) -> Vec<Cell> {
        let mut free: Vec<Cell> =
            self.cells().map(|(c, _)| c).filter(|&c| self.walkable(c)).collect();
        free.sort_by_key(|c| {
            let (dx, dy) = ((c.x - center.x) as i64, (c.y - center.y) as i64);
            (dx * dx + dy * dy, *c)
        });
        free.truncate(count);
        free
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_terrain_and_spawns() {
        let map = Map::parse(".#\n~A").unwrap();
        assert_eq!(map.terrain(Cell { x: 1, y: 0 }), Some(Terrain::Rock));
        assert_eq!(map.terrain(Cell { x: 0, y: 1 }), Some(Terrain::Water));
        assert_eq!(map.terrain(Cell { x: 2, y: 0 }), None);
        assert_eq!(map.spawns, [Spawn { letter: 'A', cell: Cell { x: 1, y: 1 } }]);
    }

    #[test]
    fn rejects_uneven_rows() {
        assert!(Map::parse("...\n..").is_err());
        assert!(Map::parse("").is_err());
    }
}
