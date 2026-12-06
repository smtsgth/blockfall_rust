//! Playfield (design_spec §4, §10.1, §17, §26). y=0 is the bottom row.
//! Default 10 wide, 20 visible rows, 40 rows total; size is configurable.

use super::piece::{Piece, PieceKind};

pub const DEFAULT_WIDTH: i32 = 10;
pub const DEFAULT_VISIBLE: i32 = 20;
/// Rows above the visible area.
pub const BUFFER_ROWS: i32 = 20;
pub const MIN_WIDTH: i32 = 4;
pub const MAX_WIDTH: i32 = 20;
pub const MIN_VISIBLE: i32 = 10;
pub const MAX_VISIBLE: i32 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Mino(PieceKind),
    Garbage,
}

pub type Row = Vec<Option<Block>>;

#[derive(Clone, Debug)]
pub struct Board {
    width: i32,
    visible: i32,
    rows: Vec<Row>,
}

impl Default for Board {
    fn default() -> Self {
        Self::new()
    }
}

impl Board {
    pub fn new() -> Board {
        Self::with_size(DEFAULT_WIDTH, DEFAULT_VISIBLE)
    }

    pub fn with_size(width: i32, visible: i32) -> Board {
        let width = width.clamp(MIN_WIDTH, MAX_WIDTH);
        let visible = visible.clamp(MIN_VISIBLE, MAX_VISIBLE);
        Board { width, visible, rows: vec![vec![None; width as usize]; (visible + BUFFER_ROWS) as usize] }
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn visible(&self) -> i32 {
        self.visible
    }

    pub fn height(&self) -> i32 {
        self.rows.len() as i32
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        (0..self.width).contains(&x) && (0..self.height()).contains(&y)
    }

    pub fn get(&self, x: i32, y: i32) -> Option<Block> {
        if self.in_bounds(x, y) {
            self.rows[y as usize][x as usize]
        } else {
            None
        }
    }

    pub fn set_block(&mut self, x: i32, y: i32, v: Option<Block>) {
        if self.in_bounds(x, y) {
            self.rows[y as usize][x as usize] = v;
        }
    }

    /// Convenience for tests and placing minos.
    pub fn set(&mut self, x: i32, y: i32, v: Option<PieceKind>) {
        self.set_block(x, y, v.map(Block::Mino));
    }

    /// Out of bounds counts as occupied (walls, floor, ceiling).
    pub fn is_occupied(&self, x: i32, y: i32) -> bool {
        !self.in_bounds(x, y) || self.rows[y as usize][x as usize].is_some()
    }

    pub fn collides(&self, piece: &Piece) -> bool {
        piece.cells().iter().any(|&(x, y)| self.is_occupied(x, y))
    }

    pub fn place(&mut self, piece: &Piece) {
        for (x, y) in piece.cells() {
            self.set(x, y, Some(piece.kind));
        }
    }

    pub fn row(&self, y: i32) -> &Row {
        &self.rows[y as usize]
    }

    /// Indices (y) of full rows, bottom first.
    pub fn full_rows(&self) -> Vec<i32> {
        (0..self.height()).filter(|&y| self.rows[y as usize].iter().all(|c| c.is_some())).collect()
    }

    /// Removes full rows, shifts above rows down, returns the removed row indices.
    pub fn clear_lines(&mut self) -> Vec<i32> {
        let full = self.full_rows();
        if !full.is_empty() {
            self.rows.retain(|row| row.iter().any(|c| c.is_none()));
            let w = self.width as usize;
            self.rows.extend(std::iter::repeat_n(vec![None; w], full.len()));
        }
        full
    }

    /// Pushes `n` garbage rows from the bottom with a hole at `hole_x`.
    /// Returns true if any block was pushed past the top (top out).
    pub fn add_garbage(&mut self, n: u32, hole_x: i32) -> bool {
        let h = self.rows.len();
        let n = (n as usize).min(h);
        let overflow = self.rows[h - n..].iter().any(|row| row.iter().any(|c| c.is_some()));
        let mut row: Row = vec![Some(Block::Garbage); self.width as usize];
        row[hole_x.clamp(0, self.width - 1) as usize] = None;
        self.rows.truncate(h - n);
        for _ in 0..n {
            self.rows.insert(0, row.clone());
        }
        overflow
    }

    pub fn is_empty(&self) -> bool {
        self.rows.iter().all(|row| row.iter().all(|c| c.is_none()))
    }

    /// Height of each column (0 = empty column).
    pub fn column_heights(&self) -> Vec<i32> {
        (0..self.width as usize)
            .map(|x| (0..self.height()).rev().find(|&y| self.rows[y as usize][x].is_some()).map_or(0, |y| y + 1))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // T05
    #[test]
    fn clear_lines_shifts_rows_down() {
        let mut b = Board::new();
        for x in 0..b.width() {
            b.set(x, 0, Some(PieceKind::I));
            b.set(x, 2, Some(PieceKind::O));
        }
        b.set(4, 1, Some(PieceKind::T));
        b.set(7, 3, Some(PieceKind::Z));
        assert_eq!(b.clear_lines(), vec![0, 2]);
        assert_eq!(b.get(4, 0), Some(Block::Mino(PieceKind::T)));
        assert_eq!(b.get(7, 1), Some(Block::Mino(PieceKind::Z)));
        assert_eq!(b.get(0, 0), None);
        assert_eq!(b.get(7, 3), None);
        assert_eq!(b.height(), 40);
    }

    #[test]
    fn walls_are_occupied() {
        let b = Board::new();
        assert!(b.is_occupied(-1, 0));
        assert!(b.is_occupied(b.width(), 0));
        assert!(b.is_occupied(0, -1));
        assert!(!b.is_occupied(0, 0));
    }

    #[test]
    fn garbage_pushes_up_with_hole() {
        let mut b = Board::new();
        b.set(5, 0, Some(PieceKind::T));
        assert!(!b.add_garbage(2, 3));
        assert_eq!(b.get(5, 2), Some(Block::Mino(PieceKind::T)));
        for y in 0..2 {
            assert_eq!(b.get(3, y), None);
            assert_eq!(b.get(0, y), Some(Block::Garbage));
        }
        assert_eq!(b.column_heights()[5], 3);
    }

    // T17
    #[test]
    fn garbage_overflow_detected() {
        let mut b = Board::new();
        let top = b.height() - 1;
        b.set(0, top, Some(PieceKind::I));
        assert!(b.add_garbage(1, 0));
    }

    // T23
    #[test]
    fn custom_sizes() {
        let mut b = Board::with_size(6, 12);
        assert_eq!((b.width(), b.visible(), b.height()), (6, 12, 32));
        for x in 0..6 {
            b.set(x, 0, Some(PieceKind::O));
        }
        assert_eq!(b.clear_lines(), vec![0]);
        assert!(b.is_empty());
        let clamped = Board::with_size(100, 1);
        assert_eq!((clamped.width(), clamped.visible()), (MAX_WIDTH, MIN_VISIBLE));
    }
}
