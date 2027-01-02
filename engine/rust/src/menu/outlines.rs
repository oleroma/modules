//! The outlines the menu's shapes take besides circles and boxes: each one's distance from its edge
//! and the dome over it, as the shaders read them (shapes.wgsl): the icon mask's (the app's own
//! outline), the rounded square's and the squircle's, a tile each, side by side.

use super::goo::ROUNDED;
use crate::fluid::FluidCore;
use crate::look::dome;

/// Texels a side of a tile.
pub const N: usize = 128;
/// How far a tile reaches each way of the middle, radii.
pub const EXTENT: f32 = 1.5;
/// The tiles, side by side.
pub const TILES: usize = 3;
/// The straight pieces a squircle is measured by.
const PIECES: usize = 256;

/// The distances (radii, negative inside) and the domes (RGBA texels), row by row over all the tiles.
pub struct Outlines {
    pub distances: Vec<f32>,
    pub domes: Vec<u8>,
}

/// Each texel's middle, radii.
fn places() -> impl Iterator<Item = [f32; 2]> {
    let at = |i: usize| ((i as f32 + 0.5) / N as f32 * 2.0 - 1.0) * EXTENT;
    (0..N * N).map(move |k| [at(k % N), at(k / N)])
}

/// How far `p` is from the piece from `a` to `b`, squared.
fn piece(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let q = [p[0] - a[0], p[1] - a[1]];
    let long = d[0] * d[0] + d[1] * d[1];
    let t = if long > 0.0 {
        ((q[0] * d[0] + q[1] * d[1]) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (q[0] - d[0] * t).powi(2) + (q[1] - d[1] * t).powi(2)
}

/// Whether the closed outline `points` goes round `p` (the nonzero rule).
fn inside(points: &[[f32; 2]], p: [f32; 2]) -> bool {
    let turns: i32 = pieces(points)
        .map(|(a, b)| {
            let left = (b[0] - a[0]) * (p[1] - a[1]) - (p[0] - a[0]) * (b[1] - a[1]);
            match (a[1] <= p[1], b[1] <= p[1]) {
                (true, false) if left > 0.0 => 1,
                (false, true) if left < 0.0 => -1,
                _ => 0,
            }
        })
        .sum();
    turns != 0
}

fn pieces(points: &[[f32; 2]]) -> impl Iterator<Item = ([f32; 2], [f32; 2])> + '_ {
    (0..points.len()).map(|i| (points[i], points[(i + 1) % points.len()]))
}

/// The closed outline `points` (radii round its middle) as the liquid's walls take it: which of
/// [`FluidCore::MASK_N`] spots each way over [`FluidCore::MASK_E`] radii lie in it.
pub fn region(points: &[[f32; 2]]) -> Vec<bool> {
    let n = FluidCore::MASK_N;
    let at = |i: usize| ((i as f32 + 0.5) / n as f32 * 2.0 - 1.0) * FluidCore::MASK_E;
    (0..n * n)
        .map(|k| inside(points, [at(k % n), at(k / n)]))
        .collect()
}

/// The distances from the closed outline `points` (radii round its middle).
fn distances(points: &[[f32; 2]]) -> Vec<f32> {
    places()
        .map(|p| {
            let near = pieces(points)
                .map(|(a, b)| piece(p, a, b))
                .fold(f32::MAX, f32::min);
            near.sqrt() * if inside(points, p) { -1.0 } else { 1.0 }
        })
        .collect()
}

fn rounded() -> Vec<f32> {
    places()
        .map(|p| {
            let q = p.map(|v| v.abs() - (1.0 - ROUNDED));
            q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0) - ROUNDED
        })
        .collect()
}

/// `|x|^4 + |y|^4 = 1`.
fn squircle() -> Vec<f32> {
    let points: Vec<[f32; 2]> = (0..PIECES)
        .map(|i| {
            let (s, c) = (i as f32 * std::f32::consts::TAU / PIECES as f32).sin_cos();
            let r = (c.powi(4) + s.powi(4)).powf(-0.25);
            [c * r, s * r]
        })
        .collect();
    distances(&points)
}

impl Outlines {
    /// With the icon mask's outline `icon` (radii round its middle, closed; none: a circle).
    pub fn new(icon: &[[f32; 2]]) -> Outlines {
        let first = if icon.len() < 3 {
            places().map(|p| p[0].hypot(p[1]) - 1.0).collect()
        } else {
            distances(icon)
        };
        let tiles = [first, rounded(), squircle()];
        let cells = N as f32 / (2.0 * EXTENT);
        let domes = tiles.each_ref().map(|t| {
            let sd: Vec<f32> = t.iter().map(|d| d * cells).collect();
            dome::map(&sd, N, N)
        });
        let rows = 0..N;
        Outlines {
            distances: rows
                .clone()
                .flat_map(|y| tiles.iter().flat_map(move |t| &t[y * N..(y + 1) * N]))
                .copied()
                .collect(),
            domes: rows
                .flat_map(|y| {
                    domes
                        .iter()
                        .flat_map(move |t| &t[y * N * 4..(y + 1) * N * 4])
                })
                .copied()
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outline_walls_the_liquid_in_where_it_goes_round() {
        let square = [[-1.0, -1.0], [1.0, -1.0], [1.0, 0.5], [-1.0, 0.5]];
        let r = region(&square);
        let n = FluidCore::MASK_N;
        let at = |x: f32, y: f32| {
            let i = |v: f32| ((v / FluidCore::MASK_E + 1.0) * n as f32 / 2.0) as usize;
            r[i(y) * n + i(x)]
        };
        assert!(at(0.0, 0.0) && at(0.95, -0.95) && at(-0.95, 0.45));
        assert!(!at(0.0, 0.55) && !at(1.05, 0.0) && !at(1.9, 1.9));
        let share = r.iter().filter(|v| **v).count() as f32 / (n * n) as f32;
        assert!((share - 3.0 / 16.0).abs() < 0.005, "{share}");
    }
}
