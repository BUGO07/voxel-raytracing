#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput

@group(0) @binding(0) var color_texture: texture_2d<f32>;
@group(0) @binding(1) var depth_texture: texture_2d<f32>;

struct FragmentOutput {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> FragmentOutput {
    let size = textureDimensions(color_texture);
    let texel = min(vec2<u32>(in.uv * vec2<f32>(size)), size - 1u);

    var out: FragmentOutput;
    out.color = textureLoad(color_texture, texel, 0);
    out.depth = textureLoad(depth_texture, texel, 0).r;
    return out;
}
