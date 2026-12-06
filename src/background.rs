//! Selectable backgrounds (design_spec §32). Colors follow the current theme.

use crate::lang::t;
use crate::render::{rgb, rgba, sh, sw};
use crate::theme::Theme;
use macroquad::prelude::*;

pub const BACKGROUND_COUNT: usize = 10;

pub fn name(i: usize) -> &'static str {
    match i % BACKGROUND_COUNT {
        0 => t("グラデーション", "Gradient"),
        1 => t("無地", "Plain"),
        2 => t("水玉", "Dots"),
        3 => t("ストライプ", "Stripes"),
        4 => t("格子", "Grid"),
        5 => t("星", "Stars"),
        6 => t("泡", "Bubbles"),
        7 => t("雪", "Snow"),
        8 => t("花びら", "Petals"),
        _ => t("波", "Waves"),
    }
}

pub fn key(i: usize) -> &'static str {
    ["gradient", "plain", "dots", "stripes", "grid", "stars", "bubbles", "snow", "petals", "waves"][i % BACKGROUND_COUNT]
}

pub fn from_key(s: &str) -> Option<usize> {
    (0..BACKGROUND_COUNT).find(|&i| key(i).eq_ignore_ascii_case(s))
}

fn gradient(th: &Theme) {
    let (w, h) = (sw(), sh());
    let strips = 40;
    let sh_ = h / strips as f32;
    let (a, b) = (rgb(th.bg_top), rgb(th.bg_bottom));
    for i in 0..strips {
        let k = i as f32 / (strips - 1) as f32;
        let c = Color::new(a.r + (b.r - a.r) * k, a.g + (b.g - a.g) * k, a.b + (b.b - a.b) * k, 1.0);
        draw_rectangle(0.0, i as f32 * sh_, w, sh_ + 1.0, c);
    }
}

/// Deterministic pseudo-random in 0..1 for particle `i`, channel `c`.
fn hash(i: usize, c: u32) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9E37_79B9) ^ c.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x % 10_000) as f32 / 10_000.0
}

pub fn draw(index: usize, th: &Theme, time: f32) {
    let (w, h) = (sw(), sh());
    match index % BACKGROUND_COUNT {
        // Gradient + drifting outlined squares (v3 look)
        0 => {
            gradient(th);
            for i in 0..26 {
                let fi = i as f32;
                let size = 14.0 + (i * 37 % 40) as f32;
                let speed = 8.0 + (i * 13 % 20) as f32;
                let x = (fi * 197.3 + (time * speed * 0.4)) % (w + 80.0) - 40.0;
                let y = h - ((fi * 89.7 + time * speed) % (h + 80.0)) + 40.0;
                draw_rectangle_lines(x, y, size, size, 2.0, rgba(th.pieces[i % 7], 0.35));
            }
        }
        // Plain
        1 => draw_rectangle(0.0, 0.0, w, h, rgb(th.bg_top)),
        // Dots drifting diagonally
        2 => {
            draw_rectangle(0.0, 0.0, w, h, rgb(th.bg_top));
            let gap = 48.0;
            let off = (time * 10.0) % gap;
            let mut y = -gap + off;
            let mut row = 0;
            while y < h + gap {
                let shift = if row % 2 == 0 { 0.0 } else { gap / 2.0 };
                let mut x = -gap + off + shift;
                while x < w + gap {
                    draw_circle(x, y, 7.0, rgba(th.accent, 0.12));
                    x += gap;
                }
                y += gap;
                row += 1;
            }
        }
        // Diagonal stripes
        3 => {
            draw_rectangle(0.0, 0.0, w, h, rgb(th.bg_top));
            let gap = 60.0;
            let off = (time * 12.0) % gap;
            let mut x = -h - gap + off;
            while x < w + gap {
                draw_triangle(vec2(x, h), vec2(x + 28.0, h), vec2(x + 28.0 + h, 0.0), rgba(th.bg_bottom, 0.8));
                draw_triangle(vec2(x, h), vec2(x + h, 0.0), vec2(x + 28.0 + h, 0.0), rgba(th.bg_bottom, 0.8));
                x += gap;
            }
        }
        // Graph paper
        4 => {
            draw_rectangle(0.0, 0.0, w, h, rgb(th.bg_top));
            let mut i = 0;
            let mut x = 0.0;
            while x < w {
                draw_line(x, 0.0, x, h, if i % 5 == 0 { 1.5 } else { 1.0 }, rgba(th.frame, if i % 5 == 0 { 0.25 } else { 0.12 }));
                x += 24.0;
                i += 1;
            }
            let mut j = 0;
            let mut y = 0.0;
            while y < h {
                draw_line(0.0, y, w, y, if j % 5 == 0 { 1.5 } else { 1.0 }, rgba(th.frame, if j % 5 == 0 { 0.25 } else { 0.12 }));
                y += 24.0;
                j += 1;
            }
        }
        // Twinkling stars
        5 => {
            gradient(th);
            for i in 0..90 {
                let x = hash(i, 1) * w;
                let y = hash(i, 2) * h;
                let tw = 0.5 + 0.5 * (time * (0.8 + hash(i, 3) * 2.0) + hash(i, 4) * 6.0).sin();
                let r = 1.5 + hash(i, 5) * 2.5;
                let c = rgba(th.accent, 0.15 + 0.45 * tw);
                draw_line(x - r * 2.0, y, x + r * 2.0, y, 1.0, c);
                draw_line(x, y - r * 2.0, x, y + r * 2.0, 1.0, c);
                draw_circle(x, y, r * 0.6, c);
            }
        }
        // Rising bubbles
        6 => {
            gradient(th);
            for i in 0..40 {
                let r = 6.0 + hash(i, 1) * 22.0;
                let speed = 15.0 + hash(i, 2) * 30.0;
                let x = hash(i, 3) * w + (time * 0.8 + hash(i, 4) * 6.0).sin() * 14.0;
                let y = h + r - ((time * speed + hash(i, 5) * (h + 2.0 * r)) % (h + 2.0 * r));
                draw_circle_lines(x, y, r, 2.0, rgba(th.pieces[i % 7], 0.35));
                draw_circle(x - r * 0.3, y - r * 0.3, r * 0.18, rgba([255, 255, 255], 0.6));
            }
        }
        // Falling snow
        7 => {
            gradient(th);
            for i in 0..120 {
                let r = 1.5 + hash(i, 1) * 3.5;
                let speed = 20.0 + hash(i, 2) * 40.0;
                let y = ((time * speed + hash(i, 3) * h) % (h + 10.0)) - 5.0;
                let x = hash(i, 4) * w + (time * 0.7 + hash(i, 5) * 6.0).sin() * 20.0;
                draw_circle(x, y, r, rgba([255, 255, 255], 0.85));
                draw_circle_lines(x, y, r, 1.0, rgba(th.frame, 0.25));
            }
        }
        // Drifting petals
        8 => {
            gradient(th);
            for i in 0..50 {
                let speed = 25.0 + hash(i, 1) * 30.0;
                let y = ((time * speed + hash(i, 2) * h) % (h + 20.0)) - 10.0;
                let x = (hash(i, 3) * w + time * 15.0 + (time * 1.1 + hash(i, 4) * 6.0).sin() * 30.0) % (w + 20.0);
                let size = 6.0 + hash(i, 5) * 6.0;
                let angle = time * (0.8 + hash(i, 6)) + hash(i, 7) * 6.0;
                let col = Color::new(1.0, 0.72 + 0.1 * hash(i, 8), 0.82, 0.75);
                let (s, c) = angle.sin_cos();
                let p = |dx: f32, dy: f32| vec2(x + dx * c - dy * s, y + dx * s + dy * c);
                draw_triangle(p(-size, 0.0), p(0.0, -size * 0.5), p(size, 0.0), col);
                draw_triangle(p(-size, 0.0), p(0.0, size * 0.5), p(size, 0.0), col);
            }
        }
        // Gentle waves
        _ => {
            gradient(th);
            for layer in 0..5 {
                let base = h * (0.35 + layer as f32 * 0.14);
                let amp = 10.0 + layer as f32 * 4.0;
                let speed = 0.4 + layer as f32 * 0.15;
                let col = rgba(th.pieces[(layer * 3) % 7], 0.10);
                let step = 16.0;
                let mut x = 0.0;
                while x < w {
                    let y0 = base + (x * 0.01 + time * speed).sin() * amp;
                    let y1 = base + ((x + step) * 0.01 + time * speed).sin() * amp;
                    draw_triangle(vec2(x, y0), vec2(x + step, y1), vec2(x, h), col);
                    draw_triangle(vec2(x + step, y1), vec2(x + step, h), vec2(x, h), col);
                    x += step;
                }
            }
        }
    }
}
