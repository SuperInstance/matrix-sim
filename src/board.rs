//! Chess position model: 64 squares, 13 states (empty + 6 piece kinds x 2 colours).
//!
//! State encoding: 0 = empty, 1..=6 = white P,N,B,R,Q,K, 7..=12 = black P,N,B,R,Q,K.
//! Square index = rank * 8 + file with a1 = 0, h8 = 63.
//! This is a display model, not a rules engine: moves are not legality-checked.

pub const STATES: usize = 13;
pub const EMPTY: u8 = 0;
pub const PAWN: u8 = 1;
pub const KNIGHT: u8 = 2;
pub const BISHOP: u8 = 3;
pub const ROOK: u8 = 4;
pub const QUEEN: u8 = 5;
pub const KING: u8 = 6;

pub const fn sq(file: u8, rank: u8) -> u8 {
    rank * 8 + file
}

pub fn file_of(sq: usize) -> usize {
    sq & 7
}

pub fn rank_of(sq: usize) -> usize {
    sq >> 3
}

pub const fn white(kind: u8) -> u8 {
    kind
}

pub const fn black(kind: u8) -> u8 {
    6 + kind
}

pub fn is_black(state: u8) -> bool {
    state > 6
}

pub fn kind_of(state: u8) -> u8 {
    if state > 6 {
        state - 6
    } else {
        state
    }
}

pub const STATE_NAMES: [&str; STATES] = [
    "empty", "wP", "wN", "wB", "wR", "wQ", "wK", "bP", "bN", "bB", "bR", "bQ", "bK",
];

pub fn state_name(state: u8) -> &'static str {
    STATE_NAMES[(state as usize).min(STATES - 1)]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Move {
    pub from: u8,
    pub to: u8,
    /// 0 = no promotion, otherwise the promoted piece kind (KNIGHT..=QUEEN).
    pub promo: u8,
}

impl Move {
    pub const fn normal(from: u8, to: u8) -> Move {
        Move { from, to, promo: 0 }
    }

    pub const fn promotion(from: u8, to: u8, kind: u8) -> Move {
        Move {
            from,
            to,
            promo: kind,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Position {
    pub squares: [u8; 64],
}

impl Position {
    pub const fn empty() -> Position {
        Position {
            squares: [EMPTY; 64],
        }
    }

    /// Standard chess starting position, rank-major from a1.
    pub const fn initial() -> Position {
        Position {
            squares: [
                ROOK,
                KNIGHT,
                BISHOP,
                QUEEN,
                KING,
                BISHOP,
                KNIGHT,
                ROOK, // rank 1
                PAWN,
                PAWN,
                PAWN,
                PAWN,
                PAWN,
                PAWN,
                PAWN,
                PAWN, // rank 2
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY, // rank 3
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY, // rank 4
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY, // rank 5
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY,
                EMPTY, // rank 6
                black(PAWN),
                black(PAWN),
                black(PAWN),
                black(PAWN), // rank 7
                black(PAWN),
                black(PAWN),
                black(PAWN),
                black(PAWN), // rank 7
                black(ROOK),
                black(KNIGHT),
                black(BISHOP),
                black(QUEEN), // rank 8
                black(KING),
                black(BISHOP),
                black(KNIGHT),
                black(ROOK), // rank 8
            ],
        }
    }

    pub fn at(&self, sq: u8) -> u8 {
        self.squares[sq as usize]
    }

    pub fn set(&mut self, sq: u8, state: u8) {
        self.squares[sq as usize] = state;
    }

    /// Apply a move without legality checking; a capture is simply an overwrite.
    pub fn apply_move(&mut self, mv: &Move) {
        let piece = self.squares[mv.from as usize];
        self.squares[mv.from as usize] = EMPTY;
        let placed = if mv.promo != 0 {
            let kind = mv.promo.min(KING);
            if is_black(piece) {
                black(kind)
            } else {
                white(kind)
            }
        } else {
            piece
        };
        self.squares[mv.to as usize] = placed;
    }

    pub fn occupancy(&self) -> u32 {
        self.squares.iter().filter(|&&s| s != EMPTY).count() as u32
    }

    /// Naive material balance in centipawns (white positive, black negative).
    pub fn material_cp(&self) -> i32 {
        const VALUE: [i32; 7] = [0, 100, 300, 300, 500, 900, 0];
        let mut total = 0i32;
        for &s in self.squares.iter() {
            let v = VALUE[kind_of(s) as usize];
            if is_black(s) {
                total -= v;
            } else {
                total += v;
            }
        }
        total
    }

    pub fn counts(&self) -> [u16; STATES] {
        let mut counts = [0u16; STATES];
        for &s in self.squares.iter() {
            counts[(s as usize).min(STATES - 1)] += 1;
        }
        counts
    }

    pub fn digest(&self) -> u64 {
        crate::hash::fnv64(&self.squares)
    }
}
