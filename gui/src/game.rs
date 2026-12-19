//! One game: the moves played, undo/redo, passes, and how it ended.
//! Follows the 2007 game loop (main.c, stats.c).

use crate::rules::{Board, Move, Side, Sq, other};

#[derive(Clone, Debug)]
pub struct Record {
    pub side: Side,
    pub mv: Move,
    /// Thinking time in centiseconds, as the 2007 game counted it.
    pub time_cs: u32,
    /// Depth the computer searched to (None for a human move).
    pub depth: Option<u32>,
    /// The score the computer gave (None for a human move).
    pub eval: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Winner(Side),
    Tie,
    Repetition,
}

pub struct Game {
    pub w: usize,
    pub h: usize,
    /// Every move made, including ones undone (they can be redone).
    history: Vec<Record>,
    /// How many of them are on the board.
    played: usize,
    board: Board,
    to_move: Side,
    outcome: Option<Outcome>,
}

impl Game {
    pub fn new(w: usize, h: usize) -> Game {
        let board = Board::new(w, h);
        let mut g = Game { w: board.w, h: board.h, history: Vec::new(), played: 0, board, to_move: 1, outcome: None };
        // a board can be over before the first move (2x2 starts full)
        g.replay(0);
        g
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn to_move(&self) -> Side {
        self.to_move
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// Moves on the board (the "turn" counter of the 2007 side panel).
    pub fn moves_played(&self) -> usize {
        self.played
    }

    /// Moves `side` has made so far (passes not counted).
    pub fn moves_by(&self, side: Side) -> usize {
        self.history[..self.played].iter().filter(|r| r.side == side).count()
    }

    /// The move number as Ataxx notation counts it (like chess): x's move
    /// and o's reply are one move, so it goes up after each of o's moves.
    /// (The 2007 game counted every single move as a "turn"; wonlog.txt
    /// keeps that count.)
    pub fn move_number(&self) -> usize {
        self.moves_by(2) + 1
    }

    pub fn last(&self) -> Option<&Record> {
        self.played.checked_sub(1).map(|i| &self.history[i])
    }

    /// The board before the last move, and that move (passes are not
    /// recorded, so the move may be by the side to move now).
    pub fn before_last(&self) -> Option<(Board, &Record)> {
        let last = self.last()?;
        let mut board = Board::new(self.w, self.h);
        for rec in &self.history[..self.played - 1] {
            board.apply(rec.side, rec.mv);
        }
        Some((board, last))
    }

    pub fn can_undo(&self) -> bool {
        self.played > 0
    }

    pub fn can_redo(&self) -> bool {
        self.played < self.history.len()
    }

    /// Total thinking time of a side so far, in centiseconds.
    pub fn time_cs(&self, side: Side) -> u32 {
        self.history[..self.played].iter().filter(|r| r.side == side).map(|r| r.time_cs).sum()
    }

    /// Depth of that side's last computer move.
    pub fn last_depth(&self, side: Side) -> Option<u32> {
        self.history[..self.played].iter().rev().find(|r| r.side == side).and_then(|r| r.depth)
    }

    pub fn last_eval(&self, side: Side) -> Option<i32> {
        self.history[..self.played].iter().rev().find(|r| r.side == side).and_then(|r| r.eval)
    }

    /// Play a move for the side to move. Any undone moves are dropped
    /// (the 2007 "D: Continue Playing"). Returns the converted slimes.
    pub fn play(&mut self, rec: Record) -> Vec<Sq> {
        debug_assert_eq!(rec.side, self.to_move);
        self.history.truncate(self.played);
        self.history.push(rec);
        self.replay(self.played + 1)
    }

    pub fn undo(&mut self) -> bool {
        if !self.can_undo() {
            return false;
        }
        self.replay(self.played - 1);
        true
    }

    /// Returns the converted slimes, like `play`.
    pub fn redo(&mut self) -> Option<Vec<Sq>> {
        if !self.can_redo() {
            return None;
        }
        Some(self.replay(self.played + 1))
    }

    /// Forget the undone moves, so Redo has nothing left.
    pub fn drop_redo(&mut self) {
        self.history.truncate(self.played);
    }

    /// Rebuild the position after the first `n` moves. Returns what the
    /// last of them converted.
    fn replay(&mut self, n: usize) -> Vec<Sq> {
        let mut board = Board::new(self.w, self.h);
        let mut to_move = 1;
        let mut converted = Vec::new();
        // positions seen, with the side to move, for the repetition rule
        let mut seen = vec![(board.clone(), to_move)];
        let mut outcome = None;
        for rec in &self.history[..n] {
            converted = board.apply(rec.side, rec.mv);
            to_move = other(rec.side);
            // the side to move has no move: it passes
            if !board.has_moves(to_move) && board.has_moves(rec.side) {
                to_move = rec.side;
            }
            seen.push((board.clone(), to_move));
        }
        let x = board.count(1);
        let o = board.count(2);
        let key = seen.last().unwrap();
        // SlimeWar's draw rule: the same position, with the same side to
        // move, for the third time
        if seen.iter().filter(|p| *p == key).count() >= 3 {
            outcome = Some(Outcome::Repetition);
        } else if x == 0 || o == 0 || !board.has_moves(to_move) {
            outcome = Some(if x > o {
                Outcome::Winner(1)
            } else if o > x {
                Outcome::Winner(2)
            } else {
                Outcome::Tie
            });
        }
        self.board = board;
        self.to_move = to_move;
        self.played = n;
        self.outcome = outcome;
        converted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Like chess: move 1 is x's move and o's reply.
    #[test]
    fn move_numbers() {
        let mut g = Game::new(7, 7);
        assert_eq!(g.move_number(), 1);
        for (m, want) in [("b6", 1), ("f7", 2), ("a7c5", 2)] {
            let r = rec(&g, m);
            g.play(r);
            assert_eq!(g.move_number(), want, "after {m}");
        }
    }

    #[test]
    fn full_board_is_over_at_once() {
        let g = Game::new(2, 2);
        assert_eq!(g.outcome(), Some(Outcome::Tie));
        assert_eq!(Game::new(7, 7).outcome(), None);
    }

    fn rec(g: &Game, text: &str) -> Record {
        let mv = g.board().parse_move(g.to_move(), text).unwrap().unwrap();
        Record { side: g.to_move(), mv, time_cs: 10, depth: None, eval: None }
    }

    #[test]
    fn undo_redo() {
        let mut g = Game::new(7, 7);
        for m in ["b6", "f7", "a7c5"] {
            let r = rec(&g, m);
            g.play(r);
        }
        assert_eq!(g.board().fen(g.to_move()), "5oo/1x5/2x4/7/7/7/o5x o 0 1");
        assert_eq!(g.time_cs(1), 20);
        assert!(g.undo());
        assert_eq!(g.to_move(), 1);
        assert!(g.redo().is_some());
        assert_eq!(g.to_move(), 2);
        g.undo();
        g.undo();
        let r = rec(&g, "g6");
        g.play(r);
        assert!(!g.can_redo());
        assert_eq!(g.moves_played(), 2);
    }

    #[test]
    fn repetition() {
        // x and o jump back and forth: the start position comes back
        let mut g = Game::new(7, 7);
        for m in ["a7c7", "g7e7", "c7a7", "e7g7"].iter().cycle().take(8) {
            assert_eq!(g.outcome(), None, "too early at {m}");
            let r = rec(&g, m);
            g.play(r);
        }
        assert_eq!(g.outcome(), Some(Outcome::Repetition));
        g.undo();
        assert_eq!(g.outcome(), None);
    }

    #[test]
    fn pass_and_end() {
        // 3x3: x fills the board around o's corner
        let mut g = Game::new(3, 3);
        let r = rec(&g, "b2"); // x clones to the centre, converting both o
        g.play(r);
        assert_eq!(g.outcome(), Some(Outcome::Winner(1)));
    }
}
