//! Horizontal auto-repeat (DAS/ARR) handling (design_spec §13.1).
//! Pure logic: the caller feeds key states, this returns signed step counts.

pub const DAS_SECONDS: f64 = 0.167;
pub const ARR_SECONDS: f64 = 0.033;

#[derive(Clone, Debug)]
pub struct AutoShift {
    das: f64,
    arr: f64,
    /// -1 left, +1 right, 0 none
    dir: i32,
    timer: f64,
    charged: bool,
    repeat_acc: f64,
}

/// Raw key state for one frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct ShiftKeys {
    pub left_down: bool,
    pub right_down: bool,
    pub left_pressed: bool,
    pub right_pressed: bool,
}

impl Default for AutoShift {
    fn default() -> Self {
        Self::new(DAS_SECONDS, ARR_SECONDS)
    }
}

impl AutoShift {
    pub fn new(das: f64, arr: f64) -> AutoShift {
        AutoShift {
            das,
            arr,
            dir: 0,
            timer: 0.0,
            charged: false,
            repeat_acc: 0.0,
        }
    }

    fn start(&mut self, dir: i32) {
        self.dir = dir;
        self.timer = 0.0;
        self.charged = false;
        self.repeat_acc = 0.0;
    }

    /// Returns signed number of cells to move this frame.
    pub fn update(&mut self, keys: ShiftKeys, dt: f64) -> i32 {
        // New press: last pressed wins, immediate single step.
        if keys.right_pressed {
            self.start(1);
            return 1;
        }
        if keys.left_pressed {
            self.start(-1);
            return -1;
        }

        let held = |d: i32| if d < 0 { keys.left_down } else { keys.right_down };
        if self.dir != 0 && !held(self.dir) {
            // Active key released: fall back to the other key if held (DAS restarts).
            let other = -self.dir;
            if held(other) {
                self.start(other);
            } else {
                self.start(0);
            }
            return 0;
        }
        if self.dir == 0 {
            return 0;
        }

        let mut steps = 0;
        if !self.charged {
            self.timer += dt;
            if self.timer >= self.das {
                self.charged = true;
                steps += 1;
                self.repeat_acc = self.timer - self.das;
            }
        } else {
            self.repeat_acc += dt;
        }
        if self.charged {
            while self.repeat_acc >= self.arr {
                self.repeat_acc -= self.arr;
                steps += 1;
                if self.arr <= 0.0 {
                    // ARR 0 = move to the wall instantly
                    steps = crate::game::board::MAX_WIDTH;
                    break;
                }
            }
        }
        steps * self.dir
    }
}

use crate::game::FrameInput;
use macroquad::input::{is_key_down, is_key_pressed, KeyCode};

/// Per-player key assignment (design_spec §13, §16.1).
#[derive(Clone, Debug)]
pub struct KeyMap {
    pub left: Vec<KeyCode>,
    pub right: Vec<KeyCode>,
    pub soft: Vec<KeyCode>,
    pub hard: Vec<KeyCode>,
    pub cw: Vec<KeyCode>,
    pub ccw: Vec<KeyCode>,
    pub hold: Vec<KeyCode>,
}

impl KeyMap {
    /// Single player / VS AI layout.
    pub fn standard() -> KeyMap {
        use KeyCode::*;
        KeyMap {
            left: vec![Left],
            right: vec![Right],
            soft: vec![Down],
            hard: vec![Space],
            cw: vec![Up, X],
            ccw: vec![Z, LeftControl, RightControl],
            hold: vec![LeftShift, RightShift, C],
        }
    }

    /// Left player in VS 2P.
    pub fn versus_p1() -> KeyMap {
        use KeyCode::*;
        KeyMap { left: vec![A], right: vec![D], soft: vec![S], hard: vec![W], cw: vec![E], ccw: vec![Q], hold: vec![Tab, LeftShift] }
    }

    /// Right player in VS 2P.
    pub fn versus_p2() -> KeyMap {
        use KeyCode::*;
        KeyMap {
            left: vec![Left],
            right: vec![Right],
            soft: vec![Down],
            hard: vec![Up],
            cw: vec![Period],
            ccw: vec![Comma],
            hold: vec![Slash, RightShift],
        }
    }
}

fn any_down(keys: &[KeyCode]) -> bool {
    keys.iter().any(|&k| is_key_down(k))
}

fn any_pressed(keys: &[KeyCode]) -> bool {
    keys.iter().any(|&k| is_key_pressed(k))
}

pub struct HumanController {
    pub map: KeyMap,
    shift: AutoShift,
}

impl HumanController {
    pub fn new(map: KeyMap, das_ms: u32, arr_ms: u32) -> HumanController {
        HumanController { map, shift: AutoShift::new(das_ms as f64 / 1000.0, arr_ms as f64 / 1000.0) }
    }

    /// Change DAS/ARR (mid-game, §38).
    pub fn set_timing(&mut self, das_ms: u32, arr_ms: u32) {
        self.shift = AutoShift::new(das_ms as f64 / 1000.0, arr_ms as f64 / 1000.0);
    }

    pub fn read(&mut self, dt: f64) -> FrameInput {
        let m = &self.map;
        let keys = ShiftKeys {
            left_down: any_down(&m.left),
            right_down: any_down(&m.right),
            left_pressed: any_pressed(&m.left),
            right_pressed: any_pressed(&m.right),
        };
        FrameInput {
            shift: self.shift.update(keys, dt),
            soft_drop: any_down(&m.soft),
            hard_drop: any_pressed(&m.hard),
            rotate_cw: any_pressed(&m.cw),
            rotate_ccw: any_pressed(&m.ccw),
            hold: any_pressed(&m.hold),
        }
    }
}

// ------------------------------------------------------------ menu key repeat

/// Hold time before a menu key starts repeating, and the repeat interval.
pub const MENU_REPEAT_DELAY: f64 = 0.35;
pub const MENU_REPEAT_RATE: f64 = 0.07;

/// Auto-repeat for one menu key (pure logic).
#[derive(Clone, Copy, Debug, Default)]
pub struct RepeatKey {
    held: f64,
    acc: f64,
}

impl RepeatKey {
    /// Returns true when the key should act this frame.
    pub fn step(&mut self, down: bool, pressed: bool, dt: f64) -> bool {
        if pressed {
            self.held = 0.0;
            self.acc = 0.0;
            return true;
        }
        if !down {
            self.held = 0.0;
            return false;
        }
        let before = self.held;
        self.held += dt;
        if before < MENU_REPEAT_DELAY && self.held >= MENU_REPEAT_DELAY {
            self.acc = 0.0;
            return true;
        }
        if self.held > MENU_REPEAT_DELAY {
            self.acc += dt;
            if self.acc >= MENU_REPEAT_RATE {
                self.acc -= MENU_REPEAT_RATE;
                return true;
            }
        }
        false
    }
}

/// Up/down/left/right for menus, with key repeat while held.
#[derive(Clone, Copy, Debug, Default)]
pub struct Nav {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
}

#[derive(Default)]
pub struct MenuNav {
    keys: [RepeatKey; 4],
}

impl MenuNav {
    pub fn update(&mut self, dt: f64) -> Nav {
        let groups: [&[KeyCode]; 4] =
            [&[KeyCode::Up, KeyCode::W], &[KeyCode::Down, KeyCode::S], &[KeyCode::Left, KeyCode::A], &[KeyCode::Right, KeyCode::D]];
        let mut fired = [false; 4];
        for (i, keys) in groups.iter().enumerate() {
            fired[i] = self.keys[i].step(any_down(keys), any_pressed(keys), dt);
        }
        Nav { up: fired[0], down: fired[1], left: fired[2], right: fired[3] }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn menu_key_repeats_while_held() {
        let mut k = super::RepeatKey::default();
        let dt = 0.01;
        assert!(k.step(true, true, dt)); // initial press
        let mut fires = 0;
        // hold for 1 second: first repeat at 0.35 s, then every 0.07 s
        for _ in 0..100 {
            if k.step(true, false, dt) {
                fires += 1;
            }
        }
        assert!((9..=11).contains(&fires), "fires {fires}");
        // release stops it
        assert!(!k.step(false, false, dt));
        let mut any = false;
        for _ in 0..20 {
            any |= k.step(true, false, dt);
        }
        assert!(!any, "should wait for the delay again");
    }

    use super::*;

    const DT: f64 = 0.03125;

    fn right_held() -> ShiftKeys {
        ShiftKeys { right_down: true, ..Default::default() }
    }

    // T13
    #[test]
    fn das_then_arr() {
        let mut a = AutoShift::new(0.125, 0.0625);
        let press = ShiftKeys { right_down: true, right_pressed: true, ..Default::default() };
        assert_eq!(a.update(press, DT), 1);
        assert_eq!(a.update(right_held(), DT), 0); // t=1/32
        assert_eq!(a.update(right_held(), DT), 0); // 2/32
        assert_eq!(a.update(right_held(), DT), 0); // 3/32
        assert_eq!(a.update(right_held(), DT), 1); // 4/32 = DAS
        assert_eq!(a.update(right_held(), DT), 0);
        assert_eq!(a.update(right_held(), DT), 1); // +ARR
    }

    #[test]
    fn last_pressed_direction_wins() {
        let mut a = AutoShift::new(0.125, 0.0625);
        let lp = ShiftKeys { left_down: true, left_pressed: true, ..Default::default() };
        assert_eq!(a.update(lp, DT), -1);
        let rp = ShiftKeys { left_down: true, right_down: true, right_pressed: true, ..Default::default() };
        assert_eq!(a.update(rp, DT), 1);
        let both = ShiftKeys { left_down: true, right_down: true, ..Default::default() };
        assert_eq!(a.update(both, DT), 0);
        // release right -> fall back to left, DAS restarts (no immediate move)
        let left = ShiftKeys { left_down: true, ..Default::default() };
        assert_eq!(a.update(left, DT), 0);
        let mut total = 0;
        for _ in 0..4 {
            total += a.update(left, DT);
        }
        assert_eq!(total, -1);
    }

    #[test]
    fn release_stops() {
        let mut a = AutoShift::new(0.125, 0.0625);
        let press = ShiftKeys { right_down: true, right_pressed: true, ..Default::default() };
        a.update(press, DT);
        for _ in 0..10 {
            a.update(ShiftKeys::default(), DT);
        }
        assert_eq!(a.update(ShiftKeys::default(), 1.0), 0);
    }
}
