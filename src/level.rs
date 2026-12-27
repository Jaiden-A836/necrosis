//! Level 0 floorplan, collision, line of sight and pathfinding.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const CELL: f32 = 4.0;
pub const WALL_H: f32 = 4.2;

pub type Point = (f32, f32);
type Cell = (i32, i32);

#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: Point,
    pub max: Point,
}

/// Something on the floor the player can use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Objective,
    Battery,
    Bottle,
    Note,
}

#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub kind: Item,
    pub pos: Point,
}

pub struct Level {
    pub items: Vec<Placed>,
    pub cols: i32,
    pub rows: i32,
    cells: Vec<u8>,
    pub walls: Vec<Aabb>,
    walkable: Vec<Cell>,
    pub player_spawn: Point,
    pub entity_spawn: Point,
    pub exit: Point,
}

/// The first chapter's floorplan.
impl Default for Level {
    fn default() -> Self {
        Self::new(crate::campaign::CHAPTERS[0].grid)
    }
}

impl Level {
    pub fn new(grid: &[&str]) -> Self {
        let rows = grid.len() as i32;
        let cols = grid[0].len() as i32;
        let mut level = Level {
            items: Vec::new(),
            cols,
            rows,
            cells: grid.iter().flat_map(|r| r.bytes()).collect(),
            walls: Vec::new(),
            walkable: Vec::new(),
            player_spawn: (0.0, 0.0),
            entity_spawn: (0.0, 0.0),
            exit: (0.0, 0.0),
        };
        for r in 0..rows {
            for c in 0..cols {
                let (x, z) = level.cell_to_world((c, r));
                let ch = level.cell(c, r);
                if ch == b'#' {
                    let h = CELL / 2.0;
                    level.walls.push(Aabb {
                        min: (x - h, z - h),
                        max: (x + h, z + h),
                    });
                    continue;
                }
                level.walkable.push((c, r));
                match ch {
                    b'L' => level.walls.push(Aabb {
                        min: (x - 0.45, z - 0.45),
                        max: (x + 0.45, z + 0.45),
                    }),
                    b'P' => level.player_spawn = (x, z),
                    b'E' => level.entity_spawn = (x, z),
                    b'X' => level.exit = (x, z),
                    b'o' | b'b' | b'c' | b'n' => level.items.push(Placed {
                        kind: match ch {
                            b'o' => Item::Objective,
                            b'b' => Item::Battery,
                            b'c' => Item::Bottle,
                            _ => Item::Note,
                        },
                        pos: (x, z),
                    }),
                    _ => {}
                }
            }
        }
        level
    }

    /// Character at a cell; anything outside the map is a wall.
    pub fn cell(&self, c: i32, r: i32) -> u8 {
        if c < 0 || r < 0 || c >= self.cols || r >= self.rows {
            b'#'
        } else {
            self.cells[(r * self.cols + c) as usize]
        }
    }

    pub fn cell_to_world(&self, (c, r): Cell) -> Point {
        (
            (c as f32 + 0.5 - self.cols as f32 * 0.5) * CELL,
            (r as f32 + 0.5 - self.rows as f32 * 0.5) * CELL,
        )
    }

    pub fn world_to_cell(&self, (x, z): Point) -> Cell {
        let c = (x / CELL + self.cols as f32 * 0.5).floor() as i32;
        let r = (z / CELL + self.rows as f32 * 0.5).floor() as i32;
        (c.clamp(0, self.cols - 1), r.clamp(0, self.rows - 1))
    }

    /// Pushes a circular hitbox out of every wall.
    pub fn collide(&self, (mut x, mut z): Point, radius: f32) -> Point {
        for _ in 0..2 {
            for w in &self.walls {
                let dx = x - x.clamp(w.min.0, w.max.0);
                let dz = z - z.clamp(w.min.1, w.max.1);
                let d2 = dx * dx + dz * dz;
                if d2 >= radius * radius {
                    continue;
                }
                if d2 > 1e-8 {
                    let d = d2.sqrt();
                    x += dx / d * (radius - d);
                    z += dz / d * (radius - d);
                } else {
                    // Center inside the box: leave by the shallowest side.
                    let pens = [x - w.min.0, w.max.0 - x, z - w.min.1, w.max.1 - z];
                    let m = pens.iter().copied().fold(f32::MAX, f32::min);
                    if m == pens[0] {
                        x = w.min.0 - radius;
                    } else if m == pens[1] {
                        x = w.max.0 + radius;
                    } else if m == pens[2] {
                        z = w.min.1 - radius;
                    } else {
                        z = w.max.1 + radius;
                    }
                }
            }
        }
        (x, z)
    }

    /// Exact segment-versus-box test, so thin pillar corners still block sight.
    pub fn line_of_sight(&self, a: Point, b: Point) -> bool {
        let d = (b.0 - a.0, b.1 - a.1);
        !self.walls.iter().any(|w| {
            let mut t0 = 0.0f32;
            let mut t1 = 1.0f32;
            for (o, dir, lo, hi) in [(a.0, d.0, w.min.0, w.max.0), (a.1, d.1, w.min.1, w.max.1)] {
                if dir.abs() < 1e-6 {
                    if o < lo || o > hi {
                        return false;
                    }
                    continue;
                }
                let (mut u, mut v) = ((lo - o) / dir, (hi - o) / dir);
                if u > v {
                    std::mem::swap(&mut u, &mut v);
                }
                t0 = t0.max(u);
                t1 = t1.min(v);
                if t0 > t1 {
                    return false;
                }
            }
            true
        })
    }

    /// The way to look from `at` so the view is down a passage, not at a wall.
    pub fn open_heading(&self, at: Point) -> f32 {
        let (c, r) = self.world_to_cell(at);
        let run = |(dc, dr): (i32, i32)| {
            (1..6)
                .take_while(|&i| self.walkable(c + dc * i, r + dr * i))
                .count()
        };
        // East, south, west, north; the longest wins.
        [(1, 0), (0, 1), (-1, 0), (0, -1)]
            .into_iter()
            .enumerate()
            .max_by_key(|&(i, d)| (run(d), 4 - i))
            .map_or(0.0, |(i, _)| (i as f32 + 1.0) * std::f32::consts::FRAC_PI_2)
    }

    /// Broken glass or standing water: every step carries.
    pub fn noisy(&self, at: Point) -> bool {
        let (c, r) = self.world_to_cell(at);
        self.cell(c, r) == b'g'
    }

    /// Where something thrown from `from` along `yaw` comes down.
    pub fn throw_target(&self, from: Point, yaw: f32) -> Point {
        let dir = (yaw.sin(), -yaw.cos());
        let mut last = from;
        for step in 1..=28 {
            let d = step as f32 * 0.5;
            let at = (from.0 + dir.0 * d, from.1 + dir.1 * d);
            if !self.line_of_sight(from, at) {
                break;
            }
            last = at;
        }
        last
    }

    pub fn walkable(&self, c: i32, r: i32) -> bool {
        self.cell(c, r) != b'#'
    }

    /// A random open cell, preferring ones more than 8 m from `avoid`.
    pub fn random_point(&self, rng: &mut fastrand::Rng, avoid: Point) -> Point {
        let far: Vec<Cell> = self
            .walkable
            .iter()
            .copied()
            .filter(|&c| {
                let p = self.cell_to_world(c);
                (p.0 - avoid.0).hypot(p.1 - avoid.1) > 8.0
            })
            .collect();
        let pool = if far.is_empty() { &self.walkable } else { &far };
        self.cell_to_world(pool[rng.usize(..pool.len())])
    }

    /// A* over the grid. Returns waypoints after the start cell; empty only if unreachable.
    pub fn find_path(&self, from: Point, to: Point) -> Vec<Point> {
        let start = self.world_to_cell(from);
        let mut goal = self.world_to_cell(to);
        if !self.walkable(goal.0, goal.1) {
            let near = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .map(|(dc, dr)| (goal.0 + dc, goal.1 + dr))
                .find(|&(c, r)| self.walkable(c, r));
            match near {
                Some(n) => goal = n,
                None => return Vec::new(),
            }
        }
        if start == goal {
            return vec![self.collide(to, 0.45)];
        }
        let n = (self.cols * self.rows) as usize;
        let idx = |c: Cell| (c.1 * self.cols + c.0) as usize;
        let mut cost = vec![u32::MAX; n];
        let mut prev = vec![None; n];
        cost[idx(start)] = 0;
        let mut open = BinaryHeap::from([Reverse((0u32, start))]);
        while let Some(Reverse((_, cur))) = open.pop() {
            if cur == goal {
                let mut path = Vec::new();
                let mut c = cur;
                while let Some(p) = prev[idx(c)] {
                    path.push(self.cell_to_world(c));
                    c = p;
                }
                path.reverse();
                return path;
            }
            for (dc, dr) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let next = (cur.0 + dc, cur.1 + dr);
                if !self.walkable(next.0, next.1) {
                    continue;
                }
                let g = cost[idx(cur)] + 1;
                if g < cost[idx(next)] {
                    cost[idx(next)] = g;
                    prev[idx(next)] = Some(cur);
                    let h = (next.0 - goal.0).unsigned_abs() + (next.1 - goal.1).unsigned_abs();
                    open.push(Reverse((g + h, next)));
                }
            }
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_open_cell_is_reachable_from_spawn() {
        let l = Level::default();
        for &c in &l.walkable {
            let p = l.cell_to_world(c);
            assert!(!l.find_path(l.player_spawn, p).is_empty(), "{c:?}");
        }
        assert_ne!(l.exit, (0.0, 0.0));
        assert!(!l.find_path(l.player_spawn, l.exit).is_empty());
    }

    #[test]
    fn collision_keeps_bodies_out_of_walls() {
        let l = Level::default();
        let (x, z) = l.player_spawn;
        let (nx, _) = l.collide((x - 3.0, z), 0.45);
        assert!(nx >= x - 2.0 + 0.45 - 1e-3);
        // Deep inside a wall block is pushed to its surface.
        let p = l.collide(l.cell_to_world((0, 0)), 0.45);
        assert!(p != l.cell_to_world((0, 0)));
    }

    #[test]
    fn walls_and_pillars_block_sight() {
        let l = Level::default();
        assert!(l.line_of_sight(l.cell_to_world((1, 1)), l.cell_to_world((3, 1))));
        assert!(!l.line_of_sight(l.cell_to_world((3, 1)), l.cell_to_world((5, 1))));
        let pillar = l.cell_to_world((7, 7));
        assert_eq!(l.cell(7, 7), b'L');
        // Grazing a pillar corner must not slip between samples.
        assert!(!l.line_of_sight(
            (pillar.0 - 1.0, pillar.1 + 0.43),
            (pillar.0 + 1.0, pillar.1 + 0.46)
        ));
    }

    #[test]
    fn same_cell_path_still_steers_to_target() {
        let l = Level::default();
        let (x, z) = l.player_spawn;
        assert_eq!(l.find_path((x, z), (x + 1.0, z)), vec![(x + 1.0, z)]);
    }
}
