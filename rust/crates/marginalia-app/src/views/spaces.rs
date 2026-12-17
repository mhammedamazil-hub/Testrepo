use crate::state::AppStore;
use dioxus::prelude::*;
use marginalia_core::types::SpaceTemplate;

#[component]
pub fn SpacesPanel(notebook_id: String) -> Element {
    let mut store = use_context::<AppStore>();
    let mut name = use_signal(String::new);
    let mut tpl = use_signal(|| SpaceTemplate::Study);

    let spaces: Vec<_> = store
        .data
        .read()
        .spaces
        .iter()
        .filter(|s| s.notebook_id == notebook_id)
        .cloned()
        .collect();

    rsx! {
        div { class: "pane-scroll",
            div { class: "card", style: "display: flex; flex-direction: column; gap: 8px; padding: 12px;",
                span { class: "mono", style: "font-size: 0.72rem; color: var(--brass-300);", "BUILD SPACES LAB" }
                input {
                    class: "input",
                    placeholder: "e.g. Snell Law Simulator",
                    value: "{name}",
                    oninput: move |ev| name.set(ev.value()),
                }
                select {
                    class: "select",
                    onchange: move |ev| {
                        tpl.set(match ev.value().as_str() {
                            "web" => SpaceTemplate::Web,
                            "threejs" => SpaceTemplate::Threejs,
                            "python" => SpaceTemplate::Python,
                            _ => SpaceTemplate::Study,
                        });
                    },
                    option { value: "study", "Study Tool" }
                    option { value: "web", "Interactive Web" }
                    option { value: "threejs", "3D / Three.js" }
                    option { value: "python", "Python Notebook" }
                }
                button {
                    class: "btn btn-primary",
                    onclick: move |_| {
                        store.create_space(notebook_id.clone(), name.read().clone(), *tpl.read());
                        name.set(String::new());
                    },
                    "+ Create space"
                }
            }

            if spaces.is_empty() {
                p { class: "muted", style: "text-align: center;", "Spaces store versioned study widgets, 3D demos, and Python simulations tied to this notebook." }
            }

            for sp in spaces {
                div { key: "{sp.id}", class: "card", style: "padding: 12px;",
                    div { style: "display: flex; justify-content: space-between; align-items: center;",
                        span { style: "font-weight: 600; font-size: 0.88rem;", "{sp.name}" }
                        span { class: "pill pill-brass", "{sp.template.label()}" }
                    }
                    p { class: "muted mono", style: "margin: 6px 0 0; font-size: 0.74rem;",
                        "{sp.versions.len()} version(s) · {sp.log.len()} log entries"
                    }
                }
            }
        }
    }
}
