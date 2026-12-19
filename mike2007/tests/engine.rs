//! Mike 2007's rules, move generators and search front end.

use mike2007::board::Board;
use mike2007::maiid::Maiid;
use mike2007::search::{Limits, Report, best_move};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

fn board(fen: &str) -> (Board, u8) {
    Board::from_fen(fen).unwrap()
}

/// The published Ataxx move counts, with both generators.
#[test]
fn startpos_perft() {
    let (mut b, turn) = board("x5o/7/7/7/7/7/o5x x");
    let mut c2 = Maiid::new(16);
    for (depth, want) in [(1, 16), (2, 256), (3, 6460), (4, 155888)] {
        assert_eq!(b.perft(turn, depth), want, "rules, depth {depth}");
        assert_eq!(c2.perft(&b, turn, depth), want, "maiid, depth {depth}");
    }
}

/// The search's own generator agrees with the rules on other boards, including the
/// narrow ones where the 2007 version wrapped jumps around row ends.
#[test]
fn generators_agree() {
    let mut c2 = Maiid::new(16);
    for fen in [
        "xo/ox x",
        "x1o/3/o1x x",
        "x2o/4/4/o2x x",
        "x1o/3/3/3/3/3/o1x o",
        "x2o/4/2x1/4/4/o2x x",
        "x3o/5/5/5/o3x x",
        "x4o/6/6/6/6/o4x x",
        "x6o/8/8/8/8/8/8/o6x x",
        "1x5/1xx4/xx2o1o/1x2o2/4oo1/1xxxx2/x6 x",
        "o1xxx1/o1ox1x/oo1xx1/3xxx/2ox2/1o4 x",
    ] {
        let (mut b, turn) = board(fen);
        for depth in 1..=4 {
            assert_eq!(c2.perft(&b, turn, depth), b.perft(turn, depth), "{fen}, depth {depth}");
        }
    }
}

fn search(fen: &str, depth: u32, time_cs: u64, stop: Arc<AtomicBool>) -> (String, u32) {
    let (b, turn) = board(fen);
    let mut c2 = Maiid::new(64);
    let (mut it, mut log) = (|_: u32, _: Option<i32>, _: u64, _: u64| {}, |_: &str| {});
    let mut report = Report { on_iteration: &mut it, on_log: &mut log, clock_cs: &|| 0 };
    let lim = Limits { max_depth: depth, time_cs };
    let a = best_move(&b, turn, &lim, &mut c2, stop, &mut report).expect("a move");
    let name = b.move_name(a.from, a.to);
    assert!(b.parse_move(&name, turn).is_ok(), "illegal move {name} in {fen}");
    (name, a.depth)
}

#[test]
fn searches_give_legal_moves() {
    let no = || Arc::new(AtomicBool::new(false));
    for fen in ["x5o/7/7/7/7/7/o5x x", "x2o/4/4/o2x o", "1x5/1xx4/xx2o1o/1x2o2/4oo1/1xxxx2/x6 x"] {
        search(fen, 4, 0, no());
    }
    // the only move
    let (b, _) = board("xo/o1 x");
    assert_eq!(search("xo/o1 x", 5, 0, no()).0, b.move_name(mike2007::board::idx(0, 0), mike2007::board::idx(1, 1)));
}

/// It keeps to the time.
#[test]
fn keeps_to_time() {
    for fen in ["x5o/7/7/7/7/7/o5x x", "x6o/8/8/8/8/8/8/o6x x"] {
        let t = Instant::now();
        let (_, depth) = search(fen, 25, 30, Arc::new(AtomicBool::new(false)));
        let ms = t.elapsed().as_millis();
        assert!(ms < 600, "{fen} took {ms} ms");
        assert!(depth >= 2, "{fen} reached depth {depth}");
    }
}
