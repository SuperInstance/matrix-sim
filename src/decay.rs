//! Additive decay layer for trails/ripples on the 16 x 16 virtual canvas.
//!
//! A pixel is drawn on when `level >= TRAIL_THRESHOLD`. The layer is seeded only
//! from the protocol (move squares and camera focus squares), never from canvas
//! content, so a protocol-aware decoder can predict it exactly.

pub const CANVAS_PIXELS: usize = 256;
pub const CANVAS_W: usize = 16;
pub const DECAY_MAX: u8 = 15;
pub const TRAIL_THRESHOLD: u8 = 4;

#[derive(Clone, Copy)]
pub struct DecayLayer {
    pub level: [u8; CANVAS_PIXELS],
}

impl Default for DecayLayer {
    fn default() -> DecayLayer {
        DecayLayer::new()
    }
}

impl DecayLayer {
    pub const fn new() -> DecayLayer {
        DecayLayer {
            level: [0; CANVAS_PIXELS],
        }
    }

    fn raise(&mut self, x: i32, y: i32, strength: u8) {
        if x < 0 || y < 0 || x >= CANVAS_W as i32 || y >= CANVAS_W as i32 {
            return;
        }
        if strength > DECAY_MAX {
            return;
        }
        let i = y as usize * CANVAS_W + x as usize;
        if strength > self.level[i] {
            self.level[i] = strength;
        }
    }

    /// Square cell (ring 0 = strength, ring 1 = strength-5, ring 2 = strength-10),
    /// Chebyshev rings measured from the 2x2 cell of `sq`.
    pub fn seed_ripple(&mut self, sq: usize, strength: u8) {
        let cx = 2 * ((sq & 7) as i32);
        let cy = 2 * ((7 - (sq >> 3)) as i32);
        for dy in -2i32..4 {
            for dx in -2i32..4 {
                let ring_x: i32 = if dx < 0 {
                    -dx
                } else if dx > 1 {
                    dx - 1
                } else {
                    0
                };
                let ring_y: i32 = if dy < 0 {
                    -dy
                } else if dy > 1 {
                    dy - 1
                } else {
                    0
                };
                let ring = ring_x.max(ring_y) as u8;
                let s = strength.saturating_sub(5 * ring);
                if s > 0 {
                    self.raise(cx + dx, cy + dy, s);
                }
            }
        }
    }

    /// Ring 1 = strength, ring 2 = strength-5; never covers the square's own cell.
    pub fn seed_ring(&mut self, sq: usize, strength: u8) {
        let cx = 2 * ((sq & 7) as i32);
        let cy = 2 * ((7 - (sq >> 3)) as i32);
        for dy in -2i32..4 {
            for dx in -2i32..4 {
                let ring_x: i32 = if dx < 0 {
                    -dx
                } else if dx > 1 {
                    dx - 1
                } else {
                    0
                };
                let ring_y: i32 = if dy < 0 {
                    -dy
                } else if dy > 1 {
                    dy - 1
                } else {
                    0
                };
                let ring = ring_x.max(ring_y) as u8;
                if ring == 0 {
                    continue;
                }
                let s = strength.saturating_sub(5 * (ring - 1));
                if s > 0 {
                    self.raise(cx + dx, cy + dy, s);
                }
            }
        }
    }

    /// One step of linear decay (saturating at 0).
    pub fn decay(&mut self) {
        for v in self.level.iter_mut() {
            *v = v.saturating_sub(1);
        }
    }

    pub fn is_lit(&self, x: usize, y: usize) -> bool {
        self.level[y * CANVAS_W + x] >= TRAIL_THRESHOLD
    }

    pub fn lit_count(&self) -> u32 {
        self.level.iter().filter(|&&v| v >= TRAIL_THRESHOLD).count() as u32
    }
}
