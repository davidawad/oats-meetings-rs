//! Pixel renderer for the bundled application mark.

use std::io::Cursor;

use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use oats_core::theme::Theme;

const DEFAULT_ICON: &[u8] = include_bytes!("../../../assets/icon/AppIcon.png");

/// Recolour the bundled mark using the theme background, accent and foreground tokens.
pub fn themed_png(theme: Theme) -> Result<Vec<u8>, String> {
    let source = image::load_from_memory(DEFAULT_ICON).map_err(|error| error.to_string())?;
    encode(recolour(source.to_rgba8(), theme))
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

fn encode(image: RgbaImage) -> Result<Vec<u8>, String> {
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .write_to(&mut bytes, ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(bytes.into_inner())
}

fn recolour(mut image: RgbaImage, theme: Theme) -> RgbaImage {
    let background = rgb(theme.bg);
    let accent = rgb(theme.accent);
    let foreground = rgb(theme.text);
    for pixel in image.pixels_mut() {
        let [red, green, blue, alpha] = pixel.0;
        if alpha == 0 {
            continue;
        }
        // The source mark uses blue for its field and grid, with white for the microphone and wordmark.
        let target = if blue > red.saturating_add(18) && blue > green.saturating_add(8) {
            let lightness = u16::from(red) + u16::from(green) + u16::from(blue);
            if lightness > 270 {
                accent
            } else {
                background
            }
        } else {
            foreground
        };
        *pixel = Rgba([target[0], target[1], target[2], alpha]);
    }
    image
}

fn rgb(colour: u32) -> [u8; 3] {
    [
        ((colour >> 16) & 0xff) as u8,
        ((colour >> 8) & 0xff) as u8,
        (colour & 0xff) as u8,
    ]
}
