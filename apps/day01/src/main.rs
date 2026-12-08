use std::{cmp::Reverse, collections::HashMap};

use demo_core::{aoc::read_input, prelude::*};

const MARGIN: f32 = 20.0;
// Space above the bars for the status line and the top/bottom three.
const HEADER: f32 = 130.0;

struct Day01 {
    // Every line of the input, in order.
    ids: Vec<i64>,
    // Index of the next line to process.
    next: usize,
    // All distinct IDs in ascending order, so each one has a fixed x position.
    slots: Vec<i64>,
    // Counts so far; only contains IDs we have already seen.
    counts: HashMap<i64, u32>,
    // Highest final count, so the y scale stays the same throughout.
    max_count: u32,
    sorted: bool,
    stepper: Stepper,
}

impl Day01 {
    // IDs seen so far with their counts, highest count first. Ties are ordered by ID
    // to keep the result stable between frames.
    fn ranking(&self) -> Vec<(i64, u32)> {
        let mut ranked: Vec<_> = self.counts.iter().map(|(&id, &n)| (id, n)).collect();
        ranked.sort_by_key(|&(id, n)| (Reverse(n), id));
        ranked
    }
}

impl App for Day01 {
    fn init(_ctx: &mut Context) -> Result<Self> {
        let ids = parse_ids(&read_input(1)?);

        let mut final_counts = HashMap::new();
        for &id in &ids {
            final_counts
                .entry(id)
                .and_modify(|count| *count += 1)
                .or_insert(1);
        }
        let max_count = final_counts.values().copied().max().unwrap_or(1);
        let mut slots: Vec<i64> = final_counts.into_keys().collect();
        slots.sort();

        Ok(Self {
            ids,
            next: 0,
            slots,
            counts: HashMap::new(),
            max_count,
            sorted: false,
            stepper: Stepper::new(60.0),
        })
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) {
        if ctx.input.key_pressed(Key::KeyQ) {
            self.sorted = !self.sorted;
        }

        for _ in 0..self.stepper.update(&ctx.input, dt) {
            let Some(&id) = self.ids.get(self.next) else {
                break;
            };
            *self.counts.entry(id).or_insert(0) += 1;
            self.next += 1;
        }

        if self.next == self.ids.len() && !self.stepper.finished {
            self.stepper.finished = true;
            // The last frame may have asked for more steps than there were lines left.
            self.stepper.total_steps = self.next as u64;
            // Enable if results should be automatically sorted when finished.
            // self.sorted = true;
        }
    }

    fn draw(&mut self, ctx: &mut Context) {
        let ranked = self.ranking();
        let top = &ranked[..ranked.len().min(3)];
        // Skip the top three, so they stay green while there are fewer than six IDs.
        let rest = &ranked[top.len()..];
        let bottom = &rest[rest.len().saturating_sub(3)..];

        let baseline = ctx.height() - MARGIN;
        let slot_width = (ctx.width() - 2.0 * MARGIN) / self.slots.len() as f32;
        let unit_height = (baseline - HEADER).max(0.0) / self.max_count as f32;
        let current = self.next.checked_sub(1).map(|i| self.ids[i]);

        for (rank, &(id, count)) in ranked.iter().enumerate() {
            let slot = if self.sorted {
                rank
            } else {
                self.slots.binary_search(&id).unwrap()
            };
            let color = if rank < top.len() {
                Color::GREEN
            } else if rank >= ranked.len() - bottom.len() {
                Color::RED
            } else {
                Color::LIGHT_GRAY
            };

            let x = MARGIN + slot as f32 * slot_width;
            let height = count as f32 * unit_height;
            ctx.gfx
                .fill_rect(x, baseline - height, slot_width * 0.75, height, color);

            // Point at the bar that just grew.
            if !self.stepper.finished && current == Some(id) {
                let tip = vec2(x + slot_width * 0.375, baseline - height - 3.0);
                ctx.gfx.fill_triangle(
                    tip,
                    tip + vec2(-5.0, -10.0),
                    tip + vec2(5.0, -10.0),
                    Color::YELLOW,
                );
            }
        }

        self.stepper.draw_status(&mut ctx.gfx, MARGIN, 15.0);
        let view = if self.sorted { "count" } else { "ID" };
        ctx.gfx.text(
            &format!("[Q] ordered by {view}"),
            MARGIN,
            38.0,
            16.0,
            Color::LIGHT_GRAY,
        );
        ctx.gfx
            .text(&summary("Top 3", top), MARGIN, 64.0, 18.0, Color::GREEN);
        ctx.gfx
            .text(&summary("Bottom 3", bottom), MARGIN, 88.0, 18.0, Color::RED);
    }
}

// Example: Top 3: 12 (x5), 7 (x4), 30 (x4) | product 2520
fn summary(label: &str, entries: &[(i64, u32)]) -> String {
    if entries.is_empty() {
        return format!("{label}: -");
    }
    let list: Vec<String> = entries
        .iter()
        .map(|(id, count)| format!("{id} (x{count})"))
        .collect();
    let product: i64 = entries.iter().map(|(id, _)| id).product();
    format!("{label}: {} | product {product}", list.join(", "))
}

fn parse_ids(input: &str) -> Vec<i64> {
    input
        .lines()
        .map(|line| line.trim().parse().unwrap())
        .collect()
}

fn main() -> Result<()> {
    let input = read_input(1).unwrap();

    run_and_print_results(&input);

    run::<Day01>(WindowConfig::new("Day 01").with_size(1600, 800))
}

fn run_and_print_results(input: &str) {
    let mut id_count = HashMap::new();

    for id in parse_ids(input) {
        id_count
            .entry(id)
            .and_modify(|count| *count += 1)
            .or_insert(1);
    }

    let mut top_ids: Vec<(&i64, &i32)> = id_count.iter().collect();
    top_ids.sort_by(|a, b| b.1.cmp(a.1));

    let part_1_result = top_ids.iter().take(3).map(|entry| entry.0).product::<i64>();

    let part_2_result = top_ids
        .iter()
        .rev()
        .take(3)
        .map(|entry| entry.0)
        .product::<i64>();

    println!("Part 1: {}", part_1_result);
    println!("Part 2: {}", part_2_result);
}
