# TubeGrab for Android

A lightweight YouTube downloader for Android written in pure Rust with
[Dioxus](https://dioxuslabs.com/) 0.7. The UI is English-only.

This directory is a standalone app, separate from the Telegram bot at the
repository root. It shares no runtime code with the bot.

## What it does

- Paste a YouTube video link, `youtu.be` short link, Shorts/Embed URL, or raw
  video ID.
- Fetch the title, channel, duration, views, and thumbnail.
- Pick a single-file video quality (SD resolutions YouTube muxes itself) or an
  audio-only track.
- Stream the download to the app folder with live progress, speed and ETA.
- Pause, resume, cancel, and retry downloads.
- Keep a persistent library of completed downloads with size and date.
- Dark and light themes.

## Stack

| Area | Choice |
| --- | --- |
| Language | Rust 2021 |
| UI | Dioxus 0.7.2, mobile WebView renderer |
| Async runtime | Tokio |
| YouTube extraction | [`tydle`](https://crates.io/crates/tydle) 0.1.15 |
| HTTP | `reqwest` with rustls |
| Styling | Hand-written CSS, dark/light themes |
| Android bridge | Small JNI layer for files, storage and clipboard |

## Scope and limitations

- **Single videos only.** Playlists and channels are out of scope for now.
- **No muxing.** YouTube serves high resolutions (1080p+) as separate video and
  audio tracks. Combining them needs a media muxer, so those streams are shown
  as unavailable instead of producing broken files. Single-file video is often
  limited to 240p–360p, depending on the video.
- **Audio is saved in its original container** (M4A/AAC or WebM/Opus). It is not
  converted to MP3.
- **No background service or notifications.** Downloads pause when the app is
  killed.
- **App-private storage.** Files are saved under the app's external files
  directory (`Android/data/com.komenome.tubegrab/files/TubeGrab`), falling back
  to internal storage. Sharing/opening files through the Android share sheet is
  not wired up yet.
- **No subtitles, thumbnails, or sponsor-block removal.**

Only download content you own or have permission to save. TubeGrab is not
affiliated with YouTube.

## Building

There is no local Android SDK/NDK setup required for development checks, but an
APK needs the Android toolchain.

### Local prerequisites

- Rust 1.85+ with Android targets:
  `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`,
  `i686-linux-android`
- JDK 17
- Android SDK platform 33, build-tools 33.0.2
- Android NDK `25.2.9519653`
- Dioxus CLI 0.7.2: `cargo install dioxus-cli --version 0.7.2 --locked`

Set `ANDROID_HOME`, `ANDROID_NDK_HOME`/`NDK_HOME`, and `JAVA_HOME`, then:

```bash
cd Android
dx build --release --platform android --target aarch64-linux-android
```

Passing `--target` is important: without it, dioxus-cli builds for the host
architecture (usually `x86_64`), and the resulting APK will not run on a phone.
The APK is written under `target/dx/tubegrab/release/android/app/build/outputs/apk/`.

### GitHub Actions

`.github/workflows/android.yml` builds an `arm64-v8a` APK on every push that
touches `Android/`. Open the workflow run and download the **TubeGrab-apk**
artifact. No release signing key is configured, so the APK is debug-signed;
install it with "Install unknown apps" enabled.

### Desktop check

The UI and download engine can be type-checked without the Android toolchain:

```bash
cd Android
cargo check --lib --bins --no-default-features
cargo test --lib --no-default-features
```

To try the desktop WebView renderer, add `--features desktop`. That path needs
the usual Linux WebKitGTK/OpenSSL development packages and is not required for
the APK build.

Notes:

- `mobile` is the Dioxus feature used for the Android build; `desktop` is only
  for local checking.
- The Android manifest lives in `android/AndroidManifest.xml` and is referenced
  from `Dioxus.toml`.
- Downloads are stored outside the app sandbox only when the external files
  directory is available; otherwise internal storage is used.
