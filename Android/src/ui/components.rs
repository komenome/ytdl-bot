use dioxus::prelude::*;

use crate::app::AppState;
use crate::engine;
use crate::models::{JobStatus, Screen};

pub use crate::engine::{format_duration, format_eta, format_size, format_speed, format_views};

pub fn format_date(timestamp: u64) -> String {
    let now = crate::storage::now_secs();
    if timestamp == 0 || timestamp > now {
        return "Just now".to_string();
    }
    let delta = now - timestamp;
    if delta < 60 {
        "Just now".to_string()
    } else if delta < 3_600 {
        format!("{}m ago", delta / 60)
    } else if delta < 86_400 {
        format!("{}h ago", delta / 3_600)
    } else if delta < 2_592_000 {
        format!("{}d ago", delta / 86_400)
    } else {
        format!("{}mo ago", delta / 2_592_000)
    }
}

pub fn format_count(count: usize) -> String {
    if count == 1 {
        "1 item".to_string()
    } else {
        format!("{count} items")
    }
}

#[component]
pub fn ProgressBar(progress: f64, #[props(default = false)] indeterminate: bool) -> Element {
    let pct = (progress.clamp(0.0, 1.0) * 100.0).max(0.0);
    rsx! {
        div { class: "progress-track",
            if indeterminate {
                div { class: "progress-fill indeterminate" }
            } else {
                div { class: "progress-fill", style: "width: {pct:.1}%" }
            }
        }
    }
}

#[component]
pub fn StatusChip(status: JobStatus) -> Element {
    let (label, class) = match status {
        JobStatus::Queued => ("Queued", "queued"),
        JobStatus::Downloading => ("Downloading", "downloading"),
        JobStatus::Paused => ("Paused", "paused"),
        JobStatus::Completed => ("Completed", "completed"),
        JobStatus::Failed => ("Failed", "failed"),
        JobStatus::Cancelled => ("Cancelled", "cancelled"),
    };
    rsx! {
        span { class: "chip chip-{class}",
            span { class: "chip-dot" }
            "{label}"
        }
    }
}

#[component]
pub fn BottomNav(app: AppState) -> Element {
    let current = *app.screen.read();
    let active_downloads = app
        .jobs
        .read()
        .iter()
        .filter(|job| job.status.is_active())
        .count();

    let items = [
        (Screen::Home, "Home", "nav-home"),
        (Screen::Downloads, "Downloads", "nav-downloads"),
        (Screen::Library, "Library", "nav-library"),
        (Screen::Settings, "Settings", "nav-settings"),
    ];

    rsx! {
        nav { class: "bottom-nav",
            for (screen, label, icon) in items {
                button {
                    key: "{label}",
                    class: if current == screen { "nav-item active" } else { "nav-item" },
                    onclick: move |_| {
                        let mut target = app.screen;
                        target.set(screen);
                    },
                    div { class: "nav-icon-wrap",
                        {nav_icon(icon)}
                        if screen == Screen::Downloads && active_downloads > 0 {
                            span { class: "nav-badge", "{active_downloads}" }
                        }
                    }
                    span { class: "nav-label", "{label}" }
                }
            }
        }
    }
}

fn nav_icon(name: &str) -> Element {
    match name {
        "nav-home" => rsx! { IconHome {} },
        "nav-downloads" => rsx! { IconDownload {} },
        "nav-library" => rsx! { IconLibrary {} },
        _ => rsx! { IconSettings {} },
    }
}

#[component]
pub fn IconHome() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.9",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M3 10.8 12 3l9 7.8" }
            path { d: "M5.5 9.4V20a1 1 0 0 0 1 1H10v-6h4v6h3.5a1 1 0 0 0 1-1V9.4" }
        }
    }
}

#[component]
pub fn IconDownload() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.9",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M12 3v12" }
            path { d: "m7.5 10.5 4.5 4.5 4.5-4.5" }
            path { d: "M4.5 20.5h15" }
        }
    }
}

#[component]
pub fn IconLibrary() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.9",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            rect { x: "3", y: "4", width: "7.5", height: "7.5", rx: "1.8" }
            rect { x: "13.5", y: "4", width: "7.5", height: "7.5", rx: "1.8" }
            rect { x: "3", y: "14.5", width: "7.5", height: "5.5", rx: "1.8" }
            path { d: "M13.5 17.2h7.5" }
            path { d: "M13.5 20h4.5" }
        }
    }
}

#[component]
pub fn IconSettings() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.9",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            circle { cx: "12", cy: "12", r: "3.2" }
            path { d: "M19.4 15a1.7 1.7 0 0 0 .34 1.87l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06A1.7 1.7 0 0 0 15 19.4a1.7 1.7 0 0 0-1 1.55V21a2 2 0 1 1-4 0v-.09A1.7 1.7 0 0 0 9 19.4a1.7 1.7 0 0 0-1.87.34l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.7 1.7 0 0 0 4.6 15a1.7 1.7 0 0 0-1.55-1H3a2 2 0 1 1 0-4h.09A1.7 1.7 0 0 0 4.6 9a1.7 1.7 0 0 0-.34-1.87l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.7 1.7 0 0 0 9 4.6a1.7 1.7 0 0 0 1-1.55V3a2 2 0 1 1 4 0v.09A1.7 1.7 0 0 0 15 4.6a1.7 1.7 0 0 0 1.87-.34l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.7 1.7 0 0 0 19.4 9c.2.6.76 1 1.55 1H21a2 2 0 1 1 0 4h-.09a1.7 1.7 0 0 0-1.51 1Z" }
        }
    }
}

#[component]
pub fn IconLink() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.9",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M10 13.5a4 4 0 0 0 5.66 0l2.5-2.5a4 4 0 0 0-5.66-5.66l-1.2 1.2" }
            path { d: "M14 10.5a4 4 0 0 0-5.66 0l-2.5 2.5a4 4 0 0 0 5.66 5.66l1.2-1.2" }
        }
    }
}

#[component]
pub fn IconPaste() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.9",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            rect { x: "7", y: "4", width: "10", height: "17", rx: "2" }
            path { d: "M9 4.5V3.5A1.5 1.5 0 0 1 10.5 2h3A1.5 1.5 0 0 1 15 3.5v1" }
            path { d: "M9.5 10h5" }
            path { d: "M9.5 14h5" }
        }
    }
}

#[component]
pub fn IconSearch() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.9",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            circle { cx: "11", cy: "11", r: "6.5" }
            path { d: "m20 20-4.2-4.2" }
        }
    }
}

#[component]
pub fn IconClose() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M6 6l12 12" }
            path { d: "M18 6 6 18" }
        }
    }
}

#[component]
pub fn IconCheck() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2.2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "m4.5 12.5 5 5 10-11" }
        }
    }
}

#[component]
pub fn IconPause() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "currentColor",
            rect { x: "6.5", y: "5", width: "4", height: "14", rx: "1.2" }
            rect { x: "13.5", y: "5", width: "4", height: "14", rx: "1.2" }
        }
    }
}

#[component]
pub fn IconPlay() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "currentColor",
            path { d: "M8 5.2v13.6a1 1 0 0 0 1.52.85l11-6.8a1 1 0 0 0 0-1.7l-11-6.8A1 1 0 0 0 8 5.2Z" }
        }
    }
}

#[component]
pub fn IconTrash() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.9",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M4 7h16" }
            path { d: "M9.5 7V5.2A1.2 1.2 0 0 1 10.7 4h2.6a1.2 1.2 0 0 1 1.2 1.2V7" }
            path { d: "M6.5 7l.9 12.1A1.9 1.9 0 0 0 9.3 21h5.4a1.9 1.9 0 0 0 1.9-1.9L17.5 7" }
            path { d: "M10 11v6" }
            path { d: "M14 11v6" }
        }
    }
}

#[component]
pub fn IconRefresh() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.9",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M20 11a8 8 0 1 0-2.3 5.7" }
            path { d: "M20 4v7h-7" }
        }
    }
}

#[component]
pub fn IconMoon() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.9",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M20.5 14.2A8.5 8.5 0 0 1 9.8 3.5 8.5 8.5 0 1 0 20.5 14.2Z" }
        }
    }
}

#[component]
pub fn IconSun() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.9",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            circle { cx: "12", cy: "12", r: "4" }
            path { d: "M12 2.5v2" }
            path { d: "M12 19.5v2" }
            path { d: "M2.5 12h2" }
            path { d: "M19.5 12h2" }
            path { d: "m5.1 5.1 1.4 1.4" }
            path { d: "m17.5 17.5 1.4 1.4" }
            path { d: "m5.1 18.9 1.4-1.4" }
            path { d: "m17.5 6.5 1.4-1.4" }
        }
    }
}

#[component]
pub fn IconFilm() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.9",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            rect { x: "3", y: "4.5", width: "18", height: "15", rx: "2.2" }
            path { d: "M7.5 4.5v15" }
            path { d: "M16.5 4.5v15" }
            path { d: "M3 9.5h4.5" }
            path { d: "M16.5 9.5H21" }
            path { d: "M3 14.5h4.5" }
            path { d: "M16.5 14.5H21" }
        }
    }
}

#[component]
pub fn IconMusic() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.9",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M9 18V6.5l10-2v11" }
            circle { cx: "6.5", cy: "18", r: "2.5" }
            circle { cx: "16.5", cy: "15.5", r: "2.5" }
        }
    }
}

#[component]
pub fn IconFolder() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.9",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M3.5 7.5A2.5 2.5 0 0 1 6 5h3l2 2h7a2.5 2.5 0 0 1 2.5 2.5v7A2.5 2.5 0 0 1 18 19H6a2.5 2.5 0 0 1-2.5-2.5Z" }
        }
    }
}

#[component]
pub fn IconAlert() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.9",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M12 3.5 21 19.5H3Z" }
            path { d: "M12 9v4.5" }
            path { d: "M12 16.8v.2" }
        }
    }
}

#[component]
pub fn IconChevron() -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "m9 5 7 7-7 7" }
        }
    }
}

#[component]
pub fn EmptyState(title: String, message: String, icon: String) -> Element {
    rsx! {
        div { class: "empty-state",
            div { class: "empty-icon", {empty_icon(&icon)} }
            h3 { "{title}" }
            p { "{message}" }
        }
    }
}

fn empty_icon(name: &str) -> Element {
    match name {
        "download" => rsx! { IconDownload {} },
        "library" => rsx! { IconLibrary {} },
        "search" => rsx! { IconSearch {} },
        "folder" => rsx! { IconFolder {} },
        _ => rsx! { IconFilm {} },
    }
}

pub fn size_label(bytes: u64) -> String {
    if bytes == 0 {
        "Unknown size".to_string()
    } else {
        engine::format_size(bytes)
    }
}
