use crate::state::{ActiveModal, AppStore};
use dioxus::prelude::*;

#[component]
pub fn SearchModal() -> Element {
    let mut store = use_context::<AppStore>();
    let mut query = use_signal(String::new);
    let hits = store.data.read().search(&query.read(), 20);

    rsx! {
        div { class: "modal-backdrop", onclick: move |_| store.modal.set(ActiveModal::None),
            div { class: "modal-card", onclick: move |ev| ev.stop_propagation(),
                div { class: "pane-header",
                    input {
                        class: "input",
                        placeholder: "Search notebooks, sources, notes, and chat…",
                        value: "{query}",
                        oninput: move |ev| query.set(ev.value()),
                    }
                    button { class: "btn btn-ghost", onclick: move |_| store.modal.set(ActiveModal::None), "Close" }
                }
                div { class: "pane-scroll",
                    if query.read().trim().is_empty() {
                        p { class: "muted", style: "text-align: center; padding: 20px;", "Type to search across all local notebooks." }
                    } else if hits.is_empty() {
                        p { class: "muted", style: "text-align: center; padding: 20px;", "No matches found." }
                    } else {
                        for (i, hit) in hits.into_iter().enumerate() {
                            {
                                let nb_id = hit.notebook_id.clone();
                                rsx! {
                                    div {
                                        key: "{i}",
                                        class: "card card-interactive",
                                        style: "padding: 11px;",
                                        onclick: move |_| {
                                            store.active_notebook_id.set(Some(nb_id.clone()));
                                            store.modal.set(ActiveModal::None);
                                        },
                                        div { style: "display: flex; justify-content: space-between; align-items: center;",
                                            span { style: "font-weight: 600; font-size: 0.88rem;", "{hit.title}" }
                                            span { class: "pill", "{hit.kind.label()}" }
                                        }
                                        p { class: "muted", style: "margin: 5px 0 0; font-size: 0.78rem;", "{hit.snippet}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
