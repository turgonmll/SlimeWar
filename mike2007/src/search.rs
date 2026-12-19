//! The search front end (2007 search.c): keeps the time and turns the
//! search's answer into a move. Boards of up to 64 squares (the 2007 compy1,
//! which played bigger ones, was dropped).

use crate::board::{Board, idx};
use crate::maiid::Maiid;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// The 2007 menu allowed depths up to 25.
pub const MAX_DEPTH: u32 = 25;

/// The time a search has (compy_timer in 2007, in centiseconds).
pub struct Clock {
    started: Instant,
    /// 0: no limit
    limit_cs: u64,
    stop: Arc<AtomicBool>,
}

impl Clock {
    pub fn new(limit_cs: u64, stop: Arc<AtomicBool>) -> Clock {
        Clock { started: Instant::now(), limit_cs, stop }
    }

    /// Centiseconds left; "stop" acts exactly like the time running out.
    pub fn time_left(&self) -> i64 {
        if self.stop.load(Ordering::Relaxed) {
            return 0;
        }
        if self.limit_cs == 0 {
            return i64::MAX / 2;
        }
        (self.limit_cs as i64 - self.elapsed_cs() as i64).max(0)
    }

    pub fn elapsed_cs(&self) -> u64 {
        self.started.elapsed().as_millis() as u64 / 10
    }
}

/// Where a search reports: after each iteration (depth, score, nodes) and
/// its log lines.
pub struct Report<'a> {
    pub on_iteration: &'a mut dyn FnMut(u32, Option<i32>, u64, u64),
    pub on_log: &'a mut dyn FnMut(&str),
    pub clock_cs: &'a dyn Fn() -> u64,
}

impl Report<'_> {
    pub fn iteration(&mut self, depth: u32, val: Option<i32>, nodes: u64) {
        let cs = (self.clock_cs)();
        (self.on_iteration)(depth, val, nodes, cs);
    }
    pub fn log(&mut self, line: &str) {
        (self.on_log)(line);
    }
}

pub struct Limits {
    pub max_depth: u32,
    /// 0: no limit
    pub time_cs: u64,
}

pub struct Answer {
    pub from: usize,
    pub to: usize,
    pub depth: u32,
}

/// search_bestmove(): None if the side to move has no move (it passes).
pub fn best_move(
    b: &Board,
    turn: u8,
    lim: &Limits,
    maiid: &mut Maiid,
    stop: Arc<AtomicBool>,
    report: &mut Report,
) -> Option<Answer> {
    if !b.has_moves(turn) {
        return None;
    }
    let max_depth = lim.max_depth.clamp(1, MAX_DEPTH);
    let clock = Clock::new(lim.time_cs, stop);
    let f = maiid.search(b, turn, max_depth, &clock, report);
    let at = |bit: usize| {
        let (x, y) = maiid.square(bit);
        idx(x, y)
    };
    let (to, from) = (at(f.to), f.from.map(at));
    // a clone is named by its target; any friendly neighbour will do
    let from = from.or_else(|| b.adjacent_friend(turn, to)).expect("clone without a neighbour");
    Some(Answer { from, to, depth: f.depth })
}
