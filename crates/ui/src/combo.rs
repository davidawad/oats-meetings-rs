//! The type-to-filter combobox (dot-4uzgol.128) every enum, model and device setting uses: a text
//! field that opens a dropdown of the row's options, narrows it as you type (case-insensitive
//! substring of the option's label, value or kind), moves with up / down, picks with enter or a
//! click and closes with escape. Picking writes the key through `config-set`, so it applies live
//! as `ctl config-set` would.
//!
//! The keys are `ui.keys`: `sessions-next` / `sessions-prev` move (down / up by default; a key
//! that types a character, such as `j`, types it instead), `sessions-open` picks (enter) and
//! `back` closes (escape). Enter and escape always work, so a rebind never traps the dropdown.
//!
//! The filter text is the open `Edit` buffer on the row's path; `Combo` adds the highlighted
//! option. Rows whose empty value means the system default (the devices, `ui.tz`) list that as
//! an explicit first option.

use gpui::Keystroke;
use oats_core::config::keys::{self, Def, Kind};
use oats_core::control::engine::Engine;
use serde_json::json;

use crate::model;
use crate::settings::{Row, Widget};
use crate::state::{type_key, State};

/// The open combobox: its row and the highlighted option of the filtered list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combo {
    pub path: &'static str,
    pub at: usize,
}

/// One option: the value it writes, what the list shows, a dim detail (a device's kind) and
/// whether it is the default (the backend's default device, or the key's default value).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opt {
    pub value: String,
    pub label: String,
    pub detail: String,
    pub default: bool,
}

/// True for a row the combobox edits: every enum, the capture devices and the time zone.
pub fn is_combo(row: &Row) -> bool {
    matches!(row.widget, Widget::Choice { .. }) || free(row.path)
}

/// The free-text rows: any value may be typed, and empty is the system default.
fn free(path: &str) -> bool {
    path == "ui.tz" || (path.starts_with("audio.") && path.ends_with(".device"))
}

/// The device kind (`devices-list`) a device row offers.
fn device_kind(path: &str) -> Option<&'static str> {
    match path {
        "audio.mic.device" => Some("mic"),
        "audio.system.device" => Some("loopback"),
        _ => None,
    }
}

fn opt(value: &str, label: &str, detail: &str, default: bool) -> Opt {
    Opt {
        value: value.into(),
        label: label.into(),
        detail: detail.into(),
        default,
    }
}

/// Every option of `path`, unfiltered, in the order the dropdown lists them.
pub fn options(st: &State, path: &str) -> Vec<Opt> {
    let Some(key) = keys::find(path) else {
        return vec![];
    };
    if let Kind::Enum(values) = key.kind {
        let def = match key.default {
            Def::S(s) => s,
            _ => "",
        };
        return values
            .iter()
            .map(|v| opt(v, &label(path, v), "", *v == def))
            .collect();
    }
    // A choice computed when Settings is built (`ui.theme`: built-ins, omarchy, `ui.themes`).
    let picked = st
        .settings
        .iter()
        .flat_map(|g| &g.rows)
        .find_map(|r| match &r.widget {
            Widget::Choice { options, .. } if r.path == path => Some(options.clone()),
            _ => None,
        });
    let picked = picked.or_else(|| {
        (path == "ui.theme").then(|| oats_core::theme::choices("system", &Vec::new(), ""))
    });
    if let Some(values) = picked {
        let def = match key.default {
            Def::S(s) => s,
            _ => "",
        };
        return values
            .iter()
            .map(|v| opt(v, &label(path, v), "", v == def))
            .collect();
    }
    if path == "ui.tz" {
        return std::iter::once(opt("", "System zone", "", false))
            .chain(
                chrono_tz::TZ_VARIANTS
                    .iter()
                    .map(|z| opt(z.name(), z.name(), "", false)),
            )
            .collect();
    }
    let devices: Vec<_> = st
        .device_opts
        .iter()
        .filter(|d| device_kind(path).is_none_or(|k| d.kind == k))
        .collect();
    let devices = if devices.is_empty() {
        st.device_opts.iter().collect()
    } else {
        devices
    };
    std::iter::once(opt("", "System default", "", false))
        .chain(
            devices
                .into_iter()
                .map(|d| opt(&d.id, &d.name, &d.kind, d.default)),
        )
        .collect()
}

/// How a value reads in the list and on the closed field.
fn label(path: &str, value: &str) -> String {
    match (path, value) {
        ("ui.theme", "system") => "Match system".into(),
        _ => value.into(),
    }
}

/// The options whose label, value or detail contains `q` (case-insensitive); empty keeps all.
pub fn filter(opts: &[Opt], q: &str) -> Vec<Opt> {
    opts.iter()
        .filter(|o| hit(&[&o.label, &o.value, &o.detail], q))
        .cloned()
        .collect()
}

/// Whether one of `fields` contains `q`, trimmed and case-insensitive; an empty `q` always hits.
/// The combobox filters its options with it, the Sessions search each word of its query.
pub fn hit(fields: &[&str], q: &str) -> bool {
    let q = q.trim().to_lowercase();
    fields.iter().any(|s| s.to_lowercase().contains(&q))
}

/// What the closed field shows for the current value: its option's label, else the value as is.
pub fn shown_value(st: &State, path: &str, current: &str) -> String {
    options(st, path)
        .into_iter()
        .find(|o| o.value == current)
        .map_or_else(|| current.to_string(), |o| o.label)
}

/// The open combobox, if its filter is the open edit.
pub fn open_combo(st: &State) -> Option<&Combo> {
    st.combo
        .as_ref()
        .filter(|c| st.edit.as_ref().is_some_and(|e| e.path == c.path))
}

/// The filter text of the open combobox.
pub fn query(st: &State) -> &str {
    match (open_combo(st), &st.edit) {
        (Some(_), Some(e)) => &e.buf,
        _ => "",
    }
}

/// The open combobox's options as filtered now.
pub fn visible(st: &State) -> Vec<Opt> {
    open_combo(st).map_or_else(Vec::new, |c| filter(&options(st, c.path), query(st)))
}

/// Open `path`'s dropdown with an empty filter, the current value highlighted.
pub fn open(st: &mut State, path: &'static str, current: &str) {
    st.begin_edit(path, "");
    let at = options(st, path)
        .iter()
        .position(|o| o.value == current)
        .unwrap_or(0);
    st.combo = Some(Combo { path, at });
}

/// Close it without writing anything.
pub fn close(st: &mut State) {
    st.combo = None;
    st.cancel_edit();
}

/// Move the highlight by one, clamped to the filtered list.
pub fn step(st: &mut State, down: bool) {
    let n = visible(st).len();
    if let Some(c) = st.combo.as_mut() {
        c.at = match n.checked_sub(1) {
            None => 0,
            Some(last) if down => (c.at + 1).min(last),
            Some(_) => c.at.saturating_sub(1).min(n - 1),
        };
    }
}

/// Write `value` to the open row's key through `config-set`; on success the dropdown closes and
/// the rows reload, on rejection it stays open with the message.
pub fn pick(st: &mut State, engine: &Engine, value: &str) {
    let Some(c) = open_combo(st).cloned() else {
        return;
    };
    match model::dispatch(
        engine,
        "config-set",
        json!({"key": c.path, "value": value.trim()}),
    ) {
        Ok(_) => {
            st.combo = None;
            st.edit = None;
            st.status = String::new();
            st.refresh(engine);
        }
        Err(e) => {
            if let Some(ed) = st.edit.as_mut() {
                ed.error = Some(e.to_string());
            }
        }
    }
}

/// Enter: pick the highlighted option; with none left, a free-text row writes what was typed.
pub fn enter(st: &mut State, engine: &Engine) {
    let Some(c) = open_combo(st).cloned() else {
        return;
    };
    let shown = visible(st);
    let value = match shown.get(c.at.min(shown.len().saturating_sub(1))) {
        Some(o) => o.value.clone(),
        None if free(c.path) && !query(st).trim().is_empty() => query(st).to_string(),
        None => return,
    };
    pick(st, engine, &value);
}

/// One key while the combobox is open. `command` is the `ui.keys` command the key is bound to
/// (bare keys only), if any. True when it was used.
pub fn key(st: &mut State, engine: &Engine, k: &Keystroke, command: Option<&str>) -> bool {
    let held = k.modifiers.control || k.modifiers.alt || k.modifiers.platform;
    let types = !held
        && k.key_char
            .as_deref()
            .is_some_and(|c| !c.is_empty() && !c.chars().any(char::is_control));
    match command.filter(|_| !types) {
        Some("sessions-next") => step(st, true),
        Some("sessions-prev") => step(st, false),
        Some("sessions-open") => enter(st, engine),
        Some("back") => close(st),
        _ => {
            let Some(e) = st.edit.as_mut() else {
                return false;
            };
            if !type_key(&mut e.buf, &mut e.all, &k.key, k.key_char.as_deref(), held) {
                return false;
            }
            e.error = None;
            if let Some(c) = st.combo.as_mut() {
                c.at = 0;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::DeviceOpt;
    use crate::testutil;

    fn stroke(key: &str, typed: Option<String>) -> Keystroke {
        Keystroke {
            modifiers: gpui::Modifiers::default(),
            key: key.into(),
            key_char: typed,
        }
    }

    fn press(st: &mut State, engine: &Engine, key: &str, command: Option<&str>) {
        assert!(super::key(st, engine, &stroke(key, None), command), "{key}");
    }

    fn typed(st: &mut State, engine: &Engine, text: &str) {
        for c in text.chars() {
            let k = stroke(&c.to_ascii_lowercase().to_string(), Some(c.to_string()));
            assert!(key(st, engine, &k, None), "{c}");
        }
    }

    /// The fake backend's devices (fake.mic default, fake.mic2, fake.monitor), once listed.
    fn listed(st: &mut State, engine: &Engine) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        st.sync_devices(engine);
        while st.device_opts.is_empty() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
            st.sync_devices(engine);
        }
        assert_eq!(st.device_opts.len(), 3, "{:?}", st.devices_note);
    }

    #[test]
    fn filtering_narrows_the_list_case_insensitively() {
        let mut st = State::default();
        let d = |id: &str, name: &str, kind: &str, default: bool| DeviceOpt {
            id: id.into(),
            name: name.into(),
            kind: kind.into(),
            default,
        };
        st.device_opts = vec![
            d("usb.mic", "USB Microphone", "mic", false),
            d("built.in", "Built-in Microphone", "mic", true),
            d("out.monitor", "Speakers monitor", "loopback", true),
        ];
        let all = options(&st, "audio.mic.device");
        let labels: Vec<&str> = all.iter().map(|o| o.label.as_str()).collect();
        assert_eq!(
            labels,
            ["System default", "USB Microphone", "Built-in Microphone"],
            "the system default first, then the mics only"
        );
        assert_eq!(all[0].value, "", "empty is the system default");
        assert!(
            all[2].default && !all[1].default,
            "the default device is marked"
        );
        assert_eq!(all[1].detail, "mic");
        assert_eq!(filter(&all, "").len(), 3);
        let usb = filter(&all, "uSb");
        assert_eq!(usb.len(), 1);
        assert_eq!(usb[0].value, "usb.mic");
        assert_eq!(filter(&all, "microphone").len(), 2);
        assert!(filter(&all, "zzz").is_empty());
        // Loopback rows list loopback devices; enums list their values, the key default marked.
        let sys = options(&st, "audio.system.device");
        assert_eq!(sys.len(), 2);
        assert_eq!(sys[1].value, "out.monitor");
        let theme = options(&st, "ui.theme");
        assert!(theme.iter().any(|o| o.value == "system" && o.default));
        assert_eq!(filter(&theme, "LIG")[0].value, "light");
        let tz = options(&st, "ui.tz");
        assert_eq!(tz[0].value, "");
        let lisbon = filter(&tz, "lisbon");
        assert_eq!(lisbon.len(), 1);
        assert_eq!(lisbon[0].value, "Europe/Lisbon");
        let tiny = filter(&options(&st, "stt.local.model"), "TINY");
        assert!(!tiny.is_empty() && tiny.iter().all(|o| o.value.contains("tiny")));
    }

    #[test]
    fn typing_filters_arrows_move_and_enter_writes_the_key() {
        let (engine, _d) = testutil::engine(&[]);
        let mut st = State::default();
        st.refresh(&engine);
        listed(&mut st, &engine);
        open(&mut st, "audio.mic.device", "");
        assert_eq!(visible(&st).len(), 3, "default, fake.mic, fake.mic2");
        typed(&mut st, &engine, "MIC");
        assert_eq!(query(&st), "MIC");
        assert_eq!(visible(&st).len(), 2, "filtering narrows the list");
        press(&mut st, &engine, "down", Some("sessions-next"));
        press(&mut st, &engine, "down", Some("sessions-next"));
        assert_eq!(open_combo(&st).unwrap().at, 1, "clamped to the list");
        press(&mut st, &engine, "up", Some("sessions-prev"));
        press(&mut st, &engine, "down", Some("sessions-next"));
        press(&mut st, &engine, "enter", Some("sessions-open"));
        assert!(open_combo(&st).is_none(), "picking closes it");
        assert_eq!(engine.snapshot().config.audio.mic.device, "fake.mic2");
        // The system default is an explicit option: empty.
        open(&mut st, "audio.mic.device", "fake.mic2");
        assert_eq!(open_combo(&st).unwrap().at, 2, "opens on the current value");
        typed(&mut st, &engine, "system");
        press(&mut st, &engine, "enter", Some("sessions-open"));
        assert_eq!(engine.snapshot().config.audio.mic.device, "");
        // Escape closes without writing; a j typed into the filter is a j, not a move.
        open(&mut st, "ui.theme", "system");
        typed(&mut st, &engine, "j");
        assert_eq!(query(&st), "j");
        press(&mut st, &engine, "escape", Some("back"));
        assert!(open_combo(&st).is_none() && st.edit.is_none());
        assert_eq!(engine.snapshot().config.ui.theme, "system");
        // An enum with nothing left does nothing on enter; a free-text row writes what was
        // typed, and a rejection keeps it open with the reason.
        open(&mut st, "ui.theme", "system");
        typed(&mut st, &engine, "zz");
        press(&mut st, &engine, "enter", Some("sessions-open"));
        assert!(open_combo(&st).is_some());
        close(&mut st);
        open(&mut st, "audio.system.device", "");
        typed(&mut st, &engine, "nope.dev");
        press(&mut st, &engine, "enter", Some("sessions-open"));
        assert!(open_combo(&st).is_some());
        assert!(st
            .edit
            .as_ref()
            .unwrap()
            .error
            .as_ref()
            .unwrap()
            .contains("nope.dev"));
        assert_eq!(engine.snapshot().config.audio.system.device, "");
    }
}
