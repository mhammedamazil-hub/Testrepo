//! Research artifact definitions: prompt + strict JSON parser per kind
//! (pure Rust port of `src/lib/ai/artifacts.ts`).

use crate::types::{
    ArtifactData, ArtifactKind, AudioSegment, Flashcard, LessonStep, MindMapNode, QuizQuestion,
    Slide, SlideKind, Speaker,
};
use crate::utils::extract_json;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Debug, Clone)]
pub struct ArtifactSpec {
    pub kind: ArtifactKind,
    pub title: &'static str,
    pub blurb: &'static str,
    pub json: bool,
    pub instruction: &'static str,
}

pub fn get_spec(kind: ArtifactKind) -> ArtifactSpec {
    match kind {
        ArtifactKind::Summary => ArtifactSpec {
            kind,
            title: "Summary",
            blurb: "A faithful, cited overview of everything in the notebook.",
            json: false,
            instruction: "Write a clear, structured summary of all attached sources using Markdown headings, bullet points, and inline citations like [S1-1].",
        },
        ArtifactKind::StudyGuide => ArtifactSpec {
            kind,
            title: "Study guide",
            blurb: "Key concepts, definitions, review questions and essay prompts.",
            json: false,
            instruction: "Create a comprehensive study guide with Key Concepts, Glossary of Terms, Short-Answer Review Questions, and Essay Prompts grounded with [S1-1] citations.",
        },
        ArtifactKind::Faq => ArtifactSpec {
            kind,
            title: "FAQ",
            blurb: "The questions a newcomer would ask, answered from the sources.",
            json: false,
            instruction: "Produce 8-12 frequently asked questions and concise cited answers grounded in the sources.",
        },
        ArtifactKind::Briefing => ArtifactSpec {
            kind,
            title: "Briefing doc",
            blurb: "Executive briefing: themes, evidence, implications.",
            json: false,
            instruction: "Write an executive briefing document covering core thesis, major themes, supporting evidence with citations, open tensions, and implications.",
        },
        ArtifactKind::Outline => ArtifactSpec {
            kind,
            title: "Outline",
            blurb: "A hierarchical outline of the material's structure.",
            json: false,
            instruction: "Create a clean hierarchical Markdown outline capturing every section, claim, and supporting excerpt citation.",
        },
        ArtifactKind::Flashcards => ArtifactSpec {
            kind,
            title: "Flashcards",
            blurb: "Flip cards for active recall.",
            json: true,
            instruction: "Return ONLY JSON: {\"cards\":[{\"front\":\"...\",\"back\":\"...\"}]} with 10-16 crisp active-recall flashcards grounded in the sources.",
        },
        ArtifactKind::Quiz => ArtifactSpec {
            kind,
            title: "Quiz",
            blurb: "Multiple-choice questions with explanations.",
            json: true,
            instruction: "Return ONLY JSON: {\"questions\":[{\"question\":\"...\",\"options\":[\"A\",\"B\",\"C\",\"D\"],\"answer\":0,\"explanation\":\"...\"}]} with 6-10 questions.",
        },
        ArtifactKind::Mindmap => ArtifactSpec {
            kind,
            title: "Mind map",
            blurb: "Concept tree of topics with source references.",
            json: true,
            instruction: "Return ONLY JSON as a FLAT node list: {\"nodes\":[{\"id\":\"n1\",\"parent\":\"\",\"label\":\"Main Topic\",\"cites\":[\"S1-1\"]}]} with 12-24 nodes.",
        },
        ArtifactKind::AudioOverview => ArtifactSpec {
            kind,
            title: "Audio overview",
            blurb: "A two-host discussion you can listen to in the app.",
            json: true,
            instruction: "Return ONLY JSON: {\"segments\":[{\"speaker\":\"A\",\"text\":\"...\"},{\"speaker\":\"B\",\"text\":\"...\"}]} with an engaging 10-20 turn podcast-style breakdown.",
        },
        ArtifactKind::AudioDebate => ArtifactSpec {
            kind,
            title: "Audio debate",
            blurb: "Two hosts argue opposing readings — interrupt to ask.",
            json: true,
            instruction: "Return ONLY JSON: {\"segments\":[{\"speaker\":\"A\",\"text\":\"...\"},{\"speaker\":\"B\",\"text\":\"...\"}]} where Host A and Host B debate competing interpretations from the sources.",
        },
        ArtifactKind::Slides => ArtifactSpec {
            kind,
            title: "Slides",
            blurb: "A presentation deck you can view and export to PowerPoint.",
            json: true,
            instruction: "Return ONLY JSON: {\"slides\":[{\"kind\":\"title|section|content|quote\",\"title\":\"...\",\"bullets\":[\"...\"],\"notes\":\"...\",\"cites\":[\"S1-1\"]}]} with 6-12 slides.",
        },
        ArtifactKind::Lesson => ArtifactSpec {
            kind,
            title: "Blackboard lesson",
            blurb: "A teacher writes on a blackboard — in your handwriting.",
            json: true,
            instruction: "Return ONLY JSON: {\"title\":\"...\",\"steps\":[{\"board\":[\"short chalk line\"],\"say\":\"spoken explanation\"}]} with 5-10 progressive teaching steps.",
        },
    }
}

pub fn json_schema(kind: ArtifactKind) -> Option<Value> {
    let str_schema = json!({ "type": "string" });
    let str_list = json!({ "type": "array", "items": str_schema });
    match kind {
        ArtifactKind::Flashcards => Some(json!({
            "type": "object",
            "properties": {
                "cards": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": { "front": str_schema, "back": str_schema },
                        "required": ["front", "back"]
                    }
                }
            },
            "required": ["cards"]
        })),
        ArtifactKind::Quiz => Some(json!({
            "type": "object",
            "properties": {
                "questions": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "question": str_schema,
                            "options": str_list,
                            "answer": { "type": "integer" },
                            "explanation": str_schema
                        },
                        "required": ["question", "options", "answer", "explanation"]
                    }
                }
            },
            "required": ["questions"]
        })),
        ArtifactKind::Mindmap => Some(json!({
            "type": "object",
            "properties": {
                "nodes": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "id": str_schema,
                            "parent": str_schema,
                            "label": str_schema,
                            "cites": str_list
                        },
                        "required": ["id", "parent", "label"]
                    }
                }
            },
            "required": ["nodes"]
        })),
        ArtifactKind::AudioOverview | ArtifactKind::AudioDebate => Some(json!({
            "type": "object",
            "properties": {
                "segments": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "speaker": { "type": "string", "enum": ["A", "B"] },
                            "text": str_schema
                        },
                        "required": ["speaker", "text"]
                    }
                }
            },
            "required": ["segments"]
        })),
        ArtifactKind::Slides => Some(json!({
            "type": "object",
            "properties": {
                "slides": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "kind": { "type": "string", "enum": ["title", "section", "content", "quote"] },
                            "title": str_schema,
                            "bullets": str_list,
                            "notes": str_schema,
                            "cites": str_list
                        },
                        "required": ["kind", "title", "bullets"]
                    }
                }
            },
            "required": ["slides"]
        })),
        ArtifactKind::Lesson => Some(json!({
            "type": "object",
            "properties": {
                "title": str_schema,
                "steps": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "board": str_list,
                            "say": str_schema
                        },
                        "required": ["board", "say"]
                    }
                }
            },
            "required": ["title", "steps"]
        })),
        _ => None,
    }
}

fn clean_str(v: Option<&Value>) -> String {
    v.and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string()
}

pub fn clean_cites(v: Option<&Value>) -> Vec<String> {
    static CITE_RE: OnceLock<Regex> = OnceLock::new();
    let re = CITE_RE.get_or_init(|| Regex::new(r"(?i)^\[?(S\d+(?:-\d+)?)\]?$").unwrap());
    let Some(arr) = v.and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in arr {
        let Some(s) = item.as_str() else { continue };
        if let Some(caps) = re.captures(s.trim()) {
            let norm = caps.get(1).unwrap().as_str().to_uppercase();
            if !out.contains(&norm) {
                out.push(norm);
            }
        }
        if out.len() >= 8 {
            break;
        }
    }
    out
}

pub fn parse_artifact(kind: ArtifactKind, raw: &str) -> Result<ArtifactData, String> {
    match kind {
        ArtifactKind::Summary
        | ArtifactKind::StudyGuide
        | ArtifactKind::Faq
        | ArtifactKind::Briefing
        | ArtifactKind::Outline => Ok(ArtifactData::Markdown {
            markdown: raw.trim().to_string(),
        }),
        ArtifactKind::Flashcards => parse_flashcards(raw),
        ArtifactKind::Quiz => parse_quiz(raw),
        ArtifactKind::Mindmap => parse_mindmap(raw),
        ArtifactKind::AudioOverview | ArtifactKind::AudioDebate => Ok(ArtifactData::Audio {
            segments: parse_audio_segments(raw, 3)?,
        }),
        ArtifactKind::Slides => parse_slides(raw),
        ArtifactKind::Lesson => {
            let (title, steps) = parse_lesson_steps(raw, 2)?;
            Ok(ArtifactData::Lesson { title, steps })
        }
    }
}

pub fn parse_flashcards(raw: &str) -> Result<ArtifactData, String> {
    let val: Value = extract_json(raw).ok_or_else(|| {
        "The model did not return a flashcard list (the reply was not valid JSON).".to_string()
    })?;
    let arr = val
        .as_array()
        .or_else(|| val.get("cards").and_then(Value::as_array))
        .ok_or_else(|| {
            "The model did not return a flashcard list (the reply was not valid JSON).".to_string()
        })?;
    let cards: Vec<Flashcard> = arr
        .iter()
        .filter_map(|item| {
            let o = item.as_object()?;
            let front = clean_str(
                o.get("front")
                    .or_else(|| o.get("question"))
                    .or_else(|| o.get("term")),
            );
            let back = clean_str(
                o.get("back")
                    .or_else(|| o.get("answer"))
                    .or_else(|| o.get("definition")),
            );
            if front.is_empty() || back.is_empty() {
                None
            } else {
                Some(Flashcard { front, back })
            }
        })
        .collect();
    if cards.is_empty() {
        return Err("No valid flashcards were produced.".to_string());
    }
    Ok(ArtifactData::Flashcards { cards })
}

pub fn parse_quiz(raw: &str) -> Result<ArtifactData, String> {
    let val: Value = extract_json(raw).ok_or_else(|| {
        "The model did not return a question list (the reply was not valid JSON).".to_string()
    })?;
    let arr = val
        .as_array()
        .or_else(|| val.get("questions").and_then(Value::as_array))
        .ok_or_else(|| {
            "The model did not return a question list (the reply was not valid JSON).".to_string()
        })?;
    let questions: Vec<QuizQuestion> = arr
        .iter()
        .filter_map(|item| {
            let o = item.as_object()?;
            let question = clean_str(o.get("question"));
            let options: Vec<String> = o
                .get("options")
                .and_then(Value::as_array)?
                .iter()
                .map(|x| clean_str(Some(x)))
                .filter(|s| !s.is_empty())
                .collect();
            if question.is_empty() || options.len() < 2 {
                return None;
            }
            let answer_idx = match o.get("answer") {
                Some(Value::Number(n)) => n.as_u64().map(|u| u as usize),
                Some(Value::String(s)) => {
                    let trimmed = s.trim();
                    options
                        .iter()
                        .position(|opt| opt.eq_ignore_ascii_case(trimmed))
                        .or_else(|| {
                            if trimmed.len() == 1 {
                                let b = trimmed.to_ascii_uppercase().as_bytes()[0];
                                if (b'A'..=b'D').contains(&b) {
                                    Some((b - b'A') as usize)
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        })
                }
                _ => None,
            }?;
            if answer_idx >= options.len() {
                return None;
            }
            Some(QuizQuestion {
                question,
                options,
                answer: answer_idx,
                explanation: clean_str(o.get("explanation")),
            })
        })
        .collect();
    if questions.is_empty() {
        return Err("No valid quiz questions were produced.".to_string());
    }
    Ok(ArtifactData::Quiz { questions })
}

#[derive(Clone)]
struct RawFlatNode {
    id: String,
    parent: String,
    label: String,
    cites: Vec<String>,
}

/// Rebuilds a tree from flat `{id, parent, label, cites}` nodes, attaching orphans to root.
pub fn tree_from_flat(nodes: &[Value]) -> Option<MindMapNode> {
    let mut items = Vec::new();
    for n in nodes {
        let Some(o) = n.as_object() else { continue };
        let id = o
            .get("id")
            .and_then(|v| {
                v.as_str()
                    .map(str::to_string)
                    .or_else(|| v.as_i64().map(|i| i.to_string()))
            })
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let parent = o
            .get("parent")
            .or_else(|| o.get("parentId"))
            .and_then(|v| {
                v.as_str()
                    .map(str::to_string)
                    .or_else(|| v.as_i64().map(|i| i.to_string()))
            })
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let label = clean_str(
            o.get("label")
                .or_else(|| o.get("title"))
                .or_else(|| o.get("name")),
        );
        if id.is_empty() || label.is_empty() {
            continue;
        }
        items.push(RawFlatNode {
            id,
            parent,
            label,
            cites: clean_cites(o.get("cites").or_else(|| o.get("citations"))),
        });
    }
    if items.is_empty() {
        return None;
    }

    let by_id: HashMap<&str, usize> = items
        .iter()
        .enumerate()
        .map(|(i, x)| (x.id.as_str(), i))
        .collect();
    let root_idx = items
        .iter()
        .position(|i| {
            i.parent.is_empty() || !by_id.contains_key(i.parent.as_str()) || i.parent == i.id
        })
        .unwrap_or(0);

    fn build(
        item: &RawFlatNode,
        items: &[RawFlatNode],
        depth: usize,
        seen: &mut HashSet<String>,
    ) -> MindMapNode {
        seen.insert(item.id.clone());
        let mut children = Vec::new();
        if depth < 5 {
            let child_indices: Vec<usize> = items
                .iter()
                .enumerate()
                .filter(|(_, c)| c.parent == item.id && !seen.contains(&c.id))
                .take(12)
                .map(|(idx, _)| idx)
                .collect();
            for idx in child_indices {
                if !seen.contains(&items[idx].id) {
                    children.push(build(&items[idx], items, depth + 1, seen));
                }
            }
        }
        MindMapNode {
            label: item.label.clone(),
            cites: item.cites.clone(),
            children,
        }
    }

    let mut seen = HashSet::new();
    let mut root = build(&items[root_idx], &items, 0, &mut seen);
    let orphans: Vec<&RawFlatNode> = items
        .iter()
        .enumerate()
        .filter(|(idx, i)| {
            *idx != root_idx
                && !seen.contains(&i.id)
                && (i.parent.is_empty() || !by_id.contains_key(i.parent.as_str()))
        })
        .map(|(_, i)| i)
        .take(8)
        .collect();
    for orphan in orphans {
        if !seen.contains(&orphan.id) {
            root.children.push(build(orphan, &items, 1, &mut seen));
        }
    }
    Some(root)
}

fn normalize_node(v: &Value, depth: usize) -> Option<MindMapNode> {
    if depth > 4 {
        return None;
    }
    let o = v.as_object()?;
    let label = clean_str(
        o.get("label")
            .or_else(|| o.get("title"))
            .or_else(|| o.get("name"))
            .or_else(|| o.get("topic")),
    );
    if label.is_empty() {
        return None;
    }
    let kids = o
        .get("children")
        .or_else(|| o.get("branches"))
        .and_then(Value::as_array);
    let children = kids
        .map(|arr| {
            arr.iter()
                .take(12)
                .filter_map(|k| normalize_node(k, depth + 1))
                .collect()
        })
        .unwrap_or_default();
    let cites = clean_cites(
        o.get("cites")
            .or_else(|| o.get("citations"))
            .or_else(|| o.get("refs")),
    );
    Some(MindMapNode {
        label,
        cites,
        children,
    })
}

pub fn parse_mindmap(raw: &str) -> Result<ArtifactData, String> {
    let val: Value = extract_json(raw).ok_or_else(|| {
        "The model did not return a mind map (the reply was not valid JSON).".to_string()
    })?;
    let flat = val
        .get("nodes")
        .and_then(Value::as_array)
        .or_else(|| val.as_array());
    let root = if let Some(nodes) = flat {
        tree_from_flat(nodes)
    } else {
        normalize_node(val.get("root").unwrap_or(&val), 0)
    }
    .ok_or_else(|| {
        "The model did not return a mind map (the reply was not valid JSON).".to_string()
    })?;
    Ok(ArtifactData::Mindmap { root })
}

fn normalize_speaker(v: Option<&Value>) -> Option<Speaker> {
    static A_RE: OnceLock<Regex> = OnceLock::new();
    static B_RE: OnceLock<Regex> = OnceLock::new();
    let a = A_RE.get_or_init(|| Regex::new(r"(?i)^(a|host ?a|speaker ?a|1|host ?1)$").unwrap());
    let b = B_RE.get_or_init(|| Regex::new(r"(?i)^(b|host ?b|speaker ?b|2|host ?2)$").unwrap());
    let s = v?.as_str()?.trim();
    if a.is_match(s) {
        Some(Speaker::A)
    } else if b.is_match(s) {
        Some(Speaker::B)
    } else {
        None
    }
}

pub fn parse_audio_segments(raw: &str, min_segments: usize) -> Result<Vec<AudioSegment>, String> {
    let val: Value = extract_json(raw).ok_or_else(|| {
        "The model did not return a discussion script (the reply was not valid JSON).".to_string()
    })?;
    let arr = val
        .as_array()
        .or_else(|| val.get("segments").and_then(Value::as_array))
        .ok_or_else(|| {
            "The model did not return a discussion script (the reply was not valid JSON)."
                .to_string()
        })?;
    let mut expect = Speaker::A;
    let mut segments = Vec::new();
    for item in arr {
        let Some(o) = item.as_object() else { continue };
        let text = clean_str(
            o.get("text")
                .or_else(|| o.get("line"))
                .or_else(|| o.get("content")),
        );
        if text.is_empty() {
            continue;
        }
        let speaker = normalize_speaker(
            o.get("speaker")
                .or_else(|| o.get("host"))
                .or_else(|| o.get("voice")),
        )
        .unwrap_or(expect);
        expect = if speaker == Speaker::A {
            Speaker::B
        } else {
            Speaker::A
        };
        segments.push(AudioSegment { speaker, text });
        if segments.len() >= 40 {
            break;
        }
    }
    if segments.len() < min_segments {
        return Err("The discussion script was too short to use.".to_string());
    }
    Ok(segments)
}

pub fn parse_slides(raw: &str) -> Result<ArtifactData, String> {
    let val: Value = extract_json(raw).ok_or_else(|| {
        "The model did not return a slide list (the reply was not valid JSON).".to_string()
    })?;
    let arr = val
        .as_array()
        .or_else(|| val.get("slides").and_then(Value::as_array))
        .ok_or_else(|| {
            "The model did not return a slide list (the reply was not valid JSON).".to_string()
        })?;
    let slides: Vec<Slide> = arr
        .iter()
        .take(20)
        .filter_map(|item| {
            let o = item.as_object()?;
            let kind = match o.get("kind").and_then(Value::as_str) {
                Some("title") => SlideKind::Title,
                Some("section") => SlideKind::Section,
                Some("quote") => SlideKind::Quote,
                _ => SlideKind::Content,
            };
            let title = clean_str(o.get("title"));
            let bullets: Vec<String> = o
                .get("bullets")
                .and_then(Value::as_array)
                .map(|b| {
                    b.iter()
                        .map(|x| clean_str(Some(x)))
                        .filter(|s| !s.is_empty())
                        .take(7)
                        .collect()
                })
                .unwrap_or_default();
            if title.is_empty() && bullets.is_empty() {
                None
            } else {
                Some(Slide {
                    kind,
                    title,
                    bullets,
                    notes: clean_str(o.get("notes")),
                    cites: clean_cites(o.get("cites")),
                })
            }
        })
        .collect();
    if slides.len() < 2 {
        return Err("The deck was too short to use.".to_string());
    }
    Ok(ArtifactData::Slides { slides })
}

pub fn parse_lesson_steps(
    raw: &str,
    min_steps: usize,
) -> Result<(String, Vec<LessonStep>), String> {
    let val: Value = extract_json(raw).ok_or_else(|| {
        "The model did not return lesson steps (the reply was not valid JSON).".to_string()
    })?;
    let arr = val.get("steps").and_then(Value::as_array).ok_or_else(|| {
        "The model did not return lesson steps (the reply was not valid JSON).".to_string()
    })?;
    let steps: Vec<LessonStep> = arr
        .iter()
        .take(16)
        .filter_map(|item| {
            let o = item.as_object()?;
            let board: Vec<String> = o
                .get("board")
                .and_then(Value::as_array)
                .map(|b| {
                    b.iter()
                        .map(|x| clean_str(Some(x)))
                        .filter(|s| !s.is_empty())
                        .take(6)
                        .collect()
                })
                .unwrap_or_default();
            let say = clean_str(o.get("say"));
            if board.is_empty() && say.is_empty() {
                None
            } else {
                Some(LessonStep { board, say })
            }
        })
        .collect();
    if steps.len() < min_steps {
        return Err("The lesson was too short to use.".to_string());
    }
    let title = clean_str(val.get("title"));
    Ok((
        if title.is_empty() {
            "Lesson".to_string()
        } else {
            title
        },
        steps,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flashcards_and_quiz_letter_answers() {
        let cards_raw =
            r#"{"cards":[{"question":"Snell's law","answer":"n1 sin θ1 = n2 sin θ2"}]}"#;
        let ArtifactData::Flashcards { cards } = parse_flashcards(cards_raw).unwrap() else {
            panic!("expected flashcards");
        };
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].front, "Snell's law");

        let quiz_raw = r#"{"questions":[{"question":"Glass F0?","options":["0.04","0.5","0.9"],"answer":"A","explanation":"Normal incidence."}]}"#;
        let ArtifactData::Quiz { questions } = parse_quiz(quiz_raw).unwrap() else {
            panic!("expected quiz");
        };
        assert_eq!(questions[0].answer, 0);
    }

    #[test]
    fn rebuilds_flat_mindmap_with_orphans_and_cites() {
        let raw = r#"{"nodes":[
            {"id":"1","parent":"","label":"Optics","cites":["[s1-1]","S1-1","bad"]},
            {"id":"2","parent":"1","label":"Refraction"},
            {"id":"3","parent":"missing","label":"Fresnel"}
        ]}"#;
        let ArtifactData::Mindmap { root } = parse_mindmap(raw).unwrap() else {
            panic!("expected mindmap");
        };
        assert_eq!(root.label, "Optics");
        assert_eq!(root.cites, vec!["S1-1"]);
        assert_eq!(root.children.len(), 2);
    }

    #[test]
    fn normalizes_audio_speakers_and_alternates() {
        let raw = r#"{"segments":[
            {"speaker":"Host 1","text":"Welcome back."},
            {"text":"Today we explore glass."},
            {"speaker":"speaker b","text":"Wait — isn't it mostly empty?"},
            {"speaker":"A","text":"Great point."}
        ]}"#;
        let segs = parse_audio_segments(raw, 3).unwrap();
        assert_eq!(segs[0].speaker, Speaker::A);
        assert_eq!(segs[1].speaker, Speaker::B);
        assert_eq!(segs[2].speaker, Speaker::B);
        assert_eq!(segs[3].speaker, Speaker::A);
    }
}
