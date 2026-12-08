//! Font rasterizing into a glyph atlas texture. Drawing happens in `Renderer2D::text_ex`.

use std::{collections::HashMap, rc::Rc};

use anyhow::Result;
use fontdue::{Font, FontSettings, LineMetrics};

use crate::gl::texture::{Texture, TextureOptions};

const FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSans.ttf");
const ATLAS_SIZE: u32 = 2048;
const PADDING: u32 = 1;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Glyph {
    /// Normalized texture coordinates: (u0, v0, u1, v1).
    pub uv: [f32; 4],
    pub width: f32,
    pub height: f32,
    pub xmin: f32,
    pub ymin: f32,
    pub advance: f32,
}

pub(crate) struct FontAtlas {
    pub font: Font,
    pub texture: Texture,
    glyphs: HashMap<(char, u32), Glyph>,
    cursor_x: u32,
    cursor_y: u32,
    row_height: u32,
    full: bool,
}

impl FontAtlas {
    pub fn new(gl: &Rc<glow::Context>) -> Result<Self> {
        let font = Font::from_bytes(FONT_BYTES, FontSettings::default()).map_err(anyhow::Error::msg)?;
        let blank = vec![0u8; (ATLAS_SIZE * ATLAS_SIZE * 4) as usize];
        let texture = Texture::from_rgba8(
            gl,
            ATLAS_SIZE,
            ATLAS_SIZE,
            &blank,
            TextureOptions { mipmaps: false, ..Default::default() },
        )?;
        Ok(Self {
            font,
            texture,
            glyphs: HashMap::new(),
            cursor_x: PADDING,
            cursor_y: PADDING,
            row_height: 0,
            full: false,
        })
    }

    /// If the atlas filled up last frame, start over (glyphs get re-rasterized on demand).
    /// Done between frames so text already queued for drawing stays valid.
    pub fn begin_frame(&mut self) {
        if self.full {
            self.glyphs.clear();
            self.cursor_x = PADDING;
            self.cursor_y = PADDING;
            self.row_height = 0;
            self.full = false;
        }
    }

    pub fn line_metrics(&self, px: u32) -> LineMetrics {
        self.font.horizontal_line_metrics(px as f32).unwrap_or(LineMetrics {
            ascent: px as f32 * 0.8,
            descent: -(px as f32) * 0.2,
            line_gap: 0.0,
            new_line_size: px as f32 * 1.2,
        })
    }

    pub fn kern(&self, prev: char, c: char, px: u32) -> f32 {
        self.font.horizontal_kern(prev, c, px as f32).unwrap_or(0.0)
    }

    pub fn advance(&self, c: char, px: u32) -> f32 {
        self.font.metrics(c, px as f32).advance_width
    }

    pub fn glyph(&mut self, c: char, px: u32) -> Glyph {
        if let Some(g) = self.glyphs.get(&(c, px)) {
            return *g;
        }
        let (m, bitmap) = self.font.rasterize(c, px as f32);
        let (w, h) = (m.width as u32, m.height as u32);
        let mut glyph = Glyph {
            uv: [0.0; 4],
            width: w as f32,
            height: h as f32,
            xmin: m.xmin as f32,
            ymin: m.ymin as f32,
            advance: m.advance_width,
        };
        if w > 0 && h > 0 {
            if self.cursor_x + w + PADDING > ATLAS_SIZE {
                self.cursor_x = PADDING;
                self.cursor_y += self.row_height + PADDING;
                self.row_height = 0;
            }
            if self.cursor_y + h + PADDING > ATLAS_SIZE {
                // Out of space: skip drawing this glyph now, reset the atlas next frame.
                self.full = true;
                glyph.width = 0.0;
                glyph.height = 0.0;
                return glyph;
            }
            let rgba: Vec<u8> = bitmap.iter().flat_map(|&a| [255, 255, 255, a]).collect();
            self.texture.update_region(self.cursor_x, self.cursor_y, w, h, &rgba);
            let s = ATLAS_SIZE as f32;
            glyph.uv = [
                self.cursor_x as f32 / s,
                self.cursor_y as f32 / s,
                (self.cursor_x + w) as f32 / s,
                (self.cursor_y + h) as f32 / s,
            ];
            self.cursor_x += w + PADDING;
            self.row_height = self.row_height.max(h);
        }
        self.glyphs.insert((c, px), glyph);
        glyph
    }
}
