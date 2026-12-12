//! Per-element custom WGSL fragment shaders (`El::shader`), content-keyed shader specifications
//! (`ShaderSpec`) and static or `Live`-backed uniform blocks (`ShaderUniforms`).
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;

use crate::color::Color;
use crate::el::El;
use crate::live::{Live, Source};

/// Maximum number of `f32` uniform scalars a custom element shader can receive (16 `vec4<f32>`
/// slots = 256 bytes).
pub const MAX_SHADER_UNIFORM_FLOATS: usize = 64;

/// Maximum size in bytes of caller uniform data passed to a custom element shader (256 bytes).
pub const MAX_SHADER_UNIFORM_BYTES: usize = MAX_SHADER_UNIFORM_FLOATS * 4;

/// Validates an element shader and its parameter struct using the caller's Naga dependency.
///
/// Add `naga = { version = "30", features = ["wgsl-in"] }` to the calling crate's
/// `[dev-dependencies]` for tests, or `[build-dependencies]` for a build script. Pass the Rust
/// [`crate::ShaderParams`] type, shader source, WGSL struct name, and optionally the fragment
/// entry point (default `"fs_main"`). For shaders without typed parameters, use
/// `check_shader!(source)` or `check_shader!(source, entry = "name")`. The source is checked
/// with Hobel's prelude. The macro
/// returns `Result<(), String>`; it checks WGSL validation and descriptor names, types, offsets
/// and sizes, but cannot verify that the descriptors actually describe the Rust fields.
///
/// ```
/// use hobel::{ShaderParamField, ShaderParams};
/// #[repr(C)]
/// #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
/// struct Params { color: [f32; 4] }
/// impl ShaderParams for Params {
///     const FIELDS: &'static [ShaderParamField] = &[ShaderParamField {
///         name: "color", ty: "vec4<f32>", offset: 0, size: 16,
///     }];
/// }
/// let source = r#"
///     struct Params { color: vec4<f32>, };
///     @fragment fn fs_main(i: HobelShaderIn) -> @location(0) vec4<f32> {
///         return hobel_sample(i.uv) * u_hobel.params[0];
///     }
/// "#;
/// hobel::check_shader!(Params, source, "Params").unwrap();
/// ```
#[macro_export]
macro_rules! check_shader {
    ($source:expr $(,)?) => {
        $crate::check_shader!($source, entry = "fs_main")
    };
    ($source:expr, entry = $entry:expr $(,)?) => {{
        $crate::check_shader!(@module $source, $entry).map(|_| ())
    }};
    (@module $source:expr, $entry:expr) => {{
        (|| -> Result<::naga::Module, String> {
            let entry: &str = $entry;
            let source = format!("{}\n{}", $crate::ELEMENT_SHADER_PRELUDE_WGSL, $source);
            let module = ::naga::front::wgsl::parse_str(&source).map_err(|e| e.emit_to_string(&source))?;
            ::naga::valid::Validator::new(::naga::valid::ValidationFlags::all(), ::naga::valid::Capabilities::default())
                .validate(&module).map_err(|e| e.to_string())?;
            if !module.entry_points.iter().any(|p| p.stage == ::naga::ShaderStage::Fragment && p.name == entry) {
                return Err(format!("WGSL fragment entry point {entry} not found"));
            }
            Ok(module)
        })()
    }};
    ($params:ty, $source:expr, $name:expr $(,)?) => {
        $crate::check_shader!($params, $source, $name, "fs_main")
    };
    ($params:ty, $source:expr, $name:expr, $entry:expr $(,)?) => {{
        (|| -> Result<(), String> {
            use ::naga::{ScalarKind, TypeInner, VectorSize};
            $crate::__validate_shader_params::<$params>()?;
            let name: &str = $name;
            let module = $crate::check_shader!(@module $source, $entry)?;
            let (_, ty) = module.types.iter().find(|(_, t)| t.name.as_deref() == Some(name))
                .ok_or_else(|| format!("WGSL struct {name} not found"))?;
            let TypeInner::Struct { members, span } = &ty.inner else {
                return Err(format!("WGSL {name} is not a struct"));
            };
            let fields = <$params as $crate::ShaderParams>::FIELDS;
            if members.len() != fields.len() { return Err(format!("WGSL {name}: field count differs from Rust")); }
            let mut layout = ::naga::proc::Layouter::default();
            layout.update(module.to_ctx()).map_err(|e| e.to_string())?;
            for (member, field) in members.iter().zip(fields) {
                let scalar = |s: ::naga::Scalar| match (s.kind, s.width) {
                    (ScalarKind::Float, 4) => Some("f32"), (ScalarKind::Uint, 4) => Some("u32"),
                    (ScalarKind::Sint, 4) => Some("i32"), _ => None,
                };
                let actual = match module.types[member.ty].inner {
                    TypeInner::Scalar(s) => scalar(s).map(str::to_owned),
                    TypeInner::Vector { size, scalar: s } => scalar(s).map(|s| {
                        let n = match size { VectorSize::Bi => 2, VectorSize::Tri => 3, VectorSize::Quad => 4 };
                        format!("vec{n}<{s}>")
                    }),
                    _ => None,
                };
                if member.name.as_deref() != Some(field.name) || actual.as_deref() != Some(field.ty)
                    || member.offset as usize != field.offset || layout[member.ty].size as usize != field.size {
                    return Err(format!("shader field {} differs from WGSL (name {:?}, type {:?}, offset {}, size {})",
                        field.name, member.name, actual, member.offset, layout[member.ty].size));
                }
            }
            if *span as usize != ::std::mem::size_of::<$params>() {
                return Err(format!("WGSL {name}: struct size differs from Rust"));
            }
            Ok(())
        })()
    }};
}

/// Content-addressed WGSL fragment shader specification for [`ElementShader`].
///
/// Construct once (for example from `include_str!("effect.wgsl")`) and clone cheaply across
/// frames. The GPU pipeline cache keys on [`Self::content_hash`], so distinct clones or freshly
/// constructed specs with identical WGSL source and entry point share the same compiled pipeline.
#[derive(Clone, Debug)]
pub struct ShaderSpec {
    source: Arc<str>,
    entry_point: Arc<str>,
    hash: u64,
    uses_time: bool,
    filter_reach: f32,
}

impl ShaderSpec {
    /// Creates a shader specification from WGSL fragment source using the default `"fs_main"`
    /// entry point.
    pub fn new(source: impl Into<Arc<str>>) -> Self {
        Self::with_entry_point(source, "fs_main")
    }

    /// Creates a shader specification from WGSL fragment source and a custom fragment entry point
    /// name.
    pub fn with_entry_point(source: impl Into<Arc<str>>, entry_point: impl Into<Arc<str>>) -> Self {
        let source: Arc<str> = source.into();
        let entry_point: Arc<str> = entry_point.into();
        let hash = hash_shader_spec(&source, &entry_point);
        Self {
            source,
            entry_point,
            hash,
            uses_time: false,
            filter_reach: 0.0,
        }
    }

    /// Requests animation frames while an element using this shader is visible.
    /// The shader can read elapsed seconds from `u_hobel.time`.
    pub fn uses_time(mut self, enabled: bool) -> Self {
        self.uses_time = enabled;
        self
    }

    /// Declares the maximum sampling distance in device pixels for a neighborhood shader.
    /// Non-finite and negative values are treated as zero.
    pub fn filter_reach(mut self, px: f32) -> Self {
        self.filter_reach = if px.is_finite() { px.max(0.0) } else { 0.0 };
        self
    }

    pub(crate) fn reach(&self) -> f32 {
        self.filter_reach
    }

    /// WGSL fragment shader source supplied by the caller (appended after Hobel's prelude).
    #[inline]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Fragment entry point function name (defaults to `"fs_main"`).
    #[inline]
    pub fn entry_point(&self) -> &str {
        &self.entry_point
    }

    /// Content hash derived from the shader source and entry point name.
    #[inline]
    pub fn content_hash(&self) -> u64 {
        self.hash
    }
}

impl PartialEq for ShaderSpec {
    fn eq(&self, other: &Self) -> bool {
        self.hash == other.hash
            && self.uses_time == other.uses_time
            && self.filter_reach == other.filter_reach
            && (Arc::ptr_eq(&self.entry_point, &other.entry_point)
                || self.entry_point == other.entry_point)
            && (Arc::ptr_eq(&self.source, &other.source) || self.source == other.source)
    }
}

impl Eq for ShaderSpec {}

impl Hash for ShaderSpec {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.hash.hash(state);
    }
}

impl From<&str> for ShaderSpec {
    fn from(source: &str) -> Self {
        Self::new(source)
    }
}

impl From<String> for ShaderSpec {
    fn from(source: String) -> Self {
        Self::new(source)
    }
}

impl From<Arc<str>> for ShaderSpec {
    fn from(source: Arc<str>) -> Self {
        Self::new(source)
    }
}

impl From<&ShaderSpec> for ShaderSpec {
    fn from(spec: &ShaderSpec) -> Self {
        spec.clone()
    }
}

fn hash_shader_spec(source: &str, entry_point: &str) -> u64 {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"hobel-element-shader-v1\0");
    hasher.update(entry_point.as_bytes());
    hasher.update(b"\0");
    hasher.update(source.as_bytes());
    let digest = hasher.finalize();
    u64::from_le_bytes(digest.as_bytes()[..8].try_into().unwrap())
}

#[derive(Clone)]
enum LiveUniformSource {
    F32(Live<f32>),
    Vec2(Live<[f32; 2]>),
    Vec4(Live<[f32; 4]>),
    Color(Live<Color>),
}

impl LiveUniformSource {
    #[inline]
    fn source(&self) -> &Arc<Source> {
        match self {
            Self::F32(v) => &v.source,
            Self::Vec2(v) => &v.source,
            Self::Vec4(v) => &v.source,
            Self::Color(v) => &v.source,
        }
    }

    #[inline]
    fn read_into(&self, dst: &mut [f32]) {
        match self {
            Self::F32(v) => {
                if let Some(slot) = dst.first_mut() {
                    *slot = v.get();
                }
            }
            Self::Vec2(v) => {
                let vals = v.get();
                for (d, s) in dst.iter_mut().zip(vals) {
                    *d = s;
                }
            }
            Self::Vec4(v) => {
                let vals = v.get();
                for (d, s) in dst.iter_mut().zip(vals) {
                    *d = s;
                }
            }
            Self::Color(v) => {
                let c = v.get();
                for (d, s) in dst.iter_mut().zip([c.r, c.g, c.b, c.a]) {
                    *d = s;
                }
            }
        }
    }
}

impl std::fmt::Debug for LiveUniformSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::F32(_) => f.write_str("Live<f32>"),
            Self::Vec2(_) => f.write_str("Live<[f32; 2]>"),
            Self::Vec4(_) => f.write_str("Live<[f32; 4]>"),
            Self::Color(_) => f.write_str("Live<Color>"),
        }
    }
}

impl PartialEq for LiveUniformSource {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
            && Arc::ptr_eq(self.source(), other.source())
    }
}

#[derive(Clone, Debug, PartialEq)]
struct LiveUniformBinding {
    offset: u8,
    lanes: u8,
    value: LiveUniformSource,
}

/// Caller uniform parameters for an [`ElementShader`], packing up to
/// [`MAX_SHADER_UNIFORM_FLOATS`] `f32` scalars (16 `vec4<f32>` slots = 256 bytes) with optional
/// [`Live`] bindings that update at display rate without view rebuilds.
///
/// Scalars are packed sequentially in float order into `u_hobel.params: array<vec4<f32>, 16>`:
/// float index `k` lives at `u_hobel.params[k / 4][k % 4]` (or read directly with the WGSL helper
/// `hobel_param(k)`). Values pushed past the 64-float capacity are ignored.
#[derive(Clone, Debug)]
pub struct ShaderUniforms {
    values: [f32; MAX_SHADER_UNIFORM_FLOATS],
    len: u8,
    live: Vec<LiveUniformBinding>,
}

impl Default for ShaderUniforms {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for ShaderUniforms {
    fn eq(&self, other: &Self) -> bool {
        if self.len != other.len || self.live != other.live {
            return false;
        }
        let n = usize::from(self.len);
        self.values[..n]
            .iter()
            .zip(&other.values[..n])
            .all(|(a, b)| a.to_bits() == b.to_bits())
    }
}

impl ShaderUniforms {
    /// Creates an empty uniform block.
    pub const fn new() -> Self {
        Self {
            values: [0.0; MAX_SHADER_UNIFORM_FLOATS],
            len: 0,
            live: Vec::new(),
        }
    }

    /// Number of `f32` scalars currently packed into this block (`0..=64`).
    #[inline]
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    /// Whether no uniform values have been added.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Whether any slot is driven by a [`Live`] value.
    #[inline]
    pub fn has_live(&self) -> bool {
        !self.live.is_empty()
    }

    /// Appends one `f32` scalar.
    pub fn f32(mut self, value: f32) -> Self {
        self.push_slice(&[value]);
        self
    }

    /// Appends a `[f32; 2]` pair.
    pub fn vec2(mut self, value: [f32; 2]) -> Self {
        self.push_slice(&value);
        self
    }

    /// Appends a `[f32; 4]` vector.
    pub fn vec4(mut self, value: [f32; 4]) -> Self {
        self.push_slice(&value);
        self
    }

    /// Appends a linear RGBA [`Color`] as four floats `[r, g, b, a]`.
    pub fn color(mut self, color: Color) -> Self {
        self.push_slice(&[color.r, color.g, color.b, color.a]);
        self
    }

    /// Appends raw little-endian uniform bytes, zero-padded to a 4-byte multiple and truncated to
    /// remaining capacity (up to [`MAX_SHADER_UNIFORM_BYTES`]).
    pub fn bytes(mut self, raw: &[u8]) -> Self {
        let (chunks, rem) = raw.as_chunks::<4>();
        for &chunk in chunks {
            if usize::from(self.len) >= MAX_SHADER_UNIFORM_FLOATS {
                return self;
            }
            let bits = u32::from_le_bytes(chunk);
            self.values[usize::from(self.len)] = f32::from_bits(bits);
            self.len += 1;
        }
        if !rem.is_empty() && usize::from(self.len) < MAX_SHADER_UNIFORM_FLOATS {
            let mut tail = [0u8; 4];
            tail[..rem.len()].copy_from_slice(rem);
            self.values[usize::from(self.len)] = f32::from_bits(u32::from_le_bytes(tail));
            self.len += 1;
        }
        self
    }

    /// Appends a [`Live<f32>`] slot sampled on each frame without rebuilding the view.
    pub fn live_f32(mut self, value: &Live<f32>) -> Self {
        self.push_live(1, LiveUniformSource::F32(value.clone()));
        self
    }

    /// Appends a [`Live<[f32; 2]>`] slot sampled on each frame without rebuilding the view.
    pub fn live_vec2(mut self, value: &Live<[f32; 2]>) -> Self {
        self.push_live(2, LiveUniformSource::Vec2(value.clone()));
        self
    }

    /// Appends a [`Live<[f32; 4]>`] slot sampled on each frame without rebuilding the view.
    pub fn live_vec4(mut self, value: &Live<[f32; 4]>) -> Self {
        self.push_live(4, LiveUniformSource::Vec4(value.clone()));
        self
    }

    /// Appends a [`Live<Color>`] slot (linear `[r, g, b, a]`) sampled on each frame without
    /// rebuilding the view.
    pub fn live_color(mut self, value: &Live<Color>) -> Self {
        self.push_live(4, LiveUniformSource::Color(value.clone()));
        self
    }

    fn push_slice(&mut self, values: &[f32]) {
        for &v in values {
            if usize::from(self.len) >= MAX_SHADER_UNIFORM_FLOATS {
                break;
            }
            self.values[usize::from(self.len)] = v;
            self.len += 1;
        }
    }

    fn push_live(&mut self, lanes: u8, source: LiveUniformSource) {
        let start = usize::from(self.len);
        if start + usize::from(lanes) > MAX_SHADER_UNIFORM_FLOATS {
            return;
        }
        source.read_into(&mut self.values[start..start + usize::from(lanes)]);
        self.live.push(LiveUniformBinding {
            offset: self.len,
            lanes,
            value: source,
        });
        self.len += lanes;
    }

    /// Resolves static uniform floats overlaid with the latest atomic values of all [`Live`]
    /// bindings into the 16 x `vec4<f32>` layout uploaded to `u_hobel.params`.
    pub fn resolve(&self) -> ([[f32; 4]; 16], u32) {
        let mut flat = self.values;
        for binding in &self.live {
            let start = usize::from(binding.offset);
            let end = (start + usize::from(binding.lanes)).min(MAX_SHADER_UNIFORM_FLOATS);
            binding.value.read_into(&mut flat[start..end]);
        }
        let params = std::array::from_fn(|i| {
            let base = i * 4;
            [flat[base], flat[base + 1], flat[base + 2], flat[base + 3]]
        });
        (params, u32::from(self.len))
    }

    pub(crate) fn live_sources(&self) -> impl Iterator<Item = &Arc<Source>> {
        self.live.iter().map(|b| b.value.source())
    }
}

/// Custom WGSL fragment shader attachment for [`El::shader`].
///
/// Isolates the element and its subtree into an offscreen premultiplied `Rgba16Float`
/// texture, passes it to the fragment shader, and composites the result back with the element's
/// opacity, clip, rounded corners, blur and transform.
///
/// Static shaders keep the runtime clock off by default so resting windows draw nothing. Call
/// [`Self::clock(true)`](Self::clock) or [`Self::with_clock`] to opt into `u_hobel.time`.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementShader {
    spec: ShaderSpec,
    uniforms: ShaderUniforms,
    clock: bool,
}

impl ElementShader {
    /// Creates an element shader from a [`ShaderSpec`] or WGSL fragment source string.
    pub fn new(spec: impl Into<ShaderSpec>) -> Self {
        Self {
            spec: spec.into(),
            uniforms: ShaderUniforms::new(),
            clock: false,
        }
    }

    /// Replaces the caller uniform parameters for this shader.
    pub fn uniforms(mut self, uniforms: ShaderUniforms) -> Self {
        self.uniforms = uniforms;
        self
    }

    /// Replaces the uniforms with a checked plain-data parameter block.
    ///
    /// Field descriptors must match both the Rust layout and the shader's WGSL declarations.
    /// The runtime checks the descriptors' packing; verify the WGSL layout in tests.
    /// Integer fields retain their bits; use WGSL `bitcast` when reading them from `u_hobel.params`.
    pub fn params<T: crate::ShaderParams>(mut self, params: &T) -> Result<Self, String> {
        crate::render::element_shader::validate_params::<T>()?;
        self.uniforms = ShaderUniforms::new().bytes(bytemuck::bytes_of(params));
        Ok(self)
    }

    /// Opts into or out of the runtime animation clock (`u_hobel.time`). Defaults to `false` so
    /// static shaders allow the window to go idle.
    pub fn clock(mut self, enabled: bool) -> Self {
        self.clock = enabled;
        self
    }

    /// Shorthand for [`Self::clock(true)`](Self::clock).
    pub fn with_clock(self) -> Self {
        self.clock(true)
    }

    /// Appends one static `f32` uniform parameter.
    pub fn uniform_f32(mut self, value: f32) -> Self {
        self.uniforms = self.uniforms.f32(value);
        self
    }

    /// Appends one static `[f32; 2]` uniform parameter.
    pub fn uniform_vec2(mut self, value: [f32; 2]) -> Self {
        self.uniforms = self.uniforms.vec2(value);
        self
    }

    /// Appends one static `[f32; 4]` uniform parameter.
    pub fn uniform_vec4(mut self, value: [f32; 4]) -> Self {
        self.uniforms = self.uniforms.vec4(value);
        self
    }

    /// Appends one static linear RGBA [`Color`] uniform parameter.
    pub fn uniform_color(mut self, color: Color) -> Self {
        self.uniforms = self.uniforms.color(color);
        self
    }

    /// Appends raw little-endian uniform bytes (padded to 4-byte float slots).
    pub fn uniform_bytes(mut self, raw: &[u8]) -> Self {
        self.uniforms = self.uniforms.bytes(raw);
        self
    }

    /// Appends a [`Live<f32>`] uniform parameter that animates without view rebuilds.
    pub fn live_f32(mut self, value: &Live<f32>) -> Self {
        self.uniforms = self.uniforms.live_f32(value);
        self
    }

    /// Appends a [`Live<[f32; 2]>`] uniform parameter that animates without view rebuilds.
    pub fn live_vec2(mut self, value: &Live<[f32; 2]>) -> Self {
        self.uniforms = self.uniforms.live_vec2(value);
        self
    }

    /// Appends a [`Live<[f32; 4]>`] uniform parameter that animates without view rebuilds.
    pub fn live_vec4(mut self, value: &Live<[f32; 4]>) -> Self {
        self.uniforms = self.uniforms.live_vec4(value);
        self
    }

    /// Appends a [`Live<Color>`] uniform parameter that animates without view rebuilds.
    pub fn live_color(mut self, value: &Live<Color>) -> Self {
        self.uniforms = self.uniforms.live_color(value);
        self
    }

    /// Shader source and content key.
    #[inline]
    pub fn spec(&self) -> &ShaderSpec {
        &self.spec
    }

    /// Caller uniform parameters.
    #[inline]
    pub fn uniform_data(&self) -> &ShaderUniforms {
        &self.uniforms
    }

    /// Whether this shader opted into the runtime clock (`u_hobel.time`).
    #[inline]
    pub const fn uses_clock(&self) -> bool {
        self.clock || self.spec.uses_time
    }

    /// Whether any uniform parameter is backed by a [`Live`] value.
    #[inline]
    pub fn has_live(&self) -> bool {
        self.uniforms.has_live()
    }

    pub(crate) fn live_sources(&self) -> impl Iterator<Item = &Arc<Source>> {
        self.uniforms.live_sources()
    }
}

impl El {
    /// Runs a custom WGSL fragment shader over this element and its rendered subtree.
    ///
    /// Hobel isolates the element's subtree into an offscreen premultiplied `Rgba16Float`
    /// texture, invokes the caller's fragment entry point (default `fs_main`), and composites the
    /// shaded output back with the element's clip, rounded corners, opacity, blur and transform.
    /// Return premultiplied RGBA in the active blend space. `hobel_sample_srgb` converts a sample
    /// to straight sRGB, and `hobel_from_srgb` converts straight sRGB back to premultiplied output
    /// for either linear-light or sRGB blending.
    ///
    /// Hobel prepends a prelude providing:
    /// - `@group(0) @binding(0) var t_src: texture_2d<f32>` (the element's isolated texture)
    /// - `@group(0) @binding(1) var s_src: sampler` (linear clamping sampler)
    /// - `@group(0) @binding(2) var<uniform> u_hobel: HobelShaderUniforms` with `size`,
    ///   `pixel_size`, `layer_offset`, `layer_size`, `scale`, `time`, `param_count`, and
    ///   `params: array<vec4<f32>, 16>`
    /// - `HobelShaderIn { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> }`
    /// - Helpers: `hobel_sample(uv)`, `hobel_sample_srgb(uv)`, `hobel_src_uv(uv)`,
    ///   `hobel_to_srgb(c)`, `hobel_from_srgb(c)`, `hobel_linear_to_srgb(rgb)`,
    ///   `hobel_srgb_to_linear(rgb)`, and `hobel_param(index)`.
    ///
    /// When shaders cannot run (on `CpuPainter`, when layer isolation is unavailable, or if WGSL
    /// compilation/validation fails), Hobel draws the element unshaded without panicking.
    ///
    /// ```
    /// use hobel::{Color, ElementShader, ShaderSpec, el};
    ///
    /// let invert = ShaderSpec::new(r#"
    ///     @fragment
    ///     fn fs_main(in: HobelShaderIn) -> @location(0) vec4<f32> {
    ///         let c = hobel_sample_srgb(in.uv);
    ///         return hobel_from_srgb(vec4<f32>(1.0 - c.rgb, c.a));
    ///     }
    /// "#);
    /// let card = el().size(64.0, 64.0).fill(Color::WHITE).shader(ElementShader::new(&invert));
    /// # let _ = card;
    /// ```
    pub fn shader(mut self, shader: ElementShader) -> Self {
        self.vis.cold_mut().shader = Some(Rc::new(shader));
        self
    }
}
