//! Small shared helpers — pure Rust port of `src/lib/utils.ts`.
//! UTF-8 safe string slicing and JSON extraction matching the original TS behavior.

use chrono::{DateTime, Utc};
use regex::Regex;
use serde::de::DeserializeOwned;
use std::sync::OnceLock;
use uuid::Uuid;

pub fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

pub fn uid(prefix: &str) -> String {
    let raw = Uuid::new_v4().to_string();
    if prefix.is_empty() {
        raw
    } else {
        format!("{prefix}_{raw}")
    }
}

pub fn format_bytes(n: u64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1024 * 1024 {
        format!("{:.1} KB", n as f64 / 1024.0)
    } else {
        format!("{:.1} MB", n as f64 / 1024.0 / 1024.0)
    }
}

pub fn format_chars(n: usize) -> String {
    if n < 1000 {
        format!("{n} chars")
    } else if n < 1_000_000 {
        if n < 10_000 {
            format!("{:.1}k chars", n as f64 / 1000.0)
        } else {
            format!("{:.0}k chars", n as f64 / 1000.0)
        }
    } else {
        format!("{:.2}M chars", n as f64 / 1_000_000.0)
    }
}

pub fn relative_time(ts_ms: i64, now_ts_ms: i64) -> String {
    let diff = now_ts_ms - ts_ms;
    let m = (diff as f64 / 60_000.0).round() as i64;
    if m < 1 {
        return "just now".to_string();
    }
    if m < 60 {
        return format!("{m}m ago");
    }
    let h = (m as f64 / 60.0).round() as i64;
    if h < 24 {
        return format!("{h}h ago");
    }
    let d = (h as f64 / 24.0).round() as i64;
    if d < 30 {
        return format!("{d}d ago");
    }
    DateTime::from_timestamp_millis(ts_ms)
        .map(|dt| dt.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "earlier".to_string())
}

/// Normalize extracted document text: convert line endings, collapse horizontal spaces,
/// trim every line, and collapse runs of 3+ newlines into 2.
pub fn normalize_text(raw: &str) -> String {
    static SPACES_RE: OnceLock<Regex> = OnceLock::new();
    static BLANKS_RE: OnceLock<Regex> = OnceLock::new();
    let spaces = SPACES_RE.get_or_init(|| Regex::new(r"[ \t\u{00a0}]+").unwrap());
    let blanks = BLANKS_RE.get_or_init(|| Regex::new(r"\n{3,}").unwrap());

    let lf = raw.replace("\r\n", "\n").replace('\r', "\n");
    let collapsed = spaces.replace_all(&lf, " ");
    let trimmed_lines: String = collapsed
        .split('\n')
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n");
    blanks
        .replace_all(&trimmed_lines, "\n\n")
        .trim()
        .to_string()
}

/// UTF-8 safe truncation measured in Unicode scalar values (chars).
pub fn truncate(s: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out = out.trim_end().to_string();
    out.push('…');
    out
}

/// Sanitize a skill name for `/command` invocation (lowercase, alphanumeric + `-` / `_`).
pub fn sanitize_skill_name(name: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"[^\w-]+").unwrap());
    let lowered = name.to_lowercase();
    let replaced = re.replace_all(&lowered, "-");
    replaced.trim_matches('-').to_string()
}

/// Extract the first valid JSON object or array from an LLM response that may include prose or markdown fences.
pub fn extract_json<T: DeserializeOwned>(text: &str) -> Option<T> {
    static FENCED_RE: OnceLock<Regex> = OnceLock::new();
    let fenced_re =
        FENCED_RE.get_or_init(|| Regex::new(r"(?is)```(?:json)?\s*([\s\S]*?)```").unwrap());

    let mut candidates: Vec<&str> = Vec::with_capacity(2);
    if let Some(caps) = fenced_re.captures(text) {
        if let Some(m) = caps.get(1) {
            candidates.push(m.as_str());
        }
    }
    candidates.push(text);

    for candidate in candidates {
        let obj_start = candidate.find('{');
        let arr_start = candidate.find('[');
        let start = match (obj_start, arr_start) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => continue,
        };
        let obj_end = candidate.rfind('}');
        let arr_end = candidate.rfind(']');
        let end = match (obj_end, arr_end) {
            (Some(a), Some(b)) => a.max(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => continue,
        };
        if end <= start {
            continue;
        }
        let slice = &candidate[start..=end];
        if let Ok(parsed) = serde_json::from_str::<T>(slice) {
            return Some(parsed);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes_and_chars() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(2 * 1024 * 1024), "2.0 MB");
        assert_eq!(format_chars(950), "950 chars");
        assert_eq!(format_chars(4200), "4.2k chars");
        assert_eq!(format_chars(24000), "24k chars");
        assert_eq!(format_chars(1_500_000), "1.50M chars");
    }

    #[test]
    fn normalizes_whitespace_and_newlines() {
        let raw = "  Hello\u{00a0}\tworld\r\n\r\n\r\n\r\nSecond   line  \r";
        assert_eq!(normalize_text(raw), "Hello world\n\nSecond line");
    }

    #[test]
    fn truncates_unicode_safely() {
        assert_eq!(truncate("Héllo 🌍 world", 8), "Héllo 🌍…");
        assert_eq!(truncate("short", 10), "short");
        assert_eq!(truncate("日本語テスト文字列", 5), "日本語テ…");
    }

    #[test]
    fn extracts_fenced_and_raw_json() {
        #[derive(serde::Deserialize, Debug, PartialEq)]
        struct Item {
            ok: bool,
        }
        let fenced = "Here is the answer:\n```json\n{\"ok\": true}\n```\nDone.";
        assert_eq!(extract_json::<Item>(fenced), Some(Item { ok: true }));
        let raw = "Sure: {\"ok\": false} thanks!";
        assert_eq!(extract_json::<Item>(raw), Some(Item { ok: false }));
    }

    #[test]
    fn sanitizes_skill_names() {
        assert_eq!(
            sanitize_skill_name("  My Study / Helper! "),
            "my-study-helper"
        );
    }

    #[test]
    fn relative_time_buckets() {
        let base = 1_700_000_000_000;
        assert_eq!(relative_time(base - 10_000, base), "just now");
        assert_eq!(relative_time(base - 5 * 60_000, base), "5m ago");
        assert_eq!(relative_time(base - 3 * 3_600_000, base), "3h ago");
        assert_eq!(relative_time(base - 4 * 86_400_000, base), "4d ago");
    }
}
