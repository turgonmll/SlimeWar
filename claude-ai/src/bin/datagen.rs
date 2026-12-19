//! claude-datagen: self-play games on 7x7 to train the evaluation network.
//! Each game starts with a few random moves; then the engine plays itself
//! with a fixed number of nodes per move. Every position after the opening
//! is written with the search score and the game's result.
//!
//!   claude-datagen OUT GAMES [nodes 20000] [threads 2] [variant alpha] [seed 1] [net file]
//!
//! OUT gets records appended (see `claude_ataxx::data`).

use claude_ataxx::board::{Fen, Move};
use claude_ataxx::data::Record;
use claude_ataxx::eval::Variant;
use claude_ataxx::nnue::Network;
use claude_ataxx::search::{Limits, Searcher, WIN};
use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: claude-datagen OUT GAMES [nodes] [threads] [variant] [seed] [net]");
        std::process::exit(2);
    }
    let out = args[0].clone();
    let games: usize = args[1].parse().expect("games");
    let nodes: u64 = args.get(2).map_or(20000, |s| s.parse().expect("nodes"));
    let threads: usize = args.get(3).map_or(2, |s| s.parse().expect("threads"));
    let variant = Variant::parse(args.get(4).map_or("alpha", |s| s)).expect("variant");
    let seed: u64 = args.get(5).map_or(1, |s| s.parse().expect("seed"));
    let net = args.get(6).map(|f| Arc::new(Network::load(&std::fs::read(f).expect("net file")).expect("net")));
    let file = std::fs::OpenOptions::new().create(true).append(true).open(&out).expect("output file");
    let writer = Arc::new(Mutex::new(std::io::BufWriter::new(file)));
    let next = Arc::new(AtomicUsize::new(0));
    let positions = Arc::new(AtomicUsize::new(0));
    let start = Instant::now();
    let handles: Vec<_> = (0..threads)
        .map(|_| {
            let (writer, next, positions, net) = (writer.clone(), next.clone(), positions.clone(), net.clone());
            std::thread::spawn(move || {
                let (g, start_pos) = Fen::startpos().to_pos().unwrap();
                let mut s = Searcher::new(16, variant);
                if let Some(n) = net {
                    s.set_net(n);
                }
                s.output = None;
                let mut v = Vec::new();
                loop {
                    let n = next.fetch_add(1, Ordering::Relaxed);
                    if n >= games {
                        break;
                    }
                    let mut rng = Rng((seed << 32 ^ n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
                    let mut p = start_pos;
                    let random_plies = 4 + rng.next() % 5;
                    let mut ok = true;
                    for _ in 0..random_plies {
                        p.moves(&g, &mut v);
                        if v.is_empty() {
                            ok = false;
                            break;
                        }
                        p = p.play(&g, v[(rng.next() % v.len() as u64) as usize]);
                    }
                    if !ok || p.game_over(&g) {
                        continue;
                    }
                    s.clear();
                    let mut recs: Vec<Record> = Vec::new();
                    let mut seen: HashMap<(u64, u64, u8), u32> = HashMap::new();
                    let mut draw = false;
                    for _ in 0..400 {
                        if p.game_over(&g) {
                            break;
                        }
                        let c = seen.entry((p.me, p.opp, p.stm)).or_insert(0);
                        *c += 1;
                        if *c >= 3 {
                            draw = true;
                            break;
                        }
                        if !p.has_moves(&g) {
                            p = p.play(&g, Move::PASS);
                            continue;
                        }
                        let r =
                            s.search(&g, &p, &Limits { depth: 100, movetime: None, soft: None, nodes: Some(nodes) });
                        let score = r.score.clamp(-(WIN - 1000), WIN - 1000);
                        let (x, o) = if p.stm == 0 { (p.me, p.opp) } else { (p.opp, p.me) };
                        recs.push(Record { x, o, stm: p.stm, result: 0, score: score.clamp(-32000, 32000) as i16 });
                        p = p.play(&g, r.best);
                    }
                    let (x, o) = if p.stm == 0 { (p.me, p.opp) } else { (p.opp, p.me) };
                    let result = if draw { 0 } else { (x.count_ones() as i32 - o.count_ones() as i32).signum() as i8 };
                    recs.iter_mut().for_each(|r| r.result = result);
                    let mut w = writer.lock().unwrap();
                    for r in &recs {
                        w.write_all(&r.to_bytes()).unwrap();
                    }
                    let total = positions.fetch_add(recs.len(), Ordering::Relaxed) + recs.len();
                    if (n + 1) % 100 == 0 {
                        w.flush().unwrap();
                        eprintln!("{} games, {total} positions, {:.0} s", n + 1, start.elapsed().as_secs_f64());
                    }
                }
            })
        })
        .collect();
    handles.into_iter().for_each(|h| h.join().unwrap());
    writer.lock().unwrap().flush().unwrap();
    eprintln!("done: {} positions", positions.load(Ordering::Relaxed));
}
