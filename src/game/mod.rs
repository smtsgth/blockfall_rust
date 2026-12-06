//! Game state machine (design_spec §3.1, §5.3, §8–§12, §17).

pub mod bag;
pub mod board;
pub mod garbage;
pub mod piece;
pub mod scoring;
pub mod srs;

use bag::{Bag, Rng};
use board::{Board, Row};
use piece::{Piece, PieceKind, Rotation};
use scoring::{ClearEvent, Scoring, SpinKind};

pub const LOCK_DELAY: f64 = 0.5;
pub const MAX_LOCK_RESETS: u32 = 15;
pub const SOFT_DROP_FACTOR: f64 = 20.0;
pub const EVENT_DISPLAY_SECONDS: f64 = 1.5;

/// Logical input for one frame (produced by `input.rs` or the AI).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameInput {
    /// Signed number of horizontal steps (negative = left).
    pub shift: i32,
    pub soft_drop: bool,
    pub hard_drop: bool,
    pub rotate_cw: bool,
    pub rotate_ccw: bool,
    pub hold: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GameConfig {
    pub start_level: u32,
    pub level_progression: bool,
    /// End the game as "Cleared" after 150 lines.
    pub marathon_goal: bool,
    /// Field width in columns (design_spec §26).
    pub width: i32,
    /// Visible rows (design_spec §26).
    pub visible: i32,
    /// Seconds before received garbage becomes insertable (design_spec §30).
    pub garbage_delay: f64,
    /// Number of HOLD slots, 0 (disabled) ..= 5 (design_spec §36).
    pub hold_slots: usize,
    /// Percent applied to the combo garbage bonus (design_spec §39).
    pub combo_ratio: u32,
}

/// Seconds the combo panel stays after a combo ends (design_spec §41).
pub const COMBO_LINGER: f64 = 5.0;

/// Combo panel contents (design_spec §41).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ComboDisplay {
    /// Number of consecutive clears in the streak (1 = a single clear so far)
    pub clears: u32,
    /// Total lines cleared during the streak
    pub lines: u32,
    /// None while the streak is running; Some(seconds left) after it ended
    pub linger: Option<f64>,
}

pub const MAX_HOLD_SLOTS: usize = 5;

impl GameConfig {
    pub fn marathon() -> GameConfig {
        GameConfig { start_level: 1, level_progression: true, marathon_goal: true, width: board::DEFAULT_WIDTH, visible: board::DEFAULT_VISIBLE, garbage_delay: 0.0, hold_slots: 1, combo_ratio: 100 }
    }

    pub fn versus(level: u32) -> GameConfig {
        GameConfig { start_level: level, level_progression: false, marathon_goal: false, width: board::DEFAULT_WIDTH, visible: board::DEFAULT_VISIBLE, garbage_delay: 0.0, hold_slots: 1, combo_ratio: 100 }
    }

    pub fn with_combo_ratio(mut self, percent: u32) -> GameConfig {
        self.combo_ratio = percent;
        self
    }

    pub fn with_hold_slots(mut self, n: usize) -> GameConfig {
        self.hold_slots = n.min(MAX_HOLD_SLOTS);
        self
    }

    pub fn with_garbage_delay(mut self, seconds: f64) -> GameConfig {
        self.garbage_delay = seconds.max(0.0);
        self
    }

    pub fn with_field(mut self, width: i32, visible: i32) -> GameConfig {
        self.width = width;
        self.visible = visible;
        self
    }
}

/// Things that happened, for sound / visual effects / attack routing (§24).
#[derive(Clone, Debug, PartialEq)]
pub enum GameEvent {
    Shift,
    Rotate,
    Hold,
    HardDrop { kind: PieceKind, cells: [(i32, i32); 4], rows: u32 },
    Lock,
    LineClear { rows: Vec<i32>, kinds: Vec<Row>, event: ClearEvent },
    TSpinNoLines,
    LevelUp(u32),
    Attack(u32),
    GarbageIn(u32),
    TopOut,
    Cleared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Playing,
    BlockOut,
    LockOut,
    Cleared,
}

pub struct Game {
    pub board: Board,
    bag: Bag,
    pub current: Piece,
    /// Held pieces, oldest first (up to config.hold_slots).
    pub hold: std::collections::VecDeque<PieceKind>,
    pub hold_used: bool,
    pub scoring: Scoring,
    pub phase: Phase,
    pub config: GameConfig,
    /// Incremented every time a new piece appears (spawn or hold swap).
    pub piece_id: u64,
    /// Garbage waiting to be inserted, oldest first: (lines, seconds until ready) (§17.2, §30).
    pending: std::collections::VecDeque<(u32, f64)>,
    /// Attack produced and not yet collected by the session.
    pub outgoing: u32,
    garbage_rng: Rng,
    gravity_acc: f64,
    lock_timer: f64,
    lock_resets: u32,
    lowest_y: i32,
    last_move_rotation: bool,
    last_kick_index: usize,
    /// Most recent clear/T-spin event and remaining display time.
    pub event: Option<(ClearEvent, f64)>,
    events: Vec<GameEvent>,
    /// Combo panel (§41)
    pub combo: Option<ComboDisplay>,
}

impl Game {
    #[cfg(test)]
    pub fn new(seed: u64) -> Game {
        Self::with_config(seed, GameConfig::marathon())
    }

    pub fn with_config(seed: u64, config: GameConfig) -> Game {
        let mut bag = Bag::new(seed);
        let first = bag.next();
        let board = Board::with_size(config.width, config.visible);
        let current = Piece::spawn_for(first, board.width(), board.visible());
        let mut g = Game {
            board,
            bag,
            current,
            hold: std::collections::VecDeque::new(),
            hold_used: false,
            scoring: Scoring::with_level(config.start_level, config.level_progression),
            phase: Phase::Playing,
            config,
            piece_id: 0,
            pending: std::collections::VecDeque::new(),
            outgoing: 0,
            garbage_rng: Rng::new(seed ^ 0xA5A5_5A5A_DEAD_BEEF),
            gravity_acc: 0.0,
            lock_timer: 0.0,
            lock_resets: 0,
            lowest_y: current.y,
            last_move_rotation: false,
            last_kick_index: 0,
            event: None,
            events: Vec::new(),
            combo: None,
        };
        g.spawn(first);
        g
    }

    pub fn is_over(&self) -> bool {
        self.phase != Phase::Playing
    }

    pub fn topped_out(&self) -> bool {
        matches!(self.phase, Phase::BlockOut | Phase::LockOut)
    }

    pub fn preview(&self) -> impl Iterator<Item = PieceKind> + '_ {
        self.bag.preview()
    }

    /// The next `n` pieces in real 7-bag order (the first ones are the NEXT queue).
    pub fn upcoming(&self, n: usize) -> Vec<PieceKind> {
        let mut bag = self.bag.clone();
        (0..n).map(|_| bag.next()).collect()
    }

    pub fn take_events(&mut self) -> Vec<GameEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn take_outgoing(&mut self) -> u32 {
        std::mem::take(&mut self.outgoing)
    }

    pub fn receive_garbage(&mut self, n: u32) {
        if n > 0 {
            self.pending.push_back((n, self.config.garbage_delay));
        }
    }

    /// All garbage waiting (ready + still delayed).
    pub fn pending_total(&self) -> u32 {
        self.pending.iter().map(|c| c.0).sum()
    }

    /// Garbage whose delay has elapsed and that will be inserted on the next non-clearing lock.
    pub fn pending_ready(&self) -> u32 {
        self.pending.iter().filter(|c| c.1 <= 0.0).map(|c| c.0).sum()
    }

    /// Cancel up to `n` pending lines, oldest first. Returns lines cancelled.
    fn cancel_pending(&mut self, mut n: u32) -> u32 {
        let mut done = 0;
        while n > 0 {
            let Some(front) = self.pending.front_mut() else { break };
            let k = front.0.min(n);
            front.0 -= k;
            n -= k;
            done += k;
            if front.0 == 0 {
                self.pending.pop_front();
            }
        }
        done
    }

    /// Remove up to `max` ready lines (oldest first) for insertion.
    fn take_ready(&mut self, max: u32) -> u32 {
        let mut taken = 0;
        while taken < max {
            let Some(front) = self.pending.front_mut() else { break };
            if front.1 > 0.0 {
                break;
            }
            let k = front.0.min(max - taken);
            front.0 -= k;
            taken += k;
            if front.0 == 0 {
                self.pending.pop_front();
            }
        }
        taken
    }

    /// Spawn a piece at the guideline position and drop it one row if possible.
    pub(crate) fn spawn(&mut self, kind: PieceKind) {
        self.piece_id += 1;
        self.current = Piece::spawn_for(kind, self.board.width(), self.board.visible());
        self.gravity_acc = 0.0;
        self.lock_timer = 0.0;
        self.lock_resets = 0;
        self.last_move_rotation = false;
        self.last_kick_index = 0;
        if self.board.collides(&self.current) {
            self.phase = Phase::BlockOut;
            self.events.push(GameEvent::TopOut);
            return;
        }
        let down = self.current.moved(0, -1);
        if !self.board.collides(&down) {
            self.current = down;
        }
        self.lowest_y = self.current.y;
    }

    pub fn on_ground(&self) -> bool {
        self.board.collides(&self.current.moved(0, -1))
    }

    pub fn ghost(&self) -> Piece {
        drop_position(&self.board, self.current)
    }

    /// Called after a successful move/rotation (extended placement, §8.5).
    fn after_manipulation(&mut self, was_on_ground: bool) {
        if self.current.y < self.lowest_y {
            self.lowest_y = self.current.y;
            self.lock_resets = 0;
            self.lock_timer = 0.0;
        }
        if was_on_ground || self.on_ground() {
            if self.lock_resets < MAX_LOCK_RESETS {
                self.lock_timer = 0.0;
            }
            self.lock_resets = (self.lock_resets + 1).min(MAX_LOCK_RESETS);
        }
    }

    pub fn try_shift(&mut self, dx: i32) -> bool {
        let cand = self.current.moved(dx, 0);
        if self.board.collides(&cand) {
            return false;
        }
        let was = self.on_ground();
        self.current = cand;
        self.last_move_rotation = false;
        self.after_manipulation(was);
        self.events.push(GameEvent::Shift);
        true
    }

    fn try_drop_one(&mut self) -> bool {
        let cand = self.current.moved(0, -1);
        if self.board.collides(&cand) {
            return false;
        }
        self.current = cand;
        self.last_move_rotation = false;
        if self.current.y < self.lowest_y {
            self.lowest_y = self.current.y;
            self.lock_resets = 0;
            self.lock_timer = 0.0;
        }
        true
    }

    pub fn try_rotate(&mut self, clockwise: bool) -> bool {
        let was = self.on_ground();
        match rotate_piece(&self.board, self.current, clockwise) {
            Some((p, kick)) => {
                self.current = p;
                self.last_move_rotation = true;
                self.last_kick_index = kick;
                self.after_manipulation(was);
                self.events.push(GameEvent::Rotate);
                true
            }
            None => false,
        }
    }

    /// HOLD with 0..=5 slots (design_spec §36). While slots are free the current
    /// piece is stored and the next piece comes from the queue; once full, the
    /// oldest held piece comes out. With 1 slot this is the guideline hold.
    pub fn do_hold(&mut self) -> bool {
        if self.hold_used || self.config.hold_slots == 0 {
            return false;
        }
        self.hold_used = true;
        let cur = self.current.kind;
        let next = if self.hold.len() >= self.config.hold_slots {
            self.hold.pop_front().expect("hold is full")
        } else {
            self.bag.next()
        };
        self.hold.push_back(cur);
        self.events.push(GameEvent::Hold);
        self.spawn(next);
        true
    }

    pub fn hard_drop(&mut self) {
        let start = self.current;
        let mut rows = 0;
        while self.try_drop_one() {
            rows += 1;
        }
        self.scoring.add_hard_drop(rows);
        self.events.push(GameEvent::HardDrop { kind: start.kind, cells: start.cells(), rows });
        self.lock();
    }

    /// 3-corner T-spin detection (§10.2). Must be called before line clear.
    fn detect_spin(&self) -> SpinKind {
        let p = &self.current;
        if p.kind != PieceKind::T || !self.last_move_rotation {
            return SpinKind::None;
        }
        let occ = |cx: i32, cy: i32| self.board.is_occupied(p.x + cx, p.y - cy);
        let corners = [(0, 0), (2, 0), (0, 2), (2, 2)];
        let count = corners.iter().filter(|&&(x, y)| occ(x, y)).count();
        if count < 3 {
            return SpinKind::None;
        }
        let front: [(i32, i32); 2] = match p.rot {
            Rotation::Spawn => [(0, 0), (2, 0)],
            Rotation::Right => [(2, 0), (2, 2)],
            Rotation::Two => [(0, 2), (2, 2)],
            Rotation::Left => [(0, 0), (0, 2)],
        };
        if front.iter().all(|&(x, y)| occ(x, y)) || self.last_kick_index == 4 {
            SpinKind::Full
        } else {
            SpinKind::Mini
        }
    }

    fn lock(&mut self) {
        let spin = self.detect_spin();
        let piece = self.current;
        self.board.place(&piece);
        self.events.push(GameEvent::Lock);
        if piece.cells().iter().all(|&(_, y)| y >= self.board.visible()) {
            self.phase = Phase::LockOut;
            self.events.push(GameEvent::TopOut);
            return;
        }
        let full = self.board.full_rows();
        let kinds: Vec<Row> = full.iter().map(|&y| self.board.row(y).clone()).collect();
        let rows = self.board.clear_lines();
        let lines = rows.len() as u32;
        let perfect = lines > 0 && self.board.is_empty();
        let level_before = self.scoring.level;
        let ev = self.scoring.on_lock(lines, spin, perfect);

        if lines > 0 {
            self.events.push(GameEvent::LineClear { rows, kinds, event: ev.clone() });
        } else if spin != SpinKind::None {
            self.events.push(GameEvent::TSpinNoLines);
        }
        if lines > 0 || spin != SpinKind::None {
            self.event = Some((ev.clone(), EVENT_DISPLAY_SECONDS));
        }
        if self.scoring.level > level_before {
            self.events.push(GameEvent::LevelUp(self.scoring.level));
        }

        // Attack: cancel own pending garbage first (§17.2)
        // Combo panel (§41)
        if lines > 0 {
            let running = self.combo.filter(|c| c.linger.is_none());
            let (clears, total) = running.map_or((0, 0), |c| (c.clears, c.lines));
            self.combo = Some(ComboDisplay { clears: clears + 1, lines: total + lines, linger: None });
        } else if let Some(c) = &mut self.combo {
            if c.linger.is_none() {
                c.linger = Some(COMBO_LINGER);
            }
        }

        let mut atk = garbage::attack(lines, spin, ev.back_to_back, ev.combo, perfect, self.config.combo_ratio);
        atk -= self.cancel_pending(atk);
        if atk > 0 {
            self.outgoing += atk;
            self.events.push(GameEvent::Attack(atk));
        }

        // Receive garbage on locks without line clears
        let n = if lines == 0 { self.take_ready(garbage::MAX_GARBAGE_PER_LOCK) } else { 0 };
        if n > 0 {
            let hole = self.garbage_rng.below(self.board.width() as usize) as i32;
            let overflow = self.board.add_garbage(n, hole);
            self.events.push(GameEvent::GarbageIn(n));
            if overflow {
                self.phase = Phase::BlockOut;
                self.events.push(GameEvent::TopOut);
                return;
            }
        }

        if self.config.marathon_goal && self.scoring.marathon_complete() {
            self.phase = Phase::Cleared;
            self.events.push(GameEvent::Cleared);
            return;
        }
        self.hold_used = false;
        let next = self.bag.next();
        self.spawn(next);
    }

    pub fn update(&mut self, dt: f64, input: &FrameInput) {
        if let Some((_, t)) = &mut self.event {
            *t -= dt;
            if *t <= 0.0 {
                self.event = None;
            }
        }
        if let Some(ComboDisplay { linger: Some(t), .. }) = &mut self.combo {
            *t -= dt;
            if *t <= 0.0 {
                self.combo = None;
            }
        }
        if self.is_over() {
            return;
        }
        for chunk in self.pending.iter_mut() {
            chunk.1 -= dt;
        }

        if input.hold && self.do_hold() && self.is_over() {
            return;
        }
        if input.rotate_cw {
            self.try_rotate(true);
        }
        if input.rotate_ccw {
            self.try_rotate(false);
        }
        let dir = input.shift.signum();
        for _ in 0..input.shift.abs() {
            if !self.try_shift(dir) {
                break;
            }
        }
        if input.hard_drop {
            self.hard_drop();
            return;
        }

        // Gravity / soft drop (§8.1, §8.2)
        let mut interval = Scoring::gravity_seconds(self.scoring.level);
        if input.soft_drop {
            interval /= SOFT_DROP_FACTOR;
        }
        if self.on_ground() {
            self.gravity_acc = 0.0;
        } else {
            self.gravity_acc += dt;
            while self.gravity_acc >= interval {
                self.gravity_acc -= interval;
                if self.try_drop_one() {
                    if input.soft_drop {
                        self.scoring.add_soft_drop(1);
                    }
                } else {
                    self.gravity_acc = 0.0;
                    break;
                }
            }
        }

        // Lock delay (§8.5)
        if self.on_ground() {
            if self.lock_resets >= MAX_LOCK_RESETS {
                self.lock();
                return;
            }
            self.lock_timer += dt;
            if self.lock_timer >= LOCK_DELAY {
                self.lock();
            }
        }
    }
}

/// SRS rotation with kicks; returns the new piece and kick test index.
pub fn rotate_piece(board: &Board, p: Piece, clockwise: bool) -> Option<(Piece, usize)> {
    let to = if clockwise { p.rot.cw() } else { p.rot.ccw() };
    for (i, &(dx, dy)) in srs::kicks(p.kind, p.rot, to).iter().enumerate() {
        let cand = Piece { rot: to, x: p.x + dx, y: p.y + dy, ..p };
        if !board.collides(&cand) {
            return Some((cand, i));
        }
    }
    None
}

/// Where the piece lands if dropped straight down.
pub fn drop_position(board: &Board, mut p: Piece) -> Piece {
    while !board.collides(&p.moved(0, -1)) {
        p = p.moved(0, -1);
    }
    p
}

/// The piece as it appears right after spawning (incl. the 1-row drop).
pub fn spawn_position(board: &Board, kind: PieceKind) -> Option<Piece> {
    let p = Piece::spawn_for(kind, board.width(), board.visible());
    if board.collides(&p) {
        return None;
    }
    let d = p.moved(0, -1);
    Some(if board.collides(&d) { p } else { d })
}

#[cfg(test)]
mod tests {
    use super::board::Block;
    use super::*;

    fn game_with(kind: PieceKind) -> Game {
        let mut g = Game::new(42);
        g.spawn(kind);
        g
    }

    fn fill_row_except(g: &mut Game, y: i32, holes: &[i32]) {
        for x in 0..g.board.width() {
            if !holes.contains(&x) {
                g.board.set(x, y, Some(PieceKind::O));
            }
        }
    }

    const IDLE: FrameInput = FrameInput {
        shift: 0,
        soft_drop: false,
        hard_drop: false,
        rotate_cw: false,
        rotate_ccw: false,
        hold: false,
    };

    // T06
    #[test]
    fn spawn_drops_one_row_immediately() {
        let g = game_with(PieceKind::T);
        assert_eq!(g.current.y, Piece::SPAWN_Y - 1);
        assert_eq!(g.current.x, Piece::SPAWN_X);
        assert_eq!(g.current.rot, Rotation::Spawn);
    }

    // T07
    #[test]
    fn hard_drop_scores_two_per_row_and_locks() {
        let mut g = game_with(PieceKind::T);
        let dist = (g.current.y - g.ghost().y) as u64;
        assert_eq!(dist, 19);
        g.update(0.0, &FrameInput { hard_drop: true, ..IDLE });
        assert_eq!(g.scoring.score, 2 * dist);
        assert_eq!(g.board.get(4, 1), Some(Block::Mino(PieceKind::T)));
        assert_eq!(g.current.y, Piece::SPAWN_Y - 1);
        let ev = g.take_events();
        assert!(ev.iter().any(|e| matches!(e, GameEvent::HardDrop { rows: 19, .. })));
        assert!(ev.contains(&GameEvent::Lock));
    }

    // T08
    #[test]
    fn lock_delay_half_second() {
        let mut g = game_with(PieceKind::O);
        g.current = g.ghost();
        g.lowest_y = g.current.y;
        g.update(0.49, &IDLE);
        assert!(g.board.is_empty());
        g.update(0.02, &IDLE);
        assert!(!g.board.is_empty());
    }

    #[test]
    fn lock_resets_limited_to_15() {
        let mut g = game_with(PieceKind::O);
        g.current = g.ghost();
        g.lowest_y = g.current.y;
        for i in 0..14 {
            let dir = if i % 2 == 0 { 1 } else { -1 };
            g.update(0.4, &FrameInput { shift: dir, ..IDLE });
            assert!(g.board.is_empty(), "locked early at move {i}");
        }
        // 15th grounded move exhausts resets -> locks immediately
        g.update(0.01, &FrameInput { shift: 1, ..IDLE });
        assert!(!g.board.is_empty());
    }

    // T09
    #[test]
    fn hold_only_once_per_piece() {
        let mut g = game_with(PieceKind::T);
        let first_next = g.preview().next().unwrap();
        assert!(g.do_hold());
        assert_eq!(g.hold.front(), Some(&PieceKind::T));
        assert_eq!(g.current.kind, first_next);
        assert!(!g.do_hold());
        assert_eq!(g.hold.front(), Some(&PieceKind::T));
        g.hard_drop();
        assert!(g.do_hold());
        // swapped piece comes back in spawn state
        assert_eq!(g.current.kind, PieceKind::T);
        assert_eq!(g.current.rot, Rotation::Spawn);
    }

    // T03
    #[test]
    fn i_kicks_off_left_wall() {
        let mut g = game_with(PieceKind::I);
        g.current = Piece { kind: PieceKind::I, rot: Rotation::Right, x: -2, y: 10 };
        assert!(!g.board.collides(&g.current));
        assert!(g.try_rotate(true));
        assert_eq!(g.current.rot, Rotation::Two);
        assert_eq!(g.last_kick_index, 2);
        assert_eq!(g.current.x, 0);
    }

    // T11
    #[test]
    fn tspin_double_detected() {
        let mut g = game_with(PieceKind::T);
        fill_row_except(&mut g, 0, &[4]);
        fill_row_except(&mut g, 1, &[3, 4, 5]);
        g.board.set(3, 2, Some(PieceKind::O));
        g.current = Piece { kind: PieceKind::T, rot: Rotation::Right, x: 3, y: 2 };
        assert!(g.try_rotate(true));
        assert_eq!(g.last_kick_index, 0);
        g.hard_drop();
        let (ev, _) = g.event.clone().unwrap();
        assert_eq!(ev.spin, SpinKind::Full);
        assert_eq!(ev.lines, 2);
        assert_eq!(ev.points, 1200);
        // TSD sends 4 lines
        assert_eq!(g.take_outgoing(), 4);
    }

    #[test]
    fn tspin_mini_detected() {
        let mut g = game_with(PieceKind::T);
        g.board.set(0, 1, Some(PieceKind::O));
        g.current = Piece { kind: PieceKind::T, rot: Rotation::Spawn, x: 0, y: 1 };
        g.last_move_rotation = true;
        g.last_kick_index = 0;
        assert_eq!(g.detect_spin(), SpinKind::Mini);
        g.last_kick_index = 4;
        assert_eq!(g.detect_spin(), SpinKind::Full);
        g.last_move_rotation = false;
        assert_eq!(g.detect_spin(), SpinKind::None);
    }

    // T04
    #[test]
    fn tspin_triple_uses_fifth_kick() {
        let mut g = game_with(PieceKind::T);
        fill_row_except(&mut g, 0, &[4]);
        fill_row_except(&mut g, 1, &[4, 5]);
        fill_row_except(&mut g, 2, &[4]);
        g.board.set(4, 4, Some(PieceKind::O));
        g.current = Piece { kind: PieceKind::T, rot: Rotation::Spawn, x: 4, y: 4 };
        assert!(!g.board.collides(&g.current));
        assert!(g.try_rotate(true));
        assert_eq!(g.last_kick_index, 4);
        assert_eq!((g.current.x, g.current.y), (3, 2));
        g.hard_drop();
        let (ev, _) = g.event.clone().unwrap();
        assert_eq!(ev.spin, SpinKind::Full);
        assert_eq!(ev.lines, 3);
        assert_eq!(ev.points, 1600);
    }

    // T12
    #[test]
    fn block_out_ends_game() {
        let mut g = game_with(PieceKind::T);
        for x in 3..7 {
            for y in 19..22 {
                g.board.set(x, y, Some(PieceKind::O));
            }
        }
        g.spawn(PieceKind::T);
        assert_eq!(g.phase, Phase::BlockOut);
        assert!(g.is_over());
        assert!(g.take_events().contains(&GameEvent::TopOut));
    }

    #[test]
    fn soft_drop_scores_one_per_row() {
        let mut g = game_with(PieceKind::T);
        // level 1: 1s/row normally, 0.05s/row with soft drop
        g.update(0.2, &FrameInput { soft_drop: true, ..IDLE });
        assert!(g.scoring.score >= 3 && g.scoring.score <= 4);
    }

    // T16
    #[test]
    fn garbage_received_on_non_clearing_lock() {
        let mut g = Game::with_config(7, GameConfig::versus(1));
        g.receive_garbage(10);
        g.hard_drop();
        // max 8 per lock, all with the same hole column
        assert_eq!(g.pending_total(), 2);
        let holes: Vec<i32> = (0..8)
            .map(|y| (0..g.board.width()).find(|&x| g.board.get(x, y).is_none()).unwrap())
            .collect();
        assert!(holes.iter().all(|&h| h == holes[0]));
        assert!(g.take_events().contains(&GameEvent::GarbageIn(8)));
    }

    #[test]
    fn attack_cancels_pending_first() {
        let mut g = game_with(PieceKind::T);
        fill_row_except(&mut g, 0, &[4]);
        fill_row_except(&mut g, 1, &[3, 4, 5]);
        g.board.set(3, 2, Some(PieceKind::O));
        g.current = Piece { kind: PieceKind::T, rot: Rotation::Right, x: 3, y: 2 };
        g.receive_garbage(3);
        assert!(g.try_rotate(true));
        g.hard_drop();
        // TSD = 4, cancels 3 pending, sends 1
        assert_eq!(g.pending_total(), 0);
        assert_eq!(g.take_outgoing(), 1);
    }

    #[test]
    fn versus_has_no_goal_and_fixed_level() {
        let g = Game::with_config(1, GameConfig::versus(5));
        assert_eq!(g.scoring.level, 5);
        assert!(!g.config.marathon_goal);
    }

    // T23
    #[test]
    fn custom_field_spawn_and_lock_out() {
        let cfg = GameConfig::versus(1).with_field(6, 12);
        let mut g = Game::with_config(3, cfg);
        assert_eq!(g.board.width(), 6);
        g.spawn(PieceKind::T);
        // box top at visible+1 = 13, dropped one row -> 12, centred (6-3)/2 = 1
        assert_eq!((g.current.x, g.current.y), (1, 12));
        // fill everything below the spawn so the next piece locks above the visible area
        for y in 0..12 {
            for x in 0..6 {
                if x != 0 {
                    g.board.set(x, y, Some(PieceKind::O));
                }
            }
        }
        g.spawn(PieceKind::O);
        g.hard_drop();
        assert_eq!(g.phase, Phase::LockOut);
    }

    // T31
    #[test]
    fn garbage_delay_holds_lines_until_ready() {
        let mut g = Game::with_config(7, GameConfig::versus(1).with_garbage_delay(1.0));
        g.receive_garbage(3);
        assert_eq!((g.pending_total(), g.pending_ready()), (3, 0));
        // locking before the delay elapses inserts nothing
        g.hard_drop();
        assert!(g.board.column_heights().iter().all(|&h| h <= 2), "garbage inserted too early");
        assert_eq!(g.pending_total(), 3);
        g.update(1.0, &FrameInput::default());
        assert_eq!(g.pending_ready(), 3);
        g.hard_drop();
        assert_eq!(g.pending_total(), 0);
        assert!(g.take_events().contains(&GameEvent::GarbageIn(3)));
    }

    #[test]
    fn cancellation_is_oldest_first() {
        let mut g = Game::with_config(7, GameConfig::versus(1).with_garbage_delay(2.0));
        g.receive_garbage(2);
        g.update(2.5, &FrameInput::default());
        g.receive_garbage(4);
        // the old (ready) chunk is cancelled first
        assert_eq!(g.cancel_pending(3), 3);
        assert_eq!((g.pending_total(), g.pending_ready()), (3, 0));
    }

    // T35
    #[test]
    fn hold_slots_zero_to_five() {
        let mut g = Game::with_config(5, GameConfig::versus(1).with_hold_slots(0));
        assert!(!g.do_hold());
        assert!(g.hold.is_empty());

        let mut g = Game::with_config(5, GameConfig::versus(1).with_hold_slots(3));
        let mut held = Vec::new();
        for _ in 0..3 {
            held.push(g.current.kind);
            assert!(g.do_hold());
            g.hard_drop();
        }
        assert_eq!(g.hold.iter().copied().collect::<Vec<_>>(), held);
        // full: the oldest held piece comes out, the current one goes to the back
        let cur = g.current.kind;
        assert!(g.do_hold());
        assert_eq!(g.current.kind, held[0]);
        assert_eq!(g.hold.back(), Some(&cur));
        assert_eq!(g.hold.len(), 3);
        assert_eq!(GameConfig::versus(1).with_hold_slots(99).hold_slots, MAX_HOLD_SLOTS);
    }

    // T39
    #[test]
    fn combo_panel_counts_lines_and_lingers_five_seconds() {
        let mut g = game_with(PieceKind::I);
        // two clears in a row: 1 line then 2 lines
        fill_row_except(&mut g, 0, &[0, 1, 2, 3]);
        g.current = Piece { kind: PieceKind::I, rot: Rotation::Spawn, x: 0, y: 3 };
        g.hard_drop();
        assert_eq!(g.combo, Some(ComboDisplay { clears: 1, lines: 1, linger: None }));
        // second clear: an O fills a 2x2 gap -> 2 lines
        fill_row_except(&mut g, 0, &[0, 1]);
        fill_row_except(&mut g, 1, &[0, 1]);
        g.spawn(PieceKind::O);
        g.current = Piece { kind: PieceKind::O, rot: Rotation::Spawn, x: -1, y: 4 };
        g.hard_drop();
        let c = g.combo.unwrap();
        assert_eq!((c.clears, c.lines), (2, 3));
        // a lock without lines ends the streak; panel stays 5 s
        g.spawn(PieceKind::O);
        g.hard_drop();
        assert_eq!(g.combo.unwrap().linger, Some(COMBO_LINGER));
        g.update(4.9, &FrameInput::default());
        assert!(g.combo.is_some());
        g.update(0.2, &FrameInput::default());
        assert!(g.combo.is_none());
    }
}
