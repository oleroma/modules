//! How fast a fluid flows, read back from the card a frame late, and how many steps a frame is
//! taken in for it ([`parts`]): the same rule for a liquid and a gas.

use super::GROUP;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

/// The most cells the flow may cross in a step: a frame in which the liquid ran faster is
/// stepped in parts. (Olex 2026-12-13: a strong stream "rips into bursts where high velocity
/// areas meet". At 60 frames a second the flow crossed about 25 cells a step there, past what
/// carrying the mass across cells and pushing it back by pressure hold: spots emptied and others
/// heaped a hundred times deep. Crossing 6 or fewer, they stay within the layer.)
pub(super) const MOST_CELLS_A_STEP: f32 = 4.0;
/// The same for a gas, counted with a source's kick in the step (a jet's), which is what tears
/// the air it starts from.
pub(super) const MOST_CELLS_A_GAS_STEP: f32 = 2.5;
/// The same for a sealed gas, which carries no air: its flow tears all the same where a jet starts from
/// still gas, into black holes and specks. (Olex 2027-01-01: "a lot of tiny swirls that look like it's
/// tearing". Filmed with the hardest jets at 30 frames a second: torn in one step a frame, clean at 12,
/// 20 and 28 cells, the first wisps at 35.)
pub(super) const MOST_CELLS_A_SEALED_STEP: f32 = 20.0;
/// The most parts a frame is stepped in (the cost: each is a whole step).
const MOST_PARTS: usize = 8;
/// The same for a sealed gas. One that asks for more runs slower for that frame ([`held`]): a card that
/// fell behind had longer frames, which asked for more steps, and fell further behind. (Olex 2027-01-01:
/// "and it lags".)
pub(super) const MOST_SEALED_PARTS: usize = 3;

/// How many equal steps a frame of `dt` seconds is taken in for a flow of `flow` cells a second at
/// its fastest, kicked `kick` cells a second faster each second (before the pressure evens it
/// out), each crossing at most `most` cells.
pub(super) fn parts(flow: f32, kick: f32, dt: f32, most: f32) -> usize {
    (1..MOST_PARTS)
        .find(|&n| {
            let step = dt / n as f32;
            (flow + kick * step) * step <= most
        })
        .unwrap_or(MOST_PARTS)
}

/// How much of a frame of `dt` seconds a flow as in [`parts`] runs when it may take `steps` steps: all
/// of it, or as long as so many steps go without one crossing more than `most` cells.
pub(super) fn held(flow: f32, kick: f32, dt: f64, most: f32, steps: usize) -> f64 {
    // The step in which (flow + kick * step) * step is `most`.
    let step = 2.0 * most / (flow + (flow * flow + 4.0 * kick * most).sqrt());
    dt.min(steps as f64 * f64::from(step))
}

/// The fastest a fluid flows (and, a liquid's, the most of a cell it empties or heaps one way),
/// read back from the card a frame late: each frame's reading is asked for once the last one has
/// come back.
pub(super) struct Fastest {
    /// The card's reading, and the copy the processor maps.
    on_card: wgpu::Buffer,
    back: wgpu::Buffer,
    /// 0: none asked, 1: on its way, 2: back (mapped).
    state: Arc<AtomicU8>,
    /// The last reading.
    last: Speeds,
}

/// What [`Fastest`] reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Speeds {
    /// The fastest flow: a liquid's in cells a second (maps.wgsl's cs_fastest), a gas's in design
    /// units a second ([`OfAGas`]).
    pub flow: f32,
    /// The most a liquid's flow empties or heaps a cell through its two sides one way, cells a
    /// second; the most a gas's flow changes by the pressure's push in a step, design units a
    /// second: what its sources kicked it by.
    pub taken: f32,
    /// The most gas in a cell (a liquid's: 0, not read).
    pub most: f32,
}

const SPEEDS_BYTES: u64 = 12;
/// Where the passes bind the reading.
const READING_BINDING: u32 = 11;

impl Fastest {
    pub fn new(device: &wgpu::Device) -> Fastest {
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("fastest"),
                size: SPEEDS_BYTES,
                usage,
                mapped_at_creation: false,
            })
        };
        Fastest {
            on_card: buffer(
                wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_SRC
                    | wgpu::BufferUsages::COPY_DST,
            ),
            back: buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
            state: Arc::new(AtomicU8::new(0)),
            last: Speeds::default(),
        }
    }

    /// Whether another reading can be asked for: none is on its way.
    pub fn idle(&self) -> bool {
        self.state.load(Ordering::Acquire) == 0
    }

    /// The last reading, taking in one that has come back.
    pub fn read(&mut self) -> Speeds {
        if self.state.load(Ordering::Acquire) == 2 {
            self.last = match self.back.slice(..).get_mapped_range() {
                Ok(bytes) => {
                    let at = |k: usize| {
                        let v = f32::from_le_bytes(std::array::from_fn(|b| bytes[4 * k + b]));
                        if v.is_finite() {
                            v
                        } else {
                            0.0
                        }
                    };
                    Speeds {
                        flow: at(0),
                        taken: at(1),
                        most: at(2),
                    }
                }
                Err(_) => Speeds::default(),
            };
            self.back.unmap();
            self.state.store(0, Ordering::Release);
        }
        self.last
    }

    /// The reading taken on the card into `encoder` by a pass (its pipeline and layout) that reads
    /// `entries` of a grid `size` cells.
    pub fn record(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        (pipeline, layout): (&wgpu::ComputePipeline, &wgpu::BindGroupLayout),
        entries: &[wgpu::BindGroupEntry],
        size: [u32; 2],
        times: Option<wgpu::ComputePassTimestampWrites>,
    ) {
        self.state.store(1, Ordering::Release);
        let reading = wgpu::BindGroupEntry {
            binding: READING_BINDING,
            resource: self.on_card.as_entire_binding(),
        };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fastest"),
            layout,
            entries: &[entries, &[reading]].concat(),
        });
        encoder.clear_buffer(&self.on_card, 0, None);
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("fastest"),
                timestamp_writes: times,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(size[0].div_ceil(GROUP), size[1].div_ceil(GROUP), 1);
        }
        encoder.copy_buffer_to_buffer(&self.on_card, 0, &self.back, 0, SPEEDS_BYTES);
    }

    /// Asks for this frame's reading once it is on its way to the card (after `queue.submit`).
    pub fn ask(&self) {
        let state = self.state.clone();
        self.back
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |r| {
                state.store(if r.is_ok() { 2 } else { 0 }, Ordering::Release);
            });
    }
}

/// The pass that reads how fast a gas flows, and how much the pressure's push just changed its flow,
/// in its open cells (velocity's z: walls), and how much gas there is at most.
pub(super) struct OfAGas {
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
}

/// (A positive float's bits order as the float does.)
const OF_A_GAS: &str = "
@group(0) @binding(0) var t_flow: texture_2d<f32>;
@group(0) @binding(1) var t_before: texture_2d<f32>;
@group(0) @binding(2) var t_gas: texture_2d<f32>;
@group(0) @binding(11) var<storage, read_write> fastest: array<atomic<u32>, 3>;
@compute @workgroup_size(8, 8)
fn cs_fastest(@builtin(global_invocation_id) id: vec3<u32>) {
    if (all(id.xy < textureDimensions(t_flow))) {
        let v = textureLoad(t_flow, id.xy, 0);
        let open = 1.0 - step(0.5, v.z);
        let push = v.xy - textureLoad(t_before, id.xy, 0).xy;
        atomicMax(&fastest[0], bitcast<u32>(length(v.xy) * open));
        atomicMax(&fastest[1], bitcast<u32>(length(push) * open));
        atomicMax(&fastest[2], bitcast<u32>(max(textureLoad(t_gas, id.xy, 0).x, 0.0) * open));
    }
}
";

impl OfAGas {
    pub fn new(device: &wgpu::Device) -> OfAGas {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gas fastest"),
            source: wgpu::ShaderSource::Wgsl(OF_A_GAS.into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("gas fastest"),
            layout: None,
            module: &module,
            entry_point: Some("cs_fastest"),
            compilation_options: Default::default(),
            cache: None,
        });
        let layout = pipeline.get_bind_group_layout(0);
        OfAGas { pipeline, layout }
    }

    /// Asks `into` for how fast the gas of velocity grid `flow` flows, which was `before` before the
    /// pressure's push, and how much of it (grid `gas`) there is, in a submission of its own.
    pub fn ask(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        into: &Fastest,
        [flow, before, gas]: [&wgpu::Texture; 3],
        times: Option<wgpu::ComputePassTimestampWrites>,
    ) {
        let views = [flow, before, gas].map(|t| t.create_view(&Default::default()));
        let entries = [0, 1, 2].map(|k| wgpu::BindGroupEntry {
            binding: k as u32,
            resource: wgpu::BindingResource::TextureView(&views[k]),
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        let pass = (&self.pipeline, &self.layout);
        let size = [flow.width(), flow.height()];
        into.record(device, &mut encoder, pass, &entries, size, times);
        queue.submit([encoder.finish()]);
        into.ask();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_stepped_in_as_many_parts_as_its_fastest_flow_asks() {
        let frame = 1.0 / 60.0;
        assert_eq!(parts(0.0, 0.0, frame, 4.0), 1);
        assert_eq!(parts(200.0, 0.0, frame, 4.0), 1, "under 4 cells");
        assert_eq!(parts(200.0, 0.0, 2.0 * frame, 4.0), 2, "6.7 cells");
        assert_eq!(parts(1e6, 0.0, frame, 4.0), MOST_PARTS);
        // A kick of 4 cells in a whole frame is one in each half.
        assert_eq!(parts(0.0, 4.0 / (frame * frame), frame, 2.5), 2);
    }

    #[test]
    fn a_frame_that_asks_for_too_many_steps_is_cut_short_and_no_step_grows() {
        let frame = 1.0 / 60.0;
        assert_eq!(held(0.0, 0.0, frame, 20.0, 3), frame, "still");
        assert_eq!(
            held(3000.0, 0.0, frame, 20.0, 3),
            frame,
            "50 cells, 3 steps"
        );
        for (flow, kick) in [(6000.0, 0.0), (0.0, 1e6), (6000.0, 1e6), (1e5, 1e7)] {
            let long = held(flow, kick, 2.0 * frame, 20.0, 3);
            assert!(long < 2.0 * frame, "{flow} {kick}: {long}");
            let step = long as f32 / 3.0;
            let crossed = (flow + kick * step) * step;
            assert!((crossed - 20.0).abs() < 0.01, "{flow} {kick}: {crossed}");
            // However slow the frames, they are no longer and cost no more.
            assert_eq!(long, held(flow, kick, 4.0 * frame, 20.0, 3));
        }
    }
}
