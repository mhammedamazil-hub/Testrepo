use dioxus::prelude::*;
#[cfg(not(target_arch = "wasm32"))]
use marginalia_core::storage::default_workspace_path;
use marginalia_core::storage::AppData;
use marginalia_core::types::{
    Artifact, GlassScene, Note, Notebook, ProviderConfig, Source, SourceStatus, SourceText,
    SourceType, Space, SpaceTemplate,
};
use marginalia_core::utils::{now_ms, uid};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LeftTab {
    Sources,
    Notes,
    Spaces,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MobilePane {
    Sources,
    Chat,
    Studio,
    Notes,
}

#[derive(Clone, PartialEq, Eq)]
pub enum ActiveModal {
    None,
    Settings,
    Search,
    AddSource,
    ViewSource(String),
    NewNotebook,
    ViewArtifact(String),
}

#[derive(Clone, Copy)]
pub struct AppStore {
    pub data: Signal<AppData>,
    pub active_notebook_id: Signal<Option<String>>,
    pub sidebar_open: Signal<bool>,
    pub left_tab: Signal<LeftTab>,
    pub mobile_pane: Signal<MobilePane>,
    pub modal: Signal<ActiveModal>,
    pub chat_busy: Signal<bool>,
    pub studio_busy: Signal<bool>,
    pub toast: Signal<Option<String>>,
    pub scene: Signal<GlassScene>,
}

impl AppStore {
    pub fn init() -> Self {
        let initial = load_initial_data();
        let active_nb = initial
            .prefs
            .last_notebook_id
            .clone()
            .or_else(|| initial.notebooks.first().map(|n| n.id.clone()));
        let scene = initial.prefs.glass_scene;
        Self {
            data: Signal::new(initial),
            active_notebook_id: Signal::new(active_nb),
            sidebar_open: Signal::new(false),
            left_tab: Signal::new(LeftTab::Sources),
            mobile_pane: Signal::new(MobilePane::Chat),
            modal: Signal::new(ActiveModal::None),
            chat_busy: Signal::new(false),
            studio_busy: Signal::new(false),
            toast: Signal::new(None),
            scene: Signal::new(scene),
        }
    }

    pub fn notify(&mut self, msg: impl Into<String>) {
        self.toast.set(Some(msg.into()));
    }

    pub fn persist(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let snapshot = self.data.read().clone();
            let path = default_workspace_path();
            let _ = snapshot.save_to_path(&path);
        }
    }

    pub fn create_notebook(&mut self, title: String, description: String, hue: u16) {
        let ts = now_ms();
        let id = uid("nb");
        let nb = Notebook {
            id: id.clone(),
            title: if title.trim().is_empty() {
                "Untitled notebook".into()
            } else {
                title.trim().into()
            },
            description: description.trim().into(),
            hue,
            sample: None,
            created_at: ts,
            updated_at: ts,
        };
        let mut data = self.data.write();
        data.notebooks.insert(0, nb);
        data.prefs.last_notebook_id = Some(id.clone());
        drop(data);
        self.active_notebook_id.set(Some(id));
        self.modal.set(ActiveModal::None);
        self.persist();
        self.notify("Notebook created");
    }

    pub fn delete_notebook(&mut self, id: &str) {
        let mut data = self.data.write();
        data.notebooks.retain(|n| n.id != id);
        let removed_src: Vec<String> = data
            .sources
            .iter()
            .filter(|s| s.notebook_id == id)
            .map(|s| s.id.clone())
            .collect();
        data.sources.retain(|s| s.notebook_id != id);
        data.source_texts
            .retain(|t| !removed_src.contains(&t.source_id));
        data.messages.retain(|m| m.notebook_id != id);
        data.notes.retain(|n| n.notebook_id != id);
        data.artifacts.retain(|a| a.notebook_id != id);
        data.spaces.retain(|s| s.notebook_id != id);
        let next = data.notebooks.first().map(|n| n.id.clone());
        data.prefs.last_notebook_id = next.clone();
        drop(data);
        if self.active_notebook_id.read().as_deref() == Some(id) {
            self.active_notebook_id.set(next);
        }
        self.persist();
        self.notify("Notebook deleted");
    }

    pub fn add_text_source(
        &mut self,
        notebook_id: String,
        name: String,
        text: String,
        source_type: SourceType,
    ) {
        let ts = now_ms();
        let id = uid("src");
        let char_count = text.chars().count();
        let mut data = self.data.write();
        data.sources.push(Source {
            id: id.clone(),
            notebook_id,
            name: if name.trim().is_empty() {
                "Pasted excerpt.txt".into()
            } else {
                name.trim().into()
            },
            source_type,
            status: SourceStatus::Ready,
            error: None,
            char_count,
            meta: Default::default(),
            enabled: true,
            created_at: ts,
        });
        data.source_texts.push(SourceText {
            source_id: id,
            text,
        });
        drop(data);
        self.modal.set(ActiveModal::None);
        self.persist();
        self.notify("Source added");
    }

    pub fn toggle_source(&mut self, source_id: &str) {
        let mut data = self.data.write();
        if let Some(s) = data.sources.iter_mut().find(|s| s.id == source_id) {
            s.enabled = !s.enabled;
        }
        drop(data);
        self.persist();
    }

    pub fn delete_source(&mut self, source_id: &str) {
        let mut data = self.data.write();
        data.sources.retain(|s| s.id != source_id);
        data.source_texts.retain(|t| t.source_id != source_id);
        drop(data);
        self.persist();
        self.notify("Source removed");
    }

    pub fn create_note(&mut self, notebook_id: String, title: String, content: String) {
        let ts = now_ms();
        let mut data = self.data.write();
        data.notes.insert(
            0,
            Note {
                id: uid("note"),
                notebook_id,
                title: if title.trim().is_empty() {
                    "Untitled note".into()
                } else {
                    title.trim().into()
                },
                content,
                source_ids: Vec::new(),
                created_at: ts,
                updated_at: ts,
            },
        );
        drop(data);
        self.persist();
        self.notify("Note saved");
    }

    pub fn create_space(&mut self, notebook_id: String, name: String, template: SpaceTemplate) {
        let ts = now_ms();
        let mut data = self.data.write();
        data.spaces.insert(
            0,
            Space {
                id: uid("sp"),
                notebook_id,
                name: if name.trim().is_empty() {
                    "Untitled space".into()
                } else {
                    name.trim().into()
                },
                template,
                versions: Vec::new(),
                current: 0,
                log: Vec::new(),
                created_at: ts,
                updated_at: ts,
            },
        );
        drop(data);
        self.persist();
        self.notify("Space created");
    }

    pub fn save_provider(&mut self, cfg: ProviderConfig) {
        let pid = cfg.provider_id.clone();
        let mut data = self.data.write();
        data.active_provider_id = pid.clone();
        data.provider_configs.insert(pid, cfg);
        drop(data);
        self.persist();
        self.notify("AI provider saved");
    }

    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn save_artifact(&mut self, artifact: Artifact) {
        let id = artifact.id.clone();
        let mut data = self.data.write();
        data.artifacts.insert(0, artifact);
        drop(data);
        self.modal.set(ActiveModal::ViewArtifact(id));
        self.persist();
    }

    pub fn set_scene(&mut self, scene: GlassScene) {
        self.scene.set(scene);
        self.data.write().prefs.glass_scene = scene;
        self.persist();
    }

    pub fn load_sample_notebook(&mut self) {
        let bundle = marginalia_core::sample::create_sample_bundle();
        let nb_id = bundle.notebook.id.clone();
        let mut data = self.data.write();
        data.notebooks.insert(0, bundle.notebook);
        data.sources.extend(bundle.sources);
        data.source_texts.extend(bundle.source_texts);
        data.notes.insert(0, bundle.note);
        drop(data);
        self.active_notebook_id.set(Some(nb_id));
        self.persist();
        self.notify("Sample notebook added");
    }
}

fn load_initial_data() -> AppData {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let path = default_workspace_path();
        if path.exists() {
            if let Ok(loaded) = AppData::load_from_path(&path) {
                return loaded;
            }
        }
    }
    AppData::with_sample_seed()
}
