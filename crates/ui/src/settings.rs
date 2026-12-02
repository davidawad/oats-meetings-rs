//! Settings view model, generated from the typed key table (`config::keys::KEYS`): one row per key
//! whose `ui` flag is set, grouped into the design's sections (`SECTIONS`: Recording, Transcription,
//! Privacy, Appearance, ...) by path prefix. Keys with `ui = false` are deliberately hidden. Editing a row dispatches `config-set`, so the settings view and `ctl`
//! write the same user layer and trigger the same reload.

use std::collections::BTreeMap;
use std::ops::Range;

use oats_core::config::keys::{self, Kind, Reload};
use oats_core::config::resolve::Flat;
use oats_core::config::shortcut;
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub enum Widget {
    Toggle(bool),
    Choice {
        options: Vec<String>,
        current: String,
    },
    Text(String),
    /// Whole number within `min..=max`.
    Number {
        value: i64,
        min: i64,
        max: i64,
    },
    /// Duration text (`"15s"`) within `min_ms..=max_ms`.
    Duration {
        text: String,
        min_ms: u64,
        max_ms: u64,
    },
    /// A shortcut's keystrokes, canonical (`ui.keys.*`): rebound by pressing a key.
    Keys(Vec<String>),
    Info {
        value: String,
        copy: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub path: &'static str,
    /// The row's name in sentence case ("Microphone", "Show elapsed").
    pub label: String,
    pub doc: String,
    pub reload: Reload,
    pub widget: Widget,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub name: String,
    pub rows: Vec<Row>,
}

fn widget(kind: Kind, value: Option<&Value>) -> Widget {
    match kind {
        Kind::Bool => Widget::Toggle(matches!(value, Some(Value::Bool(true)))),
        Kind::Enum(opts) => Widget::Choice {
            options: opts.iter().map(|o| (*o).to_string()).collect(),
            current: value
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        },
        Kind::Str => Widget::Text(
            value
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        ),
        Kind::Int { min, max } => Widget::Number {
            value: value.and_then(Value::as_i64).unwrap_or(min),
            min,
            max,
        },
        Kind::Duration { min_ms, max_ms } => Widget::Duration {
            text: value
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            min_ms,
            max_ms,
        },
        // Edited in the Hooks panel (`views::hooks`), never as a row; `ui.themes` in the file.
        Kind::Hooks | Kind::Themes => Widget::Text(String::new()),
        Kind::Keys => Widget::Keys(
            shortcut::parse_list(value.and_then(Value::as_str).unwrap_or_default())
                .unwrap_or_default(),
        ),
    }
}

/// The settings sections in order, each with the key path prefixes it holds; a key goes to the
/// first section with a matching prefix (so `ui.theme` is Appearance, other `ui.*` Window).
pub const SECTIONS: &[(&str, &[&str])] = &[
    ("API & MCP", &["api.", "mcp."]),
    (
        "Recording",
        &["audio.", "app.listen", "ui.monitor", "record."],
    ),
    ("Transcription", &["stt."]),
    ("Speakers", &["speakers."]),
    ("Privacy", &["network.", "privacy.", "secrets."]),
    (
        "Appearance",
        &[
            "ui.theme",
            "ui.icon.",
            "ui.style.",
            "ui.omarchy_colors",
            "ui.cursor_blink",
            "ui.show_elapsed",
            "ui.record_controls",
            "ui.live_follow",
            "ui.live_max_lines",
            "ui.speaker_width",
            "ui.tz",
        ],
    ),
    ("Keyboard shortcuts", &["ui.keys."]),
    (
        "Hooks",
        &[
            "app.hook_timeout",
            "app.hook_cooldown",
            "app.hook_before_end",
            "hooks",
        ],
    ),
    ("Window", &["ui.", "app.", "config."]),
    ("Sessions", &["sessions."]),
    ("Notes and templates", &["notes.", "templates.", "llm."]),
    ("Knowledge base", &["kb."]),
    ("Calendar", &["calendar.", "ics."]),
];

/// Names for the rows whose path does not read well on its own.
const LABELS: &[(&str, &str)] = &[
    ("audio.mic.device", "Microphone"),
    ("audio.mic.enabled", "Record the microphone"),
    ("audio.system.device", "Remote audio"),
    ("audio.system.enabled", "Record system audio"),
    ("network.allow", "Allow network access"),
    ("stt.local.auto_download", "Download models automatically"),
    ("stt.local.model", "Speech model"),
    (
        "privacy.hide_from_capture",
        "Hide the window from screen capture",
    ),
    ("ui.monitor", "Input monitor"),
    ("app.listen", "Listen for phrase hooks while idle"),
    ("record.auto_stop.enabled", "Stop recording after silence"),
    (
        "record.auto_stop.silence_level",
        "Silence below (per-mille)",
    ),
    ("record.auto_stop.after", "Stop after this much silence"),
    ("record.auto_stop.warn_before", "Warn before stopping"),
    ("record.auto_start.enabled", "Start recording on sound"),
    ("record.auto_start.level", "Sound at or above (per-mille)"),
    ("record.auto_start.after", "Start after this much sound"),
    ("record.auto_start.sources", "Sound from"),
    (
        "record.auto_start.only_in_event",
        "Start only during a calendar event",
    ),
    ("speakers.mic.label", "Your label"),
    ("speakers.mic.diarize", "Split the microphone by voice"),
    ("speakers.mic.template", "Room speaker label"),
    ("speakers.system.label_single", "Remote label (one voice)"),
    ("speakers.system.template", "Remote speaker label"),
    ("speakers.export", "Speaker names in exports"),
    ("app.hook_timeout", "Hook timeout"),
    ("app.hook_cooldown", "Phrase hook cooldown"),
    ("app.hook_before_end", "Calendar ending lead"),
    ("ui.theme", "Theme"),
    ("ui.icon.shape", "Icon shape"),
    ("ui.icon.style", "Icon finish"),
    ("ui.style.radius", "Corner radius"),
    ("ui.style.borders", "Borders"),
    ("ui.style.bezels", "Bezels"),
    ("ui.style.grid", "Grid"),
    ("ui.style.shadows", "Shadows"),
    ("ui.style.density", "Density"),
    ("ui.style.font_size", "Font size"),
    ("ui.omarchy_colors", "Omarchy colors file"),
    ("ui.cursor_blink", "Wordmark cursor blink"),
    ("ui.show_elapsed", "Show elapsed time"),
    ("ui.tz", "Time zone"),
    ("sessions.export_dir", "Markdown export folder"),
    ("sessions.export_recorder", "Recorder name in exports"),
    ("sessions.openoats_dir", "OpenOats folder"),
    ("ics.feeds", "Feeds"),
    ("calendar.sources", "Calendar sources"),
    ("calendar.me", "Your email addresses"),
];

/// The section a key belongs to (`Other` when none claims it).
pub fn section_of(path: &str) -> &'static str {
    SECTIONS
        .iter()
        .find(|(_, prefixes)| {
            prefixes
                .iter()
                .any(|p| path == *p || (p.ends_with('.') && path.starts_with(p)))
        })
        .map_or("Other", |(name, _)| name)
}

/// A row's label: from `LABELS`, else the path after its first segment in sentence case
/// (`ui.live_follow` is "Live follow", `stt.local.provider` "Local provider").
pub fn label_of(path: &str) -> String {
    if let Some(b) = path
        .strip_prefix("ui.keys.")
        .and_then(crate::model::binding)
    {
        return b.label.to_string();
    }
    if let Some((_, l)) = LABELS.iter().find(|(p, _)| *p == path) {
        return l.to_string();
    }
    let tail = path.split_once('.').map_or(path, |(_, t)| t);
    let words = tail.replace(['.', '_'], " ");
    let mut c = words.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// `ui.theme` as a choice: the built-ins, `omarchy` when an Omarchy theme is active, and the
/// `ui.themes` entries (`oats_core::theme::choices`).
fn theme_picker(flat: &Flat) -> Widget {
    let text = |k: &str| flat.get(k).and_then(Value::as_str).unwrap_or_default();
    let current = text("ui.theme").to_string();
    let custom: Vec<String> = flat
        .get("ui.themes")
        .and_then(Value::as_object)
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    Widget::Choice {
        options: oats_core::theme::choices(&current, &custom, text("ui.omarchy_colors")),
        current,
    }
}

pub fn build(flat: &Flat) -> Vec<Group> {
    let mut groups: BTreeMap<usize, Vec<Row>> = BTreeMap::new();
    for k in keys::KEYS.iter().filter(|k| k.ui) {
        let name = section_of(k.path);
        let at = SECTIONS
            .iter()
            .position(|(n, _)| *n == name)
            .unwrap_or(SECTIONS.len());
        let doc = match k.path {
            "ui.icon.shape" | "ui.icon.style"
                if flat.get(k.path).and_then(Value::as_str) == Some("auto") =>
            {
                let (shape, style) = oats_core::theme::auto_icon_style();
                let (shape, style) =
                    if flat.get("ui.style.preset").and_then(Value::as_str) == Some("omarchy") {
                        ("square", "flat")
                    } else {
                        (
                            match shape {
                                oats_core::theme::IconShape::Square => "square",
                                oats_core::theme::IconShape::Rounded => "rounded",
                                oats_core::theme::IconShape::Squircle => "squircle",
                            },
                            match style {
                                oats_core::theme::IconStyle::Flat => "flat",
                                oats_core::theme::IconStyle::BigSur => "bigsur",
                                oats_core::theme::IconStyle::Glass => "glass",
                            },
                        )
                    };
                let resolved = if k.path == "ui.icon.shape" {
                    shape
                } else {
                    style
                };
                format!("{} Currently resolves to {resolved}.", k.doc)
            }
            _ => k.doc.to_string(),
        };
        groups.entry(at).or_default().push(Row {
            path: k.path,
            label: label_of(k.path),
            doc,
            reload: k.reload,
            widget: match k.path {
                "ui.theme" => theme_picker(flat),
                _ => widget(k.kind, flat.get(k.path)),
            },
        });
    }
    let api_at = SECTIONS
        .iter()
        .position(|(n, _)| *n == "API & MCP")
        .unwrap_or(0);
    let runtime = oats_core::control::paths::runtime_dir(&|k| std::env::var(k).ok());
    let socket = flat
        .get("control.socket")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            oats_core::control::paths::socket_path(&runtime)
                .display()
                .to_string()
        });
    let executable =
        std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("oats-meetings-rs"));
    let command = format!("{} mcp", executable.display());
    let enabled = flat
        .get("mcp.http.enabled")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let bind = flat
        .get("mcp.http.bind")
        .and_then(Value::as_str)
        .unwrap_or("127.0.0.1");
    let port = flat
        .get("mcp.http.port")
        .and_then(Value::as_u64)
        .unwrap_or(47_960);
    let url = if enabled {
        format!("http://{bind}:{port}/mcp")
    } else {
        "Disabled".into()
    };
    let snippet = serde_json::json!({"mcpServers":{"oats":{"command":executable.to_string_lossy(),"args":["mcp"]}}}).to_string();
    let infos = [
        ("Control socket", socket, None),
        ("MCP stdio command", command, None),
        ("MCP HTTP URL", url, None),
        (
            "MCP client JSON",
            "Copy a client configuration snippet".into(),
            Some(snippet),
        ),
    ];
    let rows = groups.entry(api_at).or_default();
    rows.extend(infos.into_iter().map(|(label, value, copy)| Row {
        path: match label {
            "Control socket" => "api.info.socket",
            "MCP stdio command" => "api.info.stdio",
            "MCP HTTP URL" => "api.info.http",
            _ => "api.info.client_json",
        },
        label: label.into(),
        doc: "Read-only connection information for API and MCP clients.".into(),
        reload: Reload::Live,
        widget: Widget::Info { value, copy },
    }));
    groups
        .into_iter()
        .map(|(at, rows)| Group {
            name: SECTIONS.get(at).map_or("Other", |s| s.0).to_string(),
            rows,
        })
        .collect()
}

/// Keys deliberately absent from the settings view.
pub fn hidden() -> Vec<&'static str> {
    keys::KEYS
        .iter()
        .filter(|k| !k.ui)
        .map(|k| k.path)
        .collect()
}

/// The value a toggle / next-choice click should write.
pub fn next_value(row: &Row) -> Option<Value> {
    match &row.widget {
        Widget::Toggle(b) => Some(json!(!b)),
        Widget::Choice { options, current } => {
            let i = options
                .iter()
                .position(|o| o == current)
                .map_or(0, |i| i + 1);
            options.get(i % options.len().max(1)).map(|o| json!(o))
        }
        Widget::Text(_)
        | Widget::Number { .. }
        | Widget::Duration { .. }
        | Widget::Keys(_)
        | Widget::Info { .. } => None,
    }
}

/// A row's current value as the search reads it: `true` / `false`, the choice, the text, the
/// number or duration, a shortcut's keys as this platform spells them.
pub fn value_text(w: &Widget) -> String {
    match w {
        Widget::Toggle(b) => b.to_string(),
        Widget::Choice { current, .. } => current.clone(),
        Widget::Text(t) => t.clone(),
        Widget::Info { value, .. } => value.clone(),
        Widget::Number { value, .. } => value.to_string(),
        Widget::Duration { text, .. } => text.clone(),
        Widget::Keys(keys) => keys
            .iter()
            .map(|k| crate::shortcuts::display(k))
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// The search's words, lower-cased (ASCII, so byte offsets survive for highlighting).
fn words(q: &str) -> Vec<String> {
    q.split_whitespace().map(str::to_ascii_lowercase).collect()
}

/// A row matches when every word of `q` appears (case-insensitively) in its label, key path, doc
/// or current value. An empty query matches every row.
pub fn row_matches(row: &Row, q: &str) -> bool {
    let hay = format!(
        "{}\n{}\n{}\n{}",
        row.label,
        row.path,
        row.doc,
        value_text(&row.widget)
    )
    .to_ascii_lowercase();
    words(q).iter().all(|w| hay.contains(w.as_str()))
}

/// The groups with only their matching rows; a section with none is dropped.
pub fn filter(groups: &[Group], q: &str) -> Vec<Group> {
    groups
        .iter()
        .map(|g| Group {
            name: g.name.clone(),
            rows: g
                .rows
                .iter()
                .filter(|r| row_matches(r, q))
                .cloned()
                .collect(),
        })
        .filter(|g| !g.rows.is_empty())
        .collect()
}

/// Where the words of `q` occur in `text` (byte ranges, sorted, overlaps merged): what a
/// matching row highlights.
pub fn highlights(text: &str, q: &str) -> Vec<Range<usize>> {
    let hay = text.to_ascii_lowercase();
    let mut found: Vec<Range<usize>> = words(q)
        .iter()
        .flat_map(|w| {
            hay.match_indices(w.as_str())
                .map(|(i, m)| i..i + m.len())
                .collect::<Vec<_>>()
        })
        .collect();
    found.sort_by_key(|r| r.start);
    let mut out: Vec<Range<usize>> = vec![];
    for r in found {
        match out.last_mut() {
            Some(l) if r.start <= l.end => l.end = l.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model, testutil};
    use std::collections::BTreeSet;

    #[test]
    fn every_key_is_in_the_view_or_marked_ui_false() {
        let (engine, _d) = testutil::engine(&[]);
        let groups = build(&engine.resolved().flat);
        let shown: BTreeSet<&str> = groups
            .iter()
            // Info rows (the API & MCP connection details) show values, not config keys.
            .flat_map(|g| g.rows.iter())
            .filter(|r| !matches!(r.widget, Widget::Info { .. }))
            .map(|r| r.path)
            .collect();
        let hidden: BTreeSet<&str> = hidden().into_iter().collect();
        let all: BTreeSet<&str> = keys::KEYS.iter().map(|k| k.path).collect();
        assert!(shown.is_disjoint(&hidden));
        assert_eq!(shown.union(&hidden).copied().collect::<BTreeSet<_>>(), all);
    }

    #[test]
    fn automatic_icon_rows_show_the_resolved_appearance() {
        let flat = oats_core::config::resolve::defaults_flat();
        let rows: Vec<Row> = build(&flat)
            .into_iter()
            .flat_map(|group| group.rows)
            .filter(|row| row.path.starts_with("ui.icon."))
            .collect();
        assert_eq!(rows.len(), 3); // source plus the two automatic appearance choices
        assert!(rows
            .iter()
            .filter(|row| row.path != "ui.icon.source")
            .all(|row| row.doc.contains("Currently resolves to")));
    }

    #[test]
    fn keys_fall_into_the_design_sections_with_readable_labels() {
        assert_eq!(section_of("audio.mic.device"), "Recording");
        assert_eq!(section_of("ui.theme"), "Appearance");
        assert_eq!(section_of("ui.style.radius"), "Appearance");
        assert_eq!(section_of("ui.omarchy_colors"), "Appearance");
        // Auto-stop and auto-start (dot-4uzgol.110) sit with the recording settings.
        assert_eq!(section_of("record.auto_stop.after"), "Recording");
        assert_eq!(section_of("record.auto_start.sources"), "Recording");
        assert_eq!(
            label_of("record.auto_stop.enabled"),
            "Stop recording after silence"
        );
        assert_eq!(
            label_of("record.auto_start.enabled"),
            "Start recording on sound"
        );
        assert_eq!(section_of("ui.start_hidden"), "Window");
        assert_eq!(section_of("network.allow"), "Privacy");
        assert_eq!(section_of("ui.keys.record-toggle"), "Keyboard shortcuts");
        assert_eq!(label_of("ui.keys.tab-live"), "Live");
        assert_eq!(label_of("audio.mic.device"), "Microphone");
        assert_eq!(label_of("ui.live_follow"), "Live follow");
        assert_eq!(label_of("stt.local.provider"), "Local provider");
        let (engine, _d) = testutil::engine(&[]);
        let groups = build(&engine.resolved().flat);
        // Every ui key lands in a named section, in the design's order.
        assert!(groups.iter().all(|g| g.name != "Other"), "{groups:?}");
        let names: Vec<&str> = groups.iter().map(|g| g.name.as_str()).collect();
        let order: Vec<&str> = SECTIONS
            .iter()
            .map(|s| s.0)
            .filter(|n| names.contains(n))
            .collect();
        assert_eq!(names, order);
    }

    #[test]
    fn rows_reflect_resolved_values_and_edit_via_config_set() {
        let (engine, _d) = testutil::engine(&[("app.menubar", json!(true))]);
        let rows = |e: &oats_core::control::engine::Engine| {
            build(&e.resolved().flat)
                .into_iter()
                .flat_map(|g| g.rows)
                .collect::<Vec<_>>()
        };
        let row = rows(&engine)
            .into_iter()
            .find(|r| r.path == "app.menubar")
            .unwrap();
        assert_eq!(row.widget, Widget::Toggle(true));
        let v = next_value(&row).unwrap();
        model::dispatch(&engine, "config-set", json!({"key": row.path, "value": v})).unwrap();
        let row = rows(&engine)
            .into_iter()
            .find(|r| r.path == "app.menubar")
            .unwrap();
        assert_eq!(row.widget, Widget::Toggle(false));
    }

    #[test]
    fn api_mcp_section_contains_settings_and_connection_info() {
        let (engine, _d) = testutil::engine(&[]);
        let groups = build(&engine.resolved().flat);
        let api = groups.iter().find(|g| g.name == "API & MCP").unwrap();
        for path in [
            "api.enabled",
            "mcp.enabled",
            "mcp.http.enabled",
            "mcp.http.port",
            "mcp.http.bind",
            "mcp.read_only",
        ] {
            assert!(api.rows.iter().any(|r| r.path == path), "missing {path}");
        }
        for path in [
            "api.info.socket",
            "api.info.stdio",
            "api.info.http",
            "api.info.client_json",
        ] {
            assert!(api.rows.iter().any(|r| r.path == path), "missing {path}");
        }
        assert!(matches!(
            &api.rows
                .iter()
                .find(|r| r.path == "api.info.client_json")
                .unwrap()
                .widget,
            Widget::Info { copy: Some(_), .. }
        ));
    }

    #[test]
    fn the_theme_picker_lists_builtins_and_ui_themes() {
        let mut flat = oats_core::config::resolve::defaults_flat();
        flat.insert(
            "ui.themes".into(),
            json!({"flat": {}, "paper": {"mode": "light"}}),
        );
        flat.insert("ui.theme".into(), json!("paper"));
        let row = build(&flat)
            .into_iter()
            .flat_map(|g| g.rows)
            .find(|r| r.path == "ui.theme")
            .unwrap();
        let Widget::Choice { options, current } = row.widget else {
            panic!("ui.theme is a choice");
        };
        assert_eq!(current, "paper");
        for o in ["system", "dark", "light", "flat", "paper"] {
            assert!(options.iter().any(|x| x == o), "{o} in {options:?}");
        }
    }

    #[test]
    fn every_ui_key_edits_cleanly_for_every_value() {
        // Each toggle and each enum choice is written through config-set and reads back.
        let (engine, _d) = testutil::engine(&[]);
        for k in keys::KEYS.iter().filter(|k| k.ui) {
            let values: Vec<Value> = match k.kind {
                Kind::Bool => vec![json!(true), json!(false)],
                Kind::Enum(o) => o.iter().map(|s| json!(s)).collect(),
                Kind::Str | Kind::Keys | Kind::Hooks | Kind::Themes => continue,
                // The bounds are the values a number / duration row must be able to write.
                Kind::Int { min, max } => vec![json!(min), json!(max)],
                Kind::Duration { min_ms, max_ms } => {
                    vec![
                        json!(keys::format_duration_ms(min_ms)),
                        json!(keys::format_duration_ms(max_ms)),
                    ]
                }
            };
            for v in values {
                // A value can be rejected by a subsystem (e.g. cloud STT without a key); the point
                // here is that the row never produces a value outside the declared domain.
                if let Err(e) =
                    model::dispatch(&engine, "config-set", json!({"key": k.path, "value": v}))
                {
                    assert_ne!(e.code, "unknown_key", "{}", k.path);
                    assert_ne!(e.code, "type_mismatch", "{} = {v}", k.path);
                }
            }
        }
    }

    #[test]
    fn search_matches_label_path_doc_and_value_and_hides_empty_sections() {
        let (engine, _d) = testutil::engine(&[("ui.tz", json!("Europe/Lisbon"))]);
        let groups = build(&engine.resolved().flat);
        let paths = |q: &str| -> Vec<&'static str> {
            filter(&groups, q)
                .iter()
                .flat_map(|g| g.rows.iter().map(|r| r.path))
                .collect()
        };
        // By label, key path, doc and current value; every word must match.
        assert!(paths("microphone").contains(&"audio.mic.device"));
        assert!(paths("STT.LOCAL.model").contains(&"stt.local.model"));
        assert!(paths("lisbon").contains(&"ui.tz"));
        assert_eq!(paths("time zone lisbon"), ["ui.tz"]);
        assert!(paths("").len() == groups.iter().map(|g| g.rows.len()).sum::<usize>());
        let doc = keys::find("ui.keys.help").unwrap().doc;
        let word = doc.split_whitespace().nth(2).unwrap();
        assert!(paths(word).contains(&"ui.keys.help"), "{word}");
        // Sections with no matching row are dropped; nothing matches nonsense.
        let only = filter(&groups, "lisbon");
        assert!(only.iter().all(|g| !g.rows.is_empty()));
        assert!(only.len() < groups.len());
        assert!(filter(&groups, "zzqqxx").is_empty());
    }

    #[test]
    #[allow(clippy::single_range_in_vec_init)]
    fn highlights_cover_every_word_case_insensitively_and_merge() {
        assert_eq!(highlights("Time zone", "zone"), [5..9]);
        assert_eq!(highlights("ui.live_follow", "LIVE ive_f"), [3..9]);
        assert_eq!(highlights("abcabc", "b"), [1..2, 4..5]);
        assert!(highlights("Theme", "").is_empty());
    }
}
