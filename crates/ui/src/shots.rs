//! Offscreen PNG renders of a view (dot-4uzgol.146): the real `MainWindow` drawn by GPUI's
//! headless wgpu renderer (`HeadlessAppContext`) under the real text system and the bundled fonts.
//!
//! Runs only when `OATS_RENDER_DIR` names an output directory. In the Linux pod, run
//! `ci/render-shots.sh`: it sources `ci/nix-env.sh`, sets
//! `VK_ICD_FILENAMES=$MESA/share/vulkan/icd.d/lvp_icd.x86_64.json`, and launches the
//! test binary through nix glibc with nix gcc's libraries on the loader path. A plain
//! pod-run cannot find a usable headless GPU adapter.
//!
//! ```sh
//! ci/render-shots.sh
//! ```

use std::path::Path;
use std::sync::Arc;

use chrono::{DateTime, Duration as Span, SubsecRound as _, Utc};
use gpui::{point, px, size, AppContext, HeadlessAppContext, WindowHandle};
use oats_core::control::engine::Engine;
use serde_json::{json, Value};

use crate::model;
use crate::state::{Rec, Tab};
use crate::testutil;
use crate::view::MainWindow;

/// One fixture session: its offset back from now, metadata and transcript.
struct Fixture {
    id: &'static str,
    ago: Span,
    title: &'static str,
    event: Option<&'static str>,
    minutes: i64,
    engine: &'static str,
    speakers: &'static [&'static str],
    names: Value,
    lines: &'static [&'static str],
    audio_kib: u64,
    pending: bool,
    tags: &'static [&'static str],
}

fn fixtures() -> Vec<Fixture> {
    vec![
        Fixture {
            id: "session_standup",
            ago: Span::hours(1),
            title: "Weekly product standup",
            event: Some("Weekly product standup"),
            minutes: 24,
            engine: "parakeet-tdt-0.6b-v3",
            speakers: &["you", "remote_1", "remote_2"],
            names: json!({"remote_1": "Dana", "remote_2": "Priya"}),
            lines: &["Morning, let's start with the release.", "The build is green."],
            audio_kib: 22_800,
            pending: false,
            tags: &["work"],
        },
        Fixture {
            id: "session_live_notes",
            ago: Span::minutes(20),
            title: "",
            event: None,
            minutes: 6,
            engine: "parakeet-tdt-0.6b-v3",
            speakers: &[],
            names: json!({}),
            lines: &[],
            audio_kib: 5_600,
            pending: true,
            tags: &[],
        },
        Fixture {
            id: "session_budget",
            ago: Span::hours(4),
            title: "",
            event: None,
            minutes: 41,
            engine: "whisper-base.en",
            speakers: &["you", "remote_1"],
            names: json!({}),
            lines: &[
                "So the quarterly budget review moved to Thursday because finance needs the numbers first",
                "Fine by me.",
            ],
            audio_kib: 38_900,
            pending: false,
            tags: &[],
        },
        Fixture {
            id: "session_design",
            ago: Span::hours(27),
            title: "Design review: the drafting-table redesign of every tab, the sidebar, the record strip and the settings search",
            event: Some("Design review"),
            minutes: 63,
            engine: "parakeet-tdt-0.6b-v3",
            speakers: &["you", "remote_1", "remote_2", "remote_3", "remote_4", "remote_5"],
            names: json!({"remote_1": "Alexandra Montgomery", "remote_2": "Bartholomew Okonkwo", "remote_3": "Chen Wei", "remote_4": "Dmitri Volkov", "remote_5": "Esperanza Delgado"}),
            lines: &["Let's walk the sessions tab first."],
            audio_kib: 61_000,
            pending: false,
            tags: &["design", "review"],
        },
        Fixture {
            id: "session_one_on_one",
            ago: Span::hours(30),
            title: "1:1 with Sam",
            event: Some("1:1 with Sam"),
            minutes: 28,
            engine: "parakeet-tdt-0.6b-v3",
            speakers: &["you", "remote_1"],
            names: json!({"remote_1": "Sam"}),
            lines: &["How was the offsite?"],
            audio_kib: 26_100,
            pending: false,
            tags: &[],
        },
        Fixture {
            id: "session_failed",
            ago: Span::hours(52),
            title: "Vendor call",
            event: None,
            minutes: 3,
            engine: "",
            speakers: &[],
            names: json!({}),
            lines: &[],
            audio_kib: 120,
            pending: false,
            tags: &[],
        },
        Fixture {
            id: "session_interview",
            ago: Span::hours(76),
            title: "Candidate interview: backend",
            event: Some("Candidate interview: backend"),
            minutes: 55,
            engine: "whisper-small.en",
            speakers: &["you", "remote_1"],
            names: json!({"remote_1": "Jordan"}),
            lines: &["Tell me about a system you scaled."],
            audio_kib: 51_300,
            pending: false,
            tags: &["hiring"],
        },
        Fixture {
            id: "session_retro",
            ago: Span::hours(150),
            title: "Sprint retro",
            event: Some("Sprint retro"),
            minutes: 47,
            engine: "parakeet-tdt-0.6b-v3",
            speakers: &["you", "remote_1", "remote_2", "remote_3"],
            names: json!({"remote_1": "Dana", "remote_2": "Priya", "remote_3": "Lee"}),
            lines: &["What went well this sprint?"],
            audio_kib: 44_000,
            pending: false,
            tags: &["work"],
        },
    ]
}

/// Write the eight fixture sessions under `dir/sessions`, started relative to `now`.
pub(crate) fn seed_fixtures(dir: &Path, now: DateTime<Utc>) {
    for f in fixtures() {
        let d = dir.join("sessions").join(f.id);
        std::fs::create_dir_all(&d).expect("session dir");
        let start = now - f.ago;
        let end = start + Span::minutes(f.minutes);
        let mut meta = json!({
            "id": f.id, "title": f.title, "startedAt": start.to_rfc3339(),
            "endedAt": end.to_rfc3339(), "utteranceCount": f.lines.len(), "hasNotes": false,
            "engine": f.engine, "speakerNames": f.names, "tags": f.tags,
            "x_oats": {"schemaVersion": 1, "durationMs": f.minutes * 60_000, "audioFile": "audio.wav"},
        });
        if let Some(e) = f.event {
            meta["calendarEvent"] = json!({"title": e});
        }
        if f.pending {
            meta["x_oats"]["transcribePending"] = json!(true);
        }
        std::fs::write(d.join("session.json"), meta.to_string()).expect("session.json");
        let audio = std::fs::File::create(d.join("audio.wav")).expect("audio");
        audio.set_len(f.audio_kib * 1024).expect("audio size");
        let transcript: String = f
            .lines
            .iter()
            .enumerate()
            .map(|(i, text)| {
                let speaker = f
                    .speakers
                    .get(i % f.speakers.len().max(1))
                    .unwrap_or(&"you");
                format!(
                    "{}\n",
                    json!({"speaker": speaker, "text": text, "start": i as f64 * 8.0})
                )
            })
            .collect();
        // Every listed speaker speaks once more, so the list shows them all.
        let rest: String = f
            .speakers
            .iter()
            .enumerate()
            .map(|(i, s)| format!("{}\n", json!({"speaker": s, "text": "Mm-hm.", "start": (f.lines.len() + i) as f64 * 8.0})))
            .collect();
        if !f.lines.is_empty() {
            std::fs::write(d.join("transcript.final.jsonl"), transcript + &rest)
                .expect("transcript");
        }
    }
}

/// Render the Sessions tab before and after bulk selection in each theme to
/// `<out>/sessions-<theme>*.png`, and at the minimum window size to
/// `<out>/sessions-<theme>-narrow.png`.
fn render_sessions(out: &Path) {
    // Logical px; the shots are 2x. `-narrow` is the app's minimum window size (`host.rs`), the
    // narrowest a user can make it.
    for (suffix, width, height) in [("", 1100., 720.), ("-narrow", 860., 560.)] {
        render_sessions_at(out, suffix, width, height);
    }
}

/// The themes every render is drawn in: the built-in dark and light, and the gruvbox Omarchy
/// fixture under the omarchy style preset. Each is its user-config keys.
fn themes() -> [(&'static str, Vec<(&'static str, Value)>); 3] {
    let gruvbox = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../core/tests/fixtures/omarchy/gruvbox/colors.toml");
    [
        ("dark", vec![("ui.theme", json!("dark"))]),
        ("light", vec![("ui.theme", json!("light"))]),
        (
            "gruvbox-omarchy",
            vec![
                ("ui.theme", json!("omarchy")),
                ("ui.omarchy_colors", json!(gruvbox.to_string_lossy())),
                ("ui.style.preset", json!("omarchy")),
            ],
        ),
    ]
}

/// A headless app with the real text system, the bundled assets and the app's fonts.
fn headless() -> HeadlessAppContext {
    let platform = gpui_platform::current_platform(true);
    let mut cx = HeadlessAppContext::with_platform(
        platform.text_system(),
        Arc::new(crate::kit::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(|cx| crate::theme::load_fonts(cx));
    cx
}

/// Draw `window` and save it as `out/file`.
fn shoot(cx: &mut HeadlessAppContext, window: WindowHandle<MainWindow>, out: &Path, file: &str) {
    // Twice: the second frame lays out with the scroll bounds the first one recorded.
    for _ in 0..2 {
        cx.update_window(window.into(), |_, window, _| window.refresh())
            .expect("refresh");
        cx.run_until_parked();
    }
    let image = cx.capture_screenshot(window.into()).expect("screenshot");
    let path = out.join(file);
    image.save(&path).expect("save png");
    println!("rendered {}", path.display());
}

fn render_sessions_at(out: &Path, suffix: &str, width: f32, height: f32) {
    std::fs::create_dir_all(out).expect("render dir");
    for (name, keys) in themes() {
        let (engine, dir) = testutil::engine(&keys);
        seed_fixtures(dir.path(), Utc::now());
        let mut cx = headless();
        let window = cx
            .open_window(size(px(width), px(height)), |_, cx| {
                cx.new(|_| {
                    let mut w = MainWindow::new(Arc::clone(&engine));
                    w.state.tab = Tab::Sessions;
                    w.state.select(&engine, "session_design");
                    w
                })
            })
            .expect("open window");
        cx.run_until_parked();
        let shoot = |cx: &mut HeadlessAppContext, file: String| shoot(cx, window, out, &file);
        shoot(&mut cx, format!("sessions-{name}{suffix}.png"));
        if !suffix.is_empty() {
            continue;
        }
        shoot(&mut cx, format!("sessions-{name}-export-before.png"));
        cx.update(|cx| {
            window
                .update(cx, |w, _, _| {
                    w.state.sessions_ui.export_dir = Some("~/Documents/session exports".into());
                })
                .expect("set export folder for render")
        });
        shoot(&mut cx, format!("sessions-{name}-export-after.png"));
        if name == "dark" {
            cx.update(|cx| {
                window
                    .update(cx, |w, _, _| {
                        w.state.sessions_ui.export_menu = Some("detail".into());
                    })
                    .expect("open detail export menu")
            });
            shoot(&mut cx, "sessions-export-menu-detail.png".into());
            cx.update(|cx| {
                window
                    .update(cx, |w, _, _| {
                        w.state.sessions_ui.export_menu = None;
                    })
                    .expect("close detail export menu")
            });
        }
        // Before and after a speaker rename in each theme: the transcript labels, speaker chip
        // and row filter source all update from the session's `speakerNames` mapping.
        shoot(&mut cx, format!("sessions-{name}-speaker-before.png"));
        model::dispatch(
            &engine,
            "session-speaker-name",
            json!({"session": "session_design", "speaker": "remote_1", "name": "Avery Chen"}),
        )
        .expect("rename fixture speaker");
        cx.update(|cx| {
            window
                .update(cx, |w, _, _| {
                    w.state.refresh(&engine);
                    w.state.select(&engine, "session_design");
                })
                .expect("reload renamed session")
        });
        shoot(&mut cx, format!("sessions-{name}-speaker-after.png"));
        cx.update(|cx| {
            window
                .update(cx, |w, _, _| {
                    w.state.sessions_ui.selected = ["session_design", "session_budget"]
                        .into_iter()
                        .map(str::to_string)
                        .collect();
                    w.state.sessions_ui.selection_anchor = Some("session_design".into());
                })
                .expect("set bulk selection")
        });
        shoot(&mut cx, format!("sessions-{name}-selected.png"));
        if name == "dark" {
            cx.update(|cx| {
                window
                    .update(cx, |w, _, _| {
                        w.state.sessions_ui.export_menu = Some("bulk".into());
                    })
                    .expect("open bulk export menu")
            });
            shoot(&mut cx, "sessions-export-menu-bulk.png".into());
            cx.update(|cx| {
                window
                    .update(cx, |w, _, _| {
                        w.state.sessions_ui.export_menu = None;
                    })
                    .expect("close bulk export menu")
            });
        }
        if name == "dark" {
            // Scrolled into Yesterday: its heading stays pinned over the list.
            cx.update(|cx| {
                window
                    .update(cx, |w, _, _| {
                        w.sessions_scroll.set_offset(point(px(0.), px(-260.)))
                    })
                    .expect("scroll")
            });
            shoot(&mut cx, format!("sessions-{name}-scrolled.png"));
        }
    }
}

/// The standup's transcript in the showcase: who speaks and what they say (dot-4uzgol.161).
const STANDUP: &[(&str, &str)] = &[
    ("you", "Morning, everyone. Let's start with the release."),
    (
        "remote_1",
        "The release branch is cut and the build is green on all three platforms.",
    ),
    (
        "remote_2",
        "I'm still chasing one flaky test in the export path. I should have it fixed by noon.",
    ),
    ("you", "Good. Anything blocking the changelog?"),
    (
        "remote_1",
        "Only the screenshots. I'll render them from the fixtures this afternoon.",
    ),
    (
        "remote_2",
        "Then I'll take the release notes once the flaky test is in.",
    ),
    (
        "you",
        "Great. Let's ship on Thursday if nothing else comes up.",
    ),
    ("remote_1", "Sounds good."),
];

/// The live recording's lines in the showcase.
const LIVE: &[(&str, &str)] = &[
    (
        "you",
        "Thanks for joining. Can everyone see the roadmap doc?",
    ),
    ("remote_1", "Yes, I've got it open on the second page."),
    (
        "you",
        "Let's start with the onboarding flow, since that's what customers ask about most.",
    ),
    (
        "remote_1",
        "We tried three layouts last week. The checklist version tested best by far.",
    ),
    (
        "remote_2",
        "The checklist also cut first-day support tickets almost in half.",
    ),
    (
        "you",
        "Then let's commit to it for the next release and write up the open questions.",
    ),
    (
        "remote_2",
        "I can draft that today and share it before Friday.",
    ),
];

/// The standup's saved notes in the showcase.
const NOTES: &str = "## Summary\n\
The release branch is cut and green on every platform. One flaky export test remains; the \
release is planned for Thursday.\n\n\
## Decisions\n\
- Ship on Thursday unless a new blocker appears.\n\
- Render the release screenshots from the sample fixtures.\n\n\
## Action items\n\
- Priya: fix the flaky export test by noon.\n\
- Dana: render the screenshots this afternoon.\n\
- Priya: write the release notes once the fix is in.\n";

/// The note templates in the showcase: `(file, name, system prompt)`.
const TEMPLATES: &[(&str, &str, &str)] = &[
    (
        "standup",
        "Standup",
        "Summarise the standup.\n\n## Summary\n## Decisions\n## Action items\n",
    ),
    (
        "one-on-one",
        "1:1",
        "Summarise the one-on-one.\n\n## Topics\n## Feedback\n## Follow-ups\n",
    ),
    (
        "design-review",
        "Design review",
        "Summarise the design review.\n\n## Proposal\n## Concerns\n## Decisions\n## Next steps\n",
    ),
    (
        "interview",
        "Interview",
        "Summarise the interview.\n\n## Background\n## Strengths\n## Concerns\n## Recommendation\n",
    ),
];

fn transcript_jsonl(lines: &[(&str, &str)]) -> String {
    lines
        .iter()
        .enumerate()
        .map(|(i, (speaker, text))| {
            format!(
                "{}\n",
                json!({"speaker": speaker, "text": text, "start": i as f64 * 9.0})
            )
        })
        .collect()
}

/// A team calendar with this week's recurring meetings, as ICS, its weeks counted from `now`.
fn team_ics(now: DateTime<Utc>) -> String {
    use chrono::Datelike;
    let monday = now.date_naive() - Span::days(i64::from(now.weekday().num_days_from_monday()));
    let event = |uid: &str, day: i64, start: &str, end: &str, rule: &str, summary: &str| {
        let date = (monday + Span::days(day)).format("%Y%m%d");
        format!(
            "BEGIN:VEVENT\r\nUID:{uid}@example.com\r\nDTSTAMP:{date}T000000Z\r\n\
             DTSTART:{date}T{start}00Z\r\nDTEND:{date}T{end}00Z\r\n{rule}SUMMARY:{summary}\r\n\
             END:VEVENT\r\n"
        )
    };
    let events = [
        event(
            "standup",
            0,
            "0930",
            "0945",
            "RRULE:FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR\r\n",
            "Weekly product standup",
        ),
        event(
            "design",
            2,
            "1400",
            "1500",
            "RRULE:FREQ=WEEKLY\r\n",
            "Design review",
        ),
        event(
            "one-on-one",
            3,
            "1100",
            "1130",
            "RRULE:FREQ=WEEKLY\r\n",
            "1:1 with Sam",
        ),
        event(
            "retro",
            4,
            "1600",
            "1645",
            "RRULE:FREQ=WEEKLY;INTERVAL=2\r\n",
            "Sprint retro",
        ),
        event(
            "onboarding",
            1,
            "1300",
            "1345",
            "",
            "Customer onboarding call",
        ),
        event("roadmap", 3, "1500", "1600", "", "Roadmap planning"),
    ];
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//oats//showcase//EN\r\n{}END:VCALENDAR\r\n",
        events.concat()
    )
}

/// The showcase's sample data over `seed_fixtures`: a longer standup transcript with saved notes,
/// four note templates and a subscribed team calendar (a local ICS file).
fn seed_showcase(engine: &Engine, dir: &Path, now: DateTime<Utc>) {
    seed_fixtures(dir, now);
    let standup = dir.join("sessions/session_standup");
    std::fs::write(
        standup.join("transcript.final.jsonl"),
        transcript_jsonl(STANDUP),
    )
    .expect("standup transcript");
    std::fs::write(standup.join("notes.md"), NOTES).expect("standup notes");
    let meta_path = standup.join("session.json");
    let mut meta: Value =
        serde_json::from_str(&std::fs::read_to_string(&meta_path).expect("session.json"))
            .expect("session.json parses");
    meta["utteranceCount"] = json!(STANDUP.len());
    meta["hasNotes"] = json!(true);
    meta["x_oats"]["notesTemplate"] = json!("Standup");
    meta["x_oats"]["notesBackend"] = json!("ollama");
    meta["x_oats"]["notesModel"] = json!("llama3.2");
    std::fs::write(&meta_path, meta.to_string()).expect("session.json");
    let templates = dir.join("templates");
    std::fs::create_dir_all(&templates).expect("templates dir");
    for (file, name, prompt) in TEMPLATES {
        let text = toml::to_string(&json!({
            "schema_version": 1, "name": name, "system_prompt": prompt,
        }))
        .expect("template toml");
        std::fs::write(templates.join(format!("{file}.toml")), text).expect("template");
    }
    let ics = dir.join("team.ics");
    std::fs::write(&ics, team_ics(now)).expect("team.ics");
    model::dispatch(
        engine,
        "ics-add",
        json!({"name": "Team", "url": format!("file://{}", ics.display())}),
    )
    .expect("add the team calendar");
    model::dispatch(engine, "ics-refresh", json!({})).expect("read the team calendar");
}

/// Every shot in the showcase (`docs/showcase.md`), by the name it is saved under: each is
/// `<shot>-<theme>.png`.
pub(crate) const SHOWCASE: &[&str] = &[
    "live-idle",
    "live-recording",
    "sessions",
    "notes",
    "templates",
    "calendar",
    "models",
    "settings",
    "settings-icon",
];

/// Put the window into `shot`'s state.
fn stage(w: &mut MainWindow, shot: &str, cx: &mut gpui::Context<MainWindow>) {
    w.state.cancel_edit();
    w.state.settings_ui.query.clear();
    let tab = match shot {
        "live-idle" | "live-recording" => Tab::Live,
        "sessions" => Tab::Sessions,
        "notes" => Tab::Notes,
        "templates" => Tab::Templates,
        "calendar" => Tab::Calendar,
        "models" => Tab::Models,
        "settings" | "settings-icon" => Tab::Settings,
        other => panic!("no showcase shot {other}"),
    };
    w.state.tab = tab;
    // The sample config has no speech model downloaded: its banner would cover every tab.
    w.state.stt_problem = None;
    // The fake backend has listed its devices by now: the status line names them.
    let engine = Arc::clone(&w.engine);
    w.state.sync_devices(&engine);
    if shot == "templates" {
        let t = cx.default_global::<crate::views::templates::Templates>();
        t.load(w);
        t.select(w, "Standup");
    }
    if shot == "live-recording" {
        let session = "session_live_demo".to_string();
        w.state.live = LIVE
            .iter()
            .enumerate()
            .map(|(i, (speaker, text))| crate::state::Line {
                speaker: speaker.to_string(),
                text: text.to_string(),
                start: Some(i as f64 * 9.0),
            })
            .collect();
        w.state.live_names = json!({"remote_1": "Dana", "remote_2": "Priya"})
            .as_object()
            .cloned()
            .unwrap_or_default();
        w.state.live_session = Some(session.clone());
        w.state.rec = Rec::Recording {
            session,
            base_ms: 12 * 60_000 + 34_000,
            resumed: std::time::Instant::now(),
        };
        w.levels = (0.45, 0.6);
        w.meter_source = "recording";
        w.show_meters(cx);
    } else {
        w.state.live.clear();
        w.state.live_session = None;
        w.state.rec = Rec::Idle;
        w.levels = (0., 0.);
        w.meter_source = "none";
        w.show_meters(cx);
    }
    if shot == "settings-icon" {
        // The search leaves the icon rows and the Appearance section's icon preview under them.
        w.state.settings_ui.query = "icon".into();
        w.settings_scroll.set_offset(point(px(0.), px(-320.)));
    } else {
        w.settings_scroll.set_offset(point(px(0.), px(0.)));
    }
    cx.notify();
}

/// Render every `SHOWCASE` shot (or those `only` names) in each theme to `<out>/<shot>-<theme>.png`.
fn render_showcase(out: &Path, only: &[String]) {
    std::fs::create_dir_all(out).expect("render dir");
    for (name, mut keys) in themes() {
        keys.push(("notes.default_template", json!("Standup")));
        let wanted: Vec<&str> = SHOWCASE
            .iter()
            .copied()
            .filter(|shot| {
                only.is_empty()
                    || only
                        .iter()
                        .any(|o| o == shot || *o == format!("{shot}-{name}"))
            })
            .collect();
        if wanted.is_empty() {
            continue;
        }
        let (engine, dir) = testutil::engine(&keys);
        // Whole seconds: the session detail shows the start time as stored.
        let now = Utc::now().trunc_subsecs(0);
        seed_showcase(&engine, dir.path(), now);
        let mut cx = headless();
        let window = cx
            .open_window(size(px(1100.), px(720.)), |_, cx| {
                cx.new(|_| {
                    let mut w = MainWindow::new(Arc::clone(&engine));
                    w.state.select(&engine, "session_standup");
                    w
                })
            })
            .expect("open window");
        cx.run_until_parked();
        for shot in wanted {
            cx.update(|cx| {
                window
                    .update(cx, |w, _, cx| stage(w, shot, cx))
                    .expect("stage the shot")
            });
            cx.run_until_parked();
            shoot(&mut cx, window, out, &format!("{shot}-{name}.png"));
        }
    }
}

/// The showcase corpus: `docs/showcase/make-screenshots.sh` sets `OATS_SHOWCASE_DIR` (and
/// optionally `OATS_SHOWCASE_ONLY`, comma-separated shot names, with or without the theme).
#[test]
fn showcase_renders_every_tab_to_png() {
    let Some(out) = std::env::var_os("OATS_SHOWCASE_DIR") else {
        eprintln!("skipped: set OATS_SHOWCASE_DIR (needs a Vulkan driver)");
        return;
    };
    let only: Vec<String> = std::env::var("OATS_SHOWCASE_ONLY")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    render_showcase(Path::new(&out), &only);
}

#[test]
fn sessions_view_renders_to_png() {
    let Some(out) = std::env::var_os("OATS_RENDER_DIR") else {
        eprintln!("skipped: set OATS_RENDER_DIR (needs a Vulkan driver)");
        return;
    };
    render_sessions(Path::new(&out));
}
