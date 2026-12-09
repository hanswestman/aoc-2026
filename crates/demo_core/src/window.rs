//! Window + OpenGL context creation and the main loop (winit 0.30 + glutin 0.32).

use std::{
    num::NonZeroU32,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::Instant,
};

use anyhow::{anyhow, Result};
use glam::vec2;
use glow::HasContext;
use glutin::{
    config::{Config, ConfigTemplateBuilder, GlConfig},
    context::{
        ContextApi, ContextAttributesBuilder, GlProfile, NotCurrentGlContext,
        PossiblyCurrentContext, Version,
    },
    display::{GetGlDisplay, GlDisplay},
    surface::{GlSurface, Surface, SwapInterval, WindowSurface},
};
use glutin_winit::{DisplayBuilder, GlWindow};
use raw_window_handle::HasWindowHandle;
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

use crate::app::{App, Context, WindowConfig};

// Field order matters: fields drop top to bottom, so GL resources (in `ctx`) are freed
// while the GL context still exists.
struct Running<A> {
    app: A,
    ctx: Context,
    surface: Surface<WindowSurface>,
    gl_context: PossiblyCurrentContext,
    _window: Arc<Window>,
    last_frame: Instant,
    frame_count: u64,
    app_name: String,
    /// From env `DEMO_SCREENSHOT=path.png[:frame]`: save that frame, then quit (for testing).
    auto_screenshot: Option<(PathBuf, u64)>,
}

struct Runner<A> {
    config: WindowConfig,
    running: Option<Running<A>>,
    error: Option<anyhow::Error>,
}

pub(crate) fn run<A: App>(config: WindowConfig) -> Result<()> {
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut runner = Runner::<A> {
        config,
        running: None,
        error: None,
    };
    event_loop.run_app(&mut runner)?;
    match runner.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

impl<A: App> Runner<A> {
    fn create(&self, event_loop: &ActiveEventLoop) -> Result<Running<A>> {
        let cfg = &self.config;
        let attrs = Window::default_attributes()
            .with_title(&cfg.title)
            .with_inner_size(LogicalSize::new(cfg.width, cfg.height))
            .with_resizable(cfg.resizable);

        let template = ConfigTemplateBuilder::new()
            .with_alpha_size(8)
            .with_depth_size(24);
        let wanted_samples = cfg.msaa;
        let (window, gl_config) = DisplayBuilder::new()
            .with_window_attributes(Some(attrs))
            .build(event_loop, template, |configs| {
                pick_config(configs, wanted_samples)
            })
            .map_err(|e| anyhow!("failed to create window/OpenGL config: {e}"))?;
        let window = Arc::new(window.ok_or_else(|| anyhow!("no window was created"))?);

        let raw_handle = window.window_handle().ok().map(|h| h.as_raw());
        let display = gl_config.display();
        let context_attrs = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
            .with_profile(GlProfile::Core)
            .build(raw_handle);
        let not_current = unsafe { display.create_context(&gl_config, &context_attrs) }
            .map_err(|e| anyhow!("OpenGL 3.3 core is not available: {e}"))?;

        let surface_attrs = window.build_surface_attributes(Default::default())?;
        let surface = unsafe { display.create_window_surface(&gl_config, &surface_attrs)? };
        let gl_context = not_current.make_current(&surface)?;
        let interval = if cfg.vsync {
            SwapInterval::Wait(NonZeroU32::MIN)
        } else {
            SwapInterval::DontWait
        };
        if let Err(e) = surface.set_swap_interval(&gl_context, interval) {
            eprintln!("warning: could not set vsync: {e}");
        }

        let gl =
            unsafe { glow::Context::from_loader_function_cstr(|s| display.get_proc_address(s)) };
        unsafe {
            if gl_config.num_samples() > 0 {
                gl.enable(glow::MULTISAMPLE);
            }
            /*
            eprintln!(
                "OpenGL: {} ({}), MSAA x{}",
                gl.get_parameter_string(glow::VERSION),
                gl.get_parameter_string(glow::RENDERER),
                gl_config.num_samples()
            );
            */
        }
        let gl = Rc::new(gl);

        let mut ctx = Context::new(gl, window.clone())?;
        let app = A::init(&mut ctx)?;
        let app_name = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "app".into());
        let auto_screenshot =
            std::env::var("DEMO_SCREENSHOT")
                .ok()
                .map(|v| match v.rsplit_once(':') {
                    Some((path, frame)) if frame.parse::<u64>().is_ok() => {
                        (PathBuf::from(path), frame.parse().unwrap())
                    }
                    _ => (PathBuf::from(v), 60),
                });
        Ok(Running {
            app,
            ctx,
            surface,
            gl_context,
            _window: window,
            last_frame: Instant::now(),
            frame_count: 0,
            app_name,
            auto_screenshot,
        })
    }
}

/// Prefer the config whose sample count is closest to `wanted` (without going over).
fn pick_config(configs: Box<dyn Iterator<Item = Config> + '_>, wanted: u8) -> Config {
    configs
        .max_by_key(|c| {
            let s = c.num_samples();
            (
                s <= wanted,
                if s <= wanted { s as i32 } else { -(s as i32) },
            )
        })
        .expect("no OpenGL configs available")
}

impl<A: App> Running<A> {
    fn frame(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(0.1);
        self.last_frame = now;
        let ctx = &mut self.ctx;
        ctx.time += dt as f64;
        if dt > 0.0 {
            let instant_fps = 1.0 / dt;
            ctx.fps = if ctx.fps == 0.0 {
                instant_fps
            } else {
                ctx.fps * 0.95 + instant_fps * 0.05
            };
        }

        let phys = self._window.inner_size();
        ctx.gfx.begin_frame(ctx.size, ctx.scale_factor);
        ctx.gfx3d.begin_frame();

        self.app.update(ctx, dt);

        let c = ctx.clear_color;
        unsafe {
            let gl = &ctx.gl;
            gl.viewport(0, 0, phys.width as i32, phys.height as i32);
            gl.clear_color(c.r, c.g, c.b, c.a);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }

        self.app.draw(ctx);

        ctx.gfx3d.flush(ctx.size.x / ctx.size.y.max(1.0));
        ctx.gfx.flush();

        self.frame_count += 1;
        if ctx.input.key_pressed(KeyCode::F12) {
            let name = format!("screenshots/{}-{}.png", self.app_name, self.frame_count);
            self.save_screenshot(
                &crate::assets::workspace_root().join(name),
                phys.width,
                phys.height,
            );
        }
        if let Some((path, frame)) = &self.auto_screenshot {
            if self.frame_count == *frame {
                let path = path.clone();
                self.save_screenshot(&path, phys.width, phys.height);
                self.ctx.quit = true;
            }
        }

        if let Err(e) = self.surface.swap_buffers(&self.gl_context) {
            eprintln!("swap_buffers failed: {e}");
        }
        self.ctx.input.end_frame();
    }

    /// Read back the current frame and save it as a PNG.
    fn save_screenshot(&self, path: &Path, width: u32, height: u32) {
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        unsafe {
            let gl = &self.ctx.gl;
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            gl.read_pixels(
                0,
                0,
                width as i32,
                height as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            );
        }
        // OpenGL rows start at the bottom; images start at the top. Also force opaque alpha.
        let row = (width * 4) as usize;
        let mut flipped = Vec::with_capacity(pixels.len());
        for y in (0..height as usize).rev() {
            flipped.extend(
                pixels[y * row..(y + 1) * row]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|p| [p[0], p[1], p[2], 255]),
            );
        }
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match image::save_buffer(
            path,
            &flipped,
            width,
            height,
            image::ExtendedColorType::Rgba8,
        ) {
            Ok(()) => eprintln!("screenshot saved to {}", path.display()),
            Err(e) => eprintln!("failed to save screenshot: {e}"),
        }
    }
}

impl<A: App> ApplicationHandler for Runner<A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        match self.create(event_loop) {
            Ok(r) => self.running = Some(r),
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(r) = self.running.as_mut() else {
            return;
        };
        r.ctx.input.handle_event(&event, r.ctx.scale_factor);

        match &event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let (Some(w), Some(h)) =
                    (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                {
                    r.surface.resize(&r.gl_context, w, h);
                }
                r.ctx.size = vec2(size.width as f32, size.height as f32) / r.ctx.scale_factor;
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                r.ctx.scale_factor = *scale_factor as f32;
            }
            WindowEvent::KeyboardInput { event: key, .. }
                if self.config.exit_on_escape
                    && key.state == ElementState::Pressed
                    && key.physical_key == PhysicalKey::Code(KeyCode::Escape) =>
            {
                event_loop.exit()
            }
            WindowEvent::RedrawRequested => {
                // Skip drawing while minimized.
                if r.ctx.size.x >= 1.0 && r.ctx.size.y >= 1.0 {
                    r.frame();
                }
                if r.ctx.quit {
                    event_loop.exit();
                }
            }
            _ => {}
        }
        r.app.event(&mut r.ctx, &event);
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(r) = &self.running {
            r._window.request_redraw();
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        // Free GL resources while the context is still current.
        self.running = None;
    }
}
