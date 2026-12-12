// The fluid on the graphics card: the grid's own uniforms and the grids a pass reads (the
// grid a pass writes, and each pass's entry point, follow the solver). The app's WGSL adds
// binding 0 (its own uniforms) and
// `fn gas_source(p: vec2<f32>) -> vec4<f32>`. Made with engine/rust/src/gpu/mod.rs.
struct FluidSim {
    // cells across and down, the step in seconds, a cell's size in design units
    grid: vec4<f32>,
    // the grid's rectangle in design units (a ring: its centre)
    rect: vec4<f32>,
    // swirl, fade, drag, the share of the energy smoothing and drag took that swirl puts back
    k: vec4<f32>,
    // a ring: 1, inner and outer radius, log of their ratio
    ring: vec4<f32>,
    // how soft the flow is to squeeze (1 / (c dt)², c the speed of its pressure waves in cells a
    // step; 0 it can't be crushed), how fast the body grows (its radius's log a second), grip,
    // lift
    k2: vec4<f32>,
    // spread, the pressure solve's over-relaxation, how fast the body moves (design units a
    // second)
    k3: vec4<f32>,
    // how fast the body spins round its centre (radians a second; y runs down, so above 0 is
    // clockwise on the screen), the over-relaxation on the pressure solve's coarsest grid, that
    // grid's cells across (0: the grid has no coarser one), viscosity (design units² a second)
    k4: vec4<f32>,
    // the body's centre (design units), this step's length over the last's, how wide the eddies
    // kept spinning are (cells)
    k5: vec4<f32>,
    // the way the gas rises on the screen (its length the share of the lift that way), and
    // whether it does (1; 0: along the grid's y)
    k6: vec4<f32>,
};
@group(0) @binding(1) var<uniform> u_sim: FluidSim;
@group(0) @binding(2) var t_a: texture_2d<f32>;
@group(0) @binding(3) var t_c: texture_2d<f32>;
@group(0) @binding(4) var t_b: texture_2d<f32>;

// What the app feeds the fluid, four floats a cell (`engine::gpu::Fluid::feed`; nothing fed: 0).
@group(0) @binding(9) var t_feed: texture_2d<f32>;
// What the app fed for the cell at `p` (design units) of a box grid.
fn sim_feed(p: vec2<f32>) -> vec4<f32> {
    let n = vec2<i32>(textureDimensions(t_feed));
    let c = vec2<i32>(floor((p - u_sim.rect.xy) / u_sim.grid.w));
    if (n.x < 2 || any(c < vec2<i32>(0)) || any(c >= n)) {
        return vec4<f32>(0.0);
    }
    return textureLoad(t_feed, c, 0);
}
