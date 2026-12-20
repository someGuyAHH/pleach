//! The programs made from the shaders of applications.

use std::{collections::HashMap, rc::Rc};

use glow::HasContext;

use crate::{
    render::gl::{COMMON, VERTEX, link},
    shader::{Material, Shader, ShaderData},
};

/// What comes before the code of the application. Its own lines are counted from 1.
const BEFORE: &str = "uniform float time;\nvec2 size;\n#line 1\n";

const AFTER: &str = r#"
uniform float u_scale;

void main() {
    pl_clip();
    vec2 half_size = v_rect.zw * 0.5;
    vec2 p = v_pos - v_rect.xy - half_size;
    vec2 uv = p / v_rect.zw + 0.5;
    size = v_rect.zw / u_scale;
    if (int(v_params.z) == 5) {
        color = pl_premul(clamp(paint(uv, texture(u_image, v_uv)), 0.0, 1.0)) * v_fill.a;
        if (v_radii != vec4(0.0)) color *= clamp(0.5 - pl_box(p, half_size, v_radii), 0.0, 1.0);
        return;
    }
    // Only the result fades, not what the shader gets to see.
    vec4 base = mix(v_fill, v_fill2, clamp(uv.y, 0.0, 1.0));
    vec4 c = pl_premul(clamp(paint(clamp(uv, 0.0, 1.0), base), 0.0, 1.0)) * v_params.y;
    float d = pl_box(p, half_size, v_radii);
    color = pl_border(c, d, p, half_size) * clamp(0.5 - d, 0.0, 1.0);
}
"#;

struct Uniform {
    name: String,
    kind: u32,
    at: glow::UniformLocation,
    /// What the code of the shader sets it to.
    usual: [f32; 4],
}

struct Program {
    program: glow::Program,
    size: Option<glow::UniformLocation>,
    scale: Option<glow::UniformLocation>,
    time: Option<glow::UniformLocation>,
    values: Vec<Uniform>,
}

struct Known {
    owner: std::rc::Weak<ShaderData>,
    version: u64,
    /// The last one that worked.
    program: Option<Program>,
}

#[derive(Default)]
pub(super) struct Shaders {
    known: HashMap<u64, Known>,
    failures: Vec<(Shader, String)>,
}

impl Shaders {
    /// Compiles the shader if it is new or has changed. Returns whether it can be used.
    pub unsafe fn prepare(&mut self, gl: &glow::Context, shader: &Shader) -> bool {
        let data = &shader.0;
        let version = data.version.get();
        let old = match self.known.remove(&data.id) {
            Some(k) if k.version == version => {
                let works = k.program.is_some();
                self.known.insert(data.id, k);
                return works;
            }
            k => k.and_then(|k| k.program),
        };
        let program = match unsafe { Program::new(gl, &data.source.borrow()) } {
            Ok(new) => {
                if let Some(old) = old {
                    unsafe { gl.delete_program(old.program) };
                }
                Some(new)
            }
            Err(e) => {
                self.failures.push((shader.clone(), e));
                old
            }
        };
        let works = program.is_some();
        self.known.insert(data.id, Known { owner: Rc::downgrade(data), version, program });
        works
    }

    /// Makes the program of a material current. Returns whether there is one.
    pub unsafe fn bind(&self, gl: &glow::Context, m: &Material, window: (u32, u32), scale: f32, time: f32) -> bool {
        let Some(p) = self.known.get(&m.shader.0.id).and_then(|k| k.program.as_ref()) else { return false };
        unsafe {
            gl.use_program(Some(p.program));
            gl.uniform_2_f32(p.size.as_ref(), window.0 as f32, window.1 as f32);
            gl.uniform_1_f32(p.scale.as_ref(), scale);
            gl.uniform_1_f32(p.time.as_ref(), time);
            for u in &p.values {
                let [x, y, z, w] = m.get(&u.name).map_or(u.usual, |v| v.numbers());
                let at = Some(&u.at);
                match u.kind {
                    glow::FLOAT => gl.uniform_1_f32(at, x),
                    glow::FLOAT_VEC2 => gl.uniform_2_f32(at, x, y),
                    glow::FLOAT_VEC3 => gl.uniform_3_f32(at, x, y, z),
                    glow::FLOAT_VEC4 => gl.uniform_4_f32(at, x, y, z, w),
                    _ => gl.uniform_1_i32(at, x as i32),
                }
            }
        }
        true
    }

    pub fn take_failures(&mut self) -> Vec<(Shader, String)> {
        std::mem::take(&mut self.failures)
    }

    /// Deletes the programs of shaders that are gone, or all of them.
    pub unsafe fn clean_up(&mut self, gl: &glow::Context, all: bool) {
        self.known.retain(|_, k| {
            let used = !all && k.owner.strong_count() > 0;
            if !used && let Some(p) = &k.program {
                unsafe { gl.delete_program(p.program) };
            }
            used
        });
    }
}

impl Program {
    unsafe fn new(gl: &glow::Context, source: &str) -> Result<Self, String> {
        unsafe {
            let program = link(gl, VERTEX, &[COMMON, BEFORE, source, AFTER].concat())?;
            let mut values = Vec::new();
            for i in 0..gl.get_active_uniforms(program) {
                let Some(u) = gl.get_active_uniform(program, i) else { continue };
                let simple = matches!(
                    u.utype,
                    glow::FLOAT | glow::FLOAT_VEC2 | glow::FLOAT_VEC3 | glow::FLOAT_VEC4 | glow::INT | glow::BOOL
                );
                let own = u.name == "time" || u.name.starts_with("u_");
                if own || !simple || u.size != 1 {
                    continue;
                }
                let Some(at) = gl.get_uniform_location(program, &u.name) else { continue };
                let mut usual = [0.0; 4];
                gl.get_uniform_f32(program, &at, &mut usual);
                values.push(Uniform { name: u.name, kind: u.utype, at, usual });
            }
            let find = |name| gl.get_uniform_location(program, name);
            Ok(Program { program, size: find("u_size"), scale: find("u_scale"), time: find("time"), values })
        }
    }
}
