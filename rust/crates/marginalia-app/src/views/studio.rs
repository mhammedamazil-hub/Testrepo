use crate::state::{ActiveModal, AppStore};
use dioxus::prelude::*;
use marginalia_core::artifacts::get_spec;
use marginalia_core::context::{build_chunks, chunks_to_citations, format_context};
use marginalia_core::types::{Artifact, ArtifactData, ArtifactKind, MindMapNode};
#[cfg(not(target_arch = "wasm32"))]
use marginalia_core::utils::{now_ms, uid};

#[component]
pub fn StudioPanel(notebook_id: String) -> Element {
    let mut store = use_context::<AppStore>();
    let data = store.data.read();
    let artifacts: Vec<Artifact> = data
        .artifacts
        .iter()
        .filter(|a| a.notebook_id == notebook_id)
        .cloned()
        .collect();
    drop(data);

    rsx! {
        div { class: "pane-scroll", style: "gap: 12px;",
            if *store.studio_busy.read() {
                div { class: "card", style: "border-color: var(--brass-400); text-align: center;",
                    span { class: "mono", style: "color: var(--brass-300);", "Generating study artifact…" }
                }
            }

            div { class: "studio-grid",
                for kind in ArtifactKind::ALL {
                    {
                        let spec = get_spec(kind);
                        let nb_id = notebook_id.clone();
                        rsx! {
                            button {
                                key: "{spec.title}",
                                class: "card card-interactive",
                                style: "text-align: left; padding: 10px 11px;",
                                disabled: *store.studio_busy.read(),
                                onclick: move |_| generate_artifact(store, nb_id.clone(), kind),
                                div { style: "font-weight: 600; font-size: 0.82rem; color: var(--paper-50);", "{spec.title}" }
                                div { class: "muted", style: "font-size: 0.7rem; margin-top: 3px; line-height: 1.35;", "{spec.blurb}" }
                            }
                        }
                    }
                }
            }

            if !artifacts.is_empty() {
                div { class: "mono", style: "font-size: 0.7rem; color: var(--paper-500); text-transform: uppercase; margin-top: 6px;",
                    "Saved artifacts ({artifacts.len()})"
                }
                for art in artifacts {
                    {
                        let aid = art.id.clone();
                        rsx! {
                            div {
                                key: "{art.id}",
                                class: "card card-interactive",
                                style: "padding: 10px 12px; display: flex; justify-content: space-between; align-items: center;",
                                onclick: move |_| store.modal.set(ActiveModal::ViewArtifact(aid.clone())),
                                span { style: "font-size: 0.86rem; color: var(--paper-50);", "{art.title}" }
                                span { class: "pill pill-brass", "Open" }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn generate_artifact(mut store: AppStore, notebook_id: String, kind: ArtifactKind) {
    let spec = get_spec(kind);
    let snap = store.data.read().clone();
    let Some(cfg) = snap.active_provider_config().cloned() else {
        store.notify("Add an AI provider key in Settings first");
        store.modal.set(ActiveModal::Settings);
        return;
    };
    let sources: Vec<_> = snap
        .sources
        .iter()
        .filter(|s| s.notebook_id == notebook_id && s.enabled)
        .cloned()
        .collect();
    if sources.is_empty() {
        store.notify("Add at least one source first");
        return;
    }
    let texts = snap.source_text_map(&notebook_id);
    let chunks = build_chunks(&sources, &texts);
    let ctx_text = format_context(&chunks, &sources);
    let citations = chunks_to_citations(&chunks);

    #[cfg(not(target_arch = "wasm32"))]
    {
        store.studio_busy.set(true);
        spawn(async move {
            let turns = vec![
                marginalia_core::ai::ChatTurn {
                    role: "system".into(),
                    content: format!("{}\n\n{}", spec.instruction, ctx_text),
                },
                marginalia_core::ai::ChatTurn {
                    role: "user".into(),
                    content: format!("Generate: {}", spec.title),
                },
            ];
            let opts = marginalia_core::ai::StreamOptions {
                temperature: Some(0.35),
                max_output_tokens: Some(8192),
                json: spec.json,
                json_schema: marginalia_core::artifacts::json_schema(kind),
            };
            match marginalia_core::ai::client::generate(&cfg, &turns, &opts).await {
                Ok(raw) => match marginalia_core::artifacts::parse_artifact(kind, &raw) {
                    Ok(parsed) => {
                        let ts = now_ms();
                        store.save_artifact(Artifact {
                            id: uid("art"),
                            notebook_id,
                            kind,
                            title: spec.title.into(),
                            data: parsed,
                            model: Some(cfg.model),
                            citations,
                            created_at: ts,
                            updated_at: ts,
                        });
                    }
                    Err(err) => store.notify(format!("Parse error: {err}")),
                },
                Err(err) => store.notify(format!("AI error: {}", err.message)),
            }
            store.studio_busy.set(false);
        });
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (spec, cfg, ctx_text, citations, notebook_id);
}

#[component]
pub fn ArtifactModal(artifact_id: String) -> Element {
    let mut store = use_context::<AppStore>();
    let artifact = store
        .data
        .read()
        .artifacts
        .iter()
        .find(|a| a.id == artifact_id)
        .cloned();
    let mut card_idx = use_signal(|| 0usize);
    let mut flipped = use_signal(|| false);
    let mut quiz_picks = use_signal(Vec::<Option<usize>>::new);
    let mut slide_idx = use_signal(|| 0usize);
    let mut lesson_idx = use_signal(|| 0usize);

    let Some(art) = artifact else {
        return rsx! {};
    };

    rsx! {
        div { class: "modal-backdrop", onclick: move |_| store.modal.set(ActiveModal::None),
            div { class: "modal-card", onclick: move |ev| ev.stop_propagation(),
                div { class: "pane-header",
                    span { class: "serif", style: "font-size: 1.15rem;", "{art.title}" }
                    button { class: "btn btn-ghost", onclick: move |_| store.modal.set(ActiveModal::None), "Close" }
                }
                div { class: "pane-scroll", style: "gap: 14px;",
                    match art.data {
                        ArtifactData::Markdown { markdown } => rsx! {
                            pre { style: "margin: 0; white-space: pre-wrap; font-family: var(--font-sans); line-height: 1.65; color: var(--paper-100);", "{markdown}" }
                        },
                        ArtifactData::Flashcards { cards } => {
                            let idx = (*card_idx.read()).min(cards.len().saturating_sub(1));
                            let card = &cards[idx];
                            rsx! {
                                div {
                                    class: "flashcard",
                                    onclick: move |_| { let f = *flipped.read(); flipped.set(!f); },
                                    span { class: "mono muted", style: "margin-bottom: 10px;",
                                        if *flipped.read() { "ANSWER" } else { "QUESTION · TAP TO FLIP" }
                                    }
                                    div { class: "serif", style: "font-size: 1.35rem; color: var(--paper-50);",
                                        if *flipped.read() { "{card.back}" } else { "{card.front}" }
                                    }
                                }
                                div { style: "display: flex; justify-content: space-between; align-items: center;",
                                    button { class: "btn", onclick: move |_| { if idx > 0 { card_idx.set(idx - 1); flipped.set(false); } }, "Prev" }
                                    span { class: "mono muted", "{idx + 1} / {cards.len()}" }
                                    button { class: "btn btn-primary", onclick: move |_| { if idx + 1 < cards.len() { card_idx.set(idx + 1); flipped.set(false); } }, "Next" }
                                }
                            }
                        },
                        ArtifactData::Quiz { questions } => rsx! {
                            for (qi, q) in questions.iter().enumerate() {
                                {
                                    let picked = quiz_picks.read().get(qi).copied().flatten();
                                    rsx! {
                                        div { key: "{qi}", class: "card", style: "padding: 12px;",
                                            div { style: "font-weight: 600; margin-bottom: 8px;", "{qi + 1}. {q.question}" }
                                            div { style: "display: flex; flex-direction: column; gap: 6px;",
                                                for (oi, opt) in q.options.iter().enumerate() {
                                                    {
                                                        let style = if let Some(p) = picked {
                                                            if oi == q.answer { "border-color: var(--tide-400); color: var(--tide-300); text-align: left;" }
                                                            else if oi == p { "border-color: var(--ember-400); color: var(--ember-400); text-align: left;" }
                                                            else { "text-align: left; opacity: 0.7;" }
                                                        } else { "text-align: left;" };
                                                        rsx! {
                                                            button {
                                                                key: "{oi}",
                                                                class: "btn",
                                                                style: "{style}",
                                                                onclick: move |_| {
                                                                    let mut vec = quiz_picks.write();
                                                                    if vec.len() <= qi { vec.resize(qi + 1, None); }
                                                                    vec[qi] = Some(oi);
                                                                },
                                                                "{opt}"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            if picked.is_some() && !q.explanation.is_empty() {
                                                p { class: "muted", style: "margin: 8px 0 0; line-height: 1.45;", "{q.explanation}" }
                                            }
                                        }
                                    }
                                }
                            }
                        },
                        ArtifactData::Mindmap { root } => rsx! {
                            MindMapTree { node: root, depth: 0 }
                        },
                        ArtifactData::Audio { segments } => rsx! {
                            for (i, seg) in segments.iter().enumerate() {
                                div { key: "{i}", class: "card", style: "padding: 11px;",
                                    span { class: "pill pill-brass", "{seg.speaker.label()}" }
                                    p { style: "margin: 7px 0 0; line-height: 1.55;", "{seg.text}" }
                                }
                            }
                        },
                        ArtifactData::Slides { slides } => {
                            let idx = (*slide_idx.read()).min(slides.len().saturating_sub(1));
                            let slide = &slides[idx];
                            rsx! {
                                div { class: "card", style: "min-height: 230px; padding: 26px;",
                                    h2 { class: "serif", style: "margin: 0 0 12px; font-size: 1.6rem;", "{slide.title}" }
                                    ul { style: "margin: 0; padding-left: 18px; line-height: 1.8;",
                                        for b in &slide.bullets { li { "{b}" } }
                                    }
                                    if !slide.notes.is_empty() {
                                        p { class: "muted", style: "margin-top: 16px; border-top: 1px solid var(--border); padding-top: 10px;", "Notes: {slide.notes}" }
                                    }
                                }
                                div { style: "display: flex; justify-content: space-between; align-items: center;",
                                    button { class: "btn", onclick: move |_| { if idx > 0 { slide_idx.set(idx - 1); } }, "Prev slide" }
                                    span { class: "mono muted", "{idx + 1} / {slides.len()}" }
                                    button { class: "btn btn-primary", onclick: move |_| { if idx + 1 < slides.len() { slide_idx.set(idx + 1); } }, "Next slide" }
                                }
                            }
                        },
                        ArtifactData::Lesson { title, steps } => {
                            let idx = (*lesson_idx.read()).min(steps.len().saturating_sub(1));
                            let step = &steps[idx];
                            rsx! {
                                h3 { class: "serif", style: "margin: 0;", "{title}" }
                                div { class: "blackboard",
                                    for line in &step.board {
                                        div { style: "font-size: 1.25rem; margin-bottom: 10px;", "{line}" }
                                    }
                                }
                                div { class: "card", style: "padding: 12px;",
                                    span { class: "pill", "Teacher narration" }
                                    p { style: "margin: 8px 0 0; line-height: 1.55;", "{step.say}" }
                                }
                                div { style: "display: flex; justify-content: space-between; align-items: center;",
                                    button { class: "btn", onclick: move |_| { if idx > 0 { lesson_idx.set(idx - 1); } }, "Prev step" }
                                    span { class: "mono muted", "Step {idx + 1} / {steps.len()}" }
                                    button { class: "btn btn-primary", onclick: move |_| { if idx + 1 < steps.len() { lesson_idx.set(idx + 1); } }, "Next step" }
                                }
                            }
                        },
                    }
                }
            }
        }
    }
}

#[component]
fn MindMapTree(node: MindMapNode, depth: usize) -> Element {
    let indent = depth * 18;
    rsx! {
        div { style: "margin-left: {indent}px; display: flex; flex-direction: column; gap: 6px;",
            div { class: "card", style: "padding: 8px 12px; display: flex; align-items: center; gap: 8px; flex-wrap: wrap;",
                span { style: "font-weight: 500; color: var(--paper-50);", "{node.label}" }
                for c in &node.cites {
                    span { class: "pill", "{c}" }
                }
            }
            for child in node.children {
                MindMapTree { node: child, depth: depth + 1 }
            }
        }
    }
}
