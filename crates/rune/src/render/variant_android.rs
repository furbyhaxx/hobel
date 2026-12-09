//! Compact Android fast-path WGSL shaders for plain unrounded rects and unrotated/unscaled R8
//! atlas glyphs.
//!
//! Using minimal vertex outputs (`3` and `3.25` flat vec4s instead of the uber shader's `8.5`
//! vec4s) cuts VS→FS interpolator traffic and Adreno/Mali register pressure in half while staying
//! layout-compatible with the uber `PipelineLayout` and vertex buffer stride.

#[cfg(target_os = "android")]
use super::super::*;

#[cfg(any(target_os = "android", test))]
pub(super) const ANDROID_PLAIN_RECT_WGSL: &str = r#"struct Globals {
    viewport: vec2<f32>,
    pad: vec2<f32>,
    flags: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(3) var<uniform> projection: vec4<f32>;

struct In {
    @builtin(vertex_index) vi: u32,
    @location(0) rect: vec4<f32>,
    @location(2) fill: vec4<f32>,
    @location(6) clip: vec4<f32>,
};

struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) rect: vec4<f32>,
    @location(1) @interpolate(flat) fill: vec4<f32>,
    @location(2) @interpolate(flat) clip: vec4<f32>,
};

@vertex
fn vs(i: In) -> Out {
    let corner = vec2<f32>(f32(i.vi & 1u), f32(i.vi >> 1u));
    let lo = i.rect.xy - vec2<f32>(1.0);
    let hi = i.rect.xy + i.rect.zw + vec2<f32>(1.0);
    let screen = select(lo, hi, corner > vec2<f32>(0.5));
    let size_px = select(g.viewport, projection.zw, projection.z > 0.0);
    let local = screen - projection.xy;
    var o: Out;
    o.pos = vec4<f32>(local.x / size_px.x * 2.0 - 1.0, 1.0 - local.y / size_px.y * 2.0, 0.0, 1.0);
    o.rect = i.rect;
    o.fill = i.fill;
    o.clip = i.clip;
    return o;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    let screen = i.pos.xy + projection.xy;
    let half = i.rect.zw * 0.5;
    let q = abs(screen - (i.rect.xy + half)) - half;
    let d = min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0)));
    let cov = clamp(0.5 - d, 0.0, 1.0);
    let clip = clamp(vec4<f32>(screen - i.clip.xy, i.clip.zw - screen) + vec4<f32>(0.5), vec4<f32>(0.0), vec4<f32>(1.0));
    let source = i.fill * (cov * clip.x * clip.y * clip.z * clip.w);
    if (g.flags.y > 0.5 && projection.z == 0.0 && i.fill.a > 0.0 && i.fill.a < 1.0) {
        return round(clamp(source, vec4<f32>(0.0), vec4<f32>(1.0)) * 255.0) / 255.0;
    }
    return source;
}
"#;

#[cfg(any(target_os = "android", test))]
pub(super) const ANDROID_SIMPLE_GLYPH_WGSL: &str = r#"struct Globals {
    viewport: vec2<f32>,
    pad: vec2<f32>,
    flags: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(3) var<uniform> projection: vec4<f32>;

struct In {
    @builtin(vertex_index) vi: u32,
    @location(0) rect: vec4<f32>,
    @location(2) fill: vec4<f32>,
    @location(4) params: vec4<f32>,
    @location(5) uv: vec4<f32>,
    @location(6) clip: vec4<f32>,
};

struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) rect_uv: vec4<f32>,
    @location(1) @interpolate(flat) fill: vec4<f32>,
    @location(2) @interpolate(flat) clip: vec4<f32>,
    @location(3) @interpolate(flat) gamma: f32,
};

@vertex
fn vs(i: In) -> Out {
    let corner = vec2<f32>(f32(i.vi & 1u), f32(i.vi >> 1u));
    let lo = i.rect.xy;
    let hi = i.rect.xy + i.rect.zw;
    let screen = select(lo, hi, corner > vec2<f32>(0.5));
    let size_px = select(g.viewport, projection.zw, projection.z > 0.0);
    let local = screen - projection.xy;
    var o: Out;
    o.pos = vec4<f32>(local.x / size_px.x * 2.0 - 1.0, 1.0 - local.y / size_px.y * 2.0, 0.0, 1.0);
    o.rect_uv = vec4<f32>(i.rect.xy, i.uv.xy);
    o.fill = i.fill;
    o.clip = i.clip;
    o.gamma = i.params.w;
    return o;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    let screen = i.pos.xy + projection.xy;
    let texel = vec2<i32>(i.rect_uv.zw + floor(screen - i.rect_uv.xy));
    let cov = textureLoad(atlas, texel, 0).r;
    let clip = clamp(vec4<f32>(screen - i.clip.xy, i.clip.zw - screen) + vec4<f32>(0.5), vec4<f32>(0.0), vec4<f32>(1.0));
    let alpha = select(pow(cov, i.gamma), cov, i.gamma == 1.0);
    let source = i.fill * (alpha * clip.x * clip.y * clip.z * clip.w);
    if (g.flags.y > 0.5 && projection.z == 0.0) {
        return round(clamp(source, vec4<f32>(0.0), vec4<f32>(1.0)) * 255.0) / 255.0;
    }
    return source;
}
"#;

/// Android per-kind WGSL builder: keeps the exact bind layout of `Classic`/`Windfoil`, strips
/// Windfoil outline loops from the atlas-only `Kind::Glyph` fast path, short-circuits
/// `clip_alpha_stops` when `packed == vec4(0)`, and moves `srgb_encode` after bilinear mixing for
/// `Kind::Image` so Adreno 6xx GPUs avoid 4× per-pixel `pow` calls and register spills.
#[cfg(target_os = "android")]
pub(super) fn pinned_android_wgsl(kind: u32, windfoil: bool) -> Option<String> {
    let base = if windfoil {
        super::windfoil_wgsl()
    } else {
        super::super::uber_wgsl::classic()
    };
    let mut wgsl = (base.matches(super::PINNED_OFF).count() == 1).then(|| {
        base.replacen(
            super::PINNED_OFF,
            &format!("const PINNED_KIND: f32 = {kind}.0;"),
            1,
        )
    })?;
    if windfoil && kind == Kind::Glyph.as_u32() {
        const OUTLINE_CALL: &str = "        if i.radii.w > 0.0 {\n            cov = outline_glyph(i, screen);\n        } else if i.radii.x > 0.5 && !(i.uv.z > 0.0 || rotated) {\n            cov = lcd_mask(i, screen);\n        } else if i.uv.z > 0.0 || rotated {";
        if wgsl.matches(OUTLINE_CALL).count() == 1 {
            wgsl = wgsl.replacen(OUTLINE_CALL, "        if i.uv.z > 0.0 || rotated {", 1);
        }
    }
    const CLIP_HEAD: &str = "fn clip_alpha_stops(p: vec2<f32>, c: vec4<f32>, packed: vec4<u32>, stops: vec2<f32>) -> f32 {\n    var f = vec4<f32>(0.0);";
    const CLIP_FAST: &str = "fn clip_alpha_stops(p: vec2<f32>, c: vec4<f32>, packed: vec4<u32>, stops: vec2<f32>) -> f32 {\n    if ((packed.x | packed.y | packed.z | packed.w) == 0u) {\n        let hard = clamp(vec4<f32>(p - c.xy, c.zw - p) + vec4<f32>(0.5), vec4<f32>(0.0), vec4<f32>(1.0));\n        return hard.x * hard.y * hard.z * hard.w;\n    }\n    var f = vec4<f32>(0.0);";
    if wgsl.matches(CLIP_HEAD).count() == 1 {
        wgsl = wgsl.replacen(CLIP_HEAD, CLIP_FAST, 1);
    }
    if kind == Kind::Image.as_u32() {
        const OLD_TEXEL: &str = "fn image_texel(t: vec2<i32>, premultiplied: bool) -> vec4<f32> {\n    let c = textureLoad(images, t, 0);\n    if (g.flags.x > 0.5) {\n        if (c.a <= 0.0) { return vec4<f32>(0.0); }\n        let lin = select(c.rgb, c.rgb / c.a, premultiplied);\n        return vec4<f32>(srgb_encode(lin) * c.a, c.a);\n    }\n    if premultiplied { return c; }\n    return vec4<f32>(c.rgb * c.a, c.a);\n}";
        const FAST_TEXEL: &str = "fn image_texel(t: vec2<i32>, premultiplied: bool) -> vec4<f32> {\n    let c = textureLoad(images, t, 0);\n    if premultiplied { return c; }\n    return vec4<f32>(c.rgb * c.a, c.a);\n}";
        const OLD_OUT: &str = "            if (tinted) {\n                col = i.fill * (c.a * cov);\n            } else {\n                col = c * (i.fill.a * cov);\n            }";
        const FAST_OUT: &str = "            if (tinted) {\n                col = i.fill * (c.a * cov);\n            } else {\n                if (g.flags.x > 0.5 && c.a > 0.0) {\n                    c = vec4<f32>(srgb_encode(c.rgb / c.a) * c.a, c.a);\n                }\n                col = c * (i.fill.a * cov);\n            }";
        if wgsl.matches(OLD_TEXEL).count() == 1 && wgsl.matches(OLD_OUT).count() == 1 {
            wgsl = wgsl
                .replacen(OLD_TEXEL, FAST_TEXEL, 1)
                .replacen(OLD_OUT, FAST_OUT, 1);
        }
    }
    Some(wgsl)
}

#[cfg(target_os = "android")]
pub(super) fn make_pinned_android(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    windfoil: bool,
) -> Vec<Option<wgpu::RenderPipeline>> {
    let compile_one = |wgsl: Option<String>| {
        wgsl.and_then(|src| {
            super::compile(device, &src, |shader| {
                Renderer::pipeline(device, layout, shader, format, "vs", Blend::SourceOver)
            })
            .ok()
            .map(|(_, p)| p)
        })
    };
    let mut pinned: Vec<_> = super::PINNED_ANDROID
        .iter()
        .map(|&kind| compile_one(pinned_android_wgsl(kind, windfoil)))
        .collect();
    pinned.push(compile_one(Some(ANDROID_PLAIN_RECT_WGSL.to_owned())));
    pinned.push(compile_one(Some(ANDROID_SIMPLE_GLYPH_WGSL.to_owned())));
    if pinned.iter().any(Option::is_some) {
        pinned
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{ANDROID_PLAIN_RECT_WGSL, ANDROID_SIMPLE_GLYPH_WGSL};

    #[test]
    fn android_compact_shaders_validate_with_naga() {
        for (name, src) in [
            ("android_plain_rect", ANDROID_PLAIN_RECT_WGSL),
            ("android_simple_glyph", ANDROID_SIMPLE_GLYPH_WGSL),
        ] {
            let module = naga::front::wgsl::parse_str(src).unwrap_or_else(|e| {
                panic!("{name} WGSL failed to parse: {}", e.emit_to_string(src))
            });
            let mut validator = naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::empty(),
            );
            validator
                .validate(&module)
                .unwrap_or_else(|e| panic!("{name} WGSL failed naga validation: {e}"));
        }
    }
}
