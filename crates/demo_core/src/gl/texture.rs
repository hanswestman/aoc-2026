use std::{path::Path, rc::Rc};

use anyhow::{anyhow, Context as _, Result};
use glam::{vec2, Vec2};
use glow::HasContext;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Filter {
    /// Smooth scaling (photos, 3D textures).
    #[default]
    Linear,
    /// Sharp pixels (pixel art, grid visualizations).
    Nearest,
}

#[derive(Clone, Copy, Debug)]
pub struct TextureOptions {
    pub filter: Filter,
    /// Repeat (tile) when UVs go outside 0..1 instead of clamping to the edge.
    pub repeat: bool,
    pub mipmaps: bool,
}

impl Default for TextureOptions {
    fn default() -> Self {
        Self { filter: Filter::Linear, repeat: false, mipmaps: true }
    }
}

struct Inner {
    gl: Rc<glow::Context>,
    raw: glow::Texture,
    width: u32,
    height: u32,
}

impl Drop for Inner {
    fn drop(&mut self) {
        unsafe { self.gl.delete_texture(self.raw) }
    }
}

/// An RGBA OpenGL texture. Cheap to clone (reference counted); the GPU texture is freed
/// when the last clone is dropped.
#[derive(Clone)]
pub struct Texture(Rc<Inner>);

impl Texture {
    /// Create from raw RGBA8 pixels, row by row starting with the top row.
    pub fn from_rgba8(gl: &Rc<glow::Context>, width: u32, height: u32, rgba: &[u8], opts: TextureOptions) -> Result<Self> {
        if rgba.len() != (width * height * 4) as usize {
            return Err(anyhow!("expected {} bytes of RGBA data, got {}", width * height * 4, rgba.len()));
        }
        unsafe {
            let raw = gl.create_texture().map_err(|e| anyhow!(e))?;
            gl.bind_texture(glow::TEXTURE_2D, Some(raw));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                width as i32,
                height as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(rgba)),
            );
            let wrap = if opts.repeat { glow::REPEAT } else { glow::CLAMP_TO_EDGE } as i32;
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, wrap);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, wrap);
            let (mag, min) = match (opts.filter, opts.mipmaps) {
                (Filter::Linear, true) => (glow::LINEAR, glow::LINEAR_MIPMAP_LINEAR),
                (Filter::Linear, false) => (glow::LINEAR, glow::LINEAR),
                (Filter::Nearest, true) => (glow::NEAREST, glow::NEAREST_MIPMAP_NEAREST),
                (Filter::Nearest, false) => (glow::NEAREST, glow::NEAREST),
            };
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, mag as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, min as i32);
            if opts.mipmaps {
                gl.generate_mipmap(glow::TEXTURE_2D);
            }
            gl.bind_texture(glow::TEXTURE_2D, None);
            Ok(Self(Rc::new(Inner { gl: gl.clone(), raw, width, height })))
        }
    }

    /// Decode a PNG/JPEG from memory (e.g. from `include_bytes!`).
    pub fn from_image_bytes(gl: &Rc<glow::Context>, bytes: &[u8], opts: TextureOptions) -> Result<Self> {
        let img = image::load_from_memory(bytes)?.to_rgba8();
        Self::from_rgba8(gl, img.width(), img.height(), img.as_raw(), opts)
    }

    /// Load a PNG/JPEG file.
    pub fn from_file(gl: &Rc<glow::Context>, path: impl AsRef<Path>, opts: TextureOptions) -> Result<Self> {
        let path = path.as_ref();
        let img = image::open(path).with_context(|| format!("failed to load image {}", path.display()))?.to_rgba8();
        Self::from_rgba8(gl, img.width(), img.height(), img.as_raw(), opts)
    }

    pub fn width(&self) -> u32 {
        self.0.width
    }
    pub fn height(&self) -> u32 {
        self.0.height
    }
    pub fn size(&self) -> Vec2 {
        vec2(self.0.width as f32, self.0.height as f32)
    }
    /// The raw OpenGL handle, for custom rendering.
    pub fn raw(&self) -> glow::Texture {
        self.0.raw
    }

    /// Overwrite a region with RGBA8 pixels (used by the font atlas).
    pub(crate) fn update_region(&self, x: u32, y: u32, w: u32, h: u32, rgba: &[u8]) {
        let gl = &self.0.gl;
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.0.raw));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                x as i32,
                y as i32,
                w as i32,
                h as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(rgba)),
            );
            gl.bind_texture(glow::TEXTURE_2D, None);
        }
    }
}

impl PartialEq for Texture {
    fn eq(&self, other: &Self) -> bool {
        self.0.raw == other.0.raw
    }
}
