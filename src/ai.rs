//! AI opponent (design_spec §18). Pure logic, independent of rendering.

use crate::game::bag::Rng;
use crate::game::board::Board;
use crate::game::garbage;
use crate::game::piece::{Piece, PieceKind};
use crate::game::scoring::SpinKind;
use crate::game::{drop_position, rotate_piece, spawn_position, FrameInput, Game};
use std::collections::VecDeque;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AiWeights {
    pub height: f32,
    pub holes: f32,
    pub cover: f32,
    pub bump: f32,
    pub well: f32,
    pub danger: f32,
    pub lines: f32,
    pub attack: f32,
    pub tetra: f32,
}

impl Default for AiWeights {
    fn default() -> Self {
        AiWeights {
            height: 0.5,
            holes: 8.0,
            cover: 1.0,
            bump: 0.4,
            well: 1.5,
            danger: 1.5,
            lines: 0.5,
            attack: 3.0,
            tetra: 6.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiPreset {
    Easy,
    Normal,
    Hard,
    Expert,
    Custom,
}

impl AiPreset {
    pub const ALL: [AiPreset; 5] = [AiPreset::Easy, AiPreset::Normal, AiPreset::Hard, AiPreset::Expert, AiPreset::Custom];

    pub fn name(self) -> &'static str {
        match self {
            AiPreset::Easy => "EASY",
            AiPreset::Normal => "NORMAL",
            AiPreset::Hard => "HARD",
            AiPreset::Expert => "EXPERT",
            AiPreset::Custom => "CUSTOM",
        }
    }

    pub fn from_name(s: &str) -> Option<AiPreset> {
        AiPreset::ALL.into_iter().find(|p| p.name().eq_ignore_ascii_case(s))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AiConfig {
    pub preset: AiPreset,
    pub think_ms: u32,
    pub move_ms: u32,
    pub use_hold: bool,
    /// Pieces looked ahead beyond the current one, 0..=20 (§43)
    pub lookahead_depth: u32,
    /// Beam width (boards kept per level), 0..=20 (§43)
    pub lookahead_width: u32,
    pub mistake_pct: u32,
    pub weights: AiWeights,
}

impl Default for AiConfig {
    fn default() -> Self {
        AiConfig::preset(AiPreset::Normal)
    }
}

impl AiConfig {
    pub const MAX_LOOKAHEAD: u32 = 20;

    /// (move_ms, think_ms, mistake_pct, depth, width, use_hold) per preset (§18.4, §43).
    pub fn preset(p: AiPreset) -> AiConfig {
        let (move_ms, think_ms, mistake_pct, depth, width, use_hold) = match p {
            AiPreset::Easy => (220, 900, 25, 0, 0, false),
            AiPreset::Normal | AiPreset::Custom => (90, 350, 8, 1, 6, true),
            AiPreset::Hard => (40, 150, 2, 2, 6, true),
            AiPreset::Expert => (0, 30, 0, 3, 8, true),
        };
        AiConfig {
            preset: p,
            think_ms,
            move_ms,
            use_hold,
            lookahead_depth: depth,
            lookahead_width: width,
            mistake_pct,
            weights: AiWeights::default(),
        }
    }
}

/// One AI input step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Hold,
    RotateCw,
    RotateCcw,
    Left,
    Right,
    HardDrop,
}

#[derive(Clone, Debug)]
pub struct Placement {
    pub use_hold: bool,
    pub actions: Vec<Action>,
    pub result: Piece,
    pub score: f32,
}

/// Rotation sequences tried: 0, CW, CW CW, CCW.
const ROTATIONS: [&[Action]; 4] = [&[], &[Action::RotateCw], &[Action::RotateCw, Action::RotateCw], &[Action::RotateCcw]];

/// Enumerate every placement reachable by "rotate, then shift, then hard drop"
/// from `start`, using the same SRS rules as the game (§18.1).
pub fn enumerate(board: &Board, start: Piece) -> Vec<(Vec<Action>, Piece)> {
    let mut out: Vec<(Vec<Action>, Piece)> = Vec::new();
    let mut seen: Vec<[(i32, i32); 4]> = Vec::new();
    for rots in ROTATIONS {
        let mut p = start;
        let mut ok = true;
        for a in rots {
            match rotate_piece(board, p, *a == Action::RotateCw) {
                Some((np, _)) => p = np,
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok {
            continue;
        }
        for dir in [0, -1, 1] {
            let mut q = p;
            let mut moves = 0;
            loop {
                if dir != 0 {
                    let n = q.moved(dir, 0);
                    if board.collides(&n) {
                        break;
                    }
                    q = n;
                    moves += 1;
                }
                let landed = drop_position(board, q);
                let mut key = landed.cells();
                key.sort();
                if !seen.contains(&key) {
                    seen.push(key);
                    let mut actions: Vec<Action> = rots.to_vec();
                    let step = if dir < 0 { Action::Left } else { Action::Right };
                    actions.extend(std::iter::repeat_n(step, moves));
                    actions.push(Action::HardDrop);
                    out.push((actions, landed));
                }
                if dir == 0 {
                    break;
                }
            }
        }
    }
    out
}

/// Result of placing a piece on a board.
struct Outcome {
    board: Board,
    lines: u32,
}

fn apply(board: &Board, p: &Piece) -> Outcome {
    let mut b = board.clone();
    b.place(p);
    let lines = b.clear_lines().len() as u32;
    Outcome { board: b, lines }
}

/// Board evaluation (§18.2). Higher is better.
pub fn evaluate(board: &Board, lines: u32, w: &AiWeights) -> f32 {
    let h = board.column_heights();
    let agg: i32 = h.iter().sum();
    let max_h = *h.iter().max().unwrap();
    let width = board.width();
    let height = board.height();
    let mut holes = 0;
    let mut cover = 0;
    for x in 0..width {
        let mut seen_block = 0;
        for y in (0..h[x as usize]).rev() {
            if board.get(x, y).is_some() {
                seen_block += 1;
            } else {
                holes += 1;
                cover += seen_block;
            }
        }
    }
    let bump: i32 = h.windows(2).map(|p| (p[0] - p[1]).abs()).sum();
    let mut wells = 0;
    for x in 0..width as usize {
        let left = if x == 0 { height } else { h[x - 1] };
        let right = if x + 1 == width as usize { height } else { h[x + 1] };
        if left.min(right) - h[x] >= 3 {
            wells += 1;
        }
    }
    let extra_wells = (wells - 1).max(0);
    // danger line scales with the visible height (12 of 20 by default, §26)
    let danger = (max_h - board.visible() * 3 / 5).max(0);
    let attack = garbage::attack(lines, SpinKind::None, false, 0, false, 100);

    -w.height * agg as f32 - w.holes * holes as f32 - w.cover * cover as f32 - w.bump * bump as f32
        - w.well * extra_wells as f32
        - w.danger * (danger * danger) as f32
        + w.lines * lines as f32
        + w.attack * attack as f32
        + if lines == 4 { w.tetra } else { 0.0 }
}

/// A board in the lookahead beam (§43).
struct Node {
    /// Index of the first-move candidate this board descends from
    root: usize,
    board: Board,
    /// Sum of evaluations along the path
    total: f32,
    /// Index into the upcoming-piece list of the next piece to place
    next: usize,
}

/// Everything the search needs, copied out of a `Game` so it can run on another thread (§44).
#[derive(Clone, Debug)]
pub struct PlanInput {
    pub board: Board,
    pub current: Piece,
    pub hold: VecDeque<PieceKind>,
    pub hold_used: bool,
    pub hold_slots: usize,
    /// Upcoming pieces in real bag order (lookahead depth + 1)
    pub upcoming: Vec<PieceKind>,
}

impl PlanInput {
    pub fn from_game(game: &Game, cfg: &AiConfig) -> PlanInput {
        let depth = cfg.lookahead_depth.min(AiConfig::MAX_LOOKAHEAD) as usize;
        PlanInput {
            board: game.board.clone(),
            current: game.current,
            hold: game.hold.clone(),
            hold_used: game.hold_used,
            hold_slots: game.config.hold_slots,
            // one extra in case the first move uses HOLD
            upcoming: game.upcoming(depth + 1),
        }
    }
}

/// Pick placements for the game's current state, best first (synchronous; tests).
#[cfg(test)]
pub fn plan(game: &Game, cfg: &AiConfig) -> Vec<Placement> {
    plan_from(&PlanInput::from_game(game, cfg), cfg)
}

/// Search from a snapshot. With lookahead depth/width > 0 the list is ordered by beam search (§43).
pub fn plan_from(input: &PlanInput, cfg: &AiConfig) -> Vec<Placement> {
    let board = &input.board;
    let depth = cfg.lookahead_depth.min(AiConfig::MAX_LOOKAHEAD) as usize;
    let width = cfg.lookahead_width.min(AiConfig::MAX_LOOKAHEAD) as usize;
    let future: &[PieceKind] = &input.upcoming;
    let mut cands: Vec<Placement> = Vec::new();

    let mut options: Vec<(bool, Piece)> = vec![(false, input.current)];
    // With free HOLD slots the next queue piece comes out; when full, the oldest held one (§36).
    let hold_full = input.hold.len() >= input.hold_slots;
    if cfg.use_hold && !input.hold_used && input.hold_slots > 0 {
        let hold_kind = if hold_full { input.hold.front().copied() } else { future.first().copied() };
        if let Some(k) = hold_kind {
            if k != input.current.kind {
                if let Some(start) = spawn_position(board, k) {
                    options.push((true, start));
                }
            }
        }
    }

    for (use_hold, start) in options {
        for (mut actions, result) in enumerate(board, start) {
            let o = apply(board, &result);
            let score = evaluate(&o.board, o.lines, &cfg.weights);
            if use_hold {
                actions.insert(0, Action::Hold);
            }
            cands.push(Placement { use_hold, actions, result, score });
        }
    }
    cands.sort_by(|a, b| b.score.total_cmp(&a.score));
    if depth == 0 || width == 0 || cands.is_empty() {
        return cands;
    }

    // Beam search: keep the best `width` boards per level.
    let mut rank: Vec<(usize, f32)> = cands.iter().map(|c| (0, c.score)).collect();
    let mut beam: Vec<Node> = cands
        .iter()
        .enumerate()
        .take(width)
        .map(|(i, c)| Node {
            root: i,
            board: apply(board, &c.result).board,
            total: c.score,
            // using HOLD with a free slot consumes the first upcoming piece
            next: if c.use_hold && !hold_full { 1 } else { 0 },
        })
        .collect();
    for level in 1..=depth {
        let mut children: Vec<Node> = Vec::new();
        for n in &beam {
            let Some(&kind) = future.get(n.next) else { continue };
            let Some(start) = spawn_position(&n.board, kind) else { continue };
            for (_, p) in enumerate(&n.board, start) {
                let o = apply(&n.board, &p);
                let s = evaluate(&o.board, o.lines, &cfg.weights);
                children.push(Node { root: n.root, board: o.board, total: n.total + s, next: n.next + 1 });
            }
        }
        if children.is_empty() {
            break;
        }
        children.sort_by(|a, b| b.total.total_cmp(&a.total));
        children.truncate(width);
        for c in &children {
            let r = &mut rank[c.root];
            if r.0 < level || c.total > r.1 {
                *r = (level, c.total);
            }
        }
        beam = children;
    }

    // deeper survivors first, then by path score
    let mut order: Vec<usize> = (0..cands.len()).collect();
    order.sort_by(|&a, &b| rank[b].0.cmp(&rank[a].0).then(rank[b].1.total_cmp(&rank[a].1)));
    order
        .into_iter()
        .map(|i| {
            let mut c = cands[i].clone();
            c.score = rank[i].1;
            c
        })
        .collect()
}
/// Drives a `Game` with timed inputs like a human would (§18.3).
pub struct AiController {
    pub config: AiConfig,
    rng: Rng,
    piece_id: u64,
    actions: Vec<Action>,
    next_action: usize,
    timer: f64,
    planned: bool,
    awaiting_hold: bool,
    /// Search running on a worker thread: (piece id it was started for, result channel) (§44)
    pending: Option<(u64, Receiver<Vec<Placement>>)>,
    /// Wait for the worker's result inside `update` (deterministic; used by unit tests).
    pub blocking: bool,
}

/// Unit tests run the search synchronously so results are deterministic (§44).
const BLOCKING_DEFAULT: bool = cfg!(test);

impl AiController {
    pub fn new(config: AiConfig, seed: u64) -> AiController {
        AiController {
            config,
            rng: Rng::new(seed),
            piece_id: 0,
            actions: Vec::new(),
            next_action: 0,
            timer: 0.0,
            planned: false,
            awaiting_hold: false,
            pending: None,
            blocking: BLOCKING_DEFAULT,
        }
    }

    /// Start the search on a worker thread from a snapshot of the game.
    fn request(&mut self, game: &Game) {
        let input = PlanInput::from_game(game, &self.config);
        let cfg = self.config;
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            // the receiver may be gone if the piece changed meanwhile; that's fine
            let _ = tx.send(plan_from(&input, &cfg));
        });
        self.pending = Some((game.piece_id, rx));
    }

    /// Poll (or wait for) the worker. Returns the candidates once available.
    fn poll(&mut self, game: &Game) -> Option<Vec<Placement>> {
        let (id, rx) = self.pending.as_ref()?;
        let result = if self.blocking {
            rx.recv().ok()
        } else {
            match rx.try_recv() {
                Ok(r) => Some(r),
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => None,
            }
        };
        let id = *id;
        self.pending = None;
        if id != game.piece_id {
            return None; // stale: the piece changed while searching (§44)
        }
        Some(result.unwrap_or_default())
    }

    fn choose(&mut self, cands: Vec<Placement>) {
        let pick = if cands.len() > 1 && self.rng.below(100) < self.config.mistake_pct as usize {
            1 + self.rng.below(cands.len().min(5) - 1)
        } else {
            0
        };
        self.actions = cands.get(pick).map(|c| c.actions.clone()).unwrap_or_else(|| vec![Action::HardDrop]);
        self.next_action = 0;
        self.planned = true;
    }

    /// Produce this frame's input.
    pub fn update(&mut self, game: &Game, dt: f64) -> FrameInput {
        let mut input = FrameInput::default();
        if game.is_over() {
            return input;
        }
        if game.piece_id != self.piece_id {
            // Keep the plan only if this new piece came from our own HOLD and
            // actions remain (hold + drop in one frame exhausts the plan).
            let after_own_hold = std::mem::take(&mut self.awaiting_hold) && self.next_action < self.actions.len();
            self.piece_id = game.piece_id;
            if !after_own_hold {
                self.planned = false;
                self.timer = 0.0;
                self.pending = None; // drop any search for the previous piece
            }
        }
        self.timer += dt * 1000.0;
        if !self.planned {
            if self.timer < self.config.think_ms as f64 {
                return input;
            }
            if self.pending.is_none() {
                self.request(game);
            }
            match self.poll(game) {
                Some(cands) => self.choose(cands),
                None => {
                    // still searching (or stale result discarded): no input this frame
                    if self.pending.is_none() && !self.planned {
                        self.request(game);
                    }
                    return input;
                }
            }
            self.timer = self.config.move_ms as f64; // first action immediately
        }
        // move_ms == 0: perform as much as the game's per-frame order
        // (hold -> rotate -> shift -> hard drop) allows in one frame.
        let instant = self.config.move_ms == 0;
        let step = self.config.move_ms as f64;
        let mut rotated = false;
        while let Some(&a) = self.actions.get(self.next_action) {
            if !instant && self.timer < step {
                break;
            }
            let fits = match a {
                Action::Hold => input == FrameInput::default(),
                Action::RotateCw | Action::RotateCcw => !rotated && input.shift == 0,
                Action::Left | Action::Right | Action::HardDrop => true,
            };
            if !fits {
                break;
            }
            if !instant {
                self.timer -= step;
            }
            self.next_action += 1;
            match a {
                Action::Hold => {
                    input.hold = true;
                    self.awaiting_hold = true;
                }
                Action::RotateCw => {
                    input.rotate_cw = true;
                    rotated = true;
                }
                Action::RotateCcw => {
                    input.rotate_ccw = true;
                    rotated = true;
                }
                Action::Left => input.shift -= 1,
                Action::Right => input.shift += 1,
                Action::HardDrop => {
                    input.hard_drop = true;
                    break;
                }
            }
            if !instant {
                break;
            }
        }
        input
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{GameConfig, GameEvent};

    // T18
    #[test]
    fn enumerated_placements_are_reachable() {
        for kind in PieceKind::ALL {
            let mut g = Game::new(3);
            g.spawn(kind);
            for x in 0..g.board.width() {
                if x != 4 {
                    g.board.set(x, 0, Some(PieceKind::O));
                }
            }
            for (actions, landed) in enumerate(&g.board, g.current) {
                let mut sim = Game::new(3);
                sim.board = g.board.clone();
                sim.spawn(kind);
                for a in &actions {
                    match a {
                        Action::RotateCw => assert!(sim.try_rotate(true)),
                        Action::RotateCcw => assert!(sim.try_rotate(false)),
                        Action::Left => assert!(sim.try_shift(-1)),
                        Action::Right => assert!(sim.try_shift(1)),
                        Action::HardDrop => assert_eq!(sim.ghost(), landed, "{kind:?} {actions:?}"),
                        Action::Hold => unreachable!(),
                    }
                }
            }
        }
    }

    #[test]
    fn enumerate_covers_all_columns() {
        let b = Board::new();
        let i = spawn_position(&b, PieceKind::I).unwrap();
        // I: 7 horizontal + 10 vertical
        assert_eq!(enumerate(&b, i).len(), 17);
        let o = spawn_position(&b, PieceKind::O).unwrap();
        assert_eq!(enumerate(&b, o).len(), 9);
    }

    // T19
    #[test]
    fn prefers_flat_and_clears_tetra() {
        let mut g = Game::with_config(5, GameConfig::versus(1));
        g.spawn(PieceKind::I);
        for y in 0..4 {
            for x in 0..g.board.width() - 1 {
                g.board.set(x, y, Some(PieceKind::O));
            }
        }
        let cfg = AiConfig { use_hold: false, ..AiConfig::default() };
        let best = &plan(&g, &cfg)[0];
        assert!(best.result.cells().iter().all(|&(x, _)| x == g.board.width() - 1));
    }

    #[test]
    fn avoids_holes() {
        let mut g = Game::with_config(5, GameConfig::versus(1));
        g.spawn(PieceKind::O);
        let cfg = AiConfig { use_hold: false, lookahead_depth: 0, ..AiConfig::default() };
        let best = &plan(&g, &cfg)[0];
        let o = apply(&g.board, &best.result);
        assert_eq!(evaluate(&o.board, 0, &AiWeights { holes: 1.0, ..zero() }), 0.0);
    }

    fn zero() -> AiWeights {
        AiWeights { height: 0.0, holes: 0.0, cover: 0.0, bump: 0.0, well: 0.0, danger: 0.0, lines: 0.0, attack: 0.0, tetra: 0.0 }
    }

    // T20
    #[test]
    fn controller_survives_many_pieces() {
        for preset in [AiPreset::Normal, AiPreset::Expert] {
            let mut g = Game::with_config(11, GameConfig::versus(1));
            let mut ai = AiController::new(AiConfig::preset(preset), 99);
            let mut locks = 0;
            let mut frames = 0;
            while locks < 300 && frames < 400_000 {
                let inp = ai.update(&g, 1.0 / 60.0);
                g.update(1.0 / 60.0, &inp);
                locks += g.take_events().iter().filter(|e| **e == GameEvent::Lock).count();
                frames += 1;
                assert!(!g.is_over(), "{preset:?} topped out after {locks} pieces");
            }
            assert!(locks >= 300, "{preset:?} only placed {locks}");
            // 300 pieces = 1200 cells = 120 lines if perfect; require most of it
            assert!(g.scoring.lines >= 100, "{preset:?} cleared only {}", g.scoring.lines);
        }
    }

    // T24
    #[test]
    fn works_on_custom_field_sizes() {
        for (w, v) in [(6, 12), (14, 24), (4, 10)] {
            let mut g = Game::with_config(21, GameConfig::versus(1).with_field(w, v));
            // reachability on the custom size
            for (actions, landed) in enumerate(&g.board, g.current) {
                let mut sim = Game::with_config(21, GameConfig::versus(1).with_field(w, v));
                for a in &actions {
                    match a {
                        Action::RotateCw => assert!(sim.try_rotate(true)),
                        Action::RotateCcw => assert!(sim.try_rotate(false)),
                        Action::Left => assert!(sim.try_shift(-1)),
                        Action::Right => assert!(sim.try_shift(1)),
                        Action::HardDrop => assert_eq!(sim.ghost(), landed),
                        Action::Hold => unreachable!(),
                    }
                }
            }
            // survival: very narrow fields are hard, so only require it for w >= 6
            let mut ai = AiController::new(AiConfig::preset(AiPreset::Expert), 5);
            let mut locks = 0;
            for _ in 0..60_000 {
                let inp = ai.update(&g, 1.0 / 60.0);
                g.update(1.0 / 60.0, &inp);
                locks += g.take_events().iter().filter(|e| **e == GameEvent::Lock).count();
                if locks >= 100 || g.is_over() {
                    break;
                }
            }
            if w >= 6 {
                assert!(!g.is_over() && locks >= 100, "{w}x{v}: died after {locks}");
            } else {
                assert!(locks > 5, "{w}x{v}: AI stuck");
            }
        }
    }

    #[test]
    fn ai_survives_with_several_hold_slots() {
        for slots in [0, 3, 5] {
            let mut g = Game::with_config(13, GameConfig::versus(1).with_hold_slots(slots));
            let mut ai = AiController::new(AiConfig::preset(AiPreset::Expert), 2);
            let mut locks = 0;
            for _ in 0..60_000 {
                let inp = ai.update(&g, 1.0 / 60.0);
                g.update(1.0 / 60.0, &inp);
                locks += g.take_events().iter().filter(|e| **e == GameEvent::Lock).count();
                if locks >= 100 || g.is_over() {
                    break;
                }
            }
            assert!(!g.is_over() && locks >= 100, "slots {slots}: died after {locks}");
            assert!(g.hold.len() <= slots);
        }
    }

    // T41
    #[test]
    fn zero_depth_or_width_means_no_lookahead() {
        let g = Game::with_config(31, GameConfig::versus(1));
        let greedy = plan(&g, &AiConfig { lookahead_depth: 0, lookahead_width: 8, ..AiConfig::default() });
        let no_width = plan(&g, &AiConfig { lookahead_depth: 5, lookahead_width: 0, ..AiConfig::default() });
        let a: Vec<_> = greedy.iter().map(|c| (c.result, c.use_hold)).collect();
        let b: Vec<_> = no_width.iter().map(|c| (c.result, c.use_hold)).collect();
        assert_eq!(a, b);
        assert!(greedy.windows(2).all(|w| w[0].score >= w[1].score));
    }

    // T42
    #[test]
    fn upcoming_follows_the_real_bag_beyond_next() {
        let mut g = Game::with_config(8, GameConfig::versus(1));
        let ahead = g.upcoming(20);
        assert_eq!(ahead[..6], g.preview().collect::<Vec<_>>()[..]);
        for (i, &expected) in ahead[..14].iter().enumerate() {
            // spread the drops so the stack never reaches the top
            let dx = (i as i32 % 5) * 2 - 4;
            for _ in 0..dx.abs() {
                g.try_shift(dx.signum());
            }
            g.hard_drop();
            assert!(!g.is_over());
            assert_eq!(g.current.kind, expected, "piece {i}");
        }
    }

    // T43
    #[test]
    fn deep_wide_search_survives_and_stays_reachable() {
        for (depth, width) in [(2, 4), (5, 3), (20, 2), (1, 20)] {
            let cfg = AiConfig { lookahead_depth: depth, lookahead_width: width, ..AiConfig::preset(AiPreset::Expert) };
            let mut g = Game::with_config(17, GameConfig::versus(1));
            let mut ai = AiController::new(cfg, 3);
            let mut locks = 0;
            for _ in 0..30_000 {
                let inp = ai.update(&g, 1.0 / 60.0);
                g.update(1.0 / 60.0, &inp);
                locks += g.take_events().iter().filter(|e| **e == GameEvent::Lock).count();
                if locks >= 40 || g.is_over() {
                    break;
                }
            }
            assert!(!g.is_over() && locks >= 40, "depth {depth} width {width}: died after {locks}");
            // every returned candidate is a real reachable landing spot
            for c in plan(&g, &cfg).iter().take(5) {
                assert!(!g.board.collides(&c.result));
                assert!(g.board.collides(&c.result.moved(0, -1)), "not resting on the stack");
            }
        }
    }

    /// Timing check for the heaviest setting (run with --ignored --nocapture).
    #[test]
    #[ignore]
    fn max_lookahead_timing() {
        let mut g = Game::with_config(17, GameConfig::versus(1));
        for _ in 0..6 {
            g.hard_drop();
        }
        let cfg = AiConfig { lookahead_depth: 20, lookahead_width: 20, ..AiConfig::preset(AiPreset::Expert) };
        let t0 = std::time::Instant::now();
        let n = 5;
        for _ in 0..n {
            std::hint::black_box(plan(&g, &cfg));
        }
        println!("20x20 plan: {:.1} ms per decision", t0.elapsed().as_secs_f64() * 1000.0 / n as f64);
    }

    // T44
    #[test]
    fn async_search_does_not_block_and_then_plays() {
        let g = Game::with_config(5, GameConfig::versus(1));
        let cfg = AiConfig { think_ms: 0, move_ms: 0, lookahead_depth: 20, lookahead_width: 20, ..AiConfig::preset(AiPreset::Expert) };
        let mut ai = AiController::new(cfg, 1);
        ai.blocking = false;
        let t0 = std::time::Instant::now();
        let first = ai.update(&g, 1.0 / 60.0);
        // returns at once with no input while the worker searches
        assert_eq!(first, FrameInput::default());
        assert!(t0.elapsed().as_millis() < 30, "update blocked for {:?}", t0.elapsed());
        assert!(ai.pending.is_some());
        // keep polling (the game is not advanced) until the plan arrives
        let mut got = FrameInput::default();
        for _ in 0..2000 {
            got = ai.update(&g, 1.0 / 60.0);
            if got != FrameInput::default() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(got.hard_drop, "AI never acted");
    }

    // T45
    #[test]
    fn stale_search_is_discarded_when_piece_changes() {
        let mut g = Game::with_config(5, GameConfig::versus(1));
        let cfg = AiConfig { think_ms: 0, move_ms: 0, ..AiConfig::preset(AiPreset::Expert) };
        let mut ai = AiController::new(cfg, 1);
        ai.blocking = false;
        ai.update(&g, 1.0 / 60.0);
        let old_id = ai.pending.as_ref().unwrap().0;
        g.hard_drop(); // the piece changes before the result is used
        ai.update(&g, 1.0 / 60.0);
        if let Some((id, _)) = &ai.pending {
            assert_ne!(*id, old_id);
            assert_eq!(*id, g.piece_id);
        }
    }

    // T46
    #[test]
    fn snapshot_search_matches_direct_search() {
        let mut g = Game::with_config(12, GameConfig::versus(1));
        g.hard_drop();
        g.hard_drop();
        let cfg = AiConfig { lookahead_depth: 4, lookahead_width: 5, ..AiConfig::default() };
        let snap = PlanInput::from_game(&g, &cfg);
        let handle = std::thread::spawn(move || plan_from(&snap, &cfg));
        let threaded: Vec<_> = handle.join().unwrap().into_iter().map(|c| (c.result, c.use_hold)).collect();
        let direct: Vec<_> = plan(&g, &cfg).into_iter().map(|c| (c.result, c.use_hold)).collect();
        assert_eq!(threaded, direct);
    }
}
