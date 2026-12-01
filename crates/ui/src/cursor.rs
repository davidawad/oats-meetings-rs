//! The sidebar wordmark's cursor (dot-4uzgol.133): the `_` of `oats_` blinks like a terminal
//! cursor, a hard on/off every `ui.cursor_blink_rate`, for `ui.cursor_blink` after the window
//! first shows, then stays solid. `0s` turns the blink off.
//!
//! Like a meter bar (`crate::meters`, dot-4uzgol.97/.103) the underscore is its own view, drawn
//! over a slot the cached chrome leaves for it, so a blink re-renders the underscore alone: never
//! the rail, the chrome or the tab content. It does not blink while the window is occluded or
//! hidden, nor at all when the app asks for reduced motion (`App::reduce_motion`).

use std::time::Duration;

use gpui::{div, prelude::*, rgb, Context, Entity, FontWeight, Window};

use crate::theme;

/// Whether the underscore shows `elapsed` after the window first showed, blinking for `span` at
/// `rate` on, `rate` off (on first). Solid once `span` has passed, and always with a zero `span`
/// or `rate`.
pub fn shown(elapsed: Duration, span: Duration, rate: Duration) -> bool {
    if span.is_zero() || rate.is_zero() || elapsed >= span {
        return true;
    }
    (elapsed.as_nanos() / rate.as_nanos()).is_multiple_of(2)
}

/// How long until the underscore next changes (the next half period, or the end of the blink),
/// `None` once it is solid for good.
pub fn next(elapsed: Duration, span: Duration, rate: Duration) -> Option<Duration> {
    if span.is_zero() || rate.is_zero() || elapsed >= span {
        return None;
    }
    let into = Duration::from_nanos((elapsed.as_nanos() % rate.as_nanos()) as u64);
    Some((rate - into).min(span - elapsed))
}

/// The underscore, as a view that re-renders when the blink flips it (or the window is notified,
/// for a theme change), and nothing else does.
pub struct Cursor {
    /// Whether the underscore shows.
    pub on: bool,
    /// Whether it is still blinking: false once solid for good (or it never blinked).
    pub blinking: bool,
    /// How many times it flipped: `ui-state` reports it.
    pub flips: u64,
    /// How many times it rendered: `ui-state` reports it.
    pub renders: u64,
}

impl Cursor {
    pub fn new<T: 'static>(main: &Entity<T>, cx: &mut Context<Self>) -> Self {
        cx.observe(main, |_, _, cx| cx.notify()).detach();
        Self {
            on: true,
            blinking: false,
            flips: 0,
            renders: 0,
        }
    }

    /// Show or hide the underscore; true (and a repaint of it alone) when that changed it.
    pub fn set(&mut self, on: bool, cx: &mut Context<Self>) -> bool {
        if self.on == on {
            return false;
        }
        self.on = on;
        self.flips += 1;
        cx.notify();
        true
    }
}

impl Render for Cursor {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.renders += 1;
        let t = theme::current();
        // The wordmark's text style: the view is laid out on its own, not inside the rail.
        div()
            .size_full()
            .font_family(theme::sans())
            .text_size(theme::wordmark_size(&t))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(t.accent))
            .when(!self.on, |d| d.invisible())
            .child("_")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn the_underscore_blinks_on_then_off_inside_the_span_and_is_solid_after() {
        let (span, rate) = (MS(3000), MS(530));
        assert!(shown(MS(0), span, rate));
        assert!(shown(MS(529), span, rate));
        assert!(!shown(MS(530), span, rate));
        assert!(!shown(MS(1059), span, rate));
        assert!(shown(MS(1060), span, rate));
        assert!(!shown(MS(2999), span, rate));
        for t in [3000, 3180, 10_000] {
            assert!(shown(MS(t), span, rate), "{t}ms");
        }
        assert_eq!(next(MS(0), span, rate), Some(MS(530)));
        assert_eq!(next(MS(600), span, rate), Some(MS(460)));
        // The last half period ends with the span, not after it.
        assert_eq!(next(MS(2650), span, rate), Some(MS(350)));
        assert_eq!(next(MS(3000), span, rate), None);
    }

    #[test]
    fn a_zero_span_never_blinks() {
        for t in [0, 530, 1000] {
            assert!(shown(MS(t), Duration::ZERO, MS(530)));
        }
        assert_eq!(next(MS(0), Duration::ZERO, MS(530)), None);
    }
}
