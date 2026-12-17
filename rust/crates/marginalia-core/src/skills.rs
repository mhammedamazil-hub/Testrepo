//! Built-in tutoring skills and GitHub `SKILL.md` parser
//! (pure Rust port of `store.ts` BUILT_IN_SKILLS and `src/lib/skills-github.ts`).

use crate::types::Skill;
use crate::utils::{sanitize_skill_name, uid};

pub fn built_in_skills() -> Vec<Skill> {
    vec![
        Skill {
            id: "sk_explain".into(),
            name: "explain".into(),
            description: "Patient tutor: intuition first, then precision.".into(),
            instructions: "Explain like an excellent tutor. Start with the intuition and a concrete analogy, then give the precise definition from the sources, then one worked example. End with a single check-your-understanding question.".into(),
            built_in: true,
            source: None,
        },
        Skill {
            id: "sk_socratic".into(),
            name: "socratic".into(),
            description: "Guide me with questions instead of answers.".into(),
            instructions: "Do not give the final answer directly. Guide the user Socratically with one or two focused questions at a time, building on what the sources say. Give hints that point to specific excerpts.".into(),
            built_in: true,
            source: None,
        },
        Skill {
            id: "sk_exam".into(),
            name: "exam".into(),
            description: "Exam-style questions with a marking scheme.".into(),
            instructions: "Act as an examiner. Produce exam-style questions (mix of short answer and long answer) strictly from the sources, each with marks, a model answer and a marking scheme.".into(),
            built_in: true,
            source: None,
        },
        Skill {
            id: "sk_critic".into(),
            name: "critic".into(),
            description: "Challenge assumptions and evidence.".into(),
            instructions: "Critically evaluate the sources: identify assumptions, weak or missing evidence, alternative interpretations and counterarguments. Be fair and specific, citing excerpts.".into(),
            built_in: true,
            source: None,
        },
        Skill {
            id: "sk_eli5".into(),
            name: "eli5".into(),
            description: "Explain like I'm five.".into(),
            instructions: "Explain as if to a curious 10-year-old: very simple words, short sentences, vivid everyday comparisons. Stay faithful to the sources.".into(),
            built_in: true,
            source: None,
        },
        Skill {
            id: "sk_cheatsheet".into(),
            name: "cheatsheet".into(),
            description: "One-page cheat sheet with tables.".into(),
            instructions: "Compress the relevant material into a dense one-page cheat sheet: key definitions table, formulas/rules, common mistakes, and a 5-line summary. Use Markdown tables.".into(),
            built_in: true,
            source: None,
        },
    ]
}

/// Detect a leading `/skillname rest` slash command inside chat input.
pub fn parse_skill_command(input: &str) -> Option<(String, String)> {
    let trimmed = input.trim_start();
    if !trimmed.starts_with('/') {
        return None;
    }
    let rest = &trimmed[1..];
    let (name, body) = match rest.find(char::is_whitespace) {
        Some(idx) => (&rest[..idx], rest[idx..].trim()),
        None => (rest, ""),
    };
    let clean = sanitize_skill_name(name);
    if clean.is_empty() {
        return None;
    }
    Some((clean, body.to_string()))
}

/// Convert a GitHub blob URL into its `raw.githubusercontent.com` URL.
pub fn github_blob_to_raw(input_url: &str) -> Option<String> {
    let parsed = url::Url::parse(input_url.trim()).ok()?;
    let host = parsed.host_str()?;
    if host == "raw.githubusercontent.com" {
        return Some(parsed.to_string());
    }
    if host != "github.com" {
        return None;
    }
    let parts: Vec<&str> = parsed.path_segments()?.collect();
    if parts.len() >= 5 && (parts[2] == "blob" || parts[2] == "raw") {
        let owner = parts[0];
        let repo = parts[1];
        let branch = parts[3];
        let file_path = parts[4..].join("/");
        return Some(format!(
            "https://raw.githubusercontent.com/{owner}/{repo}/{branch}/{file_path}"
        ));
    }
    None
}

/// Parse a `SKILL.md` file with optional YAML frontmatter (`name`, `description`).
pub fn parse_skill_md(raw: &str, source_url: Option<&str>) -> Result<Skill, String> {
    let text = raw.replace("\r\n", "\n");
    let mut name = String::new();
    let mut description = String::new();
    let mut body = text.trim();

    if let Some(after_open) = text.strip_prefix("---\n") {
        if let Some(end_idx) = after_open.find("\n---") {
            let frontmatter = &after_open[..end_idx];
            for line in frontmatter.lines() {
                if let Some((k, v)) = line.split_once(':') {
                    let key = k.trim().to_ascii_lowercase();
                    let val = v.trim().trim_matches('"').trim_matches('\'');
                    match key.as_str() {
                        "name" => name = sanitize_skill_name(val),
                        "description" => description = val.to_string(),
                        _ => {}
                    }
                }
            }
            body = after_open[end_idx + 4..].trim();
        }
    }

    if name.is_empty() {
        name = source_url
            .and_then(|u| u.split('/').next_back())
            .map(|f| f.trim_end_matches(".md"))
            .map(sanitize_skill_name)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "custom-skill".to_string());
    }
    if description.is_empty() {
        description = body
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("Imported skill")
            .trim_start_matches('#')
            .trim()
            .chars()
            .take(120)
            .collect();
    }
    if body.is_empty() {
        return Err("SKILL.md contains no instructions.".to_string());
    }

    Ok(Skill {
        id: uid("sk"),
        name,
        description,
        instructions: body.to_string(),
        built_in: false,
        source: source_url.map(str::to_string),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_slash_command_and_skill_md() {
        assert_eq!(
            parse_skill_command("/socratic explain Snell's law"),
            Some(("socratic".into(), "explain Snell's law".into()))
        );
        assert_eq!(parse_skill_command("regular question"), None);

        let raw =
            "---\nname: Flash Coach\ndescription: Rapid recall drills\n---\nAsk 5 crisp questions.";
        let sk = parse_skill_md(raw, Some("https://github.com/u/r/blob/main/SKILL.md")).unwrap();
        assert_eq!(sk.name, "flash-coach");
        assert_eq!(sk.description, "Rapid recall drills");
        assert_eq!(sk.instructions, "Ask 5 crisp questions.");

        assert_eq!(
            github_blob_to_raw("https://github.com/u/r/blob/main/skills/coach.md").as_deref(),
            Some("https://raw.githubusercontent.com/u/r/main/skills/coach.md")
        );
    }
}
