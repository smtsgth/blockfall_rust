//! Drawing (design_spec §14, §19, §21, §26–§28).

use crate::fx::{Fx, FLASH_TIME, TRAIL_TIME};
use crate::game::board::Block;
use crate::game::piece::{PieceKind, Rotation};
use crate::game::scoring::MAX_LEVEL;
use crate::game::Game;
use crate::session::{Mode, Player, Session, State};
use crate::settings::{Settings, SlotKind};
use crate::lang::t;
use crate::theme::{Rgb, Theme};
use macroquad::prelude::*;

/// Initial window size (the window is resizable).
pub const WINDOW_W: i32 = 1280;
pub const WINDOW_H: i32 = 760;

/// Current window width / height.
pub fn sw() -> f32 {
    screen_width()
}
pub fn sh() -> f32 {
    screen_height()
}

pub fn rgb(c: Rgb) -> Color {
    Color::from_rgba(c[0], c[1], c[2], 255)
}

pub fn rgba(c: Rgb, a: f32) -> Color {
    let mut col = rgb(c);
    col.a = a;
    col
}

fn kind_index(k: PieceKind) -> usize {
    PieceKind::ALL.iter().position(|&x| x == k).unwrap()
}

pub fn block_color(th: &Theme, b: Block) -> Color {
    match b {
        Block::Mino(k) => rgb(th.pieces[kind_index(k)]),
        Block::Garbage => rgb(th.garbage),
    }
}

fn shade(c: Color, f: f32) -> Color {
    Color::new((c.r * f).min(1.0), (c.g * f).min(1.0), (c.b * f).min(1.0), c.a)
}

/// Blend toward white (pastel tint).
pub fn tint(c: Color, amount: f32) -> Color {
    Color::new(c.r + (1.0 - c.r) * amount, c.g + (1.0 - c.g) * amount, c.b + (1.0 - c.b) * amount, c.a)
}

fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    let r = r.min(w / 2.0).min(h / 2.0);
    draw_rectangle(x + r, y, w - 2.0 * r, h, color);
    draw_rectangle(x, y + r, r, h - 2.0 * r, color);
    draw_rectangle(x + w - r, y + r, r, h - 2.0 * r, color);
    for (cx, cy) in [(x + r, y + r), (x + w - r, y + r), (x + r, y + h - r), (x + w - r, y + h - r)] {
        draw_circle(cx, cy, r, color);
    }
}

/// Soft, pale block (design_spec §34): pastel base filling the whole cell with no
/// gap to its neighbours, a gentle edge tone, softly rounded inner face and top highlight.
pub fn draw_block(x: f32, y: f32, size: f32, color: Color) {
    let base = tint(color, 0.35);
    // full cell, square outer edge -> adjacent blocks touch without gaps
    draw_rectangle(x, y, size, size, shade(base, 0.9));
    let e = (size * 0.07).max(1.0);
    let r = (size * 0.16).max(1.0);
    rounded_rect(x + e, y + e, size - 2.0 * e, size - 2.0 * e, r, base);
    let hl = Color::new(1.0, 1.0, 1.0, 0.35 * color.a);
    rounded_rect(x + e * 1.6, y + e * 1.4, size - 2.0 * e * 1.6, size * 0.28, r, hl);
}

/// Round animated font sizes to 4px steps to limit glyph cache growth (§25).
pub fn quantize(size: f32) -> f32 {
    ((size / 4.0).round() * 4.0).max(4.0)
}

pub fn text_centered(text: &str, cx: f32, y: f32, size: u16, color: Color) {
    let m = measure_text(text, None, size, 1.0);
    draw_text(text, cx - m.width / 2.0, y, size as f32, color);
}

/// Picks the most detailed candidate text (first = most detailed) and a font size
/// (max_size down to 10) so that it fits within max_w. Falls back to the last
/// candidate at size 10.
pub fn fit_header(candidates: &[String], max_size: u16, max_w: f32) -> (String, u16) {
    for text in candidates {
        let mut size = max_size;
        while size >= 10 {
            if measure_text(text, None, size, 1.0).width <= max_w {
                return (text.clone(), size);
            }
            size -= 2;
        }
    }
    (candidates.last().cloned().unwrap_or_default(), 10)
}

/// Largest font size (from `size` down to 10) at which `text` is at most `max_w` wide.
pub fn fit_size(text: &str, size: f32, max_w: f32) -> f32 {
    let mut s = size;
    while s > 10.0 && measure_text(text, None, s as u16, 1.0).width > max_w {
        s -= 1.0;
    }
    s
}

/// Selected background (design_spec §32).
pub fn draw_background(th: &Theme, background: usize, time: f32) {
    crate::background::draw(background, th, time);
}

// ------------------------------------------------------------------ layout

/// Screen-space layout of one player's board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub field_x: f32,
    pub field_bottom: f32,
    pub cell: f32,
    pub cols: i32,
    pub rows: i32,
    pub next_shown: bool,
    /// Width of the HOLD / NEXT columns in cells (PANEL_UNITS or narrower).
    pub panel_units: f32,
}

pub const HEADER_H: f32 = 80.0;
pub const FOOTER_H: f32 = 28.0;
const GAP: f32 = 12.0;
const PANEL_UNITS: f32 = 4.8;
const NAME_UNITS: f32 = 1.6;

impl View {
    pub fn top(&self) -> f32 {
        self.field_bottom - self.cell * self.rows as f32
    }
    pub fn width(&self) -> f32 {
        self.cell * self.cols as f32
    }
    fn cell_pos(&self, x: f32, y: f32) -> (f32, f32) {
        (self.field_x + x * self.cell, self.field_bottom - (y + 1.0) * self.cell)
    }
    pub fn panel_w(&self) -> f32 {
        self.cell * self.panel_units
    }
    /// Left edge of the whole player block (HOLD panel).
    pub fn left(&self) -> f32 {
        self.field_x - self.panel_w() - GAP
    }
    /// Right edge of the whole player block.
    pub fn right(&self) -> f32 {
        self.field_x + self.width() + if self.next_shown { GAP + self.panel_w() } else { GAP * 0.5 }
    }
}

/// Side-panel widths (cells) tried by the layout, roomiest first. Narrower panels
/// leave more width for the fields when several players sit in one row.
const PANEL_CHOICES: [f32; 3] = [PANEL_UNITS, 4.0, 3.4];
/// Corners kept clear for the title (left) and the "alive" counter (right) when
/// the boards are allowed to rise into the header band.
const TITLE_CORNER_W: f32 = 250.0;
const ALIVE_CORNER_W: f32 = 180.0;

/// Arrange `n` players on a `screen_w`×`screen_h` window (design_spec §28):
/// tries every column count, side-panel width and (when the boards stay clear of
/// the title corners) the header band, and keeps the layout with the largest cells.
/// `block_px` (Some) caps the cell size (setting "block size", §26).
#[allow(clippy::too_many_arguments)]
pub fn compute_layout(n: usize, screen_w: f32, screen_h: f32, cols: i32, rows: i32, next_count: u32, hold_slots: usize, block_px: Option<f32>) -> Vec<View> {
    let n = n.max(1);
    let next_shown = next_count > 0;
    // the column under HOLD (hold slots + stats) must fit; keep fields at least that tall
    let height_units = NAME_UNITS + (rows as f32).max(hold_units(hold_slots) + 11.5);
    let width_px = GAP * if next_shown { 2.0 } else { 1.5 } + GAP; // gaps + margin between blocks
    let avail_w = screen_w - GAP;

    let mut best: Option<(f32, Vec<View>)> = None;
    for top_reserved in [HEADER_H, GAP] {
        let avail_h = screen_h - top_reserved - FOOTER_H;
        for panel_units in PANEL_CHOICES {
            let width_units = cols as f32 + panel_units + if next_shown { panel_units } else { 0.0 };
            for grid_cols in 1..=n {
                let grid_rows = n.div_ceil(grid_cols);
                let cw = (avail_w / grid_cols as f32 - width_px) / width_units;
                let ch = (avail_h / grid_rows as f32 - GAP) / height_units;
                let mut c = cw.min(ch).floor().max(4.0);
                if let Some(px) = block_px {
                    c = c.min(px);
                }
                if best.as_ref().is_some_and(|(b, _)| c <= *b) {
                    continue;
                }
                let views = place(n, screen_w, top_reserved, avail_h, grid_cols, c, cols, rows, panel_units, next_shown, width_units, width_px, height_units);
                let header_ok = top_reserved >= HEADER_H
                    || views.iter().all(|v| v.top() - NAME_UNITS * c >= HEADER_H || (v.left() >= TITLE_CORNER_W && v.right() <= screen_w - ALIVE_CORNER_W));
                if header_ok {
                    best = Some((c, views));
                }
            }
        }
    }
    best.map(|(_, v)| v).unwrap_or_default()
}

#[allow(clippy::too_many_arguments)]
fn place(n: usize, screen_w: f32, top_reserved: f32, avail_h: f32, grid_cols: usize, c: f32, cols: i32, rows: i32, panel_units: f32, next_shown: bool, width_units: f32, width_px: f32, height_units: f32) -> Vec<View> {
    let grid_rows = n.div_ceil(grid_cols);
    let block_w = width_units * c + width_px;
    let block_h = height_units * c + GAP;
    let total_h = block_h * grid_rows as f32;
    let top0 = top_reserved + (avail_h - total_h).max(0.0) / 2.0;
    (0..n)
        .map(|i| {
            let r = i / grid_cols;
            let k = i % grid_cols;
            let in_row = (n - r * grid_cols).min(grid_cols);
            let left0 = (screen_w - block_w * in_row as f32) / 2.0;
            let bx = left0 + k as f32 * block_w + GAP * 0.5;
            let by = top0 + r as f32 * block_h;
            let field_x = bx + panel_units * c + GAP;
            let field_top = by + NAME_UNITS * c;
            View { field_x, field_bottom: field_top + rows as f32 * c, cell: c, cols, rows, next_shown, panel_units }
        })
        .collect()
}

// ------------------------------------------------------------------ drawing

/// Height of the HOLD panel in cells.
fn hold_units(slots: usize) -> f32 {
    match slots {
        0 => 0.0,
        1 => 3.4,
        n => n as f32 * 2.2,
    }
}

fn panel(th: &Theme, x: f32, y: f32, w: f32, h: f32, title: &str, font: f32) {
    draw_rectangle(x, y, w, h, rgba(th.field, 0.92));
    draw_rectangle_lines(x, y, w, h, 2.0, rgb(th.frame));
    draw_text(title, x + 4.0, y - font * 0.3, font, rgb(th.dim));
}

fn draw_mini(th: &Theme, kind: PieceKind, cx: f32, cy: f32, cell: f32, color: Option<Color>) {
    let cells = kind.cells(Rotation::Spawn);
    let min_x = cells.iter().map(|c| c.0).min().unwrap() as f32;
    let max_x = cells.iter().map(|c| c.0).max().unwrap() as f32;
    let min_y = cells.iter().map(|c| c.1).min().unwrap() as f32;
    let max_y = cells.iter().map(|c| c.1).max().unwrap() as f32;
    let w = (max_x - min_x + 1.0) * cell;
    let h = (max_y - min_y + 1.0) * cell;
    let col = color.unwrap_or_else(|| block_color(th, Block::Mino(kind)));
    for (x, y) in cells {
        draw_block(cx - w / 2.0 + (x as f32 - min_x) * cell, cy - h / 2.0 + (y as f32 - min_y) * cell, cell, col);
    }
}

fn draw_field(th: &Theme, v: View, game: &Game, fx: &Fx, settings: &Settings, time: f32) {
    let c = v.cell;
    let (cols, rows) = (v.cols, v.rows);
    draw_rectangle(v.field_x, v.top(), v.width(), c * rows as f32, rgba(th.field, 0.95));
    for x in 0..=cols {
        let px = v.field_x + x as f32 * c;
        draw_line(px, v.top(), px, v.field_bottom, 1.0, rgb(th.grid));
    }
    for y in 0..=rows {
        let py = v.field_bottom - y as f32 * c;
        draw_line(v.field_x, py, v.field_x + v.width(), py, 1.0, rgb(th.grid));
    }

    let dim = game.topped_out();
    for y in 0..rows + 2 {
        for x in 0..cols {
            if let Some(b) = game.board.get(x, y) {
                let (px, py) = v.cell_pos(x as f32, y as f32);
                let col = block_color(th, b);
                draw_block(px, py, c, if dim { shade(col, 0.4) } else { col });
            }
        }
    }

    // Hard drop trails
    for t in &fx.trails {
        let a = t.t / TRAIL_TIME;
        let col = block_color(th, t.block);
        for &(x, y) in &t.cells {
            let (px, py_top) = v.cell_pos(x as f32, y as f32);
            let (_, py_bot) = v.cell_pos(x as f32, (y - t.rows as i32) as f32);
            draw_rectangle(px + c * 0.2, py_top, c * 0.6, py_bot - py_top + c, Color::new(col.r, col.g, col.b, 0.22 * a));
        }
    }

    if !game.is_over() {
        if settings.ghost {
            let ghost = game.ghost();
            let gc = block_color(th, Block::Mino(ghost.kind));
            for (x, y) in ghost.cells() {
                if y < rows + 2 {
                    let (px, py) = v.cell_pos(x as f32, y as f32);
                    draw_rectangle(px + 1.0, py + 1.0, c - 2.0, c - 2.0, Color::new(gc.r, gc.g, gc.b, 0.16));
                    draw_rectangle_lines(px + 2.0, py + 2.0, c - 4.0, c - 4.0, 2.0, Color::new(gc.r, gc.g, gc.b, 0.7));
                }
            }
        }
        // Active piece, pulsing slightly while the lock delay runs
        let mut col = block_color(th, Block::Mino(game.current.kind));
        if game.on_ground() {
            col = shade(col, 0.85 + 0.15 * (time * 18.0).sin().abs());
        }
        for (x, y) in game.current.cells() {
            if y < rows + 2 {
                let (px, py) = v.cell_pos(x as f32, y as f32);
                draw_block(px, py, c, col);
            }
        }
    }

    // Line clear flashes
    for &(y, t) in &fx.flashes {
        let a = t / FLASH_TIME;
        let (px, py) = v.cell_pos(0.0, y as f32);
        draw_rectangle(px, py - c * 0.15 * (1.0 - a), v.width(), c * (1.0 + 0.3 * (1.0 - a)), rgba(th.accent, 0.6 * a));
    }

    // Particles
    for p in &fx.particles {
        let col = block_color(th, p.block);
        let a = (p.life / p.max_life).clamp(0.0, 1.0);
        let (px, py) = v.cell_pos(p.x, p.y);
        let s = p.size * c;
        draw_rectangle(px - s / 2.0 + c / 2.0, py - s / 2.0 + c / 2.0, s, s, Color::new(col.r, col.g, col.b, a));
    }

    // Garbage meter
    // ready = solid red (bottom), still delayed = pale red on top (§30)
    let total = game.pending_total().min(rows as u32) as f32;
    let ready = game.pending_ready().min(rows as u32) as f32;
    if total > 0.0 {
        let pulse = 0.7 + 0.3 * (time * 8.0).sin().abs();
        let hr = ready * c;
        let ht = total * c;
        draw_rectangle(v.field_x - 9.0, v.field_bottom - ht, 6.0, ht - hr, Color::new(1.0, 0.45, 0.45, 0.45));
        draw_rectangle(v.field_x - 9.0, v.field_bottom - hr, 6.0, hr, Color::new(1.0, 0.2, 0.2, pulse));
    }

    draw_rectangle_lines(v.field_x - 2.0, v.top() - 2.0, v.width() + 4.0, c * rows as f32 + 4.0, 3.0, rgb(th.frame));
}

fn draw_player(th: &Theme, v: View, p: &Player, target_name: Option<&str>, mode: Mode, settings: &Settings, time: f32) {
    let game = &p.game;
    let c = v.cell;
    let pw = v.panel_w();
    // narrower side panels (crowded layouts) get proportionally smaller contents
    let k = v.panel_units / PANEL_UNITS;
    let mini = c * 0.72 * k;
    // text shrinks more gently than the panel (sqrt), with a readable minimum;
    // long lines are fitted to the stats column (panel + gap) instead
    let tk = k.sqrt();
    let text_w = pw + GAP * 0.75;
    let small = (c * 0.72 * tk).clamp(13.0, 20.0);
    let title_font = (c * 0.75 * tk).clamp(12.0, 22.0);

    // HOLD (0..=5 slots, oldest at the top = the one that comes out next when full)
    let hx = v.left();
    let slots = game.config.hold_slots;
    let hh = c * hold_units(slots);
    if slots > 0 {
        panel(th, hx, v.top(), pw, hh, "HOLD", title_font);
        let slot_h = hh / slots as f32;
        for (i, k) in game.hold.iter().enumerate() {
            let col = if game.hold_used { Some(Color::new(0.6, 0.6, 0.62, 1.0)) } else { None };
            let m = if slots == 1 { mini } else { mini * 0.8 };
            draw_mini(th, *k, hx + pw / 2.0, v.top() + slot_h * (i as f32 + 0.5), m, col);
        }
    }

    // NEXT (0..6)
    let next_count = settings.next_count as usize;
    if next_count > 0 {
        let nx = v.field_x + v.width() + GAP;
        // shrink slots so all NEXT pieces fit beside the field
        let slot = (c * 2.7).min((c * v.rows as f32 - 8.0) / next_count as f32);
        panel(th, nx, v.top(), pw, slot * next_count as f32 + 8.0, "NEXT", title_font);
        for (i, k) in game.preview().take(next_count).enumerate() {
            let scale = if i == 0 { 1.0 } else { 0.85 };
            let m = (mini * scale).min(slot / 2.4);
            draw_mini(th, k, nx + pw / 2.0, v.top() + 4.0 + slot * (i as f32 + 0.5), m, None);
        }
    }

    // Stats
    let mut sy = v.top() + hh + c * if slots > 0 { 1.6 } else { 1.0 };
    let mut stats: Vec<(&str, String)> = vec![("SCORE", game.scoring.score.to_string())];
    if mode == Mode::Versus {
        stats.push(("LINES", game.scoring.lines.to_string()));
        stats.push(("SENT", p.sent.to_string()));
    } else {
        stats.push(("LEVEL", format!("{} / {}", game.scoring.level, MAX_LEVEL)));
        stats.push(("LINES", game.scoring.lines.to_string()));
    }
    for (label, value) in stats {
        draw_text(label, hx, sy, small, rgb(th.dim));
        let vs = fit_size(&value, quantize((c * 1.05 * tk).max(20.0)), text_w);
        draw_text(&value, hx, sy + vs * 0.9, vs, rgb(th.text));
        sy += (c * 2.3).max(small + vs * 1.25);
    }

    // Combo panel (§41): clears in the streak and total lines, kept 5 s after it ends
    if let Some(cd) = game.combo {
        let alpha = cd.linger.map_or(1.0, |t| (t as f32).min(1.0));
        let big = quantize((c * tk).clamp(18.0, 30.0));
        let col = if cd.linger.is_some() { rgba(th.dim, alpha) } else { rgba(th.accent, alpha) };
        let y0 = sy + 2.0;
        let l1 = format!("{} {}{}", t("連続", "COMBO"), cd.clears, t("回", ""));
        let l2 = format!("{}{}", cd.lines, t("行", " LINES"));
        let big = fit_size(&l1, big, text_w).min(fit_size(&l2, big, text_w));
        draw_text(&l1, hx, y0, big, col);
        draw_text(&l2, hx, y0 + big * 1.05, big, rgba(th.text, alpha));
        sy += big * 2.3;
    }

    // Action label with pop animation
    if let Some((ev, t)) = &game.event {
        let age = (crate::game::EVENT_DISPLAY_SECONDS - *t) as f32;
        let alpha = (*t as f32 / 0.4).min(1.0);
        let pop = 1.0 + 0.5 * (1.0 - (age / 0.15).min(1.0));
        let mut y = sy + 4.0;
        for line in ev.label() {
            let size = fit_size(&line, quantize(small * pop), text_w);
            draw_text(&line, hx, y, size, rgba(th.accent, alpha));
            y += small * 1.2;
        }
        draw_text(format!("+{}", ev.points), hx, y, small, rgba(th.text, alpha));
    }

    draw_field(th, v, game, &p.fx, settings, time);

    // Name (+ wins and last attack target in versus), shrunk to fit above the field
    let mut candidates = vec![p.name.clone()];
    if mode == Mode::Versus {
        let with_wins = format!("{}  {}{}", p.name, p.wins, t("勝", "W"));
        candidates = vec![with_wins.clone(), p.name.clone()];
        if let Some(t) = target_name {
            candidates.insert(0, format!("{with_wins}  ▶{t}"));
        }
    }
    let name_font = quantize((c * 0.85).clamp(12.0, 26.0)) as u16;
    let (name, size) = fit_header(&candidates, name_font, v.width() + c);
    // Drawn after the field so a piece in the spawn rows above the frame never hides it.
    let (nx, ny) = (v.field_x + v.width() / 2.0, v.top() - c * 0.45);
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        text_centered(&name, nx + dx, ny + dy, size, Color::new(1.0, 1.0, 1.0, 0.85));
    }
    text_centered(&name, nx, ny, size, rgb(th.text));


    // Popups (GO!, level up, perfect clear)
    for (i, pp) in p.fx.popups.iter().enumerate() {
        let age = pp.max - pp.t;
        let a = (pp.t / 0.4).min(1.0);
        let size = quantize(c * 1.5 * (1.0 + 0.6 * (1.0 - (age / 0.2).min(1.0)))) as u16;
        let y = v.top() + c * 6.0 - age * 20.0 + i as f32 * c * 1.8;
        text_centered(&pp.text, v.field_x + v.width() / 2.0 + 2.0, y + 2.0, size, Color::new(1.0, 1.0, 1.0, 0.9 * a));
        text_centered(&pp.text, v.field_x + v.width() / 2.0, y, size, rgba(th.accent, a));
    }

    // Placing of eliminated players (versus)
    if mode == Mode::Versus {
        if let Some(r) = p.rank {
            let size = quantize((c * 2.2).clamp(16.0, 64.0)) as u16;
            let y = v.top() + v.rows as f32 * c * 0.45;
            let text = match crate::lang::lang() {
                crate::lang::Lang::Ja => format!("{r}位"),
                crate::lang::Lang::En => match r {
                    1 => "1st".to_string(),
                    2 => "2nd".to_string(),
                    3 => "3rd".to_string(),
                    _ => format!("{r}th"),
                },
            };
            text_centered(&text, v.field_x + v.width() / 2.0 + 2.0, y + 2.0, size, Color::new(1.0, 1.0, 1.0, 0.9));
            text_centered(&text, v.field_x + v.width() / 2.0, y, size, if r == 1 { rgb(th.accent) } else { rgb(th.text) });
        }
    }
}

fn overlay(th: &Theme, cx: f32, cy: f32, title: &str, lines: &[&str]) {
    let w = 440.0;
    let h = 70.0 + 30.0 * lines.len() as f32 + 20.0;
    draw_rectangle(0.0, 0.0, sw(), sh(), Color::new(1.0, 1.0, 1.0, 0.35));
    draw_rectangle(cx - w / 2.0 + 6.0, cy - h / 2.0 + 6.0, w, h, Color::new(0.0, 0.0, 0.0, 0.12));
    draw_rectangle(cx - w / 2.0, cy - h / 2.0, w, h, rgba(th.field, 0.97));
    draw_rectangle_lines(cx - w / 2.0, cy - h / 2.0, w, h, 3.0, rgb(th.accent));
    text_centered(title, cx, cy - h / 2.0 + 52.0, 40, rgb(th.accent));
    let mut y = cy - h / 2.0 + 92.0;
    for l in lines {
        text_centered(l, cx, y, 22, rgb(th.text));
        y += 30.0;
    }
}

pub fn draw_session(th: &Theme, s: &mut Session, settings: &Settings, time: f32) {
    draw_background(th, settings.background, time);
    draw_text("BLOCKFALL", 24.0, 44.0, 36.0, rgb(th.accent));
    let mode_name = match s.mode {
        Mode::Marathon => t("マラソン", "Marathon").to_string(),
        Mode::Versus if s.players.iter().all(|p| p.is_ai()) => format!("{} ({})", t("観戦", "Watching"), s.players.len()),
        Mode::Versus => format!("{} ({})", t("対戦", "Versus"), s.players.len()),
    };
    draw_text(mode_name, 24.0, 70.0, 22.0, rgb(th.dim));
    if s.mode == Mode::Versus && s.players.len() > 2 {
        let alive = s.alive_count();
        draw_text(format!("{} {alive}", t("残り", "Alive")), sw() - 160.0, 44.0, 26.0, rgb(th.text));
    }

    let block_px = if settings.block_size == 0 { None } else { Some(settings.block_size as f32) };
    let (cols, rows) = (s.players[0].game.board.width(), s.players[0].game.board.visible());
    let views = compute_layout(s.players.len(), sw(), sh(), cols, rows, settings.next_count, s.players[0].game.config.hold_slots, block_px);
    let names: Vec<String> = s.players.iter().map(|p| p.name.clone()).collect();
    let mode = s.mode;
    for (p, v) in s.players.iter_mut().zip(views.iter()) {
        let (ox, oy) = p.fx.shake_offset();
        let sv = View { field_x: v.field_x + ox, field_bottom: v.field_bottom + oy, ..*v };
        let target = p.target.map(|t| names[t].as_str());
        draw_player(th, sv, p, target, mode, settings, time);
    }

    let cx = sw() / 2.0;
    let cy = sh() / 2.0;
    if let Some(t) = s.countdown_text() {
        let State::Countdown(el) = s.state else { unreachable!() };
        let frac = ((el % crate::session::COUNT_STEP) / crate::session::COUNT_STEP) as f32;
        let size = quantize(150.0 * (1.4 - 0.4 * frac)) as u16;
        text_centered(t, cx + 4.0, cy + 40.0 + 4.0, size, Color::new(1.0, 1.0, 1.0, 0.9));
        text_centered(t, cx, cy + 40.0, size, rgba(th.accent, 1.0 - frac * 0.5));
    }

    if s.paused {
        overlay(th, cx, cy, t("ポーズ中", "PAUSED"), &[t("ESC  再開", "ESC  Resume"), t("S  設定", "S  Settings"), t("R  最初から", "R  Restart"), t("Q  タイトルへ", "Q  Title")]);
    } else if let State::Over { winner } = s.state {
        let title = match (s.mode, winner) {
            (Mode::Marathon, _) => {
                if s.players[0].game.topped_out() {
                    t("ゲームオーバー", "GAME OVER").to_string()
                } else {
                    t("クリア！", "COMPLETE!").to_string()
                }
            }
            (_, Some(w)) => format!("{}{}", s.players[w].name, t(" の勝ち！", " WINS!")),
            (_, None) if s.players.len() == 1 => t("ゲームオーバー", "GAME OVER").to_string(),
            (_, None) => t("引き分け", "DRAW").to_string(),
        };
        overlay(th, cx, cy, &title, &[t("ENTER  もう一度", "ENTER  Play again"), t("Q  タイトルへ", "Q  Title")]);
    }

    // Key help for the humans taking part
    let y = sh() - 10.0;
    let has1 = s.slots.contains(&SlotKind::Human1);
    let has2 = s.slots.contains(&SlotKind::Human2);
    if has1 && has2 {
        text_centered(t("1P: A/D 移動  S ソフト  W ハード  Q/E 回転  Tab ホールド", "1P: A/D move  S soft  W hard  Q/E rotate  Tab hold"), sw() * 0.25, y, 16, rgb(th.dim));
        text_centered(t("2P: ←→ 移動  ↓ ソフト  ↑ ハード  , . 回転  / ホールド", "2P: arrows move  Down soft  Up hard  , . rotate  / hold"), sw() * 0.75, y, 16, rgb(th.dim));
    } else if has1 {
        text_centered(t("←→ 移動   ↓ ソフトドロップ   Space ハードドロップ   ↑/X・Z/Ctrl 回転   Shift/C ホールド   Esc ポーズ", "Arrows move   Down soft drop   Space hard drop   Up/X, Z/Ctrl rotate   Shift/C hold   Esc pause"), cx, y, 16, rgb(th.dim));
    } else if has2 {
        text_centered(t("2P: ←→ 移動  ↓ ソフト  ↑ ハード  , . 回転  / ホールド   Esc ポーズ", "2P: arrows move  Down soft  Up hard  , . rotate  / hold   Esc pause"), cx, y, 16, rgb(th.dim));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_inside(views: &[View], w: f32, h: f32) {
        for v in views {
            assert!(v.left() >= -0.5, "left {v:?}");
            assert!(v.right() <= w + 0.5, "right {} > {w}: {v:?}", v.right());
            let block_top = v.top() - NAME_UNITS * v.cell;
            let clear_of_corners = v.left() >= TITLE_CORNER_W - 0.5 && v.right() <= w - ALIVE_CORNER_W + 0.5;
            assert!(block_top >= HEADER_H - 0.5 || (clear_of_corners && block_top >= GAP - 0.5), "top {v:?}");
            assert!(v.field_bottom <= h - FOOTER_H + 0.5, "bottom {v:?}");
        }
        // no two player blocks overlap
        for (i, a) in views.iter().enumerate() {
            for b in &views[i + 1..] {
                let overlap_x = a.left() < b.right() && b.left() < a.right();
                let overlap_y = a.top() < b.field_bottom && b.top() < a.field_bottom;
                assert!(!(overlap_x && overlap_y), "{a:?} overlaps {b:?}");
            }
        }
    }

    // T28
    #[test]
    fn layouts_fit_for_one_to_eight_players() {
        for (w, h) in [(1280.0, 760.0), (1920.0, 1080.0), (1000.0, 700.0)] {
            for n in 1..=8 {
                for (cols, rows, next, hold) in [(10, 20, 5, 1), (20, 30, 6, 5), (4, 10, 0, 0), (14, 12, 1, 3)] {
                    let v = compute_layout(n, w, h, cols, rows, next, hold, None);
                    assert_eq!(v.len(), n);
                    check_inside(&v, w, h);
                }
            }
        }
    }

    #[test]
    fn block_size_setting_caps_cells_and_larger_counts_shrink() {
        let one = compute_layout(1, 1280.0, 760.0, 10, 20, 5, 1, None);
        let eight = compute_layout(8, 1280.0, 760.0, 10, 20, 5, 1, None);
        assert!(one[0].cell > eight[0].cell);
        let capped = compute_layout(1, 1280.0, 760.0, 10, 20, 5, 1, Some(20.0));
        assert_eq!(capped[0].cell, 20.0);
        // a size that does not fit is reduced to the fitting size
        let too_big = compute_layout(8, 1280.0, 760.0, 10, 20, 5, 1, Some(48.0));
        assert_eq!(too_big[0].cell, eight[0].cell);
        // 8 players on 1280x760 use a multi-row grid
        let rows: std::collections::BTreeSet<i32> = eight.iter().map(|v| v.field_bottom as i32).collect();
        assert!(rows.len() >= 2);
    }

    /// Few players get bigger boards: narrower side panels / the header band are used
    /// when that enlarges the cells (1280x760, 10x20, NEXT 5, HOLD 1).
    #[test]
    fn few_players_get_larger_cells() {
        let cell = |n| compute_layout(n, 1280.0, 760.0, 10, 20, 5, 1, None)[0].cell;
        // sizes with the old fixed layout were 1p 29, 3p 19, 4p 14
        assert!(cell(1) >= 32.0, "1p {}", cell(1));
        assert!(cell(3) >= 22.0, "3p {}", cell(3));
        assert!(cell(4) >= 16.0, "4p {}", cell(4));
        // a roomy layout keeps the full-width panels
        assert_eq!(compute_layout(2, 1920.0, 1080.0, 10, 20, 5, 1, None)[0].panel_units, PANEL_UNITS);
    }
}
