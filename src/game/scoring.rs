//! Score, level, B2B, combo, gravity (design_spec §8.1, §11).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpinKind {
    None,
    Mini,
    Full,
}

/// Result of one lock, used for scoring and the on-screen action label.
#[derive(Clone, Debug, PartialEq)]
pub struct ClearEvent {
    pub lines: u32,
    pub spin: SpinKind,
    pub back_to_back: bool,
    pub combo: i32,
    pub perfect_clear: bool,
    pub points: u64,
}

impl ClearEvent {
    pub fn label(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.back_to_back {
            out.push("BACK-TO-BACK".to_string());
        }
        // §40: line counts are shown as x1..x4
        let lines = if self.lines > 0 { format!("x{}", self.lines) } else { String::new() };
        let main = match self.spin {
            SpinKind::Full => format!("T-SPIN {lines}"),
            SpinKind::Mini => format!("T-SPIN MINI {lines}"),
            SpinKind::None => lines.to_string(),
        };
        let main = main.trim().to_string();
        if !main.is_empty() {
            out.push(main);
        }
        // the combo count is shown by the separate combo panel (§41)
        if self.perfect_clear {
            out.push("PERFECT CLEAR".to_string());
        }
        out
    }
}

pub const LINES_PER_LEVEL: u32 = 10;
pub const MAX_LEVEL: u32 = 15;
pub const MARATHON_LINES: u32 = LINES_PER_LEVEL * MAX_LEVEL;

#[derive(Clone, Debug)]
pub struct Scoring {
    pub score: u64,
    pub lines: u32,
    pub level: u32,
    /// -1 = no combo running
    pub combo: i32,
    pub b2b_active: bool,
    start_level: u32,
    level_progression: bool,
}

impl Default for Scoring {
    fn default() -> Self {
        Self::new()
    }
}

impl Scoring {
    pub fn new() -> Scoring {
        Self::with_level(1, true)
    }

    pub fn with_level(start_level: u32, level_progression: bool) -> Scoring {
        let start_level = start_level.clamp(1, MAX_LEVEL);
        Scoring {
            score: 0,
            lines: 0,
            level: start_level,
            combo: -1,
            b2b_active: false,
            start_level,
            level_progression,
        }
    }

    /// Seconds per row at the given level.
    pub fn gravity_seconds(level: u32) -> f64 {
        let l = level.max(1) as f64;
        (0.8 - (l - 1.0) * 0.007).powf(l - 1.0)
    }

    pub fn add_soft_drop(&mut self, rows: u32) {
        self.score += rows as u64;
    }

    pub fn add_hard_drop(&mut self, rows: u32) {
        self.score += 2 * rows as u64;
    }

    fn base_points(lines: u32, spin: SpinKind) -> u64 {
        match (spin, lines) {
            (SpinKind::None, 0) => 0,
            (SpinKind::None, 1) => 100,
            (SpinKind::None, 2) => 300,
            (SpinKind::None, 3) => 500,
            (SpinKind::None, _) => 800,
            (SpinKind::Mini, 0) => 100,
            (SpinKind::Mini, 1) => 200,
            (SpinKind::Mini, _) => 400,
            (SpinKind::Full, 0) => 400,
            (SpinKind::Full, 1) => 800,
            (SpinKind::Full, 2) => 1200,
            (SpinKind::Full, _) => 1600,
        }
    }

    /// Apply one piece lock. Returns the event for display.
    pub fn on_lock(&mut self, lines: u32, spin: SpinKind, perfect_clear: bool) -> ClearEvent {
        let level = self.level as u64;
        let difficult = lines == 4 || (spin != SpinKind::None && lines > 0);
        let mut points = Self::base_points(lines, spin) * level;
        let mut back_to_back = false;

        if lines > 0 {
            if difficult {
                if self.b2b_active {
                    back_to_back = true;
                    points = points * 3 / 2;
                }
                self.b2b_active = true;
            } else {
                self.b2b_active = false;
            }
            self.combo += 1;
            if self.combo >= 1 {
                points += 50 * self.combo as u64 * level;
            }
            if perfect_clear {
                let bonus = match lines {
                    1 => 800,
                    2 => 1200,
                    3 => 1800,
                    _ if back_to_back => 3200,
                    _ => 2000,
                };
                points += bonus * level;
            }
            self.lines += lines;
            if self.level_progression {
                self.level = (self.start_level + self.lines / LINES_PER_LEVEL).min(MAX_LEVEL);
            }
        } else {
            self.combo = -1;
        }

        self.score += points;
        ClearEvent {
            lines,
            spin,
            back_to_back,
            combo: self.combo.max(0),
            perfect_clear,
            points,
        }
    }

    pub fn marathon_complete(&self) -> bool {
        self.lines >= MARATHON_LINES
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // T10
    #[test]
    fn tetris_b2b_and_combo() {
        let mut s = Scoring::new();
        let e1 = s.on_lock(4, SpinKind::None, false);
        assert_eq!(e1.points, 800);
        assert!(!e1.back_to_back);
        // second tetris: 800*1.5 + combo1 50
        let e2 = s.on_lock(4, SpinKind::None, false);
        assert!(e2.back_to_back);
        assert_eq!(e2.points, 1200 + 50);
        // single breaks B2B, combo 2
        let e3 = s.on_lock(1, SpinKind::None, false);
        assert!(!e3.back_to_back);
        assert_eq!(e3.points, (100 + 100) * s.level as u64);
        assert!(!s.b2b_active);
        // no line resets combo
        s.on_lock(0, SpinKind::None, false);
        assert_eq!(s.combo, -1);
    }

    #[test]
    fn tspin_without_lines_keeps_b2b() {
        let mut s = Scoring::new();
        s.on_lock(4, SpinKind::None, false);
        let e = s.on_lock(0, SpinKind::Full, false);
        assert_eq!(e.points, 400);
        assert!(s.b2b_active);
        let e = s.on_lock(2, SpinKind::Full, false);
        assert!(e.back_to_back);
        assert_eq!(e.points, 1800);
    }

    #[test]
    fn perfect_clear_bonus() {
        let mut s = Scoring::new();
        let e = s.on_lock(4, SpinKind::None, true);
        assert_eq!(e.points, 800 + 2000);
    }

    // T14
    #[test]
    fn gravity_and_level_up() {
        assert!((Scoring::gravity_seconds(1) - 1.0).abs() < 1e-9);
        assert!((Scoring::gravity_seconds(2) - 0.793).abs() < 1e-9);
        assert!(Scoring::gravity_seconds(15) < 0.01);
        let mut s = Scoring::new();
        for _ in 0..9 {
            s.on_lock(1, SpinKind::None, false);
        }
        assert_eq!(s.level, 1);
        s.on_lock(1, SpinKind::None, false);
        assert_eq!(s.level, 2);
    }

    // T38
    #[test]
    fn labels_use_multiplier_notation() {
        let mut s = Scoring::new();
        assert_eq!(s.on_lock(1, SpinKind::None, false).label(), vec!["x1"]);
        assert_eq!(s.on_lock(4, SpinKind::None, false).label(), vec!["x4"]);
        assert_eq!(s.on_lock(2, SpinKind::Full, false).label(), vec!["BACK-TO-BACK", "T-SPIN x2"]);
        assert_eq!(s.on_lock(1, SpinKind::Mini, false).label(), vec!["BACK-TO-BACK", "T-SPIN MINI x1"]);
        assert_eq!(s.on_lock(0, SpinKind::Full, false).label(), vec!["T-SPIN"]);
    }
}
