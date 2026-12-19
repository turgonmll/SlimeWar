//! Mike 2007's search (2007 compy2.c, called compy2 there), for boards up
//! to 64 squares. Alpha-beta with iterative deepening on bitboards. Each node's
//! move list is kept with the score every move got, so the next, deeper
//! iteration searches the moves in the order the last one found best (the
//! thesis's memory-assisted internal iterative deepening). The lists live in
//! a memory pool; when it runs low, new subtrees are searched but not kept.
//!
//! The evaluation is the slime difference. One ply above the leaves it adds
//! the best single move's gain without searching it (or prunes when even
//! PRUNESIZE more slimes could not reach alpha).
//!
//! Fixed from 2007 (the search is otherwise the same):
//! - jumps near the left and right edges wrapped around rows on boards
//!   narrower than 5 columns, giving duplicate and wrong moves;
//! - every move list reserved 1024 moves and gave back 800 - n, wasting 224
//!   slots per node, so the pool filled up early;
//! - once the pool ran low it stayed "full" until the next move;
//! - a node without moves scored right the first time but -110 (a loss) when
//!   the next iteration visited it again;
//! - the chosen move was looked up again by counting moves in a second
//!   generator that shifted by negative amounts at the board's top edge.

use crate::board::{Board, idx};
use crate::search::{Clock, Report};

const PRUNESIZE: i32 = 16;
const INF: i32 = 110;
const NONE: u32 = u32::MAX;
/// What the 2007 pool charged per list and per move (64-bit sizes).
const LIST_BYTES: u64 = 16;
const MOVE_BYTES: u64 = 32;
/// Keep this much of the pool free (MEMBUF); below it, stop keeping lists.
const MEMBUF: u64 = 1 << 20;

#[derive(Clone, Copy)]
struct Mv {
    /// the position after the move, from the mover's side
    us: u64,
    them: u64,
    /// score: first the move's immediate gain, then the last search result
    val: i16,
    /// the reply list, kept from the last iteration (NONE: not kept)
    child: u32,
}

#[derive(Clone, Copy)]
struct List {
    start: u32,
    len: u16,
    /// how many moves the last visit searched (and so has scores for)
    sorted: u16,
}

pub struct Maiid {
    w: usize,
    n: usize,
    adj: [u64; 64],
    jump: [u64; 64],
    /// slimes of player 1 and 2
    p: [u64; 2],
    lists: Vec<List>,
    moves: Vec<Mv>,
    /// memory pool: bytes in use, size, and the stack of rewind points
    used: u64,
    size: u64,
    avail: bool,
    marks: Vec<(u64, usize, usize)>,
    /// leaves searched
    pub leaves: u64,
}

impl Maiid {
    pub fn new(megs: u64) -> Maiid {
        Maiid {
            w: 0,
            n: 0,
            adj: [0; 64],
            jump: [0; 64],
            p: [0; 2],
            lists: Vec::new(),
            moves: Vec::new(),
            used: 0,
            size: (megs << 20).max(2 * MEMBUF),
            avail: true,
            marks: Vec::new(),
            leaves: 0,
        }
    }

    pub fn set_memory(&mut self, megs: u64) {
        self.size = (megs << 20).max(2 * MEMBUF);
    }

    fn us(&self, turn: u8) -> u64 {
        self.p[turn as usize - 1]
    }
    fn them(&self, turn: u8) -> u64 {
        self.p[(turn & 1) as usize]
    }
    fn set(&mut self, turn: u8, us: u64, them: u64) {
        self.p[turn as usize - 1] = us;
        self.p[(turn & 1) as usize] = them;
    }
    fn eval(&self, turn: u8) -> i32 {
        self.us(turn).count_ones() as i32 - self.them(turn).count_ones() as i32
    }

    /// The bitboards for this board: bit = x + y * w.
    fn setup(&mut self, b: &Board) {
        assert!(b.w * b.h <= 64, "Mike 2007's search needs at most 64 squares");
        let (w, h) = (b.w as i32, b.h as i32);
        self.w = b.w;
        self.n = b.w * b.h;
        self.p = [0; 2];
        for y in 0..h {
            for x in 0..w {
                let bit = (x + y * w) as usize;
                match b.get(idx(x, y)) {
                    1 => self.p[0] |= 1 << bit,
                    2 => self.p[1] |= 1 << bit,
                    _ => {}
                }
                let block = |r: i32| {
                    let mut m = 0u64;
                    for dy in -r..=r {
                        for dx in -r..=r {
                            let (cx, cy) = (x + dx, y + dy);
                            if (0..w).contains(&cx) && (0..h).contains(&cy) {
                                m |= 1 << (cx + cy * w);
                            }
                        }
                    }
                    m
                };
                self.adj[bit] = block(1);
                self.jump[bit] = block(2);
            }
        }
    }

    /// Every move, in 2007's order: for each empty square the clone (if
    /// any), then the jumps to it row by row. `f` gets (move, to, from).
    fn each_move(&self, turn: u8, mut f: impl FnMut(Mv, usize, Option<usize>)) {
        let (us, them) = (self.us(turn), self.them(turn));
        let w = self.w as i32;
        let h = (self.n / self.w) as i32;
        for bit in 0..self.n {
            if (us | them) >> bit & 1 != 0 {
                continue;
            }
            let caught = self.adj[bit] & them;
            let new_us = us | caught | 1 << bit;
            let new_them = them & !self.adj[bit];
            let gain = caught.count_ones() as i16 * 2;
            if self.adj[bit] & us != 0 {
                f(Mv { us: new_us, them: new_them, val: gain + 1, child: NONE }, bit, None);
            }
            if self.jump[bit] & us & !self.adj[bit] == 0 {
                continue;
            }
            let (x, y) = ((bit % self.w) as i32, (bit / self.w) as i32);
            for dy in -2..=2i32 {
                for dx in -2..=2i32 {
                    let (jx, jy) = (x + dx, y + dy);
                    if dx.abs().max(dy.abs()) != 2 || !(0..w).contains(&jx) || !(0..h).contains(&jy) {
                        continue;
                    }
                    let jbit = (jx + jy * w) as usize;
                    if us >> jbit & 1 != 0 {
                        let m = Mv { us: new_us & !(1 << jbit), them: new_them, val: gain, child: NONE };
                        f(m, bit, Some(jbit));
                    }
                }
            }
        }
    }

    /// getbitboardmoves(): a new list in the pool.
    fn generate(&mut self, turn: u8) -> u32 {
        let start = self.moves.len();
        let mut moves = std::mem::take(&mut self.moves);
        self.each_move(turn, |m, _, _| moves.push(m));
        self.moves = moves;
        let len = self.moves.len() - start;
        self.charge(LIST_BYTES + MOVE_BYTES * len as u64);
        self.lists.push(List { start: start as u32, len: len as u16, sorted: len as u16 });
        (self.lists.len() - 1) as u32
    }

    /// getmem(): take bytes from the pool; near its end, stop keeping lists.
    fn charge(&mut self, bytes: u64) {
        self.used += bytes;
        if self.used + MEMBUF >= self.size {
            self.avail = false;
        }
    }

    fn mark(&mut self) {
        self.marks.push((self.used, self.lists.len(), self.moves.len()));
    }

    /// popmem(): free every list made since the matching mark().
    fn rewind(&mut self) {
        let (used, lists, moves) = self.marks.pop().unwrap();
        self.used = used;
        self.lists.truncate(lists);
        self.moves.truncate(moves);
        // 2007 only cleared "full" at the next move
        self.avail = self.used + MEMBUF < self.size;
    }

    /// getbitboardbestmove(): the best gain of one move, without searching
    /// it; returns early once a gain above `beta` is found.
    fn best_gain(&self, turn: u8, beta: i32) -> i32 {
        let (us, them) = (self.us(turn), self.them(turn));
        if us == 0 || them == 0 {
            return 0;
        }
        let mut best = 0;
        for bit in 0..self.n {
            if (us | them) >> bit & 1 != 0 || self.jump[bit] & us == 0 {
                continue;
            }
            let val = (self.adj[bit] & them).count_ones() as i32 * 2 + (self.adj[bit] & us != 0) as i32;
            if val > best {
                if val > beta {
                    return val;
                }
                best = val;
            }
        }
        best
    }

    /// insertion_sort(): the searched part of the list, best score first
    /// (stable, so equal moves keep their order).
    fn sort(&mut self, l: u32) {
        let List { start, sorted, .. } = self.lists[l as usize];
        let part = &mut self.moves[start as usize..start as usize + sorted as usize];
        for i in 1..part.len() {
            let m = part[i];
            let mut j = i;
            while j > 0 && part[j - 1].val < m.val {
                part[j] = part[j - 1];
                j -= 1;
            }
            part[j] = m;
        }
    }

    fn alphabeta(&mut self, turn: u8, depth: u32, mut alpha: i32, beta: i32, list: &mut u32, clock: &Clock) -> i32 {
        if depth == 1 {
            self.leaves += 1;
            let here = self.eval(turn);
            if here + PRUNESIZE <= alpha {
                return here;
            }
            return here + self.best_gain(turn, beta - here);
        }
        if *list == NONE {
            *list = self.generate(turn);
        }
        let l = *list as usize;
        if self.lists[l].len == 0 {
            // no move: scored as final (2007: "not accurate, but faster")
            return self.eval(turn);
        }
        self.sort(*list);
        let List { start, len, .. } = self.lists[l];
        let mut best = -INF;
        for x in 0..len as usize {
            let i = start as usize + x;
            let m = self.moves[i];
            self.set(turn, m.us, m.them);
            self.mark();
            let mut child = m.child;
            let val = -self.alphabeta(3 - turn, depth - 1, -beta, -alpha, &mut child, clock);
            self.moves[i].val = val as i16;
            if self.avail {
                self.moves[i].child = child;
                self.marks.pop();
            } else {
                // out of memory: forget this subtree
                self.rewind();
                self.moves[i].child = NONE;
            }
            if clock.time_left() <= 0 {
                self.lists[l].sorted = x as u16 + 1;
                return best.max(val);
            }
            if val > best {
                best = val;
                if best >= beta {
                    // the moves after this one were not searched
                    self.lists[l].sorted = x as u16 + 1;
                    return best;
                }
                alpha = alpha.max(best);
            }
        }
        self.lists[l].sorted = len;
        best
    }

    /// compy2() in 2007: returns (from, to) as bits (from None for a clone), the
    /// depth reached and the score.
    pub fn search(&mut self, b: &Board, turn: u8, max_depth: u32, clock: &Clock, report: &mut Report) -> Found {
        self.setup(b);
        self.lists.clear();
        self.moves.clear();
        self.marks.clear();
        self.used = 0;
        self.avail = true;
        self.leaves = 0;
        let start = self.p;
        let mut root = self.generate(turn);
        let mut depth = 1;
        let mut val = 0;
        while clock.time_left() > 0 && depth <= max_depth {
            val = self.alphabeta(turn, depth, -INF, INF, &mut root, clock);
            report.iteration(depth, Some(val), self.leaves);
            depth += 1;
        }
        self.p = start;
        self.sort(root);
        let List { start: first, len, .. } = self.lists[root as usize];
        assert!(len > 0, "search called without a move");
        let best = self.moves[first as usize].us;
        let mut found = None;
        self.each_move(turn, |m, to, from| {
            if found.is_none() && m.us == best {
                found = Some((to, from));
            }
        });
        let (to, from) = found.unwrap();
        report.log(&format!(
            "Mike 2007, turn {turn}: {} vs {} depth {} time elapsed {} leaf searched {} val {val}",
            b.count(turn),
            b.count(3 - turn),
            depth - 1,
            clock.elapsed_cs(),
            self.leaves
        ));
        Found { to, from, depth: depth - 1, val }
    }

    /// Perft with this generator (passes count as moves), to test it.
    pub fn perft(&mut self, b: &Board, turn: u8, depth: u32) -> u64 {
        self.setup(b);
        self.perft_at(turn, depth)
    }

    fn perft_at(&mut self, turn: u8, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        let (us, them) = (self.us(turn), self.them(turn));
        if us == 0 || them == 0 {
            return 0;
        }
        let mut moves = Vec::new();
        self.each_move(turn, |m, _, _| moves.push(m));
        if moves.is_empty() {
            let mut any = false;
            self.each_move(3 - turn, |_, _, _| any = true);
            return if any { self.perft_at(3 - turn, depth - 1) } else { 0 };
        }
        if depth == 1 {
            return moves.len() as u64;
        }
        let mut total = 0;
        for m in moves {
            self.set(turn, m.us, m.them);
            total += self.perft_at(3 - turn, depth - 1);
            self.set(turn, us, them);
        }
        total
    }

    /// Bit number to (x, y).
    pub fn square(&self, bit: usize) -> (i32, i32) {
        ((bit % self.w) as i32, (bit / self.w) as i32)
    }
}

pub struct Found {
    pub to: usize,
    pub from: Option<usize>,
    pub depth: u32,
    pub val: i32,
}
