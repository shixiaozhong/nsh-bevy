struct Duotone {
    dark: vec4<f32>,
    light: vec4<f32>,
}
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var<uniform> effect: Duotone;

@fragment
fn fragment(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let pixel = textureSample(source, source_sampler, uv);
    let luma = clamp(dot(pixel.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
    let mapped = mix(effect.dark.rgb, effect.light.rgb, luma);
    return vec4<f32>(mix(pixel.rgb, mapped, effect.dark.w), pixel.a);
}
