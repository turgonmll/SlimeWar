//! Move animation, following image.c's animate() from 2007: the slime walks
//! to its new square, then a slime walks from there onto each enemy slime
//! that changes colour. "Conversions only" (the old Animate 1) skips the
//! first walk.

use crate::rules::{Board, EMPTY, Move, Side, Sq};
use std::time::Instant;

/// Walking speed in squares per second. In 2007 a slime moved 2 pixels
/// every 1/40 s on squares about 71 pixels wide (700x500 window, 7x7 board).
const SPEED: f32 = 1.15;

/// How the pieces of a look get about.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gait {
    /// an even pace, as the 2007 sprites walked (also where a move ends)
    Walk,
    /// the jelly slimes: one hop per square
    Hop,
    /// the ink: nothing travels, it soaks in where it arrives
    Soak,
    /// the 1990s pixel art: a jump, or a melt in place, in steps of 1/12 s
    /// like cels
    Cels,
}

pub struct Walker {
    /// Position in squares (x from the left, y from the top); fractional
    /// while walking.
    pub x: f32,
    pub y: f32,
    pub dir: usize,
    /// How far it is through its hop, 0 to 1 (one per square); for ink and
    /// Retro, how far through the whole move. 0 when standing.
    pub hop: f32,
    /// Which way it is moving now, each -1, 0 or 1 (0, 0: arrived)
    pub heading: (f32, f32),
    /// The square it is going to
    pub to: Sq,
    /// The square it comes from
    pub from: Sq,
}

pub struct Anim {
    pub side: Side,
    mv: Move,
    converted: Vec<Sq>,
    before: Board,
    walk_first: bool,
    start: Instant,
}

/// Where a walker from `a` to `b` is after `t` seconds: each axis moves at
/// full speed until it arrives (so diagonal steps take as long as straight
/// ones, as in 2007). Facing: up/down while moving vertically, else
/// left/right.
fn walk(a: Sq, b: Sq, t: f32, gait: Gait) -> Walker {
    let hop = (t * SPEED).fract();
    // a hop crouches before it leaves the ground and settles after landing
    let travelled = match gait {
        Gait::Walk => t * SPEED,
        Gait::Hop => (t * SPEED).floor() + ease((hop - 0.16) / 0.68),
        Gait::Soak | Gait::Cels => t * SPEED,
    };
    let axis = |from: usize, to: usize| -> (f32, bool) {
        let d = to as f32 - from as f32;
        let done = travelled.min(d.abs());
        (from as f32 + d.signum() * done, done < d.abs())
    };
    let (x, moving_x) = axis(a.0, b.0);
    let (y, moving_y) = axis(a.1, b.1);
    let vertical = |up| if up { 0 } else { 2 };
    let horizontal = |left| if left { 3 } else { 1 };
    let dy = b.1 as i32 - a.1 as i32;
    let dx = b.0 as i32 - a.0 as i32;
    if moving_x || moving_y {
        let way = |d: i32, moving| if moving { d.signum() as f32 } else { 0.0 };
        let heading = (way(dx, moving_x), way(dy, moving_y));
        let hop = match gait {
            Gait::Walk => 0.0,
            Gait::Hop => hop,
            Gait::Soak | Gait::Cels => (t * SPEED / dx.abs().max(dy.abs()) as f32).min(1.0),
        };
        let dir = if moving_y { vertical(dy < 0) } else { horizontal(dx < 0) };
        Walker { x, y, dir, hop, heading, to: b, from: a }
    } else {
        // arrived: face the way the last step went, standing
        let dir = if dy != 0 && dy.abs() >= dx.abs() { vertical(dy < 0) } else { horizontal(dx < 0) };
        Walker { x, y, dir, hop: 0.0, heading: (0.0, 0.0), to: b, from: a }
    }
}

pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A jelly slime's body during a hop: how much taller (or, below 0,
/// flatter) it is than at rest, and its height above the ground in squares.
pub fn jelly(hop: f32) -> (f32, f32) {
    const KEYS: [(f32, f32); 7] =
        [(0.0, 0.0), (0.13, -0.20), (0.28, 0.17), (0.50, 0.0), (0.74, 0.12), (0.88, -0.22), (1.0, 0.0)];
    let hop = hop.clamp(0.0, 1.0);
    let i = KEYS.iter().rposition(|k| k.0 <= hop).unwrap_or(0).min(KEYS.len() - 2);
    let ((t0, a), (t1, b)) = (KEYS[i], KEYS[i + 1]);
    let stretch = a + (b - a) * ease((hop - t0) / (t1 - t0));
    let air = ((hop - 0.16) / 0.68).clamp(0.0, 1.0);
    (stretch, 4.0 * air * (1.0 - air) * 0.42)
}

impl Anim {
    pub fn new(side: Side, mv: Move, converted: Vec<Sq>, before: Board, walk_first: bool) -> Anim {
        Anim { side, mv, converted, before, walk_first, start: Instant::now() }
    }

    fn walk_time(&self) -> f32 {
        if self.walk_first { crate::rules::distance(self.mv.from, self.mv.to) as f32 / SPEED } else { 0.0 }
    }

    /// The 2007 pauses: 0.1 s after the walk, another 0.1 s if slimes are
    /// about to change colour.
    fn pause(&self) -> f32 {
        if !self.walk_first {
            0.0
        } else if self.converted.is_empty() {
            0.1
        } else {
            0.2
        }
    }

    fn convert_time(&self) -> f32 {
        if self.converted.is_empty() { 0.0 } else { 1.0 / SPEED }
    }

    pub fn finished(&self) -> bool {
        self.start.elapsed().as_secs_f32() >= self.walk_time() + self.pause() + self.convert_time() + 0.1
    }

    /// What to draw now: the board under the walkers, and the walkers.
    pub fn frame(&self, gait: Gait) -> (Board, Vec<Walker>) {
        let mut t = self.start.elapsed().as_secs_f32();
        if gait == Gait::Cels {
            t = (t * 12.0).floor() / 12.0;
        }
        let mut board = self.before.clone();
        if !self.mv.is_clone() {
            board.set(self.mv.from, EMPTY);
        }
        let mut walkers = Vec::new();
        let walk_end = self.walk_time();
        if t < walk_end {
            walkers.push(walk(self.mv.from, self.mv.to, t, gait));
            return (board, walkers);
        }
        let standing = if self.walk_first {
            walk(self.mv.from, self.mv.to, walk_end + 1.0, Gait::Walk)
        } else {
            Walker {
                x: self.mv.to.0 as f32,
                y: self.mv.to.1 as f32,
                dir: 2,
                hop: 0.0,
                heading: (0.0, 0.0),
                to: self.mv.to,
                from: self.mv.to,
            }
        };
        walkers.push(standing);
        let t2 = t - walk_end - self.pause();
        if t2 >= 0.0 {
            for &c in &self.converted {
                if t2 >= self.convert_time() {
                    board.set(c, self.side);
                } else {
                    walkers.push(walk(self.mv.to, c, t2, gait));
                }
            }
        }
        (board, walkers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hops_land_on_the_squares() {
        for gait in [Gait::Walk, Gait::Hop, Gait::Soak, Gait::Cels] {
            let at = |t: f32| walk((1, 1), (3, 2), t / SPEED, gait);
            assert!((at(0.0).x - 1.0).abs() < 1e-3);
            assert!((at(1.001).x - 2.0).abs() < 1e-2 && (at(1.001).y - 2.0).abs() < 1e-2);
            assert_eq!((at(2.1).x, at(2.1).y, at(2.1).hop), (3.0, 2.0, 0.0));
        }
        // on the ground and at rest at both ends of a hop
        assert_eq!(jelly(0.0), (0.0, 0.0));
        assert_eq!(jelly(1.0), (0.0, 0.0));
        // and no sudden changes in between
        for i in 0..200 {
            let (a, b) = (jelly(i as f32 / 200.0), jelly((i + 1) as f32 / 200.0));
            assert!((a.0 - b.0).abs() < 0.03 && (a.1 - b.1).abs() < 0.03);
        }
    }
}
