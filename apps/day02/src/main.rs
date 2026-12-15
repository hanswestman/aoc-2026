use std::collections::HashMap;

use demo_core::{aoc::read_input, prelude::*};

const MARGIN: f32 = 20.0;
const WINDOW_WIDTH: u32 = 1280;
const WINDOW_HEIGHT: u32 = 720;

struct Day02 {
    colors: Vec<char>,
    colors_sorted: Vec<char>,
    next: usize,
    stepper: Stepper,
    waypoint_size: u32,
    grid: (u32, u32),
    waypoint_colors: Vec<Color>,
    part2: bool,
    part1_steps: u32,
    part2_steps: u32,
    current_color_index: u32,
}

impl App for Day02 {
    fn init(_ctx: &mut Context) -> Result<Self> {
        let colors: Vec<char> = read_input(2)?.chars().collect();
        let mut colors_sorted = colors.to_vec();
        let max_length = get_max_steps(&colors);
        let waypoint_size = get_waypoint_pixel_size(max_length as usize);
        let grid: (u32, u32) = (
            ((WINDOW_WIDTH - 2 * MARGIN as u32) / waypoint_size),
            ((WINDOW_HEIGHT - 2 * MARGIN as u32) / waypoint_size),
        );

        colors_sorted.sort_by_key(get_waypoint_sort_from_color);

        Ok(Self {
            colors,
            colors_sorted,
            next: 0,
            stepper: Stepper::new(60.0),
            waypoint_size,
            grid,
            waypoint_colors: vec![
                Color::RED,
                Color::ORANGE,
                Color::YELLOW,
                Color::GREEN,
                Color::BLUE,
                Color::PURPLE,
            ],
            part2: false,
            part1_steps: 0,
            part2_steps: 0,
            current_color_index: 0,
        })
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) {
        for _ in 0..self.stepper.update(&ctx.input, dt) {
            if self.next >= self.colors.len() {
                break;
            }

            let next_color = if self.part2 {
                &self.colors_sorted[self.next]
            } else {
                &self.colors[self.next]
            };

            let next_color_index = get_waypoint_index_from_color(next_color) as u32;
            let mut steps_taken: u32 = 0;

            if self.current_color_index == next_color_index {
                steps_taken += 6;
            } else if next_color_index > self.current_color_index {
                steps_taken += next_color_index - self.current_color_index;
            } else {
                steps_taken += (6 - self.current_color_index) + next_color_index;
            }

            self.current_color_index = next_color_index;

            if self.part2 {
                self.part2_steps += steps_taken;
            } else {
                self.part1_steps += steps_taken;
            }

            self.next += 1;
        }

        if self.next >= self.colors.len() && !self.part2 {
            self.part2 = true;
            self.next = 0;
            self.current_color_index = 0;
        }

        if self.part2 && self.next >= self.colors.len() && !self.stepper.finished {
            self.stepper.finished = true;
            // The last frame may have asked for more steps than there were lines left.
            self.stepper.total_steps = self.next as u64;
        }
    }

    fn draw(&mut self, ctx: &mut Context) {
        for y in 0..self.grid.1 {
            for x in 0..self.grid.0 {
                let waypoint_index = y * self.grid.0 + x;
                let waypoint_color = self.waypoint_colors[(waypoint_index % 6) as usize];

                ctx.gfx.fill_rect(
                    MARGIN + (x * self.waypoint_size) as f32,
                    MARGIN + (y * self.waypoint_size) as f32,
                    (self.waypoint_size - 1) as f32,
                    (self.waypoint_size - 1) as f32,
                    waypoint_color,
                );

                if self.part1_steps >= waypoint_index {
                    ctx.gfx.fill_rect(
                        MARGIN + (x * self.waypoint_size) as f32,
                        MARGIN + (y * self.waypoint_size) as f32,
                        (self.waypoint_size - 1) as f32,
                        (self.waypoint_size / 2) as f32,
                        Color::CYAN,
                    );
                }

                if self.part2_steps >= waypoint_index {
                    ctx.gfx.fill_rect(
                        MARGIN + (x * self.waypoint_size) as f32,
                        MARGIN + (y * self.waypoint_size + self.waypoint_size / 2) as f32,
                        (self.waypoint_size - 1) as f32,
                        (self.waypoint_size / 2) as f32,
                        Color::MAGENTA,
                    );
                }
            }
        }

        self.stepper.draw_status(&mut ctx.gfx, 1.0, 1.0);
        ctx.gfx.text(
            &format!(
                "Steps unsorted: {}, steps sorted: {}",
                self.part1_steps, self.part2_steps
            ),
            1.0,
            WINDOW_HEIGHT as f32 - 18.0,
            16.0,
            Color::WHITE,
        );
    }
}

fn main() -> Result<()> {
    let input = read_input(2).unwrap();

    run_and_print_results(&input);

    run::<Day02>(WindowConfig::new("Day 02").with_size(WINDOW_WIDTH, WINDOW_HEIGHT))
}

fn run_and_print_results(input: &str) {
    let mut colors: Vec<char> = input.chars().collect();

    let part1_steps = get_steps(&colors);

    colors.sort_by_key(get_waypoint_sort_from_color);

    let part2_steps = get_steps(&colors);

    println!("Part 1: {}", part1_steps);
    println!("Part 2: {}", part2_steps);
}

fn get_steps(colors: &[char]) -> i32 {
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

    steps_taken
}

fn get_max_steps(colors: &[char]) -> i32 {
    let mut sorted_colors = colors.to_vec();

    sorted_colors.sort_by_key(get_waypoint_sort_from_color);

    get_steps(&sorted_colors)
}

fn get_waypoint_index_from_color(color: &char) -> i32 {
    let waypoint_color_index =
        HashMap::from([('r', 0), ('o', 1), ('y', 2), ('g', 3), ('b', 4), ('v', 5)]);

    waypoint_color_index.get(color).cloned().unwrap()
}

fn get_waypoint_sort_from_color(color: &char) -> i32 {
    let waypoint_color_sort =
        HashMap::from([('r', 0), ('o', 5), ('y', 42), ('g', 3), ('b', 2), ('v', 1)]);

    waypoint_color_sort.get(color).cloned().unwrap()
}

fn get_waypoint_pixel_size(colors_length: usize) -> u32 {
    let total_pixels = (WINDOW_WIDTH - MARGIN as u32 * 2) * (WINDOW_HEIGHT - MARGIN as u32 * 2);
    let pixels_per_waypoint = total_pixels / (colors_length as u32);

    pixels_per_waypoint.isqrt()
}
