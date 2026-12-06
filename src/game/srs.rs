//! SRS wall kick tables (design_spec §7). Offsets are (dx, dy) with y UP.

use super::piece::{PieceKind, Rotation};

type Kicks = [(i32, i32); 5];

const JLSTZ: [Kicks; 8] = [
    [(0, 0), (-1, 0), (-1, 1), (0, -2), (-1, -2)], // 0->R
    [(0, 0), (1, 0), (1, -1), (0, 2), (1, 2)],     // R->0
    [(0, 0), (1, 0), (1, -1), (0, 2), (1, 2)],     // R->2
    [(0, 0), (-1, 0), (-1, 1), (0, -2), (-1, -2)], // 2->R
    [(0, 0), (1, 0), (1, 1), (0, -2), (1, -2)],    // 2->L
    [(0, 0), (-1, 0), (-1, -1), (0, 2), (-1, 2)],  // L->2
    [(0, 0), (-1, 0), (-1, -1), (0, 2), (-1, 2)],  // L->0
    [(0, 0), (1, 0), (1, 1), (0, -2), (1, -2)],    // 0->L
];

const I: [Kicks; 8] = [
    [(0, 0), (-2, 0), (1, 0), (-2, -1), (1, 2)], // 0->R
    [(0, 0), (2, 0), (-1, 0), (2, 1), (-1, -2)], // R->0
    [(0, 0), (-1, 0), (2, 0), (-1, 2), (2, -1)], // R->2
    [(0, 0), (1, 0), (-2, 0), (1, -2), (-2, 1)], // 2->R
    [(0, 0), (2, 0), (-1, 0), (2, 1), (-1, -2)], // 2->L
    [(0, 0), (-2, 0), (1, 0), (-2, -1), (1, 2)], // L->2
    [(0, 0), (1, 0), (-2, 0), (1, -2), (-2, 1)], // L->0
    [(0, 0), (-1, 0), (2, 0), (-1, 2), (2, -1)], // 0->L
];

fn transition_index(from: Rotation, to: Rotation) -> usize {
    use Rotation::*;
    match (from, to) {
        (Spawn, Right) => 0,
        (Right, Spawn) => 1,
        (Right, Two) => 2,
        (Two, Right) => 3,
        (Two, Left) => 4,
        (Left, Two) => 5,
        (Left, Spawn) => 6,
        (Spawn, Left) => 7,
        _ => panic!("invalid SRS transition {from:?} -> {to:?}"),
    }
}

/// Kick tests to try in order for a rotation.
pub fn kicks(kind: PieceKind, from: Rotation, to: Rotation) -> &'static [(i32, i32)] {
    match kind {
        PieceKind::O => &[(0, 0)],
        PieceKind::I => &I[transition_index(from, to)],
        _ => &JLSTZ[transition_index(from, to)],
    }
}
