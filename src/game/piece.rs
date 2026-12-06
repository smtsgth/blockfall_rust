//! Tetromino kinds, shapes and rotation states (design_spec §5).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PieceKind {
    I,
    O,
    T,
    S,
    Z,
    J,
    L,
}

impl PieceKind {
    pub const ALL: [PieceKind; 7] = [
        PieceKind::I,
        PieceKind::O,
        PieceKind::T,
        PieceKind::S,
        PieceKind::Z,
        PieceKind::J,
        PieceKind::L,
    ];

    /// Bounding box size used for SRS rotation.
    pub fn box_size(self) -> i32 {
        match self {
            PieceKind::I => 4,
            PieceKind::O => 4,
            _ => 3,
        }
    }

    /// Cells of spawn state (state 0) inside the bounding box, y pointing DOWN.
    fn spawn_cells(self) -> [(i32, i32); 4] {
        match self {
            PieceKind::I => [(0, 1), (1, 1), (2, 1), (3, 1)],
            PieceKind::O => [(1, 0), (2, 0), (1, 1), (2, 1)],
            PieceKind::T => [(1, 0), (0, 1), (1, 1), (2, 1)],
            PieceKind::S => [(1, 0), (2, 0), (0, 1), (1, 1)],
            PieceKind::Z => [(0, 0), (1, 0), (1, 1), (2, 1)],
            PieceKind::J => [(0, 0), (0, 1), (1, 1), (2, 1)],
            PieceKind::L => [(2, 0), (0, 1), (1, 1), (2, 1)],
        }
    }

    /// Cells for a rotation state (0..4) inside the box, y pointing DOWN.
    pub fn cells(self, rot: Rotation) -> [(i32, i32); 4] {
        let mut cells = self.spawn_cells();
        if self == PieceKind::O {
            return cells;
        }
        let n = self.box_size();
        for _ in 0..rot.index() {
            for c in cells.iter_mut() {
                *c = (n - 1 - c.1, c.0);
            }
        }
        cells
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rotation {
    Spawn,
    Right,
    Two,
    Left,
}

impl Rotation {
    pub fn index(self) -> usize {
        match self {
            Rotation::Spawn => 0,
            Rotation::Right => 1,
            Rotation::Two => 2,
            Rotation::Left => 3,
        }
    }

    pub fn from_index(i: usize) -> Rotation {
        match i % 4 {
            0 => Rotation::Spawn,
            1 => Rotation::Right,
            2 => Rotation::Two,
            _ => Rotation::Left,
        }
    }

    pub fn cw(self) -> Rotation {
        Rotation::from_index(self.index() + 1)
    }

    pub fn ccw(self) -> Rotation {
        Rotation::from_index(self.index() + 3)
    }
}

/// A piece placed on the board. `x`,`y` is the TOP-LEFT of the bounding box
/// in board coordinates (board y points UP).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub kind: PieceKind,
    pub rot: Rotation,
    pub x: i32,
    pub y: i32,
}

impl Piece {
    #[cfg(test)]
    pub const SPAWN_X: i32 = 3;
    #[cfg(test)]
    pub const SPAWN_Y: i32 = 21;

    /// Spawn on the default 10-wide / 20-visible field.
    #[cfg(test)]
    pub fn spawn(kind: PieceKind) -> Piece {
        Self::spawn_for(kind, 10, 20)
    }

    /// Spawn position for any field size (design_spec §26):
    /// x = floor((width - box) / 2), box top at y = visible + 1.
    pub fn spawn_for(kind: PieceKind, width: i32, visible: i32) -> Piece {
        Piece { kind, rot: Rotation::Spawn, x: (width - kind.box_size()) / 2, y: visible + 1 }
    }

    /// Absolute board cells (y up).
    pub fn cells(&self) -> [(i32, i32); 4] {
        let mut out = self.kind.cells(self.rot);
        for c in out.iter_mut() {
            *c = (self.x + c.0, self.y - c.1);
        }
        out
    }

    pub fn moved(&self, dx: i32, dy: i32) -> Piece {
        Piece {
            x: self.x + dx,
            y: self.y + dy,
            ..*self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(mut v: [(i32, i32); 4]) -> [(i32, i32); 4] {
        v.sort();
        v
    }

    // T02
    #[test]
    fn t_rotation_states_match_srs() {
        let t = PieceKind::T;
        assert_eq!(sorted(t.cells(Rotation::Right)), sorted([(1, 0), (1, 1), (2, 1), (1, 2)]));
        assert_eq!(sorted(t.cells(Rotation::Two)), sorted([(0, 1), (1, 1), (2, 1), (1, 2)]));
        assert_eq!(sorted(t.cells(Rotation::Left)), sorted([(1, 0), (0, 1), (1, 1), (1, 2)]));
    }

    #[test]
    fn i_rotation_states_match_srs() {
        let i = PieceKind::I;
        assert_eq!(sorted(i.cells(Rotation::Right)), sorted([(2, 0), (2, 1), (2, 2), (2, 3)]));
        assert_eq!(sorted(i.cells(Rotation::Two)), sorted([(0, 2), (1, 2), (2, 2), (3, 2)]));
        assert_eq!(sorted(i.cells(Rotation::Left)), sorted([(1, 0), (1, 1), (1, 2), (1, 3)]));
    }

    #[test]
    fn spawn_columns_follow_guideline() {
        // I: columns 4-7 (x 3..=6) row 21 (y 20); O: columns 5-6 (x 4,5)
        let i = Piece::spawn(PieceKind::I).cells();
        assert!(i.iter().all(|&(_, y)| y == 20));
        assert_eq!(i.iter().map(|c| c.0).min(), Some(3));
        assert_eq!(i.iter().map(|c| c.0).max(), Some(6));
        let o = Piece::spawn(PieceKind::O).cells();
        assert_eq!(o.iter().map(|c| c.0).min(), Some(4));
        assert_eq!(o.iter().map(|c| c.0).max(), Some(5));
        let t = Piece::spawn(PieceKind::T).cells();
        assert_eq!(t.iter().map(|c| c.0).min(), Some(3));
        assert_eq!(t.iter().map(|c| c.0).max(), Some(5));
        assert!(t.iter().all(|&(_, y)| y == 20 || y == 21));
        assert_eq!(Piece::spawn(PieceKind::T).x, Piece::SPAWN_X);
        assert_eq!(Piece::spawn(PieceKind::T).y, Piece::SPAWN_Y);
    }

    // T23
    #[test]
    fn spawn_centered_on_custom_width() {
        let p = Piece::spawn_for(PieceKind::T, 6, 12);
        assert_eq!((p.x, p.y), (1, 13));
        let i = Piece::spawn_for(PieceKind::I, 4, 10);
        assert_eq!(i.cells().iter().map(|c| c.0).min(), Some(0));
        assert_eq!(i.cells().iter().map(|c| c.0).max(), Some(3));
    }
}
