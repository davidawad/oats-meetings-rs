//! Settings tab: every `ui = true` config key (`crate::settings`), in the design's sections. Each
//! row is a label and the key's doc on the left and its control on the right: a toggle for a bool,
//! a type-to-filter combobox (`crate::combo`) for an enum, a capture device or the time zone, a
//! text box (opened on click, Enter saves) for strings, numbers and
//! durations, and for a keyboard shortcut its keys with Rebind (press a key), Reset and Clear
//! (`views::shortcuts`). Every change goes through `config-set`, the call `ctl config-set` makes.
//!
//! A search bar is pinned above the rows (dot-4uzgol.90). The `search` shortcut (`/`) focuses it
//! while nothing is being typed in; it filters live by label, key path, doc and current value,
//! highlights what matched and hides empty sections. Esc clears it, a second Esc leaves it; Enter
//! leaves it with the filter applied and jumps to the first match.
//!
//! `focus_row` opens one row from elsewhere (the status line's device links, dot-4uzgol.127): it
//! clears the search, marks the row, opens its editor and scrolls the rows so it is at the top.

use gpui::{
    anchored, canvas, deferred, div, point, prelude::*, px, rgb, AnyElement, Bounds, Context,
    FontWeight, HighlightStyle, Image, ImageFormat, Pixels, ScrollHandle, SharedString, StyledText,
    Window,
};
use serde_json::json;

use crate::combo;
use crate::kit::{self, Icon, Kind, Size};
use crate::model;
use crate::settings::{self, Group, Row, Widget};
use crate::state::{State, Tab};
use crate::theme::{self, Skin};
use crate::view::{edit_text, MainWindow};

/// The search bar's `Edit` path.
pub(crate) const SEARCH: &str = "settings:search";

/// Settings-tab state the rest of the window does not need.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Ui {
    /// The applied search; while the search bar is open its buffer filters live instead.
    pub query: String,
    /// The row Enter jumped to (the first match), marked until the query changes.
    pub target: Option<&'static str>,
    /// Enter asked for the rows to scroll back to the first match.
    pub jump: bool,
    /// `focus_row` asked for the rows to scroll `target` to the top, once it is laid out.
    pub reveal: bool,
    /// True when `target` was chosen by keyboard navigation and should show the accent focus ring.
    pub keyboard_target: bool,
}

/// The search text in effect: the open search bar, else the applied query.
pub fn query(st: &State) -> &str {
    match &st.edit {
        Some(e) if e.path == SEARCH => &e.buf,
        _ => &st.settings_ui.query,
    }
}

/// The sections and rows the search leaves.
pub fn visible(st: &State) -> Vec<Group> {
    settings::filter(&st.settings, query(st))
}

/// Open the search bar on the applied query (the `search` shortcut, a click on the bar).
pub fn begin_search(st: &mut State) {
    let q = st.settings_ui.query.clone();
    st.begin_edit(SEARCH, &q);
    st.settings_ui.target = None;
}

/// Enter in the search bar: apply the filter, close the bar and jump to the first match.
pub fn commit(st: &mut State) {
    let Some(e) = st.edit.take() else { return };
    st.settings_ui.query = e.buf.trim().to_string();
    st.settings_ui.target = visible(st)
        .first()
        .and_then(|g| g.rows.first())
        .map(|r| r.path);
    st.settings_ui.jump = true;
}

/// Esc in the search bar: clear what was typed, and leave the bar once it is empty. True when it
/// cleared (the bar stays open).
pub fn escape(st: &mut State) -> bool {
    match st.edit.as_mut().filter(|e| e.path == SEARCH) {
        Some(e) if !e.buf.is_empty() => {
            e.buf.clear();
            e.all = false;
            true
        }
        _ => false,
    }
}

/// Clear the applied search (Esc with the bar closed, the clear chip).
pub fn clear(st: &mut State) {
    if st.edit.as_ref().is_some_and(|e| e.path == SEARCH) {
        st.edit = None;
    }
    st.settings_ui = Ui::default();
}

/// Open the Settings tab on one row (`path`): the search cleared so the row shows, the row marked,
/// its combobox or editor open (a device row lists the devices to pick from) and, on the next frame, scrolled
/// to the top of the rows. The status line's device links, their shortcuts and `ctl ui-invoke
/// settings.focus` all come here.
pub(crate) fn focus_row(w: &mut MainWindow, path: &'static str, cx: &mut Context<MainWindow>) {
    if w.state.tab != Tab::Settings {
        w.switch_tab(Tab::Settings, cx);
    }
    clear(&mut w.state);
    // A combobox opens its dropdown and a text box its editor; a toggle is only marked.
    let row = w
        .state
        .settings
        .iter()
        .flat_map(|g| &g.rows)
        .find(|r| r.path == path)
        .cloned();
    match row {
        Some(r) if combo::is_combo(&r) => {
            let current = settings::value_text(&r.widget);
            combo::open(&mut w.state, path, &current);
            w.reveal_combo();
        }
        Some(Row {
            widget: Widget::Text(t) | Widget::Duration { text: t, .. },
            ..
        }) => w.state.begin_edit(path, &t),
        Some(Row {
            widget: Widget::Number { value, .. },
            ..
        }) => w.state.begin_edit(path, &value.to_string()),
        _ => {}
    }
    w.state.settings_ui.target = Some(path);
    w.state.settings_ui.keyboard_target = false;
    w.state.settings_ui.reveal = true;
    cx.notify();
}

/// Move the keyboard focus through the currently visible Settings rows.
pub(crate) fn step_focus(st: &mut State, next: bool, page: bool) -> bool {
    let rows: Vec<&'static str> = visible(st)
        .into_iter()
        .flat_map(|group| group.rows.into_iter().map(|row| row.path))
        .collect();
    if rows.is_empty() {
        return false;
    }
    let at = st
        .settings_ui
        .target
        .and_then(|path| rows.iter().position(|row| *row == path));
    let movement = if page { 8 } else { 1 };
    let index = match at {
        None if next => 0,
        None => rows.len() - 1,
        Some(index) if next => index.saturating_add(movement).min(rows.len() - 1),
        Some(index) => index.saturating_sub(movement),
    };
    st.settings_ui.target = Some(rows[index]);
    st.settings_ui.keyboard_target = true;
    st.settings_ui.reveal = true;
    true
}

/// Move focus to the first or last row visible under the current Settings filter.
pub(crate) fn edge_focus(st: &mut State, last: bool) -> bool {
    let rows: Vec<&'static str> = visible(st)
        .into_iter()
        .flat_map(|group| group.rows.into_iter().map(|row| row.path))
        .collect();
    let Some(path) = (if last { rows.last() } else { rows.first() }) else {
        return false;
    };
    st.settings_ui.target = Some(*path);
    st.settings_ui.keyboard_target = true;
    st.settings_ui.reveal = true;
    true
}

/// Activate the currently focused Settings row, opening its editor or toggling its value.
pub(crate) fn activate(w: &mut MainWindow, cx: &mut Context<MainWindow>) -> bool {
    let Some(path) = w.state.settings_ui.target else {
        return false;
    };
    let row = w
        .state
        .settings
        .iter()
        .flat_map(|group| &group.rows)
        .find(|row| row.path == path)
        .cloned();
    let Some(row) = row else { return false };
    match row.widget {
        Widget::Toggle(value) => set(w, path, json!(!value)),
        Widget::Choice { current, .. } => {
            combo::open(&mut w.state, path, &current);
            w.reveal_combo();
        }
        Widget::Text(current) if combo::is_combo(&row) => {
            combo::open(&mut w.state, path, &current);
            w.reveal_combo();
        }
        Widget::Text(value) => w.state.begin_edit(path, &value),
        Widget::Number { value, .. } => w.state.begin_edit(path, &value.to_string()),
        Widget::Duration { text, .. } => w.state.begin_edit(path, &text),
        Widget::Keys(_) => {
            let Some(binding) = path.strip_prefix("ui.keys.").and_then(model::binding) else {
                return false;
            };
            w.listen(binding.command, cx);
        }
        Widget::Info { .. } => return false,
    }
    cx.notify();
    true
}

/// Scroll the rows so `row` (laid out at the current offset) is at the top, as far as they go.
fn reveal(scroll: &ScrollHandle, row: Bounds<Pixels>) {
    let (view, at, max) = (scroll.bounds(), scroll.offset(), scroll.max_offset());
    let y = (at.y + view.top() - row.top()).clamp(-max.y, px(0.));
    scroll.set_offset(point(at.x, y));
}

/// `text` with the search's matches highlighted.
fn marked(text: impl Into<SharedString>, q: &str) -> StyledText {
    let t = theme::current();
    let text: SharedString = text.into();
    let style = HighlightStyle {
        background_color: Some(rgb(t.accent_soft).into()),
        color: Some(rgb(t.text).into()),
        ..HighlightStyle::default()
    };
    let ranges = settings::highlights(&text, q);
    StyledText::new(text).with_highlights(ranges.into_iter().map(|r| (r, style)))
}

fn set(this: &mut MainWindow, path: &str, value: serde_json::Value) {
    this.state.act(
        &this.engine,
        "config-set",
        json!({"key": path, "value": value}),
    );
}

/// A combobox row (`crate::combo`): the field shows the current value, a click opens it with an
/// empty filter, and the dropdown below lists the options as filtered, the highlighted one marked.
fn combo(
    w: &MainWindow,
    path: &'static str,
    current: &str,
    cx: &mut Context<MainWindow>,
) -> AnyElement {
    let t = theme::current();
    let open = combo::open_combo(&w.state).is_some_and(|c| c.path == path);
    let shown = combo::shown_value(&w.state, path, current);
    let text = match w.state.edit.as_ref().filter(|_| open) {
        Some(e) if !e.buf.is_empty() => edit_text(e).into_any_element(),
        Some(_) => div()
            .flex()
            .child("|")
            .child(div().text_color(rgb(t.faint)).child(shown))
            .into_any_element(),
        None if current.is_empty() => div()
            .text_color(rgb(t.faint))
            .child(shown)
            .into_any_element(),
        None => div().child(shown).into_any_element(),
    };
    let seed = current.to_string();
    let field = kit::field(format!("set-{path}"), open)
        .debug_selector(move || format!("combo-{path}"))
        .w(px(240.))
        .flex_none()
        .text_size(px(13.))
        .cursor_pointer()
        .child(div().flex_1().min_w_0().overflow_hidden().child(text))
        .child(kit::icon(Icon::Chevron, t.dim).size(px(12.)))
        .on_click(cx.listener(move |this, _, window, cx| {
            if combo::open_combo(&this.state).is_some_and(|c| c.path == path) {
                combo::close(&mut this.state);
            } else {
                combo::open(&mut this.state, path, &seed);
                this.reveal_combo();
                if let Some(f) = &this.focus {
                    f.focus(window, cx);
                }
            }
            cx.notify();
        }));
    let mut out = div().relative().flex_none().child(field);
    if open {
        let at = combo::open_combo(&w.state).map_or(0, |c| c.at);
        let opts = combo::visible(&w.state);
        let empty = opts.is_empty().then(|| {
            div()
                .px(px(10.))
                .py(px(7.))
                .text_size(px(12.))
                .text_color(rgb(t.dim))
                .child(if path.ends_with(".device") || path == "ui.tz" {
                    "No match: Enter uses what you typed"
                } else {
                    "No match"
                })
        });
        let items = opts.into_iter().enumerate().map(|(i, o)| {
            let value = o.value.clone();
            kit::combo_item(format!("set-{path}-{i}"), &o, o.value == current, i == at).on_click(
                cx.listener(move |this, _, _, cx| {
                    combo::pick(&mut this.state, &this.engine, &value);
                    cx.notify();
                }),
            )
        });
        out = out.child(
            div().absolute().top(px(34.)).left_0().child(deferred(
                anchored().child(
                    kit::menu()
                        .id(SharedString::from(format!("menu-{path}")))
                        .w(px(320.))
                        .max_h(px(300.))
                        .overflow_y_scroll()
                        .track_scroll(&w.combo_scroll)
                        .children(empty)
                        .children(items),
                ),
            )),
        );
    }
    out.into_any_element()
}

impl MainWindow {
    /// Scroll the open combobox's list to its highlighted option.
    pub(crate) fn reveal_combo(&self) {
        if let Some(c) = combo::open_combo(&self.state) {
            self.combo_scroll.scroll_to_item(c.at);
        }
    }
}

fn open_edit(
    this: &mut MainWindow,
    path: &'static str,
    seed: &str,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) {
    this.state.begin_edit(path, seed);
    if let Some(f) = &this.focus {
        f.focus(window, cx);
    }
    cx.notify();
}

fn setting_row(w: &MainWindow, row: &Row, last: bool, cx: &mut Context<MainWindow>) -> AnyElement {
    let t = theme::current();
    let path = row.path;
    let q = query(&w.state);
    let target = w.state.settings_ui.target == Some(path);
    let editing = w
        .state
        .edit
        .as_ref()
        .filter(|e| e.path == path && !combo::is_combo(row));
    let control = match &row.widget {
        Widget::Toggle(on) => {
            let next = !*on;
            kit::toggle(format!("set-{path}"), *on)
                .on_click(cx.listener(move |this, _, _, cx| {
                    set(this, path, json!(next));
                    cx.notify();
                }))
                .into_any_element()
        }
        Widget::Choice { current, .. } => combo(w, path, current, cx),
        Widget::Text(current) if combo::is_combo(row) => combo(w, path, current, cx),
        Widget::Keys(keys) => match path.strip_prefix("ui.keys.").and_then(model::binding) {
            Some(b) => crate::views::shortcuts::control(w, b.command, keys, cx),
            None => div().into_any_element(),
        },
        Widget::Info { value, copy } => {
            let shown = div()
                .max_w(px(420.))
                .text_size(px(12.))
                .child(value.clone());
            let mut row = div().flex().items_center().gap(px(8.)).child(shown);
            if let Some(snippet) = copy.clone() {
                row = row.child(
                    kit::button("api-info-copy", "Copy", Kind::Secondary, Size::Sm, true).on_click(
                        cx.listener(move |_, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(snippet.clone()));
                        }),
                    ),
                );
            }
            row.into_any_element()
        }
        Widget::Text(_) | Widget::Number { .. } | Widget::Duration { .. } => {
            let seed = match &row.widget {
                Widget::Text(t) => t.clone(),
                Widget::Number { value, .. } => value.to_string(),
                Widget::Duration { text, .. } => text.clone(),
                Widget::Toggle(_)
                | Widget::Choice { .. }
                | Widget::Keys(_)
                | Widget::Info { .. } => String::new(),
            };
            let value = match editing {
                Some(e) => edit_text(e).into_any_element(),
                None if seed.is_empty() => div()
                    .text_color(rgb(t.faint))
                    .child("(default)")
                    .into_any_element(),
                None => div().child(seed.clone()).into_any_element(),
            };
            let mut f = kit::field(format!("set-{path}"), editing.is_some())
                .w(px(240.))
                .flex_none()
                .text_size(px(13.))
                .child(value);
            if editing.is_none() {
                f =
                    f.on_click(cx.listener(move |this, _, window, cx| {
                        open_edit(this, path, &seed, window, cx)
                    }));
            }
            f.into_any_element()
        }
    };
    let mut right = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .child(control);
    if editing.is_some() {
        right = right
            .child(
                kit::button("chip-save", "Save", Kind::Primary, Size::Sm, true).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.state.commit_edit(&this.engine);
                        cx.notify();
                    }),
                ),
            )
            .child(
                kit::button("chip-cancel", "Cancel", Kind::Secondary, Size::Sm, true).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.state.cancel_edit();
                        cx.notify();
                    }),
                ),
            );
    }
    let mut left = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(px(2.))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(8.))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child(marked(row.label.clone(), q)),
                )
                .child(
                    div()
                        .font_family(theme::mono())
                        .text_size(px(11.))
                        .text_color(rgb(t.faint))
                        .child(marked(path, q)),
                ),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(t.dim))
                .whitespace_normal()
                .child(marked(row.doc.clone(), q)),
        );
    let refused = w
        .keys
        .note
        .as_ref()
        .filter(|(c, _)| path.strip_prefix("ui.keys.") == Some(*c))
        .map(|(_, why)| why);
    let error = w
        .state
        .edit
        .as_ref()
        .filter(|e| e.path == path)
        .and_then(|e| e.error.as_ref());
    if let Some(err) = error.or(refused) {
        left = left.child(
            div()
                .text_size(px(12.))
                .text_color(rgb(t.err))
                .child(err.clone()),
        );
    }
    div()
        .id(SharedString::from(format!("row-{path}")))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(20.))
        .min_h(px(52.))
        .px(px(16.))
        .py(px(8.))
        .when(!last, |d| d.outline_b(t.line))
        .when(target, |d| d.bg(rgb(t.accent_soft)))
        .when(target && w.state.settings_ui.keyboard_target, |d| {
            d.outline(t.accent)
        })
        .debug_selector(move || format!("row-{path}"))
        .when(target && w.state.settings_ui.reveal, |d| {
            d.relative().child(reveal_probe(w, cx))
        })
        .child(left)
        .child(right)
        .into_any_element()
}

thread_local! {
    static PREVIEW_PNG: std::cell::RefCell<Option<(theme::Theme, String, Vec<u8>)>> = const { std::cell::RefCell::new(None) };
}

/// Same renderer and icon source used by the dock and window icon. The current theme carries the
/// resolved shape, finish, font and colours, so a config reload naturally produces a new image.
fn preview_png(w: &MainWindow) -> Result<Vec<u8>, String> {
    let source = w.engine.snapshot().config.ui.icon.source.clone();
    let mut preview_theme = w.theme;
    if let Some(size) = w
        .state
        .edit
        .as_ref()
        .filter(|edit| edit.path == "ui.style.font_size")
        .and_then(|edit| edit.buf.trim().parse::<u32>().ok())
    {
        preview_theme.style.font_size = size;
    }
    PREVIEW_PNG.with(|cache| {
        if let Some((cached_theme, cached_source, png)) = cache.borrow().as_ref() {
            if *cached_theme == preview_theme && *cached_source == source {
                return Ok(png.clone());
            }
        }
        let png = crate::icon_render::png_for(&source, preview_theme)?;
        *cache.borrow_mut() = Some((preview_theme, source, png.clone()));
        Ok(png)
    })
}

/// The interactive icon preview and the shape/finish combinations next to Appearance settings.
fn appearance_preview(w: &MainWindow, cx: &mut Context<MainWindow>) -> AnyElement {
    use oats_core::theme::{IconShape, IconStyle};

    let t = theme::current();
    let png = preview_png(w).ok();
    let image = png.map(|bytes| {
        gpui::img(std::sync::Arc::new(Image::from_bytes(
            ImageFormat::Png,
            bytes,
        )))
        .size(px(128.))
    });
    let choices = ["square", "rounded", "squircle"];
    let finishes = ["flat", "bigsur", "glass"];
    let current_shape = match t.style.icon_shape {
        IconShape::Square => "square",
        IconShape::Rounded => "rounded",
        IconShape::Squircle => "squircle",
    };
    let current_finish = match t.style.icon_style {
        IconStyle::Flat => "flat",
        IconStyle::BigSur => "bigsur",
        IconStyle::Glass => "glass",
    };
    let mut combos = Vec::new();
    for shape_name in choices {
        for finish_name in finishes {
            let selected = shape_name == current_shape && finish_name == current_finish;
            let shape_value = shape_name.to_string();
            let finish_value = finish_name.to_string();
            combos.push(
                div()
                    .id(SharedString::from(format!(
                        "icon-preview-{shape_name}-{finish_name}"
                    )))
                    .debug_selector(move || format!("icon-preview-{shape_name}-{finish_name}"))
                    .px(px(9.))
                    .py(px(6.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(if selected { t.accent } else { t.line }))
                    .bg(rgb(if selected { t.accent_soft } else { t.surface }))
                    .text_size(px(11.))
                    .cursor_pointer()
                    .child(format!("{shape_name} · {finish_name}"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        set(this, "ui.icon.shape", json!(shape_value));
                        set(this, "ui.icon.style", json!(finish_value));
                        cx.notify();
                    })),
            );
        }
    }
    div()
        .id("appearance-icon-preview")
        .flex()
        .flex_col()
        .gap(px(10.))
        .mb(px(12.))
        .p(px(14.))
        .rounded(px(8.))
        .bg(rgb(t.surface))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(16.))
                .when_some(image, |row, image| row.child(image))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .text_color(rgb(t.text))
                        .child("Icon preview")
                        .child(div().text_size(px(12.)).text_color(rgb(t.dim)).child(
                            "Updates with the selected theme, shape, finish and font size.",
                        )),
                ),
        )
        .child(div().flex().flex_wrap().gap(px(6.)).children(combos))
        .into_any_element()
}

/// An empty layer over the row `focus_row` opened: once the row is laid out it scrolls the rows
/// to it (after the frame, so the scroll is in place for the next one) and redraws.
fn reveal_probe(w: &MainWindow, cx: &mut Context<MainWindow>) -> impl IntoElement {
    let main = cx.entity().downgrade();
    let scroll = w.settings_scroll.clone();
    canvas(
        move |row, window, cx| {
            window.defer(cx, move |_, cx| {
                main.update(cx, |m, cx| {
                    if std::mem::take(&mut m.state.settings_ui.reveal) {
                        reveal(&scroll, row);
                        cx.notify();
                    }
                })
                .ok();
            });
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

/// The search bar: the open buffer with a caret, else the applied query (or a hint), with the
/// match count and a clear chip while a query is in effect.
fn search_bar(w: &MainWindow, shown: usize, cx: &mut Context<MainWindow>) -> AnyElement {
    let t = theme::current();
    let q = query(&w.state).to_string();
    let editing = w.state.edit.as_ref().filter(|e| e.path == SEARCH);
    let keys = crate::shortcuts::shown(w.keymap().keys("search"));
    let text = match editing {
        Some(e) => edit_text(e).into_any_element(),
        None if q.is_empty() => div()
            .text_color(rgb(t.faint))
            .child(format!(
                "Search settings by name, key, description or value ({keys})"
            ))
            .into_any_element(),
        None => div().child(q.clone()).into_any_element(),
    };
    let field = kit::field("settings-search", editing.is_some())
        .debug_selector(|| "settings-search".into())
        .flex_1()
        .child(kit::icon(Icon::Search, t.dim).size(px(14.)))
        .child(text)
        .on_click(cx.listener(|this, _, window, cx| {
            if !this.state.edit.as_ref().is_some_and(|e| e.path == SEARCH) {
                begin_search(&mut this.state);
            }
            if let Some(f) = &this.focus {
                f.focus(window, cx);
            }
            cx.notify();
        }));
    let total: usize = w.state.settings.iter().map(|g| g.rows.len()).sum();
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .max_w(px(820.))
        .mx(px(28.))
        .mb(px(14.))
        .child(field)
        .when(!q.trim().is_empty(), |d| {
            d.child(
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(rgb(t.dim))
                    .child(format!("{shown} of {total}")),
            )
            .child(
                kit::button(
                    "settings-search-clear",
                    "Clear",
                    Kind::Secondary,
                    Size::Sm,
                    true,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    clear(&mut this.state);
                    cx.notify();
                })),
            )
        })
        .into_any_element()
}

pub fn render(w: &MainWindow, cx: &mut Context<MainWindow>) -> AnyElement {
    let t = theme::current();
    let saved = w.state.status.starts_with("Saved");
    let head = kit::head("Settings")
        .child(div().flex_1())
        .when(saved, |h| {
            h.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(t.ok))
                    .child("Saved"),
            )
        });
    let groups = visible(&w.state);
    let shown: usize = groups.iter().map(|g| g.rows.len()).sum();
    let mut col = div()
        .id("settings")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(&w.settings_scroll)
        .px(px(28.))
        .pb(px(22.));
    if groups.is_empty() {
        col = col.child(kit::empty(
            "No settings match",
            "Try fewer words, or press Esc to clear the search.",
        ));
    }
    for g in &groups {
        let n = g.rows.len();
        col = col.child(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .max_w(px(820.))
                .mb(px(22.))
                .child(kit::section(g.name.clone()).text_color(rgb(t.dim)).pt_0())
                .child(
                    kit::panel().children(
                        g.rows
                            .iter()
                            .enumerate()
                            .map(|(i, r)| setting_row(w, r, i + 1 == n, cx)),
                    ),
                ),
        );
        if g.name == "Appearance" {
            col = col.child(appearance_preview(w, cx));
        }
        if g.name == "Calendar" {
            col = col.child(super::calendar_sources::panel(w, cx));
        }
        if g.name == "Hooks" {
            col = col.child(super::hooks::panel(w, cx));
        }
    }
    div()
        .flex()
        .flex_col()
        .size_full()
        .child(head)
        .child(search_bar(w, shown, cx))
        .child(col.child(about(cx)))
        .into_any_element()
}

/// Where the About line's licence links: the GPL's own page.
const GPL_URL: &str = "https://www.gnu.org/licenses/gpl-3.0.html";

/// The About line at the foot of the rows (dot-4uzgol.133): the licence, linked to the GPL's
/// page, who made it, and the version, in the theme's dim text.
fn about(cx: &mut Context<MainWindow>) -> impl IntoElement {
    let t = theme::current();
    div()
        .id("settings-about")
        .debug_selector(|| "settings-about".into())
        .flex()
        .flex_none()
        .flex_wrap()
        .items_baseline()
        .gap(px(6.))
        .max_w(px(820.))
        .text_size(px(12.))
        .text_color(rgb(t.dim))
        .child("Copyright ©")
        .child(
            div()
                .id("settings-about-license")
                .cursor_pointer()
                .hover(move |s| s.text_color(rgb(t.text)).underline())
                .child("GPL-3.0 (or later)")
                .on_click(cx.listener(|_, _, _, cx| cx.open_url(GPL_URL))),
        )
        .child("·")
        .child("open source software made by David Awad")
        .child(
            kit::mono(concat!("v", env!("CARGO_PKG_VERSION")))
                .ml_auto()
                .text_color(rgb(t.faint)),
        )
}

/// Before a frame: Enter's jump scrolls the rows back to the top, where the first match now is.
pub(crate) fn prepare(w: &mut MainWindow) {
    super::hooks::prepare(&mut w.state, &w.engine);
    if std::mem::take(&mut w.state.settings_ui.jump) {
        w.settings_scroll.set_offset(point(px(0.), px(0.)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Tab;
    use crate::testutil;
    use gpui::TestAppContext;
    use serde_json::Value;

    #[test]
    fn settings_render_with_a_menu_open_and_an_editor_open_and_write_through_config_set() {
        let (engine, _d) = testutil::engine(&[]);
        let mut cx = TestAppContext::single();
        let (view, cx) = cx.add_window_view(|_, _| MainWindow::new(engine.clone()));
        view.update(cx, |v, cx| {
            v.state.tab = Tab::Settings;
            combo::open(&mut v.state, "ui.theme", "system");
            cx.notify();
        });
        cx.run_until_parked();
        view.update(cx, |v, cx| {
            combo::close(&mut v.state);
            set(v, "ui.theme", json!("light"));
            v.state.begin_edit("audio.mic.device", "");
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(engine.snapshot().config.ui.theme, "light");
        view.read_with(cx, |v, _| {
            assert_eq!(
                v.theme,
                crate::theme::Theme::light(),
                "the next frame repaints light"
            );
            assert!(v.state.settings.iter().any(|g| g.name == "Appearance"));
        });
    }

    #[test]
    fn changing_icon_finish_in_settings_rerenders_preview_and_writes_config() {
        let (engine, _d) = testutil::engine(&[]);
        let mut cx = TestAppContext::single();
        let (view, cx) = window(&engine, &mut cx);
        view.update(cx, |v, cx| {
            v.state.tab = Tab::Settings;
            cx.notify();
        });
        cx.run_until_parked();
        let before = view.read_with(cx, |v, _| preview_png(v).unwrap());

        // Pick through the Settings combobox, which writes through config-set.
        view.update(cx, |v, cx| {
            combo::open(&mut v.state, "ui.icon.style", "auto");
            combo::pick(&mut v.state, &v.engine, "glass");
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(engine.snapshot().config.ui.icon.style, "glass");
        let after = view.read_with(cx, |v, _| preview_png(v).unwrap());
        let before = image::load_from_memory(&before).unwrap().to_rgba8();
        let after = image::load_from_memory(&after).unwrap().to_rgba8();
        let changed = before
            .pixels()
            .zip(after.pixels())
            .filter(|(before, after)| before != after)
            .count();
        assert!(
            changed > 0,
            "the rendered preview pixels change with finish"
        );
        assert_eq!(engine.snapshot().config.ui.icon.style, "glass");
    }

    /// dot-4uzgol.133: the About line sits at the foot of the Settings rows, under the last
    /// section, filtered or not.
    #[test]
    fn the_about_line_is_at_the_foot_of_the_settings_rows() {
        let (engine, _d) = testutil::engine(&[]);
        let mut cx = TestAppContext::single();
        let (view, cx) = window(&engine, &mut cx);
        view.update(cx, |v, cx| {
            v.state.tab = Tab::Settings;
            cx.notify();
        });
        cx.run_until_parked();
        let about = cx.debug_bounds("settings-about").expect("the About line");
        let search = cx.debug_bounds("settings-search").expect("the search bar");
        assert!(about.top() > search.bottom(), "{about:?} {search:?}");
        view.update(cx, |v, cx| {
            v.state.settings_ui.query = "no such setting anywhere".into();
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("settings-about").is_some());
    }

    fn search_dump(view: &gpui::Entity<MainWindow>, cx: &mut gpui::VisualTestContext) -> Value {
        view.update(cx, |v, cx| v.dump(cx))["view"]["search"].clone()
    }

    fn window<'a>(
        engine: &std::sync::Arc<oats_core::control::engine::Engine>,
        cx: &'a mut TestAppContext,
    ) -> (gpui::Entity<MainWindow>, &'a mut gpui::VisualTestContext) {
        let (view, cx) = cx.add_window_view(|_, _| MainWindow::new(engine.clone()));
        cx.update(|_, cx| {
            let map = crate::shortcuts::Keymap::of(&engine.snapshot().config);
            crate::shortcuts::sync(cx, &map, false);
        });
        cx.run_until_parked();
        (view, cx)
    }

    fn keys(cx: &mut gpui::VisualTestContext, k: &str) {
        cx.simulate_keystrokes(k);
        cx.run_until_parked();
    }

    #[test]
    fn slash_focuses_the_search_bar_which_filters_live_and_esc_clears_then_leaves() {
        let (engine, _d) = testutil::engine(&[("ui.tz", json!("Europe/Lisbon"))]);
        let mut cx = TestAppContext::single();
        let (view, cx) = window(&engine, &mut cx);
        keys(cx, "7");
        view.read_with(cx, |v, _| assert_eq!(v.state.tab, Tab::Settings));
        assert!(cx.debug_bounds("settings-search").is_some(), "pinned bar");
        let all = search_dump(&view, cx)["matches"].as_u64().unwrap();
        assert!(all > 20, "{all}");
        // / opens the bar; what follows is typed into it and filters as it is typed.
        keys(cx, "/ l i s b o n");
        let s = search_dump(&view, cx);
        assert_eq!(s["query"], "lisbon");
        assert_eq!(s["open"], true);
        assert_eq!(s["shown"], json!(["ui.tz"]), "by current value");
        assert_eq!(s["matches"], 1);
        view.read_with(cx, |v, _| {
            let groups = visible(&v.state);
            assert_eq!(groups.len(), 1, "empty sections are hidden");
            assert_eq!(groups[0].name, "Appearance");
        });
        // By key path, a / typed into the bar is a /, not a shortcut.
        keys(cx, "escape");
        let s = search_dump(&view, cx);
        assert_eq!(
            (s["query"].as_str(), s["open"].as_bool()),
            (Some(""), Some(true))
        );
        assert_eq!(s["matches"].as_u64(), Some(all), "cleared, still open");
        keys(cx, "s t t . l o c a l . m o d e l");
        assert!(search_dump(&view, cx)["shown"]
            .as_array()
            .unwrap()
            .contains(&json!("stt.local.model")));
        keys(cx, "escape z / q");
        let s = search_dump(&view, cx);
        assert_eq!(s["query"], "z/q");
        assert_eq!(s["matches"], 0, "no settings match");
        view.read_with(cx, |v, _| assert!(visible(&v.state).is_empty()));
        // Esc clears, a second Esc leaves the bar; the tab stays.
        keys(cx, "escape escape");
        let s = search_dump(&view, cx);
        assert_eq!(
            (s["query"].as_str(), s["open"].as_bool()),
            (Some(""), Some(false))
        );
        view.read_with(cx, |v, _| {
            assert_eq!(v.state.tab, Tab::Settings);
            assert!(v.state.edit.is_none());
        });
        // Bare keys work again once it is closed: ? opens the overlay.
        keys(cx, "?");
        view.read_with(cx, |v, _| assert!(v.keys.help));
        keys(cx, "escape");
    }

    #[test]
    fn enter_jumps_to_the_first_match_and_esc_then_clears_the_applied_filter() {
        let (engine, _d) = testutil::engine(&[]);
        let mut cx = TestAppContext::single();
        let (view, cx) = window(&engine, &mut cx);
        keys(cx, "7 / d e v i c e enter");
        let s = search_dump(&view, cx);
        assert_eq!(s["open"], false);
        assert_eq!(s["query"], "device");
        let first = s["shown"][0].clone();
        assert_eq!(s["target"], first, "Enter marks the first match");
        assert_eq!(first, "audio.mic.device");
        view.read_with(cx, |v, _| {
            assert!(!v.state.settings_ui.jump, "the frame took the jump");
            assert_eq!(v.settings_scroll.offset().y, px(0.));
        });
        // The filter stays applied; Esc (back) clears it.
        keys(cx, "escape");
        let s = search_dump(&view, cx);
        assert_eq!(s["query"], "");
        assert_eq!(s["target"], Value::Null);
        // ctl drives the same: ui-invoke settings.search.
        view.update(cx, |v, cx| {
            let d = v
                .drive(
                    &json!({"op": "invoke", "name": "settings.search", "args": {"query": "theme"}}),
                    cx,
                )
                .unwrap();
            assert_eq!(d["view"]["search"]["query"], "theme");
            assert!(d["view"]["search"]["matches"].as_u64().unwrap() >= 1);
        });
    }

    #[test]
    fn a_slash_typed_into_a_settings_field_is_a_slash_and_the_binding_is_rebindable() {
        let (engine, _d) = testutil::engine(&[]);
        let mut cx = TestAppContext::single();
        let (view, cx) = window(&engine, &mut cx);
        view.update(cx, |v, cx| {
            v.switch_tab(Tab::Settings, cx);
            v.state.begin_edit("ui.tz", "");
        });
        keys(cx, "E u r o p e / L i s b o n");
        view.read_with(cx, |v, _| {
            let e = v.state.edit.as_ref().unwrap();
            assert_eq!((e.path, e.buf.as_str()), ("ui.tz", "Europe/Lisbon"));
        });
        assert_eq!(search_dump(&view, cx)["open"], false);
        keys(cx, "escape");
        // Rebound to f: f focuses the bar, / no longer does.
        model::dispatch(
            &engine,
            "config-set",
            json!({"key": "ui.keys.search", "value": "f"}),
        )
        .unwrap();
        keys(cx, "/");
        assert_eq!(search_dump(&view, cx)["open"], false);
        keys(cx, "f");
        assert_eq!(search_dump(&view, cx)["open"], true);
    }

    #[test]
    fn a_device_combobox_opens_on_click_filters_as_typed_and_enter_writes_the_key() {
        let (engine, _d) = testutil::engine(&[]);
        let mut cx = TestAppContext::single();
        let (view, cx) = window(&engine, &mut cx);
        keys(cx, "7");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while view.read_with(cx, |v, _| v.state.device_opts.is_empty())
            && std::time::Instant::now() < deadline
        {
            view.update(cx, |v, cx| {
                v.state.sync_devices(&v.engine);
                cx.notify();
            });
            std::thread::sleep(std::time::Duration::from_millis(10));
            cx.run_until_parked();
        }
        let combo = |view: &gpui::Entity<MainWindow>, cx: &mut gpui::VisualTestContext| {
            view.update(cx, |v, cx| v.dump(cx))["view"]["combo"].clone()
        };
        // The search brings the row into view.
        keys(cx, "/ m i c r o p h o n e enter");
        let field = cx
            .debug_bounds("combo-audio.mic.device")
            .expect("the mic combobox");
        cx.simulate_click(field.center(), gpui::Modifiers::default());
        cx.run_until_parked();
        let c = combo(&view, cx);
        assert_eq!(c["path"], "audio.mic.device");
        assert_eq!(c["options"], json!(["", "fake.mic", "fake.mic2"]));
        // Typed keys filter; down / up are ui.keys sessions-next / -prev, enter sessions-open.
        keys(cx, "m i c");
        assert_eq!(
            combo(&view, cx)["options"],
            json!(["fake.mic", "fake.mic2"])
        );
        keys(cx, "2");
        assert_eq!(combo(&view, cx)["options"], json!(["fake.mic2"]));
        keys(cx, "backspace down");
        assert_eq!(combo(&view, cx)["at"], 1);
        keys(cx, "enter");
        assert_eq!(combo(&view, cx), Value::Null, "picked and closed");
        assert_eq!(engine.snapshot().config.audio.mic.device, "fake.mic2");
        // An enum is the same component; escape closes without writing.
        keys(cx, "escape / t h e m e enter");
        let field = cx
            .debug_bounds("combo-ui.theme")
            .expect("the theme combobox");
        cx.simulate_click(field.center(), gpui::Modifiers::default());
        cx.run_until_parked();
        keys(cx, "l i g");
        assert_eq!(combo(&view, cx)["options"], json!(["light"]));
        keys(cx, "escape");
        assert_eq!(combo(&view, cx), Value::Null);
        assert_eq!(engine.snapshot().config.ui.theme, "system");
        cx.simulate_click(field.center(), gpui::Modifiers::default());
        cx.run_until_parked();
        keys(cx, "d a r k enter");
        assert_eq!(engine.snapshot().config.ui.theme, "dark");
    }
}
