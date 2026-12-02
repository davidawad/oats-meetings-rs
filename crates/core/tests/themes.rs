//! Themes through the config surface (dot-4uzgol.126): `ui.themes` stays one table value, a
//! single entry is set by its dotted path, `ui.theme` must name a theme or a file, and the
//! `ui.style` switches resolve over the theme.

use std::path::{Path, PathBuf};

use oats_core::control::engine::{Engine, EngineOpts};
use oats_core::theme;
use serde_json::json;

fn engine(dir: &Path) -> (std::sync::Arc<Engine>, PathBuf) {
    let cfg = dir.join("config.toml");
    let e = Engine::new(EngineOpts {
        user_config: cfg.clone(),
        pack: None,
        os: "linux".into(),
        arch: "x86_64".into(),
        machine: "default".into(),
        sessions_dir: dir.join("sessions"),
        secrets: None,
    })
    .unwrap();
    (e, cfg)
}

#[test]
fn a_themes_table_in_the_file_is_one_value() {
    let d = tempfile::tempdir().unwrap();
    let (e, cfg) = engine(d.path());
    std::fs::write(
        &cfg,
        "[ui]\ntheme = \"flat\"\n[ui.themes.flat]\nbase = \"light\"\naccent = \"#FF0000\"\n[ui.themes.flat.style]\nradius = 0\nbezels = false\ngrid = false\n",
    )
    .unwrap();
    e.reload("test").unwrap();
    let snap = e.snapshot();
    assert_eq!(
        snap.resolved.flat["ui.themes"],
        json!({"flat": {"base": "light", "accent": "#FF0000", "style": {"radius": 0, "bezels": false, "grid": false}}})
    );
    let t = theme::resolve(&snap.config.ui, true).theme;
    assert_eq!(t.name, "flat");
    assert_eq!(
        (t.style.radius, t.style.bezels, t.style.grid),
        (0, false, false)
    );
}

#[test]
fn one_entry_is_set_by_its_dotted_path_and_typed() {
    let d = tempfile::tempdir().unwrap();
    let (e, cfg) = engine(d.path());
    e.set("ui.themes.mine.accent", &json!("#112233"), "test")
        .unwrap();
    e.set("ui.themes.mine.style.radius", &json!("0"), "test")
        .unwrap();
    e.set("ui.themes.mine.style.grid", &json!("false"), "test")
        .unwrap();
    e.set("ui.theme", &json!("mine"), "test").unwrap();
    let text = std::fs::read_to_string(&cfg).unwrap();
    assert!(text.contains("[ui.themes.mine]"), "{text}");
    assert!(text.contains("radius = 0"), "{text}");
    let ui = e.snapshot().config.ui.clone();
    assert_eq!(ui.themes["mine"]["style"]["grid"], json!(false));
    let flat = &e.snapshot().resolved.flat;
    let get = |k: &str| oats_core::config::resolve::lookup(flat, k).cloned();
    assert_eq!(get("ui.themes.mine.style.radius"), Some(json!(0)));
    assert_eq!(get("ui.themes.mine.accent"), Some(json!("#112233")));
    assert_eq!(get("ui.themes.mine.nope"), None);
    assert_eq!(get("ui.theme"), Some(json!("mine")));
    let t = theme::resolve(&ui, true).theme;
    assert_eq!(
        (t.accent, t.style.radius, t.style.grid),
        (0x112233, 0, false)
    );
    // A bad token is vetoed before the file is touched.
    let err = e
        .set("ui.themes.mine.accent", &json!("blue"), "test")
        .unwrap_err();
    assert_eq!(err.code, "invalid_value");
    assert_eq!(std::fs::read_to_string(&cfg).unwrap(), text);
}

#[test]
fn the_whole_table_is_set_from_json_text() {
    let d = tempfile::tempdir().unwrap();
    let (e, cfg) = engine(d.path());
    e.set(
        "ui.themes",
        &json!(r##"{"a": {"mode": "light"}, "b": {"base": "a", "text": "#000000"}}"##),
        "test",
    )
    .unwrap();
    e.set("ui.theme", &json!("b"), "test").unwrap();
    let t = theme::resolve(&e.snapshot().config.ui, true).theme;
    assert!(!t.dark);
    assert_eq!(t.text, 0x000000);
    // An empty table removes the key.
    e.set("ui.theme", &json!("dark"), "test").unwrap();
    e.set("ui.themes", &json!({}), "test").unwrap();
    assert!(!std::fs::read_to_string(&cfg).unwrap().contains("themes"));
}

#[test]
fn ui_theme_must_name_a_theme() {
    let d = tempfile::tempdir().unwrap();
    let (e, _) = engine(d.path());
    let err = e.set("ui.theme", &json!("nope"), "test").unwrap_err();
    assert_eq!(err.code, "invalid_combination");
    e.set("ui.theme", &json!("omarchy"), "test").unwrap();
    e.set("ui.theme", &json!("~/themes/mine.toml"), "test")
        .unwrap();
    e.set("ui.style.borders", &json!("off"), "test").unwrap();
    e.set("ui.style.radius", &json!("0"), "test").unwrap();
    let ui = e.snapshot().config.ui.clone();
    let s = theme::resolve(&ui, false).theme.style;
    assert!(!s.borders);
    assert_eq!(s.radius, 0);
}

#[test]
fn ui_style_switches_accept_boolean_aliases_for_every_switch() {
    let d = tempfile::tempdir().unwrap();
    let (e, cfg) = engine(d.path());
    std::fs::write(
        &cfg,
        "[ui.style]\nborders = true\nbezels = false\ngrid = true\nshadows = false\nmono = true\n",
    )
    .unwrap();
    e.reload("test").unwrap();
    let snap = e.snapshot();
    let ui = &snap.config.ui;
    assert_eq!(ui.style.borders, oats_core::config::typed::StyleSwitch::On);
    assert_eq!(ui.style.bezels, oats_core::config::typed::StyleSwitch::Off);
    assert_eq!(ui.style.grid, oats_core::config::typed::StyleSwitch::On);
    assert_eq!(ui.style.shadows, oats_core::config::typed::StyleSwitch::Off);
    assert_eq!(ui.style.mono, oats_core::config::typed::StyleSwitch::On);
    for name in ["borders", "bezels", "grid", "shadows", "mono"] {
        e.set(&format!("ui.style.{name}"), &json!(true), "test")
            .unwrap();
        let snap = e.snapshot();
        let ui = &snap.config.ui;
        let switch = match name {
            "borders" => ui.style.borders,
            "bezels" => ui.style.bezels,
            "grid" => ui.style.grid,
            "shadows" => ui.style.shadows,
            "mono" => ui.style.mono,
            _ => unreachable!(),
        };
        assert_eq!(
            switch,
            oats_core::config::typed::StyleSwitch::On,
            "{name} = true"
        );
        e.set(&format!("ui.style.{name}"), &json!(false), "test")
            .unwrap();
        let snap = e.snapshot();
        let ui = &snap.config.ui;
        let switch = match name {
            "borders" => ui.style.borders,
            "bezels" => ui.style.bezels,
            "grid" => ui.style.grid,
            "shadows" => ui.style.shadows,
            "mono" => ui.style.mono,
            _ => unreachable!(),
        };
        assert_eq!(
            switch,
            oats_core::config::typed::StyleSwitch::Off,
            "{name} = false"
        );
    }
}

#[test]
fn icon_shape_and_finish_resolve_from_theme_then_ui_overrides() {
    let d = tempfile::tempdir().unwrap();
    let (e, _) = engine(d.path());
    e.set("ui.themes.mine.style.icon_shape", &json!("rounded"), "test")
        .unwrap();
    e.set("ui.themes.mine.style.icon_style", &json!("glass"), "test")
        .unwrap();
    e.set("ui.icon.shape", &json!("theme"), "test").unwrap();
    e.set("ui.icon.style", &json!("theme"), "test").unwrap();
    e.set("ui.theme", &json!("mine"), "test").unwrap();
    let mut resolved = theme::resolve(&e.snapshot().config.ui, false).theme;
    assert_eq!(resolved.style.icon_shape, theme::IconShape::Rounded);
    assert_eq!(resolved.style.icon_style, theme::IconStyle::Glass);

    e.set("ui.icon.shape", &json!("squircle"), "test").unwrap();
    e.set("ui.icon.style", &json!("bigsur"), "test").unwrap();
    resolved = theme::resolve(&e.snapshot().config.ui, false).theme;
    assert_eq!(resolved.style.icon_shape, theme::IconShape::Squircle);
    assert_eq!(resolved.style.icon_style, theme::IconStyle::BigSur);

    e.set("ui.style.preset", &json!("omarchy"), "test").unwrap();
    e.set("ui.icon.shape", &json!("auto"), "test").unwrap();
    e.set("ui.icon.style", &json!("auto"), "test").unwrap();
    resolved = theme::resolve(&e.snapshot().config.ui, false).theme;
    assert_eq!(resolved.style.icon_shape, theme::IconShape::Square);
    assert_eq!(resolved.style.icon_style, theme::IconStyle::Flat);
}
