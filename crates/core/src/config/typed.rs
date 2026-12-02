//! The typed view of a resolved config. Unknown fields are an error (closed vocabulary).

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::keys::{format_duration_ms, parse_duration_ms};

/// A duration key's typed value: milliseconds, written and read as `"15s"` / `"250ms"` text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dur(pub u64);

impl Dur {
    pub fn as_duration(self) -> std::time::Duration {
        std::time::Duration::from_millis(self.0)
    }
    pub fn secs(self) -> u64 {
        self.0 / 1000
    }
}

impl<'de> Deserialize<'de> for Dur {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        parse_duration_ms(&s).map(Dur).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "'{s}' is not a duration like \"15s\" (units ms, s, m, h, d)"
            ))
        })
    }
}

impl Serialize for Dur {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format_duration_ms(self.0))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub app: App,
    pub api: Api,
    pub audio: Audio,
    pub calendar: Calendar,
    pub config: ConfigSection,
    pub control: Control,
    pub hooks: Vec<crate::hooks::Hook>,
    pub kb: Kb,
    pub ics: Ics,
    pub license: License,
    pub llm: Llm,
    pub mcp: Mcp,
    pub network: Network,
    pub notes: Notes,
    pub privacy: Privacy,
    pub record: Record,
    pub secrets: Secrets,
    pub sessions: Sessions,
    pub speakers: Speakers,
    pub stt: Stt,
    pub templates: Templates,
    pub ui: Ui,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Api {
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Mcp {
    pub enabled: bool,
    pub read_only: bool,
    pub http: McpHttp,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct McpHttp {
    pub enabled: bool,
    pub port: u32,
    pub bind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    pub listen: Listen,
    pub hook_before_end: Dur,
    pub hook_cooldown: Dur,
    pub hook_history: u32,
    pub hook_ledger_tail: u32,
    pub hook_output: u32,
    pub hook_poll: Dur,
    pub hook_timeout: Dur,
    pub menubar: bool,
    pub single_instance: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AudioBackend {
    Auto,
    Pulse,
    Pipewire,
    Cpal,
    Screencapturekit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AudioSystemBackend {
    Auto,
    Tap,
    Screencapturekit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AudioLayout {
    Split,
    Mix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AudioTranscribe {
    Auto,
    On,
    Off,
    /// Audio only while recording; the final pass runs when it stops (dot-4uzgol.111.5).
    Deferred,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AudioEndpoint {
    pub device: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Audio {
    pub backend: AudioBackend,
    pub devices_timeout: Dur,
    pub devices_ttl: Dur,
    pub echo_align: Dur,
    pub echo_align_confidence: u32,
    pub echo_align_probe: Dur,
    pub echo_block: u32,
    pub echo_cancel: bool,
    pub echo_delay: Dur,
    pub echo_divergence: u32,
    pub echo_dominance: u32,
    pub echo_step: u32,
    pub echo_suppress: u32,
    pub echo_suppress_floor: u32,
    pub echo_tail: Dur,
    pub echo_warmup: Dur,
    pub echo_warmup_step: u32,
    pub ensure_null_sink: bool,
    pub ensure_wait: Dur,
    pub layout: AudioLayout,
    pub mic: AudioEndpoint,
    pub open_timeout: Dur,
    pub poll_interval: Dur,
    pub restart_wait: Dur,
    pub silence_warning: Dur,
    pub system: AudioEndpoint,
    pub system_backend: AudioSystemBackend,
    pub transcribe: AudioTranscribe,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigSection {
    pub hot_reload: bool,
    pub poll_interval: Dur,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Control {
    pub accept_backoff: Dur,
    pub accept_poll: Dur,
    pub drain_chunk: u32,
    pub drain_max: u64,
    pub client_timeout: Dur,
    pub event_queue: u32,
    pub max_line: u64,
    pub socket: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct License {
    pub holder: String,
    pub spdx: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LlmBackend {
    Ollama,
    Openrouter,
    OpenaiCompatible,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Llm {
    pub api_key_ref: String,
    pub backend: LlmBackend,
    pub base_url: String,
    pub model: String,
    pub timeout: Dur,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum KbEmbedder {
    Hash,
    Ollama,
    OpenaiCompatible,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Kb {
    pub base_url: String,
    pub dir: String,
    pub embedder: KbEmbedder,
    pub hash_dims: u32,
    pub max_chunk: u32,
    pub min_chunk: u32,
    pub model: String,
    pub timeout: Dur,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Notes {
    pub enforce_headings: bool,
    pub default_template: String,
    pub confirm_regenerate: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ui {
    pub activate_on_show: bool,
    pub cursor_blink: Dur,
    pub cursor_blink_rate: Dur,
    pub drive_wait: Dur,
    pub live_follow: bool,
    pub live_max_lines: u32,
    pub meter_interval: Dur,
    pub meter_steps: u32,
    pub monitor: Monitor,
    pub monitor_retry: Dur,
    pub quit_timeout: Dur,
    pub record_controls: bool,
    pub show_elapsed: bool,
    pub speaker_width: u32,
    pub sessions_list_width: u32,
    pub start_hidden: bool,
    /// `ui.theme`: a built-in (`system`, `dark`, `light`, `omarchy`), a `ui.themes` key or a
    /// theme file's path (`crate::theme`).
    pub theme: String,
    /// Application icon source and visual options (`ui.icon.*`).
    pub icon: UiIcon,
    pub themes: std::collections::BTreeMap<String, serde_json::Value>,
    pub theme_poll: Dur,
    pub style: UiStyle,
    pub omarchy_colors: String,
    pub tick: Dur,
    pub tz: String,
    /// `ui.keys.<command>`: the command's shortcuts (`config::shortcut`), empty for none.
    pub keys: std::collections::BTreeMap<String, String>,
}

/// `ui.icon`: source, shape and finish for the app and tray icon.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UiIcon {
    /// `theme`, `default`, or a PNG file path.
    pub source: String,
    /// `auto` follows the running OS, `theme` keeps the theme's choice, otherwise square, rounded or squircle.
    pub shape: String,
    /// `auto` follows the running OS, `theme` keeps the theme's choice, otherwise flat, bigsur or glass.
    pub style: String,
}

/// `app.listen`: whether idle monitor audio may drive phrase hooks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Listen {
    Off,
    PhraseHooks,
}

/// `ui.monitor`: when the input monitor holds the devices open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Monitor {
    WindowVisible,
    Always,
    Off,
}

/// `ui.style.*`: style switches that win over the theme's (`crate::theme::Style`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UiStyle {
    /// A named set of the switches below, laid first; each switch not `theme` still wins.
    pub preset: StylePreset,
    /// Card corner radius in pixels; -1 keeps the theme's.
    pub radius: i64,
    pub borders: StyleSwitch,
    pub bezels: StyleSwitch,
    pub grid: StyleSwitch,
    pub shadows: StyleSwitch,
    /// The mono font for the window's chrome (labels, buttons, tabs), not only for code.
    pub mono: StyleSwitch,
    pub density: StyleDensity,
    /// Base UI text size in pixels.
    pub font_size: u32,
}

/// `ui.style.preset` and a theme's `[style] preset` (`crate::theme::preset_style`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StylePreset {
    /// No preset: the theme's style as it is.
    #[serde(rename = "none")]
    Plain,
    /// Square, 1px hairlines, no bezels or shadows, mono chrome; the grid stays on.
    Omarchy,
}

impl StylePreset {
    /// The preset a config or theme file names (`none`, `omarchy`).
    pub fn named(s: &str) -> Option<StylePreset> {
        match s {
            "none" => Some(StylePreset::Plain),
            "omarchy" => Some(StylePreset::Omarchy),
            _ => None,
        }
    }
}

/// A `ui.style` switch: `theme` keeps the theme's choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleSwitch {
    Theme,
    On,
    Off,
}

impl<'de> Deserialize<'de> for StyleSwitch {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Input {
            Text(String),
            Bool(bool),
        }

        match Input::deserialize(deserializer)? {
            Input::Bool(true) => Ok(Self::On),
            Input::Bool(false) => Ok(Self::Off),
            Input::Text(s) => match s.as_str() {
                "theme" => Ok(Self::Theme),
                "on" => Ok(Self::On),
                "off" => Ok(Self::Off),
                "true" => Ok(Self::On),
                "false" => Ok(Self::Off),
                other => Err(serde::de::Error::custom(format!(
                    "unknown style switch '{other}'; expected theme, on, off, true or false"
                ))),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleDensity {
    Theme,
    Compact,
    Regular,
    Comfortable,
}

/// `record.*`: recordings that stop and start by themselves (dot-4uzgol.110, `crate::autorec`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub auto_check: Dur,
    pub auto_start: RecordAutoStart,
    pub auto_stop: RecordAutoStop,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecordAutoStop {
    pub after: Dur,
    pub blip: Dur,
    pub enabled: bool,
    pub silence_level: u32,
    pub tail: Dur,
    pub warn_before: Dur,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecordAutoStart {
    pub after: Dur,
    pub cooldown: Dur,
    pub enabled: bool,
    pub gap: Dur,
    pub level: u32,
    pub only_in_event: bool,
    pub sources: AutoStartSources,
}

/// `record.auto_start.sources`: whose activity starts a recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoStartSources {
    Speaker,
    Mic,
    Either,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Templates {
    pub dir: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Network {
    pub allow: bool,
    pub error_snippet: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HideMethod {
    None,
    SharingType,
    DisplayAffinity,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Privacy {
    pub hide_from_capture: bool,
    pub hide_method: HideMethod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeleteMode {
    Trash,
    Remove,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Sessions {
    pub confirm_delete: bool,
    pub delete_mode: DeleteMode,
    pub export_dir: String,
    pub export_recorder: String,
    pub max_id_len: u32,
    pub openoats_dir: String,
    pub root: String,
    pub search_snippet_chars: u32,
}

/// `[speakers]`: how the stable transcript ids (`you`, `remote_N`, `room_N`) are shown
/// (`crate::speakers`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Speakers {
    pub export: SpeakersExport,
    pub mic: SpeakersMic,
    pub system: SpeakersSystem,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SpeakersMic {
    pub diarize: bool,
    pub label: String,
    pub template: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SpeakersSystem {
    pub label_single: String,
    pub template: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpeakersExport {
    Openoats,
    Labels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SttBackend {
    Local,
    Cloud,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SttProvider {
    Auto,
    Cpu,
    Coreml,
}

impl SttProvider {
    pub fn as_str(self) -> &'static str {
        match self {
            SttProvider::Auto => "auto",
            SttProvider::Cpu => "cpu",
            SttProvider::Coreml => "coreml",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SttAdapter {
    None,
    OpenaiCompatible,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SttCloud {
    pub adapter: SttAdapter,
    pub key: String,
    pub max_response: u64,
    pub model: String,
    pub timeout: Dur,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SttLocal {
    pub model: String,
    pub piece: Dur,
    pub tdt_max_symbols: u32,
    pub tdt_max_tokens: u32,
    pub tdt_tail_blanks: u32,
    pub provider: SttProvider,
    pub model_path: String,
    pub models_dir: String,
    pub model_url: String,
    pub auto_download: bool,
    pub threads: u32,
    pub unload_after: Dur,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SttLive {
    pub chunk: Dur,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SttFinal {
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SttDiarization {
    pub algorithm: SttDiarizationAlgorithm,
    pub enabled: bool,
    pub max_speakers: u32,
    pub threshold: u32,
    pub min_new: Dur,
    pub min_speaker: Dur,
    pub neural: SttDiarizationNeural,
    pub sherpa_onnx: SttDiarizationSherpa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SttDiarizationAlgorithm {
    Auto,
    Spectral,
    Neural,
    SherpaOnnx,
    Off,
}

impl SttDiarizationAlgorithm {
    pub fn as_str(self) -> &'static str {
        match self {
            SttDiarizationAlgorithm::Auto => "auto",
            SttDiarizationAlgorithm::Spectral => "spectral",
            SttDiarizationAlgorithm::Neural => "neural",
            SttDiarizationAlgorithm::SherpaOnnx => "sherpa-onnx",
            SttDiarizationAlgorithm::Off => "off",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SttDiarizationNeural {
    pub provider: SttProvider,
    pub threshold: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SttDiarizationSherpa {
    pub model: String,
    pub provider: SttProvider,
    pub threads: u32,
    pub threshold: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Stt {
    pub backend: SttBackend,
    pub cloud: SttCloud,
    pub diarization: SttDiarization,
    #[serde(rename = "final")]
    pub final_: SttFinal,
    pub echo_bleed: u32,
    pub echo_overlap: u32,
    pub echo_sentence: u32,
    pub echo_short: u32,
    pub echo_similarity: u32,
    pub echo_track: u32,
    pub echo_track_swing: u32,
    pub echo_window: Dur,
    pub language: String,
    pub live: SttLive,
    pub local: SttLocal,
    pub feed: Dur,
    pub final_piece: Dur,
    pub pad: Dur,
    pub speech_peak: u32,
    pub signal_stall_timeout: Dur,
    pub signal_force_window: Dur,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IcsAllDay {
    Include,
    Exclude,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IcsCancelled {
    Hide,
    Show,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IcsOnBadEvent {
    Error,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IcsUnknownTz {
    Error,
    DefaultTz,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IcsWebcalScheme {
    Https,
    Http,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ics {
    pub all_day: IcsAllDay,
    pub allow_file: bool,
    pub cache_dir: String,
    pub cancelled: IcsCancelled,
    pub default_refresh: Dur,
    pub default_tz: String,
    pub enabled: bool,
    pub feeds: String,
    pub max_bytes: u64,
    pub max_name_len: u32,
    pub max_occurrences: u32,
    pub on_bad_event: IcsOnBadEvent,
    pub poll_interval: Dur,
    pub stale_on_error: bool,
    pub timeout: Dur,
    pub unknown_tz: IcsUnknownTz,
    pub webcal_scheme: IcsWebcalScheme,
    pub window_days: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Calendar {
    pub access_timeout: Dur,
    pub command_max_bytes: u64,
    pub command_timeout: Dur,
    pub google_api: String,
    pub google_auth_url: String,
    pub google_client_id: String,
    pub google_token_url: String,
    pub ignore_all_day: bool,
    pub ignore_cancelled: bool,
    pub ignore_declined: bool,
    pub match_lead: Dur,
    pub max_pages: u32,
    pub me: String,
    pub microsoft_api: String,
    pub microsoft_client_id: String,
    pub microsoft_login: String,
    pub microsoft_tenant: String,
    pub oauth_timeout: Dur,
    pub page_size: u32,
    pub prefer_attendees: bool,
    pub prefer_video: bool,
    pub retitle_on_save: bool,
    pub sources: String,
    pub timeout: Dur,
    pub title_fallback: String,
    pub title_from_event: bool,
    pub title_template: String,
    pub token_file: String,
    pub token_skew: Dur,
    pub video_hosts: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SecretsBackend {
    Env,
    Keyring,
    EnvThenKeyring,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Secrets {
    pub backend: SecretsBackend,
    pub env_prefix: String,
    pub keyring_service: String,
    pub max_key_len: u32,
}
