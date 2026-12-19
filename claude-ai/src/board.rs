//! Ataxx rules on bitboards: one bit per square, boards of up to 64 squares
//! (7x7 is the target). Square index = row * width + column, row 0 at the
//! top (the order FEN lists the rows in), so "a1" is the bottom-left corner.
//!
//! Rules as the SlimeWar window plays them: a clone moves to a square at
//! distance 1 (the piece stays), a jump to distance 2 (the piece moves); the
//! opponent's pieces next to the target become yours. A side with no move
//! passes. The game ends when a side has no pieces or neither side can move.

pub type Bb = u64;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Move(pub u16);

const CLONE: u16 = 127;

impl Move {
    pub const PASS: Move = Move(u16::MAX);
    pub const NONE: Move = Move(u16::MAX - 1);
    pub fn clone_to(to: usize) -> Move {
        Move((CLONE << 7) | to as u16)
    }
    pub fn jump(from: usize, to: usize) -> Move {
        Move(((from as u16) << 7) | to as u16)
    }
    pub fn to(self) -> usize {
        (self.0 & 127) as usize
    }
    pub fn from(self) -> Option<usize> {
        let f = self.0 >> 7;
        (f != CLONE).then_some(f as usize)
    }
    pub fn is_pass(self) -> bool {
        self == Move::PASS
    }
}

/// Board size and the neighbour masks for it.
pub struct Geo {
    pub w: usize,
    pub h: usize,
    pub n: usize,
    /// Every playable square (blocked squares excluded).
    pub all: Bb,
    /// Squares at distance exactly 1 / exactly 2.
    pub n1: Vec<Bb>,
    pub n2: Vec<Bb>,
    /// Squares not in the rightmost / leftmost column.
    not_right: Bb,
    not_left: Bb,
}

impl Geo {
    pub fn new(w: usize, h: usize, blocked: Bb) -> Geo {
        assert!(w * h <= 64 && w > 0 && h > 0);
        let n = w * h;
        let all = if n == 64 { !0 } else { (1u64 << n) - 1 } & !blocked;
        let mut n1 = vec![0; n];
        let mut n2 = vec![0; n];
        for s in 0..n {
            let (r, c) = ((s / w) as i32, (s % w) as i32);
            for dr in -2..=2i32 {
                for dc in -2..=2i32 {
                    let (rr, cc) = (r + dr, c + dc);
                    if rr < 0 || cc < 0 || rr >= h as i32 || cc >= w as i32 || (dr == 0 && dc == 0) {
                        continue;
                    }
                    let bit = 1u64 << (rr as usize * w + cc as usize);
                    if dr.abs().max(dc.abs()) == 1 {
                        n1[s] |= bit;
                    } else {
                        n2[s] |= bit;
                    }
                }
            }
            n1[s] &= all;
            n2[s] &= all;
        }
        let col = |c: usize| (0..h).fold(0u64, |m, r| m | 1 << (r * w + c));
        Geo { w, h, n, all, n1, n2, not_right: !col(w - 1), not_left: !col(0) }
    }

    /// Every playable square next to some square of `b` (squares of `b`
    /// themselves may be included).
    #[inline]
    pub fn spread1(&self, b: Bb) -> Bb {
        let side = ((b & self.not_right) << 1) | ((b & self.not_left) >> 1);
        let row = b | side;
        (side | (row << self.w) | (row >> self.w)) & self.all
    }

    /// Every playable square within distance 2 of `b`, `b` included.
    #[inline]
    pub fn within2(&self, b: Bb) -> Bb {
        let d1 = b | self.spread1(b);
        d1 | self.spread1(d1)
    }

    pub fn square_name(&self, s: usize) -> String {
        let (r, c) = (s / self.w, s % self.w);
        format!("{}{}", (b'a' + c as u8) as char, self.h - r)
    }

    pub fn parse_square(&self, t: &str) -> Option<usize> {
        let mut ch = t.chars();
        let c = (ch.next()? as u8).checked_sub(b'a')? as usize;
        let rank: usize = ch.as_str().parse().ok()?;
        if c >= self.w || rank == 0 || rank > self.h {
            return None;
        }
        Some((self.h - rank) * self.w + c)
    }

    pub fn move_name(&self, m: Move) -> String {
        if m.is_pass() || m == Move::NONE {
            return "0000".into();
        }
        match m.from() {
            None => self.square_name(m.to()),
            Some(f) => format!("{}{}", self.square_name(f), self.square_name(m.to())),
        }
    }
}

/// A position: pieces of the side to move (`me`) and of the other side.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pos {
    pub me: Bb,
    pub opp: Bb,
    /// 0 when x (player 1) is to move, 1 for o.
    pub stm: u8,
}

impl Pos {
    #[inline]
    pub fn empty(&self, g: &Geo) -> Bb {
        g.all & !(self.me | self.opp)
    }

    /// Squares the side to move can clone into.
    #[inline]
    pub fn clone_targets(&self, g: &Geo) -> Bb {
        g.spread1(self.me) & self.empty(g)
    }

    #[inline]
    pub fn has_moves(&self, g: &Geo) -> bool {
        g.within2(self.me) & self.empty(g) != 0
    }

    pub fn opp_has_moves(&self, g: &Geo) -> bool {
        Pos { me: self.opp, opp: self.me, stm: self.stm ^ 1 }.has_moves(g)
    }

    /// All moves, clones first. Empty when the side must pass (or the game
    /// is over: check `opp_has_moves`).
    pub fn moves(&self, g: &Geo, out: &mut Vec<Move>) {
        out.clear();
        let empty = self.empty(g);
        let mut c = g.spread1(self.me) & empty;
        while c != 0 {
            out.push(Move::clone_to(c.trailing_zeros() as usize));
            c &= c - 1;
        }
        let mut b = self.me;
        while b != 0 {
            let f = b.trailing_zeros() as usize;
            let mut t = g.n2[f] & empty;
            while t != 0 {
                out.push(Move::jump(f, t.trailing_zeros() as usize));
                t &= t - 1;
            }
            b &= b - 1;
        }
    }

    /// The position after `m` (PASS allowed), with the sides swapped.
    #[inline]
    pub fn play(&self, g: &Geo, m: Move) -> Pos {
        if m.is_pass() {
            return Pos { me: self.opp, opp: self.me, stm: self.stm ^ 1 };
        }
        let to = m.to();
        let caps = g.n1[to] & self.opp;
        let mut me = self.me | (1 << to) | caps;
        if let Some(f) = m.from() {
            me &= !(1 << f);
        }
        Pos { me: self.opp & !caps, opp: me, stm: self.stm ^ 1 }
    }

    pub fn is_legal(&self, g: &Geo, m: Move) -> bool {
        if m.is_pass() {
            return !self.has_moves(g) && self.opp_has_moves(g);
        }
        let to = m.to();
        if to >= g.n || self.empty(g) & (1 << to) == 0 {
            return false;
        }
        match m.from() {
            None => g.n1[to] & self.me != 0,
            Some(f) => f < g.n && self.me & (1 << f) != 0 && g.n2[f] & (1 << to) != 0,
        }
    }

    pub fn game_over(&self, g: &Geo) -> bool {
        self.me == 0 || self.opp == 0 || (!self.has_moves(g) && !self.opp_has_moves(g))
    }

    #[inline]
    pub fn hash(&self) -> u64 {
        let mut h = self.me.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (self.stm as u64);
        h ^= h >> 29;
        h = (h ^ self.opp).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 32;
        h.wrapping_mul(0x94D0_49BB_1331_11EB) ^ (h >> 29)
    }

    pub fn parse_move(&self, g: &Geo, t: &str) -> Option<Move> {
        let t = t.trim();
        if t == "0000" {
            return Some(Move::PASS);
        }
        // split after the first square's digits
        let split = t.char_indices().skip(1).find(|&(_, c)| c.is_ascii_alphabetic()).map(|(i, _)| i);
        match split {
            None => Some(Move::clone_to(g.parse_square(t)?)),
            Some(i) => {
                let (f, to) = (g.parse_square(&t[..i])?, g.parse_square(&t[i..])?);
                // a distance-1 "from-to" is a clone
                if g.n1[f] & (1 << to) != 0 { Some(Move::clone_to(to)) } else { Some(Move::jump(f, to)) }
            }
        }
    }
}

/// A board from a FEN: rows top to bottom, x / o / - (blocked) / digits,
/// then the side to move. Any size; `Pos` only for up to 64 squares.
pub struct Fen {
    pub w: usize,
    pub h: usize,
    /// 0 empty, 1 x, 2 o, 3 blocked; row-major from the top.
    pub cells: Vec<u8>,
    /// 0 = x to move.
    pub stm: u8,
}

impl Fen {
    pub fn parse(text: &str) -> Result<Fen, String> {
        let mut parts = text.split_whitespace();
        let rows: Vec<&str> = parts.next().ok_or("empty FEN")?.split('/').collect();
        let stm = match parts.next() {
            Some("x") | Some("X") | Some("b") | Some("B") | None => 0,
            Some("o") | Some("O") | Some("w") | Some("W") => 1,
            Some(s) => return Err(format!("bad side to move {s}")),
        };
        let mut cells = Vec::new();
        let mut w = None;
        for row in &rows {
            let start = cells.len();
            let mut num = 0usize;
            for ch in row.chars() {
                if let Some(d) = ch.to_digit(10) {
                    num = num * 10 + d as usize;
                    continue;
                }
                cells.extend(std::iter::repeat_n(0, num));
                num = 0;
                cells.push(match ch {
                    'x' | 'X' | 'b' | 'B' => 1,
                    'o' | 'O' | 'w' | 'W' => 2,
                    '-' => 3,
                    _ => return Err(format!("bad FEN character {ch}")),
                });
            }
            cells.extend(std::iter::repeat_n(0, num));
            let len = cells.len() - start;
            if *w.get_or_insert(len) != len || len == 0 {
                return Err("FEN rows of different lengths".into());
            }
        }
        Ok(Fen { w: w.unwrap_or(0), h: rows.len(), cells, stm })
    }

    pub fn clone_fen(&self) -> Fen {
        Fen { w: self.w, h: self.h, cells: self.cells.clone(), stm: self.stm }
    }

    /// A bitboard position as a FEN board (cells and side to move).
    pub fn from_pos(g: &Geo, p: &Pos) -> Fen {
        let (x, o) = if p.stm == 0 { (p.me, p.opp) } else { (p.opp, p.me) };
        let cell = |i: usize| match () {
            _ if g.all >> i & 1 == 0 => 3,
            _ if x >> i & 1 == 1 => 1,
            _ if o >> i & 1 == 1 => 2,
            _ => 0,
        };
        Fen { w: g.w, h: g.h, cells: (0..g.n).map(cell).collect(), stm: p.stm }
    }

    pub fn startpos() -> Fen {
        Fen::parse("x5o/7/7/7/7/7/o5x x 0 1").unwrap()
    }

    /// Bitboard form, for boards of up to 64 squares.
    pub fn to_pos(&self) -> Option<(Geo, Pos)> {
        if self.w * self.h > 64 {
            return None;
        }
        let bits = |v: u8| self.cells.iter().enumerate().filter(|&(_, &c)| c == v).fold(0u64, |b, (i, _)| b | 1 << i);
        let g = Geo::new(self.w, self.h, bits(3));
        let (x, o) = (bits(1), bits(2));
        let pos = if self.stm == 0 { Pos { me: x, opp: o, stm: 0 } } else { Pos { me: o, opp: x, stm: 1 } };
        Some((g, pos))
    }
}

pub fn perft(g: &Geo, p: &Pos, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }
    if p.game_over(g) {
        return 0;
    }
    let mut v = Vec::new();
    p.moves(g, &mut v);
    if v.is_empty() {
        return perft(g, &p.play(g, Move::PASS), depth - 1);
    }
    if depth == 1 {
        return v.len() as u64;
    }
    v.iter().map(|&m| perft(g, &p.play(g, m), depth - 1)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Published Ataxx perft numbers for the standard start position.
    #[test]
    fn perft_start() {
        let (g, p) = Fen::startpos().to_pos().unwrap();
        let want = [16, 256, 6460, 155888, 4752668];
        for (d, &n) in want.iter().enumerate() {
            assert_eq!(perft(&g, &p, d as u32 + 1), n, "depth {}", d + 1);
        }
    }

    #[test]
    fn notation() {
        let (g, p) = Fen::startpos().to_pos().unwrap();
        // x is at a7 and g1, o at a1 and g7
        assert_eq!(g.square_name(42), "a1");
        assert_eq!(g.square_name(6), "g7");
        assert_eq!(p.parse_move(&g, "b6"), Some(Move::clone_to(g.parse_square("b6").unwrap())));
        assert!(p.is_legal(&g, p.parse_move(&g, "a7c5").unwrap()));
        assert!(!p.is_legal(&g, p.parse_move(&g, "a7d4").unwrap()));
        assert!(!p.is_legal(&g, p.parse_move(&g, "c3").unwrap()));
        let m = p.parse_move(&g, "a7a6").unwrap();
        assert_eq!(g.move_name(m), "a6");
    }

    #[test]
    fn capture_and_swap() {
        let f = Fen::parse("7/7/7/2o4/7/1x5/7 x 0 1").unwrap();
        let (g, p) = f.to_pos().unwrap();
        let q = p.play(&g, p.parse_move(&g, "c3").unwrap());
        // o turns into x: x now has 3 pieces, o none; o is to move
        assert_eq!((q.opp.count_ones(), q.me.count_ones(), q.stm), (3, 0, 1));
        assert!(q.game_over(&g));
    }
}
