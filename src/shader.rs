//! Shaders that applications write, and the values they run with.

use std::{
    cell::{Cell, RefCell},
    fmt,
    rc::Rc,
};

use crate::{
    draw::next_id,
    geom::{Color, Vec2},
};

/// A function in GLSL that decides the colour of every pixel of a box or a picture. Use it through
/// a [`Material`].
///
/// ```
/// # use pleach::prelude::*;
/// let stripes = Shader::new(
///     "uniform vec4 tint;
///     uniform float width;
///
///     vec4 paint(vec2 uv, vec4 base) {
///         float on = step(0.5, fract(uv.x * size.x / width));
///         return mix(base, tint, on * tint.a);
///     }",
/// );
/// let style = StyleOverride {
///     material: Some(Material::new(&stripes).set("tint", Color::hex(0xff2e2e)).set("width", 12.0)),
///     ..StyleOverride::default()
/// };
/// ```
///
/// `uv` goes from 0 at the top left to 1 at the bottom right, and `base` is the colour that would be
/// there without the shader. The result is the new colour, with plain (not premultiplied) alpha.
/// There is also `size`, in logical pixels, and `time`, in seconds. A shader that uses `time` is
/// drawn again all the time, for as long as it can be seen. It stands still while the window is
/// minimised or [motion](crate::Ui::set_motion) is off.
///
/// Round corners, borders, clipping and fading happen afterwards, so the function need not care.
/// The language is GLSL 3.30. If there is a mistake, the normal colour is drawn, and
/// [`Ui::on_shader_error`](crate::Ui::on_shader_error) tells what is wrong.
///
/// Cloning is cheap, and all clones are the same shader.
#[derive(Clone)]
pub struct Shader(pub(crate) Rc<ShaderData>);

pub(crate) struct ShaderData {
    pub id: u64,
    pub source: RefCell<String>,
    /// Counts up with every new source.
    pub version: Cell<u64>,
    pub uses_time: Cell<bool>,
}

impl Shader {
    pub fn new(source: impl Into<String>) -> Self {
        let source = source.into();
        Shader(Rc::new(ShaderData {
            id: next_id(),
            uses_time: Cell::new(uses_time(&source)),
            source: RefCell::new(source),
            version: Cell::new(0),
        }))
    }

    pub(crate) fn replace(&self, source: String) {
        self.0.uses_time.set(uses_time(&source));
        *self.0.source.borrow_mut() = source;
        self.0.version.set(self.0.version.get() + 1);
    }
}

impl PartialEq for Shader {
    fn eq(&self, o: &Self) -> bool {
        self.0.id == o.0.id
    }
}

impl fmt::Debug for Shader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Shader({})", self.0.id)
    }
}

/// Whether the word `time` is in the code, outside of comments.
fn uses_time(source: &str) -> bool {
    let mut code = String::new();
    let mut rest = source;
    while let Some(i) = rest.find("//").into_iter().chain(rest.find("/*")).min() {
        code.push_str(&rest[..i]);
        code.push(' ');
        let end = if rest[i..].starts_with("//") { "\n" } else { "*/" };
        rest = rest[i + 2..].split_once(end).map_or("", |(_, after)| after);
    }
    code.push_str(rest);
    code.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|word| word == "time")
}

/// What a material can give to a `uniform` of its shader.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Uniform {
    /// For `float`, and for `int` and `bool`.
    Float(f32),
    Vec2(Vec2),
    /// For `vec4`, or `vec3` without the alpha, from 0.0 to 1.0.
    Color(Color),
    /// For a `vec4` that is no colour, or a `vec3` without the last number.
    Vec4([f32; 4]),
}

impl Uniform {
    pub(crate) fn numbers(self) -> [f32; 4] {
        match self {
            Uniform::Float(v) => [v, 0.0, 0.0, 0.0],
            Uniform::Vec2(v) => [v.x, v.y, 0.0, 0.0],
            Uniform::Color(c) => [c.r, c.g, c.b, c.a].map(|v| v as f32 / 255.0),
            Uniform::Vec4(v) => v,
        }
    }

    fn mix(self, o: Self, t: f32) -> Self {
        let m = |a: f32, b: f32| a + (b - a) * t;
        match (self, o) {
            (Uniform::Float(a), Uniform::Float(b)) => Uniform::Float(m(a, b)),
            (Uniform::Vec2(a), Uniform::Vec2(b)) => Uniform::Vec2(a + (b - a) * t),
            (Uniform::Color(a), Uniform::Color(b)) => Uniform::Color(a.mix(b, t)),
            (Uniform::Vec4(a), Uniform::Vec4(b)) => Uniform::Vec4(std::array::from_fn(|i| m(a[i], b[i]))),
            _ => o,
        }
    }
}

impl From<f32> for Uniform {
    fn from(v: f32) -> Self {
        Uniform::Float(v)
    }
}

impl From<Vec2> for Uniform {
    fn from(v: Vec2) -> Self {
        Uniform::Vec2(v)
    }
}

impl From<Color> for Uniform {
    fn from(v: Color) -> Self {
        Uniform::Color(v)
    }
}

impl From<[f32; 4]> for Uniform {
    fn from(v: [f32; 4]) -> Self {
        Uniform::Vec4(v)
    }
}

/// A [`Shader`] with values for its uniforms. Many materials can share a shader.
///
/// Put it in the `material` of a [`Style`](crate::Style) or [`StyleOverride`](crate::StyleOverride),
/// or give it to a [`TextureRect`](crate::TextureRect). If the styles of two states have the same
/// shader with different values, those change over smoothly, like colours do.
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub(crate) shader: Shader,
    values: Rc<Vec<(String, Uniform)>>,
}

impl Material {
    pub fn new(shader: &Shader) -> Self {
        Material { shader: shader.clone(), values: Rc::default() }
    }

    /// Sets a uniform. One that is never set keeps the value from the shader, or 0. A name that the
    /// shader does not have is ignored.
    pub fn set(mut self, name: &str, value: impl Into<Uniform>) -> Self {
        let values = Rc::make_mut(&mut self.values);
        match values.iter_mut().find(|(n, _)| n == name) {
            Some((_, v)) => *v = value.into(),
            None => values.push((name.into(), value.into())),
        }
        self
    }

    pub fn get(&self, name: &str) -> Option<Uniform> {
        self.values.iter().find(|(n, _)| n == name).map(|(_, v)| *v)
    }

    pub fn shader(&self) -> &Shader {
        &self.shader
    }

    pub(crate) fn mix(&self, o: &Material, t: f32) -> Material {
        if self == o || self.shader != o.shader {
            return o.clone();
        }
        let values = o.values.iter().map(|(n, b)| (n.clone(), self.get(n).map_or(*b, |a| a.mix(*b, t))));
        Material { shader: o.shader.clone(), values: Rc::new(values.collect()) }
    }
}
