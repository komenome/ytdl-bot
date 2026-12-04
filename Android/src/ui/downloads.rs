use dioxus::prelude::*;

use crate::app::AppState;
use crate::models::{DownloadJob, JobStatus};
use crate::ui::components::*;

#[component]
pub fn Downloads() -> Element {
    let app = use_context::<AppState>();
    let jobs = app.jobs.read().clone();

    let active = jobs.iter().filter(|job| job.status.is_active()).count();
    let finished = jobs.len().saturating_sub(active);

    rsx! {
        header { class: "screen-header",
            div {
                h2 { "Downloads" }
                p { class: "screen-sub",
                    if active > 0 {
                        "{active} active · {finished} finished"
                    } else if finished > 0 {
                        "{finished} finished"
                    } else {
                        "Nothing in the queue"
                    }
                }
            }
            if finished > 0 {
                button {
                    class: "text-btn",
                    onclick: move |_| app.clear_finished(),
                    "Clear finished"
                }
            }
        }

        if jobs.is_empty() {
            EmptyState {
                title: "No downloads yet".to_string(),
                message: "Paste a YouTube link on the Home tab to start your first download.".to_string(),
                icon: "download".to_string(),
            }
        } else {
            div { class: "job-list",
                for job in jobs.iter().rev().cloned() {
                    {job_card(&app, &job)}
                }
            }
        }

        div { class: "storage-hint",
            span { class: "storage-dot" }
            p { "Downloads are saved in the app folder. Use the Library tab to manage saved files." }
        }
    }
}

fn job_card(app: &AppState, job: &DownloadJob) -> Element {
    let app = *app;
    let id = job.id.clone();
    let title = job.title.clone();
    let author = job.author.clone();
    let thumbnail = job.thumbnail.clone();
    let format_label = job.format.label.clone();
    let status = job.status;
    let progress = job.progress();
    let received = format_size(job.received);
    let total = job
        .total
        .map(format_size)
        .unwrap_or_else(|| "—".to_string());
    let speed = format_speed(job.speed_bps);
    let eta = job
        .eta_secs
        .map(format_eta)
        .unwrap_or_else(|| "—".to_string());
    let error = job.error.clone();
    let path = job.path.clone();
    let size = format_size(job.received);

    rsx! {
        div { class: "job-card",
            div { class: "job-top",
                if let Some(thumbnail) = thumbnail {
                    img { class: "job-thumb", src: "{thumbnail}", alt: "", loading: "lazy" }
                } else {
                    div { class: "job-thumb job-thumb-placeholder", IconFilm {} }
                }
                div { class: "job-info",
                    h3 { "{title}" }
                    div { class: "job-sub", "{author}" }
                    div { class: "job-tags",
                        StatusChip { status }
                        span { class: "job-format", "{format_label}" }
                    }
                }
            }

            if matches!(status, JobStatus::Downloading | JobStatus::Paused | JobStatus::Queued) {
                div { class: "job-progress",
                    ProgressBar { progress }
                    div { class: "job-stats",
                        span { "{received} / {total}" }
                        if status == JobStatus::Downloading {
                            span { "{speed}" }
                            span { "ETA {eta}" }
                        } else if status == JobStatus::Paused {
                            span { class: "muted", "Paused" }
                        } else {
                            span { class: "muted", "Waiting…" }
                        }
                    }
                }
            }

            if status == JobStatus::Completed {
                div { class: "job-complete",
                    span { class: "complete-icon", IconCheck {} }
                    div {
                        span { class: "complete-title", "Saved · {size}" }
                        if let Some(path) = &path {
                            span { class: "complete-path", "{path}" }
                        }
                    }
                }
            }

            if let Some(error) = error {
                div { class: "job-error",
                    span { class: "error-icon", IconAlert {} }
                    p { "{error}" }
                }
            }

            div { class: "job-actions",
                {match status {
                    JobStatus::Downloading => rsx! {
                        button {
                            class: "action-btn",
                            onclick: {
                                let id = id.clone();
                                move |_| app.pause_job(&id)
                            },
                            IconPause {}
                            "Pause"
                        }
                        button {
                            class: "action-btn danger",
                            onclick: {
                                let id = id.clone();
                                move |_| app.cancel_job(&id)
                            },
                            IconClose {}
                            "Cancel"
                        }
                    },
                    JobStatus::Paused => rsx! {
                        button {
                            class: "action-btn primary",
                            onclick: {
                                let id = id.clone();
                                move |_| app.resume_job(&id)
                            },
                            IconPlay {}
                            "Resume"
                        }
                        button {
                            class: "action-btn danger",
                            onclick: {
                                let id = id.clone();
                                move |_| app.cancel_job(&id)
                            },
                            IconClose {}
                            "Cancel"
                        }
                    },
                    JobStatus::Queued => rsx! {
                        button {
                            class: "action-btn danger",
                            onclick: {
                                let id = id.clone();
                                move |_| app.cancel_job(&id)
                            },
                            IconClose {}
                            "Cancel"
                        }
                    },
                    JobStatus::Failed | JobStatus::Cancelled => rsx! {
                        button {
                            class: "action-btn primary",
                            onclick: {
                                let id = id.clone();
                                move |_| app.retry_job(&id)
                            },
                            IconRefresh {}
                            "Retry"
                        }
                        button {
                            class: "action-btn",
                            onclick: {
                                let id = id.clone();
                                move |_| app.remove_job(&id)
                            },
                            IconTrash {}
                            "Remove"
                        }
                    },
                    JobStatus::Completed => rsx! {
                        if let Some(path) = path.clone() {
                            button {
                                class: "action-btn",
                                onclick: move |_| app.copy_text(path.clone()),
                                IconFolder {}
                                "Copy path"
                            }
                        }
                        button {
                            class: "action-btn",
                            onclick: {
                                let id = id.clone();
                                move |_| app.remove_job(&id)
                            },
                            IconCheck {}
                            "Done"
                        }
                    },
                }}
            }
        }
    }
}
