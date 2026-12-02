//! The window's theme (dot-4uzgol.126): colours, fonts and style switches from
//! `oats_core::theme` (built-in dark / light, `ui.themes`, a theme file, the active Omarchy theme;
//! docs/themes.md), and the shapes the views draw with. `MainWindow::render` installs the theme
//! for the frame with `set`; every view and helper reads it back with `current`, so a helper needs
//! no context to pick a colour. GPUI renders on one thread, so the theme is a thread-local.
//!
//! Views never write a colour, a corner radius, a border width or a shadow themselves: they ask
//! this module (`Skin`, `radius`, `hairline`) so `ui.style` and the theme decide.
//! `tests/styling.rs` fails on a literal anywhere else in the crate.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

use gpui::{px, rgb, rgba, App, FontWeight, Pixels, Styled, WindowAppearance};
use oats_core::config::typed::Ui;
pub use oats_core::theme::{Density, Style, Theme};

/// The bundled families: what a theme's font falls back to when it is not installed.
pub const SANS: &str = "IBM Plex Sans";
pub const MONO: &str = "IBM Plex Mono";

/// The bundled Plex faces (SIL OFL, `assets/fonts/LICENSE.txt`), registered at launch so the UI
/// does not depend on installed fonts.
const FONTS: &[&[u8]] = &[
    include_bytes!("../../../assets/fonts/IBMPlexSans-Regular.ttf"),
    include_bytes!("../../../assets/fonts/IBMPlexSans-Medium.ttf"),
    include_bytes!("../../../assets/fonts/IBMPlexSans-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/IBMPlexMono-Regular.ttf"),
    include_bytes!("../../../assets/fonts/IBMPlexMono-Medium.ttf"),
    include_bytes!("../../../assets/fonts/IBMPlexMono-SemiBold.ttf"),
];

/// Register the bundled fonts with the text system; a failure leaves the system fallback.
pub fn load_fonts(cx: &App) {
    let fonts = FONTS.iter().map(|f| Cow::Borrowed(*f)).collect();
    if let Err(e) = cx.text_system().add_fonts(fonts) {
        oats_core::elog!("oats-meetings-rs: bundled fonts: {e}");
    }
}

/// Whether the OS appearance is dark (what `ui.theme = "system"` follows).
pub fn os_dark(appearance: WindowAppearance) -> bool {
    match appearance {
        WindowAppearance::Light | WindowAppearance::VibrantLight => false,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => true,
    }
}

thread_local! {
    static FAMILIES: RefCell<Option<BTreeSet<String>>> = const { RefCell::new(None) };
}

/// `family` when the text system has it, else the bundled `fallback`. The family list is read
/// once per thread (installing a font needs a restart to show).
fn installed(family: &'static str, fallback: &'static str, cx: &App) -> &'static str {
    if family == fallback {
        return family;
    }
    FAMILIES.with(|f| {
        let mut f = f.borrow_mut();
        let names =
            f.get_or_insert_with(|| cx.text_system().all_font_names().into_iter().collect());
        if names.contains(family) {
            family
        } else {
            fallback
        }
    })
}

/// The theme `ui` asks for under `appearance`, its fonts checked against the installed families.
/// The second value says why the theme fell back to a built-in, when it did.
pub fn resolve(ui: &Ui, appearance: WindowAppearance, cx: &App) -> (Theme, Option<String>) {
    let r = oats_core::theme::resolve(ui, os_dark(appearance));
    let mut t = r.theme;
    t.font_sans = installed(t.font_sans, SANS, cx);
    t.font_mono = installed(t.font_mono, MONO, cx);
    (t, r.error)
}

thread_local! {
    static CURRENT: Cell<Theme> = Cell::new(Theme::dark());
}

/// Make `t` the theme the views draw with (the top of each window render).
pub fn set(t: Theme) {
    CURRENT.with(|c| c.set(t));
}

/// The theme of the frame being drawn.
pub fn current() -> Theme {
    CURRENT.with(Cell::get)
}

/// The chrome's family in the frame being drawn: the sans, or the mono under `style.mono`.
pub fn sans() -> &'static str {
    current().chrome_font()
}

/// The mono family (clock, timestamps, ids, code).
pub fn mono() -> &'static str {
    current().font_mono
}

/// The weight that emphasises a name inside running text (the Live model name).
pub fn emphasis() -> FontWeight {
    FontWeight::SEMIBOLD
}

/// The base text size for the theme's density.
pub fn text_size(t: &Theme) -> Pixels {
    let density_adjustment = match t.style.density {
        Density::Compact => -1.,
        Density::Regular => 0.,
        Density::Comfortable => 1.,
    };
    px(t.style.font_size as f32 + density_adjustment)
}

/// A list row's vertical padding on the 4px spacing scale: 8, 12 or 16 by density.
pub fn row_pad(t: &Theme) -> Pixels {
    px(match t.style.density {
        Density::Compact => 8.,
        Density::Regular => 12.,
        Density::Comfortable => 16.,
    })
}

/// Secondary text (a row's meta line, a status chip): two points under the base size.
pub fn meta_size(t: &Theme) -> Pixels {
    text_size(t) - px(2.)
}

/// The sidebar wordmark size: 20px at the default 14px base text size.
pub fn wordmark_size(t: &Theme) -> Pixels {
    px(t.style.font_size as f32 * 20. / 14.)
}

/// Corner sizes, each a fixed share of the theme's radius (the card radius, 10 in the built-ins):
/// at the built-in radius they are the design's sizes; `radius = 0` makes every corner square.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Radius {
    /// Dialogs and the record strip (12).
    Dialog,
    /// Cards and panels (10).
    Card,
    /// Menus, banners, big buttons (9).
    Menu,
    /// Transcript rows (8).
    Row,
    /// Buttons, fields, tabs (7).
    Control,
    /// Menu items (6).
    Item,
    /// Checkboxes, calendar events (4).
    Small,
    /// Accent bars and glyphs (2).
    Mark,
    /// Fully round: dots, toggles, meters; square when the radius is 0.
    Pill,
}

/// The corner radius `r` under the theme.
pub fn radius(t: &Theme, r: Radius) -> Pixels {
    let base = t.style.radius as f32;
    let tenths = match r {
        Radius::Dialog => 12.,
        Radius::Card => 10.,
        Radius::Menu => 9.,
        Radius::Row => 8.,
        Radius::Control => 7.,
        Radius::Item => 6.,
        Radius::Small => 4.,
        Radius::Mark => 2.,
        Radius::Pill if base > 0. => return px(9999.),
        Radius::Pill => 0.,
    };
    px(base * tenths / 10.)
}

/// The hairline width: 1px, or none when the theme's borders are off.
pub fn hairline(t: &Theme) -> Pixels {
    px(if t.style.borders { 1. } else { 0. })
}

/// Strokes that mark state rather than frame a box, drawn whatever `borders` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stroke {
    /// The recording edge along the window top (3).
    Edge,
    /// A calendar event's or selection's accent bar (3).
    Bar,
    /// A banner's left bar (4).
    Callout,
    /// A selected radio's ring (4).
    Ring,
    /// An empty radio or checkbox outline (1.5).
    Box,
}

pub fn stroke(s: Stroke) -> Pixels {
    px(match s {
        Stroke::Edge | Stroke::Bar => 3.,
        Stroke::Callout | Stroke::Ring => 4.,
        Stroke::Box => 1.5,
    })
}

/// Theme-aware styling for any GPUI element.
pub trait Skin: Styled + Sized {
    /// Round the corners to `r`.
    fn corners(self, r: Radius) -> Self {
        self.rounded(radius(&current(), r))
    }

    /// Round the right-hand corners to `r` (an accent bar against the left edge).
    fn corners_r(self, r: Radius) -> Self {
        self.rounded_r(radius(&current(), r))
    }

    /// A hairline all round in `colour` (none when borders are off).
    fn outline(self, colour: u32) -> Self {
        self.border(hairline(&current())).border_color(rgb(colour))
    }

    /// A hairline along the bottom edge.
    fn outline_b(self, colour: u32) -> Self {
        self.border_b(hairline(&current()))
            .border_color(rgb(colour))
    }

    /// A hairline along the top edge.
    fn outline_t(self, colour: u32) -> Self {
        self.border_t(hairline(&current()))
            .border_color(rgb(colour))
    }

    /// A hairline along the right edge.
    fn outline_r(self, colour: u32) -> Self {
        self.border_r(hairline(&current()))
            .border_color(rgb(colour))
    }

    /// A state stroke all round.
    fn stroke(self, s: Stroke, colour: u32) -> Self {
        self.border(stroke(s)).border_color(rgb(colour))
    }

    /// A state stroke along the left edge.
    fn stroke_l(self, s: Stroke, colour: u32) -> Self {
        self.border_l(stroke(s)).border_color(rgb(colour))
    }

    /// A state stroke along the top edge, transparent when `colour` is `None` (so the layout
    /// does not move when it shows).
    fn stroke_t(self, s: Stroke, colour: Option<u32>) -> Self {
        let c = colour.map_or_else(gpui::transparent_black, |c| rgb(c).into());
        self.border_t(stroke(s)).border_color(c)
    }

    /// A bezel (a card frame or inset panel): `fill`, a hairline in `line` and `r` corners. With
    /// bezels off the content sits straight on the window: no fill, no outline, no corners.
    fn bezel(self, fill: u32, line: u32, r: Radius) -> Self {
        if current().style.bezels {
            self.bg(rgb(fill)).outline(line).corners(r)
        } else {
            self
        }
    }

    /// The popover drop shadow, when shadows are on.
    fn shade(self) -> Self {
        let t = current();
        if !t.style.shadows {
            return self;
        }
        self.shadow(vec![gpui::BoxShadow {
            color: rgba(t.shadow).into(),
            offset: gpui::point(px(0.), px(12.)),
            blur_radius: px(32.),
            spread_radius: px(0.),
            inset: false,
        }])
    }
}

impl<T: Styled + Sized> Skin for T {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_appearance_picks_dark_or_light() {
        assert!(os_dark(WindowAppearance::Dark));
        assert!(os_dark(WindowAppearance::VibrantDark));
        assert!(!os_dark(WindowAppearance::Light));
        assert!(!os_dark(WindowAppearance::VibrantLight));
    }

    #[test]
    fn radii_scale_with_the_theme_and_zero_is_square() {
        let mut t = Theme::dark();
        assert_eq!(radius(&t, Radius::Card), px(10.));
        assert_eq!(radius(&t, Radius::Control), px(7.));
        assert_eq!(radius(&t, Radius::Pill), px(9999.));
        t.style.radius = 20;
        assert_eq!(radius(&t, Radius::Card), px(20.));
        assert_eq!(radius(&t, Radius::Mark), px(4.));
        t.style.radius = 0;
        for r in [Radius::Dialog, Radius::Card, Radius::Control, Radius::Pill] {
            assert_eq!(radius(&t, r), px(0.), "{r:?}");
        }
    }

    #[test]
    fn hairlines_follow_borders_and_density_sets_the_text_size() {
        let mut t = Theme::light();
        assert_eq!(hairline(&t), px(1.));
        assert_eq!(text_size(&t), px(14.));
        t.style.borders = false;
        t.style.density = Density::Compact;
        assert_eq!(hairline(&t), px(0.));
        assert_eq!(text_size(&t), px(13.));
        t.style.font_size = 18;
        assert_eq!(text_size(&t), px(17.));
    }

    #[test]
    fn the_bundled_fonts_are_truetype() {
        for f in FONTS {
            assert_eq!(&f[..4], &[0, 1, 0, 0], "a TrueType font");
        }
    }
}
