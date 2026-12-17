//! Source grounding: chunking, lexical TF-IDF retrieval, prompt assembly, and
//! citation resolution/verification (pure Rust port of `src/lib/ai/context.ts`).

use crate::ai::ChatTurn;
use crate::types::{Citation, Message, MessageRole, Source};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

pub const CHUNK_SIZE: usize = 1400;

#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    pub source_id: String,
    pub source_name: String,
    pub source_index: usize, // 1-based
    pub chunk_index: usize,  // 1-based
    pub text: String,
    pub label: String, // e.g. "S1-3"
}

fn split_sentences(paragraph: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let bytes = paragraph.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if (b == b'.' || b == b'!' || b == b'?')
            && i + 1 < bytes.len()
            && bytes[i + 1].is_ascii_whitespace()
        {
            let mut end = i + 1;
            let piece = paragraph[start..end].trim();
            if !piece.is_empty() {
                out.push(piece);
            }
            while end < bytes.len() && bytes[end].is_ascii_whitespace() {
                end += 1;
            }
            start = end;
            i = end;
            continue;
        }
        i += 1;
    }
    let tail = paragraph[start..].trim();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

/// Split text into paragraph-aligned chunks of approximately `size` characters (Unicode char count).
pub fn chunk_text(text: &str, size: usize) -> Vec<String> {
    static PARA_SPLIT: OnceLock<Regex> = OnceLock::new();
    let para_re = PARA_SPLIT.get_or_init(|| Regex::new(r"\n{2,}").unwrap());
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();

    let push = |cur: &mut String, out: &mut Vec<String>| {
        let trimmed = cur.trim();
        if !trimmed.is_empty() {
            out.push(trimmed.to_string());
        }
        cur.clear();
    };

    for raw_p in para_re.split(text) {
        let p = raw_p.trim();
        if p.is_empty() {
            continue;
        }
        if p.chars().count() > size {
            push(&mut cur, &mut out);
            for s in split_sentences(p) {
                let extra = if cur.is_empty() { 0 } else { 1 };
                if cur.chars().count() + extra + s.chars().count() > size && !cur.is_empty() {
                    push(&mut cur, &mut out);
                }
                if !cur.is_empty() {
                    cur.push(' ');
                }
                cur.push_str(s);
            }
            push(&mut cur, &mut out);
            continue;
        }
        let extra = if cur.is_empty() { 0 } else { 2 };
        if cur.chars().count() + extra + p.chars().count() > size && !cur.is_empty() {
            push(&mut cur, &mut out);
        }
        if !cur.is_empty() {
            cur.push_str("\n\n");
        }
        cur.push_str(p);
    }
    push(&mut cur, &mut out);
    out
}

pub fn build_chunks(sources: &[Source], texts: &HashMap<String, String>) -> Vec<Chunk> {
    let mut chunks = Vec::new();
    for (si, source) in sources.iter().enumerate() {
        let Some(text) = texts.get(&source.id) else {
            continue;
        };
        if text.trim().is_empty() {
            continue;
        }
        for (ci, piece) in chunk_text(text, CHUNK_SIZE).into_iter().enumerate() {
            chunks.push(Chunk {
                source_id: source.id.clone(),
                source_name: source.name.clone(),
                source_index: si + 1,
                chunk_index: ci + 1,
                text: piece,
                label: format!("S{}-{}", si + 1, ci + 1),
            });
        }
    }
    chunks
}

fn stop_words() -> &'static HashSet<&'static str> {
    static STOP: OnceLock<HashSet<&'static str>> = OnceLock::new();
    STOP.get_or_init(|| {
        "a an the and or but if of to in on at by for with from as is are was were be been being this that these those it its into about over under than then so such not no do does did have has had will would can could should may might you your we our they their he she his her them what which who whom when where why how all any each more most other some very just also"
            .split(' ')
            .collect()
    })
}

/// Tokenize text into lowercase Unicode letter/number tokens longer than 2 chars, excluding stop words.
pub fn tokenize(s: &str) -> Vec<String> {
    let stop = stop_words();
    let mut tokens = Vec::new();
    let mut cur = String::new();
    for ch in s.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                cur.push(lc);
            }
        } else if !cur.is_empty() {
            if cur.chars().count() > 2 && !stop.contains(cur.as_str()) {
                tokens.push(std::mem::take(&mut cur));
            } else {
                cur.clear();
            }
        }
    }
    if !cur.is_empty() && cur.chars().count() > 2 && !stop.contains(cur.as_str()) {
        tokens.push(cur);
    }
    tokens
}

/// Select chunks within `budget` characters. Sends everything when it fits; otherwise ranks by TF-IDF
/// against `query` with a light opening-chunk prior, then restores document order.
pub fn select_chunks(chunks: &[Chunk], query: &str, budget: usize) -> Vec<Chunk> {
    let total: usize = chunks.iter().map(|c| c.text.chars().count()).sum();
    if total <= budget {
        return chunks.to_vec();
    }

    let q_terms: HashSet<String> = tokenize(query).into_iter().collect();
    let mut doc_freq: HashMap<String, usize> = HashMap::new();
    let chunk_terms: Vec<Vec<String>> = chunks
        .iter()
        .map(|c| {
            let terms = tokenize(&c.text);
            let uniq: HashSet<&str> = terms.iter().map(String::as_str).collect();
            for t in uniq {
                *doc_freq.entry(t.to_string()).or_insert(0) += 1;
            }
            terms
        })
        .collect();

    let n = chunks.len() as f64;
    let mut scored: Vec<(usize, f64)> = chunks
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let terms = &chunk_terms[i];
            let mut tf: HashMap<&str, usize> = HashMap::new();
            for t in terms {
                *tf.entry(t.as_str()).or_insert(0) += 1;
            }
            let denom = ((terms.len() + 1) as f64).sqrt();
            let mut score = 0.0;
            for q in &q_terms {
                if let Some(&f) = tf.get(q.as_str()) {
                    let df = *doc_freq.get(q).unwrap_or(&1) as f64;
                    let idf = (1.0 + n / df).ln();
                    score += (f as f64 / denom) * idf;
                }
            }
            if c.chunk_index == 1 {
                score += 0.05;
            }
            (i, score)
        })
        .collect();

    scored.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut picked: Vec<Chunk> = Vec::new();
    let mut used = 0usize;
    let stop_threshold = (budget as f64 * 0.98) as usize;
    for (idx, _score) in scored {
        let c = &chunks[idx];
        let len = c.text.chars().count();
        if used + len > budget {
            continue;
        }
        picked.push(c.clone());
        used += len;
        if used > stop_threshold {
            break;
        }
    }
    picked.sort_by_key(|c| (c.source_index, c.chunk_index));
    picked
}

pub fn chunks_to_citations(chunks: &[Chunk]) -> Vec<Citation> {
    chunks
        .iter()
        .map(|c| Citation {
            label: c.label.clone(),
            source_id: c.source_id.clone(),
            source_name: c.source_name.clone(),
            chunk_index: c.chunk_index,
            quote: c.text.chars().take(240).collect(),
        })
        .collect()
}

pub fn format_context(chunks: &[Chunk], sources: &[Source]) -> String {
    let index = sources
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let pages = s
                .meta
                .pages
                .map(|p| format!(", {p} pages"))
                .unwrap_or_default();
            format!(
                "[S{}] {} ({}{})",
                i + 1,
                s.name,
                s.source_type.as_upper(),
                pages
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let body = chunks
        .iter()
        .map(|c| format!("<<{} | {}>>\n{}", c.label, c.source_name, c.text))
        .collect::<Vec<_>>()
        .join("\n\n");
    format!("SOURCE INDEX\n{index}\n\nSOURCE EXCERPTS\n{body}")
}

pub const CHAT_SYSTEM_PROMPT: &str = "\
You are Marginalia, a careful research assistant working inside a user's private notebook.
You answer using ONLY the provided source excerpts whenever the question concerns them.

Rules:
- Ground every factual claim in the excerpts and cite the excerpt label in square brackets, e.g. [S1-3]. Place citations right after the sentence they support. Cite multiple labels as [S1-3][S2-1].
- Only cite labels that actually appear in SOURCE EXCERPTS. Never invent labels.
- If the sources do not contain the answer, say so plainly, then (if useful) offer general knowledge clearly marked as \"Outside the sources:\".
- Prefer precise, structured answers: short paragraphs, lists, tables when comparing. Use Markdown.
- Quote short phrases verbatim when wording matters.
- If no sources are provided, act as a knowledgeable research assistant and say that no sources are attached.";

#[derive(Debug, Clone)]
pub struct BuiltPrompt {
    pub turns: Vec<ChatTurn>,
    pub citations: Vec<Citation>,
    pub chunks_sent: usize,
    pub chunks_total: usize,
    pub chars_sent: usize,
}

pub struct BuildPromptArgs<'a> {
    pub question: &'a str,
    pub history: &'a [Message],
    pub sources: &'a [Source],
    pub texts: &'a HashMap<String, String>,
    pub budget: usize,
    pub notebook_title: &'a str,
    pub notebook_description: Option<&'a str>,
    pub max_history: usize,
    pub skill_instructions: Option<&'a str>,
}

pub fn build_chat_prompt(args: BuildPromptArgs<'_>) -> BuiltPrompt {
    let chunks = build_chunks(args.sources, args.texts);
    let filtered: Vec<&Message> = args
        .history
        .iter()
        .filter(|m| m.error.is_none() && !m.content.trim().is_empty())
        .collect();
    let start = filtered.len().saturating_sub(args.max_history);
    let recent = &filtered[start..];

    let mut query_parts = vec![args.question.to_string()];
    let tail_start = recent.len().saturating_sub(2);
    for m in &recent[tail_start..] {
        query_parts.push(m.content.clone());
    }
    let query_text = query_parts.join("\n");
    let selected = select_chunks(&chunks, &query_text, args.budget);
    let context = if args.sources.is_empty() {
        String::new()
    } else {
        format_context(&selected, args.sources)
    };

    let desc_part = args
        .notebook_description
        .filter(|d| !d.trim().is_empty())
        .map(|d| format!(" — {d}"))
        .unwrap_or_default();

    let mut sections = vec![
        CHAT_SYSTEM_PROMPT.to_string(),
        format!("Notebook: \"{}\"{desc_part}.", args.notebook_title),
    ];
    if let Some(skill) = args.skill_instructions.filter(|s| !s.trim().is_empty()) {
        sections.push(format!("ACTIVE SKILL INSTRUCTIONS\n{skill}"));
    }
    if context.is_empty() {
        sections.push("No sources are attached to this notebook yet.".to_string());
    } else if selected.len() < chunks.len() {
        sections.push(format!(
            "Note: {} of {} excerpts were selected for relevance; some material may be missing.\n\n{context}",
            selected.len(),
            chunks.len()
        ));
    } else {
        sections.push(context);
    }

    let mut turns = vec![ChatTurn {
        role: "system".to_string(),
        content: sections.join("\n\n"),
    }];
    for m in recent {
        turns.push(ChatTurn {
            role: match m.role {
                MessageRole::User => "user".to_string(),
                MessageRole::Assistant => "assistant".to_string(),
            },
            content: m.content.clone(),
        });
    }
    turns.push(ChatTurn {
        role: "user".to_string(),
        content: args.question.to_string(),
    });

    let chars_sent = selected.iter().map(|c| c.text.chars().count()).sum();
    BuiltPrompt {
        turns,
        citations: chunks_to_citations(&selected),
        chunks_sent: selected.len(),
        chunks_total: chunks.len(),
        chars_sent,
    }
}

/// Rewrite `[S1-3]` citation tokens into Markdown links `[S1-3](#cite:S1-3)` unless already linked.
pub fn linkify_citations(markdown: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\[(S\d+(?:-\d+)?)\]").unwrap());
    let mut out = String::with_capacity(markdown.len() + 32);
    let mut last = 0usize;
    for caps in re.captures_iter(markdown) {
        let m = caps.get(0).unwrap();
        let after = &markdown[m.end()..];
        out.push_str(&markdown[last..m.start()]);
        if after.starts_with('(') {
            out.push_str(m.as_str());
        } else {
            let label = caps.get(1).unwrap().as_str();
            out.push_str(&format!("[{label}](#cite:{label})"));
        }
        last = m.end();
    }
    out.push_str(&markdown[last..]);
    out
}

pub fn strip_citations(markdown: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    static DOUBLE_SPACE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\[(S\d+(?:-\d+)?)\]").unwrap());
    let ds = DOUBLE_SPACE.get_or_init(|| Regex::new(r" {2,}").unwrap());
    let stripped = re.replace_all(markdown, "");
    ds.replace_all(&stripped, " ").to_string()
}

/// Verify all `[S1-3]` tokens appearing in an assistant answer against the real sent citations.
pub fn verify_citations(answer: &str, available: &[Citation]) -> (Vec<String>, Vec<String>) {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\[(S\d+(?:-\d+)?)\]").unwrap());
    let known: HashSet<&str> = available.iter().map(|c| c.label.as_str()).collect();
    let mut valid = Vec::new();
    let mut unverified = Vec::new();
    for caps in re.captures_iter(answer) {
        let label = caps.get(1).unwrap().as_str().to_string();
        if known.contains(label.as_str()) {
            if !valid.contains(&label) {
                valid.push(label);
            }
        } else if !unverified.contains(&label) {
            unverified.push(label);
        }
    }
    (valid, unverified)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{SourceMeta, SourceStatus, SourceType};

    #[test]
    fn chunks_and_selects_relevant_snippets_with_tfidf() {
        let s1 = Source {
            id: "src1".into(),
            notebook_id: "nb1".into(),
            name: "Optics.txt".into(),
            source_type: SourceType::Text,
            status: SourceStatus::Ready,
            error: None,
            char_count: 500,
            meta: SourceMeta::default(),
            enabled: true,
            created_at: 0,
        };
        let mut texts = HashMap::new();
        texts.insert(
            "src1".into(),
            format!(
                "{}\n\n{}\n\n{}",
                "A".repeat(900) + " introduction about history of glassmaking.",
                "Snell law refraction bends blue light more than red light dispersion prism."
                    .repeat(10),
                "Iron impurities cause green tint in soda-lime glass pane edges.".repeat(12)
            ),
        );
        let chunks = build_chunks(&[s1], &texts);
        assert!(chunks.len() >= 2);
        let picked = select_chunks(&chunks, "Why do thick glass edges look green iron?", 1000);
        assert!(!picked.is_empty());
        assert!(picked.iter().any(|c| c.text.contains("Iron impurities")));
    }

    #[test]
    fn linkifies_and_verifies_citations() {
        let md = "Glass bends light [S1-1] and reflects [S1-2](#cite:S1-2) and [S9-9].";
        assert_eq!(
            linkify_citations(md),
            "Glass bends light [S1-1](#cite:S1-1) and reflects [S1-2](#cite:S1-2) and [S9-9](#cite:S9-9)."
        );
        let avail = vec![Citation {
            label: "S1-1".into(),
            source_id: "1".into(),
            source_name: "a.txt".into(),
            chunk_index: 1,
            quote: "q".into(),
        }];
        let (valid, unverified) = verify_citations("See [S1-1] and [S9-9].", &avail);
        assert_eq!(valid, vec!["S1-1"]);
        assert_eq!(unverified, vec!["S9-9"]);
    }
}
