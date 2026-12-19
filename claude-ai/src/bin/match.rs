//! claude-match: plays two UAI Ataxx engines against each other on 7x7 and
//! prints the score. Each opening (a few random moves from the start) is
//! played twice, with colours swapped.
//!
//!   claude-match [options] ENGINE_A ENGINE_B
//!
//! ENGINE is a variant of claude-engine (e.g. `alpha`, run from the folder
//! this program is in) or the path of any UAI engine, optionally followed by
//! `:Option=value,Option=value` (e.g. `old/claude-engine:Variant=alpha`).
//!
//!   -g N    games (default 100)
//!   -n N    nodes per move      \
//!   -t MS   milliseconds a move  > one of them (default -n 100000)
//!   -d N    depth per move      /
//!   -j N    games at once (default 2)
//!   -p N    random opening moves (default 4)
//!   -s N    opening seed (default 1)
//!   -v      print every game's moves

use claude_ataxx::board::{Fen, Geo, Move};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[derive(Clone)]
struct Spec {
    name: String,
    path: String,
    options: Vec<(String, String)>,
}

impl Spec {
    fn parse(s: &str) -> Spec {
        let (path, opts) = s.split_once(':').unwrap_or((s, ""));
        let mut options: Vec<(String, String)> = opts
            .split(',')
            .filter(|o| !o.is_empty())
            .map(|o| {
                let (k, v) = o.split_once('=').expect("engine option must be Name=value");
                (k.to_string(), v.to_string())
            })
            .collect();
        let path = if path.contains('/') {
            path.to_string()
        } else {
            // a variant of the claude-engine next to this program
            options.insert(0, ("Variant".into(), path.into()));
            let me = std::env::current_exe().expect("own path");
            me.with_file_name("claude-engine").to_string_lossy().into_owned()
        };
        Spec { name: s.to_string(), path, options }
    }
}

struct Engine {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Engine {
    fn start(spec: &Spec) -> Engine {
        let mut child = Command::new(&spec.path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("cannot start {}: {e}", spec.path));
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut e = Engine { child, stdin, stdout };
        e.send("uai");
        e.wait_for("uaiok");
        for (k, v) in &spec.options {
            e.send(&format!("setoption name {k} value {v}"));
        }
        e.send("isready");
        e.wait_for("readyok");
        e
    }

    fn send(&mut self, line: &str) {
        writeln!(self.stdin, "{line}").and_then(|_| self.stdin.flush()).expect("engine input");
    }

    /// Reads lines until one starts with `word`; returns that line.
    fn wait_for(&mut self, word: &str) -> String {
        let mut line = String::new();
        loop {
            line.clear();
            if self.stdout.read_line(&mut line).expect("engine output") == 0 {
                panic!("engine quit while waiting for {word}");
            }
            if line.split_whitespace().next() == Some(word) {
                return line.trim().to_string();
            }
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = writeln!(self.stdin, "quit");
        let _ = self.stdin.flush();
        let _ = self.child.wait();
    }
}

fn opening(g: &Geo, seed: u64, plies: usize) -> Vec<Move> {
    let (_, mut p) = Fen::startpos().to_pos().unwrap();
    let mut rng = Rng::new(seed);
    let mut v = Vec::new();
    let mut out = Vec::new();
    for _ in 0..plies {
        p.moves(g, &mut v);
        if v.is_empty() {
            break;
        }
        let m = v[(rng.next() % v.len() as u64) as usize];
        out.push(m);
        p = p.play(g, m);
    }
    out
}

/// Plays one game; `engines[0]` is x (moves first). Returns +1 if x wins,
/// -1 if o wins, 0 for a draw, and the moves.
fn play(g: &Geo, start: &[Move], engines: &mut [&mut Engine; 2], go: &str) -> (i32, Vec<String>, &'static str) {
    let (_, mut p) = Fen::startpos().to_pos().unwrap();
    let mut names = Vec::new();
    let mut seen: HashMap<(u64, u64, u8), u32> = HashMap::new();
    for e in engines.iter_mut() {
        e.send("uainewgame");
    }
    let mut ply = 0;
    loop {
        if p.game_over(g) {
            break;
        }
        let count = seen.entry((p.me, p.opp, p.stm)).or_insert(0);
        *count += 1;
        if *count >= 3 {
            return (0, names, "repetition");
        }
        if ply >= 1000 {
            break;
        }
        let m = if ply < start.len() {
            start[ply]
        } else {
            let e = &mut engines[p.stm as usize];
            e.send(&format!("position startpos moves {}", names.join(" ")));
            e.send(go);
            let line = e.wait_for("bestmove");
            let text = line.split_whitespace().nth(1).unwrap_or("");
            match p.parse_move(g, text).filter(|&m| p.is_legal(g, m)) {
                Some(m) => m,
                None => {
                    eprintln!("illegal move {text} after {}", names.join(" "));
                    return (if p.stm == 0 { -1 } else { 1 }, names, "illegal move");
                }
            }
        };
        names.push(g.move_name(m));
        p = p.play(g, m);
        ply += 1;
    }
    let (x, o) = if p.stm == 0 { (p.me, p.opp) } else { (p.opp, p.me) };
    ((x.count_ones() as i32 - o.count_ones() as i32).signum(), names, "end")
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut flag = |f: &str| -> Option<String> {
        let i = args.iter().position(|a| a == f)?;
        args.remove(i);
        Some(if f == "-v" { String::new() } else { args.remove(i) })
    };
    let num = |v: Option<String>, d: u64| v.map_or(d, |s| s.parse().expect("number"));
    let verbose = flag("-v").is_some();
    let games = num(flag("-g"), 100) as usize;
    let threads = num(flag("-j"), 2) as usize;
    let plies = num(flag("-p"), 4) as usize;
    let seed = num(flag("-s"), 1);
    let go = match (flag("-t"), flag("-d"), flag("-n")) {
        (Some(t), _, _) => format!("go movetime {t}"),
        (_, Some(d), _) => format!("go depth {d}"),
        (_, _, n) => format!("go nodes {}", n.unwrap_or("100000".into())),
    };
    if args.len() != 2 {
        eprintln!("usage: claude-match [-g games] [-n nodes | -t ms | -d depth] [-j threads] [-p plies] A B");
        std::process::exit(2);
    }
    let (a, b) = (Spec::parse(&args[0]), Spec::parse(&args[1]));
    let next = Arc::new(AtomicUsize::new(0));
    let score = Arc::new(Mutex::new([0u32; 3])); // A wins, draws, B wins
    let handles: Vec<_> = (0..threads)
        .map(|_| {
            let (next, score, a, b, go) = (next.clone(), score.clone(), a.clone(), b.clone(), go.clone());
            std::thread::spawn(move || {
                let (g, _) = Fen::startpos().to_pos().unwrap();
                let mut ea = Engine::start(&a);
                let mut eb = Engine::start(&b);
                loop {
                    let n = next.fetch_add(1, Ordering::Relaxed);
                    if n >= games {
                        break;
                    }
                    let start = opening(&g, seed * 1_000_003 + (n / 2) as u64, plies);
                    let a_is_x = n % 2 == 0;
                    let (r, moves, why) = if a_is_x {
                        play(&g, &start, &mut [&mut ea, &mut eb], &go)
                    } else {
                        play(&g, &start, &mut [&mut eb, &mut ea], &go)
                    };
                    let a_result = if a_is_x { r } else { -r };
                    let k = (1 - a_result) as usize;
                    let mut sc = score.lock().unwrap();
                    sc[k] += 1;
                    let [w, d, l] = *sc;
                    eprintln!(
                        "game {:>4}: {} ({}) {} {}  [{w}-{d}-{l}]{}",
                        n + 1,
                        a.name,
                        if a_is_x { "x" } else { "o" },
                        ["won", "drew", "lost"][k],
                        b.name,
                        if why == "end" { String::new() } else { format!(" ({why})") }
                    );
                    if verbose {
                        eprintln!("  {}", moves.join(" "));
                    }
                }
            })
        })
        .collect();
    handles.into_iter().for_each(|h| h.join().unwrap());
    let [w, d, l] = *score.lock().unwrap();
    let n = (w + d + l) as f64;
    let mu = (w as f64 + d as f64 / 2.0) / n;
    let var = (w as f64 * (1.0 - mu).powi(2) + d as f64 * (0.5 - mu).powi(2) + l as f64 * mu.powi(2)) / n;
    let se = (var / n).sqrt();
    let elo = |p: f64| if p <= 0.0 || p >= 1.0 { f64::NAN } else { -400.0 * (1.0 / p - 1.0).log10() };
    println!(
        "{} vs {} ({go}): +{w} ={d} -{l} of {n}, score {:.1}%, {:+.0} Elo (95%: {:+.0} to {:+.0})",
        a.name,
        b.name,
        mu * 100.0,
        elo(mu),
        elo(mu - 1.96 * se),
        elo(mu + 1.96 * se)
    );
}
