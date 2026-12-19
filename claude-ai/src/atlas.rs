//! Atlas: Claude's AI for big boards (more than 64 squares, up to 12x12 in
//! the window), where Claude Net's bitboard search cannot go. A plain array
//! board with a small alpha-beta search: iterative deepening, moves ordered
//! by what they win at once, late moves that capture nothing skipped away
//! from the root, and the evaluation of Claude Alpha (piece count plus who
//! can gain most next move). Much weaker than Claude Net on 7x7, but it reads
//! ahead (about 3 moves in half a second on a crowded 12x12 board). Written
//! 2026-12-10. Sprout plays on the same array board (`Board`), on any size.

use crate::board::Fen;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const EMPTY: u8 = 0;
const WIN: i32 = 100_000;
/// Away from the root, moves after this many that capture nothing are skipped.
const QUIET_FROM: usize = 12;

/// A move: `from` is None for a clone.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Move {
    pub from: Option<usize>,
    pub to: usize,
}

/// A board of any size: cells row by row from the top, 0 empty, 1 x, 2 o,
/// 3 blocked; sides are 1 (x) and 2 (o).
pub struct Board {
    pub w: usize,
    pub h: usize,
    pub cells: Vec<u8>,
    /// playable squares at distance 1 and exactly 2 of each square
    pub n1: Vec<Vec<usize>>,
    pub n2: Vec<Vec<usize>>,
}

impl Board {
    pub fn new(f: &Fen) -> Board {
        let (w, h) = (f.w, f.h);
        let mut n1 = vec![Vec::new(); w * h];
        let mut n2 = vec![Vec::new(); w * h];
        for s in 0..w * h {
            let (x, y) = ((s % w) as i32, (s / w) as i32);
            for dy in -2..=2i32 {
                for dx in -2..=2i32 {
                    let (xx, yy) = (x + dx, y + dy);
                    if (dx, dy) == (0, 0) || xx < 0 || yy < 0 || xx >= w as i32 || yy >= h as i32 {
                        continue;
                    }
                    let t = yy as usize * w + xx as usize;
                    if f.cells[t] == 3 {
                        continue; // blocked
                    }
                    if dx.abs().max(dy.abs()) == 1 { n1[s].push(t) } else { n2[s].push(t) }
                }
            }
        }
        Board { w, h, cells: f.cells.clone(), n1, n2 }
    }

    /// The move in UAI notation.
    pub fn name(&self, m: Move) -> String {
        let sq = |s: usize| format!("{}{}", (b'a' + (s % self.w) as u8) as char, self.h - s / self.w);
        match m.from {
            None => sq(m.to),
            Some(f) => format!("{}{}", sq(f), sq(m.to)),
        }
    }

    pub fn count(&self, side: u8) -> i32 {
        self.cells.iter().filter(|&&c| c == side).count() as i32
    }

    /// Pieces of the other side a move to `to` takes.
    pub fn takes(&self, to: usize, side: u8) -> i32 {
        self.n1[to].iter().filter(|&&t| self.cells[t] == 3 - side).count() as i32
    }

    /// Pieces a move wins at once: the ones it takes, plus one for a clone.
    pub fn gain(&self, m: Move, side: u8) -> i32 {
        self.takes(m.to, side) + m.from.is_none() as i32
    }

    /// Moves for `me`, best-looking first: most pieces taken, clones before
    /// jumps, jumps that leave a hole next to own pieces last.
    pub fn moves(&self, me: u8) -> Vec<Move> {
        let cells = &self.cells;
        let mut list: Vec<(i32, Move)> = Vec::new();
        for to in 0..cells.len() {
            if cells[to] != EMPTY || (self.n1[to].is_empty() && self.n2[to].is_empty()) {
                continue;
            }
            let caps = self.takes(to, me);
            if self.n1[to].iter().any(|&t| cells[t] == me) {
                list.push((caps * 10 + 6, Move { from: None, to }));
            }
            for &f in &self.n2[to] {
                if cells[f] == me {
                    let holes = self.n1[f].iter().filter(|&&t| cells[t] == me).count() as i32;
                    list.push((caps * 10 - 3 * holes, Move { from: Some(f), to }));
                }
            }
        }
        list.sort_by_key(|e| -e.0);
        list.into_iter().map(|e| e.1).collect()
    }

    pub fn has_moves(&self, me: u8) -> bool {
        (0..self.cells.len())
            .any(|to| self.cells[to] == EMPTY && self.n1[to].iter().chain(&self.n2[to]).any(|&t| self.cells[t] == me))
    }

    /// The most pieces `side` can win with one move.
    pub fn best_gain(&self, side: u8) -> i32 {
        let mut best = 0;
        for to in 0..self.cells.len() {
            if self.cells[to] != EMPTY {
                continue;
            }
            let clone = self.n1[to].iter().any(|&t| self.cells[t] == side);
            if clone || self.n2[to].iter().any(|&t| self.cells[t] == side) {
                best = best.max(self.takes(to, side) + clone as i32);
            }
        }
        best
    }

    /// Plays `m` for `me`; returns the squares it took, for `unplay`.
    pub fn play(&mut self, m: Move, me: u8) -> Vec<usize> {
        let taken: Vec<usize> = self.n1[m.to].iter().copied().filter(|&t| self.cells[t] == 3 - me).collect();
        for &t in &taken {
            self.cells[t] = me;
        }
        self.cells[m.to] = me;
        if let Some(f) = m.from {
            self.cells[f] = EMPTY;
        }
        taken
    }

    pub fn unplay(&mut self, m: Move, me: u8, taken: &[usize]) {
        for &t in taken {
            self.cells[t] = 3 - me;
        }
        self.cells[m.to] = EMPTY;
        if let Some(f) = m.from {
            self.cells[f] = me;
        }
    }
}

pub struct Answer {
    /// in UAI notation; "0000" for a pass
    pub name: String,
    pub depth: u32,
    pub score: i32,
}

struct Search<'a> {
    deadline: Option<Instant>,
    stop: &'a AtomicBool,
    nodes: u64,
    aborted: bool,
}

/// Atlas's move for the side to move in `f`, searched up to `depth` moves
/// ahead and for at most `movetime`, or until `stop` is set.
pub fn best_move(f: &Fen, depth: u32, movetime: Option<Duration>, stop: &AtomicBool) -> Answer {
    let start = Instant::now();
    let mut s = Search { deadline: movetime.map(|t| start + t), stop, nodes: 0, aborted: false };
    let mut b = Board::new(f);
    let me = f.stm + 1;
    let mut moves = b.moves(me);
    if moves.is_empty() {
        return Answer { name: "0000".into(), depth: 0, score: 0 };
    }
    let mut best = Answer { name: b.name(moves[0]), depth: 0, score: 0 };
    for d in 1..=depth.clamp(1, 64) {
        // the root's moves, best first from the last iteration
        let mut alpha = -WIN - 1;
        let mut found = None;
        for (i, &m) in moves.iter().enumerate() {
            let undo = b.play(m, me);
            let v = -s.negamax(&mut b, 3 - me, d as i32 - 1, 1, -WIN - 1, -alpha);
            b.unplay(m, me, &undo);
            if s.aborted {
                break;
            }
            if v > alpha {
                alpha = v;
                found = Some(i);
            }
        }
        if let Some(i) = found {
            // a move that beat the previous best counts even from an
            // unfinished iteration (it was searched after the previous best)
            let m = moves.remove(i);
            moves.insert(0, m);
            best = Answer { name: b.name(m), depth: d, score: alpha };
        }
        if s.aborted || alpha.abs() >= WIN - 64 {
            break;
        }
    }
    best
}

impl Search<'_> {
    /// Piece count plus who can gain most on the next move, for `me` to move.
    fn evaluate(b: &Board, me: u8) -> i32 {
        100 * (b.count(me) - b.count(3 - me)) + 60 * b.best_gain(me) - 25 * b.best_gain(3 - me) + 30
    }

    fn negamax(&mut self, b: &mut Board, me: u8, depth: i32, ply: i32, mut alpha: i32, beta: i32) -> i32 {
        self.nodes += 1;
        if self.nodes & 1023 == 0
            && (self.stop.load(Ordering::Relaxed) || self.deadline.is_some_and(|d| Instant::now() >= d))
        {
            self.aborted = true;
        }
        if self.aborted {
            return 0;
        }
        let opp = 3 - me;
        let (mine, theirs) = (b.count(me), b.count(opp));
        if mine == 0 {
            return -WIN + ply;
        }
        if theirs == 0 {
            return WIN - ply;
        }
        let moves = b.moves(me);
        if moves.is_empty() {
            if !b.has_moves(opp) {
                // game over: more pieces wins
                return (mine - theirs).signum() * (WIN - ply);
            }
            return -self.negamax(b, opp, depth, ply + 1, -beta, -alpha);
        }
        if depth <= 0 {
            return Self::evaluate(b, me);
        }
        let mut best = -WIN - 1;
        let mut captured = false;
        for (i, &m) in moves.iter().enumerate() {
            let caps = b.takes(m.to, me) > 0;
            if i >= QUIET_FROM && !caps && captured {
                continue;
            }
            captured |= caps;
            let undo = b.play(m, me);
            let v = -self.negamax(b, opp, depth - 1, ply + 1, -beta, -alpha);
            b.unplay(m, me, &undo);
            if self.aborted {
                return 0;
            }
            if v > best {
                best = v;
                if v > alpha {
                    alpha = v;
                    if v >= beta {
                        break;
                    }
                }
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plays_on_12x12_and_takes_the_last_pieces() {
        let stop = AtomicBool::new(false);
        let f = Fen::parse("x10o/12/12/12/12/12/12/12/12/12/12/o10x x 0 1").unwrap();
        let a = best_move(&f, 3, Some(Duration::from_millis(500)), &stop);
        assert!(a.depth >= 2 && a.name != "0000", "{} at depth {}", a.name, a.depth);
        // o's only piece (b11) is next to a square x can clone to
        let f = Fen::parse("12/1o10/x11/12/12/12/12/12/12/12/12/12 x 0 1").unwrap();
        let a = best_move(&f, 2, None, &stop);
        assert!(a.score >= WIN - 64, "{} {}", a.name, a.score);
    }
}
