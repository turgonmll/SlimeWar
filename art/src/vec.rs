//! Three numbers: a point, a direction or a colour.
use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct V(pub f32, pub f32, pub f32);

impl V {
    pub const ZERO: V = V(0.0, 0.0, 0.0);
    pub const ONE: V = V(1.0, 1.0, 1.0);
    pub fn dot(self, o: V) -> f32 {
        self.0 * o.0 + self.1 * o.1 + self.2 * o.2
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn norm(self) -> V {
        self * (1.0 / self.len().max(1e-9))
    }
    pub fn cross(self, o: V) -> V {
        V(self.1 * o.2 - self.2 * o.1, self.2 * o.0 - self.0 * o.2, self.0 * o.1 - self.1 * o.0)
    }
    pub fn map(self, f: impl Fn(f32) -> f32) -> V {
        V(f(self.0), f(self.1), f(self.2))
    }
    pub fn mix(self, o: V, t: f32) -> V {
        self * (1.0 - t) + o * t
    }
    /// Turned by `a` radians around the vertical axis.
    pub fn yaw(self, a: f32) -> V {
        let (s, c) = a.sin_cos();
        V(self.0 * c + self.2 * s, self.1, self.2 * c - self.0 * s)
    }
}

impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        V(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        V(self.0 - o.0, self.1 - o.1, self.2 - o.2)
    }
}
impl Neg for V {
    type Output = V;
    fn neg(self) -> V {
        self * -1.0
    }
}
impl Mul<f32> for V {
    type Output = V;
    fn mul(self, k: f32) -> V {
        V(self.0 * k, self.1 * k, self.2 * k)
    }
}
impl Mul for V {
    type Output = V;
    fn mul(self, o: V) -> V {
        V(self.0 * o.0, self.1 * o.1, self.2 * o.2)
    }
}

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
