struct PartUniforms {
    mvp: mat4x4<f32>,
    mult_color: vec4<f32>,
    screen_color: vec4<f32>,
    offset_opacity: vec4<f32>, // xy = mesh origin offset, z = opacity, w = unused
};

@group(0) @binding(0)
var<uniform> u_part: PartUniforms;

@group(1) @binding(0)
var t_albedo: texture_2d<f32>;

@group(1) @binding(1)
var s_albedo: sampler;

struct VertexInput {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) deform: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    let p = vec2<f32>(
        in.pos.x - u_part.offset_opacity.x + in.deform.x,
        in.pos.y - u_part.offset_opacity.y + in.deform.y
    );
    out.clip_pos = u_part.mvp * vec4<f32>(p, 0.0, 1.0);
    out.uv = in.uv;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let tex = textureSample(t_albedo, s_albedo, in.uv);
    let screen_rgb = vec3<f32>(1.0) - ((vec3<f32>(1.0) - tex.rgb) * (vec3<f32>(1.0) - u_part.screen_color.rgb * tex.a));
    let rgb = screen_rgb * u_part.mult_color.rgb;
    let alpha = tex.a * u_part.offset_opacity.z;
    return vec4<f32>(rgb * alpha, alpha);
}
