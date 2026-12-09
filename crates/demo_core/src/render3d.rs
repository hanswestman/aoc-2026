//! Simple forward 3D renderer: meshes + materials + transforms, a perspective camera,
//! and directional/point lights (Blinn-Phong).
//!
//! `draw()` only records a command; everything is rendered at the end of the frame
//! (before the 2D overlay). Keeping a command list makes it easy to add a shadow-map
//! pass later: render the same commands from the light's view first, then the main pass.

use std::{path::Path, rc::Rc};

use anyhow::{anyhow, Context as _, Result};
use bytemuck::{Pod, Zeroable};
use glam::{vec2, vec3, Mat3, Mat4, Quat, Vec2, Vec3, Vec4};
use glow::HasContext;

use crate::{
    color::Color, gl::shader::Shader, gl::texture::Texture, input::Input, input::MouseButton,
};

// ------------------------------------------------------------------------------- mesh

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Vertex3D {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

struct MeshInner {
    gl: Rc<glow::Context>,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    ebo: glow::Buffer,
    index_count: i32,
}

impl Drop for MeshInner {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_vertex_array(self.vao);
            self.gl.delete_buffer(self.vbo);
            self.gl.delete_buffer(self.ebo);
        }
    }
}

/// Triangle mesh on the GPU. Cheap to clone (reference counted).
#[derive(Clone)]
pub struct Mesh(Rc<MeshInner>);

impl Mesh {
    /// Upload vertices and triangle indices (counter-clockwise = front face).
    pub fn new(gl: &Rc<glow::Context>, vertices: &[Vertex3D], indices: &[u32]) -> Result<Self> {
        unsafe {
            let vao = gl.create_vertex_array().map_err(|e| anyhow!(e))?;
            let vbo = gl.create_buffer().map_err(|e| anyhow!(e))?;
            let ebo = gl.create_buffer().map_err(|e| anyhow!(e))?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                bytemuck::cast_slice(vertices),
                glow::STATIC_DRAW,
            );
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
            gl.buffer_data_u8_slice(
                glow::ELEMENT_ARRAY_BUFFER,
                bytemuck::cast_slice(indices),
                glow::STATIC_DRAW,
            );
            let stride = std::mem::size_of::<Vertex3D>() as i32;
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, stride, 12);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 2, glow::FLOAT, false, stride, 24);
            gl.bind_vertex_array(None);
            Ok(Self(Rc::new(MeshInner {
                gl: gl.clone(),
                vao,
                vbo,
                ebo,
                index_count: indices.len() as i32,
            })))
        }
    }

    /// Unit cube (size 1, centered on the origin); each face shows the whole texture.
    pub fn cube(gl: &Rc<glow::Context>) -> Result<Self> {
        let (v, i) = cube_geometry();
        Self::new(gl, &v, &i)
    }

    /// Flat square on the XZ plane facing up (+Y), `size` wide, centered on the origin.
    pub fn plane(gl: &Rc<glow::Context>, size: f32) -> Result<Self> {
        let mut v = Vec::new();
        let mut i = Vec::new();
        push_face(
            &mut v,
            &mut i,
            Vec3::Y,
            Vec3::X,
            Vec3::NEG_Z,
            size,
            Vec3::ZERO,
        );
        Self::new(gl, &v, &i)
    }

    /// UV sphere with diameter 1.
    pub fn sphere(gl: &Rc<glow::Context>, segments: u32, rings: u32) -> Result<Self> {
        let (v, i) = sphere_geometry(segments.max(3), rings.max(2));
        Self::new(gl, &v, &i)
    }

    /// Load every object in an OBJ file as its own mesh. Missing normals are computed.
    pub fn load_obj(gl: &Rc<glow::Context>, path: impl AsRef<Path>) -> Result<Vec<Self>> {
        let path = path.as_ref();
        let opts = tobj::LoadOptions {
            single_index: true,
            triangulate: true,
            ..Default::default()
        };
        let (models, _materials) = tobj::load_obj(path, &opts)
            .with_context(|| format!("failed to load OBJ {}", path.display()))?;
        models
            .iter()
            .map(|m| {
                let (v, i) = obj_geometry(&m.mesh);
                Self::new(gl, &v, &i)
            })
            .collect()
    }

    pub fn index_count(&self) -> i32 {
        self.0.index_count
    }
}

fn push_face(
    v: &mut Vec<Vertex3D>,
    idx: &mut Vec<u32>,
    n: Vec3,
    right: Vec3,
    up: Vec3,
    size: f32,
    offset: Vec3,
) {
    // right × up == n, so corners in (right, up) order are counter-clockwise seen from outside.
    let base = v.len() as u32;
    for (cu, cv) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
        let p = offset + (right * (cu * 2.0 - 1.0) + up * (cv * 2.0 - 1.0)) * (size / 2.0);
        v.push(Vertex3D {
            position: p.into(),
            normal: n.into(),
            uv: [cu, 1.0 - cv],
        });
    }
    idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
}

pub(crate) fn cube_geometry() -> (Vec<Vertex3D>, Vec<u32>) {
    let mut v = Vec::with_capacity(24);
    let mut i = Vec::with_capacity(36);
    let faces = [
        (Vec3::X, Vec3::NEG_Z, Vec3::Y),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, Vec3::NEG_Z),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
    ];
    for (n, r, u) in faces {
        push_face(&mut v, &mut i, n, r, u, 1.0, n * 0.5);
    }
    (v, i)
}

fn sphere_geometry(segments: u32, rings: u32) -> (Vec<Vertex3D>, Vec<u32>) {
    use std::f32::consts::{PI, TAU};
    let mut v = Vec::new();
    for r in 0..=rings {
        let phi = r as f32 / rings as f32 * PI;
        for s in 0..=segments {
            let theta = s as f32 / segments as f32 * TAU;
            let n = vec3(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin());
            v.push(Vertex3D {
                position: (n * 0.5).into(),
                normal: n.into(),
                uv: [1.0 - s as f32 / segments as f32, r as f32 / rings as f32],
            });
        }
    }
    let mut i = Vec::new();
    for r in 0..rings {
        for s in 0..segments {
            let a = r * (segments + 1) + s;
            let b = a + segments + 1;
            i.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    (v, i)
}

fn obj_geometry(mesh: &tobj::Mesh) -> (Vec<Vertex3D>, Vec<u32>) {
    let count = mesh.positions.len() / 3;
    let mut v: Vec<Vertex3D> = (0..count)
        .map(|k| Vertex3D {
            position: [
                mesh.positions[3 * k],
                mesh.positions[3 * k + 1],
                mesh.positions[3 * k + 2],
            ],
            normal: if mesh.normals.len() >= 3 * (k + 1) {
                [
                    mesh.normals[3 * k],
                    mesh.normals[3 * k + 1],
                    mesh.normals[3 * k + 2],
                ]
            } else {
                [0.0; 3]
            },
            // OBJ has v=0 at the bottom of the image; our textures have row 0 at the top.
            uv: if mesh.texcoords.len() >= 2 * (k + 1) {
                [mesh.texcoords[2 * k], 1.0 - mesh.texcoords[2 * k + 1]]
            } else {
                [0.0; 2]
            },
        })
        .collect();
    if mesh.normals.is_empty() {
        compute_smooth_normals(&mut v, &mesh.indices);
    }
    (v, mesh.indices.clone())
}

pub(crate) fn compute_smooth_normals(v: &mut [Vertex3D], indices: &[u32]) {
    let mut acc = vec![Vec3::ZERO; v.len()];
    for tri in indices.as_chunks::<3>().0 {
        let [a, b, c] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
        let (pa, pb, pc) = (
            Vec3::from(v[a].position),
            Vec3::from(v[b].position),
            Vec3::from(v[c].position),
        );
        let n = (pb - pa).cross(pc - pa); // area-weighted
        acc[a] += n;
        acc[b] += n;
        acc[c] += n;
    }
    for (vert, n) in v.iter_mut().zip(acc) {
        vert.normal = n.normalize_or(Vec3::Y).into();
    }
}

// ------------------------------------------------------------------------------- scene types

/// Surface appearance. `color` is multiplied with the texture (or used alone without one).
#[derive(Clone)]
pub struct Material {
    pub color: Color,
    pub texture: Option<Texture>,
    /// Strength of the specular highlight (0 = matte).
    pub specular: f32,
    /// Size of the highlight: higher = smaller and sharper.
    pub shininess: f32,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            color: Color::WHITE,
            texture: None,
            specular: 0.3,
            shininess: 32.0,
        }
    }
}

impl Material {
    pub fn color(color: Color) -> Self {
        Self {
            color,
            ..Default::default()
        }
    }
    pub fn textured(texture: Texture) -> Self {
        Self {
            texture: Some(texture),
            ..Default::default()
        }
    }
}

/// Position, rotation and scale of an object.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}

impl Transform {
    pub fn from_position(position: Vec3) -> Self {
        Self {
            position,
            ..Default::default()
        }
    }
    pub fn with_rotation(mut self, rotation: Quat) -> Self {
        self.rotation = rotation;
        self
    }
    pub fn with_scale(mut self, scale: impl Into<Vec3>) -> Self {
        self.scale = scale.into();
        self
    }
    /// Uniform scale on all axes.
    pub fn with_uniform_scale(mut self, s: f32) -> Self {
        self.scale = Vec3::splat(s);
        self
    }
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.position)
    }
}

/// Perspective camera. Right-handed, Y up.
#[derive(Clone, Copy, Debug)]
pub struct Camera3D {
    pub position: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    /// Vertical field of view in radians.
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
}

impl Default for Camera3D {
    fn default() -> Self {
        Self {
            position: vec3(0.0, 1.5, 4.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_y: 60f32.to_radians(),
            near: 0.1,
            far: 100.0,
        }
    }
}

impl Camera3D {
    pub fn view(&self) -> Mat4 {
        Mat4::look_at_rh(self.position, self.target, self.up)
    }
    pub fn projection(&self, aspect: f32) -> Mat4 {
        Mat4::perspective_rh_gl(self.fov_y, aspect, self.near, self.far)
    }
    pub fn view_projection(&self, aspect: f32) -> Mat4 {
        self.projection(aspect) * self.view()
    }
}

/// Camera that orbits a target: drag with the left mouse button to rotate, scroll to zoom.
#[derive(Clone, Copy, Debug)]
pub struct OrbitCamera {
    pub target: Vec3,
    /// Horizontal angle in radians.
    pub yaw: f32,
    /// Vertical angle in radians (positive = looking down from above).
    pub pitch: f32,
    pub distance: f32,
    pub sensitivity: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            target: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.35,
            distance: 5.0,
            sensitivity: 0.008,
        }
    }
}

impl OrbitCamera {
    pub fn update(&mut self, input: &Input) {
        if input.mouse_down(MouseButton::Left) {
            let d: Vec2 = input.mouse_delta() * self.sensitivity;
            self.yaw -= d.x;
            self.pitch = (self.pitch + d.y).clamp(-1.5, 1.5);
        }
        let scroll = input.scroll_delta();
        if scroll != 0.0 {
            self.distance = (self.distance * 0.9f32.powf(scroll)).clamp(0.5, 200.0);
        }
    }

    pub fn camera(&self) -> Camera3D {
        let dir = vec3(
            self.pitch.cos() * self.yaw.sin(),
            self.pitch.sin(),
            self.pitch.cos() * self.yaw.cos(),
        );
        Camera3D {
            position: self.target + dir * self.distance,
            target: self.target,
            ..Default::default()
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Light {
    /// Sun-like light from a direction (pointing from the light towards the scene).
    Directional {
        direction: Vec3,
        color: Color,
        intensity: f32,
    },
    /// Light bulb at a position, fading out to zero at `range`.
    Point {
        position: Vec3,
        color: Color,
        intensity: f32,
        range: f32,
    },
}

impl Light {
    pub fn directional(direction: Vec3, color: Color, intensity: f32) -> Self {
        Light::Directional {
            direction: direction.normalize_or(Vec3::NEG_Y),
            color,
            intensity,
        }
    }
    pub fn point(position: Vec3, color: Color, intensity: f32, range: f32) -> Self {
        Light::Point {
            position,
            color,
            intensity,
            range,
        }
    }
}

// ------------------------------------------------------------------------------- renderer

const MAX_DIR_LIGHTS: usize = 4;
const MAX_POINT_LIGHTS: usize = 8;

const VERTEX_SHADER: &str = r#"#version 330 core
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec2 a_uv;
uniform mat4 u_model;
uniform mat4 u_view_proj;
uniform mat3 u_normal_matrix;
out vec3 v_world;
out vec3 v_normal;
out vec2 v_uv;
void main() {
    vec4 world = u_model * vec4(a_pos, 1.0);
    v_world = world.xyz;
    v_normal = u_normal_matrix * a_normal;
    v_uv = a_uv;
    gl_Position = u_view_proj * world;
}
"#;

const FRAGMENT_SHADER: &str = r#"#version 330 core
#define MAX_DIR 4
#define MAX_POINT 8
in vec3 v_world;
in vec3 v_normal;
in vec2 v_uv;
uniform sampler2D u_tex;
uniform vec4 u_color;
uniform float u_specular;
uniform float u_shininess;
uniform vec3 u_ambient;
uniform vec3 u_camera_pos;
uniform int u_dir_count;
uniform vec3 u_dir_direction[MAX_DIR];
uniform vec3 u_dir_color[MAX_DIR];
uniform int u_point_count;
uniform vec3 u_point_position[MAX_POINT];
uniform vec3 u_point_color[MAX_POINT];
uniform float u_point_range[MAX_POINT];
out vec4 frag_color;

vec3 shade(vec3 n, vec3 l, vec3 v, vec3 radiance, vec3 albedo) {
    float diffuse = max(dot(n, l), 0.0);
    float spec = 0.0;
    if (diffuse > 0.0) {
        vec3 h = normalize(l + v);
        spec = pow(max(dot(n, h), 0.0), u_shininess) * u_specular;
    }
    return radiance * (albedo * diffuse + vec3(spec));
}

void main() {
    vec4 base = texture(u_tex, v_uv) * u_color;
    vec3 n = normalize(v_normal);
    vec3 v = normalize(u_camera_pos - v_world);
    vec3 color = u_ambient * base.rgb;
    for (int i = 0; i < u_dir_count; i++) {
        color += shade(n, normalize(-u_dir_direction[i]), v, u_dir_color[i], base.rgb);
    }
    for (int i = 0; i < u_point_count; i++) {
        vec3 d = u_point_position[i] - v_world;
        float dist = length(d);
        float att = clamp(1.0 - dist / u_point_range[i], 0.0, 1.0);
        color += shade(n, d / max(dist, 1e-4), v, u_point_color[i] * att * att, base.rgb);
    }
    frag_color = vec4(color, base.a);
}
"#;

struct DrawCommand {
    mesh: Mesh,
    material: Material,
    model: Mat4,
}

pub struct Renderer3D {
    gl: Rc<glow::Context>,
    shader: Shader,
    white: Texture,
    commands: Vec<DrawCommand>,
    pub camera: Camera3D,
    /// Up to 4 directional and 8 point lights are used.
    pub lights: Vec<Light>,
    pub ambient: Color,
}

impl Renderer3D {
    pub(crate) fn new(gl: &Rc<glow::Context>, white: Texture) -> Result<Self> {
        Ok(Self {
            gl: gl.clone(),
            shader: Shader::new(gl, VERTEX_SHADER, FRAGMENT_SHADER)?,
            white,
            commands: Vec::new(),
            camera: Camera3D::default(),
            lights: vec![Light::directional(
                vec3(-0.4, -1.0, -0.6),
                Color::WHITE,
                0.9,
            )],
            ambient: Color::rgb(0.15, 0.15, 0.18),
        })
    }

    /// Queue a mesh for drawing this frame.
    pub fn draw(&mut self, mesh: &Mesh, material: &Material, transform: &Transform) {
        self.draw_matrix(mesh, material, transform.matrix());
    }

    /// Like [`Self::draw`] with a raw model matrix (for hierarchies, e.g. `parent * child`).
    pub fn draw_matrix(&mut self, mesh: &Mesh, material: &Material, model: Mat4) {
        self.commands.push(DrawCommand {
            mesh: mesh.clone(),
            material: material.clone(),
            model,
        });
    }

    /// Screen position (logical pixels) of a world point, e.g. to put a 2D label on a 3D object.
    /// Returns `None` if the point is behind the camera.
    pub fn world_to_screen(&self, p: Vec3, screen_size: Vec2) -> Option<Vec2> {
        let clip = self.camera.view_projection(screen_size.x / screen_size.y) * p.extend(1.0);
        if clip.w <= 0.0 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        Some(vec2(
            (ndc.x + 1.0) / 2.0 * screen_size.x,
            (1.0 - ndc.y) / 2.0 * screen_size.y,
        ))
    }

    pub(crate) fn begin_frame(&mut self) {
        self.commands.clear();
    }

    pub(crate) fn flush(&mut self, aspect: f32) {
        if self.commands.is_empty() {
            return;
        }
        let gl = &self.gl;
        let s = &self.shader;
        unsafe {
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LESS);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.active_texture(glow::TEXTURE0);
        }
        s.bind();
        s.set_i32("u_tex", 0);
        s.set_mat4("u_view_proj", &self.camera.view_projection(aspect));
        s.set_vec3("u_camera_pos", self.camera.position);
        s.set_vec3(
            "u_ambient",
            vec3(self.ambient.r, self.ambient.g, self.ambient.b),
        );

        let (mut dirs, mut points) = (0usize, 0usize);
        for light in &self.lights {
            match *light {
                Light::Directional {
                    direction,
                    color,
                    intensity,
                } if dirs < MAX_DIR_LIGHTS => {
                    s.set_vec3(&format!("u_dir_direction[{dirs}]"), direction);
                    s.set_vec3(&format!("u_dir_color[{dirs}]"), rgb(color) * intensity);
                    dirs += 1;
                }
                Light::Point {
                    position,
                    color,
                    intensity,
                    range,
                } if points < MAX_POINT_LIGHTS => {
                    s.set_vec3(&format!("u_point_position[{points}]"), position);
                    s.set_vec3(&format!("u_point_color[{points}]"), rgb(color) * intensity);
                    s.set_f32(&format!("u_point_range[{points}]"), range.max(1e-3));
                    points += 1;
                }
                _ => {}
            }
        }
        s.set_i32("u_dir_count", dirs as i32);
        s.set_i32("u_point_count", points as i32);

        for cmd in &self.commands {
            let m = &cmd.material;
            s.set_mat4("u_model", &cmd.model);
            s.set_mat3(
                "u_normal_matrix",
                &Mat3::from_mat4(cmd.model).inverse().transpose(),
            );
            s.set_vec4("u_color", Vec4::from(m.color.to_array()));
            s.set_f32("u_specular", m.specular);
            s.set_f32("u_shininess", m.shininess.max(1.0));
            let tex = m.texture.as_ref().unwrap_or(&self.white);
            unsafe {
                gl.bind_texture(glow::TEXTURE_2D, Some(tex.raw()));
                gl.bind_vertex_array(Some(cmd.mesh.0.vao));
                gl.draw_elements(
                    glow::TRIANGLES,
                    cmd.mesh.0.index_count,
                    glow::UNSIGNED_INT,
                    0,
                );
            }
        }
        unsafe {
            gl.bind_vertex_array(None);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
        }
        self.commands.clear();
    }
}

fn rgb(c: Color) -> Vec3 {
    vec3(c.r, c.g, c.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cube_faces_wind_outward() {
        let (v, i) = cube_geometry();
        assert_eq!((v.len(), i.len()), (24, 36));
        for tri in i.chunks_exact(3) {
            let p: Vec<Vec3> = tri
                .iter()
                .map(|&k| Vec3::from(v[k as usize].position))
                .collect();
            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
            assert!(n.abs_diff_eq(Vec3::from(v[tri[0] as usize].normal), 1e-5));
        }
    }

    #[test]
    fn smooth_normals_of_flat_quad_point_up() {
        let mut v = vec![Vertex3D::default(); 4];
        v[0].position = [0.0, 0.0, 0.0];
        v[1].position = [1.0, 0.0, 0.0];
        v[2].position = [1.0, 0.0, -1.0];
        v[3].position = [0.0, 0.0, -1.0];
        compute_smooth_normals(&mut v, &[0, 1, 2, 0, 2, 3]);
        for vert in v {
            assert!(Vec3::from(vert.normal).abs_diff_eq(Vec3::Y, 1e-5));
        }
    }

    #[test]
    fn transform_matrix_applies_scale_rotate_translate() {
        let t = Transform::from_position(vec3(1.0, 2.0, 3.0))
            .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2))
            .with_uniform_scale(2.0);
        let p = t.matrix().transform_point3(Vec3::X);
        assert!(p.abs_diff_eq(vec3(1.0, 2.0, 1.0), 1e-5));
    }
}
