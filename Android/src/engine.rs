use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use tydle::{
    Extract, Tydle, TydleOptions, VideoId, YtClient, YtManifest, YtStream, YtStreamSource,
};

use crate::models::{FormatKind, MediaFormat, VideoMeta};

const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const ANDROID_UA: &str = "com.google.android.youtube/21.02.35 (Linux; U; Android 11) gzip";
const IOS_UA: &str =
    "com.google.ios.youtube/21.02.3 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";

const EXTRACT_TIMEOUT: Duration = Duration::from_secs(30);

fn http_client() -> reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(20))
                .timeout(Duration::from_secs(60 * 60))
                .build()
                .expect("failed to build http client")
        })
        .clone()
}

struct Extraction {
    meta: PartialMeta,
    streams: Vec<YtStream>,
}

#[derive(Default)]
struct PartialMeta {
    id: String,
    title: String,
    author: String,
    duration_secs: u64,
    view_count: u64,
    thumbnail: Option<String>,
}

/// Analyze a YouTube URL and return video metadata plus downloadable formats.
pub async fn analyze(input: &str) -> Result<VideoMeta, String> {
    let id = parse_video_id(input).ok_or_else(|| {
        "That doesn't look like a YouTube link. Paste a video URL or an 11-character video ID."
            .to_string()
    })?;
    let video_id = VideoId::new(id.clone())
        .map_err(|_| "The video ID in that link is not valid.".to_string())?;

    // Android SDK-less provides muxed video+audio formats (no signature
    // ciphering needed). iOS provides direct audio formats.
    let primary = extract(YtClient::AndroidSdkless, &video_id);
    let secondary = extract(YtClient::IOS, &video_id);
    let (primary, secondary) = tokio::join!(primary, secondary);

    let primary = primary.ok();
    let secondary = secondary.ok();

    let meta = primary
        .as_ref()
        .map(|e| &e.meta)
        .filter(|m| !m.title.is_empty())
        .or_else(|| {
            secondary
                .as_ref()
                .map(|e| &e.meta)
                .filter(|m| !m.title.is_empty())
        })
        .ok_or_else(|| {
            "Could not fetch this video. It may be private, age-restricted, or region locked."
                .to_string()
        })?;

    let mut streams = Vec::new();
    if let Some(extraction) = &primary {
        streams.extend(extraction.streams.iter().cloned());
    }
    if let Some(extraction) = &secondary {
        streams.extend(extraction.streams.iter().cloned());
    }

    let mut formats = Vec::new();
    let mut seen = HashSet::new();
    let mut video_only_count = 0usize;

    for stream in streams {
        let Some((kind, label, detail)) = describe_stream(&stream) else {
            continue;
        };

        if kind == FormatKind::VideoOnly {
            video_only_count += 1;
            continue;
        }

        if !seen.insert((stream.itag, kind)) {
            continue;
        }

        let Some(url) = source_url(&stream.source) else {
            continue;
        };

        formats.push(MediaFormat {
            itag: stream.itag,
            kind,
            label,
            ext: stream.ext.as_str().to_string(),
            size: stream.file_size.or_else(|| {
                let approx = stream.file_size_approx;
                (approx > 0.0).then_some(approx as u64)
            }),
            height: stream.height,
            fps: stream.fps,
            vcodec: real_codec(&stream.codec.vcodec),
            acodec: real_codec(&stream.codec.acodec),
            url,
            detail,
        });
    }

    formats.sort_by(|a, b| {
        let rank = |kind: FormatKind| match kind {
            FormatKind::VideoAudio => 0,
            FormatKind::Audio => 1,
            FormatKind::VideoOnly => 2,
        };
        rank(a.kind)
            .cmp(&rank(b.kind))
            .then_with(|| b.height.unwrap_or(0).cmp(&a.height.unwrap_or(0)))
            .then_with(|| b.size.unwrap_or(0).cmp(&a.size.unwrap_or(0)))
    });

    if formats.is_empty() {
        return Err("No downloadable formats were found for this video.".to_string());
    }

    Ok(VideoMeta {
        id: if meta.id.is_empty() {
            id.clone()
        } else {
            meta.id.clone()
        },
        title: meta.title.clone(),
        author: meta.author.clone(),
        duration_secs: meta.duration_secs,
        view_count: meta.view_count,
        thumbnail: meta.thumbnail.clone(),
        formats,
        video_only_count,
    })
}

async fn extract(client: YtClient, video_id: &VideoId) -> Result<Extraction, String> {
    let fut = async {
        let ty = Tydle::new(TydleOptions {
            default_client: client,
            force_default_client: true,
            ..Default::default()
        })
        .map_err(|e| format!("{e}"))?;

        let manifest = ty
            .get_manifest(video_id)
            .await
            .map_err(|e| format!("{e}"))?;
        let meta = parse_meta(&manifest, video_id.as_str());
        let response = ty
            .get_streams_from_manifest(&manifest)
            .await
            .map_err(|e| format!("{e}"))?;

        let streams: Vec<YtStream> = response.streams.into_iter().collect();
        Ok(Extraction { meta, streams })
    };

    match tokio::time::timeout(EXTRACT_TIMEOUT, fut).await {
        Ok(result) => result,
        Err(_) => Err("Timed out while contacting YouTube.".to_string()),
    }
}

fn parse_meta(manifest: &YtManifest, fallback_id: &str) -> PartialMeta {
    let mut meta = PartialMeta {
        id: fallback_id.to_string(),
        ..Default::default()
    };

    for response in &manifest.extracted_manifest {
        let Some(details) = response.get("videoDetails") else {
            continue;
        };

        if let Some(id) = details.get("videoId").and_then(|v| v.as_str()) {
            meta.id = id.to_string();
        }
        if let Some(title) = details.get("title").and_then(|v| v.as_str()) {
            meta.title = title.to_string();
        }
        if let Some(author) = details.get("author").and_then(|v| v.as_str()) {
            meta.author = author.to_string();
        }
        if let Some(length) = details.get("lengthSeconds").and_then(|v| v.as_str()) {
            meta.duration_secs = length.parse().unwrap_or(0);
        }
        if let Some(views) = details.get("viewCount").and_then(|v| v.as_str()) {
            meta.view_count = views.parse().unwrap_or(0);
        }

        if let Some(thumbs) = details
            .get("thumbnail")
            .and_then(|t| t.get("thumbnails"))
            .and_then(|t| t.as_array())
        {
            meta.thumbnail = thumbs
                .iter()
                .filter_map(|t| {
                    let url = t.get("url")?.as_str()?.to_string();
                    let width = t.get("width").and_then(|w| w.as_u64()).unwrap_or(0);
                    Some((width, url))
                })
                .max_by_key(|(width, _)| *width)
                .map(|(_, url)| url);
        }

        if !meta.title.is_empty() {
            break;
        }
    }

    meta
}

fn describe_stream(stream: &YtStream) -> Option<(FormatKind, String, String)> {
    let video = real_codec(&stream.codec.vcodec);
    let audio = real_codec(&stream.codec.acodec);

    let kind = match (&video, &audio) {
        (Some(_), Some(_)) => FormatKind::VideoAudio,
        (None, Some(_)) => FormatKind::Audio,
        (Some(_), None) => FormatKind::VideoOnly,
        (None, None) => return None,
    };

    let ext = stream.ext.as_str();
    let size = stream.file_size.map(format_size);

    let (label, detail) = match kind {
        FormatKind::Audio => {
            let codec = audio
                .as_deref()
                .map(codec_label)
                .unwrap_or_else(|| "Audio".to_string());
            let bitrate = stream.tbr / 1000.0;
            let label = if bitrate >= 1.0 {
                format!("Audio · {:.0} kbps", bitrate)
            } else {
                "Audio".to_string()
            };
            let detail = join_detail(&[ext.to_uppercase(), codec, size.unwrap_or_default()]);
            (label, detail)
        }
        _ => {
            let label = if let Some(height) = stream.height {
                format!("{height}p")
            } else if !stream.quality_label.is_empty() {
                stream.quality_label.clone()
            } else {
                "Video".to_string()
            };
            let label = if stream.fps > 30 {
                format!("{label}{}", stream.fps)
            } else {
                label
            };
            let codec = video
                .as_deref()
                .map(codec_label)
                .unwrap_or_else(|| "Video".to_string());
            let detail = join_detail(&[ext.to_uppercase(), codec, size.unwrap_or_default()]);
            (label, detail)
        }
    };

    Some((kind, label, detail))
}

fn join_detail(parts: &[String]) -> String {
    parts
        .iter()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn real_codec(codec: &Option<String>) -> Option<String> {
    codec
        .as_deref()
        .filter(|c| !c.is_empty() && *c != "none")
        .map(|c| c.to_string())
}

fn codec_label(codec: &str) -> String {
    let lower = codec.to_ascii_lowercase();
    if lower.starts_with("avc1") || lower.starts_with("avc3") {
        "H.264".to_string()
    } else if lower.starts_with("hev1") || lower.starts_with("hvc1") {
        "H.265".to_string()
    } else if lower.starts_with("av01") {
        "AV1".to_string()
    } else if lower.starts_with("vp9") || lower.starts_with("vp09") {
        "VP9".to_string()
    } else if lower.starts_with("vp8") {
        "VP8".to_string()
    } else if lower.starts_with("opus") {
        "Opus".to_string()
    } else if lower.starts_with("mp4a") || lower.starts_with("aac") {
        "AAC".to_string()
    } else if lower.starts_with("vorbis") {
        "Vorbis".to_string()
    } else {
        codec
            .split('.')
            .next()
            .unwrap_or(codec)
            .to_ascii_uppercase()
    }
}

fn source_url(source: &YtStreamSource) -> Option<String> {
    match source {
        YtStreamSource::URL(url) if !url.is_empty() => Some(url.clone()),
        _ => None,
    }
}

/// Extract the video ID from common YouTube URL shapes, or accept a raw ID.
pub fn parse_video_id(input: &str) -> Option<String> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }

    if is_video_id(input) {
        return Some(input.to_string());
    }

    let candidate = if input.starts_with("http://") || input.starts_with("https://") {
        input.to_string()
    } else {
        format!("https://{input}")
    };
    let url = reqwest::Url::parse(&candidate).ok()?;
    let host = url.host_str()?.to_ascii_lowercase();
    let host = host
        .strip_prefix("www.")
        .or_else(|| host.strip_prefix("m."))
        .or_else(|| host.strip_prefix("music."))
        .unwrap_or(&host);

    let id = if host == "youtu.be" {
        url.path_segments()?.next()?.to_string()
    } else if host.ends_with("youtube.com") || host.ends_with("youtube-nocookie.com") {
        let path = url.path();
        let from_path = path
            .strip_prefix("/shorts/")
            .or_else(|| path.strip_prefix("/embed/"))
            .or_else(|| path.strip_prefix("/v/"))
            .or_else(|| path.strip_prefix("/live/"))
            .and_then(|rest| rest.split('/').next());

        if let Some(id) = from_path {
            id.to_string()
        } else {
            url.query_pairs()
                .find(|(key, _)| key == "v")
                .map(|(_, value)| value.into_owned())?
        }
    } else {
        return None;
    };

    is_video_id(&id).then_some(id)
}

fn is_video_id(value: &str) -> bool {
    value.len() == 11
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

#[derive(Debug)]
pub enum DownloadOutcome {
    Completed { size: u64 },
    Paused { received: u64 },
    Cancelled,
}

pub struct Progress {
    pub received: u64,
    pub total: Option<u64>,
    pub speed_bps: f64,
    pub eta_secs: Option<u64>,
}

/// Stream a direct media URL to disk.
///
/// Supports resuming from `start_offset` and cooperative pause/cancel.
pub async fn download_to_file(
    url: &str,
    dest: &Path,
    cancel: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    start_offset: u64,
    mut on_progress: impl FnMut(Progress),
) -> Result<DownloadOutcome, String> {
    let client = http_client();

    let existing = tokio::fs::metadata(dest)
        .await
        .map(|m| m.len())
        .unwrap_or(0);
    let offset = if start_offset > 0 && existing == start_offset {
        start_offset
    } else {
        0
    };

    let mut last_error = String::new();
    for (ua_name, ua) in [
        ("browser", BROWSER_UA),
        ("android", ANDROID_UA),
        ("ios", IOS_UA),
    ] {
        if cancel.load(Ordering::Relaxed) {
            return Ok(DownloadOutcome::Cancelled);
        }

        let mut request = client
            .get(url)
            .header("Accept", "*/*")
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("User-Agent", ua);
        if offset > 0 {
            request = request.header("Range", format!("bytes={offset}-"));
        }

        let response = match request.send().await {
            Ok(response) => response,
            Err(error) => {
                last_error = format!("[{ua_name}] {error}");
                continue;
            }
        };

        let status = response.status();
        if !status.is_success() {
            last_error = format!("[{ua_name}] server responded with HTTP {status}");
            continue;
        }

        let resumed = offset > 0 && status == reqwest::StatusCode::PARTIAL_CONTENT;
        let mut received = if resumed { offset } else { 0 };
        let total = response.content_length().map(|len| len + received);

        let mut file = if resumed {
            tokio::fs::OpenOptions::new()
                .append(true)
                .open(dest)
                .await
                .map_err(|e| format!("Could not open the target file: {e}"))?
        } else {
            if let Some(parent) = dest.parent() {
                tokio::fs::create_dir_all(parent)
                    .await
                    .map_err(|e| format!("Could not create the download folder: {e}"))?;
            }
            tokio::fs::File::create(dest)
                .await
                .map_err(|e| format!("Could not create the target file: {e}"))?
        };

        let mut stream = response.bytes_stream();
        let mut last_tick = Instant::now();
        let mut last_bytes = received;
        let mut last_report = Instant::now() - Duration::from_secs(1);

        on_progress(Progress {
            received,
            total,
            speed_bps: 0.0,
            eta_secs: None,
        });

        loop {
            if cancel.load(Ordering::Relaxed) {
                drop(file);
                let _ = tokio::fs::remove_file(dest).await;
                return Ok(DownloadOutcome::Cancelled);
            }

            if pause.load(Ordering::Relaxed) {
                use tokio::io::AsyncWriteExt;
                let _ = file.flush().await;
                return Ok(DownloadOutcome::Paused { received });
            }

            let chunk = match stream.next().await {
                Some(Ok(chunk)) => chunk,
                Some(Err(error)) => {
                    return Err(format!("Download interrupted: {error}"));
                }
                None => break,
            };

            use tokio::io::AsyncWriteExt;
            file.write_all(&chunk)
                .await
                .map_err(|e| format!("Could not write to the file: {e}"))?;
            received += chunk.len() as u64;

            let now = Instant::now();
            if now.duration_since(last_report) >= Duration::from_millis(120) {
                let elapsed = now.duration_since(last_tick).as_secs_f64();
                let speed = if elapsed > 0.0 {
                    (received.saturating_sub(last_bytes)) as f64 / elapsed
                } else {
                    0.0
                };
                if speed > 0.0 {
                    last_tick = now;
                    last_bytes = received;
                }
                let eta = total.and_then(|total| {
                    (speed > 1.0)
                        .then_some(((total.saturating_sub(received)) as f64 / speed) as u64)
                });
                on_progress(Progress {
                    received,
                    total,
                    speed_bps: speed,
                    eta_secs: eta,
                });
                last_report = now;
            }
        }

        use tokio::io::AsyncWriteExt;
        file.flush()
            .await
            .map_err(|e| format!("Could not finish writing the file: {e}"))?;

        on_progress(Progress {
            received,
            total: total.or(Some(received)),
            speed_bps: 0.0,
            eta_secs: Some(0),
        });

        return Ok(DownloadOutcome::Completed { size: received });
    }

    Err(if last_error.is_empty() {
        "Could not download this format.".to_string()
    } else {
        format!("Could not download this format. {last_error}")
    })
}

pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn format_speed(bytes_per_sec: f64) -> String {
    if bytes_per_sec <= 0.0 {
        return "—".to_string();
    }
    format!("{}/s", format_size(bytes_per_sec as u64))
}

pub fn format_eta(seconds: u64) -> String {
    if seconds == 0 {
        return "—".to_string();
    }
    let minutes = seconds / 60;
    let secs = seconds % 60;
    if minutes > 0 {
        format!("{minutes}m {secs:02}s")
    } else {
        format!("{secs}s")
    }
}

pub fn format_duration(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let secs = seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes}:{secs:02}")
    }
}

pub fn format_views(views: u64) -> String {
    if views >= 1_000_000_000 {
        format!("{:.1}B views", views as f64 / 1_000_000_000.0)
    } else if views >= 1_000_000 {
        format!("{:.1}M views", views as f64 / 1_000_000.0)
    } else if views >= 1_000 {
        format!("{:.1}K views", views as f64 / 1_000.0)
    } else {
        format!("{views} views")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_url_shapes() {
        let id = "dQw4w9WgXcQ";
        for input in [
            id,
            "https://youtu.be/dQw4w9WgXcQ",
            "https://youtu.be/dQw4w9WgXcQ?t=43",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://m.youtube.com/watch?v=dQw4w9WgXcQ&t=10s",
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://www.youtube.com/shorts/dQw4w9WgXcQ",
            "https://www.youtube.com/embed/dQw4w9WgXcQ",
            "https://www.youtube.com/live/dQw4w9WgXcQ?si=abc",
            "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ",
            "youtube.com/watch?v=dQw4w9WgXcQ",
        ] {
            assert_eq!(parse_video_id(input).as_deref(), Some(id), "input: {input}");
        }
    }

    #[test]
    fn rejects_non_youtube_input() {
        for input in ["", "hello", "https://example.com/watch?v=dQw4w9WgXcQ"] {
            assert_eq!(parse_video_id(input), None, "input: {input}");
        }
    }

    #[test]
    fn formats_sizes_and_durations() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_duration(65), "1:05");
        assert_eq!(format_duration(3725), "1:02:05");
        assert_eq!(format_views(1_500_000), "1.5M views");
    }
}
