use crate::state::{ActiveModal, AppStore};
use dioxus::prelude::*;
use marginalia_core::ai::{get_preset, PROVIDER_PRESETS};
use marginalia_core::types::{GlassScene, ProviderConfig};
use marginalia_core::utils::now_ms;

#[component]
pub fn SettingsModal() -> Element {
    let mut store = use_context::<AppStore>();
    let snap = store.data.read().clone();
    let initial_pid = snap.active_provider_id.clone();
    let initial_cfg = snap.provider_configs.get(&initial_pid).cloned();
    let init_key = initial_cfg
        .as_ref()
        .map(|c| c.api_key.clone())
        .unwrap_or_default();
    let init_model = initial_cfg
        .as_ref()
        .map(|c| c.model.clone())
        .unwrap_or_else(|| "gemini-2.5-flash".into());
    let init_base = initial_cfg.and_then(|c| c.base_url).unwrap_or_default();

    let mut provider_id = use_signal(move || initial_pid);
    let mut api_key = use_signal(move || init_key);
    let mut model = use_signal(move || init_model);
    let mut base_url = use_signal(move || init_base);
    let mut test_status = use_signal(String::new);
    let mut export_preview = use_signal(String::new);

    let active_scene = *store.scene.read();
    let skills = snap.skills.clone();

    rsx! {
        div { class: "modal-backdrop", onclick: move |_| store.modal.set(ActiveModal::None),
            div { class: "modal-card", onclick: move |ev| ev.stop_propagation(),
                div { class: "pane-header",
                    span { class: "serif", style: "font-size: 1.15rem;", "Settings" }
                    button { class: "btn btn-ghost", onclick: move |_| store.modal.set(ActiveModal::None), "Close" }
                }
                div { class: "pane-scroll", style: "gap: 16px;",
                    div { class: "card", style: "display: flex; flex-direction: column; gap: 10px;",
                        span { class: "mono", style: "font-size: 0.72rem; color: var(--brass-300);", "AI PROVIDER (DIRECT FROM DEVICE)" }
                        select {
                            class: "select",
                            value: "{provider_id}",
                            onchange: move |ev| {
                                let pid = ev.value();
                                provider_id.set(pid.clone());
                                if let Some(preset) = get_preset(&pid) {
                                    model.set(preset.default_model.into());
                                    base_url.set(preset.base_url.into());
                                }
                            },
                            for p in PROVIDER_PRESETS {
                                option { key: "{p.id}", value: "{p.id}", "{p.name}" }
                            }
                        }
                        input {
                            class: "input",
                            r#type: "password",
                            placeholder: "API key (stored locally on device only)",
                            value: "{api_key}",
                            oninput: move |ev| api_key.set(ev.value()),
                        }
                        input {
                            class: "input",
                            placeholder: "Model ID (e.g. gemini-2.5-flash)",
                            value: "{model}",
                            oninput: move |ev| model.set(ev.value()),
                        }
                        if get_preset(&provider_id.read()).map(|p| p.supports_base_url).unwrap_or(false) {
                            input {
                                class: "input",
                                placeholder: "Base URL",
                                value: "{base_url}",
                                oninput: move |ev| base_url.set(ev.value()),
                            }
                        }
                        div { style: "display: flex; gap: 8px; flex-wrap: wrap;",
                            button {
                                class: "btn btn-primary",
                                onclick: move |_| {
                                    let cfg = ProviderConfig {
                                        provider_id: provider_id.read().clone(),
                                        api_key: api_key.read().trim().into(),
                                        model: model.read().trim().into(),
                                        base_url: {
                                            let b = base_url.read().trim().to_string();
                                            if b.is_empty() { None } else { Some(b) }
                                        },
                                        saved_at: now_ms(),
                                    };
                                    store.save_provider(cfg);
                                },
                                "Save provider"
                            }
                            button {
                                class: "btn",
                                onclick: move |_| {
                                    let cfg = ProviderConfig {
                                        provider_id: provider_id.read().clone(),
                                        api_key: api_key.read().trim().into(),
                                        model: model.read().trim().into(),
                                        base_url: {
                                            let b = base_url.read().trim().to_string();
                                            if b.is_empty() { None } else { Some(b) }
                                        },
                                        saved_at: now_ms(),
                                    };
                                    #[cfg(not(target_arch = "wasm32"))]
                                    {
                                        test_status.set("Testing…".into());
                                        spawn(async move {
                                            match marginalia_core::ai::client::test_connection(&cfg).await {
                                                Ok(ok) => test_status.set(ok),
                                                Err(err) => test_status.set(format!("Failed: {}", err.message)),
                                            }
                                        });
                                    }
                                    #[cfg(target_arch = "wasm32")]
                                    {
                                        let _ = cfg;
                                        test_status.set("Native HTTP test runs in Android/iOS/Linux/Windows builds.".into());
                                    }
                                },
                                "Test connection"
                            }
                        }
                        if !test_status.read().is_empty() {
                            p { class: "mono muted", style: "margin: 0;", "{test_status}" }
                        }
                    }

                    div { class: "card", style: "display: flex; flex-direction: column; gap: 10px;",
                        span { class: "mono", style: "font-size: 0.72rem; color: var(--brass-300);", "APPEARANCE" }
                        div { style: "display: flex; gap: 8px;",
                            button {
                                class: if active_scene == GlassScene::Ink { "btn btn-primary" } else { "btn" },
                                onclick: move |_| store.set_scene(GlassScene::Ink),
                                "Midnight & gold"
                            }
                            button {
                                class: if active_scene == GlassScene::Amber { "btn btn-primary" } else { "btn" },
                                onclick: move |_| store.set_scene(GlassScene::Amber),
                                "Amber light"
                            }
                        }
                    }

                    div { class: "card", style: "display: flex; flex-direction: column; gap: 8px;",
                        span { class: "mono", style: "font-size: 0.72rem; color: var(--brass-300);", "BUILT-IN & IMPORTED SKILLS ({skills.len()})" }
                        div { style: "display: flex; flex-wrap: wrap; gap: 6px;",
                            for sk in skills {
                                span { key: "{sk.id}", class: "pill", "/{sk.name}" }
                            }
                        }
                    }

                    div { class: "card", style: "display: flex; flex-direction: column; gap: 8px;",
                        span { class: "mono", style: "font-size: 0.72rem; color: var(--brass-300);", "PORTABILITY (API KEYS NEVER EXPORTED)" }
                        button {
                            class: "btn",
                            onclick: move |_| {
                                let json = serde_json::to_string_pretty(&store.data.read().to_workspace_export()).unwrap_or_default();
                                export_preview.set(format!("Exported {} bytes safely (0 API keys included).", json.len()));
                            },
                            "Generate key-safe workspace export"
                        }
                        if !export_preview.read().is_empty() {
                            p { class: "mono muted", style: "margin: 0;", "{export_preview}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn NewNotebookModal() -> Element {
    let mut store = use_context::<AppStore>();
    let mut title = use_signal(String::new);
    let mut desc = use_signal(String::new);
    let mut hue = use_signal(|| 38u16);

    rsx! {
        div { class: "modal-backdrop", onclick: move |_| store.modal.set(ActiveModal::None),
            div { class: "modal-card", style: "max-width: 460px;", onclick: move |ev| ev.stop_propagation(),
                div { class: "pane-header",
                    span { class: "serif", style: "font-size: 1.1rem;", "New notebook" }
                    button { class: "btn btn-ghost", onclick: move |_| store.modal.set(ActiveModal::None), "Close" }
                }
                div { class: "pane-scroll", style: "gap: 10px;",
                    input { class: "input", placeholder: "Notebook title", value: "{title}", oninput: move |ev| title.set(ev.value()) }
                    textarea { class: "textarea", placeholder: "What are you studying?", value: "{desc}", oninput: move |ev| desc.set(ev.value()) }
                    div { style: "display: flex; gap: 8px; align-items: center;",
                        span { class: "muted", "Cover hue:" }
                        for h in [38u16, 175, 215, 280, 12] {
                            {
                                let bg = format!("width: 24px; height: 24px; border-radius: 99px; border: 2px solid {}; background: hsl({}, 68%, 55%); cursor: pointer;", if *hue.read() == h { "#f5f1e8" } else { "transparent" }, h);
                                rsx! { button { key: "{h}", style: "{bg}", onclick: move |_| hue.set(h) } }
                            }
                        }
                    }
                    div { style: "display: flex; justify-content: flex-end; gap: 8px; margin-top: 6px;",
                        button { class: "btn", onclick: move |_| store.modal.set(ActiveModal::None), "Cancel" }
                        button {
                            class: "btn btn-primary",
                            onclick: move |_| store.create_notebook(title.read().clone(), desc.read().clone(), *hue.read()),
                            "Create"
                        }
                    }
                }
            }
        }
    }
}
