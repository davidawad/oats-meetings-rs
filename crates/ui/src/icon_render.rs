//! Pixel renderer for the Oats wordmark application icon.

use std::io::Cursor;

use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, Weight,
};
use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use oats_core::theme::Theme;
use oats_core::theme::{IconShape, IconStyle};

const DEFAULT_ICON: &[u8] = include_bytes!("../../../assets/icon/AppIcon.png");
const IBM_PLEX_MONO: &[u8] = include_bytes!("../../../assets/fonts/IBMPlexMono-SemiBold.ttf");
const IBM_PLEX_SANS: &[u8] = include_bytes!("../../../assets/fonts/IBMPlexSans-SemiBold.ttf");

/// Render the `oats_` wordmark with the theme's resolved font and colour tokens.
pub fn themed_png(theme: Theme) -> Result<Vec<u8>, String> {
    let image = render_icon(theme);
    encode(image)
}

fn render_icon(theme: Theme) -> RgbaImage {
    let [red, green, blue] = rgb(theme.bg);
    let mut image = RgbaImage::from_pixel(256, 256, Rgba([red, green, blue, 255]));
    draw_grid(&mut image, theme.grid);

    let mut fonts = icon_font_system();
    let ink = center_ink(fitted_wordmark_ink(theme, &mut fonts));
    for (x, y, colour, alpha) in ink {
        blend(&mut image, x, y, colour, alpha);
    }
    compose_icon(image, theme)
}

fn compose_icon(flat: RgbaImage, theme: Theme) -> RgbaImage {
    let size = 1024;
    let body = 824;
    let inset = (size - body) / 2;
    let shape = theme.style.icon_shape;
    let finish = theme.style.icon_style;
    let inset_body = finish != IconStyle::Flat || shape == IconShape::Squircle;
    let mut art = if !inset_body {
        imageops::resize(&flat, size, size, FilterType::Lanczos3)
    } else {
        let small = imageops::resize(&flat, body, body, FilterType::Lanczos3);
        let mut canvas = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 0]));
        imageops::overlay(&mut canvas, &small, i64::from(inset), i64::from(inset));
        canvas
    };
    let mask = icon_mask(size, shape, inset_body);
    let mut output = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 0]));
    if finish != IconStyle::Flat {
        let alpha = if finish == IconStyle::BigSur {
            0.30
        } else {
            0.35
        };
        let shadow = blurred_shadow(
            &mask,
            if finish == IconStyle::BigSur {
                10.0
            } else {
                16.0
            },
            if finish == IconStyle::BigSur { 10 } else { 14 },
            alpha,
        );
        output = shadow;
        if finish == IconStyle::Glass {
            let contact = blurred_shadow(&mask, 3.0, 3, 0.25);
            for (under, top) in output.pixels_mut().zip(contact.pixels()) {
                *under = over_pixel(*under, *top);
            }
        }
    }
    for (pixel, mask_pixel) in art.pixels_mut().zip(mask.pixels()) {
        pixel[3] = ((u16::from(pixel[3]) * u16::from(mask_pixel[0])) / 255) as u8;
    }
    for (under, top) in output.pixels_mut().zip(art.pixels()) {
        *under = over_pixel(*under, *top);
    }
    if finish == IconStyle::Glass {
        for pixel in output.pixels_mut() {
            if pixel[3] > 0 {
                *pixel = over_pixel(*pixel, Rgba([255, 255, 255, 13]));
            }
        }
        let gloss_mask = icon_mask_with_margin(size, shape, inset_body, body as f32 * 0.04);
        let inner_mask = icon_mask_with_margin(size, shape, inset_body, 3.0);
        let inverse = RgbaImage::from_fn(size, size, |x, y| {
            let value = 255 - mask.get_pixel(x, y)[0];
            Rgba([value, value, value, value])
        });
        let inner_glow = imageops::blur(&inverse, 17.0);
        let gloss_end = (inset + body * 55 / 100) as f32;
        for y in 0..size {
            for x in 0..size {
                let m = mask.get_pixel(x, y)[0];
                let inv = inner_glow.get_pixel(x, y)[0];
                if m > 0 {
                    let top = 1.0 - y as f32 / size as f32;
                    let gloss = if (y as f32) < gloss_end {
                        (f32::from(gloss_mask.get_pixel(x, y)[0])
                            * (1.0 - y as f32 / gloss_end).clamp(0.0, 1.0)
                            * 0.20) as u8
                    } else {
                        0
                    };
                    let edge = m.saturating_sub(inner_mask.get_pixel(x, y)[0]);
                    let rim = (f32::from(edge) * (0.18 + top * 0.67)) as u8;
                    let glow = (f32::from(inv.min(m)) * (0.25 + top * 0.75) * 0.44) as u8;
                    let shade = if y > size / 2 {
                        (f32::from(inv.min(m)) * ((y - size / 2) as f32 / (size / 2) as f32) * 0.40)
                            as u8
                    } else {
                        0
                    };
                    let pixel = output.get_pixel_mut(x, y);
                    if gloss > 0 || rim > 0 || glow > 0 {
                        *pixel =
                            over_pixel(*pixel, Rgba([255, 255, 255, gloss.max(rim).max(glow)]));
                    }
                    if shade > 0 {
                        *pixel = over_pixel(*pixel, Rgba([0, 0, 0, shade]));
                    }
                }
            }
        }
    }
    output
}

fn icon_mask(size: u32, shape: IconShape, inset: bool) -> RgbaImage {
    icon_mask_with_margin(size, shape, inset, 0.0)
}

fn icon_mask_with_margin(size: u32, shape: IconShape, inset: bool, margin: f32) -> RgbaImage {
    let body = if inset {
        size as f32 * 824.0 / 1024.0 - margin * 2.0
    } else {
        size as f32 - margin * 2.0
    };
    let offset = (size as f32 - body) / 2.0;
    let radius = body * 0.2237;
    let extent = match shape {
        IconShape::Square => 0.0,
        IconShape::Rounded => radius,
        IconShape::Squircle => radius * 1.528,
    };
    let scale = 3.0;
    let left = offset * scale;
    let top = offset * scale;
    let right = (offset + body) * scale;
    let bottom = (offset + body) * scale;
    let edge = extent * scale;
    let power = if shape == IconShape::Squircle {
        2.0 / 5.0
    } else {
        1.0
    };
    let mut builder = tiny_skia::PathBuilder::new();
    builder.move_to(left + edge, top);
    let arc = |builder: &mut tiny_skia::PathBuilder,
               cx: f32,
               cy: f32,
               from: f32,
               to: f32,
               power: f32,
               edge: f32| {
        for step in 1..=24 {
            let angle = from + (to - from) * step as f32 / 24.0;
            let cos = angle.cos();
            let sin = angle.sin();
            let x = cx + cos.signum() * cos.abs().powf(power) * edge;
            let y = cy + sin.signum() * sin.abs().powf(power) * edge;
            builder.line_to(x, y);
        }
    };
    builder.line_to(right - edge, top);
    arc(
        &mut builder,
        right - edge,
        top + edge,
        -std::f32::consts::FRAC_PI_2,
        0.0,
        power,
        edge,
    );
    builder.line_to(right, bottom - edge);
    arc(
        &mut builder,
        right - edge,
        bottom - edge,
        0.0,
        std::f32::consts::FRAC_PI_2,
        power,
        edge,
    );
    builder.line_to(left + edge, bottom);
    arc(
        &mut builder,
        left + edge,
        bottom - edge,
        std::f32::consts::FRAC_PI_2,
        std::f32::consts::PI,
        power,
        edge,
    );
    builder.line_to(left, top + edge);
    arc(
        &mut builder,
        left + edge,
        top + edge,
        std::f32::consts::PI,
        std::f32::consts::PI * 1.5,
        power,
        edge,
    );
    builder.close();
    let Some(path) = builder.finish() else {
        return RgbaImage::new(size, size);
    };
    let raster_size = (size as f32 * scale) as u32;
    let Some(mut pixmap) = tiny_skia::Pixmap::new(raster_size, raster_size) else {
        return RgbaImage::new(size, size);
    };
    pixmap.fill_path(
        &path,
        &tiny_skia::Paint::default(),
        tiny_skia::FillRule::Winding,
        tiny_skia::Transform::identity(),
        None,
    );
    let mut mask = RgbaImage::new(size, size);
    for y in 0..size {
        for x in 0..size {
            let mut alpha = 0u16;
            for sy in 0..3 {
                for sx in 0..3 {
                    let index = (((y * 3 + sy) * raster_size + x * 3 + sx) * 4 + 3) as usize;
                    alpha += u16::from(pixmap.data()[index]);
                }
            }
            let value = (alpha / 9) as u8;
            mask.put_pixel(x, y, Rgba([value, value, value, value]));
        }
    }
    mask
}

fn blurred_shadow(mask: &RgbaImage, sigma: f32, dy: u32, opacity: f32) -> RgbaImage {
    let alpha = imageops::blur(mask, sigma);
    let mut shadow = RgbaImage::new(mask.width(), mask.height());
    for y in 0..mask.height() {
        for x in 0..mask.width() {
            let source_y = y.saturating_sub(dy);
            let value = (f32::from(alpha.get_pixel(x, source_y)[0]) * opacity) as u8;
            shadow.put_pixel(x, y, Rgba([0, 0, 0, value]));
        }
    }
    shadow
}

fn over_pixel(under: Rgba<u8>, top: Rgba<u8>) -> Rgba<u8> {
    let a = u32::from(top[3]);
    let channel = |index: usize| {
        ((u32::from(top[index]) * a + u32::from(under[index]) * (255 - a) + 127) / 255) as u8
    };
    Rgba([
        channel(0),
        channel(1),
        channel(2),
        (a + u32::from(under[3]) * (255 - a) / 255) as u8,
    ])
}

fn icon_font_system() -> FontSystem {
    let mut fonts = FontSystem::new();
    // FontSystem::new loads installed system fonts. Add Plex afterward so it remains available
    // as the explicit fallback for themes that name a family that is not installed.
    fonts.db_mut().load_font_data(IBM_PLEX_MONO.to_vec());
    fonts.db_mut().load_font_data(IBM_PLEX_SANS.to_vec());
    fonts
}

fn wordmark_family(fonts: &FontSystem, theme: &Theme) -> &'static str {
    let requested = theme.chrome_font();
    let query = cosmic_text::fontdb::Query {
        families: &[cosmic_text::fontdb::Family::Name(requested)],
        weight: cosmic_text::fontdb::Weight::SEMIBOLD,
        stretch: cosmic_text::fontdb::Stretch::Normal,
        style: cosmic_text::fontdb::Style::Normal,
    };
    if fonts.db().query(&query).is_some() {
        requested
    } else if theme.style.mono {
        "IBM Plex Mono"
    } else {
        "IBM Plex Sans"
    }
}

fn fitted_wordmark_ink(theme: Theme, fonts: &mut FontSystem) -> Vec<(i32, i32, [u8; 3], u8)> {
    let family = wordmark_family(fonts, &theme);
    let mut font_size = theme.style.font_size as f32 * 4.0 * 20.0 / 14.0;
    loop {
        let mut buffer = Buffer::new(fonts, Metrics::new(font_size, font_size * 1.25));
        buffer.set_size(Some(256.0), Some(256.0));
        let attrs = Attrs::new()
            .family(Family::Name(family))
            .weight(Weight::SEMIBOLD);
        buffer.set_text("oats_", &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(fonts, false);

        let mut cache = SwashCache::new();
        let mut ink = Vec::new();
        for run in buffer.layout_runs() {
            for glyph in run.glyphs {
                let physical = glyph.physical((0.0, 0.0), 1.0);
                let Some(raster) = cache.get_image(fonts, physical.cache_key).as_ref() else {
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

        let Some((min_x, max_x, min_y, max_y)) = ink_bounds(&ink) else {
            return ink;
        };
        let width = max_x - min_x;
        let height = max_y - min_y;
        let safe_extent = 256.0 * 0.76;
        if width as f32 <= safe_extent && height as f32 <= safe_extent {
            return ink;
        }
        let scale = (safe_extent / width.max(height) as f32) * 0.99;
        font_size *= scale;
    }
}

fn center_ink(mut ink: Vec<(i32, i32, [u8; 3], u8)>) -> Vec<(i32, i32, [u8; 3], u8)> {
    if let Some((min_x, max_x, min_y, max_y)) = ink_bounds(&ink) {
        let shift_x = (256 - (max_x - min_x)) / 2 - min_x;
        let shift_y = (256 - (max_y - min_y)) / 2 - min_y;
        for (x, y, _, _) in &mut ink {
            *x += shift_x;
            *y += shift_y;
        }
    }
    ink
}

/// PNG bytes for an icon setting: the bundled mark, its themed rendering, or a custom PNG.
pub fn png_for(setting: &str, theme: Theme) -> Result<Vec<u8>, String> {
    match setting {
        "theme" => themed_png(theme),
        "default" => {
            let image = image::load_from_memory(DEFAULT_ICON)
                .map_err(|error| error.to_string())?
                .to_rgba8();
            encode(compose_icon(image, theme))
        }
        path => {
            let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
            let image =
                image::load_from_memory(&bytes).map_err(|error| format!("{path}: {error}"))?;
            encode(compose_icon(image.to_rgba8(), theme))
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
    fn masks_follow_the_requested_icon_shape() {
        let squircle = icon_mask(1024, IconShape::Squircle, true);
        let rounded = icon_mask(1024, IconShape::Rounded, false);
        let square = icon_mask(1024, IconShape::Square, false);
        assert_eq!(squircle.get_pixel(0, 0)[0], 0);
        assert_eq!(rounded.get_pixel(0, 0)[0], 0);
        assert_eq!(square.get_pixel(0, 0)[0], 255);
    }

    #[test]
    fn only_shadowed_finishes_draw_pixels_below_the_body() {
        let mask = icon_mask(1024, IconShape::Squircle, true);
        let bigsur = blurred_shadow(&mask, 10.0, 10, 0.30);
        let glass = blurred_shadow(&mask, 16.0, 14, 0.35);
        let mut theme = Theme::dark();
        theme.style.icon_shape = IconShape::Squircle;
        theme.style.icon_style = IconStyle::Flat;
        let flat = render_icon(theme);
        let bigsur_sample = bigsur.get_pixel(512, 930)[3];
        let glass_sample = glass.get_pixel(512, 930)[3];
        assert!(
            (35..=65).contains(&bigsur_sample),
            "Big Sur shadow sample {bigsur_sample} should match the prototype's lower shadow"
        );
        assert!(
            (45..=75).contains(&glass_sample),
            "glass shadow sample {glass_sample} should match the prototype's lower shadow"
        );
        assert_eq!(flat.get_pixel(512, 930)[3], 0);
    }

    #[test]
    fn default_and_explicit_icon_options_render_stable_sample_pixels() {
        let mut theme = Theme::dark();
        theme.style.icon_shape = IconShape::Squircle;
        theme.style.icon_style = IconStyle::BigSur;
        let rendered = render_icon(theme);
        assert_eq!(rendered.dimensions(), (1024, 1024));
        assert_eq!(rendered.get_pixel(0, 0)[3], 0);
        assert!(rendered.get_pixel(512, 520)[3] > 0);
        assert!(rendered.get_pixel(512, 930)[3] > 0);
    }

    #[test]
    fn bundled_default_icon_uses_the_configured_mask_and_finish() {
        let mut theme = Theme::dark();
        theme.style.icon_shape = IconShape::Rounded;
        theme.style.icon_style = IconStyle::BigSur;
        let png = png_for("default", theme).expect("default icon applies shape and finish");
        let image = image::load_from_memory(&png)
            .expect("styled default icon decodes")
            .to_rgba8();
        assert_eq!(image.dimensions(), (1024, 1024));
        assert_eq!(image.get_pixel(0, 0)[3], 0);
        assert!(image.get_pixel(512, 930)[3] > 0);
    }

    fn shaped_family_names(theme: &Theme, fonts: &mut FontSystem) -> Vec<String> {
        let family = wordmark_family(fonts, theme);
        let mut buffer = Buffer::new(fonts, Metrics::new(56.0, 70.0));
        buffer.set_size(Some(256.0), Some(256.0));
        let attrs = Attrs::new()
            .family(Family::Name(family))
            .weight(Weight::SEMIBOLD);
        buffer.set_text("oats_", &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(fonts, false);
        buffer
            .layout_runs()
            .flat_map(|run| run.glyphs.iter())
            .filter_map(|glyph| fonts.db().face(glyph.font_id))
            .flat_map(|face| face.families.iter().map(|(name, _)| name.clone()))
            .collect()
    }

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

    #[test]
    fn fitted_wordmark_ink_stays_inside_the_safe_area_for_all_theme_sizes_and_styles() {
        for font_size in [10, 14, 28] {
            for mono in [false, true] {
                let mut theme = Theme::dark();
                theme.style.font_size = font_size;
                theme.style.mono = mono;
                theme.font_sans = "IBM Plex Sans";
                theme.font_mono = "IBM Plex Mono";
                let mut fonts = icon_font_system();
                let ink = center_ink(fitted_wordmark_ink(theme, &mut fonts));
                let (min_x, max_x, min_y, max_y) = ink_bounds(&ink).expect("wordmark has ink");
                assert!(
                    min_x >= 31,
                    "left edge {min_x} for size {font_size}, mono {mono}"
                );
                assert!(
                    max_x <= 225,
                    "right edge {max_x} for size {font_size}, mono {mono}"
                );
                assert!(
                    min_y >= 31,
                    "top edge {min_y} for size {font_size}, mono {mono}"
                );
                assert!(
                    max_y <= 225,
                    "bottom edge {max_y} for size {font_size}, mono {mono}"
                );
            }
        }
    }

    #[test]
    fn installed_non_plex_theme_family_is_used_by_the_glyph_run() {
        let mut fonts = icon_font_system();
        let family = fonts
            .db()
            .faces()
            .flat_map(|face| face.families.iter().map(|(name, _)| name.as_str()))
            .find(|name| !name.starts_with("IBM Plex"))
            .expect("a non-Plex system family is installed")
            .to_owned();
        let family: &'static str = Box::leak(family.into_boxed_str());
        let mut theme = Theme::dark();
        theme.style.mono = false;
        theme.font_sans = family;

        let names = shaped_family_names(&theme, &mut fonts);
        assert!(!names.is_empty(), "the wordmark produced glyphs");
        assert!(
            names.iter().all(|name| name == family),
            "requested {family}, got {names:?}"
        );
    }

    #[test]
    fn missing_theme_family_falls_back_to_bundled_plex() {
        let mut fonts = icon_font_system();
        let mut theme = Theme::dark();
        theme.style.mono = false;
        theme.font_sans = "Oats Missing Test Family";

        let names = shaped_family_names(&theme, &mut fonts);
        assert!(!names.is_empty(), "the wordmark produced glyphs");
        assert!(
            names.iter().all(|name| name == "IBM Plex Sans"),
            "missing family should use bundled Plex Sans, got {names:?}"
        );
    }
}
