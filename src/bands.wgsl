struct Bands {
    color: vec4<f32>,
    accent: vec4<f32>,
}
@group(3) @binding(0) var<uniform> bands: Bands;

@fragment
fn fragment(@location(0) world: vec4<f32>, @location(1) normal: vec3<f32>) -> @location(0) vec4<f32> {
    let x = (world.y + 0.35 * world.x) * bands.color.w;
    let width = max(fwidth(x), 0.001);
    let stripe = smoothstep(0.32 - width, 0.32 + width, abs(fract(x) - 0.5));
    let light = 0.4 + 0.6 * max(dot(normalize(normal), normalize(vec3<f32>(-0.4, 0.7, 0.6))), 0.0);
    return vec4<f32>(mix(bands.color.rgb, bands.accent.rgb, stripe) * light, 1.0);
}
