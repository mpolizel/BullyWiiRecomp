//! The engine's own pieces, for a game whose files have none of Galaxy's, after the Wii's own
//! menus: a font drawn from M PLUS Rounded 1c (`fonts/`, its Latin letters only, under the SIL
//! Open Font License) into a bitmap font as a game's would be, the rounded corner the boxes are
//! built from, drawn here, and the Wii's palette (`ui::color`). A game's own pieces, where its
//! files have them, are used first.

use crate::assets::ThemeAssets;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use sb4_formats::Image;
use sb4_formats::brfnt::{BitmapFont, Glyph, Sheet};
use std::collections::HashMap;

/// Characters every engine font has: printable ASCII and Latin-1, and the few others the menu
/// writes (arrows, quotes, dashes, a note).
fn characters() -> impl Iterator<Item = char> {
    (0x20u32..0x7f)
        .chain(0xa0..0x100)
        .filter_map(char::from_u32)
        .chain("‘’“”–—…•←→↑↓▲▼△▽♪♫×°".chars())
}

/// The engine's two weights of M PLUS Rounded 1c.
const MEDIUM: &[u8] = include_bytes!("../fonts/MPLUSRounded1c-Medium.ttf");
const BOLD: &[u8] = include_bytes!("../fonts/MPLUSRounded1c-Bold.ttf");

/// A bitmap font of `height` pixels a line, named `name`, with every character the engine's
/// fonts have.
pub fn font(name: &str, height: f32) -> BitmapFont {
    font_of(name, height, characters())
}

/// [`font`] in the bold weight, for titles.
pub fn title_font(name: &str, height: f32) -> BitmapFont {
    draw_font(BOLD, name, height, characters())
}

/// A bitmap font of `height` pixels a line with only `text`'s characters (the overlay's, which
/// packs its fonts into one small atlas).
pub fn font_of(name: &str, height: f32, text: impl IntoIterator<Item = char>) -> BitmapFont {
    draw_font(MEDIUM, name, height, text)
}

/// [`font_of`] in the bold weight.
pub fn title_font_of(name: &str, height: f32, text: impl IntoIterator<Item = char>) -> BitmapFont {
    draw_font(BOLD, name, height, text)
}

fn draw_font(face: &[u8], name: &str, height: f32, text: impl IntoIterator<Item = char>) -> BitmapFont {
    let face = FontRef::try_from_slice(face).expect("the engine's own font");
    // (ab_glyph's scale is the font's whole line height, ascent to descent; the em is drawn at
    // `height` / 1.2, so that the cell below is `height` tall.)
    let em = height / 1.2;
    let line = em * face.height_unscaled() / face.units_per_em().unwrap_or(1000.0);
    let scaled = face.as_scaled(PxScale::from(line));
    // (The cell is kept close round the letters, from an accented capital's top to a
    // descender's foot: the font's own ascent and descent leave so much room that its letters
    // would be drawn smaller than the game fonts' at the same size.)
    let ascent = (0.95 * em).ceil();
    let cell_height = (1.2 * em).ceil() as u32 + 2;
    // Each glyph: its character, its pixels' box, and how far the pen moves.
    let mut chars: Vec<char> = text.into_iter().filter(|c| *c == ' ' || face.glyph_id(*c).0 != 0).collect();
    chars.sort_unstable();
    chars.dedup();
    let cell_width = chars
        .iter()
        .map(|c| {
            let glyph = scaled.scaled_glyph(*c);
            scaled.outline_glyph(glyph).map_or(0.0, |g| g.px_bounds().width()).ceil() as u32 + 2
        })
        .max()
        .unwrap_or(1);
    let per_row = (512 / cell_width).max(1);
    let rows = (chars.len() as u32).div_ceil(per_row);
    let (width, sheet_height) = (per_row * cell_width, (rows * cell_height).next_power_of_two().max(8));
    let mut rgba = vec![0u8; (width * sheet_height * 4) as usize];
    for px in rgba.as_chunks_mut::<4>().0 {
        px[..3].copy_from_slice(&[255, 255, 255]);
    }
    let mut glyphs = HashMap::new();
    for (i, &c) in chars.iter().enumerate() {
        let (cx, cy) = ((i as u32 % per_row) * cell_width, (i as u32 / per_row) * cell_height);
        let glyph = scaled.scaled_glyph(c);
        let advance = scaled.h_advance(glyph.id).round() as i32;
        let (left, glyph_width) = match scaled.outline_glyph(glyph.clone()) {
            Some(outlined) => {
                let bounds = outlined.px_bounds();
                let (x0, y0) = (bounds.min.x.floor(), bounds.min.y + ascent);
                outlined.draw(|x, y, coverage| {
                    let (px, py) = (cx as i32 + x as i32 + (bounds.min.x - x0) as i32, cy as i32 + 1 + y as i32 + y0.round() as i32);
                    if px >= 0 && py >= cy as i32 && (px as u32) < width && (py as u32) < sheet_height && (py as u32) < cy + cell_height {
                        let at = ((py as u32 * width + px as u32) * 4 + 3) as usize;
                        rgba[at] = rgba[at].max((coverage.clamp(0.0, 1.0) * 255.0).round() as u8);
                    }
                });
                (x0 as i32, (bounds.width().ceil() as u32 + 1).min(cell_width))
            }
            None => (0, 0),
        };
        glyphs.insert(c, Glyph { sheet: 0, x: cx, y: cy, left, width: glyph_width, advance });
    }
    let fallback = glyphs.get(&'?').cloned();
    BitmapFont {
        name: name.to_string(),
        cell_height,
        cell_width,
        baseline: ascent as i32 + 1,
        line_feed: (scaled.height() + scaled.line_gap()).ceil() as i32,
        height: (scaled.ascent() - scaled.descent()).ceil() as u32,
        sheets: vec![Sheet { width, height: sheet_height, rgba, hd: None }],
        glyphs,
        fallback,
    }
}

/// The top-left corner of a rounded box, `size` pixels across: white inside, with a dark rim
/// `rim` pixels thick along the curve (none for 0), smooth at its edges. Its bottom-right pixel
/// is the inside, which the box stretches.
pub fn corner(name: &str, size: u32, rim: f32) -> Image {
    let r = size as f32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            // Distance from the circle's centre, at the bottom-right of the picture.
            let (dx, dy) = (r - (x as f32 + 0.5), r - (y as f32 + 0.5));
            let d = (dx * dx + dy * dy).sqrt();
            let alpha = (r - d + 0.5).clamp(0.0, 1.0);
            let light = if rim > 0.0 { ((r - rim) - d + 0.5).clamp(0.0, 1.0) } else { 1.0 };
            let level = (light * 255.0).round() as u8;
            let at = ((y * size + x) * 4) as usize;
            rgba[at..at + 4].copy_from_slice(&[level, level, level, (alpha * 255.0).round() as u8]);
        }
    }
    Image { name: name.to_string(), width: size, height: size, rgba, format: 6, hd: None }
}

/// The outline of [`corner`]'s box: only a band `thick` pixels wide along the curve, clear inside.
pub fn ring(name: &str, size: u32, thick: f32) -> Image {
    let mut image = corner(name, size, 0.0);
    let r = size as f32;
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = (r - (x as f32 + 0.5), r - (y as f32 + 0.5));
            let d = (dx * dx + dy * dy).sqrt();
            let inside = ((r - thick) - d + 0.5).clamp(0.0, 1.0);
            let at = ((y * size + x) * 4 + 3) as usize;
            image.rgba[at] = (image.rgba[at] as f32 * (1.0 - inside)).round() as u8;
        }
    }
    image
}

/// A small solid white picture, for flat fills.
pub fn filler() -> Image {
    Image { name: "engine filler".into(), width: 8, height: 8, rgba: vec![255; 8 * 8 * 4], format: 6, hd: None }
}

/// Fills in what the game's files did not give the menu with the engine's own pieces, so that it
/// always opens. Returns whether anything was filled in.
pub fn fill(assets: &mut ThemeAssets) -> bool {
    let mut filled = false;
    // (Without Galaxy's pieces, the game's own message font is not the menu's either: drawn
    // small over the light panels, its dark edge makes every word look bold.)
    if assets.kit.button.is_none() && assets.body_font.is_some() {
        assets.body_font = None;
        assets.title_font = None;
    }
    // (Nor its picture font: the button prompts are cut from it by where Galaxy keeps each
    // button's picture, and another game keeps other pictures there.)
    if assets.kit.button.is_none() {
        assets.icon_font = None;
    }
    crate::ui::color::use_engine_font(assets.body_font.is_none());
    if assets.body_font.is_none() {
        assets.body_font = Some(font("engine body", 26.0));
        assets.notes.push("The game's message font was not found: the engine's own font is used".into());
        filled = true;
    }
    if assets.title_font.is_none() {
        assets.title_font = Some(title_font("engine title", 52.0));
    }
    let kit = &mut assets.kit;
    if kit.button.is_none() {
        kit.button = Some(corner("engine button", 24, 2.0));
        filled = true;
    }
    if kit.panel.is_none() && filled {
        kit.panel = Some(corner("engine window", 32, 0.0));
    }
    if kit.plate.is_none() && filled {
        kit.plate = Some(corner("engine plate", 24, 0.0));
        kit.plate_outline = Some(ring("engine plate outline", 24, 3.0));
    }
    if kit.filler.is_none() && filled {
        kit.filler = Some(filler());
    }
    filled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engine_font_writes_what_the_menu_writes() {
        let font = font("test", 26.0);
        for c in "Display Resolution 1920×1080 60 fps ç ã é ×".chars() {
            assert!(font.glyphs.contains_key(&c), "{c:?}");
        }
        let a = &font.glyphs[&'A'];
        assert!(a.width > 4 && a.advance > 4 && font.cell_height >= 26);
        let sheet = &font.sheets[0];
        let inked = (a.y..a.y + font.cell_height)
            .flat_map(|y| (a.x..a.x + a.width).map(move |x| (x, y)))
            .filter(|(x, y)| sheet.rgba[((y * sheet.width + x) * 4 + 3) as usize] > 128)
            .count();
        assert!(inked > 20, "the A is drawn: {inked} pixels");
    }

    #[test]
    fn the_engine_fonts_are_whole() {
        assert!(FontRef::try_from_slice(MEDIUM).is_ok() && FontRef::try_from_slice(BOLD).is_ok());
        assert!(title_font("t", 40.0).glyphs.contains_key(&'W'));
    }

    #[test]
    fn a_corner_is_round_outside_and_solid_inside() {
        let c = corner("test", 24, 3.0);
        let px = |x: u32, y: u32| &c.rgba[((y * 24 + x) * 4) as usize..][..4];
        assert_eq!(px(0, 0)[3], 0, "outside the curve");
        assert_eq!(px(23, 23), [255, 255, 255, 255], "the inside");
        assert!(px(23, 1)[0] < 100 && px(23, 1)[3] > 200, "the rim is dark");
        let ring = ring("test", 24, 3.0);
        assert_eq!(ring.rgba[(23 * 24 + 23) * 4 + 3], 0, "a ring is clear inside");
        assert!(ring.rgba[(23 * 24 + 1) * 4 + 3] > 200, "and solid along its edge");
    }

    #[test]
    fn empty_assets_are_made_usable() {
        let mut assets = ThemeAssets::default();
        assert!(!assets.usable());
        assert!(fill(&mut assets));
        assert!(assets.usable());
        assert!(!fill(&mut assets), "nothing more to fill");
    }
}
