//! Pixel renderer for the Oats wordmark application icon.

use std::io::Cursor;

use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, Weight,
};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use oats_core::theme::Theme;

const DEFAULT_ICON: &[u8] = include_bytes!("../../../assets/icon/AppIcon.png");
const IBM_PLEX_MONO: &[u8] = include_bytes!("../../../assets/fonts/IBMPlexMono-SemiBold.ttf");
const IBM_PLEX_SANS: &[u8] = include_bytes!("../../../assets/fonts/IBMPlexSans-SemiBold.ttf");

/// Render the `oats_` wordmark with the theme's resolved font and colour tokens.
pub fn themed_png(theme: Theme) -> Result<Vec<u8>, String> {
    let [red, green, blue] = rgb(theme.bg);
    let mut image = RgbaImage::from_pixel(256, 256, Rgba([red, green, blue, 255]));
    draw_grid(&mut image, theme.grid);

    let font_size = theme.style.font_size as f32 * 4.0 * 20.0 / 14.0;
    let mut fonts = FontSystem::new();
    fonts.db_mut().load_font_data(IBM_PLEX_MONO.to_vec());
    fonts.db_mut().load_font_data(IBM_PLEX_SANS.to_vec());
    let mut buffer = Buffer::new(&mut fonts, Metrics::new(font_size, font_size * 1.25));
    buffer.set_size(Some(256.0), Some(256.0));
    let attrs = Attrs::new()
        .family(Family::Name(theme.chrome_font()))
        .weight(Weight::SEMIBOLD);
    buffer.set_text("oats_", &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(&mut fonts, false);

    let mut cache = SwashCache::new();
    let mut ink = Vec::new();
    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            let physical = glyph.physical((0.0, 0.0), 1.0);
            let Some(raster) = cache.get_image(&mut fonts, physical.cache_key).as_ref() else {
                continue;
            };
            let x = physical.x + raster.placement.left;
            let y = physical.y - raster.placement.top;
            let colour = if glyph.start >= 4 {
                theme.accent
            } else {
                theme.text
            };
            ink.extend(glyph_pixels(raster, x, y, colour));
        }
    }
    if let Some((min_x, max_x, min_y, max_y)) = ink_bounds(&ink) {
        let shift_x = (256 - (max_x - min_x)) / 2 - min_x;
        let shift_y = (256 - (max_y - min_y)) / 2 - min_y;
        for (x, y, colour, alpha) in ink {
            blend(&mut image, x + shift_x, y + shift_y, colour, alpha);
        }
    }
    encode(image)
}

/// PNG bytes for an icon setting: the bundled mark, its themed rendering, or a custom PNG.
pub fn png_for(setting: &str, theme: Theme) -> Result<Vec<u8>, String> {
    match setting {
        "theme" => themed_png(theme),
        "default" => Ok(DEFAULT_ICON.to_vec()),
        path => {
            let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
            let image =
                image::load_from_memory(&bytes).map_err(|error| format!("{path}: {error}"))?;
            encode(image.to_rgba8())
        }
    }
}

fn draw_grid(image: &mut RgbaImage, grid: u32) {
    let color = rgb(grid >> 8);
    let alpha = (grid & 0xff) as u8;
    for y in (16..256).step_by(32) {
        for x in 0..256 {
            blend(image, x, y, color, alpha);
        }
    }
    for x in (16..256).step_by(32) {
        for y in 0..256 {
            blend(image, x, y, color, alpha);
        }
    }
}

fn glyph_pixels(
    glyph: &cosmic_text::SwashImage,
    left: i32,
    top: i32,
    colour: u32,
) -> Vec<(i32, i32, [u8; 3], u8)> {
    let [red, green, blue] = rgb(colour);
    let width = glyph.placement.width;
    let height = glyph.placement.height;
    let channels = if glyph.content == SwashContent::Mask {
        1
    } else {
        4
    };
    let mut pixels = Vec::new();
    for row in 0..height {
        for column in 0..width {
            let index = ((row * width + column) * channels) as usize;
            let alpha = if channels == 1 {
                glyph.data[index]
            } else {
                glyph.data[index + 3]
            };
            if alpha > 0 {
                pixels.push((
                    left + column as i32,
                    top + row as i32,
                    [red, green, blue],
                    alpha,
                ));
            }
        }
    }
    pixels
}

fn ink_bounds(pixels: &[(i32, i32, [u8; 3], u8)]) -> Option<(i32, i32, i32, i32)> {
    let first = pixels.first()?;
    let mut bounds = (first.0, first.0 + 1, first.1, first.1 + 1);
    for (x, y, _, _) in pixels.iter().skip(1) {
        bounds.0 = bounds.0.min(*x);
        bounds.1 = bounds.1.max(*x + 1);
        bounds.2 = bounds.2.min(*y);
        bounds.3 = bounds.3.max(*y + 1);
    }
    Some(bounds)
}

fn blend(image: &mut RgbaImage, x: i32, y: i32, color: [u8; 3], alpha: u8) {
    if x >= 0 && y >= 0 && x < image.width() as i32 && y < image.height() as i32 {
        let pixel = image.get_pixel_mut(x as u32, y as u32);
        let under = pixel.0;
        let a = u32::from(alpha);
        let channel = |index: usize| {
            ((u32::from(color[index]) * a + u32::from(under[index]) * (255 - a) + 127) / 255) as u8
        };
        *pixel = Rgba([channel(0), channel(1), channel(2), 255]);
    }
}

fn encode(image: RgbaImage) -> Result<Vec<u8>, String> {
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .write_to(&mut bytes, ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(bytes.into_inner())
}

fn rgb(colour: u32) -> [u8; 3] {
    [
        ((colour >> 16) & 0xff) as u8,
        ((colour >> 8) & 0xff) as u8,
        (colour & 0xff) as u8,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_uses_the_chrome_font_and_wordmark_colour_tokens() {
        let mut mono = Theme::dark();
        mono.style.mono = true;
        mono.font_mono = "IBM Plex Mono";
        let mono_png = themed_png(mono).expect("theme icon renders");
        let mono_image = image::load_from_memory(&mono_png)
            .expect("theme icon decodes")
            .to_rgba8();
        let text = rgb(mono.text);
        let accent = rgb(mono.accent);
        assert!(mono_image.pixels().any(|pixel| pixel.0[..3] == text));
        assert!(mono_image.pixels().any(|pixel| pixel.0[..3] == accent));

        let mut sans = mono;
        sans.style.mono = false;
        sans.font_sans = "IBM Plex Sans";
        assert_ne!(
            mono_png,
            themed_png(sans).expect("sans theme icon renders"),
            "changing the selected chrome family changes the icon glyph rendering"
        );
    }

    #[test]
    fn font_size_scales_the_wordmark_icon() {
        let mut small = Theme::dark();
        small.style.font_size = 12;
        let mut large = small;
        large.style.font_size = 20;
        assert_ne!(
            themed_png(small).expect("small icon renders"),
            themed_png(large).expect("large icon renders")
        );
    }
}
