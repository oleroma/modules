//! The liquid on the graphics chip, run by the host: the app hands [`Host`] a [`Chip`] (its
//! graphics device and the liquid made on it, which may be made ahead on a thread of its own so
//! no frame waits for its shaders) and runs [`Host::run_chip`] once a frame after the steps; the
//! host feeds the chip each step's input and fills the look's grid from the chip's own
//! ([`Host::uniforms`]). Every app's liquid runs here the same way; the app only draws the
//! chip's maps ([`Chip::liquid`]).

use super::Host;
use crate::gpu::liquid::Liquid;

/// The liquid on one graphics device.
pub struct Chip {
    device: wgpu::Device,
    liquid: Liquid,
    /// The first error a step gave, kept until the chip is made again.
    error: Option<String>,
}

impl Chip {
    /// The liquid on `device` (its passes compiled the first time it steps, or by
    /// [`Chip::warm`]).
    pub fn new(device: &wgpu::Device) -> Chip {
        Chip {
            device: device.clone(),
            liquid: Liquid::new(device),
            error: None,
        }
    }

    /// Takes one step of a still liquid so every pass is compiled before the first frame needs
    /// it (call it on the thread that made the chip, then hand the chip to the host).
    pub fn warm(&mut self, queue: &wgpu::Queue) -> Result<(), String> {
        let mut host = Host {
            gpu: true,
            ..Host::default()
        };
        let r = 24.0;
        let shape = super::Shape {
            cx: 0.0,
            cy: 0.0,
            hx: r,
            hy: r,
            rc: r,
        };
        host.step(host.step_len(), &shape, None);
        let layer = host.layer();
        for i in host.take_fed() {
            self.liquid.step(&self.device, queue, &i, &layer)?;
        }
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        Ok(())
    }

    /// The device it runs on.
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// The liquid: its maps for the look ([`Liquid::maps`]), its grid and cell, its status.
    pub fn liquid(&self) -> &Liquid {
        &self.liquid
    }

    /// The first error a step gave, if one did.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
}

impl Host {
    /// The liquid runs on `chip` from now on (and the host only works out each step's input).
    pub fn attach_chip(&mut self, chip: Chip) {
        self.gpu = true;
        self.chip = Some(chip);
    }

    /// The liquid on the graphics chip of `device`, made now when the host has none on it.
    pub fn use_device(&mut self, device: &wgpu::Device) {
        if self.chip.as_ref().is_none_or(|c| c.device != *device) {
            self.attach_chip(Chip::new(device));
        }
    }

    /// Takes the chip away (its device is going): the host keeps its settings and input, and the
    /// next chip starts its liquid anew.
    pub fn detach_chip(&mut self) -> Option<Chip> {
        self.chip.take()
    }

    /// The chip the liquid runs on, if any.
    pub fn chip(&self) -> Option<&Chip> {
        self.chip.as_ref()
    }

    /// Runs on the chip every step taken since the last call, oldest first: how many. A step's
    /// error is kept ([`Chip::error`]) and the rest still run.
    pub fn run_chip(&mut self, queue: &wgpu::Queue) -> usize {
        let fed = self.take_fed();
        let layer = self.layer();
        let Some(chip) = self.chip.as_mut() else {
            return 0;
        };
        for i in &fed {
            if let Err(e) = chip.liquid.step(&chip.device, queue, i, &layer) {
                chip.error.get_or_insert(e);
            }
        }
        fed.len()
    }

    /// The look's grid block from the chip's own grid, once it has maps: its reach and cells,
    /// and one glint cell a cell.
    pub(super) fn chip_grid(&self) -> Option<[f32; 4]> {
        let l = self.chip.as_ref()?.liquid();
        l.maps().map(|_| l.grid())
    }
}
