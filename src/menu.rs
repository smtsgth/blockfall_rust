//! Title menu, versus setup and settings screen (design_spec §16, §22, §28, §33).

use crate::game::board::Block;
use crate::game::piece::PieceKind;
use crate::input::Nav;
use crate::lang::t;
use crate::render::{block_color, draw_background, draw_block, rgb, rgba, sh, sw, text_centered};
use crate::settings::{cycle_slot, resize_slots, Field, Settings, AI_FIELDS, DISPLAY_FIELDS, GAME_FIELDS, MAX_PLAYERS, SOUND_FIELDS};
use crate::synth::Sfx;
use crate::theme::theme;
use macroquad::prelude::*;

pub enum TitleAction {
    None,
    Marathon,
    Versus,
    Settings,
    Quit,
}

fn title_items() -> [(&'static str, &'static str); 4] {
    [
        (t("マラソン", "Marathon"), t("ひとりで 150 ライン消去をめざす", "Clear 150 lines on your own")),
        (t("対戦", "Versus"), t("1〜8 人で対戦（人間 2 人まで + AI）・AI 同士の観戦", "1-8 players (up to 2 humans + AI), or watch AIs")),
        (t("設定", "Settings"), t("表示・ゲーム・サウンド・AI の調整", "Display, game rules, sound and AI tuning")),
        (t("終了", "Quit"), ""),
    ]
}

fn confirm_pressed() -> bool {
    is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) || is_key_pressed(KeyCode::Space)
}

fn back_pressed() -> bool {
    is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Backspace)
}

#[derive(Default)]
pub struct TitleMenu {
    pub cursor: usize,
}

impl TitleMenu {
    pub fn update(&mut self, nav: &Nav, sounds: &mut Vec<Sfx>) -> TitleAction {
        let n = title_items().len();
        if nav.down {
            self.cursor = (self.cursor + 1) % n;
            sounds.push(Sfx::MenuMove);
        }
        if nav.up {
            self.cursor = (self.cursor + n - 1) % n;
            sounds.push(Sfx::MenuMove);
        }
        if confirm_pressed() {
            sounds.push(Sfx::MenuSelect);
            return match self.cursor {
                0 => TitleAction::Marathon,
                1 => TitleAction::Versus,
                2 => TitleAction::Settings,
                _ => TitleAction::Quit,
            };
        }
        if is_key_pressed(KeyCode::Escape) {
            return TitleAction::Quit;
        }
        TitleAction::None
    }

    pub fn draw(&self, settings: &Settings, best: u64, time: f32) {
        let th = theme(settings.theme);
        draw_background(th, settings.background, time);
        let cx = sw() / 2.0;

        // Logo bouncing gently
        let title = "BLOCKFALL";
        let size = 110u16;
        let m = measure_text(title, None, size, 1.0);
        let mut x = cx - m.width / 2.0;
        for (i, ch) in title.chars().enumerate() {
            let s = ch.to_string();
            let w = measure_text(&s, None, size, 1.0).width;
            let dy = (time * 2.5 + i as f32 * 0.6).sin() * 6.0;
            draw_text(&s, x + 4.0, 196.0 + dy + 4.0, size as f32, Color::new(0.0, 0.0, 0.0, 0.12));
            draw_text(&s, x, 196.0 + dy, size as f32, crate::render::tint(rgb(th.pieces[i % 7]), 0.15));
            x += w;
        }
        for (i, k) in PieceKind::ALL.iter().enumerate() {
            let bx = cx - 7.0 * 30.0 / 2.0 + i as f32 * 30.0;
            draw_block(bx, 228.0, 26.0, block_color(th, Block::Mino(*k)));
        }

        for (i, (label, desc)) in title_items().iter().enumerate() {
            let y = 350.0 + i as f32 * 62.0;
            let sel = i == self.cursor;
            if sel {
                let pulse = 0.35 + 0.15 * (time * 5.0).sin();
                draw_rectangle(cx - 220.0, y - 36.0, 440.0, 50.0, rgba(th.accent, pulse));
                draw_rectangle_lines(cx - 220.0, y - 36.0, 440.0, 50.0, 2.0, rgb(th.accent));
            }
            text_centered(label, cx, y, if sel { 40 } else { 34 }, if sel { rgb(th.text) } else { rgb(th.dim) });
            if sel && !desc.is_empty() {
                text_centered(desc, cx, sh() - 60.0, 22, rgb(th.text));
            }
        }
        if best > 0 {
            text_centered(&format!("{}  {best}", t("マラソン ベスト", "Marathon best")), cx, sh() - 25.0, 20, rgb(th.dim));
        }
        draw_text(t("↑↓ 選択    Enter 決定", "Up/Down select    Enter OK"), 20.0, sh() - 15.0, 18.0, rgb(th.dim));
    }
}

pub enum SetupAction {
    None,
    Start,
    Back,
}

/// Versus line-up screen (design_spec §28). Edits `settings.vs_slots`.
#[derive(Default)]
pub struct VersusSetup {
    cursor: usize,
}

impl VersusSetup {
    /// Rows: 0 = player count, 1..=n = slots, n+1 = start.
    fn rows(s: &Settings) -> usize {
        s.vs_slots.len() + 2
    }

    pub fn update(&mut self, nav: &Nav, s: &mut Settings, sounds: &mut Vec<Sfx>) -> SetupAction {
        let n = Self::rows(s);
        if nav.down {
            self.cursor = (self.cursor + 1) % n;
            sounds.push(Sfx::MenuMove);
        }
        if nav.up {
            self.cursor = (self.cursor + n - 1) % n;
            sounds.push(Sfx::MenuMove);
        }
        let dir = if nav.right {
            1
        } else if nav.left {
            -1
        } else {
            0
        };
        let start_row = s.vs_slots.len() + 1;
        if dir != 0 {
            if self.cursor == 0 {
                let count = (s.vs_slots.len() as i32 + dir).clamp(1, MAX_PLAYERS as i32) as usize;
                resize_slots(&mut s.vs_slots, count);
            } else if self.cursor < start_row {
                cycle_slot(&mut s.vs_slots, self.cursor - 1, dir);
            }
            sounds.push(Sfx::MenuMove);
            self.cursor = self.cursor.min(Self::rows(s) - 1);
        }
        if confirm_pressed() {
            sounds.push(Sfx::MenuSelect);
            if self.cursor == start_row || self.cursor == 0 {
                return SetupAction::Start;
            }
            cycle_slot(&mut s.vs_slots, self.cursor - 1, 1);
        }
        if back_pressed() {
            sounds.push(Sfx::MenuSelect);
            return SetupAction::Back;
        }
        SetupAction::None
    }

    pub fn draw(&self, s: &Settings, time: f32) {
        let th = theme(s.theme);
        draw_background(th, s.background, time);
        let cx = sw() / 2.0;
        text_centered(t("対戦の設定", "Versus setup"), cx, 70.0, 48, rgb(th.accent));
        let n = s.vs_slots.len();
        let row_h = 46.0;
        let top = 140.0;
        let panel_x = cx - 300.0;
        let total = Self::rows(s) as f32 * row_h + 10.0;
        draw_rectangle(panel_x, top - 32.0, 600.0, total, rgba(th.field, 0.9));
        draw_rectangle_lines(panel_x, top - 32.0, 600.0, total, 2.0, rgb(th.frame));
        for row in 0..Self::rows(s) {
            let y = top + row as f32 * row_h;
            let sel = row == self.cursor;
            if sel {
                draw_rectangle(panel_x + 4.0, y - row_h * 0.68, 592.0, row_h - 4.0, rgba(th.accent, 0.25));
            }
            let col = if sel { rgb(th.text) } else { rgb(th.dim) };
            let (label, value) = if row == 0 {
                (t("人数", "Players").to_string(), format!("{n}{}", t(" 人", "")))
            } else if row <= n {
                let k = s.vs_slots[row - 1];
                (format!("{} {row}", t("プレイヤー", "Player")), k.label().to_string())
            } else {
                (t("▶ 対戦開始", "▶ Start").to_string(), String::new())
            };
            draw_text(&label, panel_x + 24.0, y, 26.0, col);
            let shown = if sel && !value.is_empty() { format!("<  {value}  >") } else { value };
            let w = measure_text(&shown, None, 26, 1.0).width;
            draw_text(&shown, panel_x + 576.0 - w, y, 26.0, if sel { rgb(th.accent) } else { col });
        }
        let humans = s.vs_slots.iter().filter(|k| k.is_human()).count();
        let note = match humans {
            0 => t("全員 AI: 観戦モード（AI A / AI B の設定は「設定」画面で調整）", "All AI: watch mode (tune AI A / AI B in Settings)"),
            1 if n == 1 => t("1 人: おじゃまなしの練習（対戦ルール）", "1 player: practice with versus rules (no garbage)"),
            _ => t("人間は 1P・2P の 2 人まで（2 人のときは 1P = WASD、2P = 矢印キー）", "Up to 2 humans (with both: 1P = WASD, 2P = arrow keys)"),
        };
        text_centered(note, cx, sh() - 70.0, 20, rgb(th.text));
        text_centered(t("↑↓ 項目   ←→ 変更   Enter 開始   Esc 戻る", "Up/Down item   Left/Right change   Enter start   Esc back"), cx, sh() - 30.0, 18, rgb(th.dim));
    }
}

/// Settings pages: display / game / sound / AI A / AI B.
const PAGE_COUNT: usize = 5;

#[derive(Default)]
pub struct SettingsMenu {
    page: usize,
    cursor: usize,
    /// Opened from the pause screen (§38): marks settings that apply next game.
    pub in_game: bool,
}

impl SettingsMenu {
    fn fields(&self) -> &'static [Field] {
        match self.page {
            0 => &DISPLAY_FIELDS,
            1 => &GAME_FIELDS,
            2 => &SOUND_FIELDS,
            _ => &AI_FIELDS,
        }
    }

    /// Which AI config the AI page edits (page 3 = AI A, page 4 = AI B).
    fn slot(&self) -> usize {
        if self.page == 4 {
            1
        } else {
            0
        }
    }

    fn page_name(i: usize) -> &'static str {
        match i {
            0 => t("表示", "Display"),
            1 => t("ゲーム", "Game"),
            2 => t("サウンド", "Sound"),
            3 => "AI A",
            _ => "AI B",
        }
    }

    /// Returns true when the user leaves the screen.
    pub fn update(&mut self, nav: &Nav, s: &mut Settings, sounds: &mut Vec<Sfx>) -> bool {
        if is_key_pressed(KeyCode::Tab) || is_key_pressed(KeyCode::PageDown) || is_key_pressed(KeyCode::PageUp) {
            let back = is_key_pressed(KeyCode::PageUp) || is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
            self.page = (self.page + if back { PAGE_COUNT - 1 } else { 1 }) % PAGE_COUNT;
            self.cursor = 0;
            sounds.push(Sfx::MenuSelect);
            return false;
        }
        let n = self.fields().len();
        if nav.down {
            self.cursor = (self.cursor + 1) % n;
            sounds.push(Sfx::MenuMove);
        }
        if nav.up {
            self.cursor = (self.cursor + n - 1) % n;
            sounds.push(Sfx::MenuMove);
        }
        let dir = if nav.right || is_key_pressed(KeyCode::Enter) {
            1
        } else if nav.left {
            -1
        } else {
            0
        };
        if dir != 0 {
            self.fields()[self.cursor].adjust(s, dir, self.slot());
            sounds.push(Sfx::MenuMove);
        }
        if back_pressed() {
            sounds.push(Sfx::MenuSelect);
            return true;
        }
        false
    }

    pub fn draw(&self, s: &Settings, time: f32) {
        let th = theme(s.theme);
        draw_background(th, s.background, time);
        let cx = sw() / 2.0;
        text_centered(t("設定", "Settings"), cx, 64.0, 48, rgb(th.accent));

        // Tabs
        let tab_w = 150.0;
        let tabs_x = cx - (tab_w + 10.0) * PAGE_COUNT as f32 / 2.0;
        for i in 0..PAGE_COUNT {
            let x = tabs_x + i as f32 * (tab_w + 10.0);
            let sel = i == self.page;
            draw_rectangle(x, 88.0, tab_w, 38.0, if sel { rgba(th.accent, 0.4) } else { rgba(th.field, 0.8) });
            draw_rectangle_lines(x, 88.0, tab_w, 38.0, 2.0, rgb(th.frame));
            text_centered(Self::page_name(i), x + tab_w / 2.0, 115.0, 24, if sel { rgb(th.text) } else { rgb(th.dim) });
        }

        let fields = self.fields();
        let row_h = if fields.len() > 10 { 33.0 } else { 42.0 };
        let top = 186.0;
        let panel_x = cx - 380.0;
        let panel_w = 760.0;
        draw_rectangle(panel_x, top - 30.0, panel_w, row_h * fields.len() as f32 + 18.0, rgba(th.field, 0.9));
        draw_rectangle_lines(panel_x, top - 30.0, panel_w, row_h * fields.len() as f32 + 18.0, 2.0, rgb(th.frame));
        for (i, f) in fields.iter().enumerate() {
            let y = top + i as f32 * row_h;
            let sel = i == self.cursor;
            if sel {
                draw_rectangle(panel_x + 4.0, y - row_h * 0.7, panel_w - 8.0, row_h - 4.0, rgba(th.accent, 0.25));
            }
            let col = if sel { rgb(th.text) } else { rgb(th.dim) };
            draw_text(f.label(), panel_x + 20.0, y, 23.0, col);
            let mut val = f.value(s, self.slot());
            if self.in_game && f.next_game_only() {
                val = format!("{val}  {}", t("（次のゲームから）", "(next game)"));
            }
            let shown = if sel { format!("<  {val}  >") } else { val };
            let w = measure_text(&shown, None, 23, 1.0).width;
            draw_text(&shown, panel_x + panel_w - 20.0 - w, y, 23.0, if sel { rgb(th.accent) } else { col });
        }

        let help = fields[self.cursor].help();
        text_centered(help, cx, sh() - 70.0, 20, rgb(th.text));
        let page_note = match self.page {
            3 => t("AI A: 対戦で「AI A」を選んだ枠に使われます", "AI A: used by every slot set to \"AI A\" in versus"),
            4 => t("AI B: 対戦で「AI B」を選んだ枠に使われます", "AI B: used by every slot set to \"AI B\" in versus"),
            _ => "",
        };
        text_centered(page_note, cx, 150.0, 18, rgb(th.dim));
        text_centered(
            t("↑↓ 項目   ←→ 変更（長押しで連続）   Tab ページ切替   Esc 保存して戻る", "Up/Down item   Left/Right change (hold to repeat)   Tab page   Esc save & back"),
            cx,
            sh() - 30.0,
            18,
            rgb(th.dim),
        );

        // Block preview on the display page
        if self.page == 0 {
            let px = panel_x + panel_w + 20.0;
            for (i, k) in PieceKind::ALL.iter().enumerate() {
                draw_block(px, top - 20.0 + i as f32 * 30.0, 26.0, block_color(th, Block::Mino(*k)));
            }
            draw_block(px, top - 20.0 + 7.0 * 30.0, 26.0, block_color(th, Block::Garbage));
        }
    }
}
