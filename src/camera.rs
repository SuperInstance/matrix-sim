//! Roving spotlight camera: 8 x 13 viewport over a 16 x 16 virtual canvas (Q8.8).

pub const CANVAS_W: usize = 16;
pub const CANVAS_H: usize = 16;
pub const VIEW_W: usize = 8;
pub const VIEW_H: usize = 13;
pub const CAM_X_MAX: i32 = (CANVAS_W - VIEW_W) as i32; // 8
pub const CAM_Y_MAX: i32 = (CANVAS_H - VIEW_H) as i32; // 3
/// Pan speed limit: 2 canvas pixels per frame, in Q8.8.
pub const PAN_SPEED_Q: i32 = 2 << 8;

/// The six viewport positions (top-left offsets) whose union shows all 64 squares
/// fully at least once. x in {0,4,8} covers files 0..3, 2..5, 4..7;
/// y in {0,3} covers square rows 0..5 and 2..7 (rows 0..7 in total).
pub const TOUR_STOPS: [(i32, i32); 6] = [(0, 0), (4, 0), (8, 0), (8, 3), (4, 3), (0, 3)];

pub fn tour_stops() -> [(i32, i32); 6] {
    TOUR_STOPS
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Camera {
    pub x_q: i32,
    pub y_q: i32,
    pub tx_q: i32,
    pub ty_q: i32,
}

impl Camera {
    /// Top-left viewport at canvas (0, 0), at rest.
    pub const fn home() -> Camera {
        Camera {
            x_q: 0,
            y_q: 0,
            tx_q: 0,
            ty_q: 0,
        }
    }

    /// Viewport top-left in whole canvas pixels (Q8.8 floor; coordinates are non-negative).
    pub fn x(&self) -> i32 {
        self.x_q >> 8
    }

    pub fn y(&self) -> i32 {
        self.y_q >> 8
    }

    pub fn point_at(&mut self, px: i32, py: i32) {
        let cx = px.clamp(0, CAM_X_MAX);
        let cy = py.clamp(0, CAM_Y_MAX);
        self.tx_q = cx << 8;
        self.ty_q = cy << 8;
    }

    /// Point at a square (0..63, a1 = 0) so its 2x2 cell sits as close to the
    /// viewport centre as the clamped pan range allows.
    pub fn point_at_square(&mut self, sq: usize) {
        let file = (sq & 7) as i32;
        let rank = (sq >> 3) as i32;
        let cell_x = 2 * file;
        let cell_y = 2 * (7 - rank);
        self.point_at(
            cell_x + 1 - (VIEW_W as i32) / 2,
            cell_y + 1 - (VIEW_H as i32) / 2,
        );
    }

    pub fn at_target(&self) -> bool {
        self.x_q == self.tx_q && self.y_q == self.ty_q
    }

    /// Move toward the target by at most PAN_SPEED_Q per axis. Returns true if moved.
    pub fn step(&mut self) -> bool {
        let dx = self.tx_q - self.x_q;
        let dy = self.ty_q - self.y_q;
        if dx == 0 && dy == 0 {
            return false;
        }
        self.x_q += dx.clamp(-PAN_SPEED_Q, PAN_SPEED_Q);
        self.y_q += dy.clamp(-PAN_SPEED_Q, PAN_SPEED_Q);
        true
    }
}
