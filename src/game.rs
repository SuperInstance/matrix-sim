//! Scripted display game: the Opera Game (Morphy, Paris 1858), 17 moves = 34 plies.
//!
//! Castling is split into a king half-move and a rook half-move, so the ply count
//! is 34 instead of 33 half-moves. This is a display script, not a rules engine;
//! a test re-checks the scripted piece placement after every ply.

use crate::board::{sq, Move, Position};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ply {
    pub mv: Move,
    pub black: bool,
}

pub const fn w(from: u8, to: u8) -> Ply {
    Ply {
        mv: Move::normal(from, to),
        black: false,
    }
}

pub const fn b(from: u8, to: u8) -> Ply {
    Ply {
        mv: Move::normal(from, to),
        black: true,
    }
}

pub const OPERA: [Ply; 34] = [
    w(sq(4, 1), sq(4, 3)), // 1. e4
    b(sq(4, 6), sq(4, 4)), // 1... e5
    w(sq(6, 0), sq(5, 2)), // 2. Nf3
    b(sq(3, 6), sq(3, 5)), // 2... d6
    w(sq(3, 1), sq(3, 3)), // 3. d4
    b(sq(2, 7), sq(6, 3)), // 3... Bg4
    w(sq(3, 3), sq(4, 4)), // 4. dxe5
    b(sq(6, 3), sq(5, 2)), // 4... Bxf3
    w(sq(3, 0), sq(5, 2)), // 5. Qxf3
    b(sq(3, 5), sq(4, 4)), // 5... dxe5
    w(sq(5, 0), sq(2, 3)), // 6. Bc4
    b(sq(6, 7), sq(5, 5)), // 6... Nf6
    w(sq(5, 2), sq(1, 2)), // 7. Qb3
    b(sq(3, 7), sq(4, 6)), // 7... Qe7
    w(sq(1, 0), sq(2, 2)), // 8. Nc3
    b(sq(2, 6), sq(2, 5)), // 8... c6
    w(sq(2, 0), sq(6, 3)), // 9. Bg5
    b(sq(1, 6), sq(1, 4)), // 9... b5
    w(sq(2, 2), sq(1, 4)), // 10. Nxb5
    b(sq(2, 5), sq(1, 4)), // 10... cxb5
    w(sq(2, 3), sq(1, 4)), // 11. Bxb5+
    b(sq(1, 7), sq(3, 5)), // 11... Nbd7
    w(sq(4, 0), sq(2, 0)), // 12. O-O-O: king e1-c1
    w(sq(0, 0), sq(3, 0)), // 12. O-O-O: rook a1-d1
    b(sq(0, 7), sq(3, 7)), // 12... Rd8
    w(sq(3, 0), sq(3, 5)), // 13. Rxd7
    b(sq(3, 7), sq(3, 5)), // 13... Rxd7
    w(sq(7, 0), sq(3, 0)), // 14. Rd1
    b(sq(4, 6), sq(4, 5)), // 14... Qe6
    w(sq(1, 4), sq(3, 5)), // 15. Bxd7+
    b(sq(5, 5), sq(3, 5)), // 15... Nxd7
    w(sq(1, 2), sq(1, 7)), // 16. Qb8+
    b(sq(3, 5), sq(1, 7)), // 16... Nxb8
    w(sq(3, 0), sq(3, 7)), // 17. Rd8#
];

/// The fixture position used for the side-by-side strips: after 12...Rd8.
/// It contains 12 of the 13 square states (every state except a white knight;
/// both white knights were captured by ply 20). The code strips cover all 13.
pub const FIXTURE_PLIES: usize = 25;

pub fn position_after(plies: usize) -> Position {
    let mut pos = Position::initial();
    for ply in OPERA.iter().take(plies.min(OPERA.len())) {
        pos.apply_move(&ply.mv);
    }
    pos
}

pub fn fixture() -> Position {
    position_after(FIXTURE_PLIES)
}

/// True if Black is to move after `plies` scripted plies. Uses the side of the
/// next scripted ply so split castling (two white plies in a row) stays correct.
pub fn side_to_move_after(plies: usize) -> bool {
    match OPERA.get(plies) {
        Some(next) => next.black,
        None => OPERA.last().map(|p| !p.black).unwrap_or(false),
    }
}
