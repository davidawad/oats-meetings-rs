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

use chrono::{DateTime, Duration as Span, Utc};
use gpui::{point, px, size, AppContext, HeadlessAppContext};
use serde_json::{json, Value};

use crate::model;
use crate::state::Tab;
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

fn render_sessions_at(out: &Path, suffix: &str, width: f32, height: f32) {
    let gruvbox = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../core/tests/fixtures/omarchy/gruvbox/colors.toml");
    let themes: [(&str, Vec<(&str, Value)>); 3] = [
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
    ];
    std::fs::create_dir_all(out).expect("render dir");
    for (name, keys) in themes {
        let (engine, dir) = testutil::engine(&keys);
        seed_fixtures(dir.path(), Utc::now());
        let platform = gpui_platform::current_platform(true);
        let mut cx = HeadlessAppContext::with_platform(
            platform.text_system(),
            Arc::new(crate::kit::Assets),
            gpui_platform::current_headless_renderer,
        );
        cx.update(|cx| crate::theme::load_fonts(cx));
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
        let shoot = |cx: &mut HeadlessAppContext, file: String| {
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
        };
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

#[test]
fn sessions_view_renders_to_png() {
    let Some(out) = std::env::var_os("OATS_RENDER_DIR") else {
        eprintln!("skipped: set OATS_RENDER_DIR (needs a Vulkan driver)");
        return;
    };
    render_sessions(Path::new(&out));
}
