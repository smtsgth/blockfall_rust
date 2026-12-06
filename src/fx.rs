//! Visual effects state (design_spec §19, §27). Positions are in board cell units
//! (x right, y up); `render.rs` maps them to pixels and theme colors.

use crate::game::bag::Rng;
use crate::game::board::Block;
use crate::game::scoring::SpinKind;
use crate::game::GameEvent;
use crate::lang::t;

/// 落下演出 (§27)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropFx {
    None,
    Trail,
    TrailShake,
}

/// 行消去演出 (§27)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClearFx {
    None,
    Flash,
    FlashParticles,
    FlashParticlesShake,
}

impl DropFx {
    pub const ALL: [DropFx; 3] = [DropFx::None, DropFx::Trail, DropFx::TrailShake];
    pub fn label(self) -> &'static str {
        match self {
            DropFx::None => t("なし", "Off"),
            DropFx::Trail => t("軌跡", "Trail"),
            DropFx::TrailShake => t("軌跡＋揺れ", "Trail + shake"),
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            DropFx::None => "none",
            DropFx::Trail => "trail",
            DropFx::TrailShake => "trail_shake",
        }
    }
}

impl ClearFx {
    pub const ALL: [ClearFx; 4] = [ClearFx::None, ClearFx::Flash, ClearFx::FlashParticles, ClearFx::FlashParticlesShake];
    pub fn label(self) -> &'static str {
        match self {
            ClearFx::None => t("なし", "Off"),
            ClearFx::Flash => t("フラッシュ", "Flash"),
            ClearFx::FlashParticles => t("フラッシュ＋粒子", "Flash + particles"),
            ClearFx::FlashParticlesShake => t("フラッシュ＋粒子＋揺れ", "Flash + particles + shake"),
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            ClearFx::None => "none",
            ClearFx::Flash => "flash",
            ClearFx::FlashParticles => "flash_particles",
            ClearFx::FlashParticlesShake => "flash_particles_shake",
        }
    }
    fn flash(self) -> bool {
        self != ClearFx::None
    }
    fn particles(self) -> bool {
        matches!(self, ClearFx::FlashParticles | ClearFx::FlashParticlesShake)
    }
    fn shake(self) -> bool {
        self == ClearFx::FlashParticlesShake
    }
}

pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub block: Block,
    pub size: f32,
}

pub struct Trail {
    pub cells: [(i32, i32); 4],
    pub rows: u32,
    pub block: Block,
    pub t: f32,
}

pub struct Popup {
    pub text: String,
    pub t: f32,
    pub max: f32,
}

pub const FLASH_TIME: f32 = 0.3;
pub const TRAIL_TIME: f32 = 0.25;

pub struct Fx {
    pub particles: Vec<Particle>,
    pub flashes: Vec<(i32, f32)>,
    pub trails: Vec<Trail>,
    pub popups: Vec<Popup>,
    pub shake: f32,
    rng: Rng,
    drop: DropFx,
    clear: ClearFx,
    width: i32,
    visible: i32,
}

impl Fx {
    pub fn new(seed: u64, drop: DropFx, clear: ClearFx, width: i32, visible: i32) -> Fx {
        Fx {
            particles: Vec::new(),
            flashes: Vec::new(),
            trails: Vec::new(),
            popups: Vec::new(),
            shake: 0.0,
            rng: Rng::new(seed),
            drop,
            clear,
            width,
            visible,
        }
    }

    pub fn set_options(&mut self, drop: DropFx, clear: ClearFx) {
        self.drop = drop;
        self.clear = clear;
    }

    fn rand(&mut self) -> f32 {
        (self.rng.next_u64() % 10_000) as f32 / 10_000.0
    }

    pub fn popup(&mut self, text: impl Into<String>, dur: f32) {
        self.popups.push(Popup { text: text.into(), t: dur, max: dur });
    }

    fn burst(&mut self, x: f32, y: f32, block: Block, count: usize, power: f32) {
        for _ in 0..count {
            let a = self.rand() * std::f32::consts::TAU;
            let sp = (0.3 + self.rand()) * power;
            let life = 0.5 + self.rand() * 0.6;
            let size = 0.15 + self.rand() * 0.25;
            self.particles.push(Particle { x, y, vx: a.cos() * sp, vy: a.sin() * sp + power * 0.4, life, max_life: life, block, size });
        }
    }

    pub fn on_event(&mut self, ev: &GameEvent) {
        match ev {
            GameEvent::HardDrop { kind, cells, rows } => {
                if *rows > 0 && self.drop != DropFx::None {
                    self.trails.push(Trail { cells: *cells, rows: *rows, block: Block::Mino(*kind), t: TRAIL_TIME });
                }
                if self.drop == DropFx::TrailShake {
                    self.shake = self.shake.max(3.0);
                }
            }
            GameEvent::LineClear { rows, kinds, event } => {
                let big = rows.len() >= 4 || event.spin != SpinKind::None;
                for (i, &y) in rows.iter().enumerate() {
                    if self.clear.flash() {
                        self.flashes.push((y, FLASH_TIME));
                    }
                    if self.clear.particles() {
                        for (x, cell) in kinds[i].iter().enumerate() {
                            if let Some(b) = cell {
                                self.burst(x as f32 + 0.5, y as f32 + 0.5, *b, if big { 5 } else { 3 }, if big { 9.0 } else { 6.0 });
                            }
                        }
                    }
                }
                if self.clear.shake() {
                    self.shake = self.shake.max(if big { 9.0 } else { 2.0 + rows.len() as f32 });
                }
                if event.perfect_clear {
                    self.popup("PERFECT CLEAR!", 2.0);
                }
            }
            GameEvent::GarbageIn(n) => {
                if self.clear.shake() {
                    self.shake = self.shake.max(4.0 + *n as f32);
                }
            }
            GameEvent::LevelUp(l) => self.popup(format!("LEVEL {l}"), 1.5),
            GameEvent::TopOut => {
                if self.clear.particles() {
                    for x in 0..self.width {
                        self.burst(x as f32 + 0.5, self.visible as f32 - 1.0, Block::Garbage, 4, 8.0);
                    }
                }
                if self.clear.shake() {
                    self.shake = self.shake.max(12.0);
                }
            }
            _ => {}
        }
    }

    pub fn update(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.vy -= 22.0 * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
        for f in &mut self.flashes {
            f.1 -= dt;
        }
        self.flashes.retain(|f| f.1 > 0.0);
        for t in &mut self.trails {
            t.t -= dt;
        }
        self.trails.retain(|t| t.t > 0.0);
        for p in &mut self.popups {
            p.t -= dt;
        }
        self.popups.retain(|p| p.t > 0.0);
        self.shake = (self.shake - dt * 40.0).max(0.0);
    }

    /// Current shake offset in pixels.
    pub fn shake_offset(&mut self) -> (f32, f32) {
        if self.shake <= 0.0 {
            return (0.0, 0.0);
        }
        let s = self.shake;
        ((self.rand() * 2.0 - 1.0) * s, (self.rand() * 2.0 - 1.0) * s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::scoring::ClearEvent;

    fn clear_event() -> GameEvent {
        GameEvent::LineClear {
            rows: vec![0],
            kinds: vec![vec![Some(Block::Garbage); 10]],
            event: ClearEvent { lines: 1, spin: SpinKind::None, back_to_back: false, combo: 0, perfect_clear: false, points: 100 },
        }
    }

    #[test]
    fn effect_levels_are_respected() {
        let mut none = Fx::new(1, DropFx::None, ClearFx::None, 10, 20);
        none.on_event(&clear_event());
        none.on_event(&GameEvent::HardDrop { kind: crate::game::piece::PieceKind::T, cells: [(0, 5); 4], rows: 5 });
        assert!(none.flashes.is_empty() && none.particles.is_empty() && none.trails.is_empty() && none.shake == 0.0);

        let mut flash = Fx::new(1, DropFx::Trail, ClearFx::Flash, 10, 20);
        flash.on_event(&clear_event());
        flash.on_event(&GameEvent::HardDrop { kind: crate::game::piece::PieceKind::T, cells: [(0, 5); 4], rows: 5 });
        assert_eq!(flash.flashes.len(), 1);
        assert!(flash.particles.is_empty() && flash.shake == 0.0);
        assert_eq!(flash.trails.len(), 1);

        let mut full = Fx::new(1, DropFx::TrailShake, ClearFx::FlashParticlesShake, 10, 20);
        full.on_event(&clear_event());
        assert!(!full.particles.is_empty() && full.shake > 0.0);
    }
}
