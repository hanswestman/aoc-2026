use std::{cell::RefCell, collections::HashMap, rc::Rc};

use anyhow::{anyhow, Result};
use glam::{Mat3, Mat4, Vec2, Vec3, Vec4};
use glow::HasContext;

/// A linked vertex + fragment shader program, with cached uniform locations.
///
/// Setting a uniform that doesn't exist (or was optimized away by the driver) is silently ignored.
pub struct Shader {
    gl: Rc<glow::Context>,
    program: glow::Program,
    uniforms: RefCell<HashMap<String, Option<glow::UniformLocation>>>,
}

impl Shader {
    pub fn new(gl: &Rc<glow::Context>, vertex_src: &str, fragment_src: &str) -> Result<Self> {
        unsafe {
            let program = gl.create_program().map_err(|e| anyhow!(e))?;
            let mut shaders = Vec::new();
            for (kind, src, label) in [
                (glow::VERTEX_SHADER, vertex_src, "vertex"),
                (glow::FRAGMENT_SHADER, fragment_src, "fragment"),
            ] {
                let shader = gl.create_shader(kind).map_err(|e| anyhow!(e))?;
                gl.shader_source(shader, src);
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    let log = gl.get_shader_info_log(shader);
                    gl.delete_shader(shader);
                    gl.delete_program(program);
                    return Err(anyhow!("{label} shader failed to compile:\n{log}"));
                }
                gl.attach_shader(program, shader);
                shaders.push(shader);
            }
            gl.link_program(program);
            for shader in shaders {
                gl.detach_shader(program, shader);
                gl.delete_shader(shader);
            }
            if !gl.get_program_link_status(program) {
                let log = gl.get_program_info_log(program);
                gl.delete_program(program);
                return Err(anyhow!("shader program failed to link:\n{log}"));
            }
            Ok(Self { gl: gl.clone(), program, uniforms: RefCell::default() })
        }
    }

    pub fn bind(&self) {
        unsafe { self.gl.use_program(Some(self.program)) }
    }

    fn location(&self, name: &str) -> Option<glow::UniformLocation> {
        let mut cache = self.uniforms.borrow_mut();
        if let Some(loc) = cache.get(name) {
            return *loc;
        }
        let loc = unsafe { self.gl.get_uniform_location(self.program, name) };
        cache.insert(name.to_string(), loc);
        loc
    }

    // The setters assume the shader is bound.
    pub fn set_i32(&self, name: &str, v: i32) {
        if let Some(l) = self.location(name) {
            unsafe { self.gl.uniform_1_i32(Some(&l), v) }
        }
    }
    pub fn set_f32(&self, name: &str, v: f32) {
        if let Some(l) = self.location(name) {
            unsafe { self.gl.uniform_1_f32(Some(&l), v) }
        }
    }
    pub fn set_vec2(&self, name: &str, v: Vec2) {
        if let Some(l) = self.location(name) {
            unsafe { self.gl.uniform_2_f32(Some(&l), v.x, v.y) }
        }
    }
    pub fn set_vec3(&self, name: &str, v: Vec3) {
        if let Some(l) = self.location(name) {
            unsafe { self.gl.uniform_3_f32(Some(&l), v.x, v.y, v.z) }
        }
    }
    pub fn set_vec4(&self, name: &str, v: Vec4) {
        if let Some(l) = self.location(name) {
            unsafe { self.gl.uniform_4_f32(Some(&l), v.x, v.y, v.z, v.w) }
        }
    }
    pub fn set_mat3(&self, name: &str, m: &Mat3) {
        if let Some(l) = self.location(name) {
            unsafe { self.gl.uniform_matrix_3_f32_slice(Some(&l), false, &m.to_cols_array()) }
        }
    }
    pub fn set_mat4(&self, name: &str, m: &Mat4) {
        if let Some(l) = self.location(name) {
            unsafe { self.gl.uniform_matrix_4_f32_slice(Some(&l), false, &m.to_cols_array()) }
        }
    }
}

impl Drop for Shader {
    fn drop(&mut self) {
        unsafe { self.gl.delete_program(self.program) }
    }
}
