//! The Ink look: flat. Black and vermilion ink soaked into paper, with a
//! hairline grid; no light, no shadows, no volume.

use crate::noise;
use crate::vec::{V, smoothstep};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// Player 1: vermilion, the colour of seal paste
    Vermilion,
    /// Player 2: black, ground from soot
    Black,
}

fn n2(x: f32, y: f32, k: f32, seed: u32) -> f32 {
    noise(x * k + 300.0, y * k + 300.0, seed)
}

/// Paper fibres: long thin marks in all directions, 0..1.
fn fibres(x: f32, y: f32, seed: u32) -> f32 {
    let mut best = 0.0f32;
    for i in 0..4 {
        let (s, c) = (i as f32 * 0.79 + 0.3).sin_cos();
        let (u, v) = (x * c + y * s, y * c - x * s);
        let bend = n2(u, v, 5.0, seed + i) * 0.10;
        let line = noise(u * 7.0 + 300.0, (v + bend) * 70.0 + 300.0, seed + 10 + i);
        best = best.max(smoothstep(0.80, 0.98, line));
    }
    best
}

/// How far (x, y) is outside the blot's outline, in widths of the picture.
fn outline(x: f32, y: f32, seed: u32) -> f32 {
    let r = (x * x + y * y).sqrt();
    let a = y.atan2(x);
    // noise taken around a circle, so that it closes
    let round = |k: f32, s: u32| noise(a.cos() * k + 50.0, a.sin() * k + 50.0, seed ^ s) - 0.5;
    let wide = 0.335 + 0.060 * round(1.1, 1) + 0.030 * round(2.6, 2);
    // the paper draws the edge out unevenly, along its fibres
    let creep = 0.010 * (n2(x, y, 22.0, seed ^ 3) - 0.5) + 0.004 * (n2(x, y, 60.0, seed ^ 4) - 0.5);
    r - wide - creep - 0.004 * fibres(x, y, seed)
}

/// The ink at (x, y): its light times coverage, and its coverage. `ring`:
/// with a brushed circle around it (the selected piece).
pub fn blot(kind: Kind, form: u32, ring: bool, x: f32, y: f32) -> (V, f32) {
    let seed = 5000 + form * 131 + if kind == Kind::Black { 977 } else { 0 };
    let d = outline(x, y, seed);
    // the body of the wash, its darker tide line, and a faint halo of water
    let body = 1.0 - smoothstep(-0.007, 0.007, d);
    let tide = smoothstep(-0.034, -0.007, d) * body;
    let halo = 0.10 * (1.0 - smoothstep(0.0, 0.028, d));
    // slanted and bent, so that the noise's square grid does not show
    let (bx, by) = (n2(x, y, 3.0, seed ^ 11) * 0.30, n2(x, y, 3.0, seed ^ 12) * 0.30);
    let (u, v) = (x * 0.80 + y * 0.60 + bx, y * 0.80 - x * 0.60 + by);
    let cloud = n2(u, v, 5.0, seed ^ 7) * 0.5 + n2(v, u, 10.0, seed ^ 8) * 0.3 + n2(u, v, 21.0, seed ^ 13) * 0.2;
    let grain = n2(x, y, 110.0, seed ^ 9) * 0.6 + n2(x, y, 52.0, seed ^ 10) * 0.4;
    let mut ink = body * (1.75 + 1.1 * smoothstep(0.25, 0.75, cloud) + 0.55 * (grain - 0.5)) + 0.95 * tide + halo;
    if ring {
        // one stroke of a half-dry brush, begun full and ending thin
        let r = (x * x + y * y).sqrt();
        let a = (y.atan2(x) + 2.2).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
        let path = 0.437 + 0.008 * (a * 5.0).sin();
        let wide = 0.0155 * (1.0 - 0.62 * a) * smoothstep(0.0, 0.015, a) * smoothstep(0.965, 0.93, a);
        let across = (r - path) / wide.max(1e-4);
        let hairs = noise(across * 5.0 + 40.0, a * 9.0 + 40.0, seed ^ 20);
        let dry = smoothstep(0.25 + 0.55 * a, 0.10 + 0.40 * a, 1.0 - hairs - 0.25);
        let stroke = 1.0 - smoothstep(0.75, 1.05, across.abs());
        if wide > 0.0006 {
            ink += 2.0 * stroke * (1.0 - 0.75 * a * (1.0 - dry));
        }
    }
    let cover = 1.0 - (-ink.max(0.0) * 1.15).exp();
    // thick ink is deeper in colour as well as denser
    let deep = smoothstep(1.2, 3.4, ink);
    let colour = match kind {
        Kind::Vermilion => V(0.52, 0.050, 0.022).mix(V(0.35, 0.023, 0.013), deep),
        Kind::Black => V(0.026, 0.025, 0.028).mix(V(0.0085, 0.0080, 0.0090), deep),
    };
    (colour * cover, cover)
}

/// Unprinted paper.
fn paper(x: f32, y: f32, seed: u32) -> V {
    let tooth = n2(x, y, 120.0, seed) * 0.5 + n2(x, y, 58.0, seed ^ 1) * 0.5;
    let f = fibres(x, y, seed ^ 2);
    let g = fibres(y + 3.1, x - 1.7, seed ^ 3);
    V(0.735, 0.665, 0.540) * (0.965 + 0.060 * (tooth - 0.5) + 0.030 * f - 0.050 * g)
}

/// A board square: paper with a hairline around it.
pub fn tile(which: u32, x: f32, y: f32) -> (V, f32) {
    let edge = 0.5 - x.abs().max(y.abs());
    let line = (1.0 - smoothstep(0.0035, 0.0065, edge)) * 0.62;
    (paper(x, y, 8000 + which * 53).mix(V(0.055, 0.045, 0.038), line), 1.0)
}

/// The blot on a scrap of paper, to stand beside the player's name on any
/// background.
pub fn icon(kind: Kind, x: f32, y: f32) -> (V, f32) {
    let k = 0.10;
    let (qx, qy) = ((x.abs() - 0.5 + k).max(0.0), (y.abs() - 0.5 + k).max(0.0));
    if (qx * qx + qy * qy).sqrt() > k {
        return (V::ZERO, 0.0);
    }
    let (ink, a) = blot(kind, 0, false, x * 0.86, y * 0.86);
    (paper(x, y, 8000) * (1.0 - a) + ink, 1.0)
}
