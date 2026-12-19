//! The evaluation network for the 7x7 board, trained on self-play games
//! (claude-datagen, claude-train).
//!
//! Inputs: one per square for the side to move's pieces and one per square
//! for the other side's (98). One hidden layer with clipped ReLU, then one
//! output chosen by how many pieces are on the board. The output is the
//! score in centipawns: sigmoid(score / 400) is the predicted result.
//!
//! The weights are integers: hidden weights scaled by QA, output weights by
//! QB. Version 2 squares the clipped ReLU (SCReLU).
//! File format (little-endian): "CLNN", version (1 or 2), squares, hidden,
//! buckets (u32 each), then w1 [2*squares][hidden] i16, b1 [hidden] i16,
//! w2 [buckets][hidden] i16, b2 [buckets] i32.

pub const SQUARES: usize = 49;
pub const INPUTS: usize = 2 * SQUARES;
pub const QA: i32 = 255;
pub const QB: i32 = 1024;
pub const SCALE: i32 = 400;

/// The network built into the engine.
pub const BUILT_IN: &[u8] = include_bytes!("../nets/default.nn");

pub struct Network {
    /// squared clipped ReLU instead of clipped ReLU (file version 2)
    pub squared: bool,
    pub hidden: usize,
    pub buckets: usize,
    w1: Vec<i16>,
    b1: Vec<i16>,
    w2: Vec<i16>,
    b2: Vec<i32>,
}

/// Which output a position uses, from the number of pieces on the board.
pub fn bucket(pieces: u32, buckets: usize) -> usize {
    (pieces as usize * buckets / (SQUARES + 1)).min(buckets - 1)
}

impl Network {
    pub fn load(bytes: &[u8]) -> Result<Network, String> {
        let mut at = 0;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let s = bytes.get(at..at + n).ok_or("network file too short")?;
            at += n;
            Ok(s)
        };
        if take(4)? != b"CLNN" {
            return Err("not a network file".into());
        }
        let mut u32s = [0usize; 4];
        for v in u32s.iter_mut() {
            *v = u32::from_le_bytes(take(4)?.try_into().unwrap()) as usize;
        }
        let [version, squares, hidden, buckets] = u32s;
        if !(1..=2).contains(&version)
            || squares != SQUARES
            || hidden == 0
            || buckets == 0
            || hidden > 1024
            || buckets > 64
        {
            return Err("unsupported network".into());
        }
        let mut i16s = |n: usize| -> Result<Vec<i16>, String> {
            Ok(take(2 * n)?.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect())
        };
        let w1 = i16s(INPUTS * hidden)?;
        let b1 = i16s(hidden)?;
        let w2 = i16s(buckets * hidden)?;
        let b2 = take(4 * buckets)?.chunks_exact(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect();
        Ok(Network { squared: version == 2, hidden, buckets, w1, b1, w2, b2 })
    }

    pub fn built_in() -> Network {
        Network::load(BUILT_IN).expect("built-in network")
    }

    pub fn from_parts(
        squared: bool,
        hidden: usize,
        buckets: usize,
        w1: Vec<i16>,
        b1: Vec<i16>,
        w2: Vec<i16>,
        b2: Vec<i32>,
    ) -> Network {
        assert_eq!((w1.len(), b1.len(), w2.len(), b2.len()), (INPUTS * hidden, hidden, buckets * hidden, buckets));
        Network { squared, hidden, buckets, w1, b1, w2, b2 }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = b"CLNN".to_vec();
        for v in [1 + self.squared as usize, SQUARES, self.hidden, self.buckets] {
            out.extend((v as u32).to_le_bytes());
        }
        for v in self.w1.iter().chain(&self.b1).chain(&self.w2) {
            out.extend(v.to_le_bytes());
        }
        for v in &self.b2 {
            out.extend(v.to_le_bytes());
        }
        out
    }

    #[inline]
    fn row(&self, f: usize) -> &[i16] {
        &self.w1[f * self.hidden..(f + 1) * self.hidden]
    }

    /// Fills `acc` (2 * hidden) with the hidden layer's sums seen from x
    /// (first half) and from o (second half), for the search to update
    /// move by move.
    pub fn refresh(&self, x: u64, o: u64, acc: &mut [i16]) {
        let (ax, ao) = acc.split_at_mut(self.hidden);
        ax.copy_from_slice(&self.b1);
        ao.copy_from_slice(&self.b1);
        for (side, mine, theirs) in [(x, 0, SQUARES), (o, SQUARES, 0)] {
            let mut b = side;
            while b != 0 {
                let s = b.trailing_zeros() as usize;
                b &= b - 1;
                add(ax, self.row(mine + s));
                add(ao, self.row(theirs + s));
            }
        }
    }

    /// `child` = `parent` after `mover` (0 = x) put a piece on `to`, left
    /// `from` (a jump) and took the pieces in `caps`.
    pub fn update(&self, parent: &[i16], child: &mut [i16], mover: u8, to: usize, from: Option<usize>, caps: u64) {
        child.copy_from_slice(parent);
        let (ax, ao) = child.split_at_mut(self.hidden);
        let (am, at) = if mover == 0 { (ax, ao) } else { (ao, ax) };
        add(am, self.row(to));
        add(at, self.row(SQUARES + to));
        if let Some(f) = from {
            sub(am, self.row(f));
            sub(at, self.row(SQUARES + f));
        }
        let mut b = caps;
        while b != 0 {
            let s = b.trailing_zeros() as usize;
            b &= b - 1;
            add(am, self.row(s));
            sub(am, self.row(SQUARES + s));
            add(at, self.row(SQUARES + s));
            sub(at, self.row(s));
        }
    }

    /// The score from one half of an accumulator (the side to move's).
    #[inline]
    pub fn output(&self, acc: &[i16], pieces: u32) -> i32 {
        let h = self.hidden;
        let k = bucket(pieces, self.buckets);
        let w2 = &self.w2[k * h..k * h + h];
        let sum = if self.squared {
            // squares are scaled by QA * QA: bring them back to QA
            let s: i64 = acc
                .iter()
                .zip(w2)
                .map(|(&a, &w)| {
                    let a = (a as i32).clamp(0, QA);
                    ((a * w as i32) as i64) * a as i64
                })
                .sum();
            s / QA as i64
        } else {
            acc.iter().zip(w2).map(|(&a, &w)| (a as i32).clamp(0, QA) * w as i32).sum::<i32>() as i64
        };
        ((sum + self.b2[k] as i64) * SCALE as i64 / (QA * QB) as i64) as i32
    }

    /// Score in centipawns for the side to move (`me`) on a full 7x7 board.
    pub fn evaluate(&self, me: u64, opp: u64) -> i32 {
        let mut acc = [0i16; 2048];
        let acc = &mut acc[..2 * self.hidden];
        let (x, o) = (me, opp);
        self.refresh(x, o, acc);
        self.output(&acc[..self.hidden], (me | opp).count_ones())
    }
}

#[inline]
fn add(acc: &mut [i16], row: &[i16]) {
    acc.iter_mut().zip(row).for_each(|(a, &w)| *a = a.wrapping_add(w));
}

#[inline]
fn sub(acc: &mut [i16], row: &[i16]) {
    acc.iter_mut().zip(row).for_each(|(a, &w)| *a = a.wrapping_sub(w));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{Fen, Move};

    /// Updating move by move gives the same scores as computing afresh.
    #[test]
    fn incremental_matches_full() {
        let n = Network::built_in();
        let h = n.hidden;
        let (g, mut p) = Fen::startpos().to_pos().unwrap();
        let mut acc = vec![0i16; 2 * h];
        n.refresh(p.me, p.opp, &mut acc);
        let mut rng = 0x2545_F491_4F6C_DD1Du64;
        let mut v = Vec::new();
        for _ in 0..300 {
            if p.game_over(&g) {
                break;
            }
            p.moves(&g, &mut v);
            let m = if v.is_empty() {
                Move::PASS
            } else {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                v[(rng % v.len() as u64) as usize]
            };
            let mut child = vec![0i16; 2 * h];
            if m.is_pass() {
                child.copy_from_slice(&acc);
            } else {
                n.update(&acc, &mut child, p.stm, m.to(), m.from(), g.n1[m.to()] & p.opp);
            }
            p = p.play(&g, m);
            acc = child;
            let half = &acc[p.stm as usize * h..][..h];
            assert_eq!(n.output(half, (p.me | p.opp).count_ones()), n.evaluate(p.me, p.opp));
        }
    }

    #[test]
    fn built_in_network() {
        let n = Network::built_in();
        assert_eq!(Network::load(&n.to_bytes()).unwrap().to_bytes(), BUILT_IN);
        // the start position is not decided (training games start a few moves
        // later, so it is never seen); a side with many more pieces is ahead
        let (_, p) = Fen::startpos().to_pos().unwrap();
        let e = n.evaluate(p.me, p.opp);
        assert!(e.abs() < 600, "start position {e}");
        let (_, p) = Fen::parse("xxxxxxx/xxxxxxx/7/7/7/7/o5o x").unwrap().to_pos().unwrap();
        let (ahead, behind) = (n.evaluate(p.me, p.opp), n.evaluate(p.opp, p.me));
        assert!(ahead > 150 && behind < -150, "{ahead} {behind}");
    }
}
