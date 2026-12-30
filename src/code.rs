//! Per-square piece-identity codes for a binary pixel.
//!
//! 13 states must be distinguished per square: empty + 6 piece kinds x 2 colours.
//! Temporal codes drive the pixel on/off over frames; `Spatial2x2` uses the four
//! pixels of a 2x2 canvas cell (mode B/C spotlight only).

pub const STATE_COUNT: u8 = 13;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PieceCode {
    /// 4-frame binary word, LSB-first: bit = (state >> (frame % 4)) & 1.
    Binary4,
    /// 12-frame period: state s in 1..=12 pulses at frame slot s-1; empty never pulses.
    Pulse12,
    /// 13-frame thermometer: state s is on for the first s frames of the period.
    Thermo13,
    /// Variable-length Huffman prefix code over initial-position state frequencies.
    HuffmanVar,
    /// 1-frame 2x2 spatial cell (4 pixels = 4-bit word = state; 13 of 16 patterns used).
    Spatial2x2,
}

pub const TEMPORAL_CODES: [PieceCode; 4] = [
    PieceCode::Binary4,
    PieceCode::Pulse12,
    PieceCode::Thermo13,
    PieceCode::HuffmanVar,
];

/// Huffman table derived from the initial-position state frequencies
/// (empty 32, pawns 8+8, N/B/R 2 each, Q/K 1 each = 64 squares).
/// Format: (state, code length in frames, code bits MSB-first in the low `len` bits).
/// A test proves this equals `build_huffman_table()` byte for byte.
pub const HUFFMAN: [(u8, u8, u8); 13] = [
    (0, 1, 0),
    (1, 3, 4),
    (2, 5, 24),
    (3, 5, 25),
    (4, 5, 26),
    (5, 6, 60),
    (6, 6, 61),
    (7, 3, 5),
    (8, 5, 27),
    (9, 5, 28),
    (10, 5, 29),
    (11, 6, 62),
    (12, 6, 63),
];

pub fn huffman_entry(state: u8) -> (u8, u8) {
    let (_, len, code) = HUFFMAN[(state as usize).min(12)];
    (len, code)
}

/// Deterministic Huffman builder: repeatedly merge the two lowest-weight active
/// nodes (ties broken by lowest node index); left child = 0, right child = 1.
pub fn build_huffman_table() -> [(u8, u8, u8); 13] {
    #[derive(Clone, Copy)]
    struct Node {
        weight: u32,
        parent: i16,
    }
    let counts = crate::board::Position::initial().counts();
    let mut nodes = [Node {
        weight: 0,
        parent: -1,
    }; 26];
    let mut child_bit = [0u8; 26];
    let mut active = [false; 26];
    for (s, node) in nodes.iter_mut().enumerate().take(13) {
        node.weight = u32::from(counts[s]);
        active[s] = true;
    }
    for step in 0..12usize {
        let idx = 13 + step;
        let mut a: Option<usize> = None;
        for i in 0..idx {
            if active[i]
                && (a.is_none() || (nodes[i].weight, i) < (nodes[a.unwrap()].weight, a.unwrap()))
            {
                a = Some(i);
            }
        }
        let ai = a.unwrap();
        let mut b: Option<usize> = None;
        for i in 0..idx {
            if i != ai
                && active[i]
                && (b.is_none() || (nodes[i].weight, i) < (nodes[b.unwrap()].weight, b.unwrap()))
            {
                b = Some(i);
            }
        }
        let bi = b.unwrap();
        nodes[ai].parent = idx as i16;
        nodes[bi].parent = idx as i16;
        child_bit[ai] = 0;
        child_bit[bi] = 1;
        active[ai] = false;
        active[bi] = false;
        active[idx] = true;
        nodes[idx] = Node {
            weight: nodes[ai].weight + nodes[bi].weight,
            parent: -1,
        };
    }
    let mut out = [(0u8, 0u8, 0u8); 13];
    for (s, slot) in out.iter_mut().enumerate() {
        let mut len = 0u8;
        let mut code = 0u8;
        let mut cur = s;
        while nodes[cur].parent >= 0 {
            code |= child_bit[cur] << len;
            len += 1;
            cur = nodes[cur].parent as usize;
        }
        *slot = (s as u8, len, code);
    }
    out
}

impl PieceCode {
    pub fn name(self) -> &'static str {
        match self {
            PieceCode::Binary4 => "binary4",
            PieceCode::Pulse12 => "pulse12",
            PieceCode::Thermo13 => "thermo13",
            PieceCode::HuffmanVar => "huffman",
            PieceCode::Spatial2x2 => "spatial2x2",
        }
    }

    /// Frames per code period; 0 for the variable-length Huffman stream.
    pub fn period(self) -> u32 {
        match self {
            PieceCode::Binary4 => 4,
            PieceCode::Pulse12 => 12,
            PieceCode::Thermo13 => 13,
            PieceCode::HuffmanVar => 0,
            PieceCode::Spatial2x2 => 1,
        }
    }

    /// Bits per square per frame: 1 for temporal codes, 4 for the 2x2 spatial cell.
    pub fn bits_per_frame(self) -> u8 {
        if self.uses_spatial_cell() {
            4
        } else {
            1
        }
    }

    pub fn uses_spatial_cell(self) -> bool {
        self == PieceCode::Spatial2x2
    }

    /// Temporal on/off bit for a square in `state` at `frame`.
    /// For `Spatial2x2` this returns bit 0 of the cell pattern (not used for rendering).
    pub fn temporal_bit(self, state: u8, frame: u32) -> bool {
        let s = state.min(STATE_COUNT - 1);
        match self {
            PieceCode::Binary4 => (s >> (frame % 4)) & 1 == 1,
            PieceCode::Pulse12 => s != 0 && frame % 12 == u32::from(s - 1),
            PieceCode::Thermo13 => u32::from(s) > frame % 13,
            PieceCode::HuffmanVar => {
                let (len, code) = huffman_entry(s);
                let k = (frame % u32::from(len)) as u8;
                (code >> (len - 1 - k)) & 1 == 1
            }
            PieceCode::Spatial2x2 => s & 1 == 1,
        }
    }

    /// 4-bit pattern for a 2x2 cell (bit0 = top-left, bit1 = top-right,
    /// bit2 = bottom-left, bit3 = bottom-right). Temporal codes broadcast their
    /// current bit to all 4 pixels; `Spatial2x2` writes the state itself.
    pub fn cell_pattern(self, state: u8, frame: u32) -> u8 {
        let s = state.min(STATE_COUNT - 1);
        if self.uses_spatial_cell() {
            s
        } else if self.temporal_bit(s, frame) {
            0x0F
        } else {
            0
        }
    }

    /// Decode a 4-bit word (Binary4 phase word or Spatial2x2 cell pattern).
    /// Words 13..=15 are invalid; the decoder keeps the previous known state.
    pub fn decode_4bit_word(self, word: u8) -> Option<u8> {
        if word < STATE_COUNT {
            Some(word)
        } else {
            None
        }
    }
}
