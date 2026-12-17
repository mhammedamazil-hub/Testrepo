//! Multi-provider AI REST & SSE adapters (pure Rust port of `src/lib/ai/{types,gemini,openai-compatible,registry}.ts`).
//! Uses `reqwest` with `rustls-tls` so zero OpenSSL C dependencies are needed on Android, iOS, Linux, or Windows.

use crate::types::ProviderConfig;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::OnceLock;
use thiserror::Error;

pub const GEMINI_BASE: &str = "https://generativelanguage.googleapis.com/v1beta";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiErrorKind {
    NotConfigured,
    Auth,
    RateLimit,
    Model,
    Network,
    Blocked,
    Truncated,
    Malformed,
    Unknown,
}

#[derive(Debug, Clone, Error, Serialize, Deserialize)]
#[error("{message}")]
pub struct AiError {
    pub kind: AiErrorKind,
    pub message: String,
    pub status: Option<u16>,
}

impl AiError {
    pub fn new(kind: AiErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            status: None,
        }
    }

    pub fn with_status(kind: AiErrorKind, status: u16, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            status: Some(status),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FinishReason {
    Stop,
    MaxTokens,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatTurn {
    pub role: String, // "system" | "user" | "assistant"
    pub content: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    Text(String),
    Done(FinishReason),
}

#[derive(Debug, Clone, Default)]
pub struct StreamOptions {
    pub temperature: Option<f32>,
    pub max_output_tokens: Option<u32>,
    pub json: bool,
    pub json_schema: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct ProviderPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub docs_url: &'static str,
    pub base_url: &'static str,
    pub default_model: &'static str,
    pub suggested_models: &'static [&'static str],
    pub requires_key: bool,
    pub supports_base_url: bool,
    pub key_placeholder: &'static str,
    pub supports_json_mode: bool,
}

pub const PROVIDER_PRESETS: &[ProviderPreset] = &[
    ProviderPreset {
        id: "gemini",
        name: "Google Gemini",
        description: "Connect directly to Google with your own AI Studio key.",
        docs_url: "https://ai.google.dev/gemini-api/docs/api-key",
        base_url: GEMINI_BASE,
        default_model: "gemini-2.5-flash",
        suggested_models: &[
            "gemini-2.5-flash",
            "gemini-2.5-pro",
            "gemini-2.5-flash-lite",
        ],
        requires_key: true,
        supports_base_url: false,
        key_placeholder: "AIza…",
        supports_json_mode: true,
    },
    ProviderPreset {
        id: "openai",
        name: "OpenAI",
        description: "GPT models through the OpenAI platform API.",
        docs_url: "https://platform.openai.com/api-keys",
        base_url: "https://api.openai.com/v1",
        default_model: "gpt-4o-mini",
        suggested_models: &["gpt-4o-mini", "gpt-4o", "gpt-4.1-mini"],
        requires_key: true,
        supports_base_url: true,
        key_placeholder: "sk-…",
        supports_json_mode: true,
    },
    ProviderPreset {
        id: "groq",
        name: "Groq",
        description: "Fast open-weight models (Llama, Gemma…) with a free tier.",
        docs_url: "https://console.groq.com/keys",
        base_url: "https://api.groq.com/openai/v1",
        default_model: "llama-3.3-70b-versatile",
        suggested_models: &["llama-3.3-70b-versatile", "llama-3.1-8b-instant"],
        requires_key: true,
        supports_base_url: true,
        key_placeholder: "gsk_…",
        supports_json_mode: true,
    },
    ProviderPreset {
        id: "openrouter",
        name: "OpenRouter",
        description: "One key for many hosted models.",
        docs_url: "https://openrouter.ai/keys",
        base_url: "https://openrouter.ai/api/v1",
        default_model: "google/gemini-2.5-flash",
        suggested_models: &[
            "google/gemini-2.5-flash",
            "openai/gpt-4o-mini",
            "anthropic/claude-3.5-sonnet",
        ],
        requires_key: true,
        supports_base_url: true,
        key_placeholder: "sk-or-…",
        supports_json_mode: true,
    },
    ProviderPreset {
        id: "ollama",
        name: "Ollama / local server",
        description: "Any OpenAI-compatible server on your machine (Ollama, LM Studio, vLLM).",
        docs_url: "https://github.com/ollama/ollama/blob/main/docs/openai.md",
        base_url: "http://localhost:11434/v1",
        default_model: "llama3.2",
        suggested_models: &["llama3.2", "qwen2.5", "mistral"],
        requires_key: false,
        supports_base_url: true,
        key_placeholder: "optional",
        supports_json_mode: false,
    },
];

pub fn get_preset(id: &str) -> Option<&'static ProviderPreset> {
    PROVIDER_PRESETS.iter().find(|p| p.id == id)
}

pub fn validate_config(config: &ProviderConfig) -> Result<&'static ProviderPreset, AiError> {
    let preset = get_preset(&config.provider_id).ok_or_else(|| {
        AiError::new(
            AiErrorKind::NotConfigured,
            format!(
                "Unknown provider \"{}\". Re-save your settings.",
                config.provider_id
            ),
        )
    })?;
    if preset.requires_key && config.api_key.trim().is_empty() {
        return Err(AiError::new(
            AiErrorKind::NotConfigured,
            "Your API key is missing. Open Settings.",
        ));
    }
    if config.model.trim().is_empty() {
        return Err(AiError::new(
            AiErrorKind::NotConfigured,
            "No model selected. Open Settings.",
        ));
    }
    Ok(preset)
}

pub fn classify_http_error(status: u16, detail: &str) -> AiError {
    let clean = detail.trim();
    match status {
        401 | 403 => AiError::with_status(
            AiErrorKind::Auth,
            status,
            if clean.is_empty() {
                "Invalid or unauthorized API key.".to_string()
            } else {
                clean.to_string()
            },
        ),
        404 => AiError::with_status(
            AiErrorKind::Model,
            status,
            if clean.is_empty() {
                "Model or endpoint not found.".to_string()
            } else {
                clean.to_string()
            },
        ),
        429 => AiError::with_status(
            AiErrorKind::RateLimit,
            status,
            if clean.is_empty() {
                "Rate limit reached. Wait a moment and retry.".to_string()
            } else {
                clean.to_string()
            },
        ),
        400 => AiError::with_status(AiErrorKind::Model, status, clean),
        _ => AiError::with_status(
            AiErrorKind::Unknown,
            status,
            if clean.is_empty() {
                format!("Provider returned HTTP {status}.")
            } else {
                clean.to_string()
            },
        ),
    }
}

pub fn error_guidance(kind: AiErrorKind) -> &'static str {
    match kind {
        AiErrorKind::NotConfigured => {
            "Open Settings → AI provider to add a key and select a model."
        }
        AiErrorKind::Auth => {
            "Check that your API key is copied completely and has access to this model."
        }
        AiErrorKind::RateLimit => {
            "The provider is rate-limiting requests. Retry shortly or switch models."
        }
        AiErrorKind::Model => "Verify the model identifier in Settings.",
        AiErrorKind::Network => "Check your internet connection or local server URL.",
        AiErrorKind::Blocked => "The safety filter stopped this reply. Try narrowing your prompt.",
        AiErrorKind::Truncated => "The model hit its output token limit. Try a smaller request.",
        AiErrorKind::Malformed => {
            "The provider returned unexpected or incomplete data. Please retry."
        }
        AiErrorKind::Unknown => "Retry the request or test the connection in Settings.",
    }
}

pub fn build_gemini_endpoint(model: &str, method: &str) -> Result<String, AiError> {
    static MODEL_RE: OnceLock<Regex> = OnceLock::new();
    let re = MODEL_RE.get_or_init(|| Regex::new(r"^[\w.-]+$").unwrap());
    let clean = model.trim().trim_start_matches("models/");
    if !re.is_match(clean) {
        return Err(AiError::new(
            AiErrorKind::Model,
            "Enter a Gemini model ID, such as gemini-2.5-flash.",
        ));
    }
    Ok(format!("{GEMINI_BASE}/models/{clean}:{method}"))
}

pub fn build_gemini_body(
    config: &ProviderConfig,
    turns: &[ChatTurn],
    opts: &StreamOptions,
) -> Value {
    let system_text = turns
        .iter()
        .filter(|t| t.role == "system")
        .map(|t| t.content.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    let contents: Vec<Value> = turns
        .iter()
        .filter(|t| t.role != "system")
        .map(|t| {
            json!({
                "role": if t.role == "assistant" { "model" } else { "user" },
                "parts": [{ "text": t.content }]
            })
        })
        .collect();

    let mut gen = serde_json::Map::new();
    gen.insert("temperature".into(), json!(opts.temperature.unwrap_or(0.4)));
    gen.insert(
        "maxOutputTokens".into(),
        json!(opts.max_output_tokens.unwrap_or(8192)),
    );
    if opts.json {
        gen.insert("responseMimeType".into(), json!("application/json"));
        if let Some(schema) = &opts.json_schema {
            gen.insert("responseJsonSchema".into(), schema.clone());
        }
    }
    let clean_model = config.model.trim().trim_start_matches("models/");
    if clean_model == "gemini-2.5-flash" || clean_model == "gemini-2.5-flash-lite" {
        gen.insert("thinkingConfig".into(), json!({ "thinkingBudget": 0 }));
    }

    let mut root = serde_json::Map::new();
    if !system_text.is_empty() {
        root.insert(
            "systemInstruction".into(),
            json!({ "parts": [{ "text": system_text }] }),
        );
    }
    root.insert("contents".into(), Value::Array(contents));
    root.insert("generationConfig".into(), Value::Object(gen));
    Value::Object(root)
}

pub fn check_gemini_response(json: &Value) -> Result<FinishReason, AiError> {
    if let Some(err) = json.get("error") {
        let code = err.get("code").and_then(Value::as_u64).unwrap_or(500) as u16;
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Gemini request failed.");
        return Err(classify_http_error(code, msg));
    }
    if let Some(reason) = json
        .get("promptFeedback")
        .and_then(|pf| pf.get("blockReason"))
        .and_then(Value::as_str)
    {
        return Err(AiError::new(
            AiErrorKind::Blocked,
            format!("Gemini blocked this request ({reason}). Try a narrower question."),
        ));
    }
    let reason = json
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|c| c.get("finishReason"))
        .and_then(Value::as_str);
    match reason {
        None | Some("STOP") => Ok(FinishReason::Stop),
        Some("MAX_TOKENS") => Ok(FinishReason::MaxTokens),
        Some("RECITATION") => Err(AiError::new(
            AiErrorKind::Blocked,
            "Gemini stopped to avoid reproducing a long passage. Ask for a summary instead.",
        )),
        Some(r @ ("SAFETY" | "BLOCKLIST" | "PROHIBITED_CONTENT" | "SPII" | "IMAGE_SAFETY")) => {
            Err(AiError::new(
                AiErrorKind::Blocked,
                format!("Gemini's content filter stopped the answer ({r})."),
            ))
        }
        Some(other) => Err(AiError::new(
            AiErrorKind::Unknown,
            format!("Gemini stopped unexpectedly ({other}). Try again or select another model."),
        )),
    }
}

pub fn extract_gemini_text(json: &Value) -> String {
    json.get("candidates")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(|c| c.get("content"))
        .and_then(|ct| ct.get("parts"))
        .and_then(Value::as_array)
        .map(|parts| {
            parts
                .iter()
                .filter(|p| !p.get("thought").and_then(Value::as_bool).unwrap_or(false))
                .filter_map(|p| p.get("text").and_then(Value::as_str))
                .collect::<String>()
        })
        .unwrap_or_default()
}

pub fn build_openai_body(
    config: &ProviderConfig,
    turns: &[ChatTurn],
    opts: &StreamOptions,
    stream: bool,
) -> Value {
    let mut obj = serde_json::Map::new();
    obj.insert("model".into(), json!(config.model.trim()));
    obj.insert(
        "messages".into(),
        Value::Array(
            turns
                .iter()
                .map(|t| json!({ "role": t.role, "content": t.content }))
                .collect(),
        ),
    );
    obj.insert("temperature".into(), json!(opts.temperature.unwrap_or(0.4)));
    obj.insert("stream".into(), json!(stream));
    if let Some(max) = opts.max_output_tokens {
        obj.insert("max_tokens".into(), json!(max));
    }
    if opts.json {
        if let Some(preset) = get_preset(&config.provider_id) {
            if preset.supports_json_mode {
                obj.insert("response_format".into(), json!({ "type": "json_object" }));
            }
        }
    }
    Value::Object(obj)
}

/// WHATWG-compatible SSE line framer: appends incoming bytes/text to `buffer`,
/// returns every complete event payload (`data: ...` lines joined by `\n`).
pub fn drain_sse_events(buffer: &mut String, chunk: &str) -> Vec<String> {
    buffer.push_str(chunk);
    let normalized = buffer.replace("\r\n", "\n").replace('\r', "\n");
    *buffer = normalized;

    let mut events = Vec::new();
    while let Some(sep) = buffer.find("\n\n") {
        let block = buffer[..sep].to_string();
        buffer.drain(..sep + 2);
        let mut data_lines = Vec::new();
        for line in block.lines() {
            if let Some(rest) = line.strip_prefix("data:") {
                let val = rest.strip_prefix(' ').unwrap_or(rest);
                data_lines.push(val);
            }
        }
        if !data_lines.is_empty() {
            events.push(data_lines.join("\n"));
        }
    }
    events
}

#[cfg(all(feature = "http", not(target_arch = "wasm32")))]
pub mod client {
    use super::*;
    use futures_util::StreamExt;

    pub async fn generate(
        config: &ProviderConfig,
        turns: &[ChatTurn],
        opts: &StreamOptions,
    ) -> Result<String, AiError> {
        let preset = validate_config(config)?;
        let http = reqwest::Client::new();
        if config.provider_id == "gemini" {
            let url = build_gemini_endpoint(&config.model, "generateContent")?;
            let mut res = http
                .post(&url)
                .header("x-goog-api-key", config.api_key.trim())
                .json(&build_gemini_body(config, turns, opts))
                .send()
                .await
                .map_err(|e| AiError::new(AiErrorKind::Network, e.to_string()))?;

            if !res.status().is_success() {
                let status = res.status().as_u16();
                let body = res.text().await.unwrap_or_default();
                let err = classify_http_error(status, &body);
                if opts.json_schema.is_some()
                    && status == 400
                    && err.message.to_ascii_lowercase().contains("schema")
                {
                    let mut fallback = opts.clone();
                    fallback.json_schema = None;
                    res = http
                        .post(&url)
                        .header("x-goog-api-key", config.api_key.trim())
                        .json(&build_gemini_body(config, turns, &fallback))
                        .send()
                        .await
                        .map_err(|e| AiError::new(AiErrorKind::Network, e.to_string()))?;
                    if !res.status().is_success() {
                        let s2 = res.status().as_u16();
                        let b2 = res.text().await.unwrap_or_default();
                        return Err(classify_http_error(s2, &b2));
                    }
                } else {
                    return Err(err);
                }
            }
            let val: Value = res
                .json()
                .await
                .map_err(|_| AiError::new(AiErrorKind::Malformed, "Invalid JSON from Gemini."))?;
            let reason = check_gemini_response(&val)?;
            if reason == FinishReason::MaxTokens {
                return Err(AiError::new(
                    AiErrorKind::Truncated,
                    "Gemini reached its output limit before completing the response.",
                ));
            }
            let text = extract_gemini_text(&val);
            if text.trim().is_empty() {
                return Err(AiError::new(
                    AiErrorKind::Malformed,
                    "Gemini responded without answer text.",
                ));
            }
            Ok(text)
        } else {
            let base = config
                .base_url
                .as_deref()
                .filter(|b| !b.trim().is_empty())
                .unwrap_or(preset.base_url)
                .trim_end_matches('/');
            let url = format!("{base}/chat/completions");
            let mut req = http
                .post(&url)
                .json(&build_openai_body(config, turns, opts, false));
            if !config.api_key.trim().is_empty() {
                req = req.bearer_auth(config.api_key.trim());
            }
            let res = req
                .send()
                .await
                .map_err(|e| AiError::new(AiErrorKind::Network, e.to_string()))?;
            if !res.status().is_success() {
                let status = res.status().as_u16();
                let body = res.text().await.unwrap_or_default();
                return Err(classify_http_error(status, &body));
            }
            let val: Value = res
                .json()
                .await
                .map_err(|_| AiError::new(AiErrorKind::Malformed, "Invalid JSON response."))?;
            let text = val
                .get("choices")
                .and_then(Value::as_array)
                .and_then(|c| c.first())
                .and_then(|c| c.get("message"))
                .and_then(|m| m.get("content"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if text.trim().is_empty() {
                return Err(AiError::new(
                    AiErrorKind::Malformed,
                    "Model returned no text.",
                ));
            }
            Ok(text)
        }
    }

    pub async fn test_connection(config: &ProviderConfig) -> Result<String, AiError> {
        let turns = vec![ChatTurn {
            role: "user".into(),
            content: "Reply with the single word: ready".into(),
        }];
        let opts = StreamOptions {
            temperature: Some(0.0),
            max_output_tokens: Some(64),
            json: false,
            json_schema: None,
        };
        let reply = generate(config, &turns, &opts).await?;
        Ok(format!(
            "Verified: {} returned a text response ({} characters).",
            config.model,
            reply.trim().chars().count()
        ))
    }

    pub async fn stream_chat<F>(
        config: &ProviderConfig,
        turns: &[ChatTurn],
        opts: &StreamOptions,
        mut on_chunk: F,
    ) -> Result<FinishReason, AiError>
    where
        F: FnMut(&str),
    {
        let preset = validate_config(config)?;
        let http = reqwest::Client::new();
        let res = if config.provider_id == "gemini" {
            let url = build_gemini_endpoint(&config.model, "streamGenerateContent?alt=sse")?;
            http.post(&url)
                .header("x-goog-api-key", config.api_key.trim())
                .json(&build_gemini_body(config, turns, opts))
                .send()
                .await
                .map_err(|e| AiError::new(AiErrorKind::Network, e.to_string()))?
        } else {
            let base = config
                .base_url
                .as_deref()
                .filter(|b| !b.trim().is_empty())
                .unwrap_or(preset.base_url)
                .trim_end_matches('/');
            let url = format!("{base}/chat/completions");
            let mut req = http
                .post(&url)
                .json(&build_openai_body(config, turns, opts, true));
            if !config.api_key.trim().is_empty() {
                req = req.bearer_auth(config.api_key.trim());
            }
            req.send()
                .await
                .map_err(|e| AiError::new(AiErrorKind::Network, e.to_string()))?
        };
        if !res.status().is_success() {
            let status = res.status().as_u16();
            let body = res.text().await.unwrap_or_default();
            return Err(classify_http_error(status, &body));
        }

        let mut stream = res.bytes_stream();
        let mut sse_buf = String::new();
        let mut reason = FinishReason::Stop;
        let mut emitted = false;

        while let Some(item) = stream.next().await {
            let bytes = item.map_err(|e| AiError::new(AiErrorKind::Network, e.to_string()))?;
            let text = String::from_utf8_lossy(&bytes);
            for payload in drain_sse_events(&mut sse_buf, &text) {
                let p = payload.trim();
                if p.is_empty() || p == "[DONE]" {
                    continue;
                }
                let val: Value = serde_json::from_str(p)
                    .map_err(|_| AiError::new(AiErrorKind::Malformed, "Invalid SSE JSON event."))?;
                if config.provider_id == "gemini" {
                    let r = check_gemini_response(&val)?;
                    if r != FinishReason::Stop {
                        reason = r;
                    }
                    let delta = extract_gemini_text(&val);
                    if !delta.is_empty() {
                        emitted = true;
                        on_chunk(&delta);
                    }
                } else {
                    if let Some(choice) = val
                        .get("choices")
                        .and_then(Value::as_array)
                        .and_then(|c| c.first())
                    {
                        if choice.get("finish_reason").and_then(Value::as_str) == Some("length") {
                            reason = FinishReason::MaxTokens;
                        }
                        if let Some(delta) = choice
                            .get("delta")
                            .and_then(|d| d.get("content"))
                            .and_then(Value::as_str)
                        {
                            if !delta.is_empty() {
                                emitted = true;
                                on_chunk(delta);
                            }
                        }
                    }
                }
            }
        }
        if !emitted {
            return Err(AiError::new(
                if reason == FinishReason::MaxTokens {
                    AiErrorKind::Truncated
                } else {
                    AiErrorKind::Malformed
                },
                "Model returned no answer text.",
            ));
        }
        Ok(reason)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_sse_chunks_with_crlf_and_partials() {
        let mut buf = String::new();
        assert!(drain_sse_events(&mut buf, "data: {\"a\":1}\r\n").is_empty());
        let events = drain_sse_events(&mut buf, "\r\ndata: [DONE]\r\n\r\n");
        assert_eq!(events, vec!["{\"a\":1}", "[DONE]"]);
    }

    #[test]
    fn builds_gemini_payload_with_zero_thinking_budget() {
        let cfg = ProviderConfig {
            provider_id: "gemini".into(),
            api_key: "AIzaTest".into(),
            model: "gemini-2.5-flash".into(),
            base_url: None,
            saved_at: 0,
        };
        let turns = vec![
            ChatTurn {
                role: "system".into(),
                content: "Be precise.".into(),
            },
            ChatTurn {
                role: "user".into(),
                content: "Hi".into(),
            },
        ];
        let body = build_gemini_body(&cfg, &turns, &StreamOptions::default());
        assert_eq!(
            body["generationConfig"]["thinkingConfig"]["thinkingBudget"],
            0
        );
        assert_eq!(body["contents"][0]["role"], "user");
    }

    #[test]
    fn checks_gemini_block_and_max_tokens() {
        let blocked = json!({ "promptFeedback": { "blockReason": "SAFETY" } });
        assert_eq!(
            check_gemini_response(&blocked).unwrap_err().kind,
            AiErrorKind::Blocked
        );
        let trunc = json!({ "candidates": [{ "finishReason": "MAX_TOKENS" }] });
        assert_eq!(
            check_gemini_response(&trunc).unwrap(),
            FinishReason::MaxTokens
        );
    }
}
