//! Shared code for the small demo / visualization apps.
//!
//! An app implements [`App`] and calls [`run`]. Each frame it gets a [`Context`] with:
//! - `ctx.gfx`   – the 2D renderer (shapes, images, text, transform stack)
//! - `ctx.gfx3d` – the 3D renderer (meshes, materials, camera, lights)
//! - `ctx.input` – keyboard and mouse state

pub mod aoc;
pub mod app;
pub mod assets;
pub mod color;
pub mod gl;
pub mod input;
pub mod render2d;
pub mod render3d;
mod text;
mod window;

pub use anyhow;
pub use glam;
pub use glow;
pub use winit;

pub use app::{run, App, Context, WindowConfig};
pub use color::Color;
pub use gl::shader::Shader;
pub use gl::texture::{Filter, Texture, TextureOptions};
pub use input::{Input, Key, MouseButton};
pub use render2d::{Camera2D, ImageParams, Rect, Renderer2D, TextParams};
pub use render3d::{Camera3D, Light, Material, Mesh, OrbitCamera, Renderer3D, Transform, Vertex3D};

/// `use demo_core::prelude::*;` brings in everything a typical app needs.
pub mod prelude {
    pub use crate::aoc::{Grid, Stepper};
    pub use crate::{
        run, App, Camera2D, Camera3D, Color, Context, Filter, ImageParams, Input, Key, Light, Material,
        Mesh, MouseButton, OrbitCamera, Rect, TextParams, Texture, TextureOptions, Transform,
        WindowConfig,
    };
    pub use anyhow::Result;
    pub use glam::{vec2, vec3, Mat4, Quat, Vec2, Vec3};
    pub use std::f32::consts::{PI, TAU};
}
