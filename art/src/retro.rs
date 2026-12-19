//! The Retro look: pixel art as an early-1990s Japanese arcade game would
//! have drawn it, after the mood of the 1990 Ataxx (red and blue ooze, teal
//! marble, gold frames, a dark sky behind). Few colours, hard outlines, cel
//! shading with dithered steps and a sharp anime highlight. Everything is
//! drawn here from shapes; nothing is copied.
//!
//! The pieces come in poses (squashed, stretched, splashed, melted) that the
//! window shows one after another in steps, like cels.

use crate::noise;
use crate::slime::{ellipsoid, smin};
use crate::vec::{V, smoothstep};
use image::{Rgba, RgbaImage};

/// Pixels across one square
pub const PX: u32 = 48;

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Red,
    Blue,
}

/// Darkest to lightest: outline, shadow, body, light, shine.
fn palette(side: Side) -> [[u8; 3]; 5] {
    match side {
        Side::Red => [[48, 4, 22], [132, 10, 34], [212, 28, 44], [252, 104, 80], [255, 236, 214]],
        Side::Blue => [[10, 6, 52], [26, 36, 150], [44, 92, 228], [110, 176, 255], [224, 244, 255]],
    }
}

/// The 4x4 ordered dither, 0..1
pub fn bayer(x: u32, y: u32) -> f32 {
    const M: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    (M[(y % 4) as usize][(x % 4) as usize] as f32 + 0.5) / 16.0
}

/// A pose: how wide and how tall the body is compared with at rest.
#[derive(Clone, Copy)]
pub struct Pose {
    pub wide: f32,
    pub tall: f32,
}

pub const POSES: [(&str, Pose); 10] = [
    ("rest", Pose { wide: 1.0, tall: 1.0 }),
    ("squash", Pose { wide: 1.16, tall: 0.72 }),
    ("stretch", Pose { wide: 0.84, tall: 1.30 }),
    ("splat", Pose { wide: 1.30, tall: 0.52 }),
    ("recover", Pose { wide: 0.95, tall: 1.10 }),
    ("melt1", Pose { wide: 1.10, tall: 0.70 }),
    ("melt2", Pose { wide: 1.22, tall: 0.42 }),
    ("melt3", Pose { wide: 1.30, tall: 0.20 }),
    ("sel1", Pose { wide: 1.05, tall: 0.93 }),
    ("sel2", Pose { wide: 0.95, tall: 1.09 }),
];

fn shape(side: Side, pose: Pose, p: V) -> f32 {
    let q = V(p.0 / pose.wide, p.1 / pose.tall, p.2 / pose.wide);
    let mut d = ellipsoid(q - V(0.0, 0.18, 0.0), V(0.78, 0.64, 0.74));
    // a slime, not a ball: it sags at the foot and runs a little
    d = smin(d, ellipsoid(q - V(0.0, 0.08, 0.0), V(0.86, 0.16, 0.82)), 0.22);
    let drips: &[(f32, f32, f32)] = match side {
        Side::Red => &[(0.55, 0.52, 0.15), (-0.62, 0.40, 0.12)],
        Side::Blue => &[(-0.48, 0.60, 0.14), (0.66, 0.30, 0.11)],
    };
    for &(x, z, r) in drips {
        d = smin(d, (q - V(x, r * 0.5, z)).len() - r, 0.12);
    }
    let d = d * pose.wide.min(pose.tall);
    -smin(-d, p.1, 0.04)
}

/// One sample: Some(light) where the ray meets the body.
fn sample(side: Side, pose: Pose, x: f32, y: f32) -> Option<(f32, bool)> {
    let pitch: f32 = 0.82;
    let (s, c) = pitch.sin_cos();
    let rd = V(0.0, -s, -c);
    let span = 2.45;
    let ro = V(x * span, 0.0, 0.0) + V(0.0, c, -s) * (y * span + 0.42) - rd * 4.0;
    let mut t = 2.5;
    for _ in 0..120 {
        let p = ro + rd * t;
        let d = shape(side, pose, p);
        if d < 0.001 {
            let e = 0.003;
            let g = |v: V| shape(side, pose, p + v) - shape(side, pose, p - v);
            let n = V(g(V(e, 0.0, 0.0)), g(V(0.0, e, 0.0)), g(V(0.0, 0.0, e))).norm();
            let l = V(-0.55, 0.75, 0.38).norm();
            let mut v = 0.18 + 0.82 * n.dot(l).max(0.0);
            // light bounced up from the board on the far edge
            v += 0.14 * smoothstep(0.55, 0.85, n.dot(V(0.55, -0.15, 0.80).norm()));
            // a hard crescent and a bright point, as cels painted them
            return Some((v, false));
        }
        t += d * 0.8;
        if t > 7.0 {
            break;
        }
    }
    None
}

/// A piece in a pose, as pixel art with a transparent background.
pub fn piece(side: Side, pose: Pose) -> RgbaImage {
    let pal = palette(side);
    let n = PX;
    let mut tone = vec![None; (n * n) as usize];
    for y in 0..n {
        for x in 0..n {
            // coverage from 4x4 samples, the shading from the middle one
            let (mut hits, mut mid) = (0, None);
            for i in 0..16 {
                let sx = (x as f32 + ((i % 4) as f32 + 0.5) / 4.0) / n as f32 - 0.5;
                let sy = 0.5 - (y as f32 + ((i / 4) as f32 + 0.5) / 4.0) / n as f32;
                if let Some(v) = sample(side, pose, sx, sy) {
                    hits += 1;
                    if i == 5 || mid.is_none() {
                        mid = Some(v);
                    }
                }
            }
            if hits >= 8 {
                let (v, shine) = mid.unwrap();
                // three cel tones with dithered steps between them
                let level = (v * 2.6 + bayer(x, y) * 0.55 - 0.27).clamp(0.0, 2.0) as usize;
                tone[(y * n + x) as usize] = Some(if shine { 4 } else { 1 + level });
            }
        }
    }
    let mut img = RgbaImage::new(n, n);
    let at = |x: i32, y: i32| {
        if x < 0 || y < 0 || x >= n as i32 || y >= n as i32 { None } else { tone[(y as u32 * n + x as u32) as usize] }
    };
    for y in 0..n as i32 {
        for x in 0..n as i32 {
            let Some(t) = at(x, y) else { continue };
            // the outline: every body pixel next to the outside
            let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| at(x + dx, y + dy).is_none());
            let c = pal[if edge { 0 } else { t }];
            img.put_pixel(x as u32, y as u32, Rgba([c[0], c[1], c[2], 255]));
        }
    }
    // the highlight, painted as a cel painter would: a white crescent along
    // the upper left and a dot, placed by the body's outline
    let body: Vec<(u32, u32)> = (0..n * n).filter(|i| tone[*i as usize].is_some()).map(|i| (i % n, i / n)).collect();
    if let (Some(x0), Some(x1), Some(y0), Some(y1)) = (
        body.iter().map(|p| p.0).min(),
        body.iter().map(|p| p.0).max(),
        body.iter().map(|p| p.1).min(),
        body.iter().map(|p| p.1).max(),
    ) {
        let (w, h) = ((x1 - x0 + 1) as f32, (y1 - y0 + 1) as f32);
        let (a, b) = (0.30f32.sin(), 0.30f32.cos());
        for &(x, y) in &body {
            let p = img.get_pixel(x, y);
            if p.0[..3] == pal[0] {
                continue;
            }
            let (u, v) = ((x as f32 + 0.5 - x0 as f32) / w, (y as f32 + 0.5 - y0 as f32) / h);
            let oval = |cu: f32, cv: f32, ru: f32, rv: f32| {
                let (du, dv) = (u - cu, v - cv);
                let (du, dv) = (du * b + dv * a, dv * b - du * a);
                (du / ru).powi(2) + (dv / rv).powi(2) < 1.0
            };
            let crescent = oval(0.33, 0.30, 0.20, 0.13 * pose.tall.min(1.0)) && !oval(0.37, 0.355, 0.19, 0.12);
            let dot = oval(0.58, 0.17, 0.045, 0.045 * w / h);
            if (crescent || dot) && pose.tall > 0.3 {
                let c = pal[4];
                img.put_pixel(x, y, Rgba([c[0], c[1], c[2], 255]));
            }
        }
    }
    img
}

/// The shadow under a piece: a dithered dark oval.
pub fn shadow() -> RgbaImage {
    let n = PX;
    let mut img = RgbaImage::new(n, n);
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = ((x as f32 + 0.5) / n as f32 - 0.5, (y as f32 + 0.5) / n as f32 - 0.5);
            let d = ((fx - 0.03) / 0.40).powi(2) + ((fy - 0.20) / 0.17).powi(2);
            let a = 1.0 - smoothstep(0.55, 1.0, d);
            if a > bayer(x, y) {
                img.put_pixel(x, y, Rgba([0, 8, 12, 150]));
            }
        }
    }
    img
}

/// A board square: teal marble in a gold frame, with a quarter of a gold
/// star in each corner (the four neighbours make it whole).
pub fn tile(which: u32) -> RgbaImage {
    let n = PX as i32;
    let teal = [[4, 34, 40], [10, 62, 68], [22, 96, 98], [52, 138, 128], [120, 196, 176]];
    let gold = [[56, 30, 6], [150, 98, 22], [226, 174, 58], [255, 240, 150]];
    let mut img = RgbaImage::new(PX, PX);
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32 / n as f32, y as f32 / n as f32);
            let seed = 9100 + which * 7;
            let w = noise(fx * 3.0 + 9.0, fy * 3.0 + 9.0, seed) * 1.6;
            let vein = (noise(fx * 2.2 + w, fy * 2.2 - w, seed ^ 1) - 0.5).abs();
            let cloud = noise(fx * 5.0 + 3.0, fy * 5.0 + 3.0, seed ^ 2);
            let v = 0.35 + 0.55 * cloud - 0.9 * smoothstep(0.05, 0.0, vein) + 0.45 * smoothstep(0.02, 0.0, vein - 0.03);
            let level = (v * 3.0 + bayer(x as u32, y as u32) * 0.7 - 0.35).clamp(0.0, 3.0) as usize;
            let mut c = teal[level];
            // gold frame, 2 pixels, lit from the top left
            let edge = x.min(y).min(n - 1 - x).min(n - 1 - y);
            if edge < 2 {
                let lit = x < 2 || y < 2;
                c = if edge == 0 { gold[if lit { 2 } else { 1 }] } else { gold[if lit { 3 } else { 2 }] };
            } else if edge == 2 {
                // sunk a little below the frame
                c = teal[0];
            }
            // the star: a four-pointed shape centred on the corner
            let (cx, cy) = (x.min(n - 1 - x) as f32 + 0.5, y.min(n - 1 - y) as f32 + 0.5);
            let star = cx.sqrt() + cy.sqrt();
            if star < 3.7 {
                c = gold[if star < 2.3 {
                    3
                } else if star < 3.0 {
                    2
                } else {
                    0
                }];
            }
            img.put_pixel(x as u32, y as u32, Rgba([c[0], c[1], c[2], 255]));
        }
    }
    img
}

/// The night behind the board: deep violet with dithered red veins and
/// stars, repeating seamlessly.
pub fn backdrop() -> RgbaImage {
    let n = 128u32;
    let sky = [[6, 4, 14], [16, 8, 34], [34, 12, 52], [70, 16, 48]];
    let tau = std::f32::consts::TAU;
    let mut img = RgbaImage::new(n, n);
    for y in 0..n {
        for x in 0..n {
            let (a, b) = (x as f32 / n as f32 * tau, y as f32 / n as f32 * tau);
            // only whole waves across the tile, so its edges meet
            let w = 0.5
                + 0.22 * (a + 0.7 * b.sin()).sin()
                + 0.18 * (2.0 * b + a.cos()).sin()
                + 0.10 * (3.0 * a - 2.0 * b).cos();
            let vein = ((2.0 * a + 1.4 * b.sin()).sin() * (b + 0.8 * (3.0 * a).cos()).cos()).abs();
            let v = w * 0.75 + 0.95 * smoothstep(0.16, 0.0, vein) - 0.25;
            let level = (v * 2.6 + bayer(x, y) * 0.8 - 0.6).clamp(0.0, 3.0) as usize;
            let mut c = sky[level];
            let h = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) % 997;
            if h < 4 {
                c = if h == 0 { [255, 255, 255] } else { [150, 150, 200] };
            }
            img.put_pixel(x, y, Rgba([c[0], c[1], c[2], 255]));
        }
    }
    img
}
