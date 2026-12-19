//! The UAI protocol (2007 uai.c): mike-engine runs it on stdin/stdout, the
//! Android game inside the app on a thread.
//!
//!   uai / isready / uainewgame / quit
//!   setoption name Engine value ...        (accepted and ignored: compy1 is gone)
//!   setoption name Memory value MB          (the memory pool, default 256)
//!   position startpos|fen FEN [moves m1 m2 ...]
//!   go [depth N] [movetime MS] [wtime MS btime MS winc MS binc MS movestogo N] [infinite]
//!   stop
//!   d                                       (show the board)
//!   perft N [maiid]                        (maiid: count with the search's own generator)
//!
//! As in the other UAI programs (libataxx, Autaxx, cuteataxx), x moves first
//! and is "black": its clock is btime/binc, o's is wtime/winc. After a
//! position command that fails there is no position: go answers
//! "bestmove 0000".

use crate::board::{Board, other};
use crate::maiid::Maiid;
use crate::search::{Limits, MAX_DEPTH, Report, best_move};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Receives the engine's output lines.
pub type Output = Arc<dyn Fn(&str) + Send + Sync>;

pub const NAME: &str = "Mike 2007 (SlimeWar 1.4, Rust port)";

struct Uai {
    board: Board,
    turn: u8,
    /// false after a position command that failed
    position_ok: bool,
    maiid: Option<Maiid>,
    running: Option<JoinHandle<Maiid>>,
    stop: Arc<AtomicBool>,
    infinite: Arc<AtomicBool>,
    out: Output,
}

impl Uai {
    fn say(&self, line: &str) {
        (self.out)(line);
    }

    /// Finish the search in progress (it answers with its best move).
    fn stop_search(&mut self) {
        if let Some(h) = self.running.take() {
            self.stop.store(true, Ordering::Relaxed);
            self.maiid = Some(h.join().expect("search thread"));
        }
    }

    fn setoption(&mut self, args: &[&str]) {
        let (Some(n), Some(v)) = (args.iter().position(|&a| a == "name"), args.iter().position(|&a| a == "value"))
        else {
            return self.say("info string error: setoption name <name> value <value>");
        };
        let name = args[n + 1..v].join(" ");
        let value = args[v + 1..].join(" ");
        match name.to_ascii_lowercase().as_str() {
            // the 2007 choice of compy1/compy2; there is one search now
            "engine" => {}
            "memory" => {
                let mb = value.parse::<u64>().unwrap_or(256).clamp(2, 65536);
                self.maiid.as_mut().unwrap().set_memory(mb);
            }
            _ => self.say(&format!("info string error: unknown option {name}")),
        }
    }

    fn position(&mut self, args: &[&str]) {
        self.position_ok = false;
        let moves_at = args.iter().position(|&a| a == "moves").unwrap_or(args.len());
        let start = match args.first() {
            Some(&"startpos") => Ok((Board::new(7, 7), 1)),
            Some(&"fen") => Board::from_fen(&args[1..moves_at].join(" ")),
            _ => Err("position startpos|fen <fen> [moves ...]".into()),
        };
        let (mut b, mut turn) = match start {
            Ok(s) => s,
            Err(e) => return self.say(&format!("info string error: {e}")),
        };
        for m in args.get(moves_at + 1..).unwrap_or(&[]) {
            match b.parse_move(m, turn) {
                Ok(Some((from, to))) => b.apply(turn, from, to),
                Ok(None) => {}
                Err(()) => return self.say(&format!("info string error: illegal move {m}")),
            }
            turn = other(turn);
        }
        self.board = b;
        self.turn = turn;
        self.position_ok = true;
    }

    fn go(&mut self, args: &[&str]) {
        let num = |key: &str| -> Option<i64> {
            args.iter().position(|&a| a == key).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok())
        };
        if !self.position_ok {
            self.say("info string error: no position (the last position command failed)");
            return self.say("bestmove 0000");
        }
        if self.board.w * self.board.h > 64 {
            self.say("info string error: Mike 2007 plays boards of up to 64 squares");
            return self.say("bestmove 0000");
        }
        let infinite = args.contains(&"infinite") || args.is_empty();
        let mut time_cs = 0;
        let (left, inc) = if self.turn == 1 { (num("btime"), num("binc")) } else { (num("wtime"), num("winc")) };
        if let Some(ms) = num("movetime") {
            time_cs = (ms / 10).max(1);
        } else if let Some(left) = left {
            let togo = num("movestogo").filter(|&n| n > 0).unwrap_or(30);
            let ms = (left / togo + inc.unwrap_or(0) / 2).min(left / 2);
            time_cs = (ms / 10).max(1);
        }
        let lim = Limits {
            max_depth: num("depth").map_or(MAX_DEPTH, |d| d.clamp(1, MAX_DEPTH as i64) as u32),
            time_cs: time_cs as u64,
        };
        self.stop.store(false, Ordering::Relaxed);
        self.infinite.store(infinite, Ordering::Relaxed);
        let (b, turn) = (self.board.clone(), self.turn);
        let mut maiid = self.maiid.take().unwrap();
        let (stop, wait, out) = (self.stop.clone(), self.infinite.clone(), self.out.clone());
        self.running = Some(std::thread::spawn(move || {
            let started = Instant::now();
            let ms = || started.elapsed().as_millis() as u64;
            let mut on_iteration = |depth: u32, val: Option<i32>, nodes: u64, _cs: u64| {
                out(&match val {
                    Some(v) => format!("info depth {depth} score cp {} nodes {nodes} time {}", v * 100, ms()),
                    None => format!("info depth {depth} nodes {nodes} time {}", ms()),
                });
            };
            let mut on_log = |line: &str| out(&format!("info string {line}"));
            let clock_cs = || ms() / 10;
            let mut report = Report { on_iteration: &mut on_iteration, on_log: &mut on_log, clock_cs: &clock_cs };
            let answer = best_move(&b, turn, &lim, &mut maiid, stop.clone(), &mut report);
            let mv = answer.map_or("0000".into(), |a| b.move_name(a.from, a.to));
            // in infinite mode the answer waits for "stop"
            while wait.load(Ordering::Relaxed) && !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(1));
            }
            out(&format!("bestmove {mv}"));
            maiid
        }));
    }

    fn perft(&mut self, args: &[&str]) {
        let depth = args.first().and_then(|d| d.parse().ok()).unwrap_or(1);
        let started = Instant::now();
        let n = if args.contains(&"maiid") {
            if self.board.w * self.board.h > 64 {
                return self.say("info string error: maiid needs a board of at most 64 squares");
            }
            self.maiid.as_mut().unwrap().perft(&self.board, self.turn, depth)
        } else {
            self.board.clone().perft(self.turn, depth)
        };
        self.say(&format!("perft {depth} {n} time {}", started.elapsed().as_millis()));
    }
}

/// Run the engine: read commands from `lines` until "quit" or the end, and
/// send everything it says to `out` (which a search thread also calls).
pub fn run(lines: impl Iterator<Item = String>, out: Output) {
    let mut u = Uai {
        board: Board::new(7, 7),
        turn: 1,
        position_ok: true,
        maiid: Some(Maiid::new(256)),
        running: None,
        stop: Arc::new(AtomicBool::new(false)),
        infinite: Arc::new(AtomicBool::new(false)),
        out,
    };
    for line in lines {
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some(&cmd) = words.first() else { continue };
        let args = &words[1..];
        match cmd {
            "uai" => {
                u.say(&format!("id name {NAME}"));
                u.say("id author Michael Levin");
                u.say("option name Memory type spin default 256 min 2 max 65536");
                u.say("uaiok");
            }
            "isready" => u.say("readyok"),
            "stop" => u.stop_search(),
            "quit" => break,
            _ => {
                // everything else changes the engine's state: finish any search first
                u.stop_search();
                match cmd {
                    "setoption" => u.setoption(args),
                    "uainewgame" => {}
                    "position" => u.position(args),
                    "go" => u.go(args),
                    "d" => {
                        let text = u.board.show(u.turn);
                        text.lines().for_each(|l| u.say(l));
                    }
                    "perft" => u.perft(args),
                    _ => u.say(&format!("info string error: unknown command {cmd}")),
                }
            }
        }
    }
    u.stop_search();
}
