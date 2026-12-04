use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// A single selectable media format backed by a direct, downloadable URL.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaFormat {
    pub itag: u16,
    pub kind: FormatKind,
    /// Human friendly label, e.g. "360p" or "Audio 128 kbps".
    pub label: String,
    pub ext: String,
    pub size: Option<u64>,
    pub height: Option<u64>,
    pub fps: u16,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
    pub url: String,
    /// Extra information shown next to the format (e.g. "MP4 · 360p").
    pub detail: String,
}

impl MediaFormat {
    pub fn is_audio(&self) -> bool {
        self.kind == FormatKind::Audio
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FormatKind {
    /// Video that already contains an audio track (single file).
    VideoAudio,
    /// Audio-only stream.
    Audio,
    /// Video without audio. Not downloadable without muxing.
    VideoOnly,
}

/// Metadata for a video, gathered during analysis.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct VideoMeta {
    pub id: String,
    pub title: String,
    pub author: String,
    pub duration_secs: u64,
    pub view_count: u64,
    pub thumbnail: Option<String>,
    pub formats: Vec<MediaFormat>,
    /// Number of high-resolution video-only streams that need muxing.
    pub video_only_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobStatus {
    Queued,
    Downloading,
    Paused,
    Completed,
    Failed,
    Cancelled,
}

impl JobStatus {
    pub fn is_active(self) -> bool {
        matches!(
            self,
            JobStatus::Queued | JobStatus::Downloading | JobStatus::Paused
        )
    }
}

/// An in-flight or completed download.
#[derive(Clone, Debug)]
pub struct DownloadJob {
    pub id: String,
    pub video_id: String,
    pub title: String,
    pub author: String,
    pub thumbnail: Option<String>,
    pub format: MediaFormat,
    pub status: JobStatus,
    pub received: u64,
    pub total: Option<u64>,
    pub speed_bps: f64,
    pub eta_secs: Option<u64>,
    pub path: Option<String>,
    pub error: Option<String>,
    pub cancel: Arc<AtomicBool>,
    pub pause: Arc<AtomicBool>,
}

impl DownloadJob {
    pub fn progress(&self) -> f64 {
        match self.total {
            Some(total) if total > 0 => (self.received as f64 / total as f64).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

impl PartialEq for DownloadJob {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.status == other.status
            && self.received == other.received
            && self.total == other.total
            && self.error == other.error
            && self.path == other.path
    }
}

/// A completed download that lives in the library.
#[derive(Clone, Debug, PartialEq, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LibraryItem {
    pub id: String,
    pub video_id: String,
    pub title: String,
    pub author: String,
    pub thumbnail: Option<String>,
    pub format_label: String,
    pub path: String,
    pub size: u64,
    pub completed_at: u64,
}

/// Persisted application settings.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub dark_mode: bool,
    pub default_audio: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dark_mode: true,
            default_audio: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Downloads,
    Library,
    Settings,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub message: String,
    pub kind: ToastKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

/// State of the URL analysis flow.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct AnalyzeState {
    pub loading: bool,
    pub error: Option<String>,
    pub meta: Option<VideoMeta>,
    pub selected_itag: Option<u16>,
}
