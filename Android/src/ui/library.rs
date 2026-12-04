use dioxus::prelude::*;

use crate::app::AppState;
use crate::models::LibraryItem;
use crate::ui::components::*;

#[component]
pub fn Library() -> Element {
    let app = use_context::<AppState>();
    let items = app.library.read().clone();
    let total_size: u64 = items.iter().map(|item| item.size).sum();

    rsx! {
        header { class: "screen-header",
            div {
                h2 { "Library" }
                p { class: "screen-sub",
                    if items.is_empty() {
                        "Your saved downloads"
                    } else {
                        "{format_count(items.len())} · {format_size(total_size)}"
                    }
                }
            }
            if !items.is_empty() {
                button {
                    class: "text-btn danger-text",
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
                    "Clear all"
                }
            }
        }

        if items.is_empty() {
            EmptyState {
                title: "Your library is empty".to_string(),
                message: "Completed downloads appear here so you can find them later.".to_string(),
                icon: "library".to_string(),
            }
        } else {
            div { class: "library-list",
                for item in items {
                    {library_card(&app, &item)}
                }
            }
        }
    }
}

fn library_card(app: &AppState, item: &LibraryItem) -> Element {
    let app = *app;
    let id = item.id.clone();
    let title = item.title.clone();
    let author = item.author.clone();
    let thumbnail = item.thumbnail.clone();
    let format_label = item.format_label.clone();
    let path = item.path.clone();
    let size = format_size(item.size);
    let date = format_date(item.completed_at);

    rsx! {
        div { class: "library-card",
            div { class: "library-thumb-wrap",
                if let Some(thumbnail) = thumbnail {
                    img { class: "library-thumb", src: "{thumbnail}", alt: "", loading: "lazy" }
                } else {
                    div { class: "library-thumb library-thumb-placeholder", IconFilm {} }
                }
            }
            div { class: "library-body",
                h3 { "{title}" }
                div { class: "library-meta",
                    span { "{author}" }
                    span { class: "dot" }
                    span { "{date}" }
                }
                div { class: "library-tags",
                    span { class: "tag", "{format_label}" }
                    span { class: "tag muted-tag", "{size}" }
                }
                div { class: "library-actions",
                    button {
                        class: "action-btn",
                        onclick: {
                            let path = path.clone();
                            move |_| app.copy_text(path.clone())
                        },
                        IconFolder {}
                        "Copy path"
                    }
                    button {
                        class: "action-btn danger",
                        onclick: {
                            let id = id.clone();
                            move |_| app.delete_library_item(&id)
                        },
                        IconTrash {}
                        "Delete"
                    }
                }
            }
        }
    }
}
