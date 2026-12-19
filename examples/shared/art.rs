//! Small pictures made in code, so the examples need no image files.
#![allow(dead_code)] // Each example uses only some of them.

use pleach::{Color, Texture};

fn paint(w: u32, h: u32, f: impl Fn(i32, i32) -> u32) -> Texture {
    let pixels = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
    Texture::from_rgba(
        w,
        h,
        pixels
            .flat_map(|(x, y)| {
                let c = Color::hex(f(x as i32, y as i32));
                [c.r, c.g, c.b, 255]
            })
            .collect(),
    )
}

/// A steady pseudo-random pick for a cell.
fn pick(a: i32, b: i32, from: &[u32]) -> u32 {
    from[((a * 7 + b * 13 + (a * b) % 5).unsigned_abs() as usize) % from.len()]
}

/// Brick wall, oak planks, roof tiles, pond water and cobble path, in that order.
pub fn textures() -> [Texture; 5] {
    let brick = paint(128, 128, |x, y| {
        let (row, x) = (y / 32, x + (y / 32 % 2) * 22);
        if y % 32 < 3 || x % 44 < 3 { 0xcdbfb0 } else { pick(x / 44, row, &[0xa04c37, 0x8e402e, 0xb05a42]) }
    });
    let planks = paint(128, 128, |x, y| {
        let row = y / 32;
        let grain = (y + (x as f32 / 17.0).sin() as i32 * 2) % 11 == 4 && (x + row * 40) % 90 < 50;
        match () {
            _ if y % 32 < 2 || (x + row * 53) % 128 < 2 => 0x5c3d20,
            _ if grain => 0x8a6036,
            _ => [0xa87748, 0x98683b, 0xb38453, 0x9f7043][row as usize],
        }
    });
    let tiles = paint(128, 128, |x, y| {
        // Later rows cover earlier ones, so look from the bottom up.
        for row in (-1..6).rev() {
            let shift = (row & 1) * 16;
            let (col, cy) = ((x + shift).div_euclid(32), row * 24 + 6);
            let (dx, dy) = (x + shift - col * 32 - 16, y - cy);
            let d = dx * dx + dy * dy;
            if d < 440 && y >= cy - 2 {
                return if d > 370 { 0x33465a } else { pick(col, row, &[0x58718a, 0x4d647c, 0x627d97]) };
            }
        }
        0x33465a
    });
    let water = paint(128, 128, |x, y| {
        let wave = (x as f32 / 128.0 * std::f32::consts::TAU * 2.0).sin() * 6.0;
        let at = (y as f32 + wave).rem_euclid(42.7);
        if at < 5.0 {
            0x8fd0d0
        } else if (21.0..26.0).contains(&at) {
            0x4c9ea8
        } else {
            0x2d7c8a
        }
    });
    let cobbles = paint(128, 128, |x, y| {
        let (row, x) = (y / 32, x + (y / 32 % 2) * 20);
        let (dx, dy) = ((x % 40 - 20).abs() - 8, (y % 32 - 16).abs() - 4);
        let d = dx.max(0).pow(2) + dy.max(0).pow(2);
        if d > 100 { 0x4a4c45 } else { pick(x / 40, row, &[0x8b8c82, 0x7b7d73, 0x999a8f]) }
    });
    [brick, planks, tiles, water, cobbles]
}

/// Hills behind a river at dusk.
pub fn dusk() -> Texture {
    // The ridge line at `x`, through evenly spaced heights.
    let ridge = |x: i32, heights: &[f32]| {
        let t = x as f32 / 960.0 * (heights.len() - 1) as f32;
        let i = (t as usize).min(heights.len() - 2);
        heights[i] + (heights[i + 1] - heights[i]) * (t - i as f32)
    };
    paint(960, 620, move |x, y| {
        let h = y as f32;
        let sun = (x - 630).pow(2) + (y - 250).pow(2) < 62 * 62;
        let tree =
            (x - 98).abs() < 6 && y > 280 || ((x - 98) as f32 / 50.0).powi(2) + ((y - 290) as f32 / 34.0).powi(2) < 1.0;
        let reflection = [(415, 542, 640), (438, 566, 690), (465, 532, 735), (494, 585, 676)];
        match () {
            _ if h > 490.0 + (x as f32 / 110.0).sin() * 14.0 + x as f32 * 0.16 || (tree && y < 520) => 0x1d2740,
            _ if reflection.iter().any(|(ry, a, b)| (ry - y).abs() < 3 && (*a..*b).contains(&x)) => 0xf3c89a,
            _ if y > 392 => 0x33486a,
            _ if h > ridge(x, &[365.0, 308.0, 356.0, 294.0, 366.0]) => 0x5f4a72,
            _ if h > ridge(x, &[308.0, 212.0, 284.0, 160.0, 280.0, 212.0, 320.0]) => 0xb0647a,
            _ if sun => 0xfbe3b4,
            _ if y > 168 => 0xe58f76,
            _ => 0xf0b48a,
        }
    })
}
