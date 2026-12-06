//! Attack table (design_spec §17.1).

use super::scoring::SpinKind;

const COMBO_TABLE: [u32; 13] = [0, 0, 1, 1, 1, 2, 2, 3, 3, 4, 4, 4, 5];
pub const MAX_GARBAGE_PER_LOCK: u32 = 8;

/// Lines sent to the opponent for one lock. `combo` is 0 for the first clear.
/// `combo_ratio` (percent, §39) scales only the combo bonus, rounded.
pub fn attack(lines: u32, spin: SpinKind, back_to_back: bool, combo: i32, perfect_clear: bool, combo_ratio: u32) -> u32 {
    if lines == 0 {
        return 0;
    }
    let base = match (spin, lines) {
        (SpinKind::None, 1) => 0,
        (SpinKind::None, 2) => 1,
        (SpinKind::None, 3) => 2,
        (SpinKind::None, _) => 4,
        (SpinKind::Mini, 1) => 0,
        (SpinKind::Mini, _) => 1,
        (SpinKind::Full, 1) => 2,
        (SpinKind::Full, 2) => 4,
        (SpinKind::Full, _) => 6,
    };
    let combo_bonus = COMBO_TABLE[(combo.max(0) as usize).min(COMBO_TABLE.len() - 1)];
    let combo_bonus = (combo_bonus * combo_ratio + 50) / 100;
    base + back_to_back as u32 + combo_bonus + if perfect_clear { 10 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    // T15
    #[test]
    fn attack_table() {
        assert_eq!(attack(1, SpinKind::None, false, 0, false, 100), 0);
        assert_eq!(attack(4, SpinKind::None, false, 0, false, 100), 4);
        assert_eq!(attack(4, SpinKind::None, true, 0, false, 100), 5);
        assert_eq!(attack(2, SpinKind::Full, false, 0, false, 100), 4);
        assert_eq!(attack(3, SpinKind::Full, true, 0, false, 100), 7);
        assert_eq!(attack(2, SpinKind::None, false, 2, false, 100), 2);
        assert_eq!(attack(1, SpinKind::None, false, 50, false, 100), 5);
        assert_eq!(attack(4, SpinKind::None, false, 0, true, 100), 14);
        assert_eq!(attack(0, SpinKind::Full, true, 3, false, 100), 0);
    }

    // T37
    #[test]
    fn combo_ratio_scales_only_combo_bonus() {
        // combo 5 -> bonus 2
        assert_eq!(attack(2, SpinKind::None, false, 5, false, 100), 1 + 2);
        assert_eq!(attack(2, SpinKind::None, false, 5, false, 0), 1);
        assert_eq!(attack(2, SpinKind::None, false, 5, false, 200), 1 + 4);
        // 150 % of 1 = 1.5 -> rounds to 2
        assert_eq!(attack(1, SpinKind::None, false, 2, false, 150), 2);
        // B2B and perfect clear unaffected
        assert_eq!(attack(4, SpinKind::None, true, 0, true, 0), 4 + 1 + 10);
    }
}
