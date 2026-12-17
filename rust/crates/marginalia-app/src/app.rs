use crate::state::{ActiveModal, AppStore, LeftTab, MobilePane};
use crate::views::chat::ChatPanel;
use crate::views::home::HomeDashboard;
use crate::views::notes::NotesPanel;
use crate::views::search::SearchModal;
use crate::views::settings::{NewNotebookModal, SettingsModal};
use crate::views::sidebar::Sidebar;
use crate::views::sources::{AddSourceModal, SourcesPanel, ViewSourceModal};
use crate::views::spaces::SpacesPanel;
use crate::views::studio::{ArtifactModal, StudioPanel};
use dioxus::prelude::*;
use marginalia_core::types::GlassScene;

const MAIN_CSS: &str = include_str!("../../../assets/main.css");

#[component]
pub fn App() -> Element {
    let mut store = use_context_provider(AppStore::init);
    let scene_class = match *store.scene.read() {
        GlassScene::Ink => "app-shell scene-ink",
        GlassScene::Amber => "app-shell scene-amber",
    };
    let active_nb_id = store.active_notebook_id.read().clone();
    let active_nb_title = active_nb_id.as_ref().and_then(|id| {
        store
            .data
            .read()
            .notebooks
            .iter()
            .find(|n| &n.id == id)
            .map(|n| n.title.clone())
    });
    let left_tab = *store.left_tab.read();
    let mobile_pane = *store.mobile_pane.read();
    let modal = store.modal.read().clone();
    let toast = store.toast.read().clone();

    rsx! {
        style { "{MAIN_CSS}" }
        div { class: "{scene_class}",
            header { class: "topbar",
                div { style: "display: flex; align-items: center; gap: 8px; min-width: 0;",
                    button {
                        class: "btn btn-ghost show-mobile-only",
                        style: "padding: 6px 8px;",
                        onclick: move |_| {
                            let cur = *store.sidebar_open.read();
                            store.sidebar_open.set(!cur);
                        },
                        "☰"
                    }
                    div {
                        class: "brand",
                        onclick: move |_| store.active_notebook_id.set(None),
                        span { class: "brand-title", "Marginalia" }
                        if let Some(title) = active_nb_title {
                            span { class: "brand-sub hide-mobile", "/ {title}" }
                        }
                    }
                }
                div { style: "display: flex; gap: 6px; align-items: center;",
                    button { class: "btn", onclick: move |_| store.modal.set(ActiveModal::Search), "Search" }
                    button { class: "btn", onclick: move |_| store.modal.set(ActiveModal::Settings), "Settings" }
                }
            }

            div { class: "body-row",
                div { class: "hide-mobile", style: "display: flex;", Sidebar {} }
                if *store.sidebar_open.read() {
                    div { class: "show-mobile-only", Sidebar {} }
                }

                main { class: "main-area",
                    if let Some(nb_id) = active_nb_id.clone() {
                        div { class: "workspace-grid",
                            // Left pane: Sources / Notes / Spaces
                            section {
                                class: "pane",
                                "data-mobile-visible": if mobile_pane == MobilePane::Sources || mobile_pane == MobilePane::Notes { "true" } else { "false" },
                                div { class: "tabs-row",
                                    button {
                                        class: if left_tab == LeftTab::Sources { "tab-btn active" } else { "tab-btn" },
                                        onclick: move |_| store.left_tab.set(LeftTab::Sources),
                                        "Sources"
                                    }
                                    button {
                                        class: if left_tab == LeftTab::Notes { "tab-btn active" } else { "tab-btn" },
                                        onclick: move |_| store.left_tab.set(LeftTab::Notes),
                                        "Notes"
                                    }
                                    button {
                                        class: if left_tab == LeftTab::Spaces { "tab-btn active" } else { "tab-btn" },
                                        onclick: move |_| store.left_tab.set(LeftTab::Spaces),
                                        "Spaces"
                                    }
                                }
                                match left_tab {
                                    LeftTab::Sources => rsx! { SourcesPanel { notebook_id: nb_id.clone() } },
                                    LeftTab::Notes => rsx! { NotesPanel { notebook_id: nb_id.clone() } },
                                    LeftTab::Spaces => rsx! { SpacesPanel { notebook_id: nb_id.clone() } },
                                }
                            }

                            // Center pane: Grounded AI Chat
                            section {
                                class: "pane",
                                "data-mobile-visible": if mobile_pane == MobilePane::Chat { "true" } else { "false" },
                                div { class: "pane-header",
                                    span { "Grounded chat" }
                                    span { class: "pill", "TF-IDF + Citations" }
                                }
                                ChatPanel { notebook_id: nb_id.clone() }
                            }

                            // Right pane: Studio artifacts
                            section {
                                class: "pane",
                                "data-mobile-visible": if mobile_pane == MobilePane::Studio { "true" } else { "false" },
                                div { class: "pane-header",
                                    span { "Studio" }
                                    span { class: "pill pill-brass", "12 tools" }
                                }
                                StudioPanel { notebook_id: nb_id.clone() }
                            }
                        }
                    } else {
                        HomeDashboard {}
                    }
                }
            }

            if active_nb_id.is_some() {
                nav { class: "mobile-nav",
                    button {
                        class: if mobile_pane == MobilePane::Sources { "mobile-nav-btn active" } else { "mobile-nav-btn" },
                        onclick: move |_| { store.left_tab.set(LeftTab::Sources); store.mobile_pane.set(MobilePane::Sources); },
                        "Sources"
                    }
                    button {
                        class: if mobile_pane == MobilePane::Chat { "mobile-nav-btn active" } else { "mobile-nav-btn" },
                        onclick: move |_| store.mobile_pane.set(MobilePane::Chat),
                        "Chat"
                    }
                    button {
                        class: if mobile_pane == MobilePane::Studio { "mobile-nav-btn active" } else { "mobile-nav-btn" },
                        onclick: move |_| store.mobile_pane.set(MobilePane::Studio),
                        "Studio"
                    }
                    button {
                        class: if mobile_pane == MobilePane::Notes { "mobile-nav-btn active" } else { "mobile-nav-btn" },
                        onclick: move |_| { store.left_tab.set(LeftTab::Notes); store.mobile_pane.set(MobilePane::Notes); },
                        "Notes"
                    }
                }
            }

            match modal {
                ActiveModal::None => rsx! {},
                ActiveModal::Settings => rsx! { SettingsModal {} },
                ActiveModal::Search => rsx! { SearchModal {} },
                ActiveModal::NewNotebook => rsx! { NewNotebookModal {} },
                ActiveModal::AddSource => {
                    if let Some(nb) = active_nb_id {
                        rsx! { AddSourceModal { notebook_id: nb } }
                    } else {
                        rsx! {}
                    }
                }
                ActiveModal::ViewSource(sid) => rsx! { ViewSourceModal { source_id: sid } },
                ActiveModal::ViewArtifact(aid) => rsx! { ArtifactModal { artifact_id: aid } },
            }

            if let Some(msg) = toast {
                div { class: "toast-bar",
                    div {
                        class: "toast-item",
                        onclick: move |_| store.toast.set(None),
                        "{msg}"
                    }
                }
            }
        }
    }
}
