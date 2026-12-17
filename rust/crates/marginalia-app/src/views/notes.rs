use crate::state::AppStore;
use dioxus::prelude::*;

#[component]
pub fn NotesPanel(notebook_id: String) -> Element {
    let mut store = use_context::<AppStore>();
    let mut draft_title = use_signal(String::new);
    let mut draft_content = use_signal(String::new);

    let notes: Vec<_> = store
        .data
        .read()
        .notes
        .iter()
        .filter(|n| n.notebook_id == notebook_id)
        .cloned()
        .collect();

    rsx! {
        div { class: "pane-scroll",
            div { class: "card", style: "display: flex; flex-direction: column; gap: 8px; padding: 12px;",
                input {
                    class: "input",
                    placeholder: "New note title…",
                    value: "{draft_title}",
                    oninput: move |ev| draft_title.set(ev.value()),
                }
                textarea {
                    class: "textarea",
                    placeholder: "Write Markdown study notes…",
                    value: "{draft_content}",
                    oninput: move |ev| draft_content.set(ev.value()),
                }
                button {
                    class: "btn btn-primary",
                    onclick: move |_| {
                        let c = draft_content.read().trim().to_string();
                        if !c.is_empty() {
                            store.create_note(notebook_id.clone(), draft_title.read().clone(), c);
                            draft_title.set(String::new());
                            draft_content.set(String::new());
                        }
                    },
                    "Save note"
                }
            }

            for n in notes {
                {
                    let del_id = n.id.clone();
                    rsx! {
                        div { key: "{n.id}", class: "card", style: "padding: 12px;",
                            div { style: "display: flex; justify-content: space-between; align-items: center; gap: 8px;",
                                h4 { class: "serif", style: "margin: 0; font-size: 0.98rem; color: var(--paper-50);", "{n.title}" }
                                button {
                                    class: "btn btn-ghost",
                                    style: "padding: 2px 6px;",
                                    onclick: move |_| {
                                        store.data.write().notes.retain(|x| x.id != del_id);
                                        store.persist();
                                    },
                                    "×"
                                }
                            }
                            p { style: "margin: 8px 0 0; font-size: 0.84rem; line-height: 1.55; white-space: pre-wrap; color: var(--paper-200);", "{n.content}" }
                        }
                    }
                }
            }
        }
    }
}
