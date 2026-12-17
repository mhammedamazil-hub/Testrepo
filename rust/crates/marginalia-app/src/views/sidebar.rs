use crate::state::{ActiveModal, AppStore};
use dioxus::prelude::*;

#[component]
pub fn Sidebar() -> Element {
    let mut store = use_context::<AppStore>();
    let open = *store.sidebar_open.read();
    let active_id = store.active_notebook_id.read().clone();
    let notebooks = store.data.read().notebooks.clone();

    rsx! {
        aside {
            class: "sidebar",
            style: if open { "display: flex;" } else { "" },
            div { style: "display: flex; gap: 6px;",
                button {
                    class: "btn btn-primary",
                    style: "flex: 1;",
                    onclick: move |_| {
                        store.modal.set(ActiveModal::NewNotebook);
                        store.sidebar_open.set(false);
                    },
                    "+ New"
                }
                button {
                    class: "btn",
                    onclick: move |_| {
                        store.active_notebook_id.set(None);
                        store.sidebar_open.set(false);
                    },
                    "Home"
                }
            }

            button {
                class: "btn",
                style: "justify-content: flex-start; color: var(--paper-400);",
                onclick: move |_| {
                    store.modal.set(ActiveModal::Search);
                    store.sidebar_open.set(false);
                },
                "Search notebooks…"
            }

            div { class: "mono", style: "font-size: 0.68rem; color: var(--paper-500); text-transform: uppercase; letter-spacing: 0.08em; margin-top: 8px;",
                "Notebooks ({notebooks.len()})"
            }

            div { style: "display: flex; flex-direction: column; gap: 4px; flex: 1; overflow-y: auto;",
                for nb in notebooks {
                    {
                        let nb_id = nb.id.clone();
                        let nb_del = nb.id.clone();
                        let is_active = active_id.as_deref() == Some(nb.id.as_str());
                        let dot_style = format!("width: 8px; height: 8px; border-radius: 99px; background: hsl({}, 68%, 58%); flex-shrink: 0;", nb.hue);
                        rsx! {
                            div {
                                key: "{nb.id}",
                                style: if is_active {
                                    "display: flex; align-items: center; gap: 8px; padding: 8px 10px; border-radius: 10px; background: rgba(217,169,85,0.14); border: 1px solid rgba(217,169,85,0.36); cursor: pointer;"
                                } else {
                                    "display: flex; align-items: center; gap: 8px; padding: 8px 10px; border-radius: 10px; border: 1px solid transparent; cursor: pointer;"
                                },
                                onclick: move |_| {
                                    store.active_notebook_id.set(Some(nb_id.clone()));
                                    store.sidebar_open.set(false);
                                },
                                span { style: "{dot_style}" }
                                span { style: "flex: 1; font-size: 0.84rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--paper-100);",
                                    "{nb.title}"
                                }
                                button {
                                    class: "btn-ghost",
                                    style: "padding: 2px 5px; font-size: 0.72rem; border: none; cursor: pointer;",
                                    onclick: move |ev| {
                                        ev.stop_propagation();
                                        store.delete_notebook(&nb_del);
                                    },
                                    "×"
                                }
                            }
                        }
                    }
                }
            }

            div { style: "border-top: 1px solid var(--border); padding-top: 10px; display: flex; flex-direction: column; gap: 6px;",
                button {
                    class: "btn",
                    onclick: move |_| {
                        store.modal.set(ActiveModal::Settings);
                        store.sidebar_open.set(false);
                    },
                    "Settings & AI Provider"
                }
            }
        }
    }
}
