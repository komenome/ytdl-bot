use dioxus::prelude::*;

use crate::app::AppState;
use crate::paths;
use crate::storage;
use crate::ui::components::*;

#[component]
pub fn SettingsScreen() -> Element {
    let app = use_context::<AppState>();
    let settings = *app.settings.read();
    let library_count = app.library.read().len();
    let downloads_dir = paths::path_display(&paths::downloads_dir());
    let downloads_size = format_size(storage::downloads_size());

    rsx! {
        header { class: "screen-header",
            div {
                h2 { "Settings" }
                p { class: "screen-sub", "Preferences, storage and about" }
            }
        }

        section { class: "settings-group",
            h3 { class: "group-title", "Appearance" }
            div { class: "settings-card",
                div { class: "setting-row",
                    div { class: "setting-icon", IconMoon {} }
                    div { class: "setting-copy",
                        span { class: "setting-title", "Dark theme" }
                        span { class: "setting-sub", "Easier on the eyes at night" }
                    }
                    button {
                        class: if settings.dark_mode { "switch on" } else { "switch" },
                        onclick: move |_| {
                            let mut next = *app.settings.read();
                            next.dark_mode = !next.dark_mode;
                            let mut signal = app.settings;
                            signal.set(next);
                            storage::save_settings(&next);
                        },
                        div { class: "switch-knob" }
                    }
                }
                div { class: "divider" }
                div { class: "setting-row",
                    div { class: "setting-icon", IconMusic {} }
                    div { class: "setting-copy",
                        span { class: "setting-title", "Prefer audio" }
                        span { class: "setting-sub", "Open the audio tab first when available" }
                    }
                    button {
                        class: if settings.default_audio { "switch on" } else { "switch" },
                        onclick: move |_| {
                            let mut next = *app.settings.read();
                            next.default_audio = !next.default_audio;
                            let mut signal = app.settings;
                            signal.set(next);
                            storage::save_settings(&next);
                        },
                        div { class: "switch-knob" }
                    }
                }
            }
        }

        section { class: "settings-group",
            h3 { class: "group-title", "Storage" }
            div { class: "settings-card",
                div { class: "setting-block",
                    span { class: "setting-title", "Download folder" }
                    code { class: "path-code", "{downloads_dir}" }
                    div { class: "setting-inline",
                        span { class: "setting-sub", "{downloads_size} used" }
                        button {
                            class: "text-btn",
                            onclick: move |_| app.copy_text(downloads_dir.clone()),
                            "Copy path"
                        }
                    }
                }
                div { class: "divider" }
                div { class: "setting-row",
                    div { class: "setting-icon", IconLibrary {} }
                    div { class: "setting-copy",
                        span { class: "setting-title", "Library" }
                        span { class: "setting-sub", "{format_count(library_count)} saved" }
                    }
                    button {
                        class: "text-btn danger-text",
                        disabled: library_count == 0,
                        onclick: move |_| {
                            let mut eval = dioxus::document::eval(
                                r#"dioxus.send(confirm("Delete every downloaded file from the library?"));"#,
                            );
                            let app = app;
                            spawn(async move {
                                if let Ok(true) = eval.recv::<bool>().await {
                                    app.clear_library();
                                }
                            });
                        },
                        "Clear"
                    }
                }
            }
        }

        section { class: "settings-group",
            h3 { class: "group-title", "About" }
            div { class: "settings-card about-card",
                div { class: "about-head",
                    div { class: "brand-mark small", IconDownload {} }
                    div {
                        span { class: "setting-title", "TubeGrab" }
                        span { class: "setting-sub", "Version {env!(\"CARGO_PKG_VERSION\")}" }
                    }
                }
                p { class: "about-text",
                    "A lightweight YouTube downloader built with Rust and Dioxus. Metadata is fetched with a native extractor and media is streamed straight to your device — no external binaries required."
                }
                div { class: "about-tags",
                    span { class: "tag", "Pure Rust" }
                    span { class: "tag", "Offline library" }
                    span { class: "tag", "No ads" }
                }
            }
        }

        p { class: "legal",
            "Only download content you own or have permission to save. TubeGrab is not affiliated with YouTube."
        }
    }
}
