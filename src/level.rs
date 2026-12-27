//! Floorplans: rooms, doors, collision, line of sight and pathfinding.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Metres along each side of a map cell.
pub const CELL: f32 = 3.0;
pub const WALL_H: f32 = 3.2;
/// Half the thickness of a door.
const DOOR_HALF: f32 = 0.08;

pub type Point = (f32, f32);
pub type Cell = (i32, i32);

pub fn dist(a: Point, b: Point) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Heading from `a` to `b`; yaw zero faces north, down -Z.
pub fn heading(a: Point, b: Point) -> f32 {
    (b.0 - a.0).atan2(-(b.1 - a.1))
}

/// The point `d` metres from `p` along `yaw`.
pub fn ahead(p: Point, yaw: f32, d: f32) -> Point {
    (p.0 + yaw.sin() * d, p.1 - yaw.cos() * d)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Point,
    pub max: Point,
}

impl Aabb {
    pub fn around((x, z): Point, hx: f32, hz: f32) -> Self {
        Aabb {
            min: (x - hx, z - hz),
            max: (x + hx, z + hz),
        }
    }

    /// Where along the segment from `a` to `b` it is entered, 0 to 1.
    pub fn crossing(&self, a: Point, b: Point) -> Option<f32> {
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        for (o, d, lo, hi) in [
            (a.0, b.0 - a.0, self.min.0, self.max.0),
            (a.1, b.1 - a.1, self.min.1, self.max.1),
        ] {
            if d.abs() < 1e-6 {
                if o < lo || o > hi {
                    return None;
                }
                continue;
            }
            let (u, v) = ((lo - o) / d, (hi - o) / d);
            t0 = t0.max(u.min(v));
            t1 = t1.min(u.max(v));
            if t0 > t1 {
                return None;
            }
        }
        Some(t0)
    }
}

#[derive(Clone, Debug)]
pub struct Door {
    pub cell: Cell,
    pub at: Point,
    /// Which key opens it, 0 to 2, until it has been unlocked.
    pub lock: Option<usize>,
    /// The way through runs east to west.
    pub east_west: bool,
    /// Shut at 0, wide at 1.
    pub swing: f32,
    pub open: bool,
}

impl Door {
    fn slab(&self) -> Aabb {
        let half = CELL / 2.0;
        if self.east_west {
            Aabb::around(self.at, DOOR_HALF, half)
        } else {
            Aabb::around(self.at, half, DOOR_HALF)
        }
    }
    /// Whether bodies, eyes and bullets are stopped.
    pub fn shut(&self) -> bool {
        self.swing < 0.6
    }
}

/// A character on the map that stands for something, in reading order.
#[derive(Clone, Copy, Debug)]
pub struct Marker {
    pub sign: u8,
    pub at: Point,
    pub cell: Cell,
}

pub struct Level {
    pub cols: i32,
    pub rows: i32,
    cells: Vec<u8>,
    /// Which room each cell is in; doors and walls are in none.
    rooms: Vec<u16>,
    safe: Vec<bool>,
    pub walls: Vec<Aabb>,
    /// Furniture: stops feet, not eyes or bullets.
    pub clutter: Vec<Aabb>,
    pub doors: Vec<Door>,
    pub markers: Vec<Marker>,
    pub start: Point,
    pub exit: Point,
}

/// Furniture signs and their half sizes.
fn footprint(sign: u8) -> Option<(f32, f32)> {
    Some(match sign {
        b'b' | b'g' => (0.5, 1.05),
        b'k' => (0.95, 0.45),
        b's' => (1.1, 0.3),
        b'l' => (1.1, 0.35),
        b'x' => (0.8, 0.8),
        b'v' => (0.7, 0.7),
        b'L' => (0.42, 0.42),
        b'&' => (0.7, 0.4),
        b'$' => (0.6, 0.35),
        b'f' => (0.9, 0.9),
        _ => return None,
    })
}

const NONE: u16 = u16::MAX;

impl Level {
    /// Signs: `#` wall, `.` floor, `,` open sky, `w` water, `P` start, `X` exit, `D` door,
    /// `A` `B` `C` locked doors, `$` save point (makes the room safe), `&` item
    /// box; furniture `b` bed, `g` gurney, `k` desk, `s` shelf, `l` lockers, `x`
    /// crates, `v` tank, `L` pillar, `f` flesh, `h` corpse; and markers matched
    /// in reading order with the chapter's lists: `i` item, `n` file, `e` enemy,
    /// `t` event, `a` `c` `j` keys.
    pub fn new(grid: &[&str]) -> Self {
        let rows = grid.len() as i32;
        let cols = grid.iter().map(|r| r.len()).max().unwrap_or(0) as i32;
        let cells: Vec<u8> = grid
            .iter()
            .flat_map(|r| {
                let short = cols as usize - r.len();
                r.bytes().chain(std::iter::repeat_n(b'#', short))
            })
            .collect();
        let mut level = Level {
            cols,
            rows,
            rooms: vec![NONE; cells.len()],
            safe: Vec::new(),
            cells,
            walls: Vec::new(),
            clutter: Vec::new(),
            doors: Vec::new(),
            markers: Vec::new(),
            start: (0.0, 0.0),
            exit: (0.0, 0.0),
        };
        for r in 0..rows {
            for c in 0..cols {
                level.read((c, r));
            }
        }
        level.find_rooms();
        level
    }

    fn read(&mut self, cell: Cell) {
        let at = self.center(cell);
        let sign = self.sign(cell);
        match sign {
            b'#' => {
                // Walls nobody can reach are left out.
                let near = |(dc, dr): (i32, i32)| self.open((cell.0 + dc, cell.1 + dr));
                let around = (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a, b)));
                if around.into_iter().any(near) {
                    self.walls
                        .push(Aabb::around(at, CELL / 2.0, CELL / 2.0));
                }
            }
            b'D' | b'A' | b'B' | b'C' => {
                let lock = (sign != b'D').then(|| usize::from(sign - b'A'));
                let east_west = self.open((cell.0 - 1, cell.1)) && self.open((cell.0 + 1, cell.1));
                self.doors.push(Door {
                    cell,
                    at,
                    lock,
                    east_west,
                    swing: 0.0,
                    open: false,
                });
            }
            b'P' => self.start = at,
            b'X' => self.exit = at,
            b'.' | b'w' | b',' => {}
            _ => self.markers.push(Marker { sign, at, cell }),
        }
        if let Some((hx, hz)) = footprint(sign) {
            let b = Aabb::around(at, hx, hz);
            if sign == b'L' {
                self.walls.push(b);
            } else {
                self.clutter.push(b);
            }
        }
    }

    fn find_rooms(&mut self) {
        for start in 0..self.cells.len() {
            let cell = (start as i32 % self.cols, start as i32 / self.cols);
            if self.rooms[start] != NONE || !self.open(cell) || self.is_door(cell) {
                continue;
            }
            let id = self.safe.len() as u16;
            let mut safe = false;
            let mut todo = vec![cell];
            while let Some(c) = todo.pop() {
                if !self.open(c) || self.is_door(c) || self.rooms[self.index(c)] != NONE {
                    continue;
                }
                let i = self.index(c);
                self.rooms[i] = id;
                safe |= self.cells[i] == b'$';
                todo.extend([(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(a, b)| (c.0 + a, c.1 + b)));
            }
            self.safe.push(safe);
        }
    }

    fn index(&self, c: Cell) -> usize {
        (c.1 * self.cols + c.0) as usize
    }

    /// Character at a cell; anything outside the map is a wall.
    pub fn sign(&self, c: Cell) -> u8 {
        if c.0 < 0 || c.1 < 0 || c.0 >= self.cols || c.1 >= self.rows {
            b'#'
        } else {
            self.cells[self.index(c)]
        }
    }

    pub fn open(&self, c: Cell) -> bool {
        self.sign(c) != b'#'
    }

    fn is_door(&self, c: Cell) -> bool {
        matches!(self.sign(c), b'D' | b'A' | b'B' | b'C')
    }

    /// The room a cell belongs to; `None` in walls and doorways.
    pub fn room(&self, c: Cell) -> Option<u16> {
        if !self.open(c) {
            return None;
        }
        Some(self.rooms[self.index(c)]).filter(|&r| r != NONE)
    }

    /// Whether a place is in a room with a save point.
    pub fn is_safe(&self, at: Point) -> bool {
        self.room(self.cell(at))
            .is_some_and(|r| self.safe[usize::from(r)])
    }

    pub fn center(&self, (c, r): Cell) -> Point {
        (
            (c as f32 + 0.5 - self.cols as f32 * 0.5) * CELL,
            (r as f32 + 0.5 - self.rows as f32 * 0.5) * CELL,
        )
    }

    pub fn cell(&self, (x, z): Point) -> Cell {
        let c = (x / CELL + self.cols as f32 * 0.5).floor() as i32;
        let r = (z / CELL + self.rows as f32 * 0.5).floor() as i32;
        (c.clamp(0, self.cols - 1), r.clamp(0, self.rows - 1))
    }

    pub fn wet(&self, at: Point) -> bool {
        self.sign(self.cell(at)) == b'w'
    }

    /// Moves doors that are swinging.
    pub fn update(&mut self, dt: f32) {
        for d in &mut self.doors {
            let goal = f32::from(d.open);
            d.swing += (goal - d.swing).clamp(-dt * 2.5, dt * 2.5);
        }
    }

    /// The nearest door within `reach`.
    pub fn door_near(&self, at: Point, reach: f32) -> Option<usize> {
        (0..self.doors.len())
            .filter(|&i| dist(self.doors[i].at, at) < reach)
            .min_by(|&a, &b| dist(self.doors[a].at, at).total_cmp(&dist(self.doors[b].at, at)))
    }

    /// Pushes a circular hitbox out of walls, shut doors and furniture.
    pub fn collide(&self, mut p: Point, radius: f32) -> Point {
        for _ in 0..2 {
            for b in self.walls.iter().chain(&self.clutter) {
                p = push_out(b, p, radius);
            }
            for d in self.doors.iter().filter(|d| d.shut()) {
                p = push_out(&d.slab(), p, radius);
            }
        }
        p
    }

    /// How far along the way from `a` to `b` the first wall or shut door is, 0 to 1.
    pub fn first_wall(&self, a: Point, b: Point) -> Option<f32> {
        let doors = self
            .doors
            .iter()
            .filter(|d| d.shut())
            .filter_map(|d| d.slab().crossing(a, b));
        self.walls
            .iter()
            .filter_map(|w| w.crossing(a, b))
            .chain(doors)
            .min_by(f32::total_cmp)
    }

    pub fn line_of_sight(&self, a: Point, b: Point) -> bool {
        self.first_wall(a, b).is_none()
    }

    /// The way to look from `at` so the view is down a passage, not at a wall.
    pub fn open_heading(&self, at: Point) -> f32 {
        let (c, r) = self.cell(at);
        let run = |(dc, dr): (i32, i32)| {
            (1..7)
                .take_while(|&i| self.open((c + dc * i, r + dr * i)))
                .count()
        };
        // East, south, west, north; the longest wins.
        [(1, 0), (0, 1), (-1, 0), (0, -1)]
            .into_iter()
            .enumerate()
            .max_by_key(|&(i, d)| (run(d), 4 - i))
            .map_or(0.0, |(i, _)| (i as f32 + 1.0) * std::f32::consts::FRAC_PI_2)
    }

    /// Whether feet can cross a cell without squeezing round furniture.
    pub fn clear(&self, c: Cell) -> bool {
        self.open(c) && footprint(self.sign(c)).is_none()
    }

    /// Cells `from` can walk to with the keys in `keys`.
    pub fn reachable(&self, from: Point, keys: &[bool; 3]) -> Vec<Cell> {
        let mut seen = vec![false; self.cells.len()];
        let mut todo = vec![self.cell(from)];
        let mut out = Vec::new();
        while let Some(c) = todo.pop() {
            let locked = self
                .doors
                .iter()
                .any(|d| d.cell == c && d.lock.is_some_and(|k| !keys[k]));
            if !self.open(c) || seen[self.index(c)] || locked {
                continue;
            }
            let i = self.index(c);
            seen[i] = true;
            out.push(c);
            // Furniture can be reached but not walked through.
            if self.clear(c) || c == self.cell(from) {
                todo.extend([(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(a, b)| (c.0 + a, c.1 + b)));
            }
        }
        out
    }

    /// Whether an enemy may walk through a cell.
    fn foe_can_enter(&self, c: Cell) -> bool {
        self.clear(c)
            && !self
                .room(c)
                .is_some_and(|r| self.safe[usize::from(r)])
            && !self
                .doors
                .iter()
                .any(|d| d.cell == c && d.lock.is_some())
    }

    /// A random open cell for an enemy, more than 6 m from `avoid` when it can be.
    pub fn random_point(&self, rng: &mut fastrand::Rng, near: Point, avoid: Point) -> Point {
        let (c, r) = self.cell(near);
        for _ in 0..24 {
            let cell = (c + rng.i32(-5..=5), r + rng.i32(-5..=5));
            let p = self.center(cell);
            if self.foe_can_enter(cell) && dist(p, avoid) > 6.0 {
                return p;
            }
        }
        near
    }

    /// The way for an enemy, as waypoints after the start cell. Shut doors cost
    /// extra; locked doors and safe rooms are never crossed. Empty if there is none.
    pub fn find_path(&self, from: Point, to: Point) -> Vec<Point> {
        let (start, goal) = (self.cell(from), self.cell(to));
        if start == goal {
            return vec![self.collide(to, 0.4)];
        }
        let steps = |c: Cell| (c.0 - goal.0).unsigned_abs() + (c.1 - goal.1).unsigned_abs();
        let mut cost = vec![u32::MAX; self.cells.len()];
        let mut prev = vec![None; self.cells.len()];
        cost[self.index(start)] = 0;
        let mut open = BinaryHeap::from([Reverse((steps(start), start))]);
        while let Some(Reverse((_, cur))) = open.pop() {
            if cur == goal {
                let mut path = Vec::new();
                let mut c = cur;
                while let Some(p) = prev[self.index(c)] {
                    path.push(self.center(c));
                    c = p;
                }
                path.reverse();
                return path;
            }
            for (dc, dr) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let next = (cur.0 + dc, cur.1 + dr);
                // The goal may hold furniture the player stands beside.
                if !self.foe_can_enter(next) && !(next == goal && self.open(next)) {
                    continue;
                }
                let door = self.doors.iter().any(|d| d.cell == next && d.shut());
                let total = cost[self.index(cur)] + if door { 4 } else { 1 };
                let i = self.index(next);
                if total < cost[i] {
                    cost[i] = total;
                    prev[i] = Some(cur);
                    open.push(Reverse((total + steps(next), next)));
                }
            }
        }
        Vec::new()
    }

    /// The largest open box around a cell, which is as far as a lamp there reaches.
    pub fn lit_box(&self, cell: Cell) -> (Point, Point) {
        let room = self.room(cell);
        let (mut lo, mut hi) = (cell, cell);
        let mut growing = [true; 4];
        while growing.iter().any(|&g| g) {
            for (side, grows) in growing.iter_mut().enumerate() {
                if !*grows {
                    continue;
                }
                let (mut l, mut h) = (lo, hi);
                match side {
                    0 => l.0 -= 1,
                    1 => h.0 += 1,
                    2 => l.1 -= 1,
                    _ => h.1 += 1,
                }
                let full = (l.0..=h.0).all(|c| (l.1..=h.1).all(|r| self.room((c, r)) == room));
                if full && h.0 - l.0 < 9 && h.1 - l.1 < 9 {
                    (lo, hi) = (l, h);
                } else {
                    *grows = false;
                }
            }
        }
        let (a, b) = (self.center(lo), self.center(hi));
        let half = CELL / 2.0;
        ((a.0 - half, a.1 - half), (b.0 + half, b.1 + half))
    }
}

fn push_out(b: &Aabb, (x, z): Point, radius: f32) -> Point {
    let dx = x - x.clamp(b.min.0, b.max.0);
    let dz = z - z.clamp(b.min.1, b.max.1);
    let d2 = dx * dx + dz * dz;
    if d2 >= radius * radius {
        return (x, z);
    }
    if d2 > 1e-8 {
        let d = d2.sqrt();
        return (x + dx / d * (radius - d), z + dz / d * (radius - d));
    }
    // Centre inside the box: leave by the shallowest side.
    let ways = [
        (x - b.min.0, (b.min.0 - radius, z)),
        (b.max.0 - x, (b.max.0 + radius, z)),
        (z - b.min.1, (x, b.min.1 - radius)),
        (b.max.1 - z, (x, b.max.1 + radius)),
    ];
    ways.into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or((x, z), |(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level() -> Level {
        Level::new(&[
            "#########",
            "#P..A..i#",
            "#.#.#...#",
            "#a..D..$#",
            "#########",
        ])
    }

    #[test]
    fn doors_block_until_opened() {
        let mut l = level();
        let (a, b) = (l.center((3, 1)), l.center((5, 1)));
        assert!(!l.line_of_sight(a, b));
        assert!(l.collide(l.doors[0].at, 0.4) != l.doors[0].at);
        l.doors[0].lock = None;
        l.doors[0].open = true;
        for _ in 0..60 {
            l.update(1.0 / 60.0);
        }
        assert!(l.line_of_sight(a, b));
        assert_eq!(l.collide(l.doors[0].at, 0.4), l.doors[0].at);
    }

    #[test]
    fn enemies_stay_out_of_safe_rooms_and_locked_doors() {
        let l = level();
        assert!(l.is_safe(l.center((6, 2))));
        assert!(!l.is_safe(l.start));
        assert!(l.find_path(l.start, l.center((6, 2))).is_empty());
        assert!(!l.find_path(l.start, l.center((3, 3))).is_empty());
    }

    #[test]
    fn keys_open_the_way() {
        let l = level();
        let item = (7, 1);
        assert!(l.reachable(l.start, &[false; 3]).contains(&item));
        let shut = Level::new(&["#####", "#PAi#", "#####"]);
        assert!(!shut.reachable(shut.start, &[false; 3]).contains(&(3, 1)));
        assert!(shut.reachable(shut.start, &[true; 3]).contains(&(3, 1)));
    }

    #[test]
    fn a_lamp_is_kept_inside_its_room() {
        let l = level();
        let (lo, hi) = l.lit_box((6, 2));
        assert_eq!((lo, hi.0), (
            (l.center((5, 1)).0 - 1.5, l.center((5, 1)).1 - 1.5),
            l.center((7, 1)).0 + 1.5
        ));
    }
}
