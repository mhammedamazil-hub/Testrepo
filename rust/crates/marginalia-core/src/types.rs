//! Shared domain types for Marginalia (pure Rust port of `src/lib/types.ts`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceType {
    Pdf,
    Txt,
    Md,
    Text,
    Url,
}

impl SourceType {
    pub fn as_upper(&self) -> &'static str {
        match self {
            SourceType::Pdf => "PDF",
            SourceType::Txt => "TXT",
            SourceType::Md => "MD",
            SourceType::Text => "TEXT",
            SourceType::Url => "URL",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceStatus {
    Processing,
    Ready,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Notebook {
    pub id: String,
    pub title: String,
    pub description: String,
    pub hue: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample: Option<bool>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceMeta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pages: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub id: String,
    pub notebook_id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub source_type: SourceType,
    pub status: SourceStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub char_count: usize,
    #[serde(default)]
    pub meta: SourceMeta,
    pub enabled: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceText {
    pub source_id: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Citation {
    pub label: String,
    pub source_id: String,
    pub source_name: String,
    pub chunk_index: usize,
    pub quote: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageRole {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub notebook_id: String,
    pub role: MessageRole,
    pub content: String,
    #[serde(default)]
    pub citations: Vec<Citation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub notebook_id: String,
    pub title: String,
    pub content: String,
    #[serde(default)]
    pub source_ids: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactKind {
    Summary,
    StudyGuide,
    Faq,
    Briefing,
    Outline,
    Flashcards,
    Quiz,
    Mindmap,
    AudioOverview,
    AudioDebate,
    Slides,
    Lesson,
}

impl ArtifactKind {
    pub const ALL: [ArtifactKind; 12] = [
        ArtifactKind::Summary,
        ArtifactKind::StudyGuide,
        ArtifactKind::Faq,
        ArtifactKind::Briefing,
        ArtifactKind::Outline,
        ArtifactKind::Flashcards,
        ArtifactKind::Quiz,
        ArtifactKind::Mindmap,
        ArtifactKind::AudioOverview,
        ArtifactKind::AudioDebate,
        ArtifactKind::Slides,
        ArtifactKind::Lesson,
    ];

    pub fn ai_task(&self) -> AiTask {
        match self {
            ArtifactKind::Mindmap => AiTask::Mindmap,
            ArtifactKind::AudioOverview | ArtifactKind::AudioDebate => AiTask::Audio,
            ArtifactKind::Slides => AiTask::Slides,
            ArtifactKind::Lesson => AiTask::Lesson,
            _ => AiTask::Study,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Flashcard {
    pub front: String,
    pub back: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuizQuestion {
    pub question: String,
    pub options: Vec<String>,
    pub answer: usize,
    pub explanation: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MindMapNode {
    pub label: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cites: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<MindMapNode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Speaker {
    A,
    B,
    You,
}

impl Speaker {
    pub fn label(&self) -> &'static str {
        match self {
            Speaker::A => "Host A",
            Speaker::B => "Host B",
            Speaker::You => "You",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioSegment {
    pub speaker: Speaker,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SlideKind {
    Title,
    Section,
    Content,
    Quote,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Slide {
    pub kind: SlideKind,
    pub title: String,
    #[serde(default)]
    pub bullets: Vec<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cites: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LessonStep {
    #[serde(default)]
    pub board: Vec<String>,
    #[serde(default)]
    pub say: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ArtifactData {
    Markdown {
        markdown: String,
    },
    Flashcards {
        cards: Vec<Flashcard>,
    },
    Quiz {
        questions: Vec<QuizQuestion>,
    },
    Mindmap {
        root: MindMapNode,
    },
    Audio {
        segments: Vec<AudioSegment>,
    },
    Slides {
        slides: Vec<Slide>,
    },
    Lesson {
        title: String,
        steps: Vec<LessonStep>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    pub id: String,
    pub notebook_id: String,
    pub kind: ArtifactKind,
    pub title: String,
    pub data: ArtifactData,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default)]
    pub citations: Vec<Citation>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub instructions: String,
    #[serde(default)]
    pub built_in: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AiTask {
    Chat,
    Mindmap,
    Audio,
    Slides,
    Lesson,
    Spaces,
    Study,
}

impl AiTask {
    pub const ALL: [AiTask; 7] = [
        AiTask::Chat,
        AiTask::Study,
        AiTask::Mindmap,
        AiTask::Audio,
        AiTask::Slides,
        AiTask::Lesson,
        AiTask::Spaces,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            AiTask::Chat => "Chat & Q&A",
            AiTask::Study => "Guides & Quizzes",
            AiTask::Mindmap => "Mind Map",
            AiTask::Audio => "Audio Studio",
            AiTask::Slides => "Slides Deck",
            AiTask::Lesson => "Blackboard Lesson",
            AiTask::Spaces => "Build Spaces",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    pub provider_id: String,
    pub api_key: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    pub saved_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiProfile {
    pub id: String,
    pub name: String,
    pub role: String,
    pub config: ProviderConfig,
}

pub type AiAssignments = BTreeMap<AiTask, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpaceTemplate {
    Web,
    Threejs,
    Python,
    Study,
}

impl SpaceTemplate {
    pub fn label(&self) -> &'static str {
        match self {
            SpaceTemplate::Web => "Interactive Web",
            SpaceTemplate::Threejs => "3D / Three.js",
            SpaceTemplate::Python => "Python Notebook",
            SpaceTemplate::Study => "Study Tool",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceVersion {
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpy: Option<String>,
    pub prompt: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpaceLogRole {
    User,
    Ai,
    Error,
    System,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceLog {
    pub role: SpaceLogRole,
    pub text: String,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Space {
    pub id: String,
    pub notebook_id: String,
    pub name: String,
    pub template: SpaceTemplate,
    #[serde(default)]
    pub versions: Vec<SpaceVersion>,
    pub current: usize,
    #[serde(default)]
    pub log: Vec<SpaceLog>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Glyph {
    pub src: String,
    pub w: f32,
    pub h: f32,
    pub top: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandwritingFont {
    pub glyphs: BTreeMap<String, Glyph>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EffectsMode {
    #[default]
    Auto,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GlassScene {
    #[default]
    Ink,
    Amber,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prefs {
    #[serde(default)]
    pub last_notebook_id: Option<String>,
    #[serde(default = "default_context_chars")]
    pub context_chars: usize,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
    #[serde(default)]
    pub allow_reader_proxy: bool,
    #[serde(default)]
    pub effects: EffectsMode,
    #[serde(default)]
    pub glass_scene: GlassScene,
}

fn default_context_chars() -> usize {
    120_000
}

fn default_temperature() -> f32 {
    0.4
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            last_notebook_id: None,
            context_chars: 120_000,
            temperature: 0.4,
            allow_reader_proxy: false,
            effects: EffectsMode::Auto,
            glass_scene: GlassScene::Ink,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceExport {
    pub app: String,
    pub version: u32,
    pub exported_at: i64,
    #[serde(default)]
    pub notebooks: Vec<Notebook>,
    #[serde(default)]
    pub sources: Vec<Source>,
    #[serde(default)]
    pub source_texts: Vec<SourceText>,
    #[serde(default)]
    pub messages: Vec<Message>,
    #[serde(default)]
    pub notes: Vec<Note>,
    #[serde(default)]
    pub artifacts: Vec<Artifact>,
    #[serde(default)]
    pub spaces: Vec<Space>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefs: Option<Prefs>,
}
