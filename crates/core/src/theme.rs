//! Window themes (dot-4uzgol.126): the colour tokens, fonts and style switches the GPUI views draw
//! with, loaded from theme definitions. A definition is a TOML table (or the same tree as JSON):
//! `mode`, `base`, any colour token as `"#RRGGBB"` / `"#RRGGBBAA"`, `font_sans`, `font_mono` and a
//! `[style]` table. The built-in `dark` and `light` themes are embedded definition files
//! (`crates/core/themes/*.toml`) read by the same loader as `[ui.themes.<name>]` tables and theme
//! files; `omarchy` maps the active Omarchy theme's `colors.toml` onto the tokens. `ui.style`
//! overrides the style switches of whichever theme is chosen. docs/themes.md is the user guide.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use serde_json::Value;

use crate::config::typed::{StyleDensity, StylePreset, StyleSwitch, Ui};

/// The theme names that are always there.
pub const BUILTIN: &[&str] = &["system", "dark", "light", "omarchy"];

/// Every colour token, in file order, with what it paints. A theme file may set any of them.
pub const TOKENS: &[(&str, &str)] = &[
    ("bg", "window background"),
    ("side", "sidebar (tab rail) background"),
    ("surface", "cards, panels, inputs"),
    ("raised", "hovered rows, tags, menus"),
    ("line", "hairlines and panel outlines"),
    ("line2", "control outlines"),
    ("text", "body text"),
    ("dim", "secondary text"),
    ("faint", "tertiary text, section labels"),
    ("accent", "primary buttons, focus, selection bar"),
    ("accent_ink", "text on the accent colour"),
    ("accent_soft", "selected rows, accent tags"),
    ("rec", "the record button and recording edge"),
    ("rec_soft", "error banner background"),
    ("rec_line", "recording outlines"),
    ("on_rec", "text on the record button"),
    ("pause", "paused state"),
    ("ok", "healthy state, level meters"),
    ("warn", "warnings"),
    ("warn_soft", "warning banner background"),
    ("err", "errors, danger buttons"),
    ("toggle_off", "a switched-off toggle"),
    ("knob", "the toggle knob"),
    ("you", "the mic side's speaker colour"),
    ("remote_1", "first remote speaker colour"),
    ("remote_2", "second remote speaker colour"),
    ("remote_3", "third remote speaker colour"),
    ("grid", "drafting-table grid lines (alpha kept)"),
    ("shadow", "menu shadow (alpha kept)"),
];

/// The `[style]` table's keys.
pub const STYLE_KEYS: &[&str] = &[
    "preset",
    "radius",
    "borders",
    "bezels",
    "grid",
    "shadows",
    "mono",
    "density",
    "font_size",
    "icon_shape",
    "icon_style",
];

const DARK_TOML: &str = include_str!("../themes/dark.toml");
const LIGHT_TOML: &str = include_str!("../themes/light.toml");

/// Base text size per density: compact, regular, comfortable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Density {
    Compact,
    Regular,
    Comfortable,
}

impl Density {
    fn named(s: &str) -> Option<Density> {
        match s {
            "compact" => Some(Density::Compact),
            "regular" => Some(Density::Regular),
            "comfortable" => Some(Density::Comfortable),
            _ => None,
        }
    }
}

/// Non-colour styling: corner radius (0 = square), hairline borders, bezels (card frames and
/// inset panels), the drafting-table grid, drop shadows, mono chrome and density.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    pub radius: u32,
    pub borders: bool,
    pub bezels: bool,
    pub grid: bool,
    pub shadows: bool,
    /// The chrome in the mono font rather than the sans.
    pub mono: bool,
    pub density: Density,
    /// Base UI text size in pixels.
    pub font_size: u32,
    pub icon_shape: IconShape,
    pub icon_style: IconStyle,
}

/// Application icon silhouette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconShape {
    Square,
    Rounded,
    Squircle,
}

/// Application icon finish.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconStyle {
    Flat,
    BigSur,
    Glass,
}

impl IconShape {
    fn named(value: &str) -> Option<Self> {
        match value {
            "square" => Some(Self::Square),
            "rounded" => Some(Self::Rounded),
            "squircle" => Some(Self::Squircle),
            _ => None,
        }
    }
}

impl IconStyle {
    fn named(value: &str) -> Option<Self> {
        match value {
            "flat" => Some(Self::Flat),
            "bigsur" => Some(Self::BigSur),
            "glass" => Some(Self::Glass),
            _ => None,
        }
    }
}

/// The automatic icon appearance for a macOS product version, or the non-macOS fallback when
/// `version` is `None`. Kept pure so every OS boundary can be covered in tests.
pub fn auto_icon_style_for_os(version: Option<(i32, i32, i32)>) -> (IconShape, IconStyle) {
    match version {
        Some((major, _, _)) if major >= 26 => (IconShape::Squircle, IconStyle::Glass),
        Some((major, _, _)) if major >= 11 => (IconShape::Squircle, IconStyle::BigSur),
        Some(_) => (IconShape::Rounded, IconStyle::Flat),
        None => (IconShape::Square, IconStyle::Flat),
    }
}

/// Reads the running macOS product version through NSProcessInfo. Other platforms use the
/// square, flat fallback.
pub fn auto_icon_style() -> (IconShape, IconStyle) {
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::NSProcessInfo;
        let version = NSProcessInfo::processInfo().operatingSystemVersion();
        auto_icon_style_for_os(Some((
            version.majorVersion as i32,
            version.minorVersion as i32,
            version.patchVersion as i32,
        )))
    }
    #[cfg(not(target_os = "macos"))]
    {
        auto_icon_style_for_os(None)
    }
}

/// The style keys a preset sets. Keys set beside the preset win over it. `omarchy` leaves the
/// grid alone: it is on in every built-in, and only an explicit `grid = false` turns it off
/// (David, 2026-11-30).
pub fn preset_style(p: StylePreset) -> StyleDef {
    match p {
        StylePreset::Plain => StyleDef::default(),
        StylePreset::Omarchy => StyleDef {
            radius: Some(0),
            borders: Some(true),
            bezels: Some(false),
            shadows: Some(false),
            mono: Some(true),
            icon_shape: Some(IconShape::Square),
            icon_style: Some(IconStyle::Flat),
            ..StyleDef::default()
        },
    }
}

/// One resolved theme: `0xRRGGBB` colours except `grid` and `shadow`, which are `0xRRGGBBAA`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// What `ui.theme` named (`dark`, `gruvbox` for `omarchy`, a `ui.themes` key, a file stem).
    pub name: &'static str,
    pub dark: bool,
    pub bg: u32,
    pub side: u32,
    pub surface: u32,
    pub raised: u32,
    pub line: u32,
    pub line2: u32,
    pub text: u32,
    pub dim: u32,
    pub faint: u32,
    pub accent: u32,
    pub accent_ink: u32,
    pub accent_soft: u32,
    pub rec: u32,
    pub rec_soft: u32,
    pub rec_line: u32,
    pub on_rec: u32,
    pub pause: u32,
    pub ok: u32,
    pub warn: u32,
    pub warn_soft: u32,
    pub err: u32,
    pub toggle_off: u32,
    pub knob: u32,
    pub you: u32,
    pub remote: [u32; 3],
    pub grid: u32,
    pub shadow: u32,
    pub style: Style,
    pub font_sans: &'static str,
    pub font_mono: &'static str,
}

impl Theme {
    /// The built-in dark theme (`themes/dark.toml`).
    pub fn dark() -> Theme {
        static T: OnceLock<Theme> = OnceLock::new();
        *T.get_or_init(|| builtin("dark"))
    }

    /// The built-in light theme (`themes/light.toml`).
    pub fn light() -> Theme {
        static T: OnceLock<Theme> = OnceLock::new();
        *T.get_or_init(|| builtin("light"))
    }

    /// The family the window's chrome is drawn in: the mono one when `style.mono` is on.
    pub fn chrome_font(&self) -> &'static str {
        if self.style.mono {
            self.font_mono
        } else {
            self.font_sans
        }
    }

    /// `dark` or `light`: the theme's mode.
    pub fn mode(&self) -> &'static str {
        if self.dark {
            "dark"
        } else {
            "light"
        }
    }

    /// A transcript speaker's colour: the mic side (`you`, `room_N`) fixed, `remote_N` cycling the
    /// three remote hues from `remote_1`, OpenOats' `them` the first; anything else takes the dim
    /// text colour.
    pub fn speaker(&self, speaker: &str) -> u32 {
        use crate::speakers::{parse, Id};
        match parse(speaker) {
            Id::You | Id::Room(_) => self.you,
            Id::Them => self.remote[0],
            Id::Remote(n) => self.remote[(n as usize - 1) % self.remote.len()],
            Id::Other => self.dim,
        }
    }

    fn slot(&mut self, token: &str) -> Option<&mut u32> {
        Some(match token {
            "bg" => &mut self.bg,
            "side" => &mut self.side,
            "surface" => &mut self.surface,
            "raised" => &mut self.raised,
            "line" => &mut self.line,
            "line2" => &mut self.line2,
            "text" => &mut self.text,
            "dim" => &mut self.dim,
            "faint" => &mut self.faint,
            "accent" => &mut self.accent,
            "accent_ink" => &mut self.accent_ink,
            "accent_soft" => &mut self.accent_soft,
            "rec" => &mut self.rec,
            "rec_soft" => &mut self.rec_soft,
            "rec_line" => &mut self.rec_line,
            "on_rec" => &mut self.on_rec,
            "pause" => &mut self.pause,
            "ok" => &mut self.ok,
            "warn" => &mut self.warn,
            "warn_soft" => &mut self.warn_soft,
            "err" => &mut self.err,
            "toggle_off" => &mut self.toggle_off,
            "knob" => &mut self.knob,
            "you" => &mut self.you,
            "remote_1" => &mut self.remote[0],
            "remote_2" => &mut self.remote[1],
            "remote_3" => &mut self.remote[2],
            "grid" => &mut self.grid,
            "shadow" => &mut self.shadow,
            _ => return None,
        })
    }

    /// Lay `def` over this theme: its mode, colours, fonts and style keys; unset ones stay.
    fn apply(mut self, name: &str, def: &Def) -> Theme {
        self.name = intern(name);
        if let Some(d) = def.dark {
            self.dark = d;
        }
        // The background first: a translucent token is composited over it.
        let canvas = if self.dark { 0x000000 } else { 0xFFFFFF };
        if let Some(c) = def.colours.get("bg") {
            self.bg = over(*c, canvas);
        }
        let bg = self.bg;
        for (k, c) in &def.colours {
            let keep_alpha = matches!(k.as_str(), "grid" | "shadow");
            if let Some(s) = self.slot(k) {
                *s = if keep_alpha { *c } else { over(*c, bg) };
            }
        }
        if let Some(f) = &def.font_sans {
            self.font_sans = intern(f);
        }
        if let Some(f) = &def.font_mono {
            self.font_mono = intern(f);
        }
        def.style.lay(&mut self.style);
        self
    }

    /// `ui.style`: its preset, then each key not `theme` (radius not -1), win over the theme's
    /// own style.
    fn restyle(mut self, ui: &Ui) -> Theme {
        let s = &ui.style;
        let st = &mut self.style;
        preset_style(s.preset).lay(st);
        if let Ok(r) = u32::try_from(s.radius) {
            st.radius = r;
        }
        if ui.icon.shape == "auto" && s.preset != StylePreset::Omarchy {
            st.icon_shape = auto_icon_style().0;
        } else if ui.icon.shape != "theme" && ui.icon.shape != "auto" {
            if let Some(shape) = IconShape::named(&ui.icon.shape) {
                st.icon_shape = shape;
            }
        }
        if ui.icon.style == "auto" && s.preset != StylePreset::Omarchy {
            st.icon_style = auto_icon_style().1;
        } else if ui.icon.style != "theme" && ui.icon.style != "auto" {
            if let Some(style) = IconStyle::named(&ui.icon.style) {
                st.icon_style = style;
            }
        }
        let pick = |sw: StyleSwitch, cur: bool| match sw {
            StyleSwitch::Theme => cur,
            StyleSwitch::On => true,
            StyleSwitch::Off => false,
        };
        st.borders = pick(s.borders, st.borders);
        st.bezels = pick(s.bezels, st.bezels);
        st.grid = pick(s.grid, st.grid);
        st.shadows = pick(s.shadows, st.shadows);
        st.mono = pick(s.mono, st.mono);
        st.density = match s.density {
            StyleDensity::Theme => st.density,
            StyleDensity::Compact => Density::Compact,
            StyleDensity::Regular => Density::Regular,
            StyleDensity::Comfortable => Density::Comfortable,
        };
        if s.font_size != 14 {
            st.font_size = s.font_size;
        }
        self
    }
}

/// A `&'static str` for a font or theme name; each distinct name is leaked once, so a reload
/// that names the same font again costs nothing.
fn intern(s: &str) -> &'static str {
    static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut set = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(n) = set.get(s) {
        return n;
    }
    let n: &'static str = Box::leak(s.to_string().into_boxed_str());
    set.insert(n);
    n
}

/// `0xRRGGBBAA` composited over the opaque `0xRRGGBB` `under`, as `0xRRGGBB`.
fn over(c: u32, under: u32) -> u32 {
    let a = c & 0xFF;
    let ch = |shift: u32| {
        let top = (c >> (shift + 8)) & 0xFF;
        let low = (under >> shift) & 0xFF;
        (top * a + low * (0xFF - a) + 0x7F) / 0xFF
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// `a` moved `pct` percent of the way to `b` (both `0xRRGGBB`).
fn mix(a: u32, b: u32, pct: u32) -> u32 {
    let ch = |shift: u32| {
        let x = (a >> shift) & 0xFF;
        let y = (b >> shift) & 0xFF;
        (x * (100 - pct) + y * pct + 50) / 100
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// Whether an `0xRRGGBB` colour reads as dark (relative luminance under one half).
fn is_dark(c: u32) -> bool {
    let ch = |shift: u32| (c >> shift) & 0xFF;
    // Rec. 709 weights, scaled to whole numbers.
    ch(16) * 2126 + ch(8) * 7152 + ch(0) * 722 < 128 * 10_000
}

/// `"#RRGGBB"` (opaque) or `"#RRGGBBAA"` as `0xRRGGBBAA`.
pub fn parse_colour(s: &str) -> Option<u32> {
    let hex = s.trim().strip_prefix('#')?;
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some((n << 8) | 0xFF),
        8 => Some(n),
        _ => None,
    }
}

/// One theme definition, parsed: every field optional, unset ones inherit from `base`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Def {
    pub base: Option<String>,
    pub dark: Option<bool>,
    pub colours: BTreeMap<String, u32>,
    pub font_sans: Option<String>,
    pub font_mono: Option<String>,
    pub style: StyleDef,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StyleDef {
    pub preset: Option<StylePreset>,
    pub radius: Option<u32>,
    pub borders: Option<bool>,
    pub bezels: Option<bool>,
    pub grid: Option<bool>,
    pub shadows: Option<bool>,
    pub mono: Option<bool>,
    pub density: Option<Density>,
    pub font_size: Option<u32>,
    pub icon_shape: Option<IconShape>,
    pub icon_style: Option<IconStyle>,
}

impl Def {
    /// Parse a definition tree; unknown keys and malformed values are errors naming the key.
    pub fn from_value(v: &Value) -> Result<Def, String> {
        let m = v
            .as_object()
            .ok_or_else(|| format!("must be a table, got {v}"))?;
        let mut d = Def::default();
        let text = |k: &str, x: &Value| {
            x.as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{k} must be a string, got {x}"))
        };
        for (k, x) in m {
            match k.as_str() {
                "base" => d.base = Some(text(k, x)?),
                "mode" => {
                    d.dark = Some(match text(k, x)?.as_str() {
                        "dark" => true,
                        "light" => false,
                        other => return Err(format!("mode = \"{other}\"; allowed: dark, light")),
                    })
                }
                "font_sans" => d.font_sans = Some(text(k, x)?),
                "font_mono" => d.font_mono = Some(text(k, x)?),
                "style" => d.style = StyleDef::from_value(x)?,
                tok if TOKENS.iter().any(|(t, _)| *t == tok) => {
                    let s = text(k, x)?;
                    let c = parse_colour(&s)
                        .ok_or_else(|| format!("{k} = \"{s}\" is not a #RRGGBB or #RRGGBBAA colour"))?;
                    d.colours.insert(k.clone(), c);
                }
                other => {
                    return Err(format!(
                        "unknown key '{other}'; a theme sets base, mode, font_sans, font_mono, style and the colour tokens ({})",
                        TOKENS.iter().map(|(t, _)| *t).collect::<Vec<_>>().join(", ")
                    ))
                }
            }
        }
        Ok(d)
    }

    /// Parse a theme file's TOML text.
    pub fn from_toml(text: &str) -> Result<Def, String> {
        let tv: toml::Value = toml::from_str(text).map_err(|e| e.to_string())?;
        let jv = serde_json::to_value(tv).map_err(|e| e.to_string())?;
        Def::from_value(&jv)
    }
}

impl StyleDef {
    /// Lay these keys over `st`: the preset's first, then each key set here.
    fn lay(&self, st: &mut Style) {
        if let Some(p) = self.preset {
            preset_style(p).lay(st);
        }
        st.radius = self.radius.unwrap_or(st.radius);
        st.borders = self.borders.unwrap_or(st.borders);
        st.bezels = self.bezels.unwrap_or(st.bezels);
        st.grid = self.grid.unwrap_or(st.grid);
        st.shadows = self.shadows.unwrap_or(st.shadows);
        st.mono = self.mono.unwrap_or(st.mono);
        st.density = self.density.unwrap_or(st.density);
        st.font_size = self.font_size.unwrap_or(st.font_size);
        st.icon_shape = self.icon_shape.unwrap_or(st.icon_shape);
        st.icon_style = self.icon_style.unwrap_or(st.icon_style);
    }

    fn from_value(v: &Value) -> Result<StyleDef, String> {
        let m = v
            .as_object()
            .ok_or_else(|| format!("style must be a table, got {v}"))?;
        let mut s = StyleDef::default();
        let flag = |k: &str, x: &Value| {
            x.as_bool()
                .ok_or_else(|| format!("style.{k} must be true or false, got {x}"))
        };
        for (k, x) in m {
            match k.as_str() {
                "preset" => {
                    s.preset =
                        Some(x.as_str().and_then(StylePreset::named).ok_or_else(|| {
                            format!("style.preset must be none or omarchy, got {x}")
                        })?)
                }
                "radius" => {
                    s.radius = Some(
                        x.as_u64()
                            .and_then(|n| u32::try_from(n).ok())
                            .filter(|n| *n <= radius_max())
                            .ok_or_else(|| {
                                format!(
                                    "style.radius must be a whole number from 0 to {}, got {x}",
                                    radius_max()
                                )
                            })?,
                    )
                }
                "borders" => s.borders = Some(flag(k, x)?),
                "bezels" => s.bezels = Some(flag(k, x)?),
                "grid" => s.grid = Some(flag(k, x)?),
                "shadows" => s.shadows = Some(flag(k, x)?),
                "mono" => s.mono = Some(flag(k, x)?),
                "density" => {
                    s.density = Some(x.as_str().and_then(Density::named).ok_or_else(|| {
                        format!("style.density must be compact, regular or comfortable, got {x}")
                    })?)
                }
                "font_size" => {
                    s.font_size = Some(
                        x.as_u64()
                            .and_then(|n| u32::try_from(n).ok())
                            .filter(|n| (10..=24).contains(n))
                            .ok_or_else(|| {
                                format!(
                                    "style.font_size must be a whole number from 10 to 24, got {x}"
                                )
                            })?,
                    )
                }
                "icon_shape" => {
                    s.icon_shape = Some(
                        IconShape::named(x.as_str().unwrap_or_default()).ok_or_else(|| {
                            format!("style.icon_shape must be square, rounded or squircle, got {x}")
                        })?,
                    )
                }
                "icon_style" => {
                    s.icon_style = Some(
                        IconStyle::named(x.as_str().unwrap_or_default()).ok_or_else(|| {
                            format!("style.icon_style must be flat, bigsur or glass, got {x}")
                        })?,
                    )
                }
                other => {
                    return Err(format!(
                        "unknown style key '{other}'; allowed: {}",
                        STYLE_KEYS.join(", ")
                    ))
                }
            }
        }
        Ok(s)
    }
}

/// The largest corner radius a theme may ask for: the top of `ui.style.radius`'s range.
pub fn radius_max() -> u32 {
    match crate::config::keys::find("ui.style.radius").map(|k| k.kind) {
        Some(crate::config::keys::Kind::Int { max, .. }) => u32::try_from(max).unwrap_or(0),
        _ => 0,
    }
}

fn builtin_def(name: &str) -> Def {
    let text = match name {
        "light" => LIGHT_TOML,
        _ => DARK_TOML,
    };
    Def::from_toml(text).expect("built-in theme parses")
}

/// A built-in theme. The files set every token and style key (a test checks), so the empty
/// starting point never shows.
fn builtin(name: &str) -> Theme {
    let blank = Theme {
        name: "",
        dark: true,
        bg: 0,
        side: 0,
        surface: 0,
        raised: 0,
        line: 0,
        line2: 0,
        text: 0,
        dim: 0,
        faint: 0,
        accent: 0,
        accent_ink: 0,
        accent_soft: 0,
        rec: 0,
        rec_soft: 0,
        rec_line: 0,
        on_rec: 0,
        pause: 0,
        ok: 0,
        warn: 0,
        warn_soft: 0,
        err: 0,
        toggle_off: 0,
        knob: 0,
        you: 0,
        remote: [0; 3],
        grid: 0,
        shadow: 0,
        style: Style {
            radius: 0,
            borders: false,
            bezels: false,
            grid: false,
            shadows: false,
            mono: false,
            density: Density::Regular,
            font_size: 14,
            icon_shape: auto_icon_style().0,
            icon_style: auto_icon_style().1,
        },
        font_sans: "",
        font_mono: "",
    };
    blank.apply(name, &builtin_def(name))
}

/// Whether `ui.theme` names a file rather than a theme: a path separator, a leading `~` or a
/// `.toml` ending.
pub fn is_path(pref: &str) -> bool {
    pref.contains('/') || pref.contains('\\') || pref.starts_with('~') || pref.ends_with(".toml")
}

/// `~/x` against `$HOME`.
fn expand(p: &str, env: &dyn Fn(&str) -> Option<String>) -> PathBuf {
    match (p.strip_prefix("~/"), env("HOME")) {
        (Some(rest), Some(home)) => Path::new(&home).join(rest),
        _ => PathBuf::from(p),
    }
}

fn os_env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

/// Where Omarchy keeps the active theme's `colors.toml`, in the order tried: `explicit`
/// (`ui.omarchy_colors`), then `~/.config/omarchy/current/theme/colors.toml` (the directory
/// `omarchy-theme-set` rebuilds on every switch), then the theme named by
/// `~/.config/omarchy/current/theme.name` under `~/.config/omarchy/themes/` and
/// `$OMARCHY_PATH/themes/` (`~/.local/share/omarchy`). `None` when none exists.
pub fn omarchy_colors(explicit: &str) -> Option<PathBuf> {
    omarchy_colors_in(explicit, &os_env)
}

pub fn omarchy_colors_in(explicit: &str, env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if !explicit.trim().is_empty() {
        let p = expand(explicit.trim(), env);
        return p.is_file().then_some(p);
    }
    omarchy_candidates(env).into_iter().find(|p| p.is_file())
}

/// The files that decide the active Omarchy theme, the ones `omarchy_colors_in` reads first.
fn omarchy_candidates(env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let Some(home) = env("HOME").map(PathBuf::from) else {
        return vec![];
    };
    let config = env("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"))
        .join("omarchy");
    let mut out = vec![config.join("current/theme/colors.toml")];
    let name = std::fs::read_to_string(config.join("current/theme.name")).ok();
    if let Some(name) = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) {
        let share = env("OMARCHY_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share/omarchy"));
        out.push(config.join("themes").join(&name).join("colors.toml"));
        out.push(share.join("themes").join(&name).join("colors.toml"));
    }
    out
}

/// The active Omarchy theme's name: `current/theme.name`, else the folder holding `colors`.
fn omarchy_name(colors: &Path, env: &dyn Fn(&str) -> Option<String>) -> String {
    let from_file = env("HOME").and_then(|home| {
        let config = env("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(&home).join(".config"));
        std::fs::read_to_string(config.join("omarchy/current/theme.name")).ok()
    });
    from_file
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .or_else(|| {
            colors
                .parent()
                .and_then(Path::file_name)
                .map(|n| n.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "omarchy".into())
}

/// Map an Omarchy `colors.toml` onto a theme definition (docs/themes.md has the table). Named
/// keys (`background`, `red`, `bright_red`, ...) win; the terminal palette (`color0`..`color15`)
/// fills in for themes that only have that. Tokens Omarchy has no word
/// for are mixed from the background and foreground.
pub fn from_omarchy(text: &str) -> Result<Def, String> {
    let tv: toml::Value = toml::from_str(text).map_err(|e| e.to_string())?;
    let table = tv.as_table().ok_or("colors.toml must be a table")?;
    let get = |keys: &[&str]| {
        keys.iter().find_map(|k| {
            table
                .get(*k)
                .and_then(toml::Value::as_str)
                .and_then(parse_colour)
                .map(|c| over(c, 0x000000))
        })
    };
    let bg = get(&["background"]).ok_or("colors.toml has no background")?;
    let fg = get(&["foreground"]).ok_or("colors.toml has no foreground")?;
    let dark = match table.get("mode").and_then(toml::Value::as_str) {
        Some("light") => false,
        Some("dark") => true,
        _ => is_dark(bg),
    };
    let red = get(&["red", "color1"]).unwrap_or(mix(bg, 0xFF0000, 70));
    let green = get(&["green", "color2"]).unwrap_or(mix(bg, 0x00FF00, 60));
    let yellow = get(&["yellow", "color3"]).unwrap_or(mix(bg, 0xFFCC00, 70));
    let blue = get(&["blue", "color4"]).unwrap_or(mix(bg, 0x3388FF, 70));
    let magenta = get(&["magenta", "color5"]).unwrap_or(mix(bg, 0xCC66FF, 70));
    let cyan = get(&["cyan", "color6"]).unwrap_or(mix(bg, 0x33CCCC, 70));
    let orange = get(&["orange"]).unwrap_or(yellow);
    let accent = get(&["accent"]).unwrap_or(blue);
    let surface = get(&["lighter_background"]).unwrap_or(mix(bg, fg, 5));
    let mut c = BTreeMap::new();
    let mut put = |k: &str, v: u32| {
        c.insert(k.to_string(), (v << 8) | 0xFF);
    };
    put("bg", bg);
    put(
        "side",
        get(&["darker_background", "dark_background"]).unwrap_or(mix(bg, 0x000000, 20)),
    );
    put("surface", surface);
    put("raised", mix(surface, fg, 7));
    put("line", mix(bg, fg, 16));
    put("line2", mix(bg, fg, 26));
    put("text", fg);
    put("dim", get(&["dark_foreground"]).unwrap_or(mix(fg, bg, 30)));
    put(
        "faint",
        get(&["muted", "color8"]).unwrap_or(mix(fg, bg, 50)),
    );
    put("accent", accent);
    put("accent_ink", bg);
    // A quiet tint of the accent, not Omarchy's `selection`: that is a saturated text-selection
    // colour, and as a row fill it drowns the row's text and the accent bar beside it.
    put("accent_soft", mix(bg, accent, 18));
    put("rec", red);
    put("rec_soft", mix(bg, red, 18));
    put("rec_line", mix(bg, red, 50));
    put("on_rec", get(&["bright_foreground"]).unwrap_or(0xFFFFFF));
    put("pause", yellow);
    put("ok", green);
    put("warn", orange);
    put("warn_soft", mix(bg, orange, 15));
    put("err", get(&["bright_red", "color9"]).unwrap_or(red));
    put("toggle_off", mix(bg, fg, 26));
    put("knob", if dark { fg } else { 0xFFFFFF });
    put("you", blue);
    put("remote_1", orange);
    put("remote_2", cyan);
    put("remote_3", magenta);
    c.insert(
        "grid".into(),
        (accent << 8) | if dark { 0x12 } else { 0x0F },
    );
    Ok(Def {
        base: None,
        dark: Some(dark),
        colours: c,
        ..Def::default()
    })
}

/// A resolved `ui.theme`: the theme, and why it fell back to the built-in when it had to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub theme: Theme,
    pub error: Option<String>,
}

/// The theme `ui` asks for, with the OS in dark mode or not (`system`). A theme that cannot be
/// read (a missing file, no Omarchy theme) falls back to the OS-matching built-in and says why.
pub fn resolve(ui: &Ui, os_dark: bool) -> Resolved {
    resolve_in(ui, os_dark, &os_env)
}

pub fn resolve_in(ui: &Ui, os_dark: bool, env: &dyn Fn(&str) -> Option<String>) -> Resolved {
    let fallback = if os_dark { "dark" } else { "light" };
    let (theme, error) = match load(&ui.theme, ui, os_dark, env, &mut vec![]) {
        Ok(t) => (t, None),
        Err(e) => (builtin_theme(fallback), Some(e)),
    };
    Resolved {
        theme: theme.restyle(ui),
        error,
    }
}

fn builtin_theme(name: &str) -> Theme {
    if name == "light" {
        Theme::light()
    } else {
        Theme::dark()
    }
}

/// Load theme `name` with its base chain; `seen` stops a cycle.
fn load(
    name: &str,
    ui: &Ui,
    os_dark: bool,
    env: &dyn Fn(&str) -> Option<String>,
    seen: &mut Vec<String>,
) -> Result<Theme, String> {
    if seen.iter().any(|s| s == name) {
        seen.push(name.into());
        return Err(format!("theme base cycle: {}", seen.join(" -> ")));
    }
    seen.push(name.into());
    match name {
        "system" => Ok(builtin_theme(if os_dark { "dark" } else { "light" })),
        "dark" | "light" => Ok(builtin_theme(name)),
        "omarchy" => {
            let p = omarchy_colors_in(&ui.omarchy_colors, env).ok_or_else(|| {
                "ui.theme = \"omarchy\": no active Omarchy theme (~/.config/omarchy/current/theme/colors.toml); set ui.omarchy_colors".to_string()
            })?;
            let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            let def = from_omarchy(&text).map_err(|e| format!("{}: {e}", p.display()))?;
            let base = builtin_theme(if def.dark == Some(false) {
                "light"
            } else {
                "dark"
            });
            Ok(base.apply(&omarchy_name(&p, env), &def))
        }
        _ => {
            let (label, def) = match ui.themes.get(name) {
                Some(v) => (
                    name.to_string(),
                    Def::from_value(v).map_err(|e| format!("ui.themes.{name}: {e}"))?,
                ),
                None if is_path(name) => {
                    let p = expand(name, env);
                    let text =
                        std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
                    let def = Def::from_toml(&text).map_err(|e| format!("{}: {e}", p.display()))?;
                    let stem = p
                        .file_stem()
                        .map_or_else(|| name.to_string(), |s| s.to_string_lossy().into_owned());
                    (stem, def)
                }
                None => {
                    return Err(format!(
                        "no theme '{name}' (not built in, not in ui.themes)"
                    ))
                }
            };
            let base_name = def.base.clone().unwrap_or_else(|| match def.dark {
                Some(false) => "light".into(),
                _ => "dark".into(),
            });
            let base = load(&base_name, ui, os_dark, env, seen)?;
            Ok(base.apply(&label, &def))
        }
    }
}

/// The config-time check (`Resolved::typed`): every `ui.themes` entry parses, its base names a
/// known theme with no cycle, and `ui.theme` names a known theme or a file. Files are read at
/// draw time, so a missing one is a fallback with a message there, not a veto here.
pub fn check(ui: &Ui) -> Result<(), String> {
    for (name, v) in &ui.themes {
        if BUILTIN.contains(&name.as_str()) || is_path(name) {
            return Err(format!(
                "ui.themes.{name}: a theme may not be named like a built-in theme or a path"
            ));
        }
        let def = Def::from_value(v).map_err(|e| format!("ui.themes.{name}: {e}"))?;
        let mut seen = vec![name.clone()];
        let mut base = def.base;
        while let Some(b) = base {
            if BUILTIN.contains(&b.as_str()) {
                break;
            }
            if seen.contains(&b) {
                seen.push(b);
                return Err(format!("ui.themes: base cycle {}", seen.join(" -> ")));
            }
            let next = ui.themes.get(&b).ok_or_else(|| {
                format!("ui.themes.{name}: base '{b}' is not a built-in theme or a ui.themes entry")
            })?;
            seen.push(b);
            base = Def::from_value(next).ok().and_then(|d| d.base);
        }
    }
    let t = ui.theme.as_str();
    if BUILTIN.contains(&t) || ui.themes.contains_key(t) || is_path(t) {
        Ok(())
    } else {
        Err(format!(
            "ui.theme = \"{t}\": not one of {} or a ui.themes entry{}, and not a path to a theme .toml",
            BUILTIN.join(", "),
            if ui.themes.is_empty() {
                String::new()
            } else {
                format!(" ({})", ui.themes.keys().cloned().collect::<Vec<_>>().join(", "))
            }
        ))
    }
}

/// The names the theme picker offers: the built-ins, `omarchy` when an Omarchy theme is active
/// (or `omarchy_colors`, `ui.omarchy_colors`, names a file), the `ui.themes` entries (`custom`),
/// and `current` when it is none of those (a theme file).
pub fn choices<'a>(
    current: &str,
    custom: impl IntoIterator<Item = &'a String>,
    omarchy_colors: &str,
) -> Vec<String> {
    let mut out: Vec<String> = ["system", "dark", "light"].map(String::from).to_vec();
    if omarchy_colors_in(omarchy_colors, &os_env).is_some() || current == "omarchy" {
        out.push("omarchy".into());
    }
    out.extend(custom.into_iter().cloned());
    if !out.iter().any(|o| o == current) {
        out.push(current.to_string());
    }
    out
}

/// The files the chosen theme was read from, each with its modification time: when any of these
/// changes the theme is loaded again (the window polls it every `ui.theme_poll`). Empty for a
/// theme that lives in config alone.
pub fn stamp(ui: &Ui) -> Vec<(PathBuf, Option<SystemTime>)> {
    stamp_in(ui, &os_env)
}

pub fn stamp_in(
    ui: &Ui,
    env: &dyn Fn(&str) -> Option<String>,
) -> Vec<(PathBuf, Option<SystemTime>)> {
    let mut files = vec![];
    let mut name = Some(ui.theme.clone());
    let mut hops = 0;
    while let Some(n) = name.take() {
        hops += 1;
        if hops > ui.themes.len() + 1 {
            break;
        }
        match n.as_str() {
            "system" | "dark" | "light" => {}
            "omarchy" => {
                if ui.omarchy_colors.trim().is_empty() {
                    files.extend(omarchy_candidates(env));
                    if let Some(home) = env("HOME") {
                        let config = env("XDG_CONFIG_HOME")
                            .map(PathBuf::from)
                            .unwrap_or_else(|| Path::new(&home).join(".config"));
                        files.push(config.join("omarchy/current/theme.name"));
                    }
                } else {
                    files.push(expand(ui.omarchy_colors.trim(), env));
                }
            }
            other => match ui.themes.get(other) {
                Some(v) => name = Def::from_value(v).ok().and_then(|d| d.base),
                None if is_path(other) => {
                    let p = expand(other, env);
                    name = std::fs::read_to_string(&p)
                        .ok()
                        .and_then(|t| Def::from_toml(&t).ok())
                        .and_then(|d| d.base);
                    files.push(p);
                }
                None => {}
            },
        }
    }
    files
        .into_iter()
        .map(|p| {
            let m = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
            (p, m)
        })
        .collect()
}

/// A definition tree for `config set ui.themes.<name>.<key>`: `"true"` / `"false"` and whole
/// numbers given as CLI text become booleans and numbers for style keys.
pub fn coerce_leaf(rest: &str, value: &Value) -> Value {
    match (rest.strip_prefix("style."), value) {
        (Some(k), Value::String(s)) if k != "density" && k != "preset" => match s.trim() {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            n => n.parse::<u64>().map_or(value.clone(), Value::from),
        },
        _ => value.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::resolve::{resolve as resolve_config, Inputs};
    use serde_json::{json, Map};

    fn table(entries: &[(&str, Value)]) -> BTreeMap<String, Value> {
        entries
            .iter()
            .map(|(k, v)| ((*k).to_string(), v.clone()))
            .collect()
    }

    fn empty() -> Value {
        Value::Object(Map::new())
    }

    fn ui(toml: &str) -> Ui {
        resolve_config(&Inputs {
            pack: None,
            os: "linux",
            arch: "x86_64",
            machine: "default",
            user: Some((toml, crate::config::format::Format::Toml)),
        })
        .unwrap()
        .typed()
        .unwrap()
        .ui
    }

    fn no_env(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn automatic_icon_style_tracks_the_macos_product_version() {
        for (version, expected) in [
            (Some((10, 15, 7)), (IconShape::Rounded, IconStyle::Flat)),
            (Some((11, 0, 0)), (IconShape::Squircle, IconStyle::BigSur)),
            (Some((25, 4, 1)), (IconShape::Squircle, IconStyle::BigSur)),
            (Some((26, 0, 0)), (IconShape::Squircle, IconStyle::Glass)),
            (Some((27, 2, 1)), (IconShape::Squircle, IconStyle::Glass)),
            (None, (IconShape::Square, IconStyle::Flat)),
        ] {
            assert_eq!(auto_icon_style_for_os(version), expected, "{version:?}");
        }
    }

    #[test]
    fn builtins_set_every_token_and_style_key() {
        for name in ["dark", "light"] {
            let def = builtin_def(name);
            for (t, _) in TOKENS {
                assert!(def.colours.contains_key(*t), "{name} lacks {t}");
            }
            let s = def.style;
            assert!(s.radius.is_some() && s.borders.is_some() && s.bezels.is_some());
            assert!(s.grid.is_some() && s.shadows.is_some() && s.density.is_some());
            assert!(s.mono.is_some() && s.font_size.is_some() && s.preset.is_none());
            assert!(def.dark.is_some() && def.font_sans.is_some() && def.font_mono.is_some());
        }
    }

    #[test]
    fn builtins_keep_the_drafting_table_palette() {
        let d = Theme::dark();
        assert!(d.dark);
        assert_eq!((d.bg, d.accent, d.grid), (0x0E1A2B, 0x5C9DF5, 0x5C9DF512));
        assert_eq!(d.remote, [0xF2B866, 0x5ED3B9, 0xC79BFF]);
        assert_eq!(d.font_sans, "IBM Plex Sans");
        assert_eq!(d.style.radius, 10);
        let l = Theme::light();
        assert!(!l.dark);
        assert_eq!((l.bg, l.accent, l.grid), (0xF4F7FB, 0x1E4D8C, 0x1E4D8C0F));
        assert_eq!(l.name, "light");
    }

    #[test]
    fn speakers_get_fixed_and_cycling_hues() {
        let t = Theme::dark();
        assert_eq!(t.speaker("you"), t.you);
        assert_eq!(t.speaker("remote_1"), t.remote[0]);
        assert_eq!(t.speaker("remote_3"), t.remote[2]);
        assert_eq!(t.speaker("remote_4"), t.remote[0], "remote_4+ cycles");
        assert_eq!(t.speaker("remote_0"), t.dim);
        assert_eq!(t.speaker("mic"), t.dim);
        assert_eq!(t.speaker("room_2"), t.you);
    }

    #[test]
    fn colours_parse_with_and_without_alpha() {
        assert_eq!(parse_colour("#0E1A2B"), Some(0x0E1A2BFF));
        assert_eq!(parse_colour("#5C9DF512"), Some(0x5C9DF512));
        assert_eq!(parse_colour("0E1A2B"), None);
        assert_eq!(parse_colour("#0E1A2"), None);
        assert_eq!(parse_colour("#GGGGGG"), None);
        assert_eq!(over(0xFFFFFF80, 0x000000), 0x808080);
        assert_eq!(over(0x123456FF, 0xABCDEF), 0x123456);
    }

    #[test]
    fn system_follows_the_os_and_names_pick_builtins() {
        let u = ui("[ui]\ntheme = \"system\"\n");
        assert_eq!(resolve_in(&u, true, &no_env).theme, Theme::dark());
        assert_eq!(resolve_in(&u, false, &no_env).theme, Theme::light());
        let u = ui("[ui]\ntheme = \"light\"\n");
        assert_eq!(resolve_in(&u, true, &no_env).theme, Theme::light());
    }

    #[test]
    fn a_custom_theme_inherits_its_base_and_overrides_style() {
        let u = ui(concat!(
            "[ui]\ntheme = \"flat\"\n",
            "[ui.themes.flat]\nbase = \"light\"\naccent = \"#FF0000\"\nfont_mono = \"Iosevka\"\n",
            "[ui.themes.flat.style]\nradius = 0\nbezels = false\ngrid = false\nfont_size = 18\n",
        ));
        let r = resolve_in(&u, true, &no_env);
        assert_eq!(r.error, None);
        let t = r.theme;
        assert_eq!(t.name, "flat");
        assert!(!t.dark);
        assert_eq!(t.accent, 0xFF0000);
        assert_eq!(t.bg, Theme::light().bg, "unset tokens inherit");
        assert_eq!(t.font_mono, "Iosevka");
        assert_eq!(t.font_sans, "IBM Plex Sans");
        assert_eq!(
            (t.style.radius, t.style.bezels, t.style.grid),
            (0, false, false)
        );
        assert!(t.style.borders && t.style.shadows);
        assert_eq!(t.style.font_size, 18);
    }

    #[test]
    fn ui_style_wins_over_the_theme() {
        let u = ui(concat!(
            "[ui]\ntheme = \"flat\"\n",
            "[ui.themes.flat.style]\nradius = 0\ngrid = false\n",
            "[ui.style]\nradius = 4\ngrid = \"on\"\nshadows = \"off\"\ndensity = \"compact\"\nfont_size = 20\n",
        ));
        let s = resolve_in(&u, true, &no_env).theme.style;
        assert_eq!(s.radius, 4);
        assert!(s.grid && !s.shadows && s.borders);
        assert_eq!(s.density, Density::Compact);
        assert_eq!(s.font_size, 20);
    }

    #[test]
    fn the_omarchy_preset_is_square_flat_and_mono_and_keeps_the_grid() {
        let s = resolve_in(&ui("[ui.style]\npreset = \"omarchy\"\n"), true, &no_env)
            .theme
            .style;
        assert_eq!(s.radius, 0);
        assert!(s.borders && !s.bezels && !s.shadows && s.mono);
        assert!(s.grid, "the grid stays on");
        let t = resolve_in(&ui("[ui.style]\npreset = \"omarchy\"\n"), true, &no_env).theme;
        assert_eq!(t.chrome_font(), t.font_mono);
        assert_eq!(Theme::dark().chrome_font(), Theme::dark().font_sans);
    }

    #[test]
    fn keys_beside_a_preset_win_and_only_an_explicit_grid_false_drops_the_grid() {
        // In a theme's [style]: the preset, then the keys set beside it.
        let u = ui(concat!(
            "[ui]\ntheme = \"term\"\n",
            "[ui.themes.term.style]\npreset = \"omarchy\"\nradius = 3\ngrid = false\n",
        ));
        let r = resolve_in(&u, true, &no_env);
        assert_eq!(r.error, None);
        let s = r.theme.style;
        assert_eq!(s.radius, 3);
        assert!(!s.grid && !s.bezels && s.mono);
        // ui.style.preset over that theme: still no grid, since the theme said grid = false.
        let u = ui(concat!(
            "[ui]\ntheme = \"term\"\n",
            "[ui.themes.term.style]\ngrid = false\n",
            "[ui.style]\npreset = \"omarchy\"\nmono = \"off\"\n",
        ));
        let s = resolve_in(&u, true, &no_env).theme.style;
        assert!(!s.grid && !s.mono && !s.bezels);
        assert_eq!(s.radius, 0);
    }

    #[test]
    fn a_bad_preset_names_the_key() {
        let err = Def::from_value(&json!({"style": {"preset": "tmux"}})).unwrap_err();
        assert!(err.contains("style.preset"), "{err}");
    }

    #[test]
    fn a_translucent_token_is_composited_over_the_background() {
        let u = ui("[ui]\ntheme = \"t\"\n[ui.themes.t]\nbg = \"#000000\"\nline = \"#FFFFFF80\"\n");
        let t = resolve_in(&u, true, &no_env).theme;
        assert_eq!(t.line, 0x808080);
    }

    #[test]
    fn a_theme_file_is_read_and_a_missing_one_falls_back() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("paper.toml");
        std::fs::write(
            &p,
            "mode = \"light\"\ntext = \"#111111\"\n[style]\nborders = false\n",
        )
        .unwrap();
        let u = ui(&format!("[ui]\ntheme = {:?}\n", p.to_str().unwrap()));
        let r = resolve_in(&u, true, &no_env);
        assert_eq!(r.error, None);
        assert_eq!(r.theme.name, "paper");
        assert!(!r.theme.dark);
        assert_eq!(r.theme.text, 0x111111);
        assert!(!r.theme.style.borders);
        assert_eq!(stamp_in(&u, &no_env).len(), 1);
        std::fs::remove_file(&p).unwrap();
        let r = resolve_in(&u, true, &no_env);
        assert_eq!(r.theme, Theme::dark());
        assert!(r.error.unwrap().contains("paper.toml"));
    }

    fn fixture() -> String {
        std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/omarchy/gruvbox/colors.toml"),
        )
        .unwrap()
    }

    #[test]
    fn omarchy_gruvbox_maps_onto_the_tokens() {
        let d = from_omarchy(&fixture()).unwrap();
        assert_eq!(d.dark, Some(true));
        let t = Theme::dark().apply("gruvbox", &d);
        assert_eq!(t.bg, 0x282828);
        assert_eq!(t.side, 0x141617);
        assert_eq!(t.surface, 0x32302F);
        assert_eq!(t.text, 0xD4BE98);
        assert_eq!(t.dim, 0xA89984);
        assert_eq!(t.faint, 0x928374);
        assert_eq!(t.accent, 0x7DAEA3);
        assert_eq!(t.accent_ink, 0x282828);
        assert_eq!(
            t.accent_soft, 0x37403E,
            "a soft accent tint, not the saturated `selection` orange"
        );
        assert_eq!(t.rec, 0xEA6962);
        assert_eq!(t.err, 0xEF7D77);
        assert_eq!(t.ok, 0xA9B665);
        assert_eq!(t.warn, 0xE78A4E);
        assert_eq!(t.pause, 0xD8A657);
        assert_eq!(t.you, 0x7DAEA3);
        assert_eq!(t.remote, [0xE78A4E, 0x89B482, 0xD3869B]);
        assert_eq!(t.grid, 0x7DAEA312);
        assert_eq!(
            t.font_sans, "IBM Plex Sans",
            "fonts and style stay the base's"
        );
    }

    #[test]
    fn omarchy_terminal_palette_fills_in_and_mode_is_inferred() {
        let text = "accent = \"#7daea3\"\nforeground = \"#3c3836\"\nbackground = \"#fbf1c7\"\ncolor1 = \"#cc241d\"\ncolor2 = \"#98971a\"\nselection_background = \"#d65d0e\"\n";
        let d = from_omarchy(text).unwrap();
        assert_eq!(d.dark, Some(false));
        assert_eq!(d.colours["rec"], 0xCC241DFF);
        assert_eq!(d.colours["ok"], 0x98971AFF);
        assert!(from_omarchy("foreground = \"#ffffff\"\n").is_err());
    }

    #[test]
    fn the_active_omarchy_theme_is_found_and_resolved() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path().to_str().unwrap().to_string();
        let env = move |k: &str| (k == "HOME").then(|| h.clone());
        let u = ui("[ui]\ntheme = \"omarchy\"\n");
        let r = resolve_in(&u, false, &env);
        assert_eq!(r.theme, Theme::light(), "no Omarchy: the OS built-in");
        assert!(r.error.unwrap().contains("Omarchy"));
        // Older layout: only current/theme.name, the theme in ~/.config/omarchy/themes.
        let cfg = home.path().join(".config/omarchy");
        std::fs::create_dir_all(cfg.join("themes/gruvbox")).unwrap();
        std::fs::create_dir_all(cfg.join("current")).unwrap();
        std::fs::write(cfg.join("themes/gruvbox/colors.toml"), fixture()).unwrap();
        std::fs::write(cfg.join("current/theme.name"), "gruvbox\n").unwrap();
        let r = resolve_in(&u, false, &env);
        assert_eq!(r.error, None);
        assert_eq!(r.theme.name, "gruvbox");
        assert_eq!(r.theme.bg, 0x282828);
        // The current layout: current/theme/colors.toml wins.
        std::fs::create_dir_all(cfg.join("current/theme")).unwrap();
        std::fs::write(
            cfg.join("current/theme/colors.toml"),
            "background = \"#ffffff\"\nforeground = \"#000000\"\n",
        )
        .unwrap();
        let r = resolve_in(&u, true, &env);
        assert!(!r.theme.dark);
        assert_eq!(r.theme.bg, 0xFFFFFF);
        let files: Vec<PathBuf> = stamp_in(&u, &env).into_iter().map(|(p, _)| p).collect();
        assert!(files.contains(&cfg.join("current/theme/colors.toml")));
        assert!(files.contains(&cfg.join("current/theme.name")));
    }

    #[test]
    fn check_rejects_unknown_names_bad_tokens_and_cycles() {
        let ok = ui("[ui]\ntheme = \"mine\"\n[ui.themes.mine]\nbase = \"omarchy\"\n");
        assert_eq!(check(&ok), Ok(()));
        let mut u = ok.clone();
        u.theme = "nope".into();
        assert!(check(&u).unwrap_err().contains("nope"));
        u.theme = "~/themes/x.toml".into();
        assert_eq!(check(&u), Ok(()));
        u.themes = table(&[("a", json!({"base": "b"})), ("b", json!({"base": "a"}))]);
        assert!(check(&u).unwrap_err().contains("cycle"));
        u.themes = table(&[("a", json!({"bg": "red"}))]);
        assert!(check(&u).unwrap_err().contains("ui.themes.a: bg"));
        u.themes = table(&[("a", json!({"colour": "#000000"}))]);
        assert!(check(&u).unwrap_err().contains("unknown key 'colour'"));
        u.themes = table(&[("a", json!({"style": {"radius": 99}}))]);
        assert!(check(&u).unwrap_err().contains("radius"));
        u.themes = table(&[("dark", empty())]);
        assert!(check(&u).is_err());
    }

    #[test]
    fn choices_list_builtins_and_custom_themes() {
        let u = ui("[ui]\ntheme = \"mine\"\n[ui.themes.mine]\nbase = \"dark\"\n");
        let c = choices(&u.theme, u.themes.keys(), &u.omarchy_colors);
        assert_eq!(&c[..3], ["system", "dark", "light"]);
        assert!(c.contains(&"mine".to_string()));
    }

    #[test]
    fn cli_text_becomes_typed_style_values() {
        assert_eq!(coerce_leaf("style.radius", &json!("0")), json!(0));
        assert_eq!(coerce_leaf("style.grid", &json!("false")), json!(false));
        assert_eq!(
            coerce_leaf("style.density", &json!("compact")),
            json!("compact")
        );
        assert_eq!(coerce_leaf("accent", &json!("#000000")), json!("#000000"));
    }
}
