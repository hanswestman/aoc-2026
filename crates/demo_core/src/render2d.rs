//! Batched 2D renderer: shapes, images and text in logical pixel coordinates
//! (origin top-left, x right, y down).
//!
//! Everything goes through one vertex format and one shader. Solid shapes use a 1×1 white
//! texture, so shapes, images and text can be mixed freely. Draw calls are only recorded
//! during the frame and submitted at the end (after the 3D scene), so 2D always appears on top.
//!
//! A transform stack (`push`/`translate`/`rotate`/`scale`/`pop`) applies to everything drawn,
//! so anything can be moved, rotated or scaled without doing the math by hand.

use std::rc::Rc;

use anyhow::{anyhow, Result};
use bytemuck::{Pod, Zeroable};
use glam::{vec2, Affine2, Mat4, Vec2};
use glow::HasContext;

use crate::{color::Color, gl::shader::Shader, gl::texture::Texture, text::FontAtlas};

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Vertex2D {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn from_center(center: impl Into<Vec2>, size: impl Into<Vec2>) -> Self {
        let (c, s) = (center.into(), size.into());
        Self::new(c.x - s.x / 2.0, c.y - s.y / 2.0, s.x, s.y)
    }
    pub fn pos(&self) -> Vec2 {
        vec2(self.x, self.y)
    }
    pub fn size(&self) -> Vec2 {
        vec2(self.w, self.h)
    }
    pub fn center(&self) -> Vec2 {
        vec2(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn contains(&self, p: impl Into<Vec2>) -> bool {
        let p = p.into();
        p.x >= self.x && p.y >= self.y && p.x < self.x + self.w && p.y < self.y + self.h
    }
}

/// Options for [`Renderer2D::image_ex`].
#[derive(Clone, Copy, Debug)]
pub struct ImageParams {
    /// Part of the texture to draw, in texture pixels. `None` = whole texture.
    pub source: Option<Rect>,
    /// Rotation in radians (clockwise on screen, since y points down).
    pub rotation: f32,
    /// Rotation pivot relative to the destination rect: (0,0) = top-left, (0.5,0.5) = center.
    pub pivot: Vec2,
    /// Multiplied with the texture color. `WHITE` = unchanged.
    pub tint: Color,
    pub flip_x: bool,
    pub flip_y: bool,
}

impl Default for ImageParams {
    fn default() -> Self {
        Self {
            source: None,
            rotation: 0.0,
            pivot: vec2(0.5, 0.5),
            tint: Color::WHITE,
            flip_x: false,
            flip_y: false,
        }
    }
}

/// Options for [`Renderer2D::text_ex`].
#[derive(Clone, Copy, Debug)]
pub struct TextParams {
    /// Font size in logical pixels.
    pub size: f32,
    pub color: Color,
    /// Rotation in radians around the anchor point.
    pub rotation: f32,
    /// Which point of the text box lands on the given position:
    /// (0,0) = top-left, (0.5,0.5) = center, (1,1) = bottom-right.
    pub anchor: Vec2,
}

impl Default for TextParams {
    fn default() -> Self {
        Self { size: 20.0, color: Color::WHITE, rotation: 0.0, anchor: Vec2::ZERO }
    }
}

/// A 2D camera for pan/zoom in visualizations. Use with [`Renderer2D::push_camera`].
#[derive(Clone, Copy, Debug)]
pub struct Camera2D {
    /// World point that appears at the center of the screen.
    pub target: Vec2,
    pub zoom: f32,
    pub rotation: f32,
}

impl Default for Camera2D {
    fn default() -> Self {
        Self { target: Vec2::ZERO, zoom: 1.0, rotation: 0.0 }
    }
}

impl Camera2D {
    /// World → screen transform for a screen of the given logical size.
    pub fn transform(&self, screen_size: Vec2) -> Affine2 {
        Affine2::from_translation(screen_size / 2.0)
            * Affine2::from_angle(self.rotation)
            * Affine2::from_scale(Vec2::splat(self.zoom))
            * Affine2::from_translation(-self.target)
    }
    pub fn screen_to_world(&self, p: Vec2, screen_size: Vec2) -> Vec2 {
        self.transform(screen_size).inverse().transform_point2(p)
    }
    pub fn world_to_screen(&self, p: Vec2, screen_size: Vec2) -> Vec2 {
        self.transform(screen_size).transform_point2(p)
    }
}

struct Batch {
    /// `None` = the white texture (solid shapes).
    texture: Option<Texture>,
    start: usize,
}

const VERTEX_SHADER: &str = r#"#version 330 core
layout(location = 0) in vec2 a_pos;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in vec4 a_color;
uniform mat4 u_proj;
out vec2 v_uv;
out vec4 v_color;
void main() {
    v_uv = a_uv;
    v_color = a_color;
    gl_Position = u_proj * vec4(a_pos, 0.0, 1.0);
}
"#;

const FRAGMENT_SHADER: &str = r#"#version 330 core
in vec2 v_uv;
in vec4 v_color;
uniform sampler2D u_tex;
out vec4 frag_color;
void main() {
    frag_color = texture(u_tex, v_uv) * v_color;
}
"#;

pub struct Renderer2D {
    gl: Rc<glow::Context>,
    shader: Shader,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    white: Texture,
    font: FontAtlas,
    vertices: Vec<Vertex2D>,
    batches: Vec<Batch>,
    transform: Affine2,
    stack: Vec<Affine2>,
    screen_size: Vec2,
    scale_factor: f32,
}

/// Number of segments used to approximate a circle of radius `r` (logical pixels).
pub(crate) fn circle_segments(r: f32) -> usize {
    ((r.abs().sqrt() * 6.0) as usize).clamp(12, 128)
}

impl Renderer2D {
    pub(crate) fn new(gl: &Rc<glow::Context>, white: Texture) -> Result<Self> {
        let shader = Shader::new(gl, VERTEX_SHADER, FRAGMENT_SHADER)?;
        let font = FontAtlas::new(gl)?;
        unsafe {
            let vao = gl.create_vertex_array().map_err(|e| anyhow!(e))?;
            let vbo = gl.create_buffer().map_err(|e| anyhow!(e))?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let stride = std::mem::size_of::<Vertex2D>() as i32;
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, stride, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, stride, 8);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, stride, 16);
            gl.bind_vertex_array(None);
            Ok(Self {
                gl: gl.clone(),
                shader,
                vao,
                vbo,
                white,
                font,
                vertices: Vec::with_capacity(4096),
                batches: Vec::new(),
                transform: Affine2::IDENTITY,
                stack: Vec::new(),
                screen_size: vec2(1.0, 1.0),
                scale_factor: 1.0,
            })
        }
    }

    // ---------------------------------------------------------------- transform stack

    /// Save the current transform. Every `push` needs a matching `pop`.
    pub fn push(&mut self) {
        self.stack.push(self.transform);
    }
    pub fn pop(&mut self) {
        self.transform = self.stack.pop().unwrap_or(Affine2::IDENTITY);
    }
    pub fn translate(&mut self, offset: impl Into<Vec2>) {
        self.transform *= Affine2::from_translation(offset.into());
    }
    /// Rotate by `angle` radians (clockwise on screen) around the current origin.
    pub fn rotate(&mut self, angle: f32) {
        self.transform *= Affine2::from_angle(angle);
    }
    pub fn scale(&mut self, scale: impl Into<Vec2>) {
        self.transform *= Affine2::from_scale(scale.into());
    }
    /// Multiply an arbitrary transform onto the current one.
    pub fn apply(&mut self, t: Affine2) {
        self.transform *= t;
    }
    pub fn reset_transform(&mut self) {
        self.transform = Affine2::IDENTITY;
    }
    pub fn transform(&self) -> Affine2 {
        self.transform
    }
    /// `push()` and apply a camera. Call `pop()` when done drawing the world.
    pub fn push_camera(&mut self, camera: &Camera2D) {
        self.push();
        self.apply(camera.transform(self.screen_size));
    }
    /// Logical size of the screen.
    pub fn screen_size(&self) -> Vec2 {
        self.screen_size
    }

    // ---------------------------------------------------------------- low-level geometry

    fn use_texture(&mut self, texture: Option<&Texture>) {
        if let Some(last) = self.batches.last() {
            if last.texture.as_ref() == texture {
                return;
            }
        }
        self.batches.push(Batch { texture: texture.cloned(), start: self.vertices.len() });
    }

    fn vertex(&mut self, p: Vec2, uv: Vec2, color: [f32; 4]) {
        let p = self.transform.transform_point2(p);
        self.vertices.push(Vertex2D { pos: p.into(), uv: uv.into(), color });
    }

    fn tri(&mut self, a: Vec2, b: Vec2, c: Vec2, color: Color) {
        let col = color.to_array();
        self.vertex(a, Vec2::ZERO, col);
        self.vertex(b, Vec2::ZERO, col);
        self.vertex(c, Vec2::ZERO, col);
    }

    /// Quad with corners in order (top-left, top-right, bottom-right, bottom-left) and matching UVs.
    fn quad_uv(&mut self, p: [Vec2; 4], uv: [Vec2; 4], color: Color) {
        let col = color.to_array();
        for i in [0, 1, 2, 0, 2, 3] {
            self.vertex(p[i], uv[i], col);
        }
    }

    fn quad(&mut self, p: [Vec2; 4], color: Color) {
        self.quad_uv(p, [Vec2::ZERO; 4], color);
    }

    // ---------------------------------------------------------------- shapes

    pub fn line(&mut self, a: impl Into<Vec2>, b: impl Into<Vec2>, thickness: f32, color: Color) {
        let (a, b) = (a.into(), b.into());
        let dir = (b - a).normalize_or_zero();
        if dir == Vec2::ZERO {
            return;
        }
        let n = dir.perp() * (thickness / 2.0);
        self.use_texture(None);
        self.quad([a + n, b + n, b - n, a - n], color);
    }

    /// Connected line segments. `closed` also connects the last point to the first.
    pub fn polyline(&mut self, points: &[Vec2], thickness: f32, closed: bool, color: Color) {
        for w in points.windows(2) {
            self.line(w[0], w[1], thickness, color);
        }
        if closed && points.len() > 2 {
            self.line(points[points.len() - 1], points[0], thickness, color);
        }
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        self.use_texture(None);
        self.quad([vec2(x, y), vec2(x + w, y), vec2(x + w, y + h), vec2(x, y + h)], color);
    }

    /// Rectangle outline; the stroke is drawn inside the rectangle.
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, thickness: f32, color: Color) {
        let t = thickness.min(w / 2.0).min(h / 2.0);
        self.fill_rect(x, y, w, t, color);
        self.fill_rect(x, y + h - t, w, t, color);
        self.fill_rect(x, y + t, t, h - 2.0 * t, color);
        self.fill_rect(x + w - t, y + t, t, h - 2.0 * t, color);
    }

    /// Filled rectangle of `size`, centered on `center` and rotated `angle` radians.
    pub fn fill_rect_rotated(&mut self, center: impl Into<Vec2>, size: impl Into<Vec2>, angle: f32, color: Color) {
        let s = size.into();
        self.push();
        self.translate(center);
        self.rotate(angle);
        self.fill_rect(-s.x / 2.0, -s.y / 2.0, s.x, s.y, color);
        self.pop();
    }

    /// Rectangle outline of `size`, centered on `center` and rotated `angle` radians.
    pub fn rect_rotated(&mut self, center: impl Into<Vec2>, size: impl Into<Vec2>, angle: f32, thickness: f32, color: Color) {
        let s = size.into();
        self.push();
        self.translate(center);
        self.rotate(angle);
        self.rect(-s.x / 2.0, -s.y / 2.0, s.x, s.y, thickness, color);
        self.pop();
    }

    pub fn fill_circle(&mut self, center: impl Into<Vec2>, radius: f32, color: Color) {
        let c = center.into();
        let n = circle_segments(radius);
        self.use_texture(None);
        let mut prev = c + vec2(radius, 0.0);
        for i in 1..=n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let p = c + Vec2::from_angle(a) * radius;
            self.tri(c, prev, p, color);
            prev = p;
        }
    }

    /// Circle outline; the stroke is centered on the radius.
    pub fn circle(&mut self, center: impl Into<Vec2>, radius: f32, thickness: f32, color: Color) {
        let c = center.into();
        let n = circle_segments(radius);
        let (r0, r1) = ((radius - thickness / 2.0).max(0.0), radius + thickness / 2.0);
        self.use_texture(None);
        for i in 0..n {
            let a0 = Vec2::from_angle(i as f32 / n as f32 * std::f32::consts::TAU);
            let a1 = Vec2::from_angle((i + 1) as f32 / n as f32 * std::f32::consts::TAU);
            self.quad([c + a0 * r1, c + a1 * r1, c + a1 * r0, c + a0 * r0], color);
        }
    }

    pub fn fill_triangle(&mut self, a: impl Into<Vec2>, b: impl Into<Vec2>, c: impl Into<Vec2>, color: Color) {
        self.use_texture(None);
        self.tri(a.into(), b.into(), c.into(), color);
    }

    pub fn triangle(&mut self, a: impl Into<Vec2>, b: impl Into<Vec2>, c: impl Into<Vec2>, thickness: f32, color: Color) {
        self.polyline(&[a.into(), b.into(), c.into()], thickness, true, color);
    }

    /// Filled convex polygon.
    pub fn fill_polygon(&mut self, points: &[Vec2], color: Color) {
        if points.len() < 3 {
            return;
        }
        self.use_texture(None);
        for i in 1..points.len() - 1 {
            self.tri(points[0], points[i], points[i + 1], color);
        }
    }

    // ---------------------------------------------------------------- images

    /// Draw a texture at its natural size with its top-left corner at (x, y).
    pub fn image(&mut self, texture: &Texture, x: f32, y: f32) {
        let s = texture.size();
        self.image_ex(texture, Rect::new(x, y, s.x, s.y), &ImageParams::default());
    }

    /// Draw a texture stretched to fill `dest`.
    pub fn image_rect(&mut self, texture: &Texture, dest: Rect) {
        self.image_ex(texture, dest, &ImageParams::default());
    }

    /// Draw (part of) a texture into `dest`, with rotation, tint and flipping.
    pub fn image_ex(&mut self, texture: &Texture, dest: Rect, params: &ImageParams) {
        let ts = texture.size();
        let src = params.source.unwrap_or(Rect::new(0.0, 0.0, ts.x, ts.y));
        let (mut u0, mut v0) = (src.x / ts.x, src.y / ts.y);
        let (mut u1, mut v1) = ((src.x + src.w) / ts.x, (src.y + src.h) / ts.y);
        if params.flip_x {
            std::mem::swap(&mut u0, &mut u1);
        }
        if params.flip_y {
            std::mem::swap(&mut v0, &mut v1);
        }
        let pivot = dest.pos() + params.pivot * dest.size();
        self.push();
        self.translate(pivot);
        self.rotate(params.rotation);
        let o = dest.pos() - pivot;
        let (w, h) = (dest.w, dest.h);
        self.use_texture(Some(texture));
        self.quad_uv(
            [o, o + vec2(w, 0.0), o + vec2(w, h), o + vec2(0.0, h)],
            [vec2(u0, v0), vec2(u1, v0), vec2(u1, v1), vec2(u0, v1)],
            params.tint,
        );
        self.pop();
    }

    // ---------------------------------------------------------------- text

    /// Draw text with its top-left corner at (x, y). `\n` starts a new line.
    pub fn text(&mut self, text: &str, x: f32, y: f32, size: f32, color: Color) {
        self.text_ex(text, vec2(x, y), &TextParams { size, color, ..Default::default() });
    }

    /// Draw text with rotation and anchoring. See [`TextParams`].
    pub fn text_ex(&mut self, text: &str, pos: impl Into<Vec2>, params: &TextParams) {
        // Rasterize at the physical pixel size so text is crisp on high-DPI screens.
        let px = (params.size * self.scale_factor).round().max(1.0) as u32;
        let k = params.size / px as f32; // physical font pixels -> logical units
        let lm = self.font.line_metrics(px);
        let box_size = self.measure_text(text, params.size);

        self.push();
        self.translate(pos);
        self.rotate(params.rotation);
        self.translate(-params.anchor * box_size);
        let atlas = self.font.texture.clone();
        self.use_texture(Some(&atlas));

        let mut baseline = lm.ascent;
        for line in text.split('\n') {
            let mut pen_x = 0.0f32;
            let mut prev: Option<char> = None;
            for c in line.chars() {
                if let Some(p) = prev {
                    pen_x += self.font.kern(p, c, px);
                }
                let g = self.font.glyph(c, px);
                if g.width > 0.0 {
                    let x0 = (pen_x + g.xmin).round();
                    let y0 = (baseline - g.ymin - g.height).round();
                    let (x1, y1) = (x0 + g.width, y0 + g.height);
                    let [u0, v0, u1, v1] = g.uv;
                    self.quad_uv(
                        [vec2(x0, y0) * k, vec2(x1, y0) * k, vec2(x1, y1) * k, vec2(x0, y1) * k],
                        [vec2(u0, v0), vec2(u1, v0), vec2(u1, v1), vec2(u0, v1)],
                        params.color,
                    );
                }
                pen_x += g.advance;
                prev = Some(c);
            }
            baseline += lm.new_line_size;
        }
        self.pop();
    }

    /// Size (width, height) in logical pixels that `text` occupies at `size`.
    pub fn measure_text(&self, text: &str, size: f32) -> Vec2 {
        let px = (size * self.scale_factor).round().max(1.0) as u32;
        let k = size / px as f32;
        let lm = self.font.line_metrics(px);
        let mut width = 0.0f32;
        let mut lines = 0;
        for line in text.split('\n') {
            lines += 1;
            let mut w = 0.0;
            let mut prev: Option<char> = None;
            for c in line.chars() {
                if let Some(p) = prev {
                    w += self.font.kern(p, c, px);
                }
                w += self.font.advance(c, px);
                prev = Some(c);
            }
            width = width.max(w);
        }
        let height = (lines - 1) as f32 * lm.new_line_size + (lm.ascent - lm.descent);
        vec2(width, height) * k
    }

    // ---------------------------------------------------------------- frame handling

    pub(crate) fn begin_frame(&mut self, screen_size: Vec2, scale_factor: f32) {
        self.screen_size = screen_size;
        self.scale_factor = scale_factor;
        self.vertices.clear();
        self.batches.clear();
        self.transform = Affine2::IDENTITY;
        self.stack.clear();
        self.font.begin_frame();
    }

    pub(crate) fn flush(&mut self) {
        if self.vertices.is_empty() {
            return;
        }
        let gl = &self.gl;
        let proj = Mat4::orthographic_rh_gl(0.0, self.screen_size.x, self.screen_size.y, 0.0, -1.0, 1.0);
        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

            self.shader.bind();
            self.shader.set_mat4("u_proj", &proj);
            self.shader.set_i32("u_tex", 0);

            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(&self.vertices), glow::STREAM_DRAW);
            gl.active_texture(glow::TEXTURE0);

            for (i, batch) in self.batches.iter().enumerate() {
                let end = self.batches.get(i + 1).map_or(self.vertices.len(), |b| b.start);
                if end <= batch.start {
                    continue;
                }
                let tex = batch.texture.as_ref().unwrap_or(&self.white);
                gl.bind_texture(glow::TEXTURE_2D, Some(tex.raw()));
                gl.draw_arrays(glow::TRIANGLES, batch.start as i32, (end - batch.start) as i32);
            }
            gl.bind_vertex_array(None);
        }
        self.vertices.clear();
        self.batches.clear();
    }
}

impl Drop for Renderer2D {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_vertex_array(self.vao);
            self.gl.delete_buffer(self.vbo);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circle_segment_count_is_bounded() {
        assert_eq!(circle_segments(0.0), 12);
        assert_eq!(circle_segments(1e9), 128);
        assert!(circle_segments(100.0) > circle_segments(10.0));
    }

    #[test]
    fn camera_roundtrip() {
        let cam = Camera2D { target: vec2(10.0, 20.0), zoom: 2.0, rotation: 0.3 };
        let screen = vec2(800.0, 600.0);
        assert!(cam.world_to_screen(cam.target, screen).abs_diff_eq(screen / 2.0, 1e-4));
        let p = vec2(123.0, 45.0);
        let back = cam.screen_to_world(cam.world_to_screen(p, screen), screen);
        assert!(back.abs_diff_eq(p, 1e-3));
    }

    #[test]
    fn rect_helpers() {
        let r = Rect::from_center((50.0, 50.0), (20.0, 10.0));
        assert_eq!(r, Rect::new(40.0, 45.0, 20.0, 10.0));
        assert!(r.contains((50.0, 50.0)));
        assert!(!r.contains((61.0, 50.0)));
    }
}
