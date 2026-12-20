//! A moving sea, drawn with plain OpenGL.

use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use glow::HasContext;
use pleach::{GlContent, GlLoader, GlTarget};

/// Seconds since the start, readable from any thread.
#[derive(Clone, Default)]
pub struct Clock(Arc<AtomicU32>);

impl Clock {
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }

    pub fn advance(&self, seconds: f32) {
        self.0.store((self.get() + seconds).to_bits(), Ordering::Relaxed);
    }
}

const VERTEX: &str = "#version 330 core
out vec2 at;
void main() {
    at = vec2(gl_VertexID & 1, gl_VertexID >> 1);
    gl_Position = vec4(at * 2.0 - 1.0, 0.0, 1.0);
}";

const FRAGMENT: &str = "#version 330 core
in vec2 at;
uniform float time;
uniform float aspect;
out vec4 color;

void main() {
    vec2 p = vec2(at.x * aspect, at.y);
    vec3 c = mix(vec3(0.96, 0.62, 0.38), vec3(0.20, 0.22, 0.42), smoothstep(0.35, 1.0, at.y));
    float sun = length(p - vec2(aspect * 0.68, 0.60));
    c = mix(c, vec3(1.0, 0.90, 0.70), smoothstep(0.092, 0.088, sun));
    for (int i = 0; i < 5; i++) {
        float n = float(i);
        float x = p.x * (2.5 + n) + time * (0.25 + n * 0.12);
        float top = 0.52 - n * 0.1 + 0.018 * (sin(x * 1.7 + n) + sin(x * 2.9 - time * 0.4));
        vec3 wave = mix(vec3(0.42, 0.45, 0.60), vec3(0.05, 0.13, 0.24), n / 4.0);
        c = mix(c, wave, smoothstep(0.0, 0.004, top - p.y));
    }
    color = vec4(c, 1.0);
}";

struct Scene {
    gl: glow::Context,
    program: glow::Program,
    vao: glow::VertexArray,
}

pub struct Waves {
    clock: Clock,
    scene: Option<Scene>,
}

impl Waves {
    pub fn new(clock: Clock) -> Self {
        Waves { clock, scene: None }
    }
}

impl GlContent for Waves {
    fn setup(&mut self, gl: &GlLoader) -> pleach::Result {
        unsafe {
            let gl = glow::Context::from_loader_function_cstr(|name| gl.get_proc_address(name));
            let program = gl.create_program()?;
            for (kind, source) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, FRAGMENT)] {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(shader, source);
                gl.compile_shader(shader);
                gl.attach_shader(program, shader);
                gl.delete_shader(shader);
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(gl.get_program_info_log(program).into());
            }
            let vao = gl.create_vertex_array()?;
            self.scene = Some(Scene { gl, program, vao });
        }
        Ok(())
    }

    fn draw(&mut self, target: &GlTarget) {
        let Some(Scene { gl, program, vao }) = &self.scene else { return };
        unsafe {
            gl.use_program(Some(*program));
            gl.bind_vertex_array(Some(*vao));
            gl.uniform_1_f32(gl.get_uniform_location(*program, "time").as_ref(), self.clock.get());
            let aspect = target.width as f32 / target.height as f32;
            gl.uniform_1_f32(gl.get_uniform_location(*program, "aspect").as_ref(), aspect);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        }
    }

    fn cleanup(&mut self) {
        if let Some(Scene { gl, program, vao }) = self.scene.take() {
            unsafe {
                gl.delete_program(program);
                gl.delete_vertex_array(vao);
            }
        }
    }
}
