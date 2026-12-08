use std::{path::Path, rc::Rc, sync::Arc};

use anyhow::Result;
use glam::{vec2, Vec2};
use winit::{event::WindowEvent, window::Window};

use crate::{
    assets::asset_path,
    color::Color,
    gl::texture::{Texture, TextureOptions},
    input::Input,
    render2d::Renderer2D,
    render3d::{Mesh, Renderer3D},
};

/// Implement this for each demo app, then call [`run`] from `main`.
pub trait App: Sized + 'static {
    /// Called once when the window and OpenGL are ready. Load textures/meshes here.
    fn init(ctx: &mut Context) -> Result<Self>;

    /// Called every frame before `draw`. `dt` is the frame time in seconds.
    fn update(&mut self, _ctx: &mut Context, _dt: f32) {}

    /// Draw with `ctx.gfx` (2D) and `ctx.gfx3d` (3D). The 3D scene is rendered first,
    /// 2D on top of it.
    fn draw(&mut self, ctx: &mut Context);

    /// Raw window events, for anything `ctx.input` doesn't cover.
    fn event(&mut self, _ctx: &mut Context, _event: &WindowEvent) {}
}

#[derive(Clone, Debug)]
pub struct WindowConfig {
    pub title: String,
    /// Initial size in logical pixels.
    pub width: u32,
    pub height: u32,
    pub resizable: bool,
    pub vsync: bool,
    /// Multisample anti-aliasing samples (0 = off). The closest supported value is used.
    pub msaa: u8,
    /// Close the window when Escape is pressed.
    pub exit_on_escape: bool,
}

impl WindowConfig {
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), ..Default::default() }
    }
    pub fn with_size(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "Demo".into(),
            width: 1280,
            height: 720,
            resizable: true,
            vsync: true,
            msaa: 4,
            exit_on_escape: true,
        }
    }
}

/// Everything an app can use while running.
pub struct Context {
    /// 2D drawing: shapes, images, text.
    pub gfx: Renderer2D,
    /// 3D drawing: meshes, camera, lights.
    pub gfx3d: Renderer3D,
    pub input: Input,
    /// Background color the screen is cleared to each frame.
    pub clear_color: Color,
    pub(crate) gl: Rc<glow::Context>,
    pub(crate) window: Arc<Window>,
    pub(crate) size: Vec2,
    pub(crate) scale_factor: f32,
    pub(crate) time: f64,
    pub(crate) fps: f32,
    pub(crate) quit: bool,
}

impl Context {
    /// Raw OpenGL context (via `glow`) for custom rendering or creating meshes/textures.
    pub fn gl(&self) -> &Rc<glow::Context> {
        &self.gl
    }
    /// Window size in logical pixels.
    pub fn size(&self) -> Vec2 {
        self.size
    }
    pub fn width(&self) -> f32 {
        self.size.x
    }
    pub fn height(&self) -> f32 {
        self.size.y
    }
    pub fn center(&self) -> Vec2 {
        self.size / 2.0
    }
    /// Physical pixels per logical pixel (e.g. 1.5 with 150% Windows display scaling).
    pub fn scale_factor(&self) -> f32 {
        self.scale_factor
    }
    /// Seconds since the app started.
    pub fn time(&self) -> f64 {
        self.time
    }
    /// Smoothed frames per second.
    pub fn fps(&self) -> f32 {
        self.fps
    }
    pub fn set_title(&self, title: &str) {
        self.window.set_title(title);
    }
    /// Close the window at the end of this frame.
    pub fn quit(&mut self) {
        self.quit = true;
    }

    /// Load a PNG/JPEG. Relative paths are looked up in the `assets/` folder.
    pub fn load_texture(&self, path: impl AsRef<Path>) -> Result<Texture> {
        self.load_texture_ex(path, TextureOptions::default())
    }

    pub fn load_texture_ex(&self, path: impl AsRef<Path>, opts: TextureOptions) -> Result<Texture> {
        Texture::from_file(&self.gl, asset_path(path), opts)
    }

    /// Create a texture from raw RGBA8 pixels (e.g. generated at runtime).
    pub fn texture_from_rgba8(&self, width: u32, height: u32, rgba: &[u8], opts: TextureOptions) -> Result<Texture> {
        Texture::from_rgba8(&self.gl, width, height, rgba, opts)
    }

    /// Load all objects of an OBJ file. Relative paths are looked up in the `assets/` folder.
    pub fn load_obj(&self, path: impl AsRef<Path>) -> Result<Vec<Mesh>> {
        Mesh::load_obj(&self.gl, asset_path(path))
    }

    pub(crate) fn new(gl: Rc<glow::Context>, window: Arc<Window>) -> Result<Self> {
        let white = Texture::from_rgba8(&gl, 1, 1, &[255; 4], TextureOptions { mipmaps: false, ..Default::default() })?;
        let scale_factor = window.scale_factor() as f32;
        let phys = window.inner_size();
        Ok(Self {
            gfx: Renderer2D::new(&gl, white.clone())?,
            gfx3d: Renderer3D::new(&gl, white)?,
            input: Input::default(),
            clear_color: Color::rgb(0.08, 0.09, 0.11),
            size: vec2(phys.width as f32, phys.height as f32) / scale_factor,
            scale_factor,
            time: 0.0,
            fps: 0.0,
            quit: false,
            gl,
            window,
        })
    }
}

/// Open a window and run the app until it is closed.
pub fn run<A: App>(config: WindowConfig) -> Result<()> {
    crate::window::run::<A>(config)
}
