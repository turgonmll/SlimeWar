//! Position evaluation, from the side to move's point of view, in
//! hundredths of a piece.

use crate::board::{Bb, Geo, Pos};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variant {
    /// Piece count only: the reference the others must beat.
    Basic,
    /// Piece count plus who can gain most on the next move.
    Alpha,
    /// Alpha plus a penalty for pieces the opponent can reach and capture.
    Beta,
    /// The trained network (nnue.rs) on 7x7; Alpha on other boards.
    Net,
    /// Net with search ideas from Michael Levin's 2007 AI (search.rs).
    Levin,
}

impl Variant {
    pub const ALL: [Variant; 5] = [Variant::Basic, Variant::Alpha, Variant::Beta, Variant::Net, Variant::Levin];
    pub fn name(self) -> &'static str {
        match self {
            Variant::Basic => "basic",
            Variant::Alpha => "alpha",
            Variant::Beta => "beta",
            Variant::Net => "net",
            Variant::Levin => "levin",
        }
    }
    pub fn parse(s: &str) -> Option<Variant> {
        Variant::ALL.into_iter().find(|v| v.name().eq_ignore_ascii_case(s.trim()))
    }
}

pub fn evaluate(g: &Geo, p: &Pos, v: Variant) -> i32 {
    let material = 100 * (p.me.count_ones() as i32 - p.opp.count_ones() as i32);
    match v {
        Variant::Basic => material,
        Variant::Alpha | Variant::Net | Variant::Levin => {
            let empty = p.empty(g);
            let mine = best_gain(g, p.me, p.opp, empty);
            let theirs = best_gain(g, p.opp, p.me, empty);
            // we move first, so our best gain counts more than theirs
            material + 60 * mine - 25 * theirs + 30
        }
        Variant::Beta => {
            let empty = p.empty(g);
            let mine = best_gain(g, p.me, p.opp, empty);
            let theirs = best_gain(g, p.opp, p.me, empty);
            let exposed_me = (p.me & g.spread1(reach(g, p.opp) & empty)).count_ones() as i32;
            let exposed_opp = (p.opp & g.spread1(reach(g, p.me) & empty)).count_ones() as i32;
            material + 60 * mine - 25 * theirs + 30 - 12 * exposed_me + 8 * exposed_opp
        }
    }
}

/// The most pieces `side` can gain with one move: captures, plus one for a
/// clone.
fn best_gain(g: &Geo, side: Bb, other: Bb, empty: Bb) -> i32 {
    let clone = g.spread1(side) & empty;
    let mut best = 0;
    let mut t = empty;
    while t != 0 {
        let s = t.trailing_zeros() as usize;
        t &= t - 1;
        let is_clone = clone & (1 << s) != 0;
        if !is_clone && g.n2[s] & side == 0 {
            continue;
        }
        let gain = (g.n1[s] & other).count_ones() as i32 + is_clone as i32;
        best = best.max(gain);
    }
    best
}

/// Every square `side` can move to (distance 1 or 2), occupied or not.
fn reach(g: &Geo, mut side: Bb) -> Bb {
    let mut out = 0;
    while side != 0 {
        let s = side.trailing_zeros() as usize;
        out |= g.n1[s] | g.n2[s];
        side &= side - 1;
    }
    out
}
