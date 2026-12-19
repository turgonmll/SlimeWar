//! Alpha-beta search: iterative deepening with aspiration windows, principal
//! variation search, a transposition table, killer moves and a history
//! table for move order, late-move reductions and pruning, null-move and
//! reverse-futility pruning.
//!
//! Since 0.2.0, ideas from other Ataxx engines (Autaxx and Tiktaxx by kz04px,
//! MIT licence; only the ideas, written anew here): heavy late-move
//! reductions (Ataxx has 50-80 moves a position), skipping late moves that
//! capture nothing, no null move on a nearly full board, one ply more for the
//! last empty square. Standard techniques: a history table with penalties
//! and a gravity update, internal iterative reduction. The version history
//! is in claude-ai/CHANGES.md.
//!
//! 0.3.0 tries ideas seen in Moonbird (an Ataxx engine without a licence:
//! its code was only read for ideas, nothing of it is used here): futility
//! *reduction* by the static evaluation of each move's position, late-move
//! reductions shaped by the move number, a null move that depends on the
//! squares in reach, history tables per side, no killer moves, and predicting
//! an iteration's time from how fast the last ones grew.
//!
//! The pruning settings are in `Params` and can be changed over UAI
//! (`setoption name P_<name> value <n>`) to test them against each other.
//!
//! The settings `memory`, `futility`, `asp2` and `cutoff` (and `nmp` off) are
//! ideas from Michael Levin's 2007 SlimeWar AI and its thesis, used by the
//! Claude Levin variant: his memory-assisted internal iterative deepening
//! (MAIID, see `MemList`), futility pruning near
//! the leaves, aspiration windows around the score of two iterations ago
//! (scores swing between odd and even depths), and his move cutoff (no jumps
//! to squares a clone reaches) just before the leaves.

use crate::board::{Geo, Move, Pos};
use crate::eval::{Variant, evaluate};
use crate::nnue::Network;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const WIN: i32 = 30000;
const MAX_PLY: usize = 128;
/// Scores beyond this are won or lost games.
const WON: i32 = WIN - MAX_PLY as i32;

#[derive(Clone, Copy, Default)]
struct Entry {
    key: u64,
    mv: u16,
    score: i16,
    depth: i8,
    /// 0 empty, 1 exact, 2 lower bound, 3 upper bound
    flag: u8,
}

pub struct Limits {
    pub depth: u32,
    /// the search stops when this time is up (an unfinished iteration still
    /// counts if a new best move came out of it)
    pub movetime: Option<Duration>,
    /// no new iteration starts after this time (a game clock); with only
    /// `movetime`, iterations go on until it is up
    pub soft: Option<Duration>,
    pub nodes: Option<u64>,
}

pub struct Report {
    pub best: Move,
    pub score: i32,
    pub depth: u32,
    pub nodes: u64,
}

/// Search settings (0 turns a feature off).
#[derive(Clone, Debug)]
pub struct Params {
    /// first aspiration window, centipawns
    pub aspiration: i32,
    /// null-move pruning
    pub nmp: i32,
    /// reverse futility margin per depth, centipawns
    pub rfp: i32,
    /// late-move pruning: moves kept at depth d = lmp + d*d*lmp/2
    pub lmp: i32,
    /// late-move reductions, in hundredths of the log formula
    pub lmr: i32,
    /// with a game clock, no new iteration starts after this percentage of
    /// the time planned for the move (the hard limit is twice the plan)
    pub time: i32,
    /// megabytes for the move tree of memory-assisted internal iterative
    /// deepening (0 = off)
    pub memory: i32,
    /// futility margin per depth at depths 1 and 2, centipawns
    pub futility: i32,
    /// centre aspiration windows on the score of two iterations ago
    pub asp2: i32,
    /// move cutoff one ply before the leaves: 1 drops jumps to squares a
    /// clone reaches, 2 also jumps that take nothing
    pub cutoff: i32,
    /// history: 0 bonus for the cutoff move only, halving the table when an
    /// entry passes 400; 1 bonus for it and a penalty for the moves tried
    /// before it, kept within +-HIST_MAX by a gravity update
    pub hist: i32,
    /// internal iterative reduction: a node without a hash move at this depth
    /// or more is searched one ply shallower (0 = off)
    pub iir: i32,
    /// away from the main line, moves that capture nothing are skipped from
    /// this place in the move list on, once a capture has been searched
    /// (0 = off)
    pub quiet: i32,
    /// null-move pruning only while the board is less than this many percent
    /// full: on a nearly full board passing is no longer a fair test
    pub nmpfill: i32,
    /// futility reduction: a move whose position scores below alpha on the
    /// static evaluation is searched one ply shallower per this many
    /// centipawns it is short, and skipped when no depth is left (0 = off)
    pub fred: i32,
    /// futility reduction from this place in the move list on
    pub fredfrom: i32,
    /// late-move reductions shaped by move number: the depth left is
    /// depth * lmrh / (lmrh + n) for the n-th late move (0 = the log table)
    pub lmrh: i32,
    /// null move only when the side to move has at least this many empty
    /// squares within its reach (0 = no such condition)
    pub nmpmob: i32,
    /// null move only when the static evaluation is at least beta
    pub nmpeval: i32,
    /// separate history tables for the two sides
    pub hside: i32,
    /// killer moves in the move order
    pub killers: i32,
    /// no new iteration starts unless this percentage of its predicted time
    /// (the last iteration's time times the recent growth per iteration) fits
    /// before the time is up (0 = always start one)
    pub tbf: i32,
}

impl Default for Params {
    fn default() -> Params {
        Params {
            aspiration: 40,
            nmp: 1,
            rfp: 120,
            lmp: 6,
            lmr: 130,
            time: 60,
            memory: 0,
            futility: 0,
            asp2: 0,
            cutoff: 0,
            hist: 1,
            iir: 4,
            quiet: 20,
            nmpfill: 55,
            fred: 0,
            fredfrom: 3,
            lmrh: 0,
            nmpmob: 8,
            nmpeval: 0,
            hside: 0,
            killers: 1,
            tbf: 0,
        }
    }
}

impl Params {
    fn field(&mut self, name: &str) -> Option<&mut i32> {
        Some(match name {
            "aspiration" => &mut self.aspiration,
            "nmp" => &mut self.nmp,
            "rfp" => &mut self.rfp,
            "lmp" => &mut self.lmp,
            "lmr" => &mut self.lmr,
            "time" => &mut self.time,
            "memory" => &mut self.memory,
            "futility" => &mut self.futility,
            "asp2" => &mut self.asp2,
            "cutoff" => &mut self.cutoff,
            "hist" => &mut self.hist,
            "iir" => &mut self.iir,
            "quiet" => &mut self.quiet,
            "nmpfill" => &mut self.nmpfill,
            "fred" => &mut self.fred,
            "fredfrom" => &mut self.fredfrom,
            "lmrh" => &mut self.lmrh,
            "nmpmob" => &mut self.nmpmob,
            "nmpeval" => &mut self.nmpeval,
            "hside" => &mut self.hside,
            "killers" => &mut self.killers,
            "tbf" => &mut self.tbf,
            _ => return None,
        })
    }
    pub fn set(&mut self, name: &str, v: i32) -> bool {
        self.field(name).map(|f| *f = v).is_some()
    }
    pub fn get(&self, name: &str) -> Option<i32> {
        self.clone().field(name).copied()
    }
    pub const NAMES: [&'static str; 22] = [
        "aspiration",
        "nmp",
        "rfp",
        "lmp",
        "lmr",
        "time",
        "memory",
        "futility",
        "asp2",
        "cutoff",
        "hist",
        "iir",
        "quiet",
        "nmpfill",
        "fred",
        "fredfrom",
        "lmrh",
        "nmpmob",
        "nmpeval",
        "hside",
        "killers",
        "tbf",
    ];

    /// The settings each variant plays with.
    pub fn for_variant(v: Variant) -> Params {
        let mut p = Params::default();
        if v == Variant::Levin {
            p.memory = 64;
            p.futility = 300;
            p.asp2 = 1;
            p.nmp = 0;
            p.cutoff = 1;
        }
        p
    }
}

/// Receives the engine's output lines (UAI "info" and "bestmove").
pub type Output = Arc<dyn Fn(&str) + Send + Sync>;

pub struct Searcher {
    tt: Vec<Entry>,
    pub variant: Variant,
    pub params: Params,
    net: Option<Arc<Network>>,
    /// the network applies to this search's board (7x7, nothing blocked)
    use_net: bool,
    /// the network's hidden-layer sums for each ply (2 * hidden each),
    /// computed only when a position there is evaluated
    accs: Vec<i16>,
    acc_ok: [bool; MAX_PLY + 2],
    /// the move that led to each ply: (move, mover, captured pieces)
    acc_move: [(Move, u8, u64); MAX_PLY + 2],
    pub stop: Arc<AtomicBool>,
    killers: [[Move; 2]; MAX_PLY],
    history: Vec<i32>,
    lists: Vec<Vec<(i32, Move)>>,
    path: Vec<u64>,
    lmr_table: Vec<[u8; 64]>,
    nodes: u64,
    deadline: Option<Instant>,
    node_limit: Option<u64>,
    aborted: bool,
    root_best: Move,
    /// MAIID's move tree for this search (Params::memory); index 0 is the root
    tree: Vec<MemList>,
    tree_bytes: usize,
    /// where "info" lines go (None: nowhere, for self-play inside one process)
    pub output: Option<Output>,
}

impl Searcher {
    pub fn new(hash_mb: usize, variant: Variant) -> Searcher {
        let mut s = Searcher {
            tt: Vec::new(),
            variant,
            params: Params::for_variant(variant),
            net: None,
            use_net: false,
            accs: Vec::new(),
            acc_ok: [false; MAX_PLY + 2],
            acc_move: [(Move::NONE, 0, 0); MAX_PLY + 2],
            stop: Arc::new(AtomicBool::new(false)),
            killers: [[Move::NONE; 2]; MAX_PLY],
            history: vec![0; 2 * 64 * 128],
            lists: (0..MAX_PLY + 1).map(|_| Vec::with_capacity(256)).collect(),
            path: Vec::with_capacity(MAX_PLY + 1),
            lmr_table: Vec::new(),
            nodes: 0,
            deadline: None,
            node_limit: None,
            aborted: false,
            root_best: Move::NONE,
            tree: Vec::new(),
            tree_bytes: 0,
            output: Some(Arc::new(|line: &str| println!("{line}"))),
        };
        s.resize(hash_mb);
        s
    }

    pub fn set_net(&mut self, net: Arc<Network>) {
        self.net = Some(net);
    }

    #[inline]
    fn eval(&mut self, g: &Geo, p: &Pos, ply: usize) -> i32 {
        if !self.use_net {
            return evaluate(g, p, self.variant);
        }
        self.ensure_acc(ply);
        let Some(n) = self.net.as_deref() else { return 0 };
        let h = n.hidden;
        let acc = &self.accs[(2 * ply + p.stm as usize) * h..][..h];
        n.output(acc, (p.me | p.opp).count_ones()).clamp(-WON + 1, WON - 1)
    }

    /// Notes the move to `ply + 1`; its network sums follow when needed.
    #[inline]
    fn make_acc(&mut self, g: &Geo, p: &Pos, m: Move, ply: usize) {
        if self.use_net {
            let caps = if m.is_pass() { 0 } else { g.n1[m.to()] & p.opp };
            self.acc_move[ply + 1] = (m, p.stm, caps);
            self.acc_ok[ply + 1] = false;
        }
    }

    fn ensure_acc(&mut self, ply: usize) {
        if self.acc_ok[ply] {
            return;
        }
        self.ensure_acc(ply - 1);
        let Some(net) = self.net.as_deref() else { return };
        let w = 2 * net.hidden;
        let (a, b) = self.accs.split_at_mut(ply * w);
        let (parent, child) = (&a[(ply - 1) * w..], &mut b[..w]);
        let (m, mover, caps) = self.acc_move[ply];
        if m.is_pass() {
            child.copy_from_slice(parent);
        } else {
            net.update(parent, child, mover, m.to(), m.from(), caps);
        }
        self.acc_ok[ply] = true;
    }

    pub fn resize(&mut self, mb: usize) {
        let n = (mb.max(1) * 1024 * 1024 / std::mem::size_of::<Entry>()).next_power_of_two() / 2;
        self.tt = vec![Entry::default(); n.max(1024)];
    }

    pub fn clear(&mut self) {
        self.tt.iter_mut().for_each(|e| *e = Entry::default());
        self.history.iter_mut().for_each(|h| *h = 0);
    }

    fn tt_index(&self, key: u64) -> usize {
        (key as usize) & (self.tt.len() - 1)
    }

    pub fn search(&mut self, g: &Geo, root: &Pos, limits: &Limits) -> Report {
        let start = Instant::now();
        self.deadline = limits.movetime.map(|t| start + t);
        self.node_limit = limits.nodes;
        self.nodes = 0;
        self.aborted = false;
        self.killers = [[Move::NONE; 2]; MAX_PLY];
        self.history.iter_mut().for_each(|h| *h /= 8);
        self.path.clear();
        self.tree.clear();
        self.tree_bytes = 0;
        if self.params.memory > 0 {
            self.tree.push(MemList::default());
        }
        self.use_net =
            matches!(self.variant, Variant::Net | Variant::Levin) && g.w == 7 && g.h == 7 && g.all == (1u64 << 49) - 1;
        if let Some(net) = self.net.as_deref().filter(|_| self.use_net) {
            let w = 2 * net.hidden;
            self.accs.resize((MAX_PLY + 2) * w, 0);
            let (x, o) = if root.stm == 0 { (root.me, root.opp) } else { (root.opp, root.me) };
            net.refresh(x, o, &mut self.accs[..w]);
            self.acc_ok[0] = true;
        }
        let k = self.params.lmr as f64 / 100.0;
        let h = self.params.lmrh;
        self.lmr_table = (0..64)
            .map(|d| {
                let mut row = [0u8; 64];
                for (i, r) in row.iter_mut().enumerate() {
                    if h > 0 {
                        // move i (from 2 on) keeps depth*h/(h+i-1) of the depth
                        if i >= 2 {
                            let n = i as i32 - 1;
                            *r = (d - d * h / (h + n)).max(0) as u8;
                        }
                    } else if d > 0 && i > 0 {
                        *r = (k * (0.75 + (d as f64).ln() * (i as f64).ln() / 2.0)).max(0.0) as u8;
                    }
                }
                row
            })
            .collect();

        let mut moves = Vec::new();
        root.moves(g, &mut moves);
        if moves.is_empty() {
            return Report { best: Move::PASS, score: 0, depth: 0, nodes: 0 };
        }
        let mut best = Report { best: moves[0], score: 0, depth: 0, nodes: 0 };
        if moves.len() == 1 && limits.movetime.is_some() {
            return best;
        }
        let max_depth = limits.depth.clamp(1, MAX_PLY as u32 - 8);
        // scores of the last two iterations
        let (mut prev, mut prev2): (i32, i32) = (0, 0);
        // time each finished iteration took, and its growth over the one before
        let mut last_iter = Duration::ZERO;
        let mut growth: Vec<f64> = Vec::new();
        for depth in 1..=max_depth {
            let iter_start = Instant::now();
            self.root_best = Move::NONE;
            let mut window = self.params.aspiration;
            let centre = if self.params.asp2 > 0 && depth >= 5 { prev2 } else { prev };
            let (mut alpha, mut beta) = if depth >= 4 && window > 0 && centre.abs() < WON {
                (centre - window, centre + window)
            } else {
                (-WIN - 1, WIN + 1)
            };
            let score = loop {
                let root_mem = if self.tree.is_empty() { NO_MEM } else { 0 };
                let s = self.negamax(g, root, depth as i32, 0, alpha, beta, true, root_mem);
                if self.aborted {
                    break s;
                }
                if s <= alpha && alpha > -WIN - 1 {
                    alpha = (s - window).max(-WIN - 1);
                } else if s >= beta && beta < WIN + 1 {
                    beta = (s + window).min(WIN + 1);
                } else {
                    break s;
                }
                window *= 2;
            };
            if self.aborted {
                // a move that beat the previous best (searched first) is better
                if self.root_best != Move::NONE && depth > 1 && root.is_legal(g, self.root_best) {
                    best.best = self.root_best;
                }
                break;
            }
            prev2 = prev;
            prev = score;
            let m = if self.root_best != Move::NONE && root.is_legal(g, self.root_best) {
                self.root_best
            } else {
                self.tt_move(root).filter(|&m| root.is_legal(g, m)).unwrap_or(moves[0])
            };
            best = Report { best: m, score, depth, nodes: self.nodes };
            if let Some(out) = &self.output {
                let ms = start.elapsed().as_millis();
                out(&format!(
                    "info depth {depth} score cp {score} nodes {} time {ms} nps {} pv {}",
                    self.nodes,
                    self.nodes * 1000 / (ms as u64).max(1),
                    self.pv(g, root, m, depth as usize)
                ));
            }
            if score.abs() >= WON {
                break; // the game's result is known
            }
            if limits.soft.is_some_and(|t| start.elapsed() > t) {
                break; // the next iteration takes several times longer
            }
            let took = iter_start.elapsed();
            if depth >= 3 && last_iter > Duration::from_micros(200) {
                growth.push((took.as_secs_f64() / last_iter.as_secs_f64()).clamp(1.0, 20.0));
            }
            last_iter = took;
            if let (true, Some(t)) = (self.params.tbf > 0 && growth.len() >= 2, limits.movetime) {
                // the next iteration will probably take as much longer as the
                // last few did on average
                let recent = &growth[growth.len().saturating_sub(4)..];
                let factor = recent.iter().sum::<f64>() / recent.len() as f64;
                let next = took.mul_f64(factor * self.params.tbf as f64 / 100.0);
                if start.elapsed() + next > t {
                    break;
                }
            }
            if self.stop.load(Ordering::Relaxed) {
                break;
            }
        }
        best.nodes = self.nodes;
        best
    }

    fn tt_move(&self, p: &Pos) -> Option<Move> {
        let key = p.hash();
        let e = &self.tt[self.tt_index(key)];
        (e.key == key && e.flag != 0).then_some(Move(e.mv))
    }

    fn pv(&self, g: &Geo, root: &Pos, first: Move, max: usize) -> String {
        let mut out = vec![g.move_name(first)];
        let mut p = root.play(g, first);
        let mut seen = vec![root.hash()];
        while out.len() < max {
            let Some(m) = self.tt_move(&p) else { break };
            if !p.is_legal(g, m) || seen.contains(&p.hash()) {
                break;
            }
            seen.push(p.hash());
            out.push(g.move_name(m));
            p = p.play(g, m);
        }
        out.join(" ")
    }

    fn out_of_time(&mut self) -> bool {
        if self.nodes & 1023 == 0
            && (self.stop.load(Ordering::Relaxed)
                || self.deadline.is_some_and(|d| Instant::now() >= d)
                || self.node_limit.is_some_and(|n| self.nodes >= n))
        {
            self.aborted = true;
        }
        self.aborted
    }

    #[allow(clippy::too_many_arguments)]
    /// `mem` is this node's list in the MAIID move tree, or NO_MEM.
    fn negamax(
        &mut self,
        g: &Geo,
        p: &Pos,
        mut depth: i32,
        ply: usize,
        mut alpha: i32,
        beta: i32,
        null_ok: bool,
        mem: u32,
    ) -> i32 {
        self.nodes += 1;
        if self.out_of_time() {
            return 0;
        }
        if p.me == 0 {
            return -WIN + ply as i32;
        }
        if p.opp == 0 {
            return WIN - ply as i32;
        }
        let key = p.hash();
        // repetition inside the search: call it a draw
        if ply > 0 && self.path.iter().rev().skip(1).step_by(2).any(|&k| k == key) {
            return 0;
        }
        // the last empty square decides the game: look one ply further
        if p.empty(g).count_ones() == 1 {
            depth += 1;
        }
        if depth <= 0 || ply >= MAX_PLY - 2 {
            return self.eval(g, p, ply);
        }
        let pv_node = beta - alpha > 1;

        let idx = self.tt_index(key);
        let e = self.tt[idx];
        let mut tt_move = Move::NONE;
        if e.key == key && e.flag != 0 {
            tt_move = Move(e.mv);
            if e.depth as i32 >= depth && ply > 0 {
                let s = from_tt(e.score as i32, ply);
                match e.flag {
                    1 => return s,
                    2 if s >= beta => return s,
                    3 if s <= alpha => return s,
                    _ => {}
                }
            }
        }

        if !p.has_moves(g) {
            if !p.opp_has_moves(g) {
                // game over: whoever has more pieces wins
                let d = p.me.count_ones() as i32 - p.opp.count_ones() as i32;
                return d.signum() * (WIN - ply as i32);
            }
            self.path.push(key);
            self.make_acc(g, p, Move::PASS, ply);
            let s = -self.negamax(g, &p.play(g, Move::PASS), depth, ply + 1, -beta, -alpha, false, NO_MEM);
            self.path.pop();
            return s;
        }

        // pruning on the static evaluation, away from the main line
        if !pv_node && ply > 0 && beta.abs() < WON {
            let static_eval = self.eval(g, p, ply);
            let rfp = self.params.rfp;
            if rfp > 0 && depth <= 4 && static_eval - rfp * depth >= beta {
                return static_eval;
            }
            // futility: too far below alpha for a move or two to catch up
            let fut = self.params.futility;
            if fut > 0 && depth <= 2 && alpha.abs() < WON && static_eval + fut * depth <= alpha {
                return static_eval;
            }
            // null move: if passing still beats beta, a real move would too
            // passing is a fair test only while the side to move has squares
            // to go to: on a nearly full board, or with few squares in reach,
            // most real moves are worse than passing
            let fill = (p.me | p.opp).count_ones() as i32 * 100 / g.all.count_ones() as i32;
            let reach = || (g.within2(p.me) & p.empty(g)).count_ones() as i32;
            if self.params.nmp > 0
                && null_ok
                && depth >= 3
                && (self.params.nmpeval == 0 || static_eval >= beta)
                && fill < self.params.nmpfill
                && (self.params.nmpmob == 0 || reach() >= self.params.nmpmob)
                && p.opp_has_moves(g)
            {
                let r = 2 + depth / 4;
                self.path.push(key);
                self.make_acc(g, p, Move::PASS, ply);
                let s =
                    -self.negamax(g, &p.play(g, Move::PASS), depth - 1 - r, ply + 1, -beta, -beta + 1, false, NO_MEM);
                self.path.pop();
                if self.aborted {
                    return 0;
                }
                if s >= beta {
                    return if s >= WON { beta } else { s };
                }
            }
        }

        // internal iterative reduction: without a hash move the order is poor
        let depth =
            if self.params.iir > 0 && tt_move == Move::NONE && depth >= self.params.iir { depth - 1 } else { depth };

        // moves with their order: hash move, killers, then captures and clones
        let mut list = std::mem::take(&mut self.lists[ply]);
        list.clear();
        let empty = p.empty(g);
        let killers = if self.params.killers > 0 { self.killers[ply] } else { [Move::NONE; 2] };
        let side = if self.params.hside > 0 { p.stm as usize } else { 0 };
        let hist_div = if self.params.hist > 0 { HIST_MAX / 1024 } else { 1 };
        let score_move = |m: Move, hist: &[i32]| -> i32 {
            if m == tt_move {
                1 << 30
            } else if m == killers[0] {
                1 << 29
            } else if m == killers[1] {
                (1 << 29) - 1
            } else {
                let to = m.to();
                let caps = (g.n1[to] & p.opp).count_ones() as i32;
                let mut s = caps * 1000 + hist[hist_index(m, side)] / hist_div;
                match m.from() {
                    None => s += 600,
                    // a jump leaves a hole next to our own pieces
                    Some(f) => s -= 300 * (g.n1[f] & p.me).count_ones() as i32,
                }
                s
            }
        };
        let stored = mem != NO_MEM && self.tree[mem as usize].generated;
        if stored {
            // MAIID: this node's moves are kept from the previous iteration;
            // the ones searched then are sorted by the scores they got
            let l = &mut self.tree[mem as usize];
            let n = l.sort_num as usize;
            l.moves[..n].sort_by_key(|e| std::cmp::Reverse(e.score));
            for (idx, e) in l.moves.iter().enumerate() {
                list.push((MEM_ORDER - idx as i32, e.mv));
            }
        }
        let mut c = if stored { 0 } else { g.spread1(p.me) & empty };
        while c != 0 {
            let m = Move::clone_to(c.trailing_zeros() as usize);
            c &= c - 1;
            list.push((score_move(m, &self.history), m));
        }
        // move cutoff just before the leaves
        let mut jump_to = empty;
        if depth == 1 && !pv_node && self.params.cutoff > 0 {
            jump_to &= !g.spread1(p.me);
            if self.params.cutoff > 1 {
                jump_to &= g.spread1(p.opp);
            }
        }
        let mut b = if stored { 0 } else { p.me };
        while b != 0 {
            let f = b.trailing_zeros() as usize;
            b &= b - 1;
            let mut t = g.n2[f] & jump_to;
            while t != 0 {
                let m = Move::jump(f, t.trailing_zeros() as usize);
                t &= t - 1;
                list.push((score_move(m, &self.history), m));
            }
        }

        if mem != NO_MEM && !stored {
            // first visit: keep the moves, in this order, for later iterations
            list.sort_by_key(|e| std::cmp::Reverse(e.0));
            let l = &mut self.tree[mem as usize];
            l.moves = list.iter().map(|&(_, mv)| MemMove { mv, score: 0, child: NO_MEM }).collect();
            l.generated = true;
            l.sort_num = 0;
            self.tree_bytes += l.moves.len() * std::mem::size_of::<MemMove>() + std::mem::size_of::<MemList>();
            for (idx, e) in list.iter_mut().enumerate() {
                e.0 = MEM_ORDER - idx as i32;
            }
        }
        let tree_full = self.tree_bytes >= self.params.memory.max(0) as usize * 1024 * 1024;

        self.path.push(key);
        let orig_alpha = alpha;
        let mut best = -WIN - 1;
        let mut best_move = Move::NONE;
        let mut tried = list.len();
        let mut searched_capture = false;
        let quiet_from =
            if self.params.quiet > 0 && !pv_node && ply > 0 { self.params.quiet as usize } else { usize::MAX };
        let fred = self.params.fred;
        let fred_from = self.params.fredfrom.max(1) as usize;
        let lmp_keep = if self.params.lmp > 0 && !pv_node && depth <= 4 {
            (self.params.lmp + depth * depth * self.params.lmp / 2) as usize
        } else {
            usize::MAX
        };
        for i in 0..list.len() {
            // the best-ordered move left (most nodes need only the first few)
            let j = (i..list.len()).max_by_key(|&j| list[j].0).unwrap();
            list.swap(i, j);
            let (order, m) = list[i];
            let special = order >= (1 << 29) - 1;
            if i >= lmp_keep && best > -WON && !special {
                tried = i;
                break;
            }
            let captures = g.n1[m.to()] & p.opp != 0;
            if i >= quiet_from && !captures && searched_capture && best > -WON && !special {
                continue;
            }
            let child = p.play(g, m);
            self.make_acc(g, p, m, ply);
            // futility reduction: a move whose position the evaluation puts
            // well below alpha gets less depth; with none left it is skipped
            let mut fr = 0;
            if fred > 0 && ply > 0 && i >= fred_from && !special && best > -WON && alpha.abs() < WON {
                let child_eval = -self.eval(g, &child, ply + 1);
                if child_eval < alpha {
                    fr = (alpha - child_eval) / fred;
                    if fr > 0 && depth - 1 - fr <= 0 {
                        continue;
                    }
                }
            }
            searched_capture |= captures;
            // the child's list in the move tree (made here, filled by the child)
            let at = (MEM_ORDER - order) as usize;
            let mut cm = NO_MEM;
            if mem != NO_MEM && depth > 2 {
                cm = self.tree[mem as usize].moves[at].child;
                if cm == NO_MEM && !tree_full {
                    cm = self.tree.len() as u32;
                    self.tree.push(MemList::default());
                    self.tree[mem as usize].moves[at].child = cm;
                }
            }
            let mut s;
            if i == 0 {
                s = -self.negamax(g, &child, depth - 1, ply + 1, -beta, -alpha, true, cm);
            } else {
                // late, poorly ordered moves get a reduced search first
                let mut r = 0;
                if depth >= 3 && i >= 2 && !special {
                    r = self.lmr_table[(depth - fr).min(63) as usize][i.min(63)] as i32;
                    if pv_node {
                        r -= 1;
                    }
                }
                r = (r + fr).clamp(0, (depth - 2).max(0));
                s = -self.negamax(g, &child, depth - 1 - r, ply + 1, -alpha - 1, -alpha, true, cm);
                if s > alpha && r > 0 {
                    s = -self.negamax(g, &child, depth - 1, ply + 1, -alpha - 1, -alpha, true, cm);
                }
                if s > alpha && s < beta {
                    s = -self.negamax(g, &child, depth - 1, ply + 1, -beta, -alpha, true, cm);
                }
            }
            if self.aborted {
                self.path.pop();
                self.lists[ply] = list;
                return 0;
            }
            if mem != NO_MEM {
                self.tree[mem as usize].moves[at].score = s;
            }
            if s > best {
                best = s;
                best_move = m;
                if s > alpha {
                    alpha = s;
                    if ply == 0 {
                        self.root_best = m;
                    }
                    if s >= beta {
                        if !special {
                            self.killers[ply][1] = self.killers[ply][0];
                            self.killers[ply][0] = m;
                        }
                        if self.params.hist > 0 {
                            let bonus = (depth * depth * 16).min(HIST_MAX / 4);
                            hist_update(&mut self.history[hist_index(m, side)], bonus);
                            // the moves tried before it did not cut off
                            for &(o, q) in &list[..i] {
                                if o < (1 << 29) - 1 {
                                    hist_update(&mut self.history[hist_index(q, side)], -bonus);
                                }
                            }
                        } else {
                            let h = &mut self.history[hist_index(m, side)];
                            *h += depth * depth;
                            if *h > 400 {
                                self.history.iter_mut().for_each(|h| *h /= 2);
                            }
                        }
                        tried = i + 1;
                        break;
                    }
                }
            }
        }
        self.path.pop();
        self.lists[ply] = list;
        if mem != NO_MEM {
            // next time sort only the moves searched now; after a cutoff the
            // rest keep their places (Levin's sort_num)
            self.tree[mem as usize].sort_num = tried as u16;
        }

        let flag = if best >= beta {
            2
        } else if best > orig_alpha {
            1
        } else {
            3
        };
        let slot = &mut self.tt[idx];
        if slot.key != key || depth as i8 >= slot.depth || flag == 1 {
            *slot = Entry { key, mv: best_move.0, score: to_tt(best, ply) as i16, depth: depth as i8, flag };
        }
        best
    }
}

/// No list in the move tree.
const NO_MEM: u32 = u32::MAX;
/// Order value of the first move of a kept list (the others count down).
const MEM_ORDER: i32 = 1 << 28;

/// One move in MAIID's move tree: its score in the last search of its node
/// and the list of the position after it.
#[derive(Clone, Copy)]
struct MemMove {
    mv: Move,
    score: i32,
    child: u32,
}

/// A node's moves kept between iterations of one search, as in Michael
/// Levin's memory-assisted internal iterative deepening: the moves are
/// generated once, then each iteration sorts the ones searched last time by
/// the score they got, so the previous iteration orders the moves at every
/// level of the tree that fits in memory.
#[derive(Default)]
struct MemList {
    moves: Vec<MemMove>,
    /// how many moves at the front were searched last time
    sort_num: u16,
    generated: bool,
}

/// Bound of history values with Params::hist = 1.
const HIST_MAX: i32 = 16384;

/// Moves a history value towards +-HIST_MAX by `bonus`, less the closer it is.
fn hist_update(h: &mut i32, bonus: i32) {
    *h += bonus - *h * bonus.abs() / HIST_MAX;
}

/// History index: side (0 when both share a table), target, origin (127 for
/// a clone).
fn hist_index(m: Move, side: usize) -> usize {
    (side << 13) | (m.to() << 7) | (m.0 >> 7) as usize
}

/// Win scores are stored relative to the node, not the root.
fn to_tt(s: i32, ply: usize) -> i32 {
    if s >= WON {
        s + ply as i32
    } else if s <= -WON {
        s - ply as i32
    } else {
        s
    }
}

fn from_tt(s: i32, ply: usize) -> i32 {
    if s >= WON {
        s - ply as i32
    } else if s <= -WON {
        s + ply as i32
    } else {
        s
    }
}
