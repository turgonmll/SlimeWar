//! The two jelly slimes: their shape, jelly and face.
//!
//! Each is a distance field (how far is a point from the surface?) that a
//! ray is marched through. Inside the jelly the light is followed for real:
//! what a pixel shows is the light scattered along the ray, coloured by how
//! much jelly it crossed on its way in and out. That is what makes the thin
//! parts glow and the thick parts deep.

use crate::vec::{V, smoothstep};

/// The picture covers this many units; a slime is about 1.9 wide.
pub const SPAN: f32 = 2.4;
/// Height (in units, on screen) of the picture's centre above the ground
/// point under the slime.
pub const CENTRE: f32 = 0.37;
/// How cloudy the jelly is: higher shows less of its depths.
const DENSE: f32 = 2.6;
/// How far the camera looks down.
const PITCH: f32 = 0.56;

#[derive(Clone, Copy, PartialEq)]
pub enum Who {
    /// Player 1: apricot jelly with one curled tip, round-eyed and cheerful.
    Apricot,
    /// Player 2: lagoon-blue jelly with two horns, half-lidded and sly.
    Lagoon,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mood {
    Calm,
    Blink,
    /// selected: ready to jump
    Eager,
}

#[derive(Clone, Copy)]
pub struct Pose {
    pub who: Who,
    pub mood: Mood,
    /// Where it faces: 0 the viewer, positive to the right (radians)
    pub yaw: f32,
}

struct Jelly {
    /// how fast each colour is swallowed by the jelly
    absorb: V,
    /// the colour it scatters back
    scatter: V,
    /// eyes and mouth
    ink: V,
    iris: V,
    blush: V,
}

impl Who {
    fn jelly(self) -> Jelly {
        match self {
            Who::Apricot => Jelly {
                absorb: V(0.16, 1.75, 4.2),
                scatter: V(1.00, 0.60, 0.26),
                ink: V(0.075, 0.012, 0.022),
                iris: V(0.50, 0.09, 0.05),
                blush: V(0.95, 0.10, 0.10),
            },
            Who::Lagoon => Jelly {
                absorb: V(4.0, 1.05, 0.26),
                scatter: V(0.16, 0.66, 0.95),
                ink: V(0.010, 0.014, 0.075),
                iris: V(0.05, 0.20, 0.55),
                blush: V(0.42, 0.22, 0.95),
            },
        }
    }

    /// The colour of the light it throws on the ground.
    pub fn glow(self) -> V {
        match self {
            Who::Apricot => V(1.0, 0.42, 0.10),
            Who::Lagoon => V(0.08, 0.66, 0.95),
        }
    }

    fn bubbles(self) -> &'static [(V, f32)] {
        match self {
            Who::Apricot => &[
                (V(0.52, 0.34, 0.42), 0.060),
                (V(0.64, 0.52, 0.20), 0.038),
                (V(-0.60, 0.26, 0.40), 0.045),
                (V(0.16, 0.98, 0.10), 0.042),
                (V(0.40, 0.17, 0.62), 0.030),
            ],
            Who::Lagoon => &[
                (V(-0.54, 0.30, 0.46), 0.060),
                (V(-0.67, 0.50, 0.18), 0.036),
                (V(0.60, 0.24, 0.42), 0.045),
                (V(0.50, 0.94, 0.00), 0.036),
                (V(-0.06, 0.93, 0.18), 0.032),
            ],
        }
    }
}

/// The light: high on the left, a little in front.
pub fn light() -> V {
    V(-0.52, 0.86, 0.34).norm()
}

pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

pub fn ellipsoid(p: V, r: V) -> f32 {
    let k0 = V(p.0 / r.0, p.1 / r.1, p.2 / r.2).len();
    let k1 = V(p.0 / (r.0 * r.0), p.1 / (r.1 * r.1), p.2 / (r.2 * r.2)).len();
    if k1 < 1e-6 { -r.1 } else { k0 * (k0 - 1.0) / k1 }
}

/// A rod from a to b whose thickness goes from ra to rb.
pub fn taper(p: V, a: V, b: V, ra: f32, rb: f32) -> f32 {
    let (pa, ba) = (p - a, b - a);
    let h = (pa.dot(ba) / ba.dot(ba)).clamp(0.0, 1.0);
    (pa - ba * h).len() - (ra + (rb - ra) * h)
}

/// Distance from `p` (in the slime's own frame, facing +z) to its surface.
fn shape(who: Who, p: V) -> f32 {
    let dome = ellipsoid(p - V(0.0, 0.46, 0.0), V(0.86, 0.66, 0.82));
    let foot = ellipsoid(p - V(0.0, 0.14, 0.0), V(0.97, 0.24, 0.93));
    let mut d = smin(dome, foot, 0.30);
    match who {
        Who::Apricot => {
            let tip = taper(p, V(0.0, 0.98, 0.0), V(0.03, 1.22, 0.0), 0.27, 0.165);
            let tip = smin(tip, taper(p, V(0.03, 1.22, 0.0), V(0.16, 1.38, 0.0), 0.165, 0.110), 0.06);
            let tip = smin(tip, taper(p, V(0.16, 1.38, 0.0), V(0.32, 1.37, 0.0), 0.110, 0.070), 0.06);
            d = smin(d, tip, 0.26);
        }
        Who::Lagoon => {
            let q = V(p.0.abs(), p.1, p.2);
            let horn = taper(q, V(0.42, 0.86, 0.0), V(0.60, 1.14, 0.0), 0.22, 0.125);
            let horn = smin(horn, taper(q, V(0.60, 1.14, 0.0), V(0.64, 1.33, 0.0), 0.125, 0.060), 0.08);
            d = smin(d, horn, 0.20);
        }
    }
    // it sits flat on the ground, with a rounded edge
    -smin(-d, p.1, 0.10)
}

pub fn normal(shape: &impl Fn(V) -> f32, p: V) -> V {
    let e = 0.002;
    let d = |v: V| shape(p + v) - shape(p - v);
    V(d(V(e, 0.0, 0.0)), d(V(0.0, e, 0.0)), d(V(0.0, 0.0, e))).norm()
}

/// How much jelly lies between an inside point and the surface along `dir`.
pub fn depth_towards(shape: &impl Fn(V) -> f32, p: V, dir: V) -> f32 {
    let mut t = 0.02;
    for _ in 0..14 {
        let d = -shape(p + dir * t);
        if d < 0.004 {
            break;
        }
        t += d.max(0.015);
    }
    t
}

/// The room the surface mirrors: a soft sky, a big window, a rim light.
fn room(r: V) -> V {
    let sky = V(0.05, 0.05, 0.09).mix(V(0.50, 0.55, 0.75), smoothstep(-0.2, 1.0, r.1));
    // a little further back than the light itself: its reflection sits on
    // the forehead, clear of the eyes
    let l = V(-0.60, 0.95, -0.30).norm();
    let side = V(0.0, 1.0, 0.0).cross(l).norm();
    let up = l.cross(side);
    let mut c = sky;
    let f = r.dot(l);
    if f > 0.0 {
        let (a, b) = (r.dot(side) / f, r.dot(up) / f);
        // a window with rounded corners
        let (w, h, k) = (0.17, 0.21, 0.10);
        let (qx, qy) = ((a.abs() - w + k).max(0.0), (b.abs() - h + k).max(0.0));
        let d = (qx * qx + qy * qy).sqrt() - k;
        c = c + V(1.0, 0.98, 0.94) * (9.0 * (1.0 - smoothstep(-0.03, 0.05, d)));
    }
    let rim = V(0.75, 0.25, -0.60).norm();
    c + V(0.9, 0.95, 1.0) * (1.6 * smoothstep(0.80, 0.98, r.dot(rim)))
}

/// A stroke along part of a circle: distance from (u, v) to it.
fn arc(u: f32, v: f32, cu: f32, cv: f32, r: f32, from: f32, to: f32) -> f32 {
    let (du, dv) = (u - cu, v - cv);
    let a = dv.atan2(du).clamp(from, to);
    ((du - r * a.cos()).powi(2) + (dv - r * a.sin()).powi(2)).sqrt()
}

/// The face, painted on the skin: (colour, how much it covers).
fn face(pose: Pose, j: &Jelly, p: V, n: V) -> (V, f32) {
    let e: f32 = 0.42;
    let fwd = V(0.0, e.sin(), e.cos());
    if n.dot(fwd) < 0.05 {
        return (V::ZERO, 0.0);
    }
    let up = V(0.0, e.cos(), -e.sin());
    let q = p - V(0.0, 0.50, 0.0);
    let (u, v) = (q.0, q.dot(up));
    let mut out = (V::ZERO, 0.0f32);
    let mut paint = |c: V, a: f32| {
        let a = a.clamp(0.0, 1.0);
        out = (out.0.mix(c, a), out.1 + a * (1.0 - out.1));
        // keep the colour unweighted when it is the first coat
        if out.1 <= a {
            out.0 = c;
        }
    };
    let edge = |d: f32| 1.0 - smoothstep(-0.006, 0.006, d);
    let eager = pose.mood == Mood::Eager;
    let sly = pose.who == Who::Lagoon;

    // cheeks
    for s in [-1.0, 1.0] {
        let d = (((u - s * 0.52) / 0.125).powi(2) + ((v + 0.12) / 0.075).powi(2)).sqrt();
        let a = 0.55 * (1.0 - smoothstep(0.35, 1.0, d));
        if a > 0.0 {
            paint(j.blush, a);
        }
    }
    let (ew, eh) = if eager { (0.150, 0.205) } else { (0.138, 0.190) };
    for s in [-1.0, 1.0] {
        let (du, dv) = (u - s * 0.290, v - 0.085);
        if pose.mood == Mood::Blink {
            paint(j.ink, edge(arc(du, dv, 0.0, 0.085, 0.14, -2.55, -0.59) - 0.030));
            continue;
        }
        let d = ((du / ew).powi(2) + (dv / eh).powi(2)).sqrt();
        // the sly one's upper lid slopes down towards the nose
        let lid = if sly { 0.070 + 0.42 * s * du + if eager { 0.035 } else { 0.0 } } else { 1.0 };
        let open = edge((d - 1.0) * ew) * edge(dv - lid);
        if open > 0.0 {
            let shine = smoothstep(0.25, -1.0, dv / eh) * smoothstep(1.05, 0.55, d);
            paint(j.ink.mix(j.iris, shine), open);
            let (hx, hy) = (-0.036, if sly { 0.012 } else { 0.066 });
            let big = ((du - hx).powi(2) + (dv - hy).powi(2)).sqrt() - if sly { 0.044 } else { 0.056 };
            let small = ((du - 0.045).powi(2) + (dv + 0.075).powi(2)).sqrt() - 0.022;
            paint(V(1.3, 1.3, 1.3), edge(big).max(edge(small) * 0.85) * open);
        }
        if sly && d < 1.35 {
            // the lid itself, a firm stroke
            let stroke = (dv - lid).abs() - 0.022;
            let ends = du.abs() - ew * 1.02;
            paint(j.ink, edge(stroke.max(ends)));
        }
    }

    // mouth
    let (mu, mv) = (u, v + 0.145);
    match (sly, eager) {
        (false, false) | (false, true) if !eager => {
            paint(j.ink, edge(arc(mu, mv, 0.0, 0.075, 0.095, -2.60, -0.54) - 0.023));
        }
        (_, true) => {
            // wide open, with a tongue
            let r = if sly { 0.135 } else { 0.125 };
            let cut = mv - 0.035;
            let d = ((mu * mu + (mv - 0.035).powi(2)).sqrt() - r).max(cut);
            let m = edge(d - 0.012);
            paint(j.ink, m);
            let tongue = ((mu / 1.25).powi(2) + (mv + 0.095).powi(2)).sqrt() - 0.062;
            paint(V(0.95, 0.22, 0.25), edge(tongue) * edge(d + 0.010));
            if sly {
                for s in [-1.0, 1.0] {
                    let fang = fang(mu - s * 0.070, mv - 0.035, 0.030, 0.062);
                    paint(V(1.1, 1.1, 1.1), edge(fang) * m);
                }
            }
        }
        _ => {
            // a lopsided smirk with one fang
            let tilt = mv - 0.16 * mu;
            paint(V(1.1, 1.1, 1.1), edge(fang(mu - 0.060, tilt + 0.002, 0.038, 0.085)));
            paint(j.ink, edge(arc(mu, tilt, 0.0, 0.135, 0.145, -2.45, -0.62) - 0.023));
        }
    }
    out
}

/// A pointed tooth hanging from (0, 0): half width w, length l.
fn fang(u: f32, v: f32, w: f32, l: f32) -> f32 {
    let t = -v / l;
    v.max((u.abs() - w * (1.0 - t)) * 0.9)
}

/// What the camera sees at (x, y) on the picture, both -0.5..0.5 with y up:
/// the light (already multiplied by the coverage) and the coverage.
pub fn look(pose: Pose, x: f32, y: f32) -> (V, f32) {
    let (s, c) = PITCH.sin_cos();
    let up = V(0.0, c, -s);
    let dir = V(0.0, -s, -c);
    let eye = V(x * SPAN, 0.0, 0.0) + up * (y * SPAN + CENTRE) - dir * 4.0;
    // into the slime's own frame
    let (ro, rd) = (eye.yaw(-pose.yaw), dir.yaw(-pose.yaw));
    let sun = light().yaw(-pose.yaw);
    let who = pose.who;
    let body = |q: V| shape(who, q);

    let mut t = 2.0;
    let mut hit = false;
    for _ in 0..160 {
        let d = shape(who, ro + rd * t);
        if d < 0.0008 {
            hit = true;
            break;
        }
        t += d * 0.85;
        if t > 7.0 {
            break;
        }
    }
    if !hit {
        return (V::ZERO, 0.0);
    }
    let p = ro + rd * t;
    let n = normal(&body, p);
    let j = who.jelly();

    // the ray bends as it enters the jelly
    let eta = 1.0 / 1.28;
    let cosi = -rd.dot(n);
    let k = 1.0 - eta * eta * (1.0 - cosi * cosi);
    let inside = (rd * eta + n * (eta * cosi - k.max(0.0).sqrt())).norm();
    let start = p - n * 0.01;
    let len = depth_towards(&body, start, inside);

    let steps = 22;
    let dt = len / steps as f32;
    let fade = |d: f32| (j.absorb * -d).map(f32::exp);
    let mut light_in = V::ZERO;
    for i in 0..steps {
        let d = (i as f32 + 0.5) * dt;
        let q = start + inside * d;
        let sunlit = fade((d + depth_towards(&body, q, sun)) * 0.9);
        let sky = fade(d + (-shape(who, q)).max(0.0) * 1.4);
        let warm = V(1.0, 0.97, 0.90);
        light_in =
            light_in + (sunlit * warm * 1.15 + sky * V(0.80, 0.88, 1.0) * 0.42) * ((-d * DENSE).exp() * DENSE * dt);
    }
    // the thin tips hold too little jelly to shine by themselves: share out
    // what light there is over the whole ray, and tint them more strongly
    let thin = (1.0 - (-len * DENSE).exp()).max(0.08);
    let tip = smoothstep(0.98, 1.36, p.1);
    let mut col = light_in * j.scatter * (1.0 / thin) * fade(tip * 0.42);
    // rounder: the side away from the light is a little deeper
    let round = smoothstep(-0.75, 0.95, n.dot(sun));
    col = col * fade((1.0 - round) * 0.34) * (0.62 + 0.46 * round);
    // light gathered by the curved top lands low on the far side
    let far = (start + inside * len) - V(0.0, 0.2, 0.0);
    let pool = smoothstep(0.15, 1.0, (-sun).dot(far.norm()) * 0.5 + 0.5) * smoothstep(0.9, 0.0, p.1);
    col = col + fade(len * 0.45) * j.scatter * (0.55 * pool);

    for &(c, r) in who.bubbles() {
        let oc = c - start;
        let along = oc.dot(inside);
        let miss = (oc - inside * along).len() / r;
        if along > 0.0 && along < len && miss < 1.0 {
            let rim = smoothstep(0.55, 0.95, miss) * smoothstep(1.0, 0.93, miss);
            let at = inside * along - oc; // towards the light: a spark
            let spark = smoothstep(0.62, 0.95, at.norm().dot(sun)) * smoothstep(0.2, 0.6, miss);
            col = col + fade(along * 0.5) * (0.05 + 0.40 * rim + 0.8 * spark);
        }
    }
    // thin jelly lets a little of the board through
    let mut cover = 1.0 - 0.35 * (-len * 7.0).exp();

    let (paint, a) = face(pose, &j, p, n);
    // paint is lit softly, so it stays part of the round body
    let lit = 0.75 + 0.35 * n.dot(sun).max(0.0);
    col = col.mix(paint * lit, a);
    cover += (1.0 - cover) * a;

    // the wet skin
    let fres = 0.035 + 0.75 * (1.0 - cosi.clamp(0.0, 1.0)).powi(5);
    let mirror = (rd + n * (2.0 * cosi)).yaw(pose.yaw);
    let shine = room(mirror) * fres * (1.0 - 0.9 * a);
    // a broad, soft sheen around the window's reflection
    let sheen = n.dot((sun - rd).norm()).max(0.0).powi(18) * 0.16 * (1.0 - a);
    (col * cover + shine + V::ONE * sheen, cover)
}

/// The ground under the slime, seen from above at (x, y) as in `look`:
/// its shadow, and the coloured light that came through it.
pub fn ground(who: Who, x: f32, y: f32) -> (V, f32) {
    let s = PITCH.sin();
    let (gx, gz) = (x * SPAN, -(y * SPAN + CENTRE) / s);
    let blob = |cx: f32, cz: f32, r: f32| ((gx - cx).powi(2) + (gz - cz).powi(2)).sqrt() / r;
    // dark and tight underneath, softer away from the light
    let contact = 0.62 * (1.0 - smoothstep(0.72, 1.12, blob(0.02, 0.0, 1.0)));
    let cast = 0.42 * (1.0 - smoothstep(0.45, 1.25, blob(0.16, 0.02, 1.0)));
    let dark = 1.0 - (1.0 - contact) * (1.0 - cast);
    // the glow peeks out on the side away from the light
    let g = 1.0 - smoothstep(0.30, 1.10, blob(0.26, 0.16, 1.0));
    let glow = 0.60 * g;
    let a = 1.0 - (1.0 - dark) * (1.0 - glow * 0.6);
    // fade to nothing at the picture's edge
    let m = x.abs().max(y.abs());
    let keep = 1.0 - smoothstep(0.43, 0.5, m);
    (who.glow() * (glow * 0.62 * keep), a * keep)
}
