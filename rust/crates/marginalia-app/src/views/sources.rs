use crate::state::{ActiveModal, AppStore};
use dioxus::prelude::*;
use marginalia_core::types::SourceType;
use marginalia_core::utils::format_chars;

#[component]
pub fn SourcesPanel(notebook_id: String) -> Element {
    let mut store = use_context::<AppStore>();
    let sources: Vec<_> = store
        .data
        .read()
        .sources
        .iter()
        .filter(|s| s.notebook_id == notebook_id)
        .cloned()
        .collect();

    rsx! {
        div { class: "pane-scroll",
            div { style: "display: flex; align-items: center; justify-content: space-between;",
                span { class: "muted", "{sources.iter().filter(|s| s.enabled).count()} of {sources.len()} active" }
                button {
                    class: "btn btn-primary",
                    onclick: move |_| store.modal.set(ActiveModal::AddSource),
                    "+ Add source"
                }
            }

            if sources.is_empty() {
                div { class: "card", style: "text-align: center; padding: 24px 12px;",
                    p { class: "muted", style: "margin: 0;", "No sources yet. Paste text, Markdown, or notes to ground AI answers in real citations." }
                }
            }

            for s in sources {
                {
                    let sid_toggle = s.id.clone();
                    let sid_view = s.id.clone();
                    let sid_del = s.id.clone();
                    rsx! {
                        div {
                            key: "{s.id}",
                            class: "card",
                            style: if s.enabled { "padding: 12px; display: flex; flex-direction: column; gap: 8px;" } else { "padding: 12px; display: flex; flex-direction: column; gap: 8px; opacity: 0.55;" },
                            div { style: "display: flex; align-items: flex-start; gap: 8px;",
                                input {
                                    r#type: "checkbox",
                                    checked: s.enabled,
                                    onchange: move |_| store.toggle_source(&sid_toggle),
                                }
                                div {
                                    style: "flex: 1; cursor: pointer; min-width: 0;",
                                    onclick: move |_| store.modal.set(ActiveModal::ViewSource(sid_view.clone())),
                                    div { style: "font-size: 0.85rem; font-weight: 500; color: var(--paper-50); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;", "{s.name}" }
                                    div { class: "muted mono", style: "font-size: 0.72rem; margin-top: 2px;",
                                        "{s.source_type.as_upper()} · {format_chars(s.char_count)}"
                                    }
                                }
                                button {
                                    class: "btn btn-ghost",
                                    style: "padding: 2px 6px;",
                                    onclick: move |_| store.delete_source(&sid_del),
                                    "×"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn AddSourceModal(notebook_id: String) -> Element {
    let mut store = use_context::<AppStore>();
    let mut title = use_signal(String::new);
    let mut body = use_signal(String::new);
    let mut kind = use_signal(|| SourceType::Text);

    rsx! {
        div { class: "modal-backdrop", onclick: move |_| store.modal.set(ActiveModal::None),
            div { class: "modal-card", onclick: move |ev| ev.stop_propagation(),
                div { class: "pane-header",
                    span { class: "serif", style: "font-size: 1.05rem;", "Add study source" }
                    button { class: "btn btn-ghost", onclick: move |_| store.modal.set(ActiveModal::None), "Close" }
                }
                div { class: "pane-scroll", style: "gap: 12px;",
                    label { class: "muted", "Source name" }
                    input {
                        class: "input",
                        placeholder: "Lecture 4 — Thermodynamics.md",
                        value: "{title}",
                        oninput: move |ev| title.set(ev.value()),
                    }
                    label { class: "muted", "Format" }
                    select {
                        class: "select",
                        onchange: move |ev| {
                            kind.set(match ev.value().as_str() {
                                "md" => SourceType::Md,
                                "txt" => SourceType::Txt,
                                "url" => SourceType::Url,
                                _ => SourceType::Text,
                            });
                        },
                        option { value: "text", "Plain text excerpt" }
                        option { value: "md", "Markdown (.md)" }
                        option { value: "txt", "Text document (.txt)" }
                        option { value: "url", "Article / URL text" }
                    }
                    label { class: "muted", "Paste content" }
                    textarea {
                        class: "textarea",
                        style: "min-height: 200px;",
                        placeholder: "Paste lecture notes, textbook excerpts, or article text…",
                        value: "{body}",
                        oninput: move |ev| body.set(ev.value()),
                    }
                    div { style: "display: flex; justify-content: flex-end; gap: 8px;",
                        button { class: "btn", onclick: move |_| store.modal.set(ActiveModal::None), "Cancel" }
                        button {
                            class: "btn btn-primary",
                            onclick: move |_| {
                                let txt = body.read().trim().to_string();
                                if !txt.is_empty() {
                                    store.add_text_source(
                                        notebook_id.clone(),
                                        title.read().clone(),
                                        txt,
                                        *kind.read(),
                                    );
                                }
                            },
                            "Add to notebook"
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn ViewSourceModal(source_id: String) -> Element {
    let mut store = use_context::<AppStore>();
    let data = store.data.read();
    let source = data.sources.iter().find(|s| s.id == source_id).cloned();
    let text = data
        .source_texts
        .iter()
        .find(|t| t.source_id == source_id)
        .map(|t| t.text.clone())
        .unwrap_or_default();
    drop(data);

    rsx! {
        div { class: "modal-backdrop", onclick: move |_| store.modal.set(ActiveModal::None),
            div { class: "modal-card", onclick: move |ev| ev.stop_propagation(),
                div { class: "pane-header",
                    span { class: "serif", style: "font-size: 1.05rem;",
                        {source.map(|s| s.name).unwrap_or_else(|| "Source".into())}
                    }
                    button { class: "btn btn-ghost", onclick: move |_| store.modal.set(ActiveModal::None), "Close" }
                }
                div { class: "pane-scroll",
                    pre { style: "margin: 0; white-space: pre-wrap; font-family: var(--font-sans); font-size: 0.88rem; line-height: 1.65; color: var(--paper-100);",
                        "{text}"
                    }
                }
            }
        }
    }
}
