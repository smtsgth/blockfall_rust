//! BLOCKFALL — a guideline-compliant falling block puzzle game.

mod ai;
mod audio;
mod background;
mod font;
mod fx;
mod game;
mod input;
mod lang;
mod menu;
mod render;
mod session;
mod settings;
mod synth;
mod theme;
mod voices;

use audio::{Audio, Bgm};
use input::MenuNav;
use macroquad::prelude::*;
use menu::{SettingsMenu, SetupAction, TitleAction, TitleMenu, VersusSetup};
use session::{Mode, Session, State};
use settings::{Settings, SlotKind};
use synth::Sfx;

enum Screen {
    Title(TitleMenu),
    Settings(SettingsMenu),
    Setup(VersusSetup),
    /// A running session, optionally with the settings screen opened from pause (§38).
    Play(Box<Session>, Option<SettingsMenu>),
}

fn window_conf() -> Conf {
    Conf {
        window_title: "BLOCKFALL".to_owned(),
        window_width: render::WINDOW_W,
        window_height: render::WINDOW_H,
        window_resizable: true,
        high_dpi: false,
        ..Default::default()
    }
}

fn new_seed() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0x1234_5678)
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut settings = Settings::load();
    lang::set_lang(settings.language);

    // Loading screen while the font loads and sounds are synthesized
    loading_screen(&settings).await;
    font::install_windows_font();
    let mut audio = Audio::load(settings.bgm_voice, settings.sfx_voice).await;
    audio.set_volumes(settings.bgm_volume, settings.sfx_volume);

    // `--watch` starts AI vs AI immediately (demo / AI tuning).
    let mut screen = if std::env::args().any(|a| a == "--watch") {
        Screen::Play(Box::new(Session::versus(&[SlotKind::AiA, SlotKind::AiB], &settings, new_seed())), None)
    } else {
        Screen::Title(TitleMenu::default())
    };
    let mut best: u64 = 0;
    let mut time = 0.0f32;
    let mut nav_state = MenuNav::default();

    loop {
        // Clamp dt so a stalled frame (window drag etc.) does not teleport pieces.
        let dt = (get_frame_time() as f64).min(0.1);
        time += dt as f32;
        let mut sounds: Vec<Sfx> = Vec::new();
        let mut next: Option<Screen> = None;
        let nav = nav_state.update(dt);
        let mut paused_menu_closed = false;

        match &mut screen {
            Screen::Title(menu) => {
                audio.set_bgm(Some(Bgm::Menu));
                match menu.update(&nav, &mut sounds) {
                    TitleAction::Marathon => next = Some(Screen::Play(Box::new(Session::marathon(&settings, new_seed())), None)),
                    TitleAction::Versus => next = Some(Screen::Setup(VersusSetup::default())),
                    TitleAction::Settings => next = Some(Screen::Settings(SettingsMenu::default())),
                    TitleAction::Quit => break,
                    TitleAction::None => {}
                }
                menu.draw(&settings, best, time);
            }
            Screen::Settings(menu) => {
                audio.set_bgm(Some(Bgm::Menu));
                if run_settings(menu, &nav, &mut settings, &mut audio, &mut sounds).await {
                    next = Some(Screen::Title(TitleMenu { cursor: 2 }));
                }
                menu.draw(&settings, time);
            }
            Screen::Setup(menu) => {
                audio.set_bgm(Some(Bgm::Menu));
                match menu.update(&nav, &mut settings, &mut sounds) {
                    SetupAction::Start => {
                        settings.save();
                        next = Some(Screen::Play(Box::new(Session::versus(&settings.vs_slots, &settings, new_seed())), None));
                    }
                    SetupAction::Back => {
                        settings.save();
                        next = Some(Screen::Title(TitleMenu { cursor: 1 }));
                    }
                    SetupAction::None => {}
                }
                menu.draw(&settings, time);
            }
            // §38: settings opened from the pause screen, drawn over the paused game
            Screen::Play(s, Some(menu)) => {
                if run_settings(menu, &nav, &mut settings, &mut audio, &mut sounds).await {
                    s.apply_live_settings(&settings);
                    paused_menu_closed = true;
                } else {
                    menu.draw(&settings, time);
                }
            }
            Screen::Play(s, menu_slot) => {
                audio.set_bgm(Some(Bgm::Game));
                let over = matches!(s.state, State::Over { .. });
                if s.mode == Mode::Marathon {
                    best = best.max(s.players[0].game.scoring.score);
                }
                if over {
                    if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
                        s.rematch(&settings, new_seed());
                        sounds.push(Sfx::MenuSelect);
                    } else if is_key_pressed(KeyCode::Q) || is_key_pressed(KeyCode::Escape) {
                        next = Some(Screen::Title(TitleMenu::default()));
                    }
                } else if s.paused {
                    if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::F1) {
                        s.paused = false;
                    } else if is_key_pressed(KeyCode::S) {
                        sounds.push(Sfx::MenuSelect);
                        let mut m = SettingsMenu::default();
                        m.in_game = true;
                        *menu_slot = Some(m);
                    } else if is_key_pressed(KeyCode::R) {
                        let slots = s.slots.clone();
                        **s = if s.mode == Mode::Marathon { Session::marathon(&settings, new_seed()) } else { Session::versus(&slots, &settings, new_seed()) };
                    } else if is_key_pressed(KeyCode::Q) {
                        next = Some(Screen::Title(TitleMenu::default()));
                    }
                } else if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::F1) {
                    s.paused = true;
                    sounds.push(Sfx::MenuSelect);
                }
                sounds.extend(s.update(dt));
                render::draw_session(theme::theme(settings.theme), s, &settings, time);
            }
        }

        // De-duplicate sounds triggered in the same frame
        sounds.dedup();
        for snd in sounds {
            audio.play(snd);
        }
        if paused_menu_closed {
            if let Screen::Play(_, m) = &mut screen {
                *m = None;
            }
        }
        if let Some(s) = next {
            screen = s;
        }
        next_frame().await;
    }
}

async fn loading_screen(settings: &Settings) {
    let th = theme::theme(settings.theme);
    clear_background(render::rgb(th.bg_top));
    render::text_centered(lang::t("読み込み中…", "LOADING..."), screen_width() / 2.0, screen_height() / 2.0, 40, render::rgb(th.text));
    next_frame().await;
}

/// Settings screen logic shared by the title and pause menus. Returns true when closed.
async fn run_settings(menu: &mut SettingsMenu, nav: &input::Nav, settings: &mut Settings, audio: &mut Audio, sounds: &mut Vec<Sfx>) -> bool {
    let before = (settings.bgm_volume, settings.sfx_volume);
    let done = menu.update(nav, settings, sounds);
    if before != (settings.bgm_volume, settings.sfx_volume) {
        audio.set_volumes(settings.bgm_volume, settings.sfx_volume);
    }
    // §31: effects voice is re-synthesized right away and previewed
    if settings.sfx_voice != audio.sfx_voice {
        audio.rebuild_sfx(settings.sfx_voice).await;
        sounds.clear();
        sounds.push(Sfx::Clear3);
    }
    if done {
        settings.save();
        // §31: BGM voice is applied when leaving the settings screen
        if settings.bgm_voice != audio.bgm_voice {
            loading_screen(settings).await;
            audio.rebuild_bgm(settings.bgm_voice).await;
        }
    }
    done
}
