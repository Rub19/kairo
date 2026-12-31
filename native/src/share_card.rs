use image::{Rgba, RgbaImage};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CardFormat {
    Square,
    Story,
}

pub struct CardData {
    pub kicker: String,
    pub title: String,
    pub subtitle: String,
    pub badge: String,
    pub stats: Vec<(String, String)>,
    pub bars: Vec<(String, f32, bool)>,
    pub accent: [u8; 3],
    pub footer: String,
}

fn fill_rect(img: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, c: Rgba<u8>) {
    let (iw, ih) = img.dimensions();
    let x1 = x.saturating_add(w).min(iw);
    let y1 = y.saturating_add(h).min(ih);
    for py in y.min(ih)..y1 {
        for px in x.min(iw)..x1 {
            img.put_pixel(px, py, c);
        }
    }
}

fn fill_rounded(img: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, r: u32, c: Rgba<u8>) {
    let (iw, ih) = img.dimensions();
    let x1 = x.saturating_add(w).min(iw);
    let y1 = y.saturating_add(h).min(ih);
    let rr = r.min(w / 2).min(h / 2) as i32;
    let r2 = rr * rr;
    for py in y.min(ih)..y1 {
        for px in x.min(iw)..x1 {
            let dx = if (px as i32) < x as i32 + rr {
                (x as i32 + rr) - px as i32
            } else if px as i32 >= x1 as i32 - rr {
                px as i32 - (x1 as i32 - rr - 1)
            } else {
                0
            };
            let dy = if (py as i32) < y as i32 + rr {
                (y as i32 + rr) - py as i32
            } else if py as i32 >= y1 as i32 - rr {
                py as i32 - (y1 as i32 - rr - 1)
            } else {
                0
            };
            if dx * dx + dy * dy <= r2 {
                img.put_pixel(px, py, c);
            }
        }
    }
}

fn glyph(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x0E, 0x10, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x01, 0x0E],
        '%' => [0x19, 0x19, 0x02, 0x04, 0x08, 0x13, 0x13],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        ':' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00],
        '#' => [0x0A, 0x1F, 0x0A, 0x0A, 0x1F, 0x0A, 0x00],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '·' => [0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00],
        _ => [0; 7],
    }
}

fn draw_text(img: &mut RgbaImage, text: &str, x: u32, y: u32, scale: u32, color: Rgba<u8>, max_w: u32) {
    let mut cx = x;
    let step = 6 * scale;
    let folded = crate::text::fold(text);
    for ch in folded.chars() {
        if cx + step > x + max_w {
            break;
        }
        let rows = glyph(ch);
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..5u32 {
                if (bits >> (4 - rx)) & 1 == 1 {
                    fill_rect(img, cx + rx * scale, y + (ry as u32) * scale, scale, scale, color);
                }
            }
        }
        cx += step;
    }
}

pub fn render(data: &CardData, format: CardFormat) -> RgbaImage {
    let (w, h) = match format {
        CardFormat::Square => (800u32, 800u32),
        CardFormat::Story => (720u32, 1280u32),
    };
    let mut img = RgbaImage::from_fn(w, h, |px, py| {
        let t = py as f32 / h as f32;
        let glow = (1.0 - ((px as f32 / w as f32) * 0.9 + t * 0.7)).max(0.0);
        let r = (12.0 + glow * data.accent[0] as f32 * 0.22).min(255.0) as u8;
        let g = (11.0 + glow * data.accent[1] as f32 * 0.14).min(255.0) as u8;
        let b = (17.0 + glow * data.accent[2] as f32 * 0.16).min(255.0) as u8;
        Rgba([r, g, b, 255])
    });
    let acc = Rgba([data.accent[0], data.accent[1], data.accent[2], 255]);
    let panel = Rgba([24, 21, 31, 240]);
    let white = Rgba([246, 243, 250, 255]);
    let muted = Rgba([162, 154, 174, 255]);
    let teal = Rgba([95, 212, 168, 255]);
    let red = Rgba([239, 98, 108, 255]);
    let pad = 48u32;
    fill_rounded(&mut img, pad, pad, w - pad * 2, h - pad * 2, 24, panel);
    fill_rect(&mut img, pad + 32, pad, 96, 6, acc);
    draw_text(&mut img, &data.kicker, pad + 32, pad + 34, 3, acc, w - pad * 2 - 64);
    draw_text(&mut img, &data.title, pad + 32, pad + 78, 6, white, w - pad * 2 - 64);
    draw_text(&mut img, &data.subtitle, pad + 32, pad + 138, 3, muted, w - pad * 2 - 64);
    if !data.badge.is_empty() {
        fill_rounded(&mut img, pad + 32, pad + 180, (data.badge.len() as u32 * 18 + 36).min(w - pad * 2 - 64), 44, 10, Rgba([data.accent[0], data.accent[1], data.accent[2], 55]));
        draw_text(&mut img, &data.badge, pad + 50, pad + 192, 3, white, w - pad * 2 - 96);
    }
    let cols = 2u32;
    let grid_y = pad + 260;
    let gap = 18u32;
    let cell_w = (w - pad * 2 - 64 - gap) / cols;
    let cell_h = 112u32;
    for (i, (label, val)) in data.stats.iter().take(if format == CardFormat::Story { 6 } else { 4 }).enumerate() {
        let col = (i as u32) % cols;
        let row = (i as u32) / cols;
        let cx = pad + 32 + col * (cell_w + gap);
        let cy = grid_y + row * (cell_h + gap);
        fill_rounded(&mut img, cx, cy, cell_w, cell_h, 14, Rgba([34, 30, 44, 255]));
        draw_text(&mut img, val, cx + 22, cy + 22, 5, white, cell_w - 44);
        draw_text(&mut img, label, cx + 22, cy + 72, 2, muted, cell_w - 44);
    }
    let rows_used = (data.stats.len().min(if format == CardFormat::Story { 6 } else { 4 }).div_ceil(2)) as u32;
    let mut by = grid_y + rows_used * (cell_h + gap) + 26;
    for (label, part, good) in data.bars.iter().take(5) {
        if by + 48 > h - pad - 64 {
            break;
        }
        draw_text(&mut img, label, pad + 32, by, 2, muted, w - pad * 2 - 64);
        let bw = w - pad * 2 - 64;
        fill_rounded(&mut img, pad + 32, by + 22, bw, 14, 7, Rgba([42, 38, 52, 255]));
        let fw = ((part.clamp(0.05, 1.0)) * bw as f32) as u32;
        fill_rounded(&mut img, pad + 32, by + 22, fw, 14, 7, if *good { teal } else { red });
        by += 54;
    }
    draw_text(&mut img, &data.footer, pad + 32, h - pad - 44, 2, muted, w - pad * 2 - 180);
    draw_text(&mut img, "KAIRO", w - pad - 124, h - pad - 44, 2, acc, 120);
    img
}

pub fn save_png(data: &CardData, format: CardFormat, path: &std::path::Path) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    render(data, format).save(path).map_err(|e| e.to_string())
}

pub fn copy_png(data: &CardData, format: CardFormat) -> Result<(), String> {
    let img = render(data, format);
    let (w, h) = img.dimensions();
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    cb.set_image(arboard::ImageData { width: w as usize, height: h as usize, bytes: std::borrow::Cow::Owned(img.into_raw()) }).map_err(|e| e.to_string())
}

pub fn export_card_file(name: &str, data: &CardData, format: CardFormat) -> Result<std::path::PathBuf, String> {
    let dir = crate::store::data_dir().join("partages");
    let path = dir.join(format!("{name}.png"));
    save_png(data, format, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_square_and_story_cards() {
        let d = CardData {
            kicker: "VALORANT".into(),
            title: "RUB19".into(),
            subtitle: "SESSION DU JOUR".into(),
            badge: "+42 RR".into(),
            stats: vec![("WINRATE".into(), "67%".into()), ("K/D".into(), "1.42".into()), ("BILAN".into(), "4-2".into()), ("AGENT".into(), "REYNA".into())],
            bars: vec![("REYNA 75%".into(), 0.75, true), ("JETT 40%".into(), 0.40, false)],
            accent: [255, 70, 85],
            footer: "31 DEC 2026".into(),
        };
        assert_eq!(render(&d, CardFormat::Square).dimensions(), (800, 800));
        assert_eq!(render(&d, CardFormat::Story).dimensions(), (720, 1280));
    }
}
