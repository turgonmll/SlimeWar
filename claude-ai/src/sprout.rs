//! Sprout: an easy opponent for people, in three levels, on any board from
//! 2x2 to 12x12. It is not a weakened copy of Claude Net but plays the way a
//! beginner does:
//!
//! - it does not see every move: captures and moves near the opponent's
//!   last move catch its eye, the others only sometimes;
//! - its judgement is a little off, so it does not always pick the same move;
//! - it never misses a move that wins the game at once.
//!
//! Easy looks one move ahead for itself and, only sometimes, at the
//! opponent's best answer (so it now and then jumps away and leaves a hole).
//! Medium and Hard read a few moves ahead (3 and 4), but like a player who
//! only follows the obvious lines: past the first move, only the moves that
//! win about as many pieces as the best one at that point are looked at, so
//! quiet moves, sacrifices and slow threats go unseen.
//!
//! It plays on Atlas's array board (atlas.rs), which works on every size.
//! It answers at once; the search settings and time limits do not apply.

use crate::atlas::{Board, Move};
use crate::board::Fen;
use std::time::{SystemTime, UNIX_EPOCH};

/// How one level of Sprout plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// chance of noticing an ordinary move (more for captures and for moves
    /// near the opponent's last move)
    notice: f64,
    /// Easy only: chance of thinking about the opponent's best answer
    check_reply: f64,
    /// moves read ahead, the first included (1 = Easy's way)
    depth: i32,
    /// past the first move, only moves winning at most this many pieces less
    /// than the best one there are followed...
    margin: i32,
    /// ...and at most this many of them
    keep: usize,
    /// how far its judgement of a move can be off, hundredths of a piece
    noise: f64,
}

impl Level {
    pub const EASY: Level = Level { notice: 0.5, check_reply: 0.6, depth: 1, margin: 0, keep: 0, noise: 120.0 };
    pub const MEDIUM: Level = Level { notice: 0.7, check_reply: 0.0, depth: 3, margin: 1, keep: 3, noise: 80.0 };
    pub const HARD: Level = Level { notice: 0.9, check_reply: 0.0, depth: 4, margin: 2, keep: 6, noise: 30.0 };

    /// A Sprout with its habits set by hand (the `Sprout*` UAI options):
    /// percent chance to notice an ordinary move, percent chance to check
    /// the opponent's reply (when reading 1 move ahead), moves read ahead,
    /// lines followed per move past the first, and judgement noise in
    /// hundredths of a slime. Values are kept within sensible bounds.
    pub fn custom(notice: i32, reply: i32, depth: i32, keep: i32, noise: i32) -> Level {
        let keep = keep.clamp(1, 6) as usize;
        Level {
            notice: notice.clamp(0, 100) as f64 / 100.0,
            check_reply: reply.clamp(0, 100) as f64 / 100.0,
            depth: depth.clamp(1, 5),
            // the more lines it follows, the less obvious they may be
            margin: if keep <= 3 { 1 } else { 2 },
            keep,
            noise: noise.clamp(0, 500) as f64,
        }
    }

    /// The `Variant` values that choose Sprout: sprout (Easy),
    /// sprout-medium, sprout-hard (sprout-custom: see `custom`).
    pub fn parse(name: &str) -> Option<Level> {
        match name.trim().to_ascii_lowercase().as_str() {
            "sprout" | "sprout-easy" => Some(Level::EASY),
            "sprout-medium" => Some(Level::MEDIUM),
            "sprout-hard" => Some(Level::HARD),
            _ => None,
        }
    }
}

pub struct Rng(u64);

impl Rng {
    pub fn from_time() -> Rng {
        let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        Rng(t.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    /// A number from 0 to 1.
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Sprout's move in `f` in UAI notation ("0000" to pass); `last` is the
/// square (index into `f.cells`) the opponent last moved to.
pub fn choose(f: &Fen, last: Option<usize>, level: Level, rng: &mut Rng) -> String {
    let mut b = Board::new(f);
    let me = f.stm + 1;
    let moves = b.moves(me);
    if moves.is_empty() {
        return "0000".into();
    }
    // a move that takes the opponent's last pieces is never missed
    let theirs = b.count(3 - me);
    if let Some(&m) = moves.iter().find(|&&m| b.takes(m.to, me) == theirs) {
        return b.name(m);
    }
    let near_last: Vec<usize> = last.map_or(Vec::new(), |s| b.n1[s].iter().chain(&b.n2[s]).copied().collect());
    let mut seen: Vec<Move> = moves
        .iter()
        .copied()
        .filter(|m| {
            let near = near_last.contains(&m.to) as u8 as f64;
            rng.unit() < level.notice + 0.15 * b.takes(m.to, me) as f64 + 0.3 * near
        })
        .collect();
    if seen.is_empty() {
        seen = moves;
    }
    let mut best = (f64::MIN, seen[0]);
    for m in seen {
        let mut score;
        if level.depth <= 1 {
            score = 100.0 * b.gain(m, me) as f64;
            if rng.unit() < level.check_reply {
                let undo = b.play(m, me);
                score -= 100.0 * b.best_gain(3 - me) as f64;
                b.unplay(m, me, &undo);
            }
        } else {
            let undo = b.play(m, me);
            score = -read(&mut b, 3 - me, level.depth - 1, level) as f64;
            b.unplay(m, me, &undo);
        }
        score += level.noise * (rng.unit() + rng.unit() - 1.0);
        if score > best.0 {
            best = (score, m);
        }
    }
    b.name(best.1)
}

/// The piece count `depth` moves on, for `me` to move, following only the
/// obvious moves (Level::margin and Level::keep).
fn read(b: &mut Board, me: u8, depth: i32, level: Level) -> i32 {
    let count = 100 * (b.count(me) - b.count(3 - me));
    if b.count(me) == 0 || b.count(3 - me) == 0 {
        return count * 10; // a game won or lost outright
    }
    if depth == 0 {
        return count;
    }
    let moves = b.moves(me);
    if moves.is_empty() {
        return if b.has_moves(3 - me) { -read(b, 3 - me, depth - 1, level) } else { count };
    }
    let mut scored: Vec<(i32, Move)> = moves.iter().map(|&m| (b.gain(m, me), m)).collect();
    scored.sort_by_key(|&(s, _)| -s);
    let top = scored[0].0;
    let mut best = i32::MIN;
    for &(_, m) in scored.iter().filter(|&&(s, _)| s >= top - level.margin).take(level.keep) {
        let undo = b.play(m, me);
        best = best.max(-read(b, 3 - me, depth - 1, level));
        b.unplay(m, me, &undo);
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays whole games for every level on 7x7 and 10x10, checking that
    /// each move is one of the legal ones.
    #[test]
    fn plays_legal_games_and_takes_a_win() {
        let mut rng = Rng(12345);
        for level in
            [Level::EASY, Level::MEDIUM, Level::HARD, Level::custom(50, 50, 1, 1, 200), Level::custom(100, 0, 2, 6, 0)]
        {
            for start in ["x5o/7/7/7/7/7/o5x x 0 1", "x8o/10/10/10/10/10/10/10/10/o8x x 0 1"] {
                let mut f = Fen::parse(start).unwrap();
                for _ in 0..400 {
                    let mut b = Board::new(&f);
                    let me = f.stm + 1;
                    if !b.has_moves(me) && !b.has_moves(3 - me) {
                        break;
                    }
                    let name = choose(&f, None, level, &mut rng);
                    if name == "0000" {
                        assert!(!b.has_moves(me));
                    } else {
                        let m = *b.moves(me).iter().find(|&&m| b.name(m) == name).expect("legal move");
                        b.play(m, me);
                    }
                    f = Fen { w: f.w, h: f.h, cells: b.cells, stm: 1 - f.stm };
                }
            }
            // o's last piece on g7 can be taken by a clone to f6 or g6 (or f7)
            let f = Fen::parse("6o/5x1/7/7/7/7/x6 x 0 1").unwrap();
            for _ in 0..10 {
                let name = choose(&f, None, level, &mut rng);
                assert!(["f6", "g6", "f7"].contains(&name.as_str()), "{name}");
            }
        }
    }
}
