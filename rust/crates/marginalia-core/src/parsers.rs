//! Pure-Rust document extraction (zero JS / zero C libraries)
//! Supports plain text, Markdown, HTML, CSV, code files, and PDF content streams (`FlateDecode` via `flate2`).
//! Port of `src/lib/parsers/index.ts`.

use crate::types::{SourceMeta, SourceType};
use crate::utils::{normalize_text, truncate};
use flate2::read::ZlibDecoder;
use regex::Regex;
use std::io::Read;
use std::sync::OnceLock;
use thiserror::Error;

pub const MAX_FILE_BYTES: usize = 40 * 1024 * 1024;
pub const MAX_TEXT_CHARS: usize = 3_000_000;

#[derive(Debug, Clone, Error)]
pub enum ParseError {
    #[error("File exceeds the 40 MB limit.")]
    TooLarge,
    #[error("Unsupported file type.")]
    UnsupportedType,
    #[error("This PDF is password-protected and cannot be read.")]
    EncryptedPdf,
    #[error("No readable text could be extracted from this document.")]
    EmptyContent,
    #[error("Could not decode file: {0}")]
    Decode(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedDocument {
    pub text: String,
    pub meta: SourceMeta,
    pub title: Option<String>,
    pub source_type: SourceType,
}

pub fn detect_type(filename: &str, mime: Option<&str>) -> Option<SourceType> {
    static TEXT_EXT: OnceLock<Regex> = OnceLock::new();
    let re = TEXT_EXT.get_or_init(|| {
        Regex::new(r"(?i)\.(txt|csv|json|log|xml|html?|rst|tex|yml|yaml|ini|js|ts|tsx|py|java|c|cpp|rb|go|rs)$")
            .unwrap()
    });
    let lower = filename.to_ascii_lowercase();
    let m = mime.unwrap_or("").to_ascii_lowercase();
    if m == "application/pdf" || lower.ends_with(".pdf") {
        Some(SourceType::Pdf)
    } else if lower.ends_with(".md") || lower.ends_with(".markdown") || m == "text/markdown" {
        Some(SourceType::Md)
    } else if m.starts_with("text/") || re.is_match(&lower) {
        Some(SourceType::Txt)
    } else {
        None
    }
}

pub fn parse_html(html: &str) -> (String, Option<String>) {
    static TITLE_RE: OnceLock<Regex> = OnceLock::new();
    static SCRIPT_STYLE_RE: OnceLock<Regex> = OnceLock::new();
    static BLOCK_RE: OnceLock<Regex> = OnceLock::new();
    static TAG_RE: OnceLock<Regex> = OnceLock::new();

    let title_re = TITLE_RE.get_or_init(|| Regex::new(r"(?is)<title[^>]*>(.*?)</title>").unwrap());
    let script_re = SCRIPT_STYLE_RE.get_or_init(|| {
        Regex::new(
            r"(?is)<script[^>]*>.*?</script>|<style[^>]*>.*?</style>|<noscript[^>]*>.*?</noscript>",
        )
        .unwrap()
    });
    let block_re = BLOCK_RE.get_or_init(|| {
        Regex::new(r"(?i)</?(p|div|br|li|h[1-6]|tr|section|article)[^>]*>").unwrap()
    });
    let tag_re = TAG_RE.get_or_init(|| Regex::new(r"<[^>]+>").unwrap());

    let title = title_re
        .captures(html)
        .and_then(|c| c.get(1))
        .map(|m| decode_html_entities(&normalize_text(m.as_str())));

    let cleaned = script_re.replace_all(html, " ");
    let spaced = block_re.replace_all(&cleaned, "\n");
    let stripped = tag_re.replace_all(&spaced, "");
    let decoded = decode_html_entities(&stripped);
    (normalize_text(&decoded), title.filter(|t| !t.is_empty()))
}

fn decode_html_entities(s: &str) -> String {
    s.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

/// Extract plain text from raw PDF bytes using pure-Rust stream scanning + zlib decompression (`flate2`).
pub fn parse_pdf_bytes(bytes: &[u8]) -> Result<(String, u32), ParseError> {
    let latin = String::from_utf8_lossy(bytes);
    if latin.contains("/Encrypt") {
        return Err(ParseError::EncryptedPdf);
    }
    static PAGE_RE: OnceLock<Regex> = OnceLock::new();
    let page_re = PAGE_RE.get_or_init(|| Regex::new(r"/Type\s*/Page\b").unwrap());
    let page_count = page_re.find_iter(&latin).count().max(1) as u32;

    let mut extracted = Vec::new();
    // Extract literal strings from both raw streams and zlib-compressed FlateDecode streams.
    let stream_marker = b"stream";
    let end_marker = b"endstream";
    let mut cursor = 0usize;
    while let Some(rel) = find_bytes(&bytes[cursor..], stream_marker) {
        let mut start = cursor + rel + stream_marker.len();
        if start < bytes.len() && bytes[start] == b'\r' {
            start += 1;
        }
        if start < bytes.len() && bytes[start] == b'\n' {
            start += 1;
        }
        let Some(end_rel) = find_bytes(&bytes[start..], end_marker) else {
            break;
        };
        let stream_data = bytes[start..start + end_rel].trim_ascii_end();
        cursor = start + end_rel + end_marker.len();

        let mut decompressed = String::new();
        let mut decoder = ZlibDecoder::new(stream_data);
        if decoder.read_to_string(&mut decompressed).is_ok() {
            collect_pdf_text_ops(&decompressed, &mut extracted);
        } else {
            let raw_text = String::from_utf8_lossy(stream_data);
            collect_pdf_text_ops(&raw_text, &mut extracted);
        }
    }

    if extracted.is_empty() {
        collect_pdf_text_ops(&latin, &mut extracted);
    }
    let joined = normalize_text(&extracted.join("\n"));
    if joined.is_empty() {
        return Err(ParseError::EmptyContent);
    }
    Ok((joined, page_count))
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn collect_pdf_text_ops(stream: &str, out: &mut Vec<String>) {
    static TJ_RE: OnceLock<Regex> = OnceLock::new();
    let tj_re = TJ_RE.get_or_init(|| Regex::new(r"\(([^()\\]*(?:\\.[^()\\]*)*)\)\s*Tj").unwrap());
    static TJ_ARR_RE: OnceLock<Regex> = OnceLock::new();
    let tj_arr_re = TJ_ARR_RE.get_or_init(|| Regex::new(r"\[(.*?)\]\s*TJ").unwrap());
    static LIT_RE: OnceLock<Regex> = OnceLock::new();
    let lit_re = LIT_RE.get_or_init(|| Regex::new(r"\(([^()\\]*(?:\\.[^()\\]*)*)\)").unwrap());

    for caps in tj_re.captures_iter(stream) {
        let piece = unescape_pdf_literal(caps.get(1).unwrap().as_str());
        if !piece.trim().is_empty() {
            out.push(piece);
        }
    }
    for caps in tj_arr_re.captures_iter(stream) {
        let arr = caps.get(1).unwrap().as_str();
        let line: String = lit_re
            .captures_iter(arr)
            .map(|c| unescape_pdf_literal(c.get(1).unwrap().as_str()))
            .collect();
        if !line.trim().is_empty() {
            out.push(line);
        }
    }
}

fn unescape_pdf_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => break,
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn parse_document_bytes(
    filename: &str,
    mime: Option<&str>,
    bytes: &[u8],
) -> Result<ParsedDocument, ParseError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(ParseError::TooLarge);
    }
    let source_type = detect_type(filename, mime).ok_or(ParseError::UnsupportedType)?;
    let (raw_text, pages, title) = match source_type {
        SourceType::Pdf => {
            let (t, p) = parse_pdf_bytes(bytes)?;
            (t, Some(p), None)
        }
        SourceType::Md | SourceType::Txt | SourceType::Text | SourceType::Url => {
            let content = String::from_utf8_lossy(bytes);
            if filename.to_ascii_lowercase().ends_with(".html")
                || filename.to_ascii_lowercase().ends_with(".htm")
                || mime == Some("text/html")
            {
                let (t, ttl) = parse_html(&content);
                (t, None, ttl)
            } else {
                (normalize_text(&content), None, None)
            }
        }
    };
    if raw_text.trim().is_empty() {
        return Err(ParseError::EmptyContent);
    }
    let text = if raw_text.chars().count() > MAX_TEXT_CHARS {
        truncate(&raw_text, MAX_TEXT_CHARS)
    } else {
        raw_text
    };
    Ok(ParsedDocument {
        text,
        meta: SourceMeta {
            pages,
            url: None,
            mime: mime.map(str::to_string),
            size_bytes: Some(bytes.len() as u64),
        },
        title,
        source_type,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_supported_extensions() {
        assert_eq!(detect_type("notes.md", None), Some(SourceType::Md));
        assert_eq!(detect_type("paper.PDF", None), Some(SourceType::Pdf));
        assert_eq!(detect_type("main.rs", None), Some(SourceType::Txt));
        assert_eq!(
            detect_type("archive.bin", Some("application/octet-stream")),
            None
        );
    }

    #[test]
    fn strips_html_scripts_and_entities() {
        let html = "<html><head><title>Optics &amp; Glass</title><script>alert(1)</script></head><body><h1>Hello</h1><p>World&nbsp;!</p></body></html>";
        let (text, title) = parse_html(html);
        assert_eq!(title.as_deref(), Some("Optics & Glass"));
        assert!(!text.contains("alert"));
        assert!(text.contains("Hello") && text.contains("World !"));
    }

    #[test]
    fn extracts_uncompressed_pdf_text_and_detects_encryption() {
        let pdf = b"%PDF-1.4\n1 0 obj << /Type /Page >> endobj\nstream\nBT (Hello Marginalia) Tj [(Snell ) (Law)] TJ ET\nendstream\n%%EOF";
        let (txt, pages) = parse_pdf_bytes(pdf).unwrap();
        assert_eq!(pages, 1);
        assert!(txt.contains("Hello Marginalia"));
        assert!(txt.contains("Snell Law"));

        let enc = b"%PDF-1.4 /Encrypt << >>";
        assert!(matches!(
            parse_pdf_bytes(enc),
            Err(ParseError::EncryptedPdf)
        ));
    }
}
