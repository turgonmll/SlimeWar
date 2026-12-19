//! Training positions from self-play (claude-datagen) and the symmetries of
//! the 7x7 board used to multiply them.

/// One position: x's and o's pieces, the side to move, the search score
/// (side to move's view, centipawns) and the game's result for x
/// (+1 won, 0 draw, -1 lost).
#[derive(Clone, Copy, Debug)]
pub struct Record {
    pub x: u64,
    pub o: u64,
    pub stm: u8,
    pub result: i8,
    pub score: i16,
}

pub const RECORD_BYTES: usize = 20;

impl Record {
    pub fn to_bytes(&self) -> [u8; RECORD_BYTES] {
        let mut b = [0u8; RECORD_BYTES];
        b[0..8].copy_from_slice(&self.x.to_le_bytes());
        b[8..16].copy_from_slice(&self.o.to_le_bytes());
        b[16] = self.stm;
        b[17] = self.result as u8;
        b[18..20].copy_from_slice(&self.score.to_le_bytes());
        b
    }

    pub fn from_bytes(b: &[u8]) -> Record {
        Record {
            x: u64::from_le_bytes(b[0..8].try_into().unwrap()),
            o: u64::from_le_bytes(b[8..16].try_into().unwrap()),
            stm: b[16],
            result: b[17] as i8,
            score: i16::from_le_bytes(b[18..20].try_into().unwrap()),
        }
    }

    /// Pieces of the side to move and of the other side.
    pub fn sides(&self) -> (u64, u64) {
        if self.stm == 0 { (self.x, self.o) } else { (self.o, self.x) }
    }

    /// The result for the side to move.
    pub fn stm_result(&self) -> i8 {
        if self.stm == 0 { self.result } else { -self.result }
    }
}

pub fn read_file(path: &str) -> std::io::Result<Vec<Record>> {
    let bytes = std::fs::read(path)?;
    Ok(bytes.chunks_exact(RECORD_BYTES).map(Record::from_bytes).collect())
}

/// The 8 symmetries of an n x n board as square permutations.
pub fn symmetries(n: usize) -> Vec<Vec<usize>> {
    (0..8)
        .map(|t| {
            (0..n * n)
                .map(|s| {
                    let (r, c) = (s / n, s % n);
                    let (r, c) = if t & 4 != 0 { (c, r) } else { (r, c) };
                    let r = if t & 1 != 0 { n - 1 - r } else { r };
                    let c = if t & 2 != 0 { n - 1 - c } else { c };
                    r * n + c
                })
                .collect()
        })
        .collect()
}

pub fn permute(b: u64, perm: &[usize]) -> u64 {
    let mut out = 0;
    let mut b = b;
    while b != 0 {
        let s = b.trailing_zeros() as usize;
        out |= 1 << perm[s];
        b &= b - 1;
    }
    out
}
