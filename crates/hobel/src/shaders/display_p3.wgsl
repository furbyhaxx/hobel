// VK_COLOR_SPACE_DISPLAY_P3_NONLINEAR_EXT uses D65 P3 primaries and the sRGB transfer curve.
fn display_p3(point: vec4<f32>) -> vec4<f32> {
    let color = textureLoad(source, vec2<i32>(point.xy), 0);
    if color.a <= 0.0 { return vec4(0.0); }
    let srgb_to_p3 = mat3x3<f32>(
        vec3(0.82246197, 0.03319420, 0.01708263),
        vec3(0.17753803, 0.96680580, 0.07239744),
        vec3(0.0, 0.0, 0.91051993),
    );
    let linear = saturate(srgb_to_p3 * (color.rgb / color.a));
    let encoded = select(1.055 * pow(linear, vec3(1.0 / 2.4)) - 0.055, 12.92 * linear, linear <= vec3(0.0031308));
    return vec4(encoded, color.a);
}

@fragment fn p3_straight(@builtin(position) point: vec4<f32>) -> @location(0) vec4<f32> {
    return display_p3(point);
}

@fragment fn p3_premultiplied(@builtin(position) point: vec4<f32>) -> @location(0) vec4<f32> {
    let color = display_p3(point);
    return vec4(color.rgb * color.a, color.a);
}
