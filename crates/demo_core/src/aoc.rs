//! Helpers for puzzle apps (Advent of Code and similar): input files, 2D grids, and a
//! `Stepper` to run an algorithm a few steps per frame so you can watch it.

use anyhow::{Context as _, Result};

use crate::{
    assets::input_path,
    color::Color,
    input::{Input, Key},
    render2d::Renderer2D,
};

/// Read `inputs/dayNN.txt` (e.g. `read_input(5)` → `inputs/day05.txt`).
pub fn read_input(day: u32) -> Result<String> {
    read_input_file(format!("day{day:02}.txt"))
}

/// Read a file from the `inputs/` folder.
pub fn read_input_file(name: impl AsRef<std::path::Path>) -> Result<String> {
    let path = input_path(name);
    std::fs::read_to_string(&path).with_context(|| format!("failed to read {}", path.display()))
}

/// Offsets for the 4 orthogonal neighbors (up, right, down, left).
pub const DIRS4: [(i64, i64); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
/// Offsets for all 8 neighbors.
pub const DIRS8: [(i64, i64); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
];

/// Rectangular grid stored row by row. Coordinates are `i64` so neighbor math
/// can go out of bounds safely (`get` returns `None`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid<T> {
    pub width: usize,
    pub height: usize,
    pub cells: Vec<T>,
}

impl<T: Clone> Grid<T> {
    pub fn new(width: usize, height: usize, fill: T) -> Self {
        Self {
            width,
            height,
            cells: vec![fill; width * height],
        }
    }
}

impl<T> Grid<T> {
    /// Build from text, one row per line, mapping each character.
    pub fn parse_with(input: &str, f: impl Fn(char) -> T) -> Self {
        let rows: Vec<&str> = input
            .lines()
            .map(str::trim_end)
            .filter(|l| !l.is_empty())
            .collect();
        let width = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0);
        let mut cells = Vec::with_capacity(width * rows.len());
        for r in &rows {
            let mut n = 0;
            for c in r.chars() {
                cells.push(f(c));
                n += 1;
            }
            for _ in n..width {
                cells.push(f(' '));
            }
        }
        Self {
            width,
            height: rows.len(),
            cells,
        }
    }

    pub fn in_bounds(&self, x: i64, y: i64) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height
    }
    fn index(&self, x: i64, y: i64) -> Option<usize> {
        self.in_bounds(x, y)
            .then(|| y as usize * self.width + x as usize)
    }
    pub fn get(&self, x: i64, y: i64) -> Option<&T> {
        self.index(x, y).map(|i| &self.cells[i])
    }
    pub fn get_mut(&mut self, x: i64, y: i64) -> Option<&mut T> {
        self.index(x, y).map(|i| &mut self.cells[i])
    }
    /// Set a cell; out-of-bounds writes are ignored.
    pub fn set(&mut self, x: i64, y: i64, value: T) {
        if let Some(c) = self.get_mut(x, y) {
            *c = value;
        }
    }
    /// In-bounds orthogonal neighbors of (x, y).
    pub fn neighbors4(&self, x: i64, y: i64) -> impl Iterator<Item = (i64, i64)> + '_ {
        DIRS4
            .iter()
            .map(move |(dx, dy)| (x + dx, y + dy))
            .filter(|&(x, y)| self.in_bounds(x, y))
    }
    /// In-bounds neighbors of (x, y), including diagonals.
    pub fn neighbors8(&self, x: i64, y: i64) -> impl Iterator<Item = (i64, i64)> + '_ {
        DIRS8
            .iter()
            .map(move |(dx, dy)| (x + dx, y + dy))
            .filter(|&(x, y)| self.in_bounds(x, y))
    }
    /// Iterate `(x, y, &cell)` row by row.
    pub fn iter(&self) -> impl Iterator<Item = (i64, i64, &T)> {
        self.cells
            .iter()
            .enumerate()
            .map(|(i, c)| ((i % self.width) as i64, (i / self.width) as i64, c))
    }
    /// Position of the first cell matching `pred`.
    pub fn find(&self, pred: impl Fn(&T) -> bool) -> Option<(i64, i64)> {
        self.iter()
            .find(|(_, _, c)| pred(c))
            .map(|(x, y, _)| (x, y))
    }
}

impl Grid<char> {
    pub fn parse(input: &str) -> Self {
        Self::parse_with(input, |c| c)
    }
}

/// Runs an algorithm at a controllable speed, so you can watch it.
///
/// Call [`Stepper::update`] each frame; it returns how many steps to run this frame.
/// Keys: **Space** pause/resume, **Right** single step (while paused), **+/-** speed up/down.
#[derive(Clone, Debug)]
pub struct Stepper {
    pub paused: bool,
    pub steps_per_second: f32,
    /// Set this when the algorithm is done; `update` then returns 0.
    pub finished: bool,
    pub total_steps: u64,
    accumulator: f32,
}

impl Stepper {
    pub fn new(steps_per_second: f32) -> Self {
        Self {
            paused: false,
            steps_per_second,
            finished: false,
            total_steps: 0,
            accumulator: 0.0,
        }
    }

    pub fn update(&mut self, input: &Input, dt: f32) -> usize {
        if input.key_pressed(Key::Space) {
            self.paused = !self.paused;
        }
        if input.key_pressed(Key::KeyW)
            || input.key_pressed(Key::ArrowUp)
            || input.key_pressed(Key::NumpadAdd)
        {
            self.steps_per_second = (self.steps_per_second * 2.0).min(1_000_000.0);
        }
        if input.key_pressed(Key::KeyS)
            || input.key_pressed(Key::ArrowDown)
            || input.key_pressed(Key::NumpadSubtract)
        {
            self.steps_per_second = (self.steps_per_second / 2.0).max(0.25);
        }
        if self.finished {
            return 0;
        }
        let steps = if self.paused {
            self.accumulator = 0.0;
            usize::from(input.key_pressed(Key::KeyD) || input.key_pressed(Key::ArrowRight))
        } else {
            self.accumulator += dt * self.steps_per_second;
            let n = self.accumulator.floor();
            self.accumulator -= n;
            n as usize
        };
        self.total_steps += steps as u64;
        steps
    }

    /// Draw a one-line status + key help at (x, y).
    pub fn draw_status(&self, gfx: &mut Renderer2D, x: f32, y: f32) {
        let state = if self.finished {
            "finished"
        } else if self.paused {
            "paused"
        } else {
            "running"
        };
        let text = format!(
            "{state} | step {} | {} steps/s | [Space] pause  [Right/D] step  [Up/Down/W/S] speed",
            self.total_steps, self.steps_per_second
        );
        gfx.text(&text, x, y, 16.0, Color::LIGHT_GRAY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_parse_and_neighbors() {
        let g = Grid::parse("#.#\n...\n#S#\n");
        assert_eq!((g.width, g.height), (3, 3));
        assert_eq!(g.get(1, 2), Some(&'S'));
        assert_eq!(g.get(-1, 0), None);
        assert_eq!(g.find(|&c| c == 'S'), Some((1, 2)));
        assert_eq!(g.neighbors4(0, 0).count(), 2);
        assert_eq!(g.neighbors8(1, 1).count(), 8);
    }

    #[test]
    fn stepper_accumulates_steps() {
        let input = Input::default();
        let mut s = Stepper::new(10.0);
        let total: usize = (0..10).map(|_| s.update(&input, 0.1)).sum();
        assert_eq!(total, 10);
        s.paused = true;
        assert_eq!(s.update(&input, 1.0), 0);
    }
}
