use hobel::{ShaderParamField, ShaderParams};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    color: [f32; 4],
}

impl ShaderParams for Params {
    const FIELDS: &'static [ShaderParamField] = &[ShaderParamField {
        name: "color",
        ty: "vec4<f32>",
        offset: 0,
        size: 16,
    }];
}

#[test]
fn downstream_shader_checker_validates_source_and_parameter_layout() {
    let source = r#"
        struct Params { color: vec4<f32>, };
        @fragment fn shade(input: HobelShaderIn) -> @location(0) vec4<f32> {
            return hobel_sample(input.uv) * u_hobel.params[0];
        }
    "#;
    hobel::check_shader!(Params, source, "Params", "shade").unwrap();
    hobel::check_shader!(source, entry = "shade").unwrap();
    assert!(hobel::check_shader!(Params, source, "Params")
        .unwrap_err()
        .contains("fs_main"));
    let mismatch = source.replace("color: vec4<f32>", "color: vec4<u32>");
    assert!(hobel::check_shader!(Params, &mismatch, "Params", "shade")
        .unwrap_err()
        .contains("color"));
}
