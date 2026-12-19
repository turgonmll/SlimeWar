//! Renders SlimeWar's own graphics into assets/jelly, assets/ink, assets/retro, the program icon and
//! the Android icons:   make art
//! Everything is computed here: no pictures go in.

mod ink;
mod retro;
mod slime;
mod vec;

use image::{Rgba, RgbaImage, imageops};
use slime::{Mood, Pose, Who};
use std::path::{Path, PathBuf};
use vec::{V, smoothstep};

const SIZE: u32 = 256;

/// Linear light to the 0..255 a screen wants, with soft highlights.
fn develop(c: V) -> [f32; 3] {
    let tone = |x: f32| {
        let x = x.max(0.0);
        // straight up to 0.6, then rolls off towards 1
        let y = if x < 0.6 { x } else { 0.6 + 0.4 * (1.0 - (-(x - 0.6) / 0.4).exp()) };
        if y < 0.0031308 { y * 12.92 } else { 1.055 * y.powf(1.0 / 2.4) - 0.055 }
    };
    [tone(c.0), tone(c.1), tone(c.2)]
}

/// Draw a picture: `f(x, y)` with x, y in -0.5..0.5 (y up) gives light times
/// coverage, and coverage. Each pixel averages `ss`² samples.
fn render(size: u32, ss: u32, f: impl Fn(f32, f32) -> (V, f32) + Sync) -> RgbaImage {
    let mut img = RgbaImage::new(size, size);
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
    let next = std::sync::atomic::AtomicU32::new(0);
    let rows = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let y = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if y >= size {
                        break;
                    }
                    let row: Vec<Rgba<u8>> = (0..size).map(|x| pixel(size, ss, x, y, &f)).collect();
                    rows.lock().unwrap().push((y, row));
                }
            });
        }
    });
    for (y, row) in rows.into_inner().unwrap() {
        for (x, p) in row.into_iter().enumerate() {
            img.put_pixel(x as u32, y, p);
        }
    }
    img
}

fn pixel(size: u32, ss: u32, x: u32, y: u32, f: &impl Fn(f32, f32) -> (V, f32)) -> Rgba<u8> {
    let (mut sum, mut cover) = ([0.0f32; 3], 0.0f32);
    for i in 0..ss * ss {
        let sx = (x as f32 + ((i % ss) as f32 + 0.5) / ss as f32) / size as f32 - 0.5;
        let sy = 0.5 - (y as f32 + ((i / ss) as f32 + 0.5) / ss as f32) / size as f32;
        let (c, a) = f(sx, sy);
        if a > 0.0 {
            let shown = develop(c * (1.0 / a));
            for k in 0..3 {
                sum[k] += shown[k] * a;
            }
            cover += a;
        }
    }
    if cover <= 0.0 {
        return Rgba([0; 4]);
    }
    let n = (ss * ss) as f32;
    let b = |v: f32| (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
    Rgba([b(sum[0] / cover), b(sum[1] / cover), b(sum[2] / cover), b(cover / n)])
}

/// Smooth noise, the same on every run.
pub fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let h = |i: i32, j: i32| {
        let mut n = (i as u32).wrapping_mul(0x9E37_79B1) ^ (j as u32).wrapping_mul(0x85EB_CA77) ^ seed;
        n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
        n = (n ^ (n >> 12)).wrapping_mul(0x297A_2D39);
        ((n ^ (n >> 15)) & 0xFFFF) as f32 / 65535.0
    };
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (smoothstep(0.0, 1.0, x - xi), smoothstep(0.0, 1.0, y - yi));
    let (i, j) = (xi as i32, yi as i32);
    let a = h(i, j) * (1.0 - fx) + h(i + 1, j) * fx;
    let b = h(i, j + 1) * (1.0 - fx) + h(i + 1, j + 1) * fx;
    a * (1.0 - fy) + b * fy
}

/// A board square: a worn, softly rounded slab of dusk-coloured stone. Dark
/// and quiet, so that the slimes are the bright things on the board.
fn tile(which: u32) -> impl Fn(f32, f32) -> (V, f32) + Sync {
    let stone = [V(0.066, 0.054, 0.125), V(0.092, 0.077, 0.165)][which as usize];
    move |x, y| {
        let height = |x: f32, y: f32| {
            let k = 0.11;
            let (qx, qy) = ((x.abs() - 0.480 + k).max(0.0), (y.abs() - 0.480 + k).max(0.0));
            let d = (qx * qx + qy * qy).sqrt() - k;
            let slab = smoothstep(0.004, -0.045, d);
            let seed = 77 + which * 13;
            let worn = noise(x * 7.0 + 40.0, y * 7.0 + 40.0, seed) * 0.6
                + noise(x * 19.0 + 40.0, y * 19.0 + 40.0, seed) * 0.28
                + noise(x * 60.0 + 80.0, y * 60.0 + 80.0, seed) * 0.12;
            (d, slab * 0.030 + worn * 0.010, worn)
        };
        let e = 0.003;
        let (d, _, worn) = height(x, y);
        let gx = (height(x + e, y).1 - height(x - e, y).1) / (2.0 * e);
        let gy = (height(x, y + e).1 - height(x, y - e).1) / (2.0 * e);
        let n = V(-gx, -gy, 1.0).norm();
        let l = V(-0.52, 0.60, 0.72).norm();
        let lit = 0.42 + 0.82 * n.dot(l).max(0.0);
        let shine = n.dot((l + V(0.0, 0.0, 1.0)).norm()).max(0.0).powi(40) * 0.018;
        let top = stone * (lit * (0.80 + 0.40 * worn)) + V::ONE * shine;
        let gap = V(0.010, 0.008, 0.020);
        (top.mix(gap, smoothstep(-0.006, 0.004, d)), 1.0)
    }
}

fn save(img: &RgbaImage, path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    img.save(path).unwrap();
    println!("{} ({} KB)", path.display(), std::fs::metadata(path).unwrap().len() / 1024);
}

fn scaled(img: &RgbaImage, size: u32) -> RgbaImage {
    imageops::resize(img, size, size, imageops::FilterType::CatmullRom)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let draft = args.iter().any(|a| a == "--draft");
    let root = args.iter().find(|a| !a.starts_with("--")).map_or(PathBuf::from("."), PathBuf::from);
    let ss = if draft { 2 } else { 5 };
    // --ink, --retro: that look only (Ooze, Liquid and Knight and Witch are
    // in archive/)
    let only = args.iter().filter_map(|a| a.strip_prefix("--")).find(|a| ["ink", "retro"].contains(a));
    let wanted = |look| only.is_none_or(|o| o == look);
    if wanted("ink") {
        inks(&root.join("assets/ink"), ss);
    }
    if wanted("retro") {
        retros(&root.join("assets/retro"));
    }
    if only.is_some() {
        return;
    }
    let dir = root.join("assets/jelly");
    let body = |who, mood, yaw, size| render(size, ss, move |x, y| slime::look(Pose { who, mood, yaw }, x, y));
    let turn = 0.95;
    for (i, who) in [Who::Apricot, Who::Lagoon].into_iter().enumerate() {
        let i = i + 1;
        save(&body(who, Mood::Calm, 0.0, SIZE), &dir.join(format!("{i}-calm.png")));
        save(&body(who, Mood::Blink, 0.0, SIZE), &dir.join(format!("{i}-blink.png")));
        save(&body(who, Mood::Eager, 0.0, SIZE), &dir.join(format!("{i}-eager.png")));
        save(&body(who, Mood::Calm, turn, SIZE), &dir.join(format!("{i}-right.png")));
        save(&body(who, Mood::Calm, -turn, SIZE), &dir.join(format!("{i}-left.png")));
        save(&body(who, Mood::Calm, std::f32::consts::PI, SIZE), &dir.join(format!("{i}-back.png")));
        save(&render(SIZE, 1, move |x, y| slime::ground(who, x, y)), &dir.join(format!("{i}-shadow.png")));
    }
    for i in 0..2 {
        save(&render(SIZE, 3, tile(i)), &dir.join(format!("tile{i}.png")));
    }
    icons(&root, &body);
}

/// The flat look: see ink.rs.
fn inks(dir: &Path, ss: u32) {
    use ink::Kind;
    for (i, kind) in [Kind::Vermilion, Kind::Black].into_iter().enumerate() {
        let i = i + 1;
        for v in 0..3 {
            for (ring, name) in [(false, "calm"), (true, "awake")] {
                let img = render(SIZE, ss, move |x, y| ink::blot(kind, v, ring, x, y));
                save(&img, &dir.join(format!("{i}-{name}{v}.png")));
            }
        }
        save(&render(SIZE / 2, ss, move |x, y| ink::icon(kind, x, y)), &dir.join(format!("{i}-icon.png")));
    }
    for i in 0..2 {
        save(&render(SIZE, 3, move |x, y| ink::tile(i, x, y)), &dir.join(format!("tile{i}.png")));
    }
}

/// The pixel-art look: see retro.rs.
fn retros(dir: &Path) {
    for (i, side) in [retro::Side::Red, retro::Side::Blue].into_iter().enumerate() {
        for (name, pose) in retro::POSES {
            save(&retro::piece(side, pose), &dir.join(format!("{}-{name}.png", i + 1)));
        }
    }
    save(&retro::shadow(), &dir.join("shadow.png"));
    for i in 0..2 {
        save(&retro::tile(i), &dir.join(format!("tile{i}.png")));
    }
    save(&retro::backdrop(), &dir.join("backdrop.png"));
}

/// The icon: both slimes, the sly one looking over the cheerful one's
/// shoulder.
fn icons(root: &Path, body: &impl Fn(Who, Mood, f32, u32) -> RgbaImage) {
    const N: u32 = 512;
    let mut pair = RgbaImage::new(N, N);
    let put = |pair: &mut RgbaImage, who: Who, mood, yaw, size: u32, x: i64, y: i64| {
        imageops::overlay(pair, &render(size, 1, move |x, y| slime::ground(who, x, y)), x, y);
        imageops::overlay(pair, &body(who, mood, yaw, size), x, y);
    };
    put(&mut pair, Who::Lagoon, Mood::Calm, -0.25, 330, 182, 40);
    put(&mut pair, Who::Apricot, Mood::Eager, 0.15, 400, -10, 110);

    // a square with rounded corners behind them
    let mut icon = render(N, 3, |x, y| {
        let k = 0.2;
        let (qx, qy) = ((x.abs() - 0.5 + k).max(0.0), (y.abs() - 0.5 + k).max(0.0));
        let inside = (qx * qx + qy * qy).sqrt() < k;
        if inside { (dusk(x, y), 1.0) } else { (V::ZERO, 0.0) }
    });
    imageops::overlay(&mut icon, &pair, 0, 0);
    save(&scaled(&icon, 128), &root.join("assets/icon.png"));

    // Android: a background and a foreground it may crop to any shape (only
    // the middle two thirds are always visible), and one ready-made icon
    let back = render(N, 1, |x, y| (dusk(x, y), 1.0));
    let mut front = RgbaImage::new(N, N);
    let mid = N * 62 / 100;
    let off = ((N - mid) / 2) as i64;
    imageops::overlay(&mut front, &scaled(&pair, mid), off, off);
    for (name, dp) in [("mdpi", 1.0), ("hdpi", 1.5), ("xhdpi", 2.0), ("xxhdpi", 3.0), ("xxxhdpi", 4.0)] {
        let d = root.join(format!("android/res/mipmap-{name}"));
        let px = |n: f32| (n * dp) as u32;
        save(&scaled(&back, px(108.0)), &d.join("ic_bg.png"));
        save(&scaled(&front, px(108.0)), &d.join("ic_fg.png"));
        save(&scaled(&icon, px(48.0)), &d.join("ic_launcher.png"));
    }
}

/// The icon's background: evening violet, lighter behind the slimes.
fn dusk(x: f32, y: f32) -> V {
    let r = (x * x + (y - 0.1) * (y - 0.1)).sqrt();
    V(0.20, 0.14, 0.42).mix(V(0.045, 0.032, 0.12), smoothstep(0.0, 0.75, r))
}
