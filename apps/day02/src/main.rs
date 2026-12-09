use std::collections::HashMap;

use demo_core::{aoc::read_input, prelude::*};

const MARGIN: f32 = 20.0;

struct Day02 {}

impl App for Day02 {
    fn init(_ctx: &mut Context) -> Result<Self> {
        Ok(Self {})
    }

    fn update(&mut self, _ctx: &mut Context, _dt: f32) {}

    fn draw(&mut self, ctx: &mut Context) {
        ctx.gfx.text("Day 02", MARGIN, MARGIN, 18.0, Color::WHITE);
    }
}

fn main() -> Result<()> {
    let input = read_input(2).unwrap();

    run_and_print_results(&input);

    run::<Day02>(WindowConfig::new("Day 02").with_size(1200, 800))
}

fn run_and_print_results(input: &str) {
    let colors: Vec<char> = input.chars().collect();
    let mut steps_taken = 0;
    let mut current_color_index = 0;

    for next_color in colors.iter() {
        let next_color_index = get_waypoint_index_from_color(next_color);

        if current_color_index == next_color_index {
            steps_taken += 6;
        } else if next_color_index > current_color_index {
            steps_taken += next_color_index - current_color_index;
        } else {
            steps_taken += (6 - current_color_index) + next_color_index;
        }

        current_color_index = next_color_index;
    }

    println!("Part 1: {}", steps_taken);
}

fn get_waypoint_index_from_color(color: &char) -> i32 {
    let waypoint_color_index =
        HashMap::from([('r', 0), ('o', 1), ('y', 2), ('g', 3), ('b', 4), ('v', 5)]);

    waypoint_color_index.get(color).cloned().unwrap()
}
