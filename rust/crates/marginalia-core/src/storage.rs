//! Local-first persistence, full-text search, and key-safe WorkspaceExport/Import.
//! Uses atomic write-to-temp + rename so notebooks are never corrupted across crashes.

use crate::sample::create_sample_bundle;
use crate::skills::built_in_skills;
use crate::types::{
    AiAssignments, AiProfile, Artifact, HandwritingFont, Message, Note, Notebook, Prefs,
    ProviderConfig, Skill, Source, SourceText, Space, WorkspaceExport,
};
use crate::utils::{now_ms, truncate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppData {
    pub notebooks: Vec<Notebook>,
    pub sources: Vec<Source>,
    pub source_texts: Vec<SourceText>,
    pub messages: Vec<Message>,
    pub notes: Vec<Note>,
    pub artifacts: Vec<Artifact>,
    pub spaces: Vec<Space>,
    pub skills: Vec<Skill>,
    pub ai_profiles: Vec<AiProfile>,
    pub ai_assignments: AiAssignments,
    pub provider_configs: BTreeMap<String, ProviderConfig>,
    pub active_provider_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handwriting_font: Option<HandwritingFont>,
    pub prefs: Prefs,
}

impl Default for AppData {
    fn default() -> Self {
        Self::with_sample_seed()
    }
}

impl AppData {
    pub fn with_sample_seed() -> Self {
        let sample = create_sample_bundle();
        let nb_id = sample.notebook.id.clone();
        Self {
            notebooks: vec![sample.notebook],
            sources: sample.sources,
            source_texts: sample.source_texts,
            messages: Vec::new(),
            notes: vec![sample.note],
            artifacts: Vec::new(),
            spaces: Vec::new(),
            skills: built_in_skills(),
            ai_profiles: Vec::new(),
            ai_assignments: AiAssignments::new(),
            provider_configs: BTreeMap::new(),
            active_provider_id: "gemini".into(),
            handwriting_font: None,
            prefs: Prefs {
                last_notebook_id: Some(nb_id),
                ..Prefs::default()
            },
        }
    }

    pub fn active_provider_config(&self) -> Option<&ProviderConfig> {
        self.provider_configs.get(&self.active_provider_id)
    }

    pub fn source_text_map(&self, notebook_id: &str) -> HashMap<String, String> {
        let valid_ids: HashSet<&str> = self
            .sources
            .iter()
            .filter(|s| s.notebook_id == notebook_id && s.enabled)
            .map(|s| s.id.as_str())
            .collect();
        self.source_texts
            .iter()
            .filter(|st| valid_ids.contains(st.source_id.as_str()))
            .map(|st| (st.source_id.clone(), st.text.clone()))
            .collect()
    }

    /// Export workspace JSON — NEVER includes API keys or provider credentials.
    pub fn to_workspace_export(&self) -> WorkspaceExport {
        WorkspaceExport {
            app: "marginalia".into(),
            version: 2,
            exported_at: now_ms(),
            notebooks: self.notebooks.clone(),
            sources: self.sources.clone(),
            source_texts: self.source_texts.clone(),
            messages: self.messages.clone(),
            notes: self.notes.clone(),
            artifacts: self.artifacts.clone(),
            spaces: self.spaces.clone(),
            prefs: Some(self.prefs.clone()),
        }
    }

    /// Import and merge a `WorkspaceExport` JSON file safely, avoiding duplicate IDs.
    pub fn import_workspace_json(&mut self, json_str: &str) -> Result<usize, String> {
        let export: WorkspaceExport = serde_json::from_str(json_str)
            .map_err(|e| format!("Invalid Marginalia export JSON: {e}"))?;
        if export.app != "marginalia" {
            return Err("This JSON file is not a Marginalia workspace export.".into());
        }
        let mut added = 0usize;
        let existing_nb: HashSet<String> = self.notebooks.iter().map(|n| n.id.clone()).collect();
        for nb in export.notebooks {
            if !existing_nb.contains(&nb.id) {
                self.notebooks.push(nb);
                added += 1;
            }
        }
        let existing_src: HashSet<String> = self.sources.iter().map(|s| s.id.clone()).collect();
        for s in export.sources {
            if !existing_src.contains(&s.id) {
                self.sources.push(s);
            }
        }
        let existing_txt: HashSet<String> = self
            .source_texts
            .iter()
            .map(|t| t.source_id.clone())
            .collect();
        for t in export.source_texts {
            if !existing_txt.contains(&t.source_id) {
                self.source_texts.push(t);
            }
        }
        let existing_msg: HashSet<String> = self.messages.iter().map(|m| m.id.clone()).collect();
        for m in export.messages {
            if !existing_msg.contains(&m.id) {
                self.messages.push(m);
            }
        }
        let existing_notes: HashSet<String> = self.notes.iter().map(|n| n.id.clone()).collect();
        for n in export.notes {
            if !existing_notes.contains(&n.id) {
                self.notes.push(n);
            }
        }
        let existing_art: HashSet<String> = self.artifacts.iter().map(|a| a.id.clone()).collect();
        for a in export.artifacts {
            if !existing_art.contains(&a.id) {
                self.artifacts.push(a);
            }
        }
        let existing_sp: HashSet<String> = self.spaces.iter().map(|s| s.id.clone()).collect();
        for sp in export.spaces {
            if !existing_sp.contains(&sp.id) {
                self.spaces.push(sp);
            }
        }
        Ok(added)
    }

    /// Full-text search across notebooks, sources, source texts, messages, and notes.
    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchHit> {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let nb_titles: HashMap<&str, &str> = self
            .notebooks
            .iter()
            .map(|n| (n.id.as_str(), n.title.as_str()))
            .collect();
        let mut hits = Vec::new();

        for nb in &self.notebooks {
            if nb.title.to_ascii_lowercase().contains(&q)
                || nb.description.to_ascii_lowercase().contains(&q)
            {
                hits.push(SearchHit {
                    kind: SearchHitKind::Notebook,
                    notebook_id: nb.id.clone(),
                    notebook_title: nb.title.clone(),
                    title: nb.title.clone(),
                    snippet: truncate(&nb.description, 120),
                });
            }
        }
        for s in &self.sources {
            let text_match = self
                .source_texts
                .iter()
                .find(|t| t.source_id == s.id)
                .and_then(|t| excerpt_around(&t.text, &q));
            if s.name.to_ascii_lowercase().contains(&q) || text_match.is_some() {
                hits.push(SearchHit {
                    kind: SearchHitKind::Source,
                    notebook_id: s.notebook_id.clone(),
                    notebook_title: nb_titles
                        .get(s.notebook_id.as_str())
                        .copied()
                        .unwrap_or("")
                        .into(),
                    title: s.name.clone(),
                    snippet: text_match
                        .unwrap_or_else(|| format!("{} source", s.source_type.as_upper())),
                });
            }
        }
        for n in &self.notes {
            if n.title.to_ascii_lowercase().contains(&q)
                || n.content.to_ascii_lowercase().contains(&q)
            {
                hits.push(SearchHit {
                    kind: SearchHitKind::Note,
                    notebook_id: n.notebook_id.clone(),
                    notebook_title: nb_titles
                        .get(n.notebook_id.as_str())
                        .copied()
                        .unwrap_or("")
                        .into(),
                    title: n.title.clone(),
                    snippet: excerpt_around(&n.content, &q)
                        .unwrap_or_else(|| truncate(&n.content, 120)),
                });
            }
        }
        for m in &self.messages {
            if m.content.to_ascii_lowercase().contains(&q) {
                hits.push(SearchHit {
                    kind: SearchHitKind::Message,
                    notebook_id: m.notebook_id.clone(),
                    notebook_title: nb_titles
                        .get(m.notebook_id.as_str())
                        .copied()
                        .unwrap_or("")
                        .into(),
                    title: "Chat message".into(),
                    snippet: excerpt_around(&m.content, &q)
                        .unwrap_or_else(|| truncate(&m.content, 120)),
                });
            }
        }
        hits.truncate(limit);
        hits
    }

    pub fn load_from_path(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }
}

fn excerpt_around(text: &str, needle_lower: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let idx = lower.find(needle_lower)?;
    let start_char = lower[..idx].chars().count().saturating_sub(36);
    let snippet: String = text.chars().skip(start_char).take(120).collect();
    Some(format!("…{}…", snippet.replace('\n', " ").trim()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchHitKind {
    Notebook,
    Source,
    Note,
    Message,
}

impl SearchHitKind {
    pub fn label(&self) -> &'static str {
        match self {
            SearchHitKind::Notebook => "Notebook",
            SearchHitKind::Source => "Source",
            SearchHitKind::Note => "Note",
            SearchHitKind::Message => "Chat",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub kind: SearchHitKind,
    pub notebook_id: String,
    pub notebook_title: String,
    pub title: String,
    pub snippet: String,
}

/// Platform-appropriate local data file path (`workspace.json`) for Linux, Windows, macOS, Android & iOS.
pub fn default_workspace_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata)
            .join("Marginalia")
            .join("workspace.json");
    }
    #[cfg(target_os = "macos")]
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("Marginalia")
            .join("workspace.json");
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("marginalia").join("workspace.json");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("marginalia")
            .join("workspace.json");
    }
    PathBuf::from("marginalia-workspace.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_strips_api_keys_and_import_roundtrips() {
        let mut data = AppData::with_sample_seed();
        data.provider_configs.insert(
            "gemini".into(),
            ProviderConfig {
                provider_id: "gemini".into(),
                api_key: "SECRET_SHOULD_NOT_EXPORT".into(),
                model: "gemini-2.5-flash".into(),
                base_url: None,
                saved_at: 0,
            },
        );
        let json = serde_json::to_string(&data.to_workspace_export()).unwrap();
        assert!(!json.contains("SECRET_SHOULD_NOT_EXPORT"));

        let mut fresh = AppData {
            notebooks: vec![],
            sources: vec![],
            source_texts: vec![],
            messages: vec![],
            notes: vec![],
            artifacts: vec![],
            spaces: vec![],
            skills: vec![],
            ai_profiles: vec![],
            ai_assignments: AiAssignments::new(),
            provider_configs: BTreeMap::new(),
            active_provider_id: "gemini".into(),
            handwriting_font: None,
            prefs: Prefs::default(),
        };
        let count = fresh.import_workspace_json(&json).unwrap();
        assert_eq!(count, 1);
        assert_eq!(fresh.sources.len(), 2);
        assert!(!fresh.search("Fresnel", 10).is_empty());
    }
}
