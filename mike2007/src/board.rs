//! The board and the shared rules: the 2007 board.c, rules.c and notation.c.
//!
//! As in 2007 the board is a 16x16 array with a two-square wall around the
//! playing area, so looking two squares past an edge needs no bounds checks.
//! Player 1 is x, player 2 is o; y = 0 is the top row (rank `h`).

pub const EMPTY: u8 = 0;
pub const WALL: u8 = 3;
/// Width of the padded array (RX in 2007; RY is the same).
pub const RX: usize = 16;
/// Largest board side.
pub const MAX_SIDE: usize = 12;

pub fn other(turn: u8) -> u8 {
    if turn == 1 { 2 } else { 1 }
}

#[derive(Clone)]
pub struct Board {
    pub w: usize,
    pub h: usize,
    cells: [u8; RX * RX],
    /// slimes of player 1 and 2 (pnum in 2007)
    count: [i32; 2],
}

/// Index of square (x, y) in the padded array.
pub fn idx(x: i32, y: i32) -> usize {
    ((x + 2) + (y + 2) * RX as i32) as usize
}

/// Square (x, y) of an index.
pub fn xy(i: usize) -> (i32, i32) {
    ((i % RX) as i32 - 2, (i / RX) as i32 - 2)
}

pub fn adjacent(a: usize, b: usize) -> bool {
    let ((ax, ay), (bx, by)) = (xy(a), xy(b));
    (ax - bx).abs() < 2 && (ay - by).abs() < 2
}

/// The 3x3 block around a square, row by row (the order 2007 scans it in).
fn around(i: usize) -> impl Iterator<Item = usize> {
    (0..3).flat_map(move |r| (0..3).map(move |c| i + r * RX + c - RX - 1))
}

/// The 5x5 block around a square, row by row.
fn around2(i: usize) -> impl Iterator<Item = usize> {
    (0..5).flat_map(move |r| (0..5).map(move |c| i + r * RX + c - 2 * RX - 2))
}

impl Board {
    /// The starting position: x in the top-left and bottom-right corners.
    pub fn new(w: usize, h: usize) -> Board {
        let mut b = Board::empty(w, h);
        b.set(idx(0, 0), 1);
        b.set(idx(w as i32 - 1, h as i32 - 1), 1);
        b.set(idx(w as i32 - 1, 0), 2);
        b.set(idx(0, h as i32 - 1), 2);
        b.recount();
        b
    }

    fn empty(w: usize, h: usize) -> Board {
        assert!((2..=MAX_SIDE).contains(&w) && (2..=MAX_SIDE).contains(&h));
        let mut cells = [WALL; RX * RX];
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                cells[idx(x, y)] = EMPTY;
            }
        }
        Board { w, h, cells, count: [0, 0] }
    }

    pub fn get(&self, i: usize) -> u8 {
        self.cells[i]
    }

    pub fn set(&mut self, i: usize, v: u8) {
        self.cells[i] = v;
    }

    pub fn count(&self, turn: u8) -> i32 {
        self.count[turn as usize - 1]
    }

    pub fn change_count(&mut self, turn: u8, n: i32) {
        self.count[turn as usize - 1] += n;
    }

    pub fn recount(&mut self) {
        self.count = [0, 0];
        for i in self.squares() {
            if let v @ (1 | 2) = self.cells[i] {
                self.count[v as usize - 1] += 1;
            }
        }
    }

    pub fn squares(&self) -> impl Iterator<Item = usize> + use<> {
        let (w, h) = (self.w as i32, self.h as i32);
        (0..h).flat_map(move |y| (0..w).map(move |x| idx(x, y)))
    }

    pub fn same_cells(&self, other: &Board) -> bool {
        self.w == other.w && self.h == other.h && self.cells == other.cells
    }

    /// convert(): the opponent's slimes around `at` become `turn`'s.
    /// Returns them, for `unconvert`.
    pub fn convert(&mut self, turn: u8, at: usize) -> Converted {
        let opp = other(turn);
        let mut c = Converted::default();
        for i in around(at) {
            if self.cells[i] == opp {
                self.cells[i] = turn;
                c.squares[c.len] = i as u16;
                c.len += 1;
            }
        }
        self.change_count(turn, c.len as i32);
        self.change_count(opp, -(c.len as i32));
        c
    }

    pub fn unconvert(&mut self, turn: u8, c: &Converted) {
        let opp = other(turn);
        for &i in &c.squares[..c.len] {
            self.cells[i as usize] = opp;
        }
        self.change_count(opp, c.len as i32);
        self.change_count(turn, -(c.len as i32));
    }

    /// getadjpos(): the first friendly slime next to `to` (row by row).
    pub fn adjacent_friend(&self, turn: u8, to: usize) -> Option<usize> {
        around(to).find(|&i| self.cells[i] == turn)
    }

    /// Every legal move: one clone per target square plus every jump
    /// (notation.c's list_moves, used for perft and to check input).
    pub fn legal_moves(&self, turn: u8) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for to in self.squares() {
            if self.cells[to] != EMPTY {
                continue;
            }
            let mut clone = false;
            for from in around2(to) {
                if self.cells[from] != turn {
                    continue;
                }
                if adjacent(from, to) {
                    if !clone {
                        out.push((from, to));
                    }
                    clone = true;
                } else {
                    out.push((from, to));
                }
            }
        }
        out
    }

    pub fn has_moves(&self, turn: u8) -> bool {
        self.squares().any(|to| self.cells[to] == EMPTY && around2(to).any(|i| self.cells[i] == turn))
    }

    /// apply_move(): a clone keeps `from`, a jump empties it.
    pub fn apply(&mut self, turn: u8, from: usize, to: usize) {
        if adjacent(from, to) {
            self.change_count(turn, 1);
        } else {
            self.cells[from] = EMPTY;
        }
        self.cells[to] = turn;
        self.convert(turn, to);
    }

    /// Move-sequence count with the full rules (a pass counts as a move).
    pub fn perft(&mut self, turn: u8, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        if self.count(1) == 0 || self.count(2) == 0 {
            return 0;
        }
        let moves = self.legal_moves(turn);
        if moves.is_empty() {
            if !self.has_moves(other(turn)) {
                return 0;
            }
            return self.perft(other(turn), depth - 1);
        }
        if depth == 1 {
            return moves.len() as u64;
        }
        let mut total = 0;
        for (from, to) in moves {
            let saved = self.clone();
            self.apply(turn, from, to);
            total += self.perft(other(turn), depth - 1);
            *self = saved;
        }
        total
    }

    /// load_fen(): "x5o/7/7/7/7/7/o5x x". Returns the board and side to move.
    pub fn from_fen(fen: &str) -> Result<(Board, u8), String> {
        let bad = || format!("bad fen {fen}");
        let mut parts = fen.split_whitespace();
        let rows: Vec<&str> = parts.next().ok_or_else(bad)?.split('/').collect();
        let mut cells: Vec<Vec<u8>> = Vec::new();
        for row in &rows {
            let mut r = Vec::new();
            let mut digits = String::new();
            for ch in row.chars().chain(std::iter::once(' ')) {
                if ch.is_ascii_digit() {
                    digits.push(ch);
                    continue;
                }
                if !digits.is_empty() {
                    let n: usize = digits.parse().map_err(|_| bad())?;
                    if n < 1 || r.len() + n > MAX_SIDE {
                        return Err(bad());
                    }
                    r.extend(std::iter::repeat_n(EMPTY, n));
                    digits.clear();
                }
                match ch {
                    'x' | 'X' => r.push(1),
                    'o' | 'O' => r.push(2),
                    ' ' => {}
                    _ => return Err(bad()), // '-' (blocked squares) is not supported
                }
                if r.len() > MAX_SIDE {
                    return Err(bad());
                }
            }
            cells.push(r);
        }
        let (w, h) = (cells[0].len(), cells.len());
        if w < 2 || !(2..=MAX_SIDE).contains(&h) || cells.iter().any(|r| r.len() != w) {
            return Err(bad());
        }
        let turn = match parts.next() {
            None | Some("x" | "X") => 1,
            Some("o" | "O") => 2,
            _ => return Err(bad()),
        };
        let mut b = Board::empty(w, h);
        for (y, row) in cells.iter().enumerate() {
            for (x, &v) in row.iter().enumerate() {
                b.cells[idx(x as i32, y as i32)] = v;
            }
        }
        b.recount();
        Ok((b, turn))
    }

    pub fn to_fen(&self, turn: u8) -> String {
        let mut s = String::new();
        for y in 0..self.h as i32 {
            let mut run = 0;
            for x in 0..self.w as i32 {
                match self.cells[idx(x, y)] {
                    EMPTY => run += 1,
                    v => {
                        if run > 0 {
                            s += &run.to_string();
                            run = 0;
                        }
                        s.push(if v == 1 { 'x' } else { 'o' });
                    }
                }
            }
            if run > 0 {
                s += &run.to_string();
            }
            if y < self.h as i32 - 1 {
                s.push('/');
            }
        }
        s + if turn == 1 { " x 0 1" } else { " o 0 1" }
    }

    fn parse_square(&self, s: &str) -> Option<(usize, usize)> {
        let file = s.chars().next()?;
        if !('a'..='l').contains(&file) {
            return None;
        }
        let digits = s[1..].chars().take_while(char::is_ascii_digit).count();
        let rank: i32 = s[1..1 + digits].parse().ok()?;
        let (x, y) = (file as i32 - 'a' as i32, self.h as i32 - rank);
        (x < self.w as i32 && (0..self.h as i32).contains(&y)).then(|| (idx(x, y), 1 + digits))
    }

    /// parse_move(): Ok(None) is a pass ("0000", only when there is no move).
    pub fn parse_move(&self, s: &str, turn: u8) -> Result<Option<(usize, usize)>, ()> {
        if s == "0000" {
            return if self.has_moves(turn) { Err(()) } else { Ok(None) };
        }
        let (a, n) = self.parse_square(s).ok_or(())?;
        let rest = &s[n..];
        if rest.is_empty() {
            if self.cells[a] != EMPTY {
                return Err(());
            }
            return self.adjacent_friend(turn, a).map(|f| Some((f, a))).ok_or(());
        }
        let (b, m) = self.parse_square(rest).ok_or(())?;
        let ((ax, ay), (bx, by)) = (xy(a), xy(b));
        if m != rest.len()
            || self.cells[a] != turn
            || self.cells[b] != EMPTY
            || (ax - bx).abs().max((ay - by).abs()) != 2
        {
            return Err(());
        }
        Ok(Some((a, b)))
    }

    /// format_move(): "b6" for a clone, "a7c5" for a jump.
    pub fn move_name(&self, from: usize, to: usize) -> String {
        let name = |i: usize| {
            let (x, y) = xy(i);
            format!("{}{}", (b'a' + x as u8) as char, self.h as i32 - y)
        };
        if adjacent(from, to) { name(to) } else { name(from) + &name(to) }
    }

    /// The `d` command's picture.
    pub fn show(&self, turn: u8) -> String {
        let mut s = String::new();
        for y in 0..self.h as i32 {
            s += &format!("{:2} ", self.h as i32 - y);
            for x in 0..self.w as i32 {
                s += match self.cells[idx(x, y)] {
                    1 => " x",
                    2 => " o",
                    _ => " .",
                };
            }
            s.push('\n');
        }
        s += "   ";
        for x in 0..self.w {
            s += &format!(" {}", (b'a' + x as u8) as char);
        }
        s + &format!("\nfen {}\nslimes x {}, o {}", self.to_fen(turn), self.count(1), self.count(2))
    }
}

/// The slimes a move converted (at most the 8 neighbours).
#[derive(Default, Clone, Copy)]
pub struct Converted {
    squares: [u16; 8],
    len: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startpos_perft() {
        let (mut b, turn) = Board::from_fen("x5o/7/7/7/7/7/o5x x").unwrap();
        let got: Vec<u64> = (1..=4).map(|d| b.perft(turn, d)).collect();
        assert_eq!(got, [16, 256, 6460, 155888]);
        assert_eq!(b.to_fen(1), "x5o/7/7/7/7/7/o5x x 0 1");
    }

    #[test]
    fn moves_and_names() {
        let (b, _) = Board::from_fen("x5o/7/7/7/7/7/o5x x").unwrap();
        let (f, t) = b.parse_move("b7", 1).unwrap().unwrap();
        assert_eq!(b.move_name(f, t), "b7");
        let (f, t) = b.parse_move("a7c5", 1).unwrap().unwrap();
        assert_eq!(b.move_name(f, t), "a7c5");
        assert!(b.parse_move("a7b6", 1).is_err()); // a neighbour, written as a jump
        assert!(b.parse_move("0000", 1).is_err());
    }
}
