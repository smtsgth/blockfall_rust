//! Playback of synthesized sounds via macroquad audio (design_spec §20, §31).

use crate::synth::{self, Instrument, Sfx};
use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bgm {
    Menu,
    Game,
}

pub struct Audio {
    sfx: Vec<(Sfx, Sound)>,
    menu: Option<Sound>,
    game: Option<Sound>,
    playing: Option<Bgm>,
    bgm_volume: f32,
    sfx_volume: f32,
    pub bgm_voice: usize,
    pub sfx_voice: usize,
}

async fn load_sfx(voice: usize) -> Vec<(Sfx, Sound)> {
    let inst = Instrument::for_effects(voice);
    let mut out = Vec::new();
    for s in Sfx::ALL {
        if let Ok(snd) = load_sound_from_bytes(&synth::sfx_wav(s, &inst)).await {
            out.push((s, snd));
        }
    }
    out
}

impl Audio {
    /// Synthesizes and loads every sound. Failures leave that sound silent.
    pub async fn load(bgm_voice: usize, sfx_voice: usize) -> Audio {
        let sfx = load_sfx(sfx_voice).await;
        let menu = load_sound_from_bytes(&synth::bgm_menu_wav(bgm_voice)).await.ok();
        let game = load_sound_from_bytes(&synth::bgm_game_wav(bgm_voice)).await.ok();
        Audio { sfx, menu, game, playing: None, bgm_volume: 0.6, sfx_volume: 0.7, bgm_voice, sfx_voice }
    }

    /// Re-synthesize the sound effects with another voice (§31: instant preview).
    pub async fn rebuild_sfx(&mut self, voice: usize) {
        if voice != self.sfx_voice {
            self.sfx = load_sfx(voice).await;
            self.sfx_voice = voice;
        }
    }

    /// Re-synthesize both BGM tracks with another voice and restart the current one.
    pub async fn rebuild_bgm(&mut self, voice: usize) {
        if voice == self.bgm_voice {
            return;
        }
        let playing = self.playing;
        self.set_bgm(None);
        self.menu = load_sound_from_bytes(&synth::bgm_menu_wav(voice)).await.ok();
        self.game = load_sound_from_bytes(&synth::bgm_game_wav(voice)).await.ok();
        self.bgm_voice = voice;
        self.set_bgm(playing);
    }

    pub fn set_volumes(&mut self, bgm: u32, sfx: u32) {
        self.bgm_volume = bgm as f32 / 10.0;
        self.sfx_volume = sfx as f32 / 10.0;
        if let Some(s) = self.current() {
            set_sound_volume(s, self.bgm_volume * 0.6);
        }
    }

    fn current(&self) -> Option<&Sound> {
        match self.playing? {
            Bgm::Menu => self.menu.as_ref(),
            Bgm::Game => self.game.as_ref(),
        }
    }

    pub fn play(&self, s: Sfx) {
        if self.sfx_volume <= 0.0 {
            return;
        }
        if let Some((_, snd)) = self.sfx.iter().find(|(k, _)| *k == s) {
            play_sound(snd, PlaySoundParams { looped: false, volume: self.sfx_volume });
        }
    }

    /// Switch background music; `None` stops it. Restarting the same track is a no-op.
    pub fn set_bgm(&mut self, b: Option<Bgm>) {
        if self.playing == b {
            return;
        }
        if let Some(s) = self.current() {
            stop_sound(s);
        }
        self.playing = b;
        if let Some(s) = self.current() {
            play_sound(s, PlaySoundParams { looped: true, volume: self.bgm_volume * 0.6 });
        }
    }
}
