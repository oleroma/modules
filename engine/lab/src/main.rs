//! Goo lab: the shared engine's liquid (engine-playground's `Goo`) in a native Rune window, drawn
//! by the shared look's WGSL on the graphics card at an effect slot, with a few sliders. Drag the
//! shape as Oryx's window is dragged; Zoom blows up its pixels.

mod gfx;

use std::sync::{Arc, Mutex};

use playground::goo::Goo;
use playground::settings::{S, SETTINGS};
use rune::tok::{self, type_};
use rune::{App, AppSpec, Cx, Drag, El, Phase, Tx, col, row, text};

pub struct State {
    pub goo: Arc<Mutex<Goo>>,
    vals: Vec<f32>,
    /// Pointer travel already handed to the shape this drag.
    dragged: (f32, f32),
}

impl Default for State {
    fn default() -> Self {
        let goo = Goo::default();
        let vals = goo.vals.clone();
        State { goo: Arc::new(Mutex::new(goo)), vals, dragged: (0.0, 0.0) }
    }
}

/// The settings on the panel.
const PANEL: &[S] = &[S::ZOOM, S::SHAPE, S::RIPPLE, S::DENSITY, S::VISCOSITY, S::CARRY, S::SHALLOW];

fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = tok::theme(true);
    let kit = rune_kit::Kit::neutral(true);
    let mut panel = col().w(260.0).h_full().gap(10.0).padding(16.0).fill(t.card)
        .child(text("Goo lab").font(type_::TITLE).color(t.text));
    for &k in PANEL {
        let i = k as usize;
        let d = &SETTINGS[i];
        panel = panel.child(
            rune_kit::Slider::new(d.name, s.vals[i])
                .range(d.min..=d.max)
                .step(d.step)
                .label(d.label)
                .value_text(format!("{:.2}", s.vals[i]))
                .width(228.0)
                .on_change(move |s: &mut State, v, _| {
                    s.vals[i] = v;
                    s.goo.lock().unwrap().vals[i] = v;
                })
                .build(&kit),
        );
    }
    let stage = rune::effect(gfx::SLOT)
        .key("goo")
        .grow(1.0)
        .h_full()
        .on_drag(|s: &mut State, d: &mut Drag, _: &mut Tx| {
            let mut g = s.goo.lock().unwrap();
            let z = g.get(S::ZOOM).round().max(1.0);
            match d.phase {
                Phase::Down => {
                    s.dragged = (0.0, 0.0);
                    g.grab();
                }
                Phase::Move => {
                    g.drag((d.dx - s.dragged.0) / z, (d.dy - s.dragged.1) / z);
                    s.dragged = (d.dx, d.dy);
                }
                Phase::Up => g.release(),
            }
        });
    row().w_full().h_full().fill(t.bg).child(stage).child(panel)
}

fn main() {
    // One liquid, shared by the panel (the state) and the picture (the compositor).
    let goo = Arc::new(Mutex::new(Goo::default()));
    let shared = goo.clone();
    // The window and taskbar show the exe's own icon (resource 1, embedded by build.rs).
    #[cfg(target_os = "windows")]
    rune::set_app_icon_resource(1);
    App::new(AppSpec::new("Goo lab", (1100.0, 420.0), State::default, view))
        .init(move || {
            let vals = shared.lock().unwrap().vals.clone();
            State { goo: shared, vals, dragged: (0.0, 0.0) }
        })
        .compositor(gfx::GooPaint::new(goo))
        .run();
}
