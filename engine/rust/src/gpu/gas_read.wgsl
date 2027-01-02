// How an app shows a gas's light (`Gases::light`, `Gases::bloom`): put in front of its shader
// (`engine::host::gas::WGSL`). Both pictures are linear light, to add to what is behind the gas.

// Picture `t` at `uv` through a cubic B-spline, four reads between its cells by the linear sampler `s`, so
// a coarse grid shows no creases.
fn gas_light(t: texture_2d<f32>, s: sampler, uv: vec2<f32>) -> vec3<f32> {
    let n = vec2<f32>(textureDimensions(t));
    let at = uv * n - 0.5;
    let i = floor(at);
    let f = at - i;
    let f2 = f * f;
    let f3 = f2 * f;
    let w0 = (1.0 - 3.0 * f + 3.0 * f2 - f3) / 6.0;
    let w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    let w3 = f3 / 6.0;
    let low = w0 + w1;
    let high = 1.0 - low;
    let a = (i - 0.5 + w1 / low) / n;
    let b = (i + 1.5 + w3 / high) / n;
    return low.y * (low.x * textureSampleLevel(t, s, a, 0.0).rgb + high.x * textureSampleLevel(t, s, vec2<f32>(b.x, a.y), 0.0).rgb)
        + high.y * (low.x * textureSampleLevel(t, s, vec2<f32>(a.x, b.y), 0.0).rgb + high.x * textureSampleLevel(t, s, b, 0.0).rgb);
}

// Linear light `c` as a screen's colour (sRGB) at pixel `pos`, dithered by under one 8-bit step, so that
// dim light fades without bands; black stays black.
fn gas_screen(c: vec3<f32>, pos: vec2<f32>) -> vec3<f32> {
    let v = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    let shown = select(1.055 * pow(v, vec3<f32>(1.0 / 2.4)) - 0.055, v * 12.92, v <= vec3<f32>(0.0031308));
    let grain = fract(52.9829189 * fract(dot(pos, vec2<f32>(0.06711056, 0.00583715)))) - 0.5;
    let lift = smoothstep(0.0, 2.0 / 255.0, max(shown.r, max(shown.g, shown.b)));
    return shown + grain * lift / 255.0;
}
