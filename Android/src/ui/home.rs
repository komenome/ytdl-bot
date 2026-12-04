use dioxus::prelude::*;

use crate::app::AppState;
use crate::models::{FormatKind, MediaFormat, VideoMeta};
use crate::ui::components::*;

#[component]
pub fn Home() -> Element {
    let app = use_context::<AppState>();
    let dark = app.settings.read().dark_mode;
    let url = app.url_input.read().clone();
    let analyze = app.analyze.read().clone();
    let tab = *app.format_tab.read();

    let selected = analyze.meta.as_ref().and_then(|meta| {
        meta.formats
            .iter()
            .find(|format| Some(format.itag) == analyze.selected_itag && format.kind == tab)
            .cloned()
    });

    let loading = analyze.loading;

    rsx! {
        header { class: "home-header",
            div { class: "brand",
                div { class: "brand-mark", IconDownload {} }
                div { class: "brand-text",
                    h1 { "TubeGrab" }
                    p { "YouTube downloader" }
                }
            }
            button {
                class: "theme-toggle",
                title: "Toggle theme",
                onclick: move |_| app.toggle_theme(),
                if dark { IconSun {} } else { IconMoon {} }
            }
        }

        if analyze.meta.is_none() {
            section { class: "hero",
                div { class: "hero-glow" }
                h2 { "Save videos and audio in seconds." }
                p { "Paste a YouTube link, choose a format, and download it straight to your device." }
            }
        }

        div { class: "input-card",
            div { class: "input-shell",
                span { class: "input-icon", IconLink {} }
                input {
                    class: "url-input",
                    r#type: "url",
                    inputmode: "url",
                    autocapitalize: "off",
                    autocorrect: "off",
                    spellcheck: "false",
                    placeholder: "Paste a YouTube link",
                    value: "{url}",
                    oninput: move |event| {
                        let mut input = app.url_input;
                        input.set(event.value());
                    },
                    onkeydown: move |event| {
                        if event.key() == Key::Enter {
                            app.analyze_url();
                        }
                    },
                }
                button {
                    class: "paste-btn",
                    title: "Paste from clipboard",
                    onclick: move |_| app.paste_clipboard(),
                    IconPaste {}
                }
            }

            button {
                class: "btn btn-primary analyze-btn",
                disabled: loading,
                onclick: move |_| app.analyze_url(),
                if loading {
                    span { class: "spinner" }
                    "Analyzing…"
                } else {
                    IconSearch {}
                    "Analyze link"
                }
            }

            if let Some(error) = &analyze.error {
                div { class: "error-banner",
                    span { class: "error-icon", IconAlert {} }
                    p { "{error}" }
                }
            }
        }

        if loading {
            div { class: "loading-card",
                div { class: "skeleton skeleton-thumb" }
                div { class: "skeleton-lines",
                    div { class: "skeleton skeleton-line w-80" }
                    div { class: "skeleton skeleton-line w-50" }
                }
                div { class: "loading-status",
                    span { class: "spinner" }
                    "Fetching video details…"
                }
            }
        }

        if let Some(meta) = analyze.meta.clone() {
            {video_card(&meta)}

            div { class: "section-head",
                h3 { "Choose a format" }
                span { class: "muted",
                    "{meta.formats.iter().filter(|f| f.kind == tab).count()} available"
                }
            }

            div { class: "tabs",
                button {
                    class: if tab == FormatKind::VideoAudio { "tab active" } else { "tab" },
                    onclick: move |_| {
                        let mut format_tab = app.format_tab;
                        format_tab.set(FormatKind::VideoAudio);
                        let meta = app.analyze.read().meta.clone();
                        if let Some(meta) = meta {
                            if let Some(first) = meta.formats.iter().find(|f| f.kind == FormatKind::VideoAudio) {
                                app.select_format(first.itag);
                            }
                        }
                    },
                    IconFilm {}
                    span { "Video" }
                }
                button {
                    class: if tab == FormatKind::Audio { "tab active" } else { "tab" },
                    onclick: move |_| {
                        let mut format_tab = app.format_tab;
                        format_tab.set(FormatKind::Audio);
                        let meta = app.analyze.read().meta.clone();
                        if let Some(meta) = meta {
                            if let Some(first) = meta.formats.iter().find(|f| f.kind == FormatKind::Audio) {
                                app.select_format(first.itag);
                            }
                        }
                    },
                    IconMusic {}
                    span { "Audio" }
                }
            }

            {format_list(&app, &meta, tab, analyze.selected_itag)}

            if tab == FormatKind::VideoAudio {
                div { class: "note",
                    span { class: "note-icon", IconAlert {} }
                    p {
                        "Pre-merged video is limited to the resolutions YouTube provides in a single file. "
                        "Higher resolutions need separate audio and video tracks, which this version does not combine yet."
                    }
                }
            }

            if let Some(format) = selected {
                {download_bar(&app, &meta, &format)}
            }
        } else if !loading {
            {getting_started()}
        }
    }
}

fn video_card(meta: &VideoMeta) -> Element {
    let thumbnail = meta.thumbnail.clone();
    let title = meta.title.clone();
    let author = meta.author.clone();
    let duration = format_duration(meta.duration_secs);
    let views = format_views(meta.view_count);

    rsx! {
        div { class: "video-card",
            div { class: "thumb-wrap",
                if let Some(thumbnail) = thumbnail {
                    img { class: "thumb", src: "{thumbnail}", alt: "Video thumbnail", loading: "lazy" }
                } else {
                    div { class: "thumb thumb-placeholder", IconFilm {} }
                }
                span { class: "duration-badge", "{duration}" }
                div { class: "thumb-shade" }
            }
            div { class: "video-info",
                h3 { "{title}" }
                div { class: "video-meta",
                    span { "{author}" }
                    span { class: "dot" }
                    span { "{views}" }
                }
            }
        }
    }
}

fn format_list(
    app: &AppState,
    meta: &VideoMeta,
    tab: FormatKind,
    selected: Option<u16>,
) -> Element {
    let options: Vec<MediaFormat> = meta
        .formats
        .iter()
        .filter(|format| format.kind == tab)
        .cloned()
        .collect();

    if options.is_empty() {
        return rsx! {
            div { class: "empty-format",
                if tab == FormatKind::Audio {
                    IconMusic {}
                    p { "No standalone audio format is available for this video." }
                } else {
                    IconFilm {}
                    p { "No single-file video format is available. Try the audio tab." }
                }
            }
        };
    }

    let app = *app;

    rsx! {
        div { class: "format-list",
            for format in options {
                button {
                    key: "{format.itag}",
                    class: if selected == Some(format.itag) { "format-row selected" } else { "format-row" },
                    onclick: {
                        let itag = format.itag;
                        move |_| app.select_format(itag)
                    },
                    div { class: "format-icon",
                        if format.kind == FormatKind::Audio { IconMusic {} } else { IconFilm {} }
                    }
                    div { class: "format-copy",
                        div { class: "format-label", "{format.label}" }
                        div { class: "format-detail", "{format.detail}" }
                    }
                    div { class: "format-tail",
                        span { class: "format-size", {size_label(format.size.unwrap_or(0))} }
                        div {
                            class: if selected == Some(format.itag) { "radio checked" } else { "radio" },
                            if selected == Some(format.itag) { div { class: "radio-dot" } }
                        }
                    }
                }
            }
        }
    }
}

fn download_bar(app: &AppState, meta: &VideoMeta, format: &MediaFormat) -> Element {
    let app = *app;
    let meta = meta.clone();
    let format_for_click = format.clone();
    let label = format.label.clone();
    let detail = format.detail.clone();
    let size = size_label(format.size.unwrap_or(0));

    rsx! {
        div { class: "download-bar",
            div { class: "download-summary",
                span { class: "download-label", "{label}" }
                span { class: "download-detail", "{detail} · {size}" }
            }
            button {
                class: "btn btn-primary download-btn",
                onclick: move |_| {
                    app.start_download(meta.clone(), format_for_click.clone());
                },
                IconDownload {}
                "Download"
            }
        }
    }
}

fn getting_started() -> Element {
    rsx! {
        div { class: "steps",
            div { class: "step",
                div { class: "step-number", "1" }
                div { class: "step-copy",
                    h4 { "Copy a link" }
                    p { "Open YouTube and copy any video link from the share menu." }
                }
            }
            div { class: "step",
                div { class: "step-number", "2" }
                div { class: "step-copy",
                    h4 { "Pick a format" }
                    p { "Choose a video resolution or extract the audio track." }
                }
            }
            div { class: "step",
                div { class: "step-number", "3" }
                div { class: "step-copy",
                    h4 { "Save to your device" }
                    p { "Downloads are stored in the app folder and listed in your library." }
                }
            }
        }

        div { class: "feature-row",
            div { class: "feature-pill", IconFilm {}, span { "Video" } }
            div { class: "feature-pill", IconMusic {}, span { "Audio" } }
            div { class: "feature-pill", IconFolder {}, span { "Offline" } }
        }
    }
}
