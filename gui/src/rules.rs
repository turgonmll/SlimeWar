//! Ataxx rules as SlimeWar plays them: boards from 2x2 to 12x12, player 1
//! (Crono, 'x') starts in the top-left and bottom-right corners and moves
//! first, player 2 (Magus, 'o') in the other two.
//!
//! The game window needs its own copy of the rules (which squares you may
//! click, what changes colour); the AI engine has its own. The tests at the
//! bottom check this code against the engine's `perft` move counts.

/// A side: 1 = Crono ('x'), 2 = Magus ('o'). Kept as the numbers the 2007
/// code used, because the board stores them directly.
pub type Side = u8;
pub const EMPTY: u8 = 0;
pub const MIN_SIZE: usize = 2;
pub const MAX_SIZE: usize = 12;

pub fn other(side: Side) -> Side {
    3 - side
}

/// Square: x from the left, y from the top (screen order).
pub type Sq = (usize, usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: Sq,
    pub to: Sq,
}

impl Move {
    /// Clone (move one square, the original stays) or jump (two squares).
    pub fn is_clone(&self) -> bool {
        distance(self.from, self.to) == 1
    }
}

pub fn distance(a: Sq, b: Sq) -> usize {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Board {
    pub w: usize,
    pub h: usize,
    cells: Vec<u8>,
}

impl Board {
    /// The starting position.
    pub fn new(w: usize, h: usize) -> Board {
        let w = w.clamp(MIN_SIZE, MAX_SIZE);
        let h = h.clamp(MIN_SIZE, MAX_SIZE);
        let mut b = Board { w, h, cells: vec![EMPTY; w * h] };
        b.set((0, 0), 1);
        b.set((w - 1, h - 1), 1);
        b.set((w - 1, 0), 2);
        b.set((0, h - 1), 2);
        b
    }

    pub fn get(&self, s: Sq) -> u8 {
        self.cells[s.1 * self.w + s.0]
    }

    pub fn set(&mut self, s: Sq, v: u8) {
        self.cells[s.1 * self.w + s.0] = v;
    }

    pub fn count(&self, side: Side) -> usize {
        self.cells.iter().filter(|&&c| c == side).count()
    }

    pub fn squares(&self) -> impl Iterator<Item = Sq> + use<> {
        let (w, h) = (self.w, self.h);
        (0..h).flat_map(move |y| (0..w).map(move |x| (x, y)))
    }

    /// Squares within `r` of `s` (not `s` itself), clipped to the board.
    fn around(&self, s: Sq, r: usize) -> impl Iterator<Item = Sq> + use<> {
        let x0 = s.0.saturating_sub(r);
        let y0 = s.1.saturating_sub(r);
        let x1 = (s.0 + r).min(self.w - 1);
        let y1 = (s.1 + r).min(self.h - 1);
        (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| (x, y))).filter(move |&q| q != s)
    }

    /// Every legal move: for each empty square one clone (if a friendly
    /// slime is next to it) plus one jump per friendly slime two away.
    /// A pass is not included; it is legal only when this list is empty.
    #[cfg_attr(not(test), allow(dead_code))] // used by the tests
    pub fn moves(&self, side: Side) -> Vec<Move> {
        let mut out = Vec::new();
        for to in self.squares() {
            if self.get(to) != EMPTY {
                continue;
            }
            let mut clone_from = None;
            for from in self.around(to, 2) {
                if self.get(from) != side {
                    continue;
                }
                if distance(from, to) == 1 {
                    clone_from.get_or_insert(from);
                } else {
                    out.push(Move { from, to });
                }
            }
            if let Some(from) = clone_from {
                out.push(Move { from, to });
            }
        }
        out
    }

    pub fn has_moves(&self, side: Side) -> bool {
        self.squares().any(|to| self.get(to) == EMPTY && self.around(to, 2).any(|f| self.get(f) == side))
    }

    /// Can `side` move from `from` to `to`?
    pub fn is_legal(&self, side: Side, from: Sq, to: Sq) -> bool {
        from.0 < self.w
            && from.1 < self.h
            && to.0 < self.w
            && to.1 < self.h
            && self.get(from) == side
            && self.get(to) == EMPTY
            && (1..=2).contains(&distance(from, to))
    }

    /// Play a move (assumed legal). Returns the enemy slimes that changed
    /// colour, in the order the 2007 animation walked to them.
    pub fn apply(&mut self, side: Side, m: Move) -> Vec<Sq> {
        if !m.is_clone() {
            self.set(m.from, EMPTY);
        }
        self.set(m.to, side);
        let enemy = other(side);
        let converted: Vec<Sq> = self.around(m.to, 1).filter(|&s| self.get(s) == enemy).collect();
        for &s in &converted {
            self.set(s, side);
        }
        converted
    }

    /// FEN as the engine reads it: rows from the top, x/o/digits.
    pub fn fen(&self, side: Side) -> String {
        let mut rows = Vec::with_capacity(self.h);
        for y in 0..self.h {
            let mut row = String::new();
            let mut run = 0;
            for x in 0..self.w {
                match self.get((x, y)) {
                    EMPTY => run += 1,
                    c => {
                        if run > 0 {
                            row += &run.to_string();
                            run = 0;
                        }
                        row.push(if c == 1 { 'x' } else { 'o' });
                    }
                }
            }
            if run > 0 {
                row += &run.to_string();
            }
            rows.push(row);
        }
        format!("{} {} 0 1", rows.join("/"), if side == 1 { 'x' } else { 'o' })
    }

    /// Read a FEN (board and side to move). Used by the tests.
    #[cfg(test)]
    pub fn from_fen(fen: &str) -> Option<(Board, Side)> {
        let mut parts = fen.split_whitespace();
        let rows: Vec<&str> = parts.next()?.split('/').collect();
        let side = match parts.next().unwrap_or("x") {
            "x" => 1,
            "o" => 2,
            _ => return None,
        };
        let mut cells = Vec::new();
        let mut w = None;
        for row in &rows {
            let mut n = 0;
            let mut digits = String::new();
            for ch in row.chars().chain(std::iter::once('/')) {
                if ch.is_ascii_digit() {
                    digits.push(ch);
                    continue;
                }
                if !digits.is_empty() {
                    let k: usize = digits.parse().ok()?;
                    cells.extend(std::iter::repeat_n(EMPTY, k));
                    n += k;
                    digits.clear();
                }
                match ch {
                    'x' => cells.push(1),
                    'o' => cells.push(2),
                    '-' => return None, // walls are not used in SlimeWar
                    '/' => break,
                    _ => return None,
                }
                n += 1;
            }
            if *w.get_or_insert(n) != n {
                return None;
            }
        }
        let (w, h) = (w?, rows.len());
        Some((Board { w, h, cells }, side))
    }

    /// Square name as the engine writes it: file a.. from the left,
    /// rank 1 at the bottom.
    pub fn square_name(&self, s: Sq) -> String {
        format!("{}{}", (b'a' + s.0 as u8) as char, self.h - s.1)
    }

    fn parse_square(&self, text: &str) -> Option<Sq> {
        let mut chars = text.chars();
        let file = chars.next()?;
        if !file.is_ascii_lowercase() {
            return None;
        }
        let x = (file as u8 - b'a') as usize;
        let rank: usize = chars.as_str().parse().ok()?;
        if x >= self.w || rank == 0 || rank > self.h {
            return None;
        }
        Some((x, self.h - rank))
    }

    /// "c3" is a clone, "a1c3" a jump, "0000" a pass.
    pub fn move_name(&self, m: &Move) -> String {
        if m.is_clone() { self.square_name(m.to) } else { self.square_name(m.from) + &self.square_name(m.to) }
    }

    /// Read an engine's move. `Ok(None)` is a pass (legal only when there
    /// is no move), `Err` an illegal or unreadable move.
    pub fn parse_move(&self, side: Side, text: &str) -> Result<Option<Move>, String> {
        let text = text.trim();
        if text == "0000" {
            return if self.has_moves(side) { Err("passed although it has a move".into()) } else { Ok(None) };
        }
        // the second square starts at the second letter
        let split = text.char_indices().skip(1).find(|(_, c)| c.is_ascii_lowercase()).map(|(i, _)| i);
        let bad = || format!("illegal move {text}");
        match split {
            None => {
                let to = self.parse_square(text).ok_or_else(bad)?;
                if self.get(to) != EMPTY {
                    return Err(bad());
                }
                let from = self.around(to, 1).find(|&f| self.get(f) == side).ok_or_else(bad)?;
                Ok(Some(Move { from, to }))
            }
            Some(i) => {
                let from = self.parse_square(&text[..i]).ok_or_else(bad)?;
                let to = self.parse_square(&text[i..]).ok_or_else(bad)?;
                if distance(from, to) != 2 || !self.is_legal(side, from, to) {
                    return Err(bad());
                }
                Ok(Some(Move { from, to }))
            }
        }
    }
}

/// Count move sequences of the given length, counting the way the engine's
/// `perft` does: a forced pass uses up one ply, a finished game counts 0.
#[cfg(test)]
pub fn perft(b: &Board, side: Side, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }
    if b.count(1) == 0 || b.count(2) == 0 {
        return 0;
    }
    let moves = b.moves(side);
    if moves.is_empty() {
        if !b.has_moves(other(side)) {
            return 0;
        }
        return perft(b, other(side), depth - 1);
    }
    if depth == 1 {
        return moves.len() as u64;
    }
    moves
        .iter()
        .map(|&m| {
            let mut c = b.clone();
            c.apply(side, m);
            perft(&c, other(side), depth - 1)
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command, Stdio};

    #[test]
    fn start_position() {
        let b = Board::new(7, 7);
        assert_eq!(b.fen(1), "x5o/7/7/7/7/7/o5x x 0 1");
        let (c, side) = Board::from_fen("x5o/7/7/7/7/7/o5x x 0 1").unwrap();
        assert_eq!((c, side), (b, 1));
    }

    #[test]
    fn published_perft() {
        // published Ataxx numbers for the standard start position
        let b = Board::new(7, 7);
        for (d, want) in [(1, 16), (2, 256), (3, 6460), (4, 155888)] {
            assert_eq!(perft(&b, 1, d), want, "depth {d}");
        }
    }

    #[test]
    fn move_names() {
        let (b, _) = Board::from_fen("x5o/7/7/7/7/7/o5x x").unwrap();
        let m = b.parse_move(1, "b6").unwrap().unwrap();
        assert_eq!((m.from, m.to), ((0, 0), (1, 1)));
        assert_eq!(b.move_name(&m), "b6");
        let m = b.parse_move(1, "a7c5").unwrap().unwrap();
        assert_eq!((m.from, m.to), ((0, 0), (2, 2)));
        assert_eq!(b.move_name(&m), "a7c5");
        assert!(b.parse_move(1, "a7a4").is_err());
        assert!(b.parse_move(1, "0000").is_err());
        let (b, _) = Board::from_fen("xx1/xxx/xx1 o").unwrap();
        assert_eq!(b.parse_move(2, "0000"), Ok(None));
        let b = Board::new(12, 12);
        let m = b.parse_move(1, "a12c10").unwrap().unwrap();
        assert_eq!(b.move_name(&m), "a12c10");
    }

    #[test]
    fn conversion() {
        let (mut b, _) = Board::from_fen("x5o/7/7/7/7/7/o5x x").unwrap();
        b.apply(1, b.parse_move(1, "b6").unwrap().unwrap());
        b.apply(2, b.parse_move(2, "f7").unwrap().unwrap());
        let conv = b.apply(1, b.parse_move(1, "a7c5").unwrap().unwrap());
        assert!(conv.is_empty());
        assert_eq!(b.fen(2), "5oo/1x5/2x4/7/7/7/o5x o 0 1");
        let (mut b, _) = Board::from_fen("3/1o1/o1x x").unwrap();
        let conv = b.apply(1, Move { from: (2, 2), to: (1, 2) });
        assert_eq!(conv, vec![(1, 1), (0, 2)]);
        assert_eq!(b.fen(2), "3/1x1/xxx o 0 1");
    }

    /// Boards for comparing the window's perft with an engine's: empty
    /// boards of several sizes, special positions and random play.
    fn test_boards() -> Vec<String> {
        let mut boards: Vec<String> = Vec::new();
        for (w, h) in [(2, 2), (2, 5), (3, 3), (4, 4), (5, 3), (7, 7), (8, 6), (12, 12), (12, 2)] {
            boards.push(Board::new(w, h).fen(1));
        }
        boards.extend(
            [
                "1x5/1xx4/xx2o1o/1x2o2/4oo1/1xxxx2/x6 x",
                "o1xxx1/o1ox1x/oo1xx1/3xxx/2ox2/1o4 x",
                "x4/1x3/1o3/x1o2/1o2o/3o1/5/2x2/ox2x o",
                "xx1/xxx/xx1 o", // o must pass
                "xxx/xxx/xx1 o", // nobody can move after x fills it
                "x2/3/3 o",      // o has no slimes
                "ooooooo/ooooooo/ooo1ooo/ooooooo/ooooooo/oooxooo/ooooooo x",
            ]
            .map(String::from),
        );
        // positions from random play on several board sizes
        let mut seed = 12345u64;
        for (w, h) in [(7, 7), (5, 5), (9, 4), (12, 12), (3, 6)] {
            let mut b = Board::new(w, h);
            let mut side = 1;
            for ply in 0..60 {
                let moves = b.moves(side);
                if !moves.is_empty() {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    b.apply(side, moves[(seed >> 33) as usize % moves.len()]);
                }
                side = other(side);
                if ply % 10 == 9 {
                    boards.push(b.fen(side));
                }
            }
        }
        boards
    }

    /// Compare the window's perft with an engine's `perft` command on the
    /// test boards up to `max_squares` (depth 3, or 2 above 64 squares).
    /// Returns how many boards were compared; None if the engine is not built.
    fn compare_with_engine(name: &str, max_squares: usize) -> Option<usize> {
        let path = format!("{}/../build/{name}", env!("CARGO_MANIFEST_DIR"));
        if !std::path::Path::new(&path).exists() {
            eprintln!("skipped: {path} not built");
            return None;
        }
        let mut child = Command::new(&path).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut engine_perft = |fen: &str, depth: u32| -> u64 {
            writeln!(stdin, "position fen {fen}\nperft {depth}").unwrap();
            let mut line = String::new();
            loop {
                line.clear();
                assert!(out.read_line(&mut line).unwrap() > 0, "{name} quit during perft of {fen}");
                if let Some(rest) = line.strip_prefix("perft ") {
                    return rest.split_whitespace().nth(1).unwrap().parse().unwrap();
                }
            }
        };
        let mut compared = 0;
        for fen in &test_boards() {
            let (b, side) = Board::from_fen(fen).unwrap();
            let squares = (b.w * b.h) as usize;
            if squares > max_squares {
                continue;
            }
            let depth = if squares > 64 { 2 } else { 3 };
            assert_eq!(perft(&b, side, depth), engine_perft(fen, depth), "{name}: perft {depth} of {fen}");
            compared += 1;
        }
        writeln!(stdin, "quit").unwrap();
        child.wait().unwrap();
        Some(compared)
    }

    /// claude-engine only counts on boards up to 64 squares, so bigger ones
    /// are left out. Needs build/claude-engine (run `make` first).
    #[test]
    fn same_as_claude_engine() {
        if let Some(n) = compare_with_engine("claude-engine", 64) {
            assert!(n >= 25, "only {n} boards compared");
        }
    }

    /// Mike 2007 counts on every board size, up to 12x12. Needs
    /// build/mike-engine (run `make` first).
    #[test]
    fn same_as_mike_engine() {
        if let Some(n) = compare_with_engine("mike-engine", 144) {
            assert_eq!(n, test_boards().len());
        }
    }
}
