//! Talking to the AI: runs an engine (mike-engine, claude-engine or any
//! UAI Ataxx engine) as a separate program and exchanges text lines with it
//! over pipes. A thread reads its answers so the window never waits for it.
//! With the builtin-ai feature (Android), the paths BUILT_IN and BUILT_IN_MIKE
//! instead run Claude's AI or Mike 2007 inside this program on a thread,
//! with the same text lines.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

/// The engine path that means Claude's AI built into this program.
pub const BUILT_IN: &str = "(built in)";
/// The same for Mike 2007, the 2007 AI ported to Rust.
pub const BUILT_IN_MIKE: &str = "(built in Mike 2007)";

enum Link {
    Process {
        child: Child,
        stdin: ChildStdin,
    },
    /// commands to the built-in engine's thread
    #[cfg_attr(not(feature = "builtin-ai"), allow(dead_code))]
    Thread(Sender<String>),
}

pub struct Engine {
    link: Link,
    lines: Receiver<String>,
    pub name: String,
}

pub enum Event {
    Line(String),
    /// The engine closed its output: it quit or crashed.
    Exited,
}

impl Engine {
    /// Start the engine. `wake` is called whenever it says something, so
    /// the window can react without polling.
    pub fn start(path: &Path, wake: impl Fn() + Send + Sync + 'static) -> Result<Engine, String> {
        #[cfg(feature = "builtin-ai")]
        if path == Path::new(BUILT_IN) {
            return Ok(Engine::built_in(claude_ataxx::uai::run, wake));
        }
        #[cfg(feature = "builtin-ai")]
        if path == Path::new(BUILT_IN_MIKE) {
            return Ok(Engine::built_in(mike2007::uai::run, wake));
        }
        let mut cmd = Command::new(path);
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            // no console window popping up next to the game
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn().map_err(|e| format!("Could not start the AI engine {}: {e}", path.display()))?;
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                // Windows engines end lines with \r\n
                if tx.send(line.trim_end().to_string()).is_err() {
                    return;
                }
                wake();
            }
            drop(tx);
            wake();
        });
        let mut e = Engine { link: Link::Process { child, stdin }, lines: rx, name: path.display().to_string() };
        e.send("uai");
        Ok(e)
    }

    /// A built-in AI on a thread of this program. It ends when its commands
    /// channel closes or it reads "quit"; its output channel then closes too.
    #[cfg(feature = "builtin-ai")]
    fn built_in(
        run: fn(std::sync::mpsc::IntoIter<String>, std::sync::Arc<dyn Fn(&str) + Send + Sync>),
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Engine {
        let (cmd_tx, cmd_rx) = channel::<String>();
        let (tx, rx) = channel();
        std::thread::Builder::new()
            .name("built-in AI".into())
            .spawn(move || {
                let out = move |line: &str| {
                    let _ = tx.send(line.to_string());
                    wake();
                };
                run(cmd_rx.into_iter(), std::sync::Arc::new(out));
            })
            .expect("AI thread");
        let mut e = Engine { link: Link::Thread(cmd_tx), lines: rx, name: BUILT_IN.into() };
        e.send("uai");
        e
    }

    pub fn send(&mut self, line: &str) {
        // a dead engine is noticed by the reader thread (Event::Exited)
        match &mut self.link {
            Link::Process { stdin, .. } => {
                let _ = writeln!(stdin, "{line}").and_then(|_| stdin.flush());
            }
            Link::Thread(tx) => {
                let _ = tx.send(line.to_string());
            }
        }
    }

    /// Next thing the engine said, if any.
    pub fn poll(&mut self) -> Option<Event> {
        match self.lines.try_recv() {
            Ok(line) => {
                if let Some(name) = line.strip_prefix("id name ") {
                    self.name = name.to_string();
                }
                Some(Event::Line(line))
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Event::Exited),
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.send("stop");
        self.send("quit");
        // a built-in engine's thread finishes on its own
        let Link::Process { child, .. } = &mut self.link else { return };
        let end = Instant::now() + Duration::from_millis(500);
        while Instant::now() < end {
            if let Ok(Some(_)) = child.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Where to look for an engine program (mike-engine, claude-engine) when
/// no option names it: next to this program, then on the PATH.
pub fn default_path(program: &str) -> PathBuf {
    let name = format!("{program}{}", std::env::consts::EXE_SUFFIX);
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        let p = dir.join(&name);
        if p.exists() {
            return p;
        }
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let p = dir.join(&name);
            if p.exists() {
                return p;
            }
        }
    }
    PathBuf::from(name)
}

/// What a finished `info` line tells us.
#[derive(Default, Clone, Copy)]
pub struct Info {
    pub depth: Option<u32>,
    pub score: Option<i32>,
}

pub fn parse_info(line: &str) -> Info {
    let words: Vec<&str> = line.split_whitespace().collect();
    let mut info = Info::default();
    for (i, w) in words.iter().enumerate() {
        match *w {
            "depth" => info.depth = words.get(i + 1).and_then(|v| v.parse().ok()),
            // centipawns; SlimeWar's own score is the slime difference
            "cp" => info.score = words.get(i + 1).and_then(|v| v.parse::<i32>().ok()).map(|v| v / 100),
            _ => {}
        }
    }
    info
}

/// The window's connection to the engine, without a window: start it, ask
/// for a move and poll for it the way the game loop does, stop a search,
/// fail cleanly on a missing engine, and leave no process behind.
/// Needs build/claude-engine (run `make` first); skipped if it is missing.
#[cfg(test)]
mod tests {
    use super::*;

    fn wait_for(e: &mut Engine, prefix: &str, secs: u64) -> Option<String> {
        let end = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < end {
            match e.poll() {
                Some(Event::Line(l)) if l.starts_with(prefix) => return Some(l),
                Some(Event::Line(_)) => {}
                Some(Event::Exited) => return None,
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        None
    }

    #[test]
    fn missing_engine() {
        let err = Engine::start(Path::new("/nonexistent/engine"), || {}).err().unwrap();
        assert!(err.contains("Could not start"), "{err}");
    }

    /// The protocol as the game uses it: name, a search, a stopped search.
    fn exercise(e: &mut Engine, name: &str) {
        assert!(wait_for(e, "uaiok", 5).is_some());
        assert!(e.name.contains(name), "engine name: {}", e.name);

        e.send("position fen x5o/7/7/7/7/7/o5x x 0 1");
        e.send("go depth 5 movetime 2000");
        let best = wait_for(e, "bestmove", 10).expect("no bestmove");
        assert!(best.split_whitespace().nth(1).is_some_and(|m| m.len() >= 2), "{best}");
        let info = parse_info("info depth 5 score cp 100 nodes 1817 time 0");
        assert_eq!((info.depth, info.score), (Some(5), Some(1)));

        // stop answers quickly
        e.send("go infinite");
        std::thread::sleep(Duration::from_millis(200));
        let t = Instant::now();
        e.send("stop");
        assert!(wait_for(e, "bestmove", 3).is_some(), "no bestmove after stop");
        assert!(t.elapsed() < Duration::from_millis(500), "stop took {:?}", t.elapsed());
    }

    #[cfg(feature = "builtin-ai")]
    #[test]
    fn talks_to_built_in_engine() {
        let mut e = Engine::start(Path::new(BUILT_IN), || {}).unwrap();
        exercise(&mut e, "Claude");
        let mut e = Engine::start(Path::new(BUILT_IN_MIKE), || {}).unwrap();
        exercise(&mut e, "Mike 2007");
    }

    #[test]
    fn talks_to_engine() {
        let path = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../build/claude-engine"));
        if !path.exists() {
            eprintln!("skipped: {} not built", path.display());
            return;
        }
        let mut e = Engine::start(path, || {}).unwrap();
        exercise(&mut e, "Claude");

        // dropping it ends the process
        let Link::Process { child, .. } = &e.link else { unreachable!() };
        let pid = child.id();
        drop(e);
        if cfg!(target_os = "linux") {
            assert!(!Path::new(&format!("/proc/{pid}")).exists(), "engine {pid} still running");
        }
    }
}
