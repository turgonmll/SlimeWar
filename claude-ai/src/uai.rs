//! The UAI protocol: claude-engine runs it on stdin/stdout, the Android
//! game inside the app on a thread.
//!
//!   uai / isready / uainewgame / quit
//!   setoption name Variant value net|levin|alpha|beta|basic|atlas|sprout|sprout-medium|sprout-hard
//!                                  (default net; choosing one resets the P_
//!                                  settings; atlas is the big-board AI in
//!                                  atlas.rs, sprout the easy opponent in
//!                                  sprout.rs, which answers at once; both play
//!                                  any size, the others up to 64 squares and
//!                                  hand bigger boards to atlas)
//!   setoption name SproutNotice|SproutReply|SproutDepth|SproutLines|SproutNoise value N
//!                                  (the habits of Variant sprout-custom, see
//!                                  sprout::Level::custom; default Medium's)
//!   setoption name Hash value MB
//!   setoption name EvalFile value PATH     (a network for the net variant)
//!   setoption name P_<name> value N        (search settings, for testing)
//!   position startpos|fen FEN [moves m1 m2 ...]
//!   go [depth N] [movetime MS] [nodes N] [wtime MS btime MS winc MS binc MS] [infinite]
//!   stop
//!   perft N
//!
//! As in the other UAI programs (libataxx, Autaxx, cuteataxx), x moves first
//! and is "black": its clock is btime/binc, o's is wtime/winc. After a
//! position command that fails there is no position: go answers
//! "bestmove 0000".

use crate::atlas;
use crate::board::{Fen, Geo, Pos, perft};
use crate::eval::Variant;
use crate::nnue::Network;
use crate::search::{Limits, Output, Params, Searcher};
use crate::sprout;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

pub const NAME: &str = concat!("Claude Ataxx ", env!("CARGO_PKG_VERSION"));

enum Board {
    Bits(Arc<Geo>, Pos),
    /// more than 64 squares
    Wide(Fen),
}

/// Who plays: the bitboard search (Claude Net and the other variants),
/// Atlas or Sprout.
enum Player {
    Search,
    Atlas,
    Sprout(sprout::Level, sprout::Rng),
}

struct Uai {
    board: Board,
    /// false after a position command that failed
    position_ok: bool,
    searcher: Option<Searcher>,
    player: Player,
    /// sprout-custom's settings: notice %, reply %, depth, lines, noise
    sprout_custom: [i32; 5],
    /// the square the last move of the position command went to
    last: Option<usize>,
    running: Option<JoinHandle<Searcher>>,
    stop: Arc<AtomicBool>,
    out: Output,
}

impl Uai {
    fn wait(&mut self) {
        if let Some(h) = self.running.take() {
            self.searcher = Some(h.join().expect("search thread"));
        }
    }

    fn searcher(&mut self) -> &mut Searcher {
        self.wait();
        self.searcher.as_mut().unwrap()
    }

    fn position(&mut self, args: &[&str]) -> Result<(), String> {
        let moves_at = args.iter().position(|&a| a == "moves").unwrap_or(args.len());
        let fen = match args.first() {
            Some(&"startpos") => Fen::startpos(),
            Some(&"fen") => Fen::parse(&args[1..moves_at].join(" "))?,
            _ => return Err("position needs startpos or fen".into()),
        };
        let moves = args.get(moves_at + 1..).unwrap_or(&[]);
        self.last = None;
        self.board = match fen.to_pos() {
            Some((g, mut p)) => {
                for m in moves {
                    let mv = p.parse_move(&g, m).filter(|&mv| p.is_legal(&g, mv));
                    let mv = mv.ok_or(format!("illegal move {m}"))?;
                    self.last = (!mv.is_pass()).then(|| mv.to());
                    p = p.play(&g, mv);
                }
                Board::Bits(Arc::new(g), p)
            }
            None => {
                let mut fen = fen;
                for m in moves {
                    let mut b = atlas::Board::new(&fen);
                    let me = fen.stm + 1;
                    if *m != "0000" {
                        let mv = b.moves(me).into_iter().find(|&mv| b.name(mv) == *m);
                        let mv = mv.ok_or(format!("illegal move {m}"))?;
                        b.play(mv, me);
                        self.last = Some(mv.to);
                    } else if b.has_moves(me) {
                        return Err("pass while there are moves".into());
                    }
                    fen = Fen { w: fen.w, h: fen.h, cells: b.cells, stm: 1 - fen.stm };
                }
                Board::Wide(fen)
            }
        };
        Ok(())
    }

    /// Atlas (atlas.rs), on a thread like the main search.
    fn go_atlas(&mut self, f: Fen, args: &[&str]) {
        let num = |key: &str| -> Option<u64> {
            args.iter().position(|&a| a == key).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok())
        };
        let (depth, mut movetime) = (num("depth").map_or(64, |d| d as u32), num("movetime"));
        let (time, inc) = if f.stm == 0 { (num("btime"), num("binc")) } else { (num("wtime"), num("winc")) };
        if let Some(t) = time {
            let plan = (t / 25 + inc.unwrap_or(0) * 3 / 4).min(t / 3).max(1);
            movetime = Some(movetime.map_or(plan, |m| m.min(plan)));
        }
        if args.contains(&"infinite") {
            movetime = None;
        }
        let s = self.searcher.take().unwrap();
        self.stop.store(false, Ordering::Relaxed);
        let (out, stop) = (self.out.clone(), self.stop.clone());
        self.running = Some(std::thread::spawn(move || {
            let a = atlas::best_move(&f, depth, movetime.map(Duration::from_millis), &stop);
            out(&format!("info depth {} score cp {}", a.depth, a.score));
            out(&format!("bestmove {}", a.name));
            s
        }));
    }

    fn go(&mut self, args: &[&str]) {
        let num = |key: &str| -> Option<u64> {
            args.iter().position(|&a| a == key).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok())
        };
        if !self.position_ok {
            (self.out)("info string error: no position (the last position command failed)");
            (self.out)("bestmove 0000");
            return;
        }
        let fen = match &self.board {
            Board::Wide(f) => f.clone_fen(),
            Board::Bits(g, p) => Fen::from_pos(g, p),
        };
        if let Player::Sprout(level, rng) = &mut self.player {
            let m = sprout::choose(&fen, self.last, *level, rng);
            (self.out)(&format!("bestmove {m}"));
            return;
        }
        let (g, p) = match &self.board {
            Board::Bits(g, p) if matches!(self.player, Player::Search) => (g.clone(), *p),
            Board::Wide(_) if matches!(self.player, Player::Search) => {
                (self.out)("info string Claude Net plays up to 64 squares: Atlas plays this board");
                return self.go_atlas(fen, args);
            }
            _ => return self.go_atlas(fen, args),
        };
        let infinite = args.contains(&"infinite");
        // a fixed time per move is used whole; with a clock, a move is
        // planned to take `plan`, no iteration starts after P_time percent of
        // it, and none goes on past twice the plan
        let mut movetime = num("movetime").map(Duration::from_millis);
        let mut soft = None;
        let (time, inc) = if p.stm == 0 { (num("btime"), num("binc")) } else { (num("wtime"), num("winc")) };
        if let Some(t) = time {
            let inc = inc.unwrap_or(0);
            let plan = (t / 25 + inc * 3 / 4).min(t / 3).max(1);
            let hard = Duration::from_millis((plan * 2).min(t / 3).max(1));
            let pct = self.searcher().params.time.clamp(1, 100) as u64;
            soft = Some(Duration::from_millis(plan * pct / 100));
            movetime = Some(movetime.map_or(hard, |m| m.min(hard)));
        }
        let depth = num("depth").map_or(100, |d| d as u32);
        if infinite {
            movetime = None;
            soft = None;
        }
        let limits = Limits { depth, movetime, soft, nodes: num("nodes") };
        let mut s = self.searcher.take().unwrap();
        self.stop.store(false, Ordering::Relaxed);
        let out = self.out.clone();
        self.running = Some(std::thread::spawn(move || {
            let r = s.search(&g, &p, &limits);
            out(&format!("bestmove {}", g.move_name(r.best)));
            s
        }));
    }
}

/// Run the engine: read commands from `lines` until "quit" or the end, and
/// send everything it says to `out` (which a search thread also calls).
pub fn run(lines: impl Iterator<Item = String>, out: Output) {
    let mut s = Searcher::new(64, Variant::Net);
    s.set_net(Arc::new(Network::built_in()));
    s.output = Some(out.clone());
    let stop = s.stop.clone();
    let (g, p) = Fen::startpos().to_pos().unwrap();
    let mut u = Uai {
        board: Board::Bits(Arc::new(g), p),
        position_ok: true,
        searcher: Some(s),
        player: Player::Search,
        sprout_custom: [70, 0, 3, 3, 80],
        last: None,
        running: None,
        stop,
        out: out.clone(),
    };
    let say = |text: String| out(&text);
    for line in lines {
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some(&cmd) = words.first() else { continue };
        let args = &words[1..];
        match cmd {
            "uai" => {
                say(format!("id name {NAME}"));
                say("id author Claude (Anthropic)".into());
                say("option name Hash type spin default 64 min 1 max 1024".into());
                let vars: Vec<String> = Variant::ALL.iter().map(|v| format!("var {}", v.name())).collect();
                say(format!(
                    "option name Variant type combo default net {} var atlas var sprout var sprout-medium var sprout-hard var sprout-custom",
                    vars.join(" ")
                ));
                say("option name EvalFile type string default <built-in>".into());
                for (name, default, max) in
                    [("Notice", 70, 100), ("Reply", 0, 100), ("Depth", 3, 5), ("Lines", 3, 6), ("Noise", 80, 500)]
                {
                    let min = if name == "Depth" || name == "Lines" { 1 } else { 0 };
                    say(format!("option name Sprout{name} type spin default {default} min {min} max {max}"));
                }
                let d = Params::default();
                for name in Params::NAMES {
                    say(format!("option name P_{name} type spin default {} min 0 max 100000", d.get(name).unwrap()));
                }
                say("uaiok".into());
            }
            "isready" => say("readyok".into()),
            "uainewgame" => u.searcher().clear(),
            "setoption" => {
                let name_at = args.iter().position(|&a| a == "name");
                let value_at = args.iter().position(|&a| a == "value");
                if let (Some(n), Some(v)) = (name_at, value_at) {
                    let name = args[n + 1..v].join(" ");
                    let value = args[v + 1..].join(" ");
                    match name.to_ascii_lowercase().as_str() {
                        "hash" => {
                            if let Ok(mb) = value.parse::<usize>() {
                                u.searcher().resize(mb.clamp(1, 1024));
                            }
                        }
                        "variant" if value.trim().eq_ignore_ascii_case("sprout-custom") => {
                            let [n, r, d, k, z] = u.sprout_custom;
                            u.player = Player::Sprout(sprout::Level::custom(n, r, d, k, z), sprout::Rng::from_time());
                        }
                        name @ ("sproutnotice" | "sproutreply" | "sproutdepth" | "sproutlines" | "sproutnoise") => {
                            let at = ["sproutnotice", "sproutreply", "sproutdepth", "sproutlines", "sproutnoise"]
                                .iter()
                                .position(|&n| n == name)
                                .unwrap();
                            match value.trim().parse() {
                                Ok(v) => u.sprout_custom[at] = v,
                                Err(_) => say(format!("info string bad value {value} for {name}")),
                            }
                        }
                        "variant" if sprout::Level::parse(&value).is_some() => {
                            let level = sprout::Level::parse(&value).unwrap();
                            u.player = Player::Sprout(level, sprout::Rng::from_time());
                        }
                        "variant" if value.trim().eq_ignore_ascii_case("atlas") => u.player = Player::Atlas,
                        "variant" => match Variant::parse(&value) {
                            Some(v) => {
                                u.player = Player::Search;
                                let s = u.searcher();
                                s.variant = v;
                                s.params = Params::for_variant(v);
                            }
                            None => say(format!("info string unknown variant {value}")),
                        },
                        "evalfile" => {
                            match std::fs::read(&value).map_err(|e| e.to_string()).and_then(|b| Network::load(&b)) {
                                Ok(n) => u.searcher().set_net(Arc::new(n)),
                                Err(e) => say(format!("info string cannot load {value}: {e}")),
                            }
                        }
                        n if n.starts_with("p_") => {
                            let ok = value.parse().is_ok_and(|v| u.searcher().params.set(&n[2..], v));
                            if !ok {
                                say(format!("info string bad setting {name} {value}"));
                            }
                        }
                        _ => say(format!("info string unknown option {name}")),
                    }
                }
            }
            "position" => {
                u.wait();
                u.position_ok = u.position(args).map_err(|e| say(format!("info string error: {e}"))).is_ok();
            }
            "go" => {
                u.wait();
                u.go(args);
            }
            "stop" => {
                u.stop.store(true, Ordering::Relaxed);
                u.wait();
            }
            "perft" => {
                u.wait();
                if let Board::Bits(g, p) = &u.board {
                    let d = args.first().and_then(|d| d.parse().ok()).unwrap_or(1);
                    say(format!("perft {d} {}", perft(g, p, d)));
                }
            }
            "quit" => break,
            _ => say(format!("info string unknown command {cmd}")),
        }
    }
    u.stop.store(true, Ordering::Relaxed);
    u.wait();
}
