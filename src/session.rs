//! A play session: marathon or 1–8 player versus (design_spec §16, §28).

use crate::ai::AiController;
use crate::fx::Fx;
use crate::game::bag::Rng;
use crate::game::scoring::SpinKind;
use crate::game::{FrameInput, Game, GameConfig, GameEvent};
use crate::input::{HumanController, KeyMap};
use crate::settings::{Settings, SlotKind};
use crate::synth::Sfx;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Marathon,
    Versus,
}

pub enum Controller {
    Human(HumanController),
    Ai(AiController),
}

pub struct Player {
    pub game: Game,
    pub ctrl: Controller,
    pub fx: Fx,
    pub name: String,
    pub wins: u32,
    pub sent: u32,
    /// Final placing (1 = winner) once decided.
    pub rank: Option<usize>,
    /// Index of the player last attacked.
    pub target: Option<usize>,
    /// Fractional garbage carried over by the ratio setting, in 1/100 lines (§30).
    carry: u32,
}

impl Player {
    pub fn is_ai(&self) -> bool {
        matches!(self.ctrl, Controller::Ai(_))
    }

    pub fn alive(&self) -> bool {
        !self.game.is_over()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    /// elapsed seconds
    Countdown(f64),
    Playing,
    Over { winner: Option<usize> },
}

pub const COUNT_STEP: f64 = 0.75;

pub struct Session {
    pub mode: Mode,
    pub slots: Vec<SlotKind>,
    pub players: Vec<Player>,
    pub state: State,
    pub paused: bool,
    rng: Rng,
    /// Garbage ratio in percent (§30).
    garbage_ratio: u32,
}

impl Session {
    pub fn marathon(settings: &Settings, seed: u64) -> Session {
        Self::build(Mode::Marathon, &[SlotKind::Human1], settings, seed)
    }

    pub fn versus(slots: &[SlotKind], settings: &Settings, seed: u64) -> Session {
        Self::build(Mode::Versus, slots, settings, seed)
    }

    fn build(mode: Mode, slots: &[SlotKind], settings: &Settings, seed: u64) -> Session {
        let has_p2 = slots.contains(&SlotKind::Human2);
        let base = if mode == Mode::Versus { GameConfig::versus(settings.vs_level) } else { GameConfig::marathon() };
        let config = base.with_field(settings.field_width, settings.field_height).with_garbage_delay(settings.garbage_delay_ds as f64 / 10.0).with_hold_slots(settings.hold_count as usize).with_combo_ratio(settings.combo_ratio);
        let mut ai_count = [0usize; 2];
        let players = slots
            .iter()
            .enumerate()
            .map(|(i, &kind)| {
                let human = |map: KeyMap| Controller::Human(HumanController::new(map, settings.das_ms, settings.arr_ms));
                let (ctrl, name) = match kind {
                    SlotKind::Human1 if mode == Mode::Marathon => (human(KeyMap::standard()), crate::lang::t("あなた", "YOU").to_string()),
                    SlotKind::Human1 => (human(if has_p2 { KeyMap::versus_p1() } else { KeyMap::standard() }), "1P".to_string()),
                    SlotKind::Human2 => (human(KeyMap::versus_p2()), "2P".to_string()),
                    SlotKind::AiA | SlotKind::AiB => {
                        let (cfg, tag, n) = if kind == SlotKind::AiA { (settings.ai, "A", &mut ai_count[0]) } else { (settings.ai2, "B", &mut ai_count[1]) };
                        *n += 1;
                        let name = format!("AI {tag}{} ({})", n, cfg.preset.name());
                        (Controller::Ai(AiController::new(cfg, seed ^ (0x9E37 * (i as u64 + 1)))), name)
                    }
                };
                Player {
                    // same piece sequence for everybody
                    game: Game::with_config(seed, config),
                    ctrl,
                    fx: Fx::new(seed.wrapping_add(i as u64 * 7919), settings.drop_fx, settings.clear_fx, config.width, config.visible),
                    name,
                    wins: 0,
                    sent: 0,
                    rank: None,
                    target: None,
                    carry: 0,
                }
            })
            .collect();
        let mut s = Session { mode, slots: slots.to_vec(), players, state: State::Countdown(0.0), paused: false, rng: Rng::new(seed ^ 0xC0FFEE), garbage_ratio: settings.garbage_ratio };
        if !settings.countdown {
            s.start_playing();
        }
        s
    }

    fn start_playing(&mut self) {
        for p in &mut self.players {
            p.fx.popup("GO!", 0.8);
        }
        self.state = State::Playing;
    }

    /// Apply settings that can change mid-game (§38): effects, key timing, AI tuning.
    pub fn apply_live_settings(&mut self, settings: &Settings) {
        for (p, kind) in self.players.iter_mut().zip(self.slots.iter()) {
            p.fx.set_options(settings.drop_fx, settings.clear_fx);
            match &mut p.ctrl {
                Controller::Human(h) => h.set_timing(settings.das_ms, settings.arr_ms),
                Controller::Ai(a) => a.config = if *kind == SlotKind::AiB { settings.ai2 } else { settings.ai },
            }
        }
    }

    /// New round with the same line-up, keeping win counts.
    pub fn rematch(&mut self, settings: &Settings, seed: u64) {
        let wins: Vec<u32> = self.players.iter().map(|p| p.wins).collect();
        *self = Self::build(self.mode, &self.slots.clone(), settings, seed);
        for (p, w) in self.players.iter_mut().zip(wins) {
            p.wins = w;
        }
    }

    pub fn alive_count(&self) -> usize {
        self.players.iter().filter(|p| p.alive()).count()
    }

    fn sounds_for(ev: &GameEvent, is_ai: bool, out: &mut Vec<Sfx>) {
        match ev {
            GameEvent::Shift if !is_ai => out.push(Sfx::Move),
            GameEvent::Rotate if !is_ai => out.push(Sfx::Rotate),
            GameEvent::Hold => out.push(Sfx::Hold),
            GameEvent::HardDrop { .. } => out.push(Sfx::HardDrop),
            GameEvent::LineClear { rows, event, .. } => {
                out.push(match (event.spin, rows.len()) {
                    (SpinKind::None, 1) => Sfx::Clear1,
                    (SpinKind::None, 2) => Sfx::Clear2,
                    (SpinKind::None, 3) => Sfx::Clear3,
                    (SpinKind::None, _) => Sfx::Clear4,
                    _ => Sfx::TSpin,
                });
                if event.perfect_clear {
                    out.push(Sfx::PerfectClear);
                }
            }
            GameEvent::TSpinNoLines => out.push(Sfx::TSpin),
            GameEvent::LevelUp(_) => out.push(Sfx::LevelUp),
            GameEvent::Attack(_) => out.push(Sfx::Attack),
            GameEvent::GarbageIn(_) => out.push(Sfx::Garbage),
            _ => {}
        }
    }

    /// Advance one frame. Returns sounds to play.
    pub fn update(&mut self, dt: f64) -> Vec<Sfx> {
        let mut sounds = Vec::new();
        for p in &mut self.players {
            p.fx.update(dt as f32);
        }
        if self.paused {
            return sounds;
        }
        match self.state {
            State::Countdown(t) => {
                let nt = t + dt;
                let steps = |x: f64| (x / COUNT_STEP).floor() as i32;
                if t == 0.0 {
                    sounds.push(Sfx::Count);
                } else if steps(nt) > steps(t) {
                    sounds.push(if steps(nt) >= 3 { Sfx::Go } else { Sfx::Count });
                }
                if nt >= 3.0 * COUNT_STEP {
                    self.start_playing();
                } else {
                    self.state = State::Countdown(nt);
                }
                return sounds;
            }
            State::Over { .. } => {
                for p in &mut self.players {
                    p.game.update(dt, &FrameInput::default());
                }
                return sounds;
            }
            State::Playing => {}
        }

        let alive_before: Vec<bool> = self.players.iter().map(|p| p.alive()).collect();
        let many = self.players.len() > 2;
        for p in self.players.iter_mut() {
            if !p.alive() {
                p.game.update(dt, &FrameInput::default());
                continue;
            }
            let input = match &mut p.ctrl {
                Controller::Human(h) => h.read(dt),
                Controller::Ai(a) => a.update(&p.game, dt),
            };
            p.game.update(dt, &input);
            // with many AIs, only humans make move/rotate/drop noises
            let quiet = p.is_ai() && many;
            let is_ai = p.is_ai();
            let mut hard = false;
            for ev in p.game.take_events() {
                if matches!(ev, GameEvent::HardDrop { .. }) {
                    hard = true;
                }
                if !quiet {
                    if ev == GameEvent::Lock && !hard {
                        sounds.push(Sfx::Lock);
                    }
                    Self::sounds_for(&ev, is_ai, &mut sounds);
                } else if matches!(ev, GameEvent::LineClear { .. } | GameEvent::TSpinNoLines) {
                    Self::sounds_for(&ev, is_ai, &mut sounds);
                }
                p.fx.on_event(&ev);
            }
        }

        // Attack routing (§28): each attack goes to a random living opponent,
        // scaled by the garbage ratio with fractional carry (§30).
        let n = self.players.len();
        for i in 0..n {
            let raw = self.players[i].game.take_outgoing();
            if raw == 0 || n < 2 {
                continue;
            }
            let total = raw * self.garbage_ratio + self.players[i].carry;
            let atk = total / 100;
            self.players[i].carry = total % 100;
            if atk == 0 {
                continue;
            }
            let targets: Vec<usize> = (0..n).filter(|&j| j != i && self.players[j].alive()).collect();
            if targets.is_empty() {
                continue;
            }
            let t = targets[self.rng.below(targets.len())];
            self.players[i].sent += atk;
            self.players[i].target = Some(t);
            self.players[t].game.receive_garbage(atk);
        }

        // Placings: everyone who died this frame shares the current place.
        let newly_dead: Vec<usize> = (0..n).filter(|&i| alive_before[i] && !self.players[i].alive()).collect();
        if !newly_dead.is_empty() {
            let place = self.alive_count() + newly_dead.len();
            for &i in &newly_dead {
                self.players[i].rank = Some(place);
                if !self.players[i].is_ai() || self.players.iter().all(|p| p.is_ai()) {
                    sounds.push(Sfx::GameOver);
                }
            }
        }

        let finished = match self.mode {
            Mode::Marathon => !self.players[0].alive(),
            Mode::Versus if n == 1 => !self.players[0].alive(),
            Mode::Versus => self.alive_count() <= 1,
        };
        if finished {
            let winner = if self.mode == Mode::Versus && n > 1 { (0..n).find(|&i| self.players[i].alive()) } else { None };
            if let Some(w) = winner {
                self.players[w].wins += 1;
                self.players[w].rank = Some(1);
                sounds.push(Sfx::Win);
            } else if self.mode == Mode::Marathon && self.players[0].game.phase == crate::game::Phase::Cleared {
                sounds.push(Sfx::Win);
            }
            self.state = State::Over { winner };
        }
        sounds
    }

    pub fn countdown_text(&self) -> Option<&'static str> {
        match self.state {
            State::Countdown(t) => Some(match (t / COUNT_STEP) as i32 {
                0 => "3",
                1 => "2",
                _ => "1",
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{AiConfig, AiPreset};

    fn run_until_over(s: &mut Session, max_frames: usize) -> usize {
        let mut frames = 0;
        while !matches!(s.state, State::Over { .. }) && frames < max_frames {
            s.update(1.0 / 60.0);
            frames += 1;
        }
        frames
    }

    #[test]
    fn countdown_then_play() {
        let mut s = Session::versus(&[SlotKind::AiA, SlotKind::AiB], &Settings::default(), 1);
        let first = s.update(0.01);
        assert_eq!(first, vec![Sfx::Count]);
        let mut go = false;
        for _ in 0..300 {
            if s.update(0.01).contains(&Sfx::Go) {
                go = true;
            }
        }
        assert!(go);
        assert_eq!(s.state, State::Playing);
    }

    // T27
    #[test]
    fn no_countdown_starts_immediately() {
        let settings = Settings { countdown: false, ..Settings::default() };
        let s = Session::versus(&[SlotKind::AiA, SlotKind::AiB], &settings, 1);
        assert_eq!(s.state, State::Playing);
        assert!(s.countdown_text().is_none());
    }

    #[test]
    fn ai_vs_ai_reaches_a_result_and_sends_garbage() {
        let settings = Settings {
            ai: AiConfig::preset(AiPreset::Expert),
            ai2: AiConfig::preset(AiPreset::Easy),
            vs_level: 3,
            countdown: false,
            ..Settings::default()
        };
        let mut s = Session::versus(&[SlotKind::AiA, SlotKind::AiB], &settings, 77);
        let frames = run_until_over(&mut s, 60 * 60 * 20);
        let sent: u32 = s.players.iter().map(|p| p.sent).sum();
        let info: Vec<_> = s.players.iter().map(|p| (p.game.scoring.lines, p.game.piece_id, p.game.phase)).collect();
        assert!(sent > 0, "no garbage exchanged: frames={frames} state={:?} {info:?}", s.state);
        // the much stronger AI A should win
        assert_eq!(s.state, State::Over { winner: Some(0) }, "{info:?}");
    }

    // T26
    #[test]
    fn eight_player_battle_ranks_everyone() {
        let settings = Settings {
            ai: AiConfig::preset(AiPreset::Expert),
            ai2: AiConfig { mistake_pct: 60, ..AiConfig::preset(AiPreset::Easy) },
            vs_level: 5,
            countdown: false,
            ..Settings::default()
        };
        let slots = [SlotKind::AiA, SlotKind::AiB, SlotKind::AiB, SlotKind::AiB, SlotKind::AiB, SlotKind::AiB, SlotKind::AiB, SlotKind::AiB];
        let mut s = Session::versus(&slots, &settings, 2024);
        assert_eq!(s.players.len(), 8);
        run_until_over(&mut s, 60 * 60 * 30);
        let State::Over { winner } = s.state else { panic!("not finished") };
        // all ranks assigned, exactly one winner, ranks within 1..=8
        let ranks: Vec<usize> = s.players.iter().map(|p| p.rank.expect("rank")).collect();
        assert!(ranks.iter().all(|r| (1..=8).contains(r)), "{ranks:?}");
        if let Some(w) = winner {
            assert_eq!(ranks[w], 1);
            assert_eq!(ranks.iter().filter(|&&r| r == 1).count(), 1);
            assert_eq!(s.players[w].wins, 1);
        }
        // attacks only ever target other players
        for (i, p) in s.players.iter().enumerate() {
            assert_ne!(p.target, Some(i));
        }
        assert!(s.players.iter().map(|p| p.sent).sum::<u32>() > 0);
    }

    #[test]
    fn solo_versus_ends_on_top_out() {
        // tiny field + random play + top speed: guaranteed to top out quickly
        let settings = Settings {
            countdown: false,
            field_width: 4,
            field_height: 10,
            vs_level: 15,
            ai: AiConfig { mistake_pct: 100, ..AiConfig::preset(AiPreset::Expert) },
            ..Settings::default()
        };
        let mut s = Session::versus(&[SlotKind::AiA], &settings, 9);
        run_until_over(&mut s, 60 * 60 * 30);
        assert_eq!(s.state, State::Over { winner: None });
    }

    #[test]
    fn custom_field_is_applied_to_all_players() {
        let settings = Settings { field_width: 8, field_height: 16, ..Settings::default() };
        let s = Session::versus(&[SlotKind::Human1, SlotKind::AiA, SlotKind::AiB], &settings, 3);
        assert!(s.players.iter().all(|p| p.game.board.width() == 8 && p.game.board.visible() == 16));
        assert_eq!(s.players[0].name, "1P");
    }

    // T30
    #[test]
    fn garbage_ratio_scales_and_carries() {
        let mk = |ratio| {
            let settings = Settings { garbage_ratio: ratio, countdown: false, garbage_delay_ds: 0, ..Settings::default() };
            Session::versus(&[SlotKind::AiA, SlotKind::AiB], &settings, 1)
        };
        // feed a fixed attack of 3 lines four times from player 0
        let run = |s: &mut Session| {
            for _ in 0..4 {
                s.players[0].game.outgoing = 3;
                s.update(0.0);
            }
            s.players[0].sent
        };
        assert_eq!(run(&mut mk(0)), 0);
        assert_eq!(run(&mut mk(100)), 12);
        assert_eq!(run(&mut mk(200)), 24);
        // 50 %: 1.5 per attack -> 1, 2, 1, 2 (carry) = 6
        assert_eq!(run(&mut mk(50)), 6);
    }

    // T40
    #[test]
    fn live_settings_reach_running_players() {
        let mut settings = Settings::default();
        let mut s = Session::versus(&[SlotKind::AiA, SlotKind::AiB], &settings, 4);
        settings.ai2 = AiConfig::preset(AiPreset::Easy);
        settings.ai = AiConfig::preset(AiPreset::Expert);
        settings.field_width = 6; // next game only
        s.apply_live_settings(&settings);
        let cfgs: Vec<AiConfig> = s
            .players
            .iter()
            .map(|p| match &p.ctrl {
                Controller::Ai(a) => a.config,
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(cfgs, vec![AiConfig::preset(AiPreset::Expert), AiConfig::preset(AiPreset::Easy)]);
        assert_eq!(s.players[0].game.board.width(), 10);
        assert!(crate::settings::Field::Width.next_game_only());
        assert!(!crate::settings::Field::ClearEffect.next_game_only());
    }
}
