//! User settings, AI tuning parameters and persistence (design_spec §18.4, §22).

use crate::ai::{AiConfig, AiPreset};
use crate::background;
use crate::fx::{ClearFx, DropFx};
use crate::game::MAX_HOLD_SLOTS;
use crate::lang::{set_lang, t, Lang};
use crate::voices;
use crate::game::bag::MAX_PREVIEW;
use crate::game::board::{DEFAULT_VISIBLE, DEFAULT_WIDTH, MAX_VISIBLE, MAX_WIDTH, MIN_VISIBLE, MIN_WIDTH};
use crate::theme::THEMES;
use std::path::PathBuf;

pub const MAX_PLAYERS: usize = 8;
pub const MIN_BLOCK_PX: u32 = 12;
pub const MAX_BLOCK_PX: u32 = 48;

/// What occupies a versus player slot (design_spec §28).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotKind {
    Human1,
    Human2,
    AiA,
    AiB,
}

impl SlotKind {
    pub const ALL: [SlotKind; 4] = [SlotKind::Human1, SlotKind::Human2, SlotKind::AiA, SlotKind::AiB];

    pub fn label(self) -> &'static str {
        match self {
            SlotKind::Human1 => t("1P（人間）", "1P (human)"),
            SlotKind::Human2 => t("2P（人間）", "2P (human)"),
            SlotKind::AiA => "AI A",
            SlotKind::AiB => "AI B",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            SlotKind::Human1 => "1P",
            SlotKind::Human2 => "2P",
            SlotKind::AiA => "AIA",
            SlotKind::AiB => "AIB",
        }
    }

    pub fn from_key(s: &str) -> Option<SlotKind> {
        SlotKind::ALL.into_iter().find(|k| k.key().eq_ignore_ascii_case(s))
    }

    pub fn is_human(self) -> bool {
        matches!(self, SlotKind::Human1 | SlotKind::Human2)
    }
}

/// Cycle a slot to the next kind, skipping humans already used by other slots
/// (only one 1P and one 2P on a keyboard).
pub fn cycle_slot(slots: &mut [SlotKind], index: usize, dir: i32) {
    let all = SlotKind::ALL;
    let mut i = all.iter().position(|k| *k == slots[index]).unwrap() as i32;
    for _ in 0..all.len() {
        i = (i + dir).rem_euclid(all.len() as i32);
        let cand = all[i as usize];
        let taken = cand.is_human() && slots.iter().enumerate().any(|(j, s)| j != index && *s == cand);
        if !taken {
            slots[index] = cand;
            return;
        }
    }
}

/// Resize the versus slot list, filling new slots with AI.
pub fn resize_slots(slots: &mut Vec<SlotKind>, n: usize) {
    let n = n.clamp(1, MAX_PLAYERS);
    while slots.len() < n {
        let k = if slots.len() % 2 == 1 { SlotKind::AiA } else { SlotKind::AiB };
        slots.push(k);
    }
    slots.truncate(n);
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub language: Lang,
    pub theme: usize,
    pub background: usize,
    pub bgm_volume: u32,
    pub sfx_volume: u32,
    /// Voice indices (0..50) for BGM and sound effects (§31)
    pub bgm_voice: usize,
    pub sfx_voice: usize,
    pub das_ms: u32,
    pub arr_ms: u32,
    pub vs_level: u32,
    pub ghost: bool,
    /// NEXT pieces shown (0..=6)
    pub next_count: u32,
    /// HOLD slots (0..=5, §36)
    pub hold_count: u32,
    pub countdown: bool,
    pub field_width: i32,
    pub field_height: i32,
    /// 0 = AUTO, otherwise cell size in px
    pub block_size: u32,
    pub drop_fx: DropFx,
    pub clear_fx: ClearFx,
    /// Garbage ratio in percent (0..=300, §30)
    pub garbage_ratio: u32,
    /// Garbage delay in tenths of a second (0..=50, §30)
    pub garbage_delay_ds: u32,
    /// Combo garbage bonus ratio in percent (0..=400, §39)
    pub combo_ratio: u32,
    /// Versus line-up (1..=8 slots)
    pub vs_slots: Vec<SlotKind>,
    /// AI used in VS AI and as the left AI in AI vs AI.
    pub ai: AiConfig,
    /// Right AI in AI vs AI.
    pub ai2: AiConfig,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: Lang::Ja,
            theme: 0,
            background: 0,
            bgm_volume: 6,
            sfx_volume: 7,
            bgm_voice: voices::DEFAULT_BGM_VOICE,
            sfx_voice: voices::DEFAULT_SFX_VOICE,
            das_ms: 167,
            arr_ms: 33,
            vs_level: 3,
            ghost: true,
            next_count: 5,
            hold_count: 1,
            countdown: true,
            field_width: DEFAULT_WIDTH,
            field_height: DEFAULT_VISIBLE,
            block_size: 0,
            drop_fx: DropFx::TrailShake,
            clear_fx: ClearFx::FlashParticlesShake,
            garbage_ratio: 100,
            garbage_delay_ds: 5,
            combo_ratio: 100,
            vs_slots: vec![SlotKind::Human1, SlotKind::AiA],
            ai: AiConfig::default(),
            ai2: AiConfig::preset(AiPreset::Hard),
        }
    }
}

/// An editable setting shown on the settings screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Language,
    Theme,
    Background,
    Bgm,
    Sfx,
    BgmVoice,
    SfxVoice,
    Das,
    Arr,
    VsLevel,
    Ghost,
    NextCount,
    HoldCount,
    Countdown,
    Width,
    Height,
    BlockSize,
    DropEffect,
    ClearEffect,
    GarbageRatio,
    GarbageDelay,
    ComboRatio,
    AiPreset,
    AiThink,
    AiMove,
    AiHold,
    AiDepth,
    AiWidth,
    AiMistake,
    WHeight,
    WHoles,
    WCover,
    WBump,
    WWell,
    WDanger,
    WLines,
    WAttack,
    WTetra,
}

pub const DISPLAY_FIELDS: [Field; 10] = [
    Field::Language,
    Field::Theme,
    Field::Background,
    Field::Width,
    Field::Height,
    Field::BlockSize,
    Field::NextCount,
    Field::Ghost,
    Field::DropEffect,
    Field::ClearEffect,
];

pub const GAME_FIELDS: [Field; 8] = [
    Field::HoldCount,
    Field::Countdown,
    Field::VsLevel,
    Field::GarbageRatio,
    Field::GarbageDelay,
    Field::ComboRatio,
    Field::Das,
    Field::Arr,
];

pub const SOUND_FIELDS: [Field; 4] = [Field::Bgm, Field::Sfx, Field::BgmVoice, Field::SfxVoice];

fn step_i32(v: &mut i32, dir: i32, min: i32, max: i32) {
    *v = (*v + dir).clamp(min, max);
}

fn cycle<T: Copy + PartialEq>(all: &[T], cur: T, dir: i32) -> T {
    let i = all.iter().position(|x| *x == cur).unwrap_or(0) as i32;
    all[(i + dir).rem_euclid(all.len() as i32) as usize]
}

fn wrap(v: usize, dir: i32, n: usize) -> usize {
    (v as i32 + dir).rem_euclid(n as i32) as usize
}

pub const AI_FIELDS: [Field; 16] = [
    Field::AiPreset,
    Field::AiThink,
    Field::AiMove,
    Field::AiHold,
    Field::AiDepth,
    Field::AiWidth,
    Field::AiMistake,
    Field::WHeight,
    Field::WHoles,
    Field::WCover,
    Field::WBump,
    Field::WWell,
    Field::WDanger,
    Field::WLines,
    Field::WAttack,
    Field::WTetra,
];

fn step_u32(v: &mut u32, dir: i32, step: u32, min: u32, max: u32) {
    let n = *v as i64 + dir as i64 * step as i64;
    *v = n.clamp(min as i64, max as i64) as u32;
}

fn step_f32(v: &mut f32, dir: i32, step: f32, min: f32, max: f32) {
    *v = ((*v + dir as f32 * step) * 100.0).round() / 100.0;
    *v = v.clamp(min, max);
}

fn on_off(b: bool) -> String {
    if b { t("オン", "On").into() } else { t("オフ", "Off").into() }
}

impl Field {
    /// Settings that only take effect when a new game starts (§38).
    pub fn next_game_only(self) -> bool {
        matches!(
            self,
            Field::Width
                | Field::Height
                | Field::HoldCount
                | Field::Countdown
                | Field::VsLevel
                | Field::GarbageRatio
                | Field::GarbageDelay
                | Field::ComboRatio
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Field::Language => t("言語 / Language", "Language / 言語"),
            Field::Theme => t("配色テーマ", "Color theme"),
            Field::Background => t("背景", "Background"),
            Field::Bgm => t("BGM 音量", "BGM volume"),
            Field::Sfx => t("効果音 音量", "Sound effect volume"),
            Field::BgmVoice => t("BGM 音色", "BGM voice"),
            Field::SfxVoice => t("効果音 音色", "Sound effect voice"),
            Field::Das => t("DAS（横移動の連射開始 ms）", "DAS (auto-shift delay, ms)"),
            Field::Arr => t("ARR（横移動の連射間隔 ms）", "ARR (auto-repeat rate, ms)"),
            Field::VsLevel => t("対戦レベル（落下速度）", "Versus level (gravity)"),
            Field::Ghost => t("ゴースト表示", "Ghost piece"),
            Field::NextCount => t("NEXT 表示数", "NEXT pieces shown"),
            Field::HoldCount => t("HOLD の数", "HOLD slots"),
            Field::Countdown => t("開始カウントダウン", "Start countdown"),
            Field::Width => t("フィールド幅（列）", "Field width (columns)"),
            Field::Height => t("フィールド高さ（段）", "Field height (rows)"),
            Field::BlockSize => t("ブロックの大きさ", "Block size"),
            Field::DropEffect => t("落下演出", "Drop effect"),
            Field::ClearEffect => t("行消去演出", "Line clear effect"),
            Field::GarbageRatio => t("おじゃま割合", "Garbage ratio"),
            Field::GarbageDelay => t("おじゃま送り遅延", "Garbage delay"),
            Field::ComboRatio => t("連続消し倍率", "Combo garbage ratio"),
            Field::AiPreset => t("AI プリセット", "AI preset"),
            Field::AiThink => t("思考時間（ms）", "Think time (ms)"),
            Field::AiMove => t("操作間隔（ms）", "Move interval (ms)"),
            Field::AiHold => t("ホールドを使う", "Use HOLD"),
            Field::AiDepth => t("先読みの深さ", "Lookahead depth"),
            Field::AiWidth => t("先読みの幅", "Lookahead width"),
            Field::AiMistake => t("ミス率（%）", "Mistake rate (%)"),
            Field::WHeight => t("重み: 高さの合計", "W: aggregate height"),
            Field::WHoles => t("重み: 穴", "W: holes"),
            Field::WCover => t("重み: 穴の上のブロック", "W: blocks over holes"),
            Field::WBump => t("重み: 凸凹", "W: bumpiness"),
            Field::WWell => t("重み: 余分な縦穴", "W: extra wells"),
            Field::WDanger => t("重み: 危険な高さ", "W: danger (high stack)"),
            Field::WLines => t("重み: 消去ライン", "W: lines cleared"),
            Field::WAttack => t("重み: 攻撃量", "W: attack"),
            Field::WTetra => t("重み: 4ライン消しボーナス", "W: 4-line bonus"),
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Field::Language => t("表示言語を切り替えます。", "Switch the display language."),
            Field::Background => t("背景の模様を選びます（色はテーマに従います）。", "Choose the background pattern (colors follow the theme)."),
            Field::BgmVoice => t("BGM の楽器の音色（50 種）。設定画面を閉じると反映されます。", "Instrument voice for the music (50 voices). Applied when you leave settings."),
            Field::SfxVoice => t("効果音の音色（50 種）。変更するとすぐに試聴できます。", "Instrument voice for sound effects (50 voices). Previewed immediately."),
            Field::HoldCount => t("ホールドできる数（0 でホールドなし）。満杯のときは一番古いものと入れ替え。", "How many pieces can be held (0 = no HOLD). When full, the oldest comes out."),
            Field::GarbageRatio => t("相手に送るおじゃまの量の倍率。端数は繰り越されます。", "Multiplier for garbage sent to opponents. Fractions carry over."),
            Field::GarbageDelay => t("受けたおじゃまが盤面に入れられるようになるまでの時間。", "Time before received garbage can be inserted into the field."),
            Field::ComboRatio => t("連続消しで増えるおじゃま（コンボ加算）に掛ける倍率。", "Multiplier for the extra garbage earned by combos."),
            Field::AiPreset => t("速度と強さをまとめて設定します。個別に変更すると CUSTOM になります。", "Sets speed and strength at once. Editing any value switches to CUSTOM."),
            Field::AiThink => t("新しいミノが出てから AI が動き始めるまでの時間。", "Delay before the AI starts moving a new piece."),
            Field::AiMove => t("AI の 1 操作ごとの間隔（0 = 一瞬で操作）。", "Time between AI inputs (0 = instant)."),
            Field::AiHold => t("AI がホールドを使えるようにします。", "Allow the AI to use HOLD."),
            Field::AiDepth => t("何個先のミノまで考えるか（0〜20、0 で先読みなし）。NEXT 表示数を超える分はまだ見えないミノも使います。", "How many upcoming pieces to consider (0-20, 0 = none). Beyond the NEXT count it also uses not-yet-shown pieces."),
            Field::AiWidth => t("各段で残す候補の数（0〜20、0 で先読みなし）。大きいほど強く、思考は重くなります。", "Boards kept per level (0-20, 0 = none). Larger is stronger but slower."),
            Field::AiMistake => t("最善ではない置き方（上位 5 つから）を選ぶ確率。", "Chance to pick a non-best placement (top 5)."),
            Field::WHeight => t("列の高さの合計 1 マスごとの減点。", "Penalty per cell of total column height."),
            Field::WHoles => t("ふさがれた空きマス 1 つごとの減点。", "Penalty per covered empty cell."),
            Field::WCover => t("穴の上に積まれたブロック 1 つごとの減点。", "Penalty per block stacked above holes."),
            Field::WBump => t("隣り合う列の高さの差に対する減点。", "Penalty for height differences between columns."),
            Field::WWell => t("2 本目以降の深い縦穴に対する減点。", "Penalty for deep wells beyond the first one."),
            Field::WDanger => t("高く積んだときの減点（2 乗）。", "Penalty (squared) for stacking high."),
            Field::WLines => t("消したライン 1 本ごとの加点（マイナスで温存傾向）。", "Reward per cleared line (negative = save lines)."),
            Field::WAttack => t("相手に送るおじゃま 1 段ごとの加点。", "Reward per garbage line sent."),
            Field::WTetra => t("4 ライン同時消しへの追加ボーナス。", "Extra reward for clearing 4 lines at once."),
            Field::VsLevel => t("すべての対戦モードで使う落下速度レベル。", "Gravity level used in all versus modes."),
            Field::Theme => t("画面全体の配色を切り替えます（右に色見本）。", "Switch the color theme (preview on the right)."),
            Field::Das => t("横移動キーを押し続けてから連続移動が始まるまで。", "Delay before held left/right starts repeating."),
            Field::Arr => t("連続移動の間隔（0 = 一瞬で壁まで）。", "Repeat interval (0 = instantly to the wall)."),
            Field::NextCount => t("画面に表示する NEXT の数（0 で非表示）。", "Number of NEXT pieces shown (0 hides it)."),
            Field::Countdown => t("ゲーム開始前の 3・2・1 カウントダウン。", "3-2-1 countdown before the game starts."),
            Field::Width => t("フィールドの列数（標準 10）。全モード共通。", "Columns (standard 10). Applies to all modes."),
            Field::Height => t("見えている段数（標準 20）。全モード共通。", "Visible rows (standard 20). Applies to all modes."),
            Field::BlockSize => t("1 マスの大きさ。AUTO は画面に合わせて最大化（入らない時は自動縮小）。", "Cell size. AUTO fits the window (shrinks automatically if needed)."),
            Field::DropEffect => t("ハードドロップ時の軌跡と着地の揺れ。", "Trail and landing shake on hard drop."),
            Field::ClearEffect => t("ライン消去時の光・粒子・揺れ（おじゃま受けの揺れも含む）。", "Flash, particles and shake on line clears (and garbage)."),
            Field::Bgm | Field::Sfx => t("0 で消音。", "0 = mute."),
            Field::Ghost => t("落下位置の影を表示します。", "Show where the piece will land."),
        }
    }

    /// `slot` selects the AI config (0 = AI A, 1 = AI B) for AI fields.
    pub fn value(self, s: &Settings, slot: usize) -> String {
        let ai = if slot == 1 { &s.ai2 } else { &s.ai };
        let w = &ai.weights;
        match self {
            Field::Language => s.language.label().into(),
            Field::Theme => THEMES[s.theme % THEMES.len()].name.into(),
            Field::Background => background::name(s.background).into(),
            Field::Bgm => s.bgm_volume.to_string(),
            Field::Sfx => s.sfx_volume.to_string(),
            Field::BgmVoice => voices::name(s.bgm_voice),
            Field::SfxVoice => voices::name(s.sfx_voice),
            Field::Das => s.das_ms.to_string(),
            Field::Arr => s.arr_ms.to_string(),
            Field::VsLevel => s.vs_level.to_string(),
            Field::Ghost => on_off(s.ghost),
            Field::NextCount => s.next_count.to_string(),
            Field::HoldCount => s.hold_count.to_string(),
            Field::Countdown => on_off(s.countdown),
            Field::Width => s.field_width.to_string(),
            Field::Height => s.field_height.to_string(),
            Field::BlockSize => {
                if s.block_size == 0 {
                    "AUTO".into()
                } else {
                    format!("{} px", s.block_size)
                }
            }
            Field::DropEffect => s.drop_fx.label().into(),
            Field::ClearEffect => s.clear_fx.label().into(),
            Field::GarbageRatio => format!("{} %", s.garbage_ratio),
            Field::GarbageDelay => format!("{:.1} {}", s.garbage_delay_ds as f32 / 10.0, t("秒", "s")),
            Field::ComboRatio => format!("{} %", s.combo_ratio),
            Field::AiPreset => ai.preset.name().into(),
            Field::AiThink => ai.think_ms.to_string(),
            Field::AiMove => ai.move_ms.to_string(),
            Field::AiHold => on_off(ai.use_hold),
            Field::AiDepth => ai.lookahead_depth.to_string(),
            Field::AiWidth => ai.lookahead_width.to_string(),
            Field::AiMistake => ai.mistake_pct.to_string(),
            Field::WHeight => format!("{:.1}", w.height),
            Field::WHoles => format!("{:.1}", w.holes),
            Field::WCover => format!("{:.1}", w.cover),
            Field::WBump => format!("{:.1}", w.bump),
            Field::WWell => format!("{:.1}", w.well),
            Field::WDanger => format!("{:.1}", w.danger),
            Field::WLines => format!("{:.1}", w.lines),
            Field::WAttack => format!("{:.1}", w.attack),
            Field::WTetra => format!("{:.1}", w.tetra),
        }
    }

    /// Change the value by one step in `dir` (-1 / +1).
    pub fn adjust(self, s: &mut Settings, dir: i32, slot: usize) {
        if AI_FIELDS.contains(&self) {
            self.adjust_ai(if slot == 1 { &mut s.ai2 } else { &mut s.ai }, dir);
            return;
        }
        match self {
            Field::Language => {
                s.language = cycle(&Lang::ALL, s.language, dir);
                set_lang(s.language);
            }
            Field::Theme => s.theme = wrap(s.theme, dir, THEMES.len()),
            Field::Background => s.background = wrap(s.background, dir, background::BACKGROUND_COUNT),
            Field::Bgm => step_u32(&mut s.bgm_volume, dir, 1, 0, 10),
            Field::Sfx => step_u32(&mut s.sfx_volume, dir, 1, 0, 10),
            Field::BgmVoice => s.bgm_voice = wrap(s.bgm_voice, dir, voices::VOICE_COUNT),
            Field::SfxVoice => s.sfx_voice = wrap(s.sfx_voice, dir, voices::VOICE_COUNT),
            Field::Das => step_u32(&mut s.das_ms, dir, 10, 50, 400),
            Field::Arr => step_u32(&mut s.arr_ms, dir, 5, 0, 200),
            Field::VsLevel => step_u32(&mut s.vs_level, dir, 1, 1, 15),
            Field::Ghost => s.ghost = !s.ghost,
            Field::NextCount => step_u32(&mut s.next_count, dir, 1, 0, MAX_PREVIEW as u32),
            Field::HoldCount => step_u32(&mut s.hold_count, dir, 1, 0, MAX_HOLD_SLOTS as u32),
            Field::Countdown => s.countdown = !s.countdown,
            Field::Width => step_i32(&mut s.field_width, dir, MIN_WIDTH, MAX_WIDTH),
            Field::Height => step_i32(&mut s.field_height, dir, MIN_VISIBLE, MAX_VISIBLE),
            Field::BlockSize => {
                // AUTO <-> 12..48 step 2
                let v = s.block_size as i32;
                let n = if v == 0 {
                    if dir > 0 { MIN_BLOCK_PX as i32 } else { MAX_BLOCK_PX as i32 }
                } else {
                    v + 2 * dir
                };
                s.block_size = if n < MIN_BLOCK_PX as i32 || n > MAX_BLOCK_PX as i32 { 0 } else { n as u32 };
            }
            Field::DropEffect => s.drop_fx = cycle(&DropFx::ALL, s.drop_fx, dir),
            Field::ClearEffect => s.clear_fx = cycle(&ClearFx::ALL, s.clear_fx, dir),
            Field::GarbageRatio => step_u32(&mut s.garbage_ratio, dir, 10, 0, 300),
            Field::GarbageDelay => step_u32(&mut s.garbage_delay_ds, dir, 1, 0, 50),
            Field::ComboRatio => step_u32(&mut s.combo_ratio, dir, 10, 0, 400),
            _ => {}
        }
    }

    fn adjust_ai(self, ai: &mut AiConfig, dir: i32) {
        let w = &mut ai.weights;
        match self {
            Field::AiPreset => {
                let all = AiPreset::ALL;
                let i = all.iter().position(|p| *p == ai.preset).unwrap_or(1) as i32;
                // CUSTOM is reached by editing values; cycle through the four presets.
                let next = all[((i + dir).rem_euclid(4)) as usize];
                *ai = AiConfig::preset(next);
                return;
            }
            Field::AiThink => step_u32(&mut ai.think_ms, dir, 50, 0, 2000),
            Field::AiMove => step_u32(&mut ai.move_ms, dir, 10, 0, 500),
            Field::AiHold => ai.use_hold = !ai.use_hold,
            Field::AiDepth => step_u32(&mut ai.lookahead_depth, dir, 1, 0, AiConfig::MAX_LOOKAHEAD),
            Field::AiWidth => step_u32(&mut ai.lookahead_width, dir, 1, 0, AiConfig::MAX_LOOKAHEAD),
            Field::AiMistake => step_u32(&mut ai.mistake_pct, dir, 1, 0, 100),
            Field::WHeight => step_f32(&mut w.height, dir, 0.1, 0.0, 50.0),
            Field::WHoles => step_f32(&mut w.holes, dir, 0.5, 0.0, 50.0),
            Field::WCover => step_f32(&mut w.cover, dir, 0.1, 0.0, 50.0),
            Field::WBump => step_f32(&mut w.bump, dir, 0.1, 0.0, 50.0),
            Field::WWell => step_f32(&mut w.well, dir, 0.5, 0.0, 50.0),
            Field::WDanger => step_f32(&mut w.danger, dir, 0.5, 0.0, 50.0),
            Field::WLines => step_f32(&mut w.lines, dir, 0.5, -20.0, 50.0),
            Field::WAttack => step_f32(&mut w.attack, dir, 0.5, 0.0, 50.0),
            Field::WTetra => step_f32(&mut w.tetra, dir, 0.5, 0.0, 50.0),
            _ => return,
        }
        ai.preset = AiPreset::Custom;
    }
}

fn ai_lines(prefix: &str, a: &AiConfig) -> Vec<(String, String)> {
    let w = &a.weights;
    [
        ("preset", a.preset.name().to_string()),
        ("think_ms", a.think_ms.to_string()),
        ("move_ms", a.move_ms.to_string()),
        ("use_hold", a.use_hold.to_string()),
        ("lookahead_depth", a.lookahead_depth.to_string()),
        ("lookahead_width", a.lookahead_width.to_string()),
        ("mistake_pct", a.mistake_pct.to_string()),
        ("w_height", w.height.to_string()),
        ("w_holes", w.holes.to_string()),
        ("w_cover", w.cover.to_string()),
        ("w_bump", w.bump.to_string()),
        ("w_well", w.well.to_string()),
        ("w_danger", w.danger.to_string()),
        ("w_lines", w.lines.to_string()),
        ("w_attack", w.attack.to_string()),
        ("w_tetra", w.tetra.to_string()),
    ]
    .into_iter()
    .map(|(k, v)| (format!("{prefix}{k}"), v))
    .collect()
}

fn parse_ai(a: &mut AiConfig, k: &str, v: &str) {
    let u = |d: u32| v.parse::<u32>().unwrap_or(d);
    let f = |d: f32| v.parse::<f32>().ok().filter(|x| x.is_finite()).unwrap_or(d);
    let b = |d: bool| v.parse::<bool>().unwrap_or(d);
    let w = &mut a.weights;
    match k {
        "preset" => {
            if let Some(p) = AiPreset::from_name(v) {
                a.preset = p;
            }
        }
        "think_ms" => a.think_ms = u(a.think_ms).min(2000),
        "move_ms" => a.move_ms = u(a.move_ms).min(500),
        "use_hold" => a.use_hold = b(a.use_hold),
        // v4.1 and earlier: on/off lookahead = depth 1, width 6
        "lookahead" => {
            let on = b(a.lookahead_depth > 0);
            (a.lookahead_depth, a.lookahead_width) = if on { (1, 6) } else { (0, 0) };
        }
        "lookahead_depth" => a.lookahead_depth = u(a.lookahead_depth).min(AiConfig::MAX_LOOKAHEAD),
        "lookahead_width" => a.lookahead_width = u(a.lookahead_width).min(AiConfig::MAX_LOOKAHEAD),
        "mistake_pct" => a.mistake_pct = u(a.mistake_pct).min(100),
        "w_height" => w.height = f(w.height),
        "w_holes" => w.holes = f(w.holes),
        "w_cover" => w.cover = f(w.cover),
        "w_bump" => w.bump = f(w.bump),
        "w_well" => w.well = f(w.well),
        "w_danger" => w.danger = f(w.danger),
        "w_lines" => w.lines = f(w.lines),
        "w_attack" => w.attack = f(w.attack),
        "w_tetra" => w.tetra = f(w.tetra),
        _ => {}
    }
}

impl Settings {
    pub fn to_text(&self) -> String {
        let mut out = String::from("# BLOCKFALL settings (key=value). Edit while the game is closed.\n");
        out.push_str("# ai_* = VS AI opponent and left AI in AI vs AI, ai2_* = right AI in AI vs AI\n");
        let mut lines: Vec<(String, String)> = [
            ("language", self.language.key().to_string()),
            ("theme", THEMES[self.theme % THEMES.len()].name.to_string()),
            ("background", background::key(self.background).to_string()),
            ("bgm_voice", (self.bgm_voice + 1).to_string()),
            ("sfx_voice", (self.sfx_voice + 1).to_string()),
            ("hold_count", self.hold_count.to_string()),
            ("garbage_ratio", self.garbage_ratio.to_string()),
            ("combo_ratio", self.combo_ratio.to_string()),
            ("garbage_delay", format!("{:.1}", self.garbage_delay_ds as f32 / 10.0)),
            ("bgm_volume", self.bgm_volume.to_string()),
            ("sfx_volume", self.sfx_volume.to_string()),
            ("das_ms", self.das_ms.to_string()),
            ("arr_ms", self.arr_ms.to_string()),
            ("vs_level", self.vs_level.to_string()),
            ("ghost", self.ghost.to_string()),
            ("next_count", self.next_count.to_string()),
            ("countdown", self.countdown.to_string()),
            ("field_width", self.field_width.to_string()),
            ("field_height", self.field_height.to_string()),
            ("block_size", if self.block_size == 0 { "auto".to_string() } else { self.block_size.to_string() }),
            ("drop_fx", self.drop_fx.key().to_string()),
            ("clear_fx", self.clear_fx.key().to_string()),
            ("vs_slots", self.vs_slots.iter().map(|k| k.key()).collect::<Vec<_>>().join(",")),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        lines.extend(ai_lines("ai_", &self.ai));
        lines.extend(ai_lines("ai2_", &self.ai2));
        for (k, v) in lines {
            out.push_str(&format!("{k}={v}\n"));
        }
        out
    }

    /// Unknown keys and bad values are ignored (defaults kept).
    pub fn from_text(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            if let Some(rest) = k.strip_prefix("ai2_") {
                parse_ai(&mut s.ai2, rest, v);
                continue;
            }
            if let Some(rest) = k.strip_prefix("ai_") {
                parse_ai(&mut s.ai, rest, v);
                continue;
            }
            let u = |d: u32| v.parse::<u32>().unwrap_or(d);
            let b = |d: bool| v.parse::<bool>().unwrap_or(d);
            match k {
                "theme" => {
                    if let Some(i) = THEMES.iter().position(|t| t.name.eq_ignore_ascii_case(v)) {
                        s.theme = i;
                    }
                }
                "bgm_volume" => s.bgm_volume = u(s.bgm_volume).min(10),
                "sfx_volume" => s.sfx_volume = u(s.sfx_volume).min(10),
                "das_ms" => s.das_ms = u(s.das_ms).clamp(50, 400),
                "arr_ms" => s.arr_ms = u(s.arr_ms).min(200),
                "vs_level" => s.vs_level = u(s.vs_level).clamp(1, 15),
                "ghost" => s.ghost = b(s.ghost),
                "next_count" => s.next_count = u(s.next_count).min(MAX_PREVIEW as u32),
                "language" => {
                    if let Some(l) = Lang::from_key(v) {
                        s.language = l;
                    }
                }
                "background" => {
                    if let Some(b) = background::from_key(v) {
                        s.background = b;
                    }
                }
                // stored 1-based (as shown on screen)
                "bgm_voice" => s.bgm_voice = (u(s.bgm_voice as u32 + 1).clamp(1, voices::VOICE_COUNT as u32) - 1) as usize,
                "sfx_voice" => s.sfx_voice = (u(s.sfx_voice as u32 + 1).clamp(1, voices::VOICE_COUNT as u32) - 1) as usize,
                "hold_count" => s.hold_count = u(s.hold_count).min(MAX_HOLD_SLOTS as u32),
                "garbage_ratio" => s.garbage_ratio = u(s.garbage_ratio).min(300) / 10 * 10,
                "combo_ratio" => s.combo_ratio = u(s.combo_ratio).min(400) / 10 * 10,
                "garbage_delay" => {
                    if let Ok(x) = v.parse::<f32>() {
                        s.garbage_delay_ds = (x * 10.0).round().clamp(0.0, 50.0) as u32;
                    }
                }
                "countdown" => s.countdown = b(s.countdown),
                "field_width" => s.field_width = v.parse::<i32>().unwrap_or(s.field_width).clamp(MIN_WIDTH, MAX_WIDTH),
                "field_height" => s.field_height = v.parse::<i32>().unwrap_or(s.field_height).clamp(MIN_VISIBLE, MAX_VISIBLE),
                "block_size" => {
                    s.block_size = match v.parse::<u32>() {
                        Ok(n) if (MIN_BLOCK_PX..=MAX_BLOCK_PX).contains(&n) => n,
                        _ => 0,
                    }
                }
                "drop_fx" => {
                    if let Some(d) = DropFx::ALL.into_iter().find(|d| d.key() == v) {
                        s.drop_fx = d;
                    }
                }
                "clear_fx" => {
                    if let Some(c) = ClearFx::ALL.into_iter().find(|c| c.key() == v) {
                        s.clear_fx = c;
                    }
                }
                "vs_slots" => {
                    let mut slots: Vec<SlotKind> = Vec::new();
                    for k in v.split(',').filter_map(|t| SlotKind::from_key(t.trim())) {
                        if slots.len() < MAX_PLAYERS && !(k.is_human() && slots.contains(&k)) {
                            slots.push(k);
                        }
                    }
                    if !slots.is_empty() {
                        s.vs_slots = slots;
                    }
                }
                _ => {}
            }
        }
        s
    }

    pub fn path() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("blockfall_settings.txt")
    }

    pub fn load() -> Settings {
        std::fs::read_to_string(Self::path()).map(|t| Self::from_text(&t)).unwrap_or_default()
    }

    pub fn save(&self) {
        let _ = std::fs::write(Self::path(), self.to_text());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // T21
    #[test]
    fn round_trip() {
        let mut s = Settings {
            theme: 4,
            bgm_volume: 2,
            ghost: false,
            next_count: 2,
            hold_count: 3,
            garbage_ratio: 150,
            garbage_delay_ds: 23,
            combo_ratio: 250,
            bgm_voice: 42,
            sfx_voice: 7,
            background: 6,
            language: Lang::En,
            countdown: false,
            field_width: 12,
            field_height: 24,
            block_size: 30,
            drop_fx: DropFx::Trail,
            clear_fx: ClearFx::Flash,
            vs_slots: vec![SlotKind::Human1, SlotKind::Human2, SlotKind::AiA, SlotKind::AiB, SlotKind::AiA],
            ..Settings::default()
        };
        Field::WHoles.adjust(&mut s, 1, 0);
        Field::AiMove.adjust(&mut s, -1, 0);
        Field::WBump.adjust(&mut s, 1, 1);
        assert_eq!(s.ai2.preset, AiPreset::Custom);
        assert_eq!(s.ai.preset, AiPreset::Custom);
        let back = Settings::from_text(&s.to_text());
        assert_eq!(back, s);
    }

    #[test]
    fn preset_cycle_and_garbage_input() {
        let mut s = Settings::default();
        Field::AiPreset.adjust(&mut s, 1, 0);
        assert_eq!(s.ai.preset, AiPreset::Hard);
        assert_eq!(s.ai, AiConfig::preset(AiPreset::Hard));
        let t = Settings::from_text("bgm_volume=99\nnonsense\nai_w_holes=abc\ntheme=mint");
        assert_eq!(t.bgm_volume, 10);
        assert_eq!(t.ai.weights.holes, Settings::default().ai.weights.holes);
        assert_eq!(THEMES[t.theme].name, "MINT");
    }

    // T29
    #[test]
    fn slots_and_block_size_rules() {
        let mut slots = vec![SlotKind::Human1, SlotKind::AiA];
        // cycling slot 1 forward skips Human1 (already used) -> AiB -> Human2 ...
        cycle_slot(&mut slots, 1, 1);
        assert_eq!(slots[1], SlotKind::AiB);
        cycle_slot(&mut slots, 1, 1);
        assert_eq!(slots[1], SlotKind::Human2);
        resize_slots(&mut slots, 8);
        assert_eq!(slots.len(), 8);
        assert!(slots[2..].iter().all(|k| !k.is_human()));
        resize_slots(&mut slots, 99);
        assert_eq!(slots.len(), MAX_PLAYERS);
        // duplicated humans in the file are dropped
        let t = Settings::from_text("vs_slots=1P,1P,AIA,2P,2P");
        assert_eq!(t.vs_slots, vec![SlotKind::Human1, SlotKind::AiA, SlotKind::Human2]);
        // block size: AUTO <-> 12 .. 48
        let mut s = Settings::default();
        Field::BlockSize.adjust(&mut s, 1, 0);
        assert_eq!(s.block_size, MIN_BLOCK_PX);
        Field::BlockSize.adjust(&mut s, -1, 0);
        assert_eq!(s.block_size, 0);
        Field::BlockSize.adjust(&mut s, -1, 0);
        assert_eq!(s.block_size, MAX_BLOCK_PX);
        // NEXT count 0..6
        for _ in 0..10 {
            Field::NextCount.adjust(&mut s, 1, 0);
        }
        assert_eq!(s.next_count, 6);
    }

    #[test]
    fn lookahead_settings_range_and_legacy_key() {
        let mut s = Settings::default();
        for _ in 0..30 {
            Field::AiDepth.adjust(&mut s, 1, 0);
            Field::AiWidth.adjust(&mut s, 1, 1);
        }
        assert_eq!(s.ai.lookahead_depth, 20);
        assert_eq!(s.ai2.lookahead_width, 20);
        let back = Settings::from_text(&s.to_text());
        assert_eq!(back.ai, s.ai);
        assert_eq!(back.ai2, s.ai2);
        let legacy = Settings::from_text("ai_lookahead=false\nai2_lookahead=true");
        assert_eq!((legacy.ai.lookahead_depth, legacy.ai.lookahead_width), (0, 0));
        assert_eq!((legacy.ai2.lookahead_depth, legacy.ai2.lookahead_width), (1, 6));
    }
}
