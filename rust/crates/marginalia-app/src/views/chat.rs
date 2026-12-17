use crate::state::{ActiveModal, AppStore};
use dioxus::prelude::*;
use marginalia_core::context::{build_chat_prompt, verify_citations, BuildPromptArgs};
use marginalia_core::skills::parse_skill_command;
use marginalia_core::types::{Message, MessageRole};
use marginalia_core::utils::{now_ms, uid};

#[component]
pub fn ChatPanel(notebook_id: String) -> Element {
    let mut store = use_context::<AppStore>();
    let mut draft = use_signal(String::new);
    let mut active_cite = use_signal(|| Option::<(String, String)>::None);

    let data = store.data.read();
    let messages: Vec<Message> = data
        .messages
        .iter()
        .filter(|m| m.notebook_id == notebook_id)
        .cloned()
        .collect();
    let skills = data.skills.clone();
    let has_provider = data.active_provider_config().is_some();
    drop(data);

    let nb_id_send = notebook_id.clone();
    let mut send_message = move || {
        let q = draft.read().trim().to_string();
        if q.is_empty() || *store.chat_busy.read() {
            return;
        }
        draft.set(String::new());
        let data_snap = store.data.read().clone();
        let Some(nb) = data_snap
            .notebooks
            .iter()
            .find(|n| n.id == nb_id_send)
            .cloned()
        else {
            return;
        };
        let (skill_name, effective_q, skill_instructions) = match parse_skill_command(&q) {
            Some((name, body)) => {
                if let Some(sk) = data_snap.skills.iter().find(|s| s.name == name) {
                    (
                        Some(name),
                        if body.is_empty() {
                            format!("Apply /{}", sk.name)
                        } else {
                            body
                        },
                        Some(sk.instructions.clone()),
                    )
                } else {
                    (None, q.clone(), None)
                }
            }
            None => (None, q.clone(), None),
        };

        let enabled_sources: Vec<_> = data_snap
            .sources
            .iter()
            .filter(|s| s.notebook_id == nb_id_send && s.enabled)
            .cloned()
            .collect();
        let texts = data_snap.source_text_map(&nb_id_send);
        let history: Vec<_> = data_snap
            .messages
            .iter()
            .filter(|m| m.notebook_id == nb_id_send)
            .cloned()
            .collect();

        let prompt = build_chat_prompt(BuildPromptArgs {
            question: &effective_q,
            history: &history,
            sources: &enabled_sources,
            texts: &texts,
            budget: data_snap.prefs.context_chars,
            notebook_title: &nb.title,
            notebook_description: Some(&nb.description),
            max_history: 8,
            skill_instructions: skill_instructions.as_deref(),
        });

        let user_msg = Message {
            id: uid("msg"),
            notebook_id: nb_id_send.clone(),
            role: MessageRole::User,
            content: q,
            citations: Vec::new(),
            error: None,
            model: None,
            skill: skill_name,
            created_at: now_ms(),
        };
        let assistant_id = uid("msg");
        let cfg = data_snap.active_provider_config().cloned();
        let model_label = cfg.as_ref().map(|c| c.model.clone());

        let assistant_msg = Message {
            id: assistant_id.clone(),
            notebook_id: nb_id_send.clone(),
            role: MessageRole::Assistant,
            content: if cfg.is_some() {
                String::new()
            } else {
                "No AI provider configured yet. Open Settings → AI provider to add your Gemini, OpenAI, Groq, OpenRouter, or Ollama key. Grounded excerpts selected for your question are listed below.".into()
            },
            citations: prompt.citations.clone(),
            error: if cfg.is_some() {
                None
            } else {
                Some("not_configured".into())
            },
            model: model_label,
            skill: None,
            created_at: now_ms(),
        };

        store.data.write().messages.push(user_msg);
        store.data.write().messages.push(assistant_msg);
        store.persist();

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(provider_cfg) = cfg {
            store.chat_busy.set(true);
            let opts = marginalia_core::ai::StreamOptions {
                temperature: Some(data_snap.prefs.temperature),
                max_output_tokens: Some(4096),
                json: false,
                json_schema: None,
            };
            let turns = prompt.turns;
            spawn(async move {
                let mut acc = String::new();
                let res = marginalia_core::ai::client::stream_chat(
                    &provider_cfg,
                    &turns,
                    &opts,
                    |delta| {
                        acc.push_str(delta);
                        if let Some(m) = store
                            .data
                            .write()
                            .messages
                            .iter_mut()
                            .find(|m| m.id == assistant_id)
                        {
                            m.content = acc.clone();
                        }
                    },
                )
                .await;
                if let Err(err) = res {
                    if let Some(m) = store
                        .data
                        .write()
                        .messages
                        .iter_mut()
                        .find(|m| m.id == assistant_id)
                    {
                        m.error = Some(err.message.clone());
                        if m.content.is_empty() {
                            m.content = format!("Error: {}", err.message);
                        }
                    }
                }
                store.chat_busy.set(false);
                store.persist();
            });
        }
        #[cfg(target_arch = "wasm32")]
        let _ = (cfg, assistant_id, prompt);
    };

    rsx! {
        div { class: "pane-scroll", style: "gap: 12px;",
            if messages.is_empty() {
                div { class: "card", style: "text-align: center; padding: 32px 18px; margin: auto 0;",
                    p { class: "mono", style: "font-size: 0.72rem; color: var(--brass-300); margin: 0 0 8px;", "GROUNDED Q&A" }
                    h3 { class: "serif", style: "font-size: 1.45rem; margin: 0 0 8px; color: var(--paper-50);", "Ask your sources anything" }
                    p { class: "muted", style: "margin: 0 auto 14px; max-width: 440px; line-height: 1.55;",
                        "Every answer is retrieved with TF-IDF ranking and verified against real [S1-1] source excerpts. Type /explain, /socratic, or /cheatsheet to invoke a tutoring skill."
                    }
                    if !has_provider {
                        button { class: "btn btn-primary", onclick: move |_| store.modal.set(ActiveModal::Settings), "Configure AI provider" }
                    }
                }
            }

            for m in messages {
                {
                    let (valid_cites, _) = verify_citations(&m.content, &m.citations);
                    let cls = if m.role == MessageRole::User {
                        "msg-user"
                    } else if m.error.is_some() {
                        "msg-assistant msg-error"
                    } else {
                        "msg-assistant"
                    };
                    rsx! {
                        div { key: "{m.id}", class: "{cls}",
                            if let Some(sk) = &m.skill {
                                span { class: "pill pill-brass", style: "margin-bottom: 6px;", "/{sk}" }
                            }
                            div { "{m.content}" }
                            if m.role == MessageRole::Assistant && !m.citations.is_empty() {
                                div { style: "display: flex; flex-wrap: wrap; gap: 5px; margin-top: 10px;",
                                    for c in m.citations.iter().filter(|c| valid_cites.is_empty() || valid_cites.contains(&c.label)).take(8) {
                                        {
                                            let lbl = c.label.clone();
                                            let quote = format!("{} — {}", c.source_name, c.quote);
                                            rsx! {
                                                button {
                                                    key: "{lbl}",
                                                    class: "pill",
                                                    style: "cursor: pointer;",
                                                    onclick: move |_| active_cite.set(Some((lbl.clone(), quote.clone()))),
                                                    "{lbl}"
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

            if let Some((lbl, quote)) = active_cite.read().clone() {
                div { class: "card", style: "border-color: rgba(92,193,184,0.45); padding: 10px 12px;",
                    div { style: "display: flex; justify-content: space-between; align-items: center;",
                        span { class: "pill", "Citation {lbl}" }
                        button { class: "btn btn-ghost", style: "padding: 2px 6px;", onclick: move |_| active_cite.set(None), "×" }
                    }
                    p { class: "muted", style: "margin: 6px 0 0; line-height: 1.5;", "{quote}" }
                }
            }
        }

        div { class: "chat-composer",
            div { class: "skill-row",
                for sk in skills.iter().take(6) {
                    {
                        let prefix = format!("/{} ", sk.name);
                        rsx! {
                            button {
                                key: "{sk.id}",
                                class: "btn",
                                style: "padding: 4px 9px; font-size: 0.72rem; white-space: nowrap;",
                                onclick: move |_| draft.set(prefix.clone()),
                                "/{sk.name}"
                            }
                        }
                    }
                }
            }
            div { style: "display: flex; gap: 8px; align-items: flex-end;",
                textarea {
                    class: "textarea",
                    style: "min-height: 44px; max-height: 120px;",
                    placeholder: "Ask a question or start with /explain…",
                    value: "{draft}",
                    oninput: move |ev| draft.set(ev.value()),
                }
                button {
                    class: "btn btn-primary",
                    style: "height: 44px; padding: 0 18px;",
                    disabled: *store.chat_busy.read(),
                    onclick: move |_| send_message(),
                    if *store.chat_busy.read() { "…" } else { "Send" }
                }
            }
        }
    }
}
