use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use dioxus::prelude::*;

use crate::engine::{self, DownloadOutcome};
use crate::models::{
    AnalyzeState, DownloadJob, FormatKind, JobStatus, LibraryItem, MediaFormat, Screen, Settings,
    Toast, ToastKind, VideoMeta,
};
use crate::paths;
use crate::platform;
use crate::storage;
use crate::ui::{BottomNav, Downloads, Home, Library, SettingsScreen};

const CSS: &str = include_str!("../assets/main.css");

#[component]
pub fn App() -> Element {
    let state = use_context_provider(AppState::new);
    let screen = *state.screen.read();
    let dark = state.settings.read().dark_mode;
    let toast = state.toast.read().clone();

    rsx! {
        document::Title { "TubeGrab" }
        document::Meta {
            name: "viewport",
            content: "width=device-width, initial-scale=1, viewport-fit=cover",
        }
        document::Meta { name: "theme-color", content: if dark { "#0b0d12" } else { "#f4f5fa" } }
        document::Style { "{CSS}" }

        div { class: if dark { "app theme-dark" } else { "app theme-light" },
            main { class: "main-scroll",
                {match screen {
                    Screen::Home => rsx! { Home {} },
                    Screen::Downloads => rsx! { Downloads {} },
                    Screen::Library => rsx! { Library {} },
                    Screen::Settings => rsx! { SettingsScreen {} },
                }}
            }

            BottomNav { app: state }

            if let Some(toast) = toast {
                div { class: toast_class(toast.kind),
                    span { class: "toast-icon",
                        match toast.kind {
                            ToastKind::Success => rsx! { crate::ui::components::IconCheck {} },
                            ToastKind::Error => rsx! { crate::ui::components::IconAlert {} },
                            ToastKind::Info => rsx! { crate::ui::components::IconLink {} },
                        }
                    }
                    p { "{toast.message}" }
                    button {
                        class: "toast-close",
                        onclick: move |_| state.dismiss_toast(),
                        crate::ui::components::IconClose {}
                    }
                }
            }
        }
    }
}

fn toast_class(kind: ToastKind) -> String {
    match kind {
        ToastKind::Info => "toast toast-info".to_string(),
        ToastKind::Success => "toast toast-success".to_string(),
        ToastKind::Error => "toast toast-error".to_string(),
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct AppState {
    pub screen: Signal<Screen>,
    pub url_input: Signal<String>,
    pub analyze: Signal<AnalyzeState>,
    pub jobs: Signal<Vec<DownloadJob>>,
    pub library: Signal<Vec<LibraryItem>>,
    pub settings: Signal<Settings>,
    pub toast: Signal<Option<Toast>>,
    pub format_tab: Signal<FormatKind>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            screen: Signal::new_maybe_sync(Screen::Home),
            url_input: Signal::new_maybe_sync(String::new()),
            analyze: Signal::new_maybe_sync(AnalyzeState::default()),
            jobs: Signal::new_maybe_sync(Vec::new()),
            library: Signal::new_maybe_sync(storage::load_library()),
            settings: Signal::new_maybe_sync(storage::load_settings()),
            toast: Signal::new_maybe_sync(None),
            format_tab: Signal::new_maybe_sync(FormatKind::VideoAudio),
        }
    }

    pub fn notify(mut self, message: impl Into<String>, kind: ToastKind) {
        let toast = Toast {
            message: message.into(),
            kind,
        };
        self.toast.set(Some(toast.clone()));
        spawn(async move {
            tokio::time::sleep(Duration::from_millis(2800)).await;
            let current = self.toast.read().clone();
            if current.as_ref() == Some(&toast) {
                self.toast.set(None);
            }
        });
    }

    pub fn dismiss_toast(mut self) {
        self.toast.set(None);
    }

    pub fn toggle_theme(mut self) {
        let dark = self.settings.read().dark_mode;
        let mut next = *self.settings.read();
        next.dark_mode = !dark;
        self.settings.set(next.clone());
        storage::save_settings(&next);
    }

    pub fn paste_clipboard(mut self) {
        if let Some(text) = platform::read_clipboard() {
            let text = text.trim().to_string();
            if !text.is_empty() {
                self.url_input.set(text);
                self.notify("Pasted link from clipboard", ToastKind::Info);
                return;
            }
        }

        let mut eval = dioxus::document::eval(
            r#"navigator.clipboard.readText()
                .then((text) => dioxus.send(text || ""))
                .catch(() => dioxus.send(""));"#,
        );
        spawn(async move {
            match eval.recv::<String>().await {
                Ok(text) if !text.trim().is_empty() => {
                    self.url_input.set(text.trim().to_string());
                    self.notify("Pasted link from clipboard", ToastKind::Info);
                }
                _ => self.notify(
                    "Clipboard is empty or unavailable — paste with the keyboard instead.",
                    ToastKind::Info,
                ),
            }
        });
    }

    pub fn analyze_url(mut self) {
        let url = self.url_input.read().trim().to_string();
        if url.is_empty() {
            self.notify("Paste a YouTube link first.", ToastKind::Info);
            return;
        }

        self.analyze.set(AnalyzeState {
            loading: true,
            ..Default::default()
        });

        let mut state = self.analyze;
        let mut app = self;
        spawn(async move {
            match engine::analyze(&url).await {
                Ok(meta) => {
                    let prefer_audio = app.settings.read().default_audio;
                    let has_video = meta
                        .formats
                        .iter()
                        .any(|f| f.kind == FormatKind::VideoAudio);
                    let has_audio = meta.formats.iter().any(|f| f.kind == FormatKind::Audio);
                    let tab = if prefer_audio && has_audio {
                        FormatKind::Audio
                    } else if has_video {
                        FormatKind::VideoAudio
                    } else {
                        FormatKind::Audio
                    };
                    let default = meta
                        .formats
                        .iter()
                        .find(|f| f.kind == tab)
                        .or_else(|| meta.formats.first())
                        .map(|f| f.itag);
                    app.format_tab.set(tab);
                    state.set(AnalyzeState {
                        loading: false,
                        error: None,
                        meta: Some(meta),
                        selected_itag: default,
                    });
                }
                Err(error) => {
                    state.set(AnalyzeState {
                        loading: false,
                        error: Some(error),
                        meta: None,
                        selected_itag: None,
                    });
                }
            }
        });
    }

    pub fn reset_analysis(mut self) {
        self.analyze.set(AnalyzeState::default());
        self.url_input.set(String::new());
    }

    pub fn select_format(self, itag: u16) {
        let mut state = self.analyze;
        let mut guard = state.write();
        guard.selected_itag = Some(itag);
    }

    pub fn start_download(mut self, meta: VideoMeta, format: MediaFormat) {
        let duplicate = self.jobs.read().iter().any(|job| {
            job.video_id == meta.id && job.format.itag == format.itag && job.status.is_active()
        });
        if duplicate {
            self.notify("That format is already downloading.", ToastKind::Info);
            return;
        }

        let path = paths::download_path(&meta.title, &format.ext, format.itag);
        let id = uuid::Uuid::new_v4().to_string();
        let job = DownloadJob {
            id,
            video_id: meta.id.clone(),
            title: meta.title.clone(),
            author: meta.author.clone(),
            thumbnail: meta.thumbnail.clone(),
            format,
            status: JobStatus::Queued,
            received: 0,
            total: None,
            speed_bps: 0.0,
            eta_secs: None,
            path: Some(paths::path_display(&path)),
            error: None,
            cancel: Arc::new(AtomicBool::new(false)),
            pause: Arc::new(AtomicBool::new(false)),
        };

        self.jobs.write().push(job.clone());
        self.screen.set(Screen::Downloads);
        self.notify("Download started", ToastKind::Success);
        spawn(run_download(self, job, path, false));
    }

    pub fn pause_job(self, id: &str) {
        let mut jobs = self.jobs;
        let mut guard = jobs.write();
        if let Some(job) = guard.iter_mut().find(|job| job.id == id) {
            if job.status == JobStatus::Downloading {
                job.pause.store(true, Ordering::Relaxed);
                job.status = JobStatus::Paused;
                job.speed_bps = 0.0;
                job.eta_secs = None;
            }
        }
    }

    pub fn resume_job(self, id: &str) {
        let Some(job) = self.jobs.read().iter().find(|job| job.id == id).cloned() else {
            return;
        };

        if !matches!(job.status, JobStatus::Paused | JobStatus::Failed) {
            return;
        }
        if job.received == 0 {
            self.retry_job(id);
            return;
        }

        let cancel = Arc::new(AtomicBool::new(false));
        let pause = Arc::new(AtomicBool::new(false));

        {
            let mut jobs = self.jobs;
            let mut guard = jobs.write();
            if let Some(stored) = guard.iter_mut().find(|stored| stored.id == id) {
                stored.cancel = cancel.clone();
                stored.pause = pause.clone();
                stored.status = JobStatus::Queued;
                stored.error = None;
                stored.speed_bps = 0.0;
                stored.eta_secs = None;
            }
        }

        let mut run = job.clone();
        run.cancel = cancel;
        run.pause = pause;
        run.status = JobStatus::Queued;
        run.error = None;

        if let Some(path) = job.path.as_ref().map(PathBuf::from) {
            spawn(run_download(self, run, path, true));
        }
    }

    pub fn cancel_job(self, id: &str) {
        let mut jobs = self.jobs;
        let mut guard = jobs.write();
        if let Some(job) = guard.iter_mut().find(|job| job.id == id) {
            job.cancel.store(true, Ordering::Relaxed);
            job.pause.store(true, Ordering::Relaxed);
            if matches!(
                job.status,
                JobStatus::Paused | JobStatus::Failed | JobStatus::Queued
            ) {
                job.status = JobStatus::Cancelled;
                job.speed_bps = 0.0;
                job.eta_secs = None;
                if let Some(path) = &job.path {
                    let _ = storage::delete_download(path);
                }
            }
        }
    }

    pub fn retry_job(self, id: &str) {
        let Some(job) = self.jobs.read().iter().find(|job| job.id == id).cloned() else {
            return;
        };
        if job.status.is_active() {
            return;
        }

        if let Some(path) = &job.path {
            let _ = storage::delete_download(path);
        }

        let cancel = Arc::new(AtomicBool::new(false));
        let pause = Arc::new(AtomicBool::new(false));

        {
            let mut jobs = self.jobs;
            let mut guard = jobs.write();
            if let Some(stored) = guard.iter_mut().find(|stored| stored.id == id) {
                stored.cancel = cancel.clone();
                stored.pause = pause.clone();
                stored.status = JobStatus::Queued;
                stored.received = 0;
                stored.total = None;
                stored.speed_bps = 0.0;
                stored.eta_secs = None;
                stored.error = None;
            }
        }

        let mut run = job.clone();
        run.cancel = cancel;
        run.pause = pause;
        run.status = JobStatus::Queued;
        run.received = 0;
        run.total = None;
        run.error = None;

        if let Some(path) = job.path.as_ref().map(PathBuf::from) {
            spawn(run_download(self, run, path, false));
        }
    }

    pub fn remove_job(self, id: &str) {
        let mut jobs = self.jobs;
        let mut guard = jobs.write();
        if let Some(index) = guard.iter().position(|job| job.id == id) {
            if !guard[index].status.is_active() {
                guard.remove(index);
            }
        }
    }

    pub fn clear_finished(self) {
        let mut jobs = self.jobs;
        jobs.write().retain(|job| job.status.is_active());
    }

    pub fn delete_library_item(self, id: &str) {
        let path = {
            let mut library = self.library;
            let mut guard = library.write();
            match guard.iter().position(|item| item.id == id) {
                Some(index) => {
                    let item = guard.remove(index);
                    storage::save_library(&guard);
                    Some(item.path)
                }
                None => None,
            }
        };

        if let Some(path) = path {
            if let Err(error) = storage::delete_download(&path) {
                self.notify(format!("Could not delete file: {error}"), ToastKind::Error);
            } else {
                self.notify("File deleted", ToastKind::Info);
            }
        }
    }

    pub fn clear_library(self) {
        let paths: Vec<String> = {
            let mut library = self.library;
            let mut guard = library.write();
            let paths = guard.iter().map(|item| item.path.clone()).collect();
            guard.clear();
            storage::save_library(&guard);
            paths
        };

        for path in paths {
            let _ = storage::delete_download(&path);
        }
        self.notify("Library cleared", ToastKind::Info);
    }

    pub fn copy_text(self, text: String) {
        if platform::write_clipboard(&text) {
            self.notify("Copied to clipboard", ToastKind::Success);
            return;
        }

        let eval = dioxus::document::eval(
            r#"(async () => {
                try {
                    const text = await dioxus.recv();
                    await navigator.clipboard.writeText(text);
                } catch (_) {}
            })();"#,
        );
        let _ = eval.send(text);
        self.notify("Copied to clipboard", ToastKind::Success);
    }

    pub fn update_job(self, id: &str, update: impl FnOnce(&mut DownloadJob)) {
        let mut jobs = self.jobs;
        let mut guard = jobs.write();
        if let Some(job) = guard.iter_mut().find(|job| job.id == id) {
            update(job);
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

async fn run_download(app: AppState, job: DownloadJob, path: PathBuf, resume: bool) {
    let id = job.id.clone();
    let cancel = job.cancel.clone();
    let pause = job.pause.clone();
    let start_offset = if resume { job.received } else { 0 };

    app.update_job(&id, |stored| {
        stored.status = JobStatus::Downloading;
        stored.error = None;
        stored.speed_bps = 0.0;
        stored.eta_secs = None;
    });

    let progress_id = id.clone();
    let outcome = engine::download_to_file(
        &job.format.url,
        &path,
        cancel,
        pause,
        start_offset,
        |progress| {
            app.update_job(&progress_id, |stored| {
                stored.received = progress.received;
                stored.total = progress.total;
                stored.speed_bps = progress.speed_bps;
                stored.eta_secs = progress.eta_secs;
            });
        },
    )
    .await;

    match outcome {
        Ok(DownloadOutcome::Completed { size }) => {
            let path_string = paths::path_display(&path);
            app.update_job(&id, |stored| {
                stored.status = JobStatus::Completed;
                stored.received = size;
                stored.total = Some(size);
                stored.speed_bps = 0.0;
                stored.eta_secs = Some(0);
                stored.path = Some(path_string.clone());
                stored.error = None;
            });

            let item = LibraryItem {
                id: id.clone(),
                video_id: job.video_id.clone(),
                title: job.title.clone(),
                author: job.author.clone(),
                thumbnail: job.thumbnail.clone(),
                format_label: job.format.label.clone(),
                path: path_string,
                size,
                completed_at: storage::now_secs(),
            };
            {
                let mut library = app.library;
                let mut guard = library.write();
                guard.retain(|existing| existing.id != item.id);
                guard.insert(0, item);
                storage::save_library(&guard);
            }
            app.notify("Download complete", ToastKind::Success);
        }
        Ok(DownloadOutcome::Paused { received }) => {
            app.update_job(&id, |stored| {
                stored.status = JobStatus::Paused;
                stored.received = received;
                stored.speed_bps = 0.0;
                stored.eta_secs = None;
            });
        }
        Ok(DownloadOutcome::Cancelled) => {
            app.update_job(&id, |stored| {
                stored.status = JobStatus::Cancelled;
                stored.speed_bps = 0.0;
                stored.eta_secs = None;
            });
            app.notify("Download cancelled", ToastKind::Info);
        }
        Err(error) => {
            app.update_job(&id, |stored| {
                stored.status = JobStatus::Failed;
                stored.speed_bps = 0.0;
                stored.eta_secs = None;
                stored.error = Some(error.clone());
            });
            app.notify(error, ToastKind::Error);
        }
    }
}
