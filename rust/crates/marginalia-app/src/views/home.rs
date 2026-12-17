use crate::state::{ActiveModal, AppStore};
use dioxus::prelude::*;
use marginalia_core::utils::format_chars;

#[component]
pub fn HomeDashboard() -> Element {
    let mut store = use_context::<AppStore>();
    let data = store.data.read();
    let notebooks = data.notebooks.clone();
    let sources = data.sources.clone();
    let notes = data.notes.clone();
    drop(data);

    rsx! {
        div { class: "pane-scroll", style: "padding: 28px; max-width: 1120px; width: 100%; margin: 0 auto; gap: 24px;",
            div { style: "display: flex; flex-wrap: wrap; align-items: flex-end; justify-content: space-between; gap: 16px;",
                div {
                    p { class: "mono", style: "font-size: 0.74rem; color: var(--brass-300); letter-spacing: 0.12em; text-transform: uppercase; margin: 0 0 6px;",
                        "LOCAL-FIRST · PURE RUST WORKSPACE"
                    }
                    h1 { class: "serif", style: "font-size: clamp(1.8rem, 4vw, 2.7rem); margin: 0; color: var(--paper-50); font-weight: 500;",
                        "Your study notebooks"
                    }
                    p { class: "muted", style: "margin: 8px 0 0; max-width: 560px; line-height: 1.55;",
                        "Sources, notes, grounded citations, flashcards, quizzes, mind maps, slides, and blackboard lessons stored locally on your device."
                    }
                }
                div { style: "display: flex; gap: 8px; flex-wrap: wrap;",
                    button { class: "btn", onclick: move |_| store.load_sample_notebook(), "+ Sample notebook" }
                    button { class: "btn btn-primary", onclick: move |_| store.modal.set(ActiveModal::NewNotebook), "+ New notebook" }
                }
            }

            if notebooks.is_empty() {
                div { class: "card", style: "text-align: center; padding: 48px 20px;",
                    h3 { class: "serif", style: "margin: 0 0 8px; font-size: 1.4rem;", "No notebooks yet" }
                    p { class: "muted", style: "margin: 0 0 18px;", "Create a notebook or load the sample optics study notebook to explore citations and Studio tools." }
                    button { class: "btn btn-primary", onclick: move |_| store.load_sample_notebook(), "Load Sample Notebook" }
                }
            } else {
                div { class: "nb-grid",
                    for nb in notebooks {
                        {
                            let nb_id = nb.id.clone();
                            let src_count = sources.iter().filter(|s| s.notebook_id == nb.id).count();
                            let total_chars: usize = sources.iter().filter(|s| s.notebook_id == nb.id).map(|s| s.char_count).sum();
                            let note_count = notes.iter().filter(|n| n.notebook_id == nb.id).count();
                            let cover_style = format!("background: linear-gradient(90deg, hsl({}, 65%, 58%), hsl({}, 55%, 42%));", nb.hue, (nb.hue + 40) % 360);
                            rsx! {
                                div {
                                    key: "{nb.id}",
                                    class: "card card-interactive",
                                    onclick: move |_| {
                                        store.active_notebook_id.set(Some(nb_id.clone()));
                                        store.data.write().prefs.last_notebook_id = Some(nb_id.clone());
                                        store.persist();
                                    },
                                    div { class: "nb-cover", style: "{cover_style}" }
                                    div { style: "display: flex; align-items: flex-start; justify-content: space-between; gap: 8px;",
                                        h3 { class: "serif", style: "margin: 0; font-size: 1.2rem; color: var(--paper-50);", "{nb.title}" }
                                        if nb.sample == Some(true) {
                                            span { class: "pill pill-brass", "sample" }
                                        }
                                    }
                                    p { class: "muted", style: "margin: 8px 0 14px; line-height: 1.45; min-height: 36px;", "{nb.description}" }
                                    div { style: "display: flex; gap: 10px; flex-wrap: wrap; align-items: center;",
                                        span { class: "pill", "{src_count} sources" }
                                        span { class: "muted mono", "{format_chars(total_chars)}" }
                                        span { class: "muted mono", "{note_count} notes" }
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
