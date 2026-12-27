//! The graphics chip's own clock: how long it takes over a step, from the times it writes as each
//! pass starts and ends ([`crate::work`]). One step in [`TIMED_EVERY`] is timed, and none while the
//! last one's times are still being read back: nothing ever waits for them.

use crate::work::{self, Count, TIMED_EVERY};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// The most passes a step has: a liquid's parts, its maps, its sparkles and its fastest flow.
const MOST_PASSES: u32 = 16;
/// Bytes a time takes, and the times a pass writes: its start and its end.
const TIME: u64 = 8;
const TIMES: u32 = 2;

/// What a device must be opened with to be timed, where `adapter` can.
pub fn wanted(adapter: &wgpu::Adapter) -> wgpu::Features {
    adapter.features() & wgpu::Features::TIMESTAMP_QUERY
}

/// A device as `wgpu` opens one by itself, but timed where `adapter` can.
pub fn timed(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    wgpu::DeviceDescriptor {
        required_features: wanted(adapter),
        ..Default::default()
    }
}

pub(super) struct Clock {
    set: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    back: wgpu::Buffer,
    ns_a_tick: f64,
    /// Steps taken so far, and one more has begun with none of its passes yet.
    steps: u64,
    begun: bool,
    /// The passes of the step under way timed so far; `None` when it isn't timed.
    passes: Option<u32>,
    /// A step's times are on their way back.
    reading: Arc<AtomicBool>,
}

impl Clock {
    /// A clock, where the device gives times.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Clock> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let count = MOST_PASSES * TIMES;
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("engine clock"),
                size: u64::from(count) * TIME,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Clock {
            set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("engine clock"),
                ty: wgpu::QueryType::Timestamp,
                count,
            }),
            resolved: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            back: buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
            ns_a_tick: f64::from(queue.get_timestamp_period()),
            steps: 0,
            begun: false,
            passes: None,
            reading: Arc::new(AtomicBool::new(false)),
        })
    }

    /// A step begins. (It may come to nothing: a gas is asked for more often than it steps.)
    pub fn begin(&mut self) {
        self.begun = true;
        self.passes = None;
    }

    /// The step under way has times to read back.
    pub fn timing(&self) -> bool {
        self.passes.is_some_and(|p| p > 0)
    }

    /// Where the step's next pass writes its times, if it is timed.
    pub fn pass(&mut self) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
        if std::mem::take(&mut self.begun) {
            self.steps += 1;
            let due = self.steps.is_multiple_of(TIMED_EVERY);
            self.passes = (due && !self.reading.load(Ordering::Acquire)).then_some(0);
        }
        let at = self.passes.filter(|p| *p < MOST_PASSES)?;
        self.passes = Some(at + 1);
        Some(wgpu::ComputePassTimestampWrites {
            query_set: &self.set,
            beginning_of_pass_write_index: Some(at * TIMES),
            end_of_pass_write_index: Some(at * TIMES + 1),
        })
    }

    /// The step's last commands, in `encoder`: its times copied out to be read back.
    pub fn end(&self, encoder: &mut wgpu::CommandEncoder) {
        let Some(passes) = self.passes.filter(|_| self.timing()) else {
            return;
        };
        let times = passes * TIMES;
        encoder.resolve_query_set(&self.set, 0..times, &self.resolved, 0);
        encoder.copy_buffer_to_buffer(&self.resolved, 0, &self.back, 0, u64::from(times) * TIME);
    }

    /// Asks for the times once the step is on its way to the chip (after `queue.submit`).
    pub fn ask(&mut self) {
        let Some(passes) = self.passes.take().filter(|p| *p > 0) else {
            return;
        };
        self.reading.store(true, Ordering::Release);
        let (back, reading, ns_a_tick) = (self.back.clone(), self.reading.clone(), self.ns_a_tick);
        let bytes = u64::from(passes * TIMES) * TIME;
        self.back
            .slice(..bytes)
            .map_async(wgpu::MapMode::Read, move |r| {
                if r.is_ok() {
                    let ticks = back.slice(..bytes).get_mapped_range().ok();
                    let ticks = ticks.and_then(|t| ran(&t));
                    back.unmap();
                    if let Some(ticks) = ticks {
                        work::add(Count::Timed, 1);
                        work::add(Count::TimedNs, (ticks as f64 * ns_a_tick) as u64);
                    }
                }
                reading.store(false, Ordering::Release);
            });
    }
}

/// How long passes with these `times` (each its start and its end) ran together, ticks; `None`
/// when a clock went back between two (a chip that slept may start its clock anew).
fn ran(times: &[u8]) -> Option<u64> {
    let ticks: Vec<u64> = times
        .as_chunks::<{ TIME as usize }>()
        .0
        .iter()
        .map(|b| u64::from_le_bytes(*b))
        .collect();
    ticks
        .as_chunks::<{ TIMES as usize }>()
        .0
        .iter()
        .map(|[from, to]| to.checked_sub(*from))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::ran;

    #[test]
    fn passes_add_up_and_a_clock_that_went_back_gives_nothing() {
        let times = |t: &[u64]| -> Vec<u8> { t.iter().flat_map(|t| t.to_le_bytes()).collect() };
        assert_eq!(ran(&times(&[10, 15, 20, 27])), Some(12));
        assert_eq!(ran(&times(&[10, 15, 20, 3])), None);
    }
}
