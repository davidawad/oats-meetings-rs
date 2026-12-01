#[path = "../../ui/src/icon_render.rs"]
mod icon_render;

use std::path::Path;

#[test]
fn gruvbox_theme_recolours_icon_with_theme_tokens() {
    let config: oats_core::config::typed::Config =
        serde_json::from_str(include_str!("../../../config/defaults.json"))
            .expect("generated defaults deserialize into typed config");
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/omarchy/gruvbox/colors.toml");
    let mut ui = config.ui;
    ui.theme = "omarchy".into();
    ui.omarchy_colors = fixture.display().to_string();
    let resolved = oats_core::theme::resolve(&ui, true).theme;
    let png = icon_render::png_for("theme", resolved).expect("theme icon encodes as PNG");
    let image = image::load_from_memory(&png)
        .expect("themed icon decodes")
        .to_rgba8();
    let colours: std::collections::BTreeSet<_> = image
        .pixels()
        .filter(|pixel| pixel[3] > 0)
        .map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    assert!(
        colours.contains(&[
            ((resolved.bg >> 16) & 0xff) as u8,
            ((resolved.bg >> 8) & 0xff) as u8,
            (resolved.bg & 0xff) as u8,
        ]),
        "background token absent"
    );
    assert!(
        colours.contains(&[
            ((resolved.accent >> 16) & 0xff) as u8,
            ((resolved.accent >> 8) & 0xff) as u8,
            (resolved.accent & 0xff) as u8,
        ]),
        "accent token absent"
    );
    assert!(
        colours.contains(&[
            ((resolved.text >> 16) & 0xff) as u8,
            ((resolved.text >> 8) & 0xff) as u8,
            (resolved.text & 0xff) as u8,
        ]),
        "foreground token absent"
    );
}
