//! Sessions tab: the session list (searchable, grouped by day) and the selected session's
//! transcript, with rename, tag, delete and (for one saved without a transcript) transcribe through
//! the `session-*` actions `ctl` uses. Where the OS trash can be listed, "Recently deleted" opens
//! the trash view (`views::trash`). Text inputs reuse the window's single `Edit` under the
//! `session:*` paths; `commit` is where Enter / save lands for them.

use std::io::BufReader;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Datelike, Duration as Days, Utc};
use chrono_tz::Tz;
use gpui::{
    anchored, deferred, div, prelude::*, px, rgb, AnyElement, Context, DefiniteLength,
    DragMoveEvent, FontWeight, InteractiveElement, SharedString, Window,
};
use oats_core::config::typed::DeleteMode;
use oats_core::control::engine::Engine;
use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink, Source};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

use crate::combo;
use crate::kit::{self, Icon, Kind, Size};
use crate::model;
use crate::state::{Edit, SessionRow, State, Tab};
use crate::theme::{self, Skin};
use crate::view::{edit_text, MainWindow};

pub(crate) const RENAME: &str = "session:rename";
pub(crate) const SPEAKER_NAME: &str = "session:speaker-name";
pub(crate) const TAG: &str = "session:tag";
pub(crate) const SEARCH: &str = "session:search";
pub(crate) const BULK_TAG: &str = "session:bulk-tag";
pub(crate) const EXPORT_DIR: &str = "session:export-folder";

/// Sessions-tab state the rest of the window does not need.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Ui {
    /// The applied search; while the search box is open its buffer filters live instead.
    pub query: String,
    /// A delete waiting for its second click (`sessions.confirm_delete`).
    pub confirm: Option<String>,
    /// A `session-transcribe` running off the UI thread.
    pub transcribing: Option<String>,
    /// Sessions whose transcript matches the search: id -> snippet of the first matching utterance.
    pub hits: BTreeMap<String, String>,
    /// The query and session list `hits` were computed for; a change to either re-runs the search.
    hits_for: Option<(String, Vec<SessionRow>)>,
    /// Sessions whose last `session-transcribe` in this window failed.
    pub failed: BTreeSet<String>,
    /// The display zone (`ui.tz`) days and times are read on; set by `State::refresh`, UTC before.
    pub zone: Option<Tz>,
    /// Temporary width while the split handle is being dragged; persisted on drop.
    pub list_width: Option<u32>,
    /// Speaker id currently being renamed in the selected transcript.
    pub speaker_id: Option<String>,
    /// Rename this speaker in every session containing the selected stable id.
    pub speaker_global: bool,
    /// Rows selected for bulk actions, independent of the session open in the preview.
    pub selected: BTreeSet<String>,
    /// The last row used as the start of a shift-click range.
    pub selection_anchor: Option<String>,
    /// Sessions moved to the app trash by the last bulk action, for Undo.
    pub undo_trash: Vec<String>,
    /// Optional folder entered on the Sessions view; empty falls back to sessions.export_dir.
    pub export_dir: Option<String>,
    /// Which Sessions export menu is open (`detail` or `bulk`).
    pub export_menu: Option<String>,
    /// Where the on-demand folder editor belongs after choosing it from an export menu.
    pub export_folder_context: Option<String>,
}

struct SplitHandle;

struct TitleTooltip(String);

impl gpui::Render for TitleTooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(360.))
            .p(px(8.))
            .bg(rgb(theme::current().raised))
            .child(self.0.clone())
    }
}

/// A session WAV playing through the system's default output device.
pub(crate) struct Playback {
    _stream: OutputStream,
    sink: Sink,
    session: String,
}

impl Playback {
    fn open(engine: &Engine, session: &str, position: Duration) -> Result<Self, String> {
        let info = model::dispatch(engine, "session-get", json!({"session": session}))
            .map_err(|e| e.to_string())?;
        let path = info["audio_path"]
            .as_str()
            .ok_or_else(|| "This session has no audio recording.".to_string())?;
        let file =
            std::fs::File::open(path).map_err(|e| format!("Could not open session audio: {e}"))?;
        let stream = OutputStreamBuilder::open_default_stream()
            .map_err(|e| format!("Could not open audio output: {e}"))?;
        let sink = Sink::connect_new(stream.mixer());
        let decoder = Decoder::new(BufReader::new(file))
            .map_err(|e| format!("Could not decode session audio: {e}"))?;
        sink.append(decoder.skip_duration(position));
        Ok(Self {
            _stream: stream,
            sink,
            session: session.to_string(),
        })
    }
}

fn line_at(lines: &[crate::state::Line], position: f64) -> Option<usize> {
    lines.iter().enumerate().find_map(|(i, line)| {
        let start = line.start?;
        let end = lines.iter().skip(i + 1).find_map(|next| next.start);
        (position >= start && end.is_none_or(|end| position < end)).then_some(i)
    })
}

impl MainWindow {
    fn toggle_session_playback(&mut self, session: &str, cx: &mut Context<Self>) {
        if let Some(player) = &self.session_player {
            if player.session == session {
                if player.sink.is_paused() {
                    player.sink.play();
                } else {
                    player.sink.pause();
                }
                cx.notify();
                return;
            }
        }
        self.session_player = None;
        match Playback::open(&self.engine, session, Duration::ZERO) {
            Ok(player) => {
                self.session_player = Some(player);
                self.animate_playback(session, cx);
            }
            Err(message) => self.state.status = message,
        }
        cx.notify();
    }

    fn seek_session_playback(&mut self, session: &str, position: Duration, cx: &mut Context<Self>) {
        let needs_new = self
            .session_player
            .as_ref()
            .is_none_or(|p| p.session != session);
        if needs_new {
            self.session_player = None;
            match Playback::open(&self.engine, session, position) {
                Ok(player) => {
                    self.session_player = Some(player);
                    self.animate_playback(session, cx);
                }
                Err(message) => self.state.status = message,
            }
        } else if let Some(player) = &self.session_player {
            if let Err(error) = player.sink.try_seek(position) {
                self.state.status = format!("Could not seek session audio: {error}");
            }
        }
        cx.notify();
    }

    fn animate_playback(&self, session: &str, cx: &mut Context<Self>) {
        let session = session.to_string();
        let interval = self.engine.snapshot().config.ui.tick.as_duration();
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(interval).await;
            let active = this
                .update(cx, |window, cx| {
                    let active = window.session_player.as_ref().is_some_and(|player| {
                        player.session == session
                            && !player.sink.empty()
                            && !player.sink.is_paused()
                    });
                    cx.notify();
                    active
                })
                .unwrap_or(false);
            if !active {
                break;
            }
        })
        .detach();
    }
}

/// Where a session's transcript stands, as its row's status chip says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Recorded and transcribed.
    Recorded,
    /// Being transcribed now, or saved as audio to be transcribed once the model is there.
    Transcribing,
    /// No transcript came of it: the last transcribe failed, or the recording holds no speech.
    Failed,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Recorded => "recorded",
            Status::Transcribing => "transcribing",
            Status::Failed => "failed",
        }
    }
}

/// A session's status: a running transcribe wins, then a failed one, then the pending mark.
pub fn status(s: &SessionRow, ui: &Ui) -> Status {
    if ui.transcribing.as_deref() == Some(s.id.as_str()) {
        Status::Transcribing
    } else if ui.failed.contains(&s.id) {
        Status::Failed
    } else if s.pending {
        Status::Transcribing
    } else if s.utterances == 0 {
        Status::Failed
    } else {
        Status::Recorded
    }
}

pub(crate) fn is_ours(path: &str) -> bool {
    path.starts_with("session:")
}

/// The search text in effect: the open search box, else the applied query.
pub fn query(st: &State) -> &str {
    match &st.edit {
        Some(e) if e.path == SEARCH => &e.buf,
        _ => &st.sessions_ui.query,
    }
}

/// Every whitespace-separated word must appear (case-insensitively, `combo::hit`) in what the row
/// shows or holds: its title, calendar event, first words, id, start (RFC 3339 and the shown day
/// and time on `tz`, "today", "mon 30 nov"), a speaker, the model or a tag; `#word` must match a
/// tag exactly.
pub fn matches(r: &SessionRow, q: &str, tz: Tz, now: DateTime<Utc>) -> bool {
    let (day, time) = day_and_time(&r.started_at, tz, now);
    let shown = title_of(r);
    let mut fields: Vec<&str> = vec![
        &shown,
        &r.title,
        &r.event_title,
        &r.first_words,
        &r.id,
        &r.started_at,
        &day,
        &time,
        &r.engine,
    ];
    fields.extend(r.speakers.iter().map(String::as_str));
    fields.extend(r.tags.iter().map(String::as_str));
    q.split_whitespace().all(|w| {
        let w = w.to_lowercase();
        match w.strip_prefix('#') {
            Some(t) if !t.is_empty() => r.tags.iter().any(|x| x.to_lowercase() == t),
            _ => combo::hit(&fields, &w),
        }
    })
}

/// A session shows when what its row shows matches (`matches`), or its transcript does (`hits`).
pub fn visible(st: &State) -> Vec<&SessionRow> {
    let q = query(st);
    let tz = st.sessions_ui.zone.unwrap_or(Tz::UTC);
    let now = Utc::now();
    st.sessions
        .iter()
        .filter(|r| matches(r, q, tz, now) || st.sessions_ui.hits.contains_key(&r.id))
        .collect()
}

/// Bring `hits` up to date with the query in effect through `transcript-search` (the action `ctl
/// transcript search` uses). Runs only when the query or the session list changed; a `#tag` query
/// is a tag filter, so it searches no transcript.
pub fn sync_hits(st: &mut State, engine: &Engine) {
    let q = query(st).trim().to_string();
    let key = (q.clone(), st.sessions.clone());
    if st.sessions_ui.hits_for.as_ref() == Some(&key) {
        return;
    }
    st.sessions_ui.hits.clear();
    if !q.is_empty() && !q.split_whitespace().any(|w| w.starts_with('#')) {
        if let Ok(v) = model::dispatch(
            engine,
            "transcript-search",
            json!({"query": q, "limit": u32::MAX}),
        ) {
            for h in v["hits"].as_array().into_iter().flatten() {
                if let (Some(id), Some(snip)) = (h["session"].as_str(), h["snippet"].as_str()) {
                    st.sessions_ui
                        .hits
                        .entry(id.to_string())
                        .or_insert_with(|| snip.to_string());
                }
            }
        }
    }
    st.sessions_ui.hits_for = Some(key);
}

/// Enter / save on a `session:*` input. Rename and tag go through their actions; a rejection keeps
/// the input open with the message, as settings edits do.
pub fn commit(st: &mut State, engine: &Engine) {
    let Some(e) = st.edit.clone() else { return };
    let buf = e.buf.trim().to_string();
    if e.path == EXPORT_DIR {
        st.sessions_ui.export_dir = (!buf.is_empty()).then_some(buf);
        st.sessions_ui.export_folder_context = None;
        st.edit = None;
        st.status = "Export folder updated".into();
        return;
    }
    if e.path == SEARCH {
        st.sessions_ui.query = buf;
        st.edit = None;
        return;
    }
    if e.path == SPEAKER_NAME {
        let Some(id) = st.selected.clone() else {
            st.edit = None;
            return;
        };
        let Some(speaker) = st.sessions_ui.speaker_id.clone() else {
            st.edit = None;
            return;
        };
        let name = buf;
        let result = if st.sessions_ui.speaker_global {
            rename_speaker_globally(st, engine, &speaker, &name)
        } else {
            model::dispatch(
                engine,
                "session-speaker-name",
                json!({"session": id, "speaker": speaker, "name": name}),
            )
            .map(|_| ())
        };
        match result {
            Ok(()) => {
                st.edit = None;
                st.sessions_ui.speaker_id = None;
                st.status.clear();
                st.refresh(engine);
                if let Some(selected) = st.selected.clone() {
                    st.select(engine, &selected);
                }
            }
            Err(err) => {
                st.edit = Some(Edit {
                    error: Some(err.to_string()),
                    ..e
                });
            }
        }
        return;
    }
    if e.path == BULK_TAG {
        let ids: Vec<String> = st.sessions_ui.selected.iter().cloned().collect();
        match tag_many(st, engine, &ids, &buf) {
            Ok(()) => {
                st.edit = None;
                st.status = format!("Tagged {} sessions", ids.len());
            }
            Err(error) => {
                st.edit = Some(Edit {
                    error: Some(error),
                    ..e
                })
            }
        }
        return;
    }
    let Some(id) = st.selected.clone() else {
        st.edit = None;
        return;
    };
    let res = if e.path == RENAME {
        model::dispatch(
            engine,
            "session-rename",
            json!({"session": id, "name": buf}),
        )
        .map(|_| ())
    } else {
        // Comma-separated adds several tags at once.
        buf.split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .try_for_each(|t| {
                model::dispatch(engine, "session-tag", json!({"session": id, "tag": t})).map(|_| ())
            })
    };
    match res {
        Ok(()) => {
            st.edit = None;
            st.status = String::new();
            st.refresh(engine);
        }
        Err(err) => {
            st.edit = Some(Edit {
                error: Some(err.to_string()),
                ..e
            })
        }
    }
}

fn rename_speaker_globally(
    st: &mut State,
    engine: &Engine,
    speaker: &str,
    name: &str,
) -> oats_core::config::Result<()> {
    let ids: Vec<String> = st
        .sessions
        .iter()
        .map(|session| session.id.clone())
        .collect();
    for session in ids {
        let transcript = model::dispatch(engine, "transcript-get", json!({"session": session}))?;
        let occurs = transcript["speaker_names"].get(speaker).is_some()
            || transcript["utterances"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|utterance| utterance["speaker"].as_str() == Some(speaker));
        if occurs {
            model::dispatch(
                engine,
                "session-speaker-name",
                json!({"session": session, "speaker": speaker, "name": name}),
            )?;
        }
    }
    Ok(())
}

fn open_speaker_name(
    w: &mut MainWindow,
    speaker: &str,
    label: &str,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) {
    w.state.sessions_ui.speaker_id = Some(speaker.to_string());
    w.state.sessions_ui.speaker_global = false;
    open(w, SPEAKER_NAME, label, window, cx);
}

pub(super) fn export(w: &mut MainWindow, format: &str, session: Option<String>) {
    let dir = w.state.sessions_ui.export_dir.clone();
    match model::dispatch(
        &w.engine,
        "session-export-files",
        json!({"session": session, "format": format, "dir": dir}),
    ) {
        Ok(v) => {
            let count = v["count"].as_u64().unwrap_or(0);
            w.state.status = format!(
                "Exported {count} session{} as {}",
                if count == 1 { "" } else { "s" },
                format.to_uppercase()
            );
        }
        Err(e) => w.state.status = e.to_string(),
    }
    w.state.refresh(&w.engine);
}

pub fn untag(st: &mut State, engine: &Engine, id: &str, tag: &str) {
    st.act(
        engine,
        "session-tag",
        json!({"session": id, "tag": tag, "remove": true}),
    );
}

/// Select or extend a Sessions row selection using the click modifiers.
pub fn select_row(st: &mut State, id: &str, shift: bool, toggle: bool) {
    let rows = visible(st);
    if shift {
        let Some(anchor) = st.sessions_ui.selection_anchor.as_deref() else {
            st.sessions_ui.selected.insert(id.to_string());
            st.sessions_ui.selection_anchor = Some(id.to_string());
            return;
        };
        let anchor_at = rows.iter().position(|row| row.id == anchor);
        let target_at = rows.iter().position(|row| row.id == id);
        if let (Some(anchor_at), Some(target_at)) = (anchor_at, target_at) {
            let (start, end) = if anchor_at <= target_at {
                (anchor_at, target_at)
            } else {
                (target_at, anchor_at)
            };
            let range: Vec<String> = rows[start..=end].iter().map(|row| row.id.clone()).collect();
            st.sessions_ui.selected.clear();
            st.sessions_ui.selected.extend(range);
        }
    } else if toggle {
        if !st.sessions_ui.selected.remove(id) {
            st.sessions_ui.selected.insert(id.to_string());
        }
        st.sessions_ui.selection_anchor = Some(id.to_string());
    } else {
        st.sessions_ui.selected.clear();
        st.sessions_ui.selected.insert(id.to_string());
        st.sessions_ui.selection_anchor = Some(id.to_string());
    }
}

/// Apply comma-separated tags to every selected session.
pub fn tag_many(st: &mut State, engine: &Engine, ids: &[String], tags: &str) -> Result<(), String> {
    for id in ids {
        for tag in tags.split(',').map(str::trim).filter(|tag| !tag.is_empty()) {
            if let Err(error) =
                model::dispatch(engine, "session-tag", json!({"session": id, "tag": tag}))
            {
                st.refresh(engine);
                return Err(error.to_string());
            }
        }
    }
    st.refresh(engine);
    Ok(())
}

/// Move each selected session to trash and remember successful moves for Undo.
pub fn trash_many(st: &mut State, engine: &Engine, ids: &[String]) -> Result<(), String> {
    st.sessions_ui.undo_trash.clear();
    let can_undo = engine.snapshot().config.sessions.delete_mode == DeleteMode::Trash
        && oats_core::sessions::TRASH_LISTING;
    for id in ids {
        if let Err(error) = model::dispatch(
            engine,
            "session-delete",
            json!({"session": id, "confirm": true}),
        ) {
            st.sessions_ui.selected.remove(id);
            st.refresh(engine);
            return Err(error.to_string());
        }
        if can_undo {
            st.sessions_ui.undo_trash.push(id.clone());
        }
    }
    st.sessions_ui.selected.clear();
    st.sessions_ui.selection_anchor = None;
    st.refresh(engine);
    Ok(())
}

/// Restore the sessions moved by the most recent bulk trash action.
pub fn undo_trash(st: &mut State, engine: &Engine) -> Result<(), String> {
    let ids = st.sessions_ui.undo_trash.clone();
    for (index, id) in ids.iter().enumerate() {
        if let Err(error) = model::dispatch(engine, "trash-restore", json!({"session": id})) {
            st.sessions_ui.undo_trash = ids[index..].to_vec();
            st.refresh(engine);
            return Err(error.to_string());
        }
    }
    st.sessions_ui.undo_trash.clear();
    st.refresh(engine);
    Ok(())
}

/// Export every selected session using the configured export directory.
pub fn export_many(
    engine: &Engine,
    ids: &[String],
    format: &str,
    dir: Option<String>,
) -> Result<(), String> {
    for id in ids {
        model::dispatch(
            engine,
            "session-export-files",
            json!({"session": id, "format": format, "dir": dir.clone()}),
        )
        .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// The Delete button. With `sessions.confirm_delete` on, the first press arms it and the second
/// sends `confirm=true`; where it goes (trash or gone) is `sessions.delete_mode`.
pub fn delete(st: &mut State, engine: &Engine, id: &str) {
    let needs = engine.snapshot().config.sessions.confirm_delete;
    if needs && st.sessions_ui.confirm.as_deref() != Some(id) {
        st.sessions_ui.confirm = Some(id.to_string());
        return;
    }
    st.sessions_ui.confirm = None;
    match model::dispatch(
        engine,
        "session-delete",
        json!({"session": id, "confirm": true}),
    ) {
        Ok(v) => {
            if st.selected.as_deref() == Some(id) {
                st.selected = None;
                st.transcript.clear();
                st.edit = None;
            }
            st.status = format!("Deleted {id} ({})", v["mode"].as_str().unwrap_or("?"));
        }
        Err(e) => st.status = e.to_string(),
    }
    st.refresh(engine);
}

/// `session-transcribe` finished: say how it went, reload the list and the shown transcript.
pub fn transcribed(
    st: &mut State,
    engine: &Engine,
    id: &str,
    res: oats_core::config::Result<serde_json::Value>,
) {
    st.sessions_ui.transcribing = None;
    if res.is_err() {
        st.sessions_ui.failed.insert(id.to_string());
    } else {
        st.sessions_ui.failed.remove(id);
    }
    st.status = match res {
        Ok(v) => format!(
            "Transcribed {id} ({})",
            kit::count(
                v["summary"]["utterance_count"].as_u64().unwrap_or(0),
                "line"
            )
        ),
        Err(e) => e.to_string(),
    };
    st.refresh(engine);
    if st.selected.as_deref() == Some(id) {
        let status = std::mem::take(&mut st.status);
        st.select(engine, id);
        if st.status.is_empty() {
            st.status = status;
        }
    }
}

/// The Transcribe button: the ASR runs over the whole recording, so off the UI thread.
pub(crate) fn transcribe(this: &mut MainWindow, id: String, cx: &mut Context<MainWindow>) {
    if this.state.sessions_ui.transcribing.is_some() {
        return;
    }
    this.state.sessions_ui.transcribing = Some(id.clone());
    this.state.status = format!("Transcribing {id}…");
    cx.notify();
    let engine = Arc::clone(&this.engine);
    cx.spawn(async move |view, cx| {
        let (eng, sid) = (Arc::clone(&engine), id.clone());
        let res = cx
            .background_executor()
            .spawn(
                async move { model::dispatch(&eng, "session-transcribe", json!({"session": sid})) },
            )
            .await;
        let _ = view.update(cx, |v, cx| {
            transcribed(&mut v.state, &v.engine, &id, res);
            cx.notify();
        });
    })
    .detach();
}

fn chip(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    kind: Kind,
    cx: &mut Context<MainWindow>,
    f: impl Fn(&mut MainWindow, &mut Window, &mut Context<MainWindow>) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let id: SharedString = id.into();
    let sel = id.to_string();
    kit::button(id, label, kind, Size::Sm, true)
        .debug_selector(|| sel)
        .on_click(cx.listener(move |this, _, window, cx| f(this, window, cx)))
}

/// Open a `session:*` input seeded with `seed` and give the window the keyboard.
fn open(
    w: &mut MainWindow,
    path: &'static str,
    seed: &str,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) {
    w.state.begin_edit(path, seed);
    if let Some(f) = &w.focus {
        f.focus(window, cx);
    }
    cx.notify();
}

fn export_action(
    this: &mut MainWindow,
    format: &str,
    session: Option<&str>,
    ids: Option<&[String]>,
) {
    if let Some(ids) = ids {
        this.state.status = match export_many(
            &this.engine,
            ids,
            format,
            this.state.sessions_ui.export_dir.clone(),
        ) {
            Ok(()) => format!(
                "Exported {} sessions as {}",
                ids.len(),
                export_format_name(format)
            ),
            Err(error) => error,
        };
    } else if let Some(session) = session {
        export(this, format, Some(session.to_string()));
    }
}

fn export_format_name(format: &str) -> &'static str {
    match format {
        "markdown" => "Markdown",
        "srt" => "SRT",
        _ => "plain text",
    }
}

/// A compact export trigger and its format/folder menu. An unset override is passed through so
/// exports use `sessions.export_dir` from Settings.
fn export_control(
    w: &MainWindow,
    cx: &mut Context<MainWindow>,
    id: &'static str,
    session: Option<String>,
    ids: Option<Vec<String>>,
) -> AnyElement {
    let menu_open = w.state.sessions_ui.export_menu.as_deref() == Some(id);
    let mut control = div().relative().flex_none().child(
        kit::button(id, "Export ▾", Kind::Primary, Size::Sm, true).on_click(cx.listener(
            move |this, _, _, cx| {
                let menu = &mut this.state.sessions_ui.export_menu;
                *menu = if menu.as_deref() == Some(id) {
                    None
                } else {
                    Some(id.into())
                };
                cx.notify();
            },
        )),
    );
    if menu_open {
        let formats = [
            ("markdown", "Markdown"),
            ("srt", "SRT"),
            ("txt", "Plain text"),
        ];
        let items = formats.into_iter().map(|(format, label)| {
            let session = session.clone();
            let ids = ids.clone();
            kit::menu_item(format!("{id}-{format}"), label, false).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.state.sessions_ui.export_menu = None;
                    export_action(this, format, session.as_deref(), ids.as_deref());
                    cx.notify();
                },
            ))
        });
        let choose_folder = kit::menu_item(format!("{id}-folder"), "Choose folder…", false)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.state.sessions_ui.export_menu = None;
                this.state.sessions_ui.export_folder_context = Some(id.into());
                let configured = this.engine.snapshot().config.sessions.export_dir.clone();
                let seed = this
                    .state
                    .sessions_ui
                    .export_dir
                    .clone()
                    .unwrap_or(configured);
                open(this, EXPORT_DIR, &seed, window, cx);
            }));
        control = control.child(
            div().absolute().top(px(34.)).left_0().child(deferred(
                anchored().child(
                    kit::menu()
                        .id(format!("{id}-menu"))
                        .children(items)
                        .child(choose_folder),
                ),
            )),
        );
    }
    control.into_any_element()
}

/// A text box: shows the open buffer with a caret, else `shown` (or `hint` dimmed when empty).
fn input(
    w: &MainWindow,
    path: &'static str,
    shown: &str,
    hint: &str,
    seed: String,
    cx: &mut Context<MainWindow>,
) -> AnyElement {
    let t = theme::current();
    let editing = w.state.edit.as_ref().filter(|e| e.path == path);
    let (text, colour) = match editing {
        Some(e) => (edit_text(e).into_any_element(), t.text),
        None if shown.is_empty() => (clipped(hint.to_string()).into_any_element(), t.faint),
        None => (clipped(shown.to_string()).into_any_element(), t.text),
    };
    let mut field = kit::field(format!("input-{path}"), editing.is_some())
        .flex_1()
        .text_color(rgb(colour))
        .on_click(cx.listener(move |this, _, window, cx| open(this, path, &seed, window, cx)));
    if path == SEARCH {
        field = field.child(kit::icon(Icon::Search, t.dim).size(px(14.)));
    }
    let mut row = div()
        .flex()
        .gap(px(6.))
        .items_center()
        .min_w_0()
        .child(field.child(text));
    // The search filters as it is typed: its only affordance is the clear chip beside it.
    if editing.is_some() && path != SEARCH {
        row = row
            .child(chip(
                format!("{path}-save"),
                "Save",
                Kind::Primary,
                cx,
                |this, _, cx| {
                    commit(&mut this.state, &this.engine);
                    cx.notify();
                },
            ))
            .child(chip(
                format!("{path}-cancel"),
                "Cancel",
                Kind::Secondary,
                cx,
                move |this, _, cx| {
                    this.state.cancel_edit();
                    if path == EXPORT_DIR {
                        this.state.sessions_ui.export_folder_context = None;
                    }
                    cx.notify();
                },
            ));
    }
    let mut col = div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .flex_none()
        .min_w_0()
        .child(row);
    if let Some(err) = editing.and_then(|e| e.error.clone()) {
        col = col.child(div().text_size(px(12.)).text_color(rgb(t.err)).child(err));
    }
    col.into_any_element()
}

/// The delete confirmation names the session by its title; the id follows as secondary text.
pub(crate) fn confirm_text(del_label: &str, s: &SessionRow) -> String {
    format!("{del_label} {}?", title_of(s))
}

/// What a session is called: its title, else its calendar event, else its first words, else its id.
pub(crate) fn title_of(s: &SessionRow) -> String {
    [&s.title, &s.event_title, &s.first_words]
        .into_iter()
        .map(|t| t.trim())
        .find(|t| !t.is_empty())
        .unwrap_or(&s.id)
        .to_string()
}

/// A session's day heading and start time on the display zone's clock (`ui.tz`): "Today",
/// "Yesterday", else "Mon 30 Nov" (with the year when it is not this one). An unparsable start
/// groups under its own text.
pub(crate) fn day_and_time(started_at: &str, tz: Tz, now: DateTime<Utc>) -> (String, String) {
    let Ok(at) = DateTime::parse_from_rfc3339(started_at) else {
        return (
            started_at.get(..10).unwrap_or("Undated").to_string(),
            String::new(),
        );
    };
    let at = at.with_timezone(&tz);
    let today = now.with_timezone(&tz).date_naive();
    let day = at.date_naive();
    let label = if day == today {
        "Today".to_string()
    } else if Some(day) == today.checked_sub_signed(Days::days(1)) {
        "Yesterday".to_string()
    } else if day.year() == today.year() {
        at.format("%a %-d %b").to_string()
    } else {
        at.format("%a %-d %b %Y").to_string()
    };
    (label, at.format("%H:%M").to_string())
}

/// The rows under their day headings, in list order (newest first, so one pass groups them).
pub(crate) fn groups<'r>(
    rows: &[&'r SessionRow],
    tz: Tz,
    now: DateTime<Utc>,
) -> Vec<(String, Vec<&'r SessionRow>)> {
    let mut out: Vec<(String, Vec<&SessionRow>)> = Vec::new();
    for r in rows {
        let (day, _) = day_and_time(&r.started_at, tz, now);
        match out.last_mut() {
            Some((d, rs)) if *d == day => rs.push(r),
            _ => out.push((day, vec![r])),
        }
    }
    out
}

/// A recording's length: "45s", "24m", "1h 03m".
pub(crate) fn duration_text(ms: u64) -> String {
    let secs = ms / 1000;
    let (h, m) = (secs / 3600, secs / 60 % 60);
    match (h, m) {
        (0, 0) => format!("{secs}s"),
        (0, m) => format!("{m}m"),
        (h, m) => format!("{h}h {m:02}m"),
    }
}

/// Bytes on disk in decimal units: "512 B", "120 KB", "22.8 MB", "1.2 GB".
pub(crate) fn size_text(bytes: u64) -> String {
    let b = bytes as f64;
    match bytes {
        0..1_000 => format!("{bytes} B"),
        1_000..1_000_000 => format!("{:.0} KB", b / 1e3),
        1_000_000..1_000_000_000 => format!("{:.1} MB", b / 1e6),
        _ => format!("{:.1} GB", b / 1e9),
    }
}

/// A compact speaker count for the row. None when the session has no transcript.
pub(crate) fn speakers_text(names: &[String]) -> Option<String> {
    match names {
        [] => None,
        [one] => Some(one.clone()),
        all => Some(format!("{} people", all.len())),
    }
}

/// A one-line run of dim text that shrinks to an ellipsis.
fn clipped(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .min_w_0()
        .overflow_hidden()
        .text_ellipsis()
        .whitespace_nowrap()
        .child(text.into())
}

/// Clamp a list width percent to `ui.sessions_list_width`'s range, so a drag (or a hand-edited
/// value) can neither squeeze the list nor push the transcript pane off screen.
pub(crate) fn list_width(percent: u32) -> u32 {
    match oats_core::config::keys::find("ui.sessions_list_width").map(|k| &k.kind) {
        Some(oats_core::config::keys::Kind::Int { min, max }) => {
            let lo = u32::try_from(*min).unwrap_or(0);
            let hi = u32::try_from(*max).unwrap_or(u32::MAX);
            percent.clamp(lo, hi)
        }
        _ => percent,
    }
}

/// The status chip: quiet when recorded, warn while transcribing, err when it failed.
fn status_chip(st: Status) -> gpui::Div {
    let t = theme::current();
    let (fg, bg) = match st {
        Status::Recorded => (t.ok, t.raised),
        Status::Transcribing => (t.warn, t.warn_soft),
        Status::Failed => (t.err, t.rec_soft),
    };
    kit::pill(st.label(), fg, bg)
}

/// One session row: title, wrapping tags and concise metadata, with status and size at right.
fn session_row(
    w: &MainWindow,
    s: &SessionRow,
    when: String,
    words: &[String],
    cx: &mut Context<MainWindow>,
) -> AnyElement {
    let t = theme::current();
    let sel = w.state.selected.as_deref() == Some(s.id.as_str());
    let dot = || div().flex_none().text_color(rgb(t.faint)).child("·");
    let mut meta = div()
        .flex()
        .flex_nowrap()
        .overflow_hidden()
        .gap(px(6.))
        .min_w_0()
        .text_size(theme::meta_size(&t))
        .text_color(rgb(t.dim))
        .child(div().flex_none().child(when));
    if let Some(ms) = s.duration_ms {
        meta = meta
            .child(dot())
            .child(div().flex_none().child(duration_text(ms)));
    }
    // A transcript hit says why the row matched; otherwise the speakers.
    let middle = w
        .state
        .sessions_ui
        .hits
        .get(&s.id)
        .cloned()
        .or_else(|| speakers_text(&s.speakers));
    if let Some(m) = middle {
        meta = meta.child(dot()).child(
            div()
                .debug_selector(|| format!("session-speakers-{}", s.id))
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(m),
        );
    }
    let (title_sel, row_sel) = (
        format!("session-title-{}", s.id),
        format!("session-{}", s.id),
    );
    let id = s.id.clone();
    let bulk_id = id.clone();
    let bulk_sel = w.state.sessions_ui.selected.contains(&s.id);
    kit::row(row_sel.clone(), sel || bulk_sel)
        .debug_selector(|| row_sel)
        .py(theme::row_pad(&t))
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_start()
                .gap(px(8.))
                .child({
                    let control_id = SharedString::from(format!("session-bulk-{}", s.id));
                    let mark = if bulk_sel { "✓" } else { "" };
                    let accent = rgb(t.accent);
                    let ink = rgb(t.accent_ink);
                    let border = if bulk_sel { t.accent } else { t.line2 };
                    div()
                        .id(control_id)
                        .debug_selector(|| format!("session-bulk-{}", s.id))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(20.))
                        .corners(theme::Radius::Control)
                        .outline(border)
                        .bg(if bulk_sel { accent } else { rgb(t.surface) })
                        .text_color(if bulk_sel { ink } else { rgb(t.dim) })
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .child(mark)
                        .when(w.state.sessions_ui.selected.is_empty() && !bulk_sel, |e| {
                            e.opacity(0.).hover(|e| e.opacity(1.))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.state.sessions_ui.selected.contains(&bulk_id) {
                                this.state.sessions_ui.selected.remove(&bulk_id);
                            } else {
                                this.state.sessions_ui.selected.insert(bulk_id.clone());
                            }
                            this.state.sessions_ui.selection_anchor = Some(bulk_id.clone());
                            cx.stop_propagation();
                            cx.notify();
                        }))
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.))
                        .child(
                            div().flex().min_h(px(22.)).min_w_0().child(
                                clipped(title_of(s))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(t.text))
                                    .debug_selector(|| title_sel),
                            ),
                        )
                        .when(!s.tags.is_empty(), |d| {
                            d.child(div().flex().flex_wrap().gap(px(4.)).min_w_0().children(
                                s.tags.iter().map(|tag| {
                                    let hit = words
                                        .iter()
                                        .any(|w| !w.is_empty() && tag.to_lowercase().contains(w));
                                    kit::tag(tag.clone(), hit)
                                }),
                            ))
                        })
                        .child(meta),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .items_end()
                .gap(px(4.))
                .child(status_chip(status(s, &w.state.sessions_ui)))
                .child(
                    kit::mono(size_text(s.size_bytes))
                        .text_size(theme::meta_size(&t))
                        .text_color(rgb(t.faint)),
                ),
        )
        .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
            let modifiers = event.modifiers();
            let multi = modifiers.platform || modifiers.control;
            if modifiers.shift || multi {
                select_row(&mut this.state, &id, modifiers.shift, multi);
                cx.notify();
                return;
            }
            this.state.sessions_ui.selected.clear();
            this.state.sessions_ui.selection_anchor = None;
            if this
                .state
                .edit
                .as_ref()
                .is_some_and(|e| e.path != SEARCH && is_ours(e.path))
            {
                this.state.cancel_edit();
            }
            this.state.sessions_ui.confirm = None;
            this.state.select(&this.engine, &id);
            cx.notify();
        }))
        .into_any_element()
}

/// A day heading: dim, on the window colour so it can sit over the rows it heads.
fn day_head(day: impl Into<SharedString>) -> gpui::Div {
    let t = theme::current();
    kit::section(day).bg(rgb(t.bg))
}

fn list(w: &MainWindow, cx: &mut Context<MainWindow>) -> AnyElement {
    let t = theme::current();
    let q = query(&w.state).to_string();
    let rows = visible(&w.state);
    let selected: Vec<String> = w.state.sessions_ui.selected.iter().cloned().collect();
    let mut search = div().flex().flex_col().gap(px(6.)).flex_none().child(input(
        w,
        SEARCH,
        &q,
        "Filter by title, speaker, date, #tag or transcript",
        q.clone(),
        cx,
    ));
    if !q.is_empty() {
        search = search.child(
            div()
                .flex()
                .gap(px(8.))
                .items_center()
                .text_size(theme::meta_size(&t))
                .text_color(rgb(t.dim))
                .child(format!("{} of {}", rows.len(), w.state.sessions.len()))
                .child(chip(
                    "search-clear",
                    "Clear",
                    Kind::Secondary,
                    cx,
                    |this, _, cx| {
                        if this.state.edit.as_ref().is_some_and(|e| e.path == SEARCH) {
                            this.state.cancel_edit();
                        }
                        this.state.sessions_ui.query.clear();
                        cx.notify();
                    },
                )),
        );
    }
    let words: Vec<String> = q
        .split_whitespace()
        .map(|w| w.trim_start_matches('#').to_lowercase())
        .collect();
    let tz = crate::views::calendar::display_zone(&w.engine);
    let now = Utc::now();
    let days = groups(&rows, tz, now);
    let mut items = div()
        .id("sessions")
        .flex()
        .flex_col()
        .size_full()
        .overflow_y_scroll()
        .pb(px(12.))
        .track_scroll(&w.sessions_scroll);
    if rows.is_empty() {
        items = items.child(if w.state.sessions.is_empty() {
            kit::empty(
                "No sessions yet",
                "Record on the Live tab; each recording is saved here.",
            )
        } else {
            kit::empty(
                "No session matches",
                "Try fewer words, or clear the search.",
            )
        });
    }
    for (day, members) in &days {
        let mut panel = kit::panel().flex_none();
        for s in members {
            let (_, time) = day_and_time(&s.started_at, tz, now);
            let when = if time.is_empty() {
                day.clone()
            } else {
                format!("{day} {time}")
            };
            panel = panel.child(session_row(w, s, when, &words, cx));
        }
        items = items.child(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .child(day_head(day.clone()))
                .child(panel),
        );
    }
    // The sticky heading: once the list scrolls, the day of the topmost group stays pinned over
    // it (GPUI has no position: sticky; the scroll notifies the view, so it follows).
    let scrolled = w.sessions_scroll.offset().y < px(0.);
    let pinned = days
        .get(w.sessions_scroll.top_item())
        .filter(|_| scrolled)
        .map(|(day, _)| {
            day_head(day.clone())
                .outline_b(t.line)
                .debug_selector(|| "sessions-sticky-day".into())
        });
    let percent = list_width(
        w.state
            .sessions_ui
            .list_width
            .unwrap_or(w.engine.snapshot().config.ui.sessions_list_width),
    );
    // A fixed share of the split: never grown by a long title or the filter hint (min_w_0 and
    // overflow_hidden), so the transcript pane always keeps the rest.
    let mut list = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .w(DefiniteLength::Fraction(percent as f32 / 100.))
        .flex_none()
        .min_w_0()
        .overflow_hidden()
        .min_h_0()
        .child(search);
    if !selected.is_empty() {
        let ids_for_trash = selected.clone();
        let ids_for_export = selected.iter().cloned().collect::<Vec<_>>();
        let label = delete_label(w.engine.snapshot().config.sessions.delete_mode);
        list = list.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .text_size(theme::meta_size(&t))
                .text_color(rgb(t.dim))
                .child(format!("{} selected", selected.len()))
                .child(chip(
                    "sessions-select-all",
                    "Select all",
                    Kind::Secondary,
                    cx,
                    |this, _, cx| {
                        this.state.sessions_ui.selected = visible(&this.state)
                            .iter()
                            .map(|row| row.id.clone())
                            .collect();
                        cx.notify();
                    },
                ))
                .child(chip(
                    "sessions-bulk-tag",
                    "Tag",
                    Kind::Secondary,
                    cx,
                    move |this, window, cx| open(this, BULK_TAG, "", window, cx),
                ))
                .child(chip(
                    "sessions-bulk-trash",
                    label,
                    Kind::Danger,
                    cx,
                    move |this, _, cx| {
                        match trash_many(&mut this.state, &this.engine, &ids_for_trash) {
                            Ok(()) => {
                                this.state.status =
                                    format!("Moved {} sessions to trash", ids_for_trash.len())
                            }
                            Err(error) => this.state.status = error,
                        }
                        cx.notify();
                    },
                ))
                .child(export_control(w, cx, "bulk", None, Some(ids_for_export)))
                .child(chip(
                    "sessions-bulk-clear",
                    "Clear",
                    Kind::Secondary,
                    cx,
                    |this, _, cx| {
                        this.state.sessions_ui.selected.clear();
                        this.state.sessions_ui.selection_anchor = None;
                        cx.notify();
                    },
                )),
        );
        if w.state
            .edit
            .as_ref()
            .is_some_and(|edit| edit.path == EXPORT_DIR)
            && w.state.sessions_ui.export_folder_context.as_deref() == Some("bulk")
        {
            list = list.child(input(
                w,
                EXPORT_DIR,
                w.state.sessions_ui.export_dir.as_deref().unwrap_or(""),
                "Export folder",
                w.state.sessions_ui.export_dir.clone().unwrap_or_default(),
                cx,
            ));
        }
    } else if !w.state.sessions_ui.undo_trash.is_empty() {
        list = list.child(chip(
            "sessions-undo-trash",
            "Undo trash",
            Kind::Secondary,
            cx,
            |this, _, cx| {
                match undo_trash(&mut this.state, &this.engine) {
                    Ok(()) => this.state.status = "Restored trashed sessions".into(),
                    Err(error) => this.state.status = error,
                }
                cx.notify();
            },
        ));
    }
    if !selected.is_empty() && !w.state.sessions_ui.undo_trash.is_empty() {
        list = list.child(chip(
            "sessions-undo-trash",
            "Undo trash",
            Kind::Secondary,
            cx,
            |this, _, cx| {
                match undo_trash(&mut this.state, &this.engine) {
                    Ok(()) => this.state.status = "Restored trashed sessions".into(),
                    Err(error) => this.state.status = error,
                }
                cx.notify();
            },
        ));
    }
    if w.state
        .edit
        .as_ref()
        .is_some_and(|edit| edit.path == BULK_TAG)
    {
        list = list.child(input(
            w,
            BULK_TAG,
            "",
            "tag (comma-separated for several)",
            String::new(),
            cx,
        ));
    }
    list.child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .children(pinned)
            .child(items),
    )
    .into_any_element()
}

/// The delete button's label. Where the app cannot list the OS trash (macOS: no Trash tab) it
/// names the Finder Trash, the only place a trashed session can be put back from.
pub fn delete_label(mode: DeleteMode) -> &'static str {
    match mode {
        DeleteMode::Trash if oats_core::sessions::TRASH_LISTING => "Move to trash",
        DeleteMode::Trash => "Move to Finder Trash",
        DeleteMode::Remove => "Delete",
    }
}

/// Title, rename, tags and delete for the selected session.
fn manage(w: &MainWindow, s: &SessionRow, cx: &mut Context<MainWindow>) -> AnyElement {
    let t = theme::current();
    let cfg = w.engine.snapshot();
    let del_label = delete_label(cfg.config.sessions.delete_mode);
    let armed = w.state.sessions_ui.confirm.as_deref() == Some(s.id.as_str());
    let (id, id2) = (s.id.clone(), s.id.clone());
    let mut actions = div()
        .flex()
        .flex_wrap()
        .gap(px(8.))
        .items_center()
        .child(chip("session-rename", "Rename", Kind::Secondary, cx, {
            let seed = s.title.clone();
            move |this, window, cx| open(this, RENAME, &seed, window, cx)
        }))
        .child(chip(
            "session-tag-add",
            "Tag",
            Kind::Secondary,
            cx,
            |this, window, cx| open(this, TAG, "", window, cx),
        ))
        .child(chip(
            "session-delete",
            if armed { "Confirm" } else { del_label },
            Kind::Danger,
            cx,
            move |this, _, cx| {
                delete(&mut this.state, &this.engine, &id);
                cx.notify();
            },
        ));
    actions = actions.child(export_control(w, cx, "detail", Some(s.id.clone()), None));
    if s.utterances == 0 {
        let busy = w.state.sessions_ui.transcribing.as_deref() == Some(s.id.as_str());
        let sid = s.id.clone();
        actions = actions.child(chip(
            "session-transcribe",
            if busy {
                "Transcribing…"
            } else {
                "Transcribe"
            },
            Kind::Primary,
            cx,
            move |this, _, cx| transcribe(this, sid.clone(), cx),
        ));
    }
    if armed {
        actions = actions
            .child(
                div()
                    .debug_selector(|| "delete-confirm-text".into())
                    .text_size(px(13.))
                    .text_color(rgb(t.err))
                    .child(confirm_text(del_label, s)),
            )
            .children((!s.title.is_empty()).then(|| {
                div()
                    .debug_selector(|| "delete-confirm-id".into())
                    .font_family(theme::mono())
                    .text_size(px(12.))
                    .text_color(rgb(t.dim))
                    .child(format!("({id2})"))
            }))
            .child(chip(
                "session-delete-cancel",
                "Cancel",
                Kind::Secondary,
                cx,
                |this, _, cx| {
                    this.state.sessions_ui.confirm = None;
                    cx.notify();
                },
            ));
    }
    let tags = div()
        .flex()
        .flex_wrap()
        .gap(px(5.))
        .children(s.tags.iter().map(|tg| {
            let (sid, tag) = (s.id.clone(), tg.clone());
            let sel = format!("tag-{}-{tg}", s.id);
            div()
                .id(SharedString::from(sel.clone()))
                .debug_selector(|| sel)
                .cursor_pointer()
                .child(kit::tag(format!("{tg}  ×"), true))
                .on_click(cx.listener(move |this, _, _, cx| {
                    untag(&mut this.state, &this.engine, &sid, &tag);
                    cx.notify();
                }))
        }));
    let labels = w.transcript_labels();
    let speakers = w
        .state
        .transcript
        .iter()
        .map(|line| line.speaker.clone())
        .collect::<BTreeSet<_>>();
    let editing_speaker = w
        .state
        .edit
        .as_ref()
        .is_some_and(|e| e.path == SPEAKER_NAME);
    let active_speaker = w.state.sessions_ui.speaker_id.as_deref();
    let speaker_controls = div()
        .flex()
        .flex_wrap()
        .gap(px(5.))
        .items_center()
        .child(kit::mono("Speakers"))
        .children(speakers.into_iter().map(|speaker| {
            let label = labels
                .get(&speaker)
                .cloned()
                .unwrap_or_else(|| speaker.to_string());
            let color = theme::current().speaker(&speaker);
            let selector = format!("speaker-chip-{speaker}");
            let edit = active_speaker == Some(speaker.as_str()) && editing_speaker;
            let chip = div()
                .flex()
                .items_center()
                .gap(px(3.))
                .px(px(7.))
                .h(px(26.))
                .corners(theme::Radius::Pill)
                .bg(rgb(theme::current().rec_soft))
                .text_color(rgb(color))
                .font_family(theme::mono())
                .text_size(px(12.))
                .when(edit, |d| {
                    d.child(input(
                        w,
                        SPEAKER_NAME,
                        "",
                        "Speaker name",
                        w.state
                            .edit
                            .as_ref()
                            .map(|edit| edit.buf.clone())
                            .unwrap_or_default(),
                        cx,
                    ))
                    .child(chip(
                        "speaker-rename-global",
                        if w.state.sessions_ui.speaker_global {
                            "✓ Rename across all sessions"
                        } else {
                            "Rename across all sessions"
                        },
                        if w.state.sessions_ui.speaker_global {
                            Kind::Primary
                        } else {
                            Kind::Secondary
                        },
                        cx,
                        |this, _, cx| {
                            this.state.sessions_ui.speaker_global =
                                !this.state.sessions_ui.speaker_global;
                            cx.notify();
                        },
                    ))
                })
                .when(!edit, |d| {
                    d.child(label.clone()).child(
                        div()
                            .id(SharedString::from(format!("speaker-edit-{speaker}")))
                            .cursor_pointer()
                            .text_color(rgb(color))
                            .child("✎")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                open_speaker_name(this, &speaker, &label, window, cx)
                            })),
                    )
                });
            chip.debug_selector(|| selector)
        }));
    let editing = w.state.edit.as_ref().map(|e| e.path);
    let full_title = title_of(s);
    let mut col = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .flex_none()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .id("session-detail-title")
                        .tooltip({
                            let title = full_title.clone();
                            move |_, cx| cx.new(|_| TitleTooltip(title.clone())).into()
                        })
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(full_title),
                )
                .child(
                    kit::mono(format!("{}  ·  {}", s.id, s.started_at))
                        .text_size(px(12.))
                        .text_color(rgb(t.dim)),
                ),
        )
        .child(actions)
        .child(tags)
        .child(speaker_controls);
    if editing == Some(EXPORT_DIR)
        && w.state.sessions_ui.export_folder_context.as_deref() == Some("detail")
    {
        col = col.child(input(
            w,
            EXPORT_DIR,
            w.state.sessions_ui.export_dir.as_deref().unwrap_or(""),
            "Export folder (default from Settings)",
            w.state.sessions_ui.export_dir.clone().unwrap_or_default(),
            cx,
        ));
    }
    if editing == Some(RENAME) {
        col = col.child(input(w, RENAME, "", "New title", s.title.clone(), cx));
    }
    if editing == Some(TAG) {
        col = col.child(input(
            w,
            TAG,
            "",
            "tag (comma-separated for several)",
            String::new(),
            cx,
        ));
    }
    col.into_any_element()
}

pub fn render(w: &MainWindow, cx: &mut Context<MainWindow>) -> AnyElement {
    let selected = w
        .state
        .selected
        .as_deref()
        .and_then(|id| w.state.sessions.iter().find(|s| s.id == id))
        .cloned();
    let mut head = kit::head("Sessions").child(div().flex_1());
    if Tab::shown().contains(&Tab::Trash) {
        head = head.child(
            kit::button(
                "sessions-trash",
                "Recently deleted",
                Kind::Secondary,
                Size::Md,
                true,
            )
            .on_click(cx.listener(|this, _, _, cx| this.switch_tab(Tab::Trash, cx))),
        );
    }
    let mut detail = div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_hidden();
    if let Some(s) = &selected {
        detail = detail.child(manage(w, s, cx));
        let player = w.session_player.as_ref().filter(|p| p.session == s.id);
        let playing = player.is_some_and(|p| !p.sink.is_paused() && !p.sink.empty());
        let position = player.map_or(Duration::ZERO, |p| p.sink.get_pos());
        let session_id = s.id.clone();
        detail = detail.child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    kit::button(
                        "session-playback-toggle",
                        if playing { "Pause" } else { "Play" },
                        Kind::Secondary,
                        Size::Md,
                        true,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_session_playback(&session_id, cx);
                    })),
                )
                .child(kit::mono(crate::state::fmt_elapsed(
                    position.as_millis() as u64
                )))
                .child(
                    div()
                        .text_color(rgb(theme::current().dim))
                        .child("Click a transcript line to seek"),
                ),
        );
    }
    let transcript = div()
        .id("transcript")
        .focusable()
        .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
            if this
                .keymap()
                .matches("session-playback-toggle", &event.keystroke)
            {
                if let Some(session) = this.state.selected.clone() {
                    this.toggle_session_playback(&session, cx);
                    cx.stop_propagation();
                }
            }
        }))
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(&w.transcript_scroll)
        .py(px(8.));
    let transcript = if w.state.selected.is_none() {
        transcript.child(kit::empty(
            "Select a session",
            "Pick one on the left to read its transcript.",
        ))
    } else {
        let labels = w.transcript_labels();
        let current = w
            .session_player
            .as_ref()
            .filter(|p| {
                w.state.selected.as_deref() == Some(p.session.as_str()) && !p.sink.is_paused()
            })
            .map(|p| p.sink.get_pos().as_secs_f64());
        if let Some(now) = current {
            if let Some(index) = line_at(&w.state.transcript, now) {
                w.transcript_scroll.scroll_to_item(index);
            }
        }
        let mut lines = div().flex().flex_col().gap(px(2.)).w_full().max_w(px(860.));
        if w.state.transcript.is_empty() {
            lines = lines.child(
                div()
                    .text_color(rgb(theme::current().dim))
                    .child("Empty transcript."),
            );
        } else {
            for (i, line) in w.state.transcript.iter().enumerate() {
                let at = line.start;
                let active =
                    current.is_some_and(|now| line_at(&w.state.transcript, now) == Some(i));
                let seek_id = w.state.selected.clone().unwrap_or_default();
                let timestamp = at.unwrap_or(0.0).max(0.0);
                let t = theme::current();
                lines = lines.child(
                    div()
                        .id(SharedString::from(format!("transcript-line-{i}")))
                        .flex()
                        .items_start()
                        .gap(px(10.))
                        .w_full()
                        .px(px(12.))
                        .py(px(7.))
                        .rounded(px(6.))
                        .when(active, |d| d.bg(rgb(t.accent_soft)))
                        .child(
                            kit::mono(
                                at.map(|s| crate::state::fmt_elapsed((s.max(0.) * 1000.) as u64))
                                    .unwrap_or_default(),
                            )
                            .w(px(48.))
                            .flex_none()
                            .pt(px(5.))
                            .text_size(px(11.))
                            .text_color(rgb(t.faint)),
                        )
                        .child(
                            div()
                                .w(px(w.speaker_width()))
                                .flex_none()
                                .text_color(rgb(t.speaker(&line.speaker)))
                                .font_family(theme::mono())
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(
                                    labels
                                        .get(&line.speaker)
                                        .cloned()
                                        .unwrap_or_else(|| line.speaker.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_color(rgb(t.text))
                                .child(line.text.clone()),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.seek_session_playback(
                                &seek_id,
                                Duration::from_secs_f64(timestamp),
                                cx,
                            );
                        })),
                );
            }
        }
        transcript.child(lines)
    };
    detail = detail.child(kit::panel().flex_1().min_h_0().child(transcript));
    let split = div()
        .id("sessions-split")
        .flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .on_drag_move::<SplitHandle>(cx.listener(
            |this, event: &DragMoveEvent<SplitHandle>, _, cx| {
                let width = event.bounds.size.width;
                if width > px(0.) {
                    let position = event.event.position.x - event.bounds.left();
                    let percent = ((position / width) * 100.).round() as u32;
                    this.state.sessions_ui.list_width = Some(list_width(percent));
                    cx.notify();
                }
            },
        ))
        .on_drop::<SplitHandle>(cx.listener(|this, _, _, cx| {
            if let Some(width) = this.state.sessions_ui.list_width {
                if this
                    .engine
                    .set("ui.sessions_list_width", &json!(width), "sessions-split")
                    .is_ok()
                {
                    this.state.sessions_ui.list_width = None;
                }
                cx.notify();
            }
        }))
        .child(list(w, cx))
        .child(
            div()
                .id("sessions-split-handle")
                .w(px(8.))
                .flex_none()
                .flex()
                .justify_center()
                .cursor_col_resize()
                .child(div().w(px(1.)).h_full().bg(rgb(theme::current().line)))
                .on_drag(SplitHandle, |_, _, _, cx| cx.new(|_| gpui::Empty)),
        )
        .child(detail);
    div()
        .flex()
        .flex_col()
        .size_full()
        .child(head)
        .child(kit::pad().flex_row().child(split))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Tab;
    use crate::testutil;
    use gpui::TestAppContext;

    #[test]
    fn playback_position_maps_to_timestamped_transcript_lines() {
        let lines = [
            crate::state::Line {
                speaker: "you".into(),
                text: "first".into(),
                start: Some(0.0),
            },
            crate::state::Line {
                speaker: "them".into(),
                text: "second".into(),
                start: Some(4.0),
            },
            crate::state::Line {
                speaker: "you".into(),
                text: "untimed".into(),
                start: None,
            },
            crate::state::Line {
                speaker: "them".into(),
                text: "third".into(),
                start: Some(9.0),
            },
        ];
        assert_eq!(line_at(&lines, 0.0), Some(0));
        assert_eq!(line_at(&lines, 3.99), Some(0));
        assert_eq!(line_at(&lines, 4.0), Some(1));
        assert_eq!(line_at(&lines, 8.99), Some(1));
        assert_eq!(line_at(&lines, 9.0), Some(3));
    }

    fn seed(dir: &std::path::Path, id: &str, title: &str, tags: &[&str]) {
        let d = dir.join("sessions").join(id);
        std::fs::create_dir_all(&d).unwrap();
        let meta =
            json!({"id": id, "title": title, "startedAt": "2026-10-27T10:00:00Z", "tags": tags});
        std::fs::write(d.join("session.json"), meta.to_string()).unwrap();
        std::fs::write(
            d.join("transcript.final.jsonl"),
            "{\"speaker\":\"you\",\"text\":\"hi\",\"timestamp\":\"2026-10-27T10:00:00Z\"}\n",
        )
        .unwrap();
    }

    fn row(title: &str, tags: &[&str]) -> SessionRow {
        SessionRow {
            id: "session_1".into(),
            title: title.into(),
            started_at: "2026-10-27T10:00:00Z".into(),
            utterances: 0,
            tags: tags.iter().map(|t| t.to_string()).collect(),
            ..Default::default()
        }
    }

    fn at(rfc3339: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(rfc3339)
            .unwrap()
            .with_timezone(&Utc)
    }

    #[test]
    fn bulk_selection_supports_toggle_and_shift_ranges_in_visible_order() {
        let mut st = State::default();
        st.sessions = ["a", "b", "c", "d"]
            .into_iter()
            .map(|id| SessionRow {
                id: id.into(),
                ..Default::default()
            })
            .collect();
        select_row(&mut st, "b", false, false);
        select_row(&mut st, "d", true, false);
        assert_eq!(
            st.sessions_ui.selected,
            ["b", "c", "d"].into_iter().map(str::to_string).collect()
        );
        select_row(&mut st, "c", false, true);
        assert_eq!(
            st.sessions_ui.selected,
            ["b", "d"].into_iter().map(str::to_string).collect()
        );
    }

    #[test]
    fn bulk_tag_export_trash_and_undo_use_engine_actions() {
        use std::collections::BTreeMap;

        let root = tempfile::tempdir_in(std::env::var_os("HOME").expect("home directory"))
            .expect("test data on the trash filesystem");
        let export = root.path().join("exports");
        let config = root.path().join("config.toml");
        let flat: BTreeMap<String, serde_json::Value> = [
            ("sessions.delete_mode".into(), json!("trash")),
            (
                "sessions.export_dir".into(),
                json!(export.to_string_lossy()),
            ),
        ]
        .into_iter()
        .collect();
        let nested = oats_core::config::resolve::nest(&flat);
        let config_value: toml::Value = serde_json::from_value(nested).unwrap();
        std::fs::write(&config, toml::to_string(&config_value).unwrap()).unwrap();
        let engine =
            oats_core::control::engine::Engine::new(oats_core::control::engine::EngineOpts {
                user_config: config,
                pack: None,
                os: "linux".into(),
                arch: "x86_64".into(),
                machine: "default".into(),
                sessions_dir: root.path().join("sessions"),
                secrets: None,
            })
            .unwrap();
        engine.set_audio_factory(testutil::fake_audio());
        seed(root.path(), "a", "Standup", &[]);
        seed(root.path(), "b", "Retro", &[]);
        let mut st = State::default();
        st.refresh(&engine);
        let ids = vec!["a".to_string(), "b".to_string()];
        tag_many(&mut st, &engine, &ids, "work, team").unwrap();
        assert!(st.sessions.iter().all(|row| row.tags == ["work", "team"]));
        export_many(&engine, &ids, "markdown", None).unwrap();
        export_many(&engine, &ids, "srt", None).unwrap();
        export_many(&engine, &ids, "txt", None).unwrap();
        let files = std::fs::read_dir(&export)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect::<Vec<_>>();
        assert!(files
            .iter()
            .any(|path| path.extension().is_some_and(|ext| ext == "md")));
        assert!(files
            .iter()
            .any(|path| path.extension().is_some_and(|ext| ext == "srt")));
        assert!(files
            .iter()
            .any(|path| path.extension().is_some_and(|ext| ext == "txt")));
        trash_many(&mut st, &engine, &ids).unwrap();
        assert!(st.sessions.is_empty());
        if oats_core::sessions::TRASH_LISTING {
            undo_trash(&mut st, &engine).unwrap();
            assert_eq!(st.sessions.len(), 2);
        } else {
            assert!(st.sessions_ui.undo_trash.is_empty());
        }
    }

    #[test]
    fn search_matches_every_word_against_title_id_and_tags() {
        let now = at("2026-10-28T12:00:00Z");
        let m = |r: &SessionRow, q: &str| matches(r, q, Tz::UTC, now);
        let r = row("Weekly Standup", &["work", "team-a"]);
        assert!(m(&r, ""));
        assert!(m(&r, "standup"));
        assert!(m(&r, "WEEKLY session_1"));
        assert!(m(&r, "team"));
        assert!(m(&r, "#work"));
        assert!(!m(&r, "#team"));
        assert!(!m(&r, "standup retro"));
        assert!(m(&r, "2026-10-27"));
    }

    #[test]
    fn search_finds_speakers_the_shown_date_the_model_and_untitled_first_words() {
        let now = at("2026-10-28T12:00:00Z");
        let m = |r: &SessionRow, q: &str| matches(r, q, Tz::UTC, now);
        let r = SessionRow {
            speakers: vec!["You".into(), "Dana Scully".into()],
            engine: "parakeet-tdt".into(),
            first_words: "So the quarterly budget".into(),
            ..row("", &[])
        };
        assert!(m(&r, "dana"));
        assert!(m(&r, "yesterday 10:00"), "the relative day the row shows");
        assert!(!m(&r, "today"));
        assert!(m(&r, "parakeet"));
        assert!(
            m(&r, "quarterly"),
            "an untitled session is called by its first words"
        );
        let older = SessionRow {
            started_at: "2026-09-30T08:00:00Z".into(),
            ..r.clone()
        };
        assert!(m(&older, "wed 30 sep"));
        assert!(!m(&older, "yesterday"));
    }

    #[test]
    fn the_combobox_filter_hit_is_what_the_session_search_uses() {
        assert!(combo::hit(&["Weekly Standup", "x"], " STAND "));
        assert!(combo::hit(&["a"], ""));
        assert!(!combo::hit(&["a", "b"], "c"));
    }

    #[test]
    fn rows_are_titled_by_title_event_first_words_then_id() {
        let mut r = row("", &[]);
        assert_eq!(title_of(&r), "session_1");
        r.first_words = "  hello there ".into();
        assert_eq!(title_of(&r), "hello there");
        r.event_title = "Planning".into();
        assert_eq!(title_of(&r), "Planning");
        r.title = "Renamed".into();
        assert_eq!(title_of(&r), "Renamed");
    }

    #[test]
    fn rows_group_by_day_in_list_order() {
        let now = at("2026-12-02T12:00:00Z");
        let mk = |id: &str, start: &str| SessionRow {
            id: id.into(),
            started_at: start.into(),
            ..Default::default()
        };
        let rows = [
            mk("a", "2026-12-02T11:00:00Z"),
            mk("b", "2026-12-02T08:00:00Z"),
            mk("c", "2026-12-01T20:00:00Z"),
            mk("d", "2026-11-30T09:00:00Z"),
            mk("e", "2026-11-30T08:00:00Z"),
            mk("f", "2025-12-25T08:00:00Z"),
            mk("g", "garbage"),
        ];
        let refs: Vec<&SessionRow> = rows.iter().collect();
        let got: Vec<(String, Vec<&str>)> = groups(&refs, Tz::UTC, now)
            .into_iter()
            .map(|(d, rs)| (d, rs.iter().map(|r| r.id.as_str()).collect()))
            .collect();
        let want: Vec<(String, Vec<&str>)> = vec![
            ("Today".into(), vec!["a", "b"]),
            ("Yesterday".into(), vec!["c"]),
            ("Mon 30 Nov".into(), vec!["d", "e"]),
            ("Thu 25 Dec 2025".into(), vec!["f"]),
            ("Undated".into(), vec!["g"]),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn durations_sizes_and_speakers_read_short() {
        assert_eq!(duration_text(45_000), "45s");
        assert_eq!(duration_text(24 * 60_000 + 59_000), "24m");
        assert_eq!(duration_text(63 * 60_000), "1h 03m");
        assert_eq!(size_text(512), "512 B");
        assert_eq!(size_text(122_880), "123 KB");
        assert_eq!(size_text(23_347_200), "23.3 MB");
        assert_eq!(size_text(1_200_000_000), "1.2 GB");
        assert_eq!(speakers_text(&[]), None);
        assert_eq!(speakers_text(&["You".into()]).as_deref(), Some("You"));
        assert_eq!(
            speakers_text(&["You".into(), "Dana".into(), "Priya".into()]).as_deref(),
            Some("3 people")
        );
    }

    #[test]
    fn status_follows_the_transcribe_state() {
        let mut ui = Ui::default();
        let done = SessionRow {
            utterances: 3,
            ..row("a", &[])
        };
        let pending = SessionRow {
            pending: true,
            ..row("b", &[])
        };
        let empty = row("c", &[]);
        assert_eq!(status(&done, &ui), Status::Recorded);
        assert_eq!(status(&pending, &ui), Status::Transcribing);
        assert_eq!(status(&empty, &ui), Status::Failed);
        ui.failed.insert("session_1".into());
        assert_eq!(status(&pending, &ui), Status::Failed, "the last try failed");
        ui.transcribing = Some("session_1".into());
        assert_eq!(
            status(&empty, &ui),
            Status::Transcribing,
            "a retry is running"
        );
    }

    fn typed(st: &mut State, path: &'static str, text: &str) {
        st.begin_edit(path, "");
        for c in text.chars() {
            st.edit_key("x", Some(&c.to_string()), false);
        }
    }

    #[test]
    fn rename_tag_untag_search_and_delete_go_through_the_actions() {
        let (engine, dir) = testutil::engine(&[("sessions.delete_mode", json!("remove"))]);
        seed(dir.path(), "a", "Standup", &[]);
        seed(dir.path(), "b", "Retro", &["work"]);
        let mut st = State::default();
        st.refresh(&engine);
        st.select(&engine, "a");

        typed(&mut st, RENAME, "Daily");
        st.commit_edit(&engine);
        assert!(st.edit.is_none());
        let a = |st: &State| st.sessions.iter().find(|s| s.id == "a").cloned().unwrap();
        assert_eq!(a(&st).title, "Daily");

        typed(&mut st, TAG, "work, eng");
        st.commit_edit(&engine);
        assert_eq!(a(&st).tags, vec!["work", "eng"]);
        untag(&mut st, &engine, "a", "work");
        assert_eq!(a(&st).tags, vec!["eng"]);

        // A blank tag input adds nothing and closes.
        typed(&mut st, TAG, " ");
        st.commit_edit(&engine);
        assert!(st.edit.is_none());
        assert_eq!(a(&st).tags, vec!["eng"]);

        // Search filters live while typing and sticks after Enter.
        typed(&mut st, SEARCH, "#work");
        assert_eq!(
            visible(&st)
                .iter()
                .map(|r| r.id.as_str())
                .collect::<Vec<_>>(),
            ["b"]
        );
        st.commit_edit(&engine);
        assert_eq!(st.sessions_ui.query, "#work");
        assert_eq!(visible(&st).len(), 1);
        st.sessions_ui.query.clear();
        assert_eq!(visible(&st).len(), 2);

        // confirm_delete is on by default: first press arms, second deletes.
        delete(&mut st, &engine, "a");
        assert_eq!(st.sessions.len(), 2);
        assert_eq!(st.sessions_ui.confirm.as_deref(), Some("a"));
        delete(&mut st, &engine, "a");
        assert_eq!(
            st.sessions
                .iter()
                .map(|s| s.id.as_str())
                .collect::<Vec<_>>(),
            ["b"]
        );
        assert!(st.selected.is_none() && st.transcript.is_empty());
        assert!(st.status.starts_with("Deleted a"), "{}", st.status);
        assert!(!dir.path().join("sessions/a").exists());
    }

    #[test]
    fn speaker_names_can_be_changed_for_one_session_or_every_session_with_that_voice() {
        let (engine, dir) = testutil::engine(&[]);
        seed(dir.path(), "a", "Standup", &[]);
        seed(dir.path(), "b", "Retro", &[]);
        seed(dir.path(), "c", "One-sided", &[]);
        std::fs::write(
            dir.path()
                .join("sessions")
                .join("c")
                .join("transcript.final.jsonl"),
            "{\"speaker\":\"them\",\"text\":\"hello\"}\n",
        )
        .unwrap();
        let mut st = State::default();
        st.refresh(&engine);
        st.select(&engine, "a");
        st.sessions_ui.speaker_id = Some("you".into());

        typed(&mut st, SPEAKER_NAME, "Alex");
        commit(&mut st, &engine);
        assert_eq!(
            model::dispatch(&engine, "session-get", json!({"session":"a"})).unwrap()["metadata"]
                ["speakerNames"]["you"],
            "Alex"
        );
        assert!(
            model::dispatch(&engine, "session-get", json!({"session":"b"})).unwrap()["metadata"]
                ["speakerNames"]
                .get("you")
                .is_none()
        );
        assert_eq!(st.transcript_names["you"], "Alex");
        assert!(
            matches(&st.sessions[0], "alex", Tz::UTC, Utc::now())
                || matches(&st.sessions[1], "alex", Tz::UTC, Utc::now())
        );

        st.sessions_ui.speaker_id = Some("you".into());
        st.sessions_ui.speaker_global = true;
        typed(&mut st, SPEAKER_NAME, "Casey");
        commit(&mut st, &engine);
        for id in ["a", "b"] {
            let session = model::dispatch(&engine, "session-get", json!({"session": id})).unwrap();
            assert_eq!(
                session["metadata"]["speakerNames"]["you"], "Casey",
                "session {id}"
            );
        }
        assert!(st
            .sessions
            .iter()
            .filter(|session| session.id != "c")
            .all(|session| matches(session, "casey", Tz::UTC, Utc::now())));
        assert!(!matches(
            st.sessions
                .iter()
                .find(|session| session.id == "c")
                .unwrap(),
            "casey",
            Tz::UTC,
            Utc::now()
        ));
        assert!(
            model::dispatch(&engine, "session-get", json!({"session":"c"})).unwrap()["metadata"]
                ["speakerNames"]
                .get("you")
                .is_none()
        );
        assert_eq!(st.transcript_names["you"], "Casey");
    }

    #[test]
    fn speaker_rename_is_available_from_the_session_ui_and_keyboard_command() {
        let (engine, dir) = testutil::engine(&[]);
        seed(dir.path(), "a", "Standup", &[]);
        let mut cx = TestAppContext::single();
        let (view, cx) = cx.add_window_view(|_, _| MainWindow::new(engine.clone()));
        view.update(cx, |w, cx| {
            w.state.tab = Tab::Sessions;
            w.state.select(&w.engine, "a");
            assert_eq!(
                w.press_keys("mod-alt-r", cx).unwrap(),
                Some("sessions-rename-speaker")
            );
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("speaker-chip-you").is_some());
        assert!(cx.debug_bounds("session:speaker-name-save").is_some());
        assert!(cx.debug_bounds("speaker-rename-global").is_some());
        view.read_with(cx, |w, _| {
            assert_eq!(w.state.sessions_ui.speaker_id.as_deref(), Some("you"));
            assert_eq!(
                w.state.edit.as_ref().map(|edit| edit.path),
                Some(SPEAKER_NAME)
            );
        });
    }

    struct Says;
    impl oats_core::stt::Asr for Says {
        fn name(&self) -> &'static str {
            "says"
        }
        fn transcribe(
            &self,
            pcm: &[f32],
            _: &str,
        ) -> oats_core::config::Result<Vec<oats_core::stt::Segment>> {
            Ok(vec![oats_core::stt::Segment {
                start: 0.0,
                end: pcm.len() as f64 / 16000.0,
                text: "hello".into(),
            }])
        }
    }

    #[test]
    fn transcribe_fills_a_session_saved_without_a_transcript() {
        let (engine, dir) = testutil::engine(&[]);
        engine.set_asr_factory(Box::new(|_| Ok(Arc::new(Says))));
        let d = dir.path().join("sessions/q");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("session.json"),
            r#"{"id":"q","startedAt":"2026-10-27T10:00:00Z","transcribePending":true}"#,
        )
        .unwrap();
        let mut w = oats_audio::wav::WavWriter::create(&d.join("audio.wav"), 2, 16000).unwrap();
        let tone: Vec<f32> = (0..16000 * 3)
            .flat_map(|i| {
                let v = 0.5 * (i as f32 * 0.05).sin();
                [v, v]
            })
            .collect();
        w.write(&tone).unwrap();
        w.finish().unwrap();
        let mut st = State::default();
        st.refresh(&engine);
        st.select(&engine, "q");
        assert!(st.transcript.is_empty());
        let res = model::dispatch(&engine, "session-transcribe", json!({"session": "q"}));
        st.sessions_ui.transcribing = Some("q".into());
        transcribed(&mut st, &engine, "q", res);
        assert!(st.sessions_ui.transcribing.is_none());
        assert!(st.status.starts_with("Transcribed q"), "{}", st.status);
        assert!(st.sessions.iter().any(|s| s.id == "q" && s.utterances > 0));
        assert!(st.transcript.iter().any(|l| l.text == "hello"));
        // A second press says it already has one.
        let res = model::dispatch(&engine, "session-transcribe", json!({"session": "q"}));
        transcribed(&mut st, &engine, "q", res);
        assert!(
            st.status.contains("already has a transcript"),
            "{}",
            st.status
        );
    }

    #[test]
    fn search_also_matches_transcript_text_with_a_snippet() {
        let (engine, dir) = testutil::engine(&[]);
        seed(dir.path(), "a", "x", &[]);
        seed(dir.path(), "b", "Retro", &[]);
        // The words of the stt fixture you.wav, as a recording of it saves them.
        let said: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../tests/fixtures/stt/expected.json"),
            )
            .unwrap(),
        )
        .unwrap();
        std::fs::write(
            dir.path().join("sessions/a/transcript.final.jsonl"),
            format!("{}\n", json!({"speaker": "you", "text": said["you.wav"]})),
        )
        .unwrap();
        let mut st = State::default();
        st.refresh(&engine);
        let shown = |st: &State| visible(st).iter().map(|r| r.id.clone()).collect::<Vec<_>>();

        typed(&mut st, SEARCH, "quarterly");
        sync_hits(&mut st, &engine);
        assert_eq!(shown(&st), ["a"]);
        assert!(st.sessions_ui.hits["a"].contains("quarterly budget"));
        // Metadata and transcript matches combine; a #tag query searches no transcript.
        typed(&mut st, SEARCH, "retro");
        sync_hits(&mut st, &engine);
        assert_eq!(shown(&st), ["b"]);
        assert!(st.sessions_ui.hits.is_empty());
        typed(&mut st, SEARCH, "#quarterly");
        sync_hits(&mut st, &engine);
        assert!(shown(&st).is_empty());
        typed(&mut st, SEARCH, "");
        sync_hits(&mut st, &engine);
        assert_eq!(shown(&st).len(), 2);
    }

    #[test]
    fn delete_is_one_press_when_confirm_delete_is_off() {
        let (engine, dir) = testutil::engine(&[
            ("sessions.delete_mode", json!("remove")),
            ("sessions.confirm_delete", json!(false)),
        ]);
        seed(dir.path(), "a", "Standup", &[]);
        let mut st = State::default();
        st.refresh(&engine);
        delete(&mut st, &engine, "a");
        assert!(st.sessions.is_empty());
    }

    #[test]
    fn sessions_view_renders_with_each_input_open_and_delete_armed() {
        let (engine, dir) = testutil::engine(&[]);
        seed(dir.path(), "a", "Standup", &["work"]);
        let mut cx = TestAppContext::single();
        let (view, cx) = cx.add_window_view(|_, _| MainWindow::new(engine.clone()));
        let steps: [fn(&mut State); 5] = [
            |st| st.selected = None,
            |st| st.begin_edit(SEARCH, "stand"),
            |st| st.begin_edit(RENAME, "x"),
            |st| st.begin_edit(TAG, ""),
            |st| st.sessions_ui.confirm = Some("a".into()),
        ];
        let chips = |cx: &mut gpui::VisualTestContext| {
            [
                cx.debug_bounds("session:search-save").is_some(),
                cx.debug_bounds("session:search-cancel").is_some(),
                cx.debug_bounds("search-clear").is_some(),
            ]
        };
        for step in steps {
            view.update(cx, |v, cx| {
                v.state.tab = Tab::Sessions;
                v.state.select(&v.engine, "a");
                step(&mut v.state);
                cx.notify();
            });
            cx.run_until_parked();
        }
        view.read_with(cx, |v, _| assert_eq!(v.state.sessions.len(), 1));

        // The search box filters live: no save / cancel beside it, only the clear chip.
        view.update(cx, |v, cx| {
            v.state.sessions_ui.confirm = None;
            v.state.begin_edit(SEARCH, "stand");
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(chips(cx), [false, false, true]);
        // Rename keeps its save / cancel; opening it keeps the typed filter.
        view.update(cx, |v, cx| {
            v.state.begin_edit(RENAME, "x");
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("session:rename-save").is_some());
        view.read_with(cx, |v, _| assert_eq!(v.state.sessions_ui.query, "stand"));
        view.update(cx, |v, cx| {
            v.state.cancel_edit();
            v.state.sessions_ui.query.clear();
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(chips(cx), [false, false, false]);
    }

    #[test]
    fn delete_label_names_the_finder_trash_where_the_app_has_no_trash_tab() {
        let trash = delete_label(DeleteMode::Trash);
        if oats_core::sessions::TRASH_LISTING {
            assert_eq!(trash, "Move to trash");
        } else {
            assert_eq!(trash, "Move to Finder Trash");
        }
        assert_eq!(
            Tab::shown().contains(&Tab::Trash),
            trash == "Move to trash",
            "a trash button the app cannot undo has no Trash tab, and vice versa"
        );
        assert_eq!(delete_label(DeleteMode::Remove), "Delete");
    }

    /// Long titles and speaker metadata stay inside the row, while count labels remain unellipsized.
    #[test]
    fn long_titles_and_speaker_metadata_stay_inside_the_row() {
        let (engine, dir) = testutil::engine(&[]);
        crate::shots::seed_fixtures(dir.path(), Utc::now());
        let mut cx = TestAppContext::single();
        let (view, cx) = cx.add_window_view(|_, _| MainWindow::new(engine.clone()));
        view.update(cx, |v, cx| {
            v.state.tab = Tab::Sessions;
            cx.notify();
        });
        cx.run_until_parked();
        let row = cx.debug_bounds("session-session_design").expect("row");
        for sel in [
            "session-title-session_design",
            "session-speakers-session_design",
        ] {
            let b = cx.debug_bounds(sel).expect(sel);
            assert!(
                b.right() < row.right() && b.left() >= row.left(),
                "{sel} {b:?} inside {row:?}"
            );
        }
        let short = cx.debug_bounds("session-session_one_on_one").expect("row");
        assert_eq!(row.size.width, short.size.width, "rows share one width");
        assert!(
            row.size.height >= short.size.height,
            "tag wrapping can add row height"
        );
    }

    #[test]
    fn rows_group_under_today_yesterday_or_their_date_on_the_display_clock() {
        let now = DateTime::parse_from_rfc3339("2026-11-04T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let utc = chrono_tz::Tz::UTC;
        assert_eq!(
            day_and_time("2026-11-04T09:30:00Z", utc, now),
            ("Today".into(), "09:30".into())
        );
        assert_eq!(
            day_and_time("2026-11-03T23:00:00Z", utc, now).0,
            "Yesterday"
        );
        // 02:00Z on the 4th is still the 3rd in New York.
        let ny = chrono_tz::America::New_York;
        assert_eq!(
            day_and_time("2026-11-04T02:00:00Z", ny, now),
            ("Yesterday".into(), "21:00".into())
        );
        assert_eq!(
            day_and_time("2026-10-27T10:00:00Z", utc, now).0,
            "Tue 27 Oct"
        );
        assert_eq!(
            day_and_time("2025-10-27T10:00:00Z", utc, now).0,
            "Mon 27 Oct 2025",
            "another year says so"
        );
        assert_eq!(day_and_time("", utc, now).0, "Undated");
    }

    #[test]
    fn delete_confirm_names_the_title_with_the_id_beside_it() {
        let titled = row("Weekly Standup", &[]);
        assert_eq!(
            confirm_text("Move to trash", &titled),
            "Move to trash Weekly Standup?"
        );
        assert_eq!(
            confirm_text("Delete", &row("", &[])),
            "Delete session_1?",
            "untitled sessions fall back to the id"
        );
        let (engine, dir) = testutil::engine(&[]);
        seed(dir.path(), "session_2026-10-29_04-45-46", "Standup", &[]);
        let mut cx = TestAppContext::single();
        let (view, cx) = cx.add_window_view(|_, _| MainWindow::new(engine.clone()));
        view.update(cx, |v, cx| {
            v.state.tab = Tab::Sessions;
            v.state.select(&v.engine, "session_2026-10-29_04-45-46");
            delete(&mut v.state, &v.engine, "session_2026-10-29_04-45-46");
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("delete-confirm-text").is_some());
        assert!(cx.debug_bounds("delete-confirm-id").is_some());
    }

    #[test]
    fn ctrl_a_then_typing_replaces_the_search_through_the_window_keys() {
        let (engine, dir) = testutil::engine(&[]);
        seed(dir.path(), "a", "Standup", &[]);
        let mut cx = TestAppContext::single();
        let (view, cx) = cx.add_window_view(|_, _| MainWindow::new(engine.clone()));
        for (tab, path, seed) in [
            (Tab::Sessions, SEARCH, "stand"),
            (Tab::Settings, "stt.local.model", "base.en"),
        ] {
            view.update(cx, |v, cx| {
                v.state.tab = tab;
                v.state.begin_edit(path, seed);
                cx.notify();
            });
            cx.run_until_parked();
            let focus = view.read_with(cx, |v, _| v.focus.clone().expect("focus"));
            cx.update(|window, cx| focus.focus(window, cx));
            cx.simulate_keystrokes("ctrl-a");
            cx.run_until_parked();
            view.read_with(cx, |v, _| assert!(v.state.edit.as_ref().unwrap().all));
            cx.simulate_keystrokes("r e");
            view.read_with(cx, |v, _| {
                assert_eq!(v.state.edit.as_ref().unwrap().buf, "re", "{path}")
            });
            cx.simulate_keystrokes("ctrl-a backspace");
            view.read_with(cx, |v, _| {
                assert_eq!(v.state.edit.as_ref().unwrap().buf, "", "{path}")
            });
            view.update(cx, |v, _| v.state.cancel_edit());
        }
    }
}
