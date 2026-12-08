use std::collections::HashSet;

use glam::{vec2, Vec2};
use winit::{
    event::{ElementState, MouseScrollDelta, WindowEvent},
    keyboard::PhysicalKey,
};

/// Physical key codes (layout independent: `Key::KeyW` is the key where W is on a US keyboard).
pub use winit::keyboard::KeyCode as Key;
pub use winit::event::MouseButton;

/// Keyboard and mouse state. "pressed"/"released" are true only during the frame it happened.
/// Mouse positions are in logical pixels, the same units as the 2D renderer.
#[derive(Default)]
pub struct Input {
    keys_down: HashSet<Key>,
    keys_pressed: HashSet<Key>,
    keys_released: HashSet<Key>,
    buttons_down: HashSet<MouseButton>,
    buttons_pressed: HashSet<MouseButton>,
    buttons_released: HashSet<MouseButton>,
    mouse_pos: Vec2,
    mouse_delta: Vec2,
    scroll: f32,
}

impl Input {
    pub fn key_down(&self, key: Key) -> bool {
        self.keys_down.contains(&key)
    }
    pub fn key_pressed(&self, key: Key) -> bool {
        self.keys_pressed.contains(&key)
    }
    pub fn key_released(&self, key: Key) -> bool {
        self.keys_released.contains(&key)
    }
    pub fn mouse_down(&self, button: MouseButton) -> bool {
        self.buttons_down.contains(&button)
    }
    pub fn mouse_pressed(&self, button: MouseButton) -> bool {
        self.buttons_pressed.contains(&button)
    }
    pub fn mouse_released(&self, button: MouseButton) -> bool {
        self.buttons_released.contains(&button)
    }
    pub fn mouse_position(&self) -> Vec2 {
        self.mouse_pos
    }
    /// Mouse movement since last frame.
    pub fn mouse_delta(&self) -> Vec2 {
        self.mouse_delta
    }
    /// Scroll wheel movement since last frame (positive = away from the user), in "lines".
    pub fn scroll_delta(&self) -> f32 {
        self.scroll
    }

    pub(crate) fn handle_event(&mut self, event: &WindowEvent, scale_factor: f32) {
        match event {
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    match event.state {
                        ElementState::Pressed => {
                            if !event.repeat {
                                self.keys_pressed.insert(code);
                            }
                            self.keys_down.insert(code);
                        }
                        ElementState::Released => {
                            self.keys_down.remove(&code);
                            self.keys_released.insert(code);
                        }
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => match state {
                ElementState::Pressed => {
                    self.buttons_down.insert(*button);
                    self.buttons_pressed.insert(*button);
                }
                ElementState::Released => {
                    self.buttons_down.remove(button);
                    self.buttons_released.insert(*button);
                }
            },
            WindowEvent::CursorMoved { position, .. } => {
                let p = vec2(position.x as f32, position.y as f32) / scale_factor;
                self.mouse_delta += p - self.mouse_pos;
                self.mouse_pos = p;
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.scroll += match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 50.0,
                };
            }
            WindowEvent::Focused(false) => {
                self.keys_down.clear();
                self.buttons_down.clear();
            }
            _ => {}
        }
    }

    pub(crate) fn end_frame(&mut self) {
        self.keys_pressed.clear();
        self.keys_released.clear();
        self.buttons_pressed.clear();
        self.buttons_released.clear();
        self.mouse_delta = Vec2::ZERO;
        self.scroll = 0.0;
    }
}
