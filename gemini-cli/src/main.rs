//! gemini-cli — an original Rust CLI for the official Google Gemini API.
//!
//! Usage:
//!   export GEMINI_API_KEY="your-key-here"
//!   gemini-cli chat                 # interactive chat REPL
//!   gemini-cli ask notes.txt "What is this about?"   # ask about a local file
//!   gemini-cli models               # list available models
//!
//! Get an API key from Google AI Studio: https://aistudio.google.com/app/apikey

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::io::{self, Write};

const API_BASE: &str = "https://generativelanguage.googleapis.com/v1beta";
const DEFAULT_MODEL: &str = "gemini-2.0-flash";

#[derive(Serialize)]
struct Part {
    text: String,
}

#[derive(Serialize)]
struct Content {
    role: String,
    parts: Vec<Part>,
}

#[derive(Serialize)]
struct GenerateRequest {
    contents: Vec<Content>,
}

#[derive(Deserialize)]
struct GenerateResponse {
    candidates: Option<Vec<Candidate>>,
}

#[derive(Deserialize)]
struct Candidate {
    content: Option<RespContent>,
}

#[derive(Deserialize)]
struct RespContent {
    parts: Vec<RespPart>,
}

#[derive(Deserialize)]
struct RespPart {
    text: Option<String>,
}

#[derive(Deserialize)]
struct ModelsResponse {
    models: Option<Vec<ModelInfo>>,
}

#[derive(Deserialize)]
struct ModelInfo {
    name: String,
    #[serde(default)]
    display_name: Option<String>,
}

fn api_key() -> Result<String> {
    std::env::var("GEMINI_API_KEY")
        .context("GEMINI_API_KEY env var is not set. Get a key at https://aistudio.google.com/app/apikey")
}

fn client() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .context("failed to build HTTP client")
}

fn generate(model: &str, contents: Vec<Content>) -> Result<String> {
    let url = format!(
        "{API_BASE}/models/{model}:generateContent?key={}",
        api_key()?
    );
    let body = GenerateRequest { contents };
    let resp = client()?
        .post(&url)
        .json(&body)
        .send()
        .context("request to Gemini API failed")?;
    if !resp.status().is_success() {
        bail!("API error {}: {}", resp.status(), resp.text()?);
    }
    let parsed: GenerateResponse = resp.json().context("failed to parse API response")?;
    let text = parsed
        .candidates
        .and_then(|c| c.into_iter().next())
        .and_then(|c| c.content)
        .and_then(|c| c.parts.into_iter().next())
        .and_then(|p| p.text)
        .context("API returned no text (check content filters / prompt)")?;
    Ok(text)
}

fn user_content(text: &str) -> Content {
    Content {
        role: "user".into(),
        parts: vec![Part {
            text: text.to_string(),
        }],
    }
}

fn chat() -> Result<()> {
    let mut history: Vec<Content> = Vec::new();
    println!("gemini-cli chat — type your message, 'exit' to quit.");
    loop {
        print!("you> ");
        io::stdout().flush()?;
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 {
            break;
        }
        let line = line.trim();
        if line.eq_ignore_ascii_case("exit") || line.eq_ignore_ascii_case("quit") {
            break;
        }
        if line.is_empty() {
            continue;
        }
        history.push(user_content(line));
        match generate(DEFAULT_MODEL, history.clone()) {
            Ok(text) => {
                println!("gemini> {text}\n");
                history.push(Content {
                    role: "model".into(),
                    parts: vec![Part { text }],
                });
            }
            Err(e) => {
                eprintln!("error: {e:#}");
                history.pop();
            }
        }
    }
    Ok(())
}

fn ask(file: &str, question: &str) -> Result<()> {
    let doc = std::fs::read_to_string(file)
        .with_context(|| format!("cannot read file {file}"))?;
    let prompt = format!(
        "Answer the question using only the document below.\n\nDOCUMENT:\n{doc}\n\nQUESTION: {question}"
    );
    let answer = generate(DEFAULT_MODEL, vec![user_content(&prompt)])?;
    println!("{answer}");
    Ok(())
}

fn models() -> Result<()> {
    let url = format!("{API_BASE}/models?key={}", api_key()?);
    let resp = client()?.get(&url).send().context("request failed")?;
    if !resp.status().is_success() {
        bail!("API error {}: {}", resp.status(), resp.text()?);
    }
    let parsed: ModelsResponse = resp.json()?;
    for m in parsed.models.unwrap_or_default() {
        let name = m.name.strip_prefix("models/").unwrap_or(&m.name);
        println!("{:<40} {}", name, m.display_name.unwrap_or_default());
    }
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("chat") => chat(),
        Some("ask") => {
            let file = args.get(2).context("usage: gemini-cli ask <file> <question>")?;
            let question = args.get(3).context("usage: gemini-cli ask <file> <question>")?;
            ask(file, question)
        }
        Some("models") => models(),
        _ => {
            eprintln!("usage:\n  gemini-cli chat\n  gemini-cli ask <file> <question>\n  gemini-cli models");
            std::process::exit(2);
        }
    }
}
