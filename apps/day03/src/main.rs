use std::cmp::min;

use demo_core::{aoc::read_input, prelude::*};

const MARGIN: f32 = 20.0;
const WINDOW_WIDTH: u32 = 1280;
const WINDOW_HEIGHT: u32 = 720;

struct Day03 {}

struct Square {
    x: i64,
    y: i64,
    size: u32,
}

impl App for Day03 {
    fn init(_ctx: &mut Context) -> Result<Self> {
        Ok(Self {})
    }

    fn update(&mut self, _ctx: &mut Context, _dt: f32) {
        //for _ in 0..self.stepper.update(&ctx.input, dt) {}
    }

    fn draw(&mut self, _ctx: &mut Context) {
        //self.stepper.draw_status(&mut ctx.gfx, 1.0, 1.0);
    }
}

fn main() -> Result<()> {
    let input = read_input(3).unwrap();

    run_and_print_results(&input);

    run::<Day03>(WindowConfig::new("Day 03").with_size(WINDOW_WIDTH, WINDOW_HEIGHT))
}

fn run_and_print_results(input: &str) {
    let part1_squares = get_squares(input);

    println!("Part 1: {}", part1_squares);
}

fn get_squares(input: &str) -> u32 {
    let grid = Grid::parse(input);
    let mut squares: u32 = 0;

    for y in 0..(grid.height - 1) {
        for x in 0..(grid.width - 1) {
            squares += get_squares_starting_at(&grid, x, y).len() as u32;
        }
    }

    squares
}

fn get_squares_starting_at(grid: &Grid<char>, x: i64, y: i64) -> Vec<Square> {
    if !grid.in_bounds(x + 1, y + 1) {
        return vec![];
    }

    let mut squares: Vec<Square> = Vec::new();

    for size in 1..min(grid.width - x, grid.height - y) {
        if grid.get(x, y).is_some_and(|ch| *ch == '#')
            && grid.get(x + size, y).is_some_and(|ch| *ch == '#')
            && grid.get(x, y + size).is_some_and(|ch| *ch == '#')
            && grid.get(x + size, y + size).is_some_and(|ch| *ch == '#')
        {
            squares.push(Square {
                x,
                y,
                size: size as u32,
            });
        }
    }

    squares
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_squares_empty_grid() {
        let input = "\
.....
.....
.....
.....
.....";
        assert_eq!(get_squares(input), 0);
    }

    #[test]
    fn get_squares_1() {
        let input1 = "\
#...#
.....
.....
.....
#...#";

        let input2 = "\
.#..#
.....
.....
.#..#
.....";

        let input3 = "\
.....
.....
.##..
.##..
.....";

        let input4 = "\
#.###
.##.#
##.##
.#.#.
.##.#";

        assert_eq!(get_squares(input1), 1);
        assert_eq!(get_squares(input2), 1);
        assert_eq!(get_squares(input3), 1);
        assert_eq!(get_squares(input4), 1);
    }

    #[test]
    fn get_squares_2() {
        let input1 = "\
#..#
.##.
.##.
#..#";

        let input2 = "\
#...#
.....
..#.#
.....
#.#.#";

        let input3 = "\
#...#..
.......
..#...#
.......
#...#..
.......
..#...#";

        let input4 = "\
.##..
.##.#
.....
#.##.
..##.";

        assert_eq!(get_squares(input1), 2);
        assert_eq!(get_squares(input2), 2);
        assert_eq!(get_squares(input3), 2);
        assert_eq!(get_squares(input4), 2);
    }

    #[test]
    fn get_squares_5() {
        let input = "\
#.#.#
.....
#.#.#
.....
#.#.#";
        assert_eq!(get_squares(input), 5);
    }

    #[test]
    fn get_squares_mixed_grid() {
        let input = "\
#####
#####
#####
#####
#####";
        assert_eq!(get_squares(input), 30);
    }
}
