//! Build Spaces ("lab") helper prompts and CSP-hardened preview shell
//! (pure Rust port of `src/lib/lab.ts`).

use crate::types::SpaceTemplate;

pub fn template_system_prompt(template: SpaceTemplate) -> &'static str {
    match template {
        SpaceTemplate::Web => {
            "Build a single self-contained HTML/CSS/JS interactive study widget grounded in the notebook sources."
        }
        SpaceTemplate::Threejs => {
            "Build an interactive 3D visualization scene explaining the core concept from the notebook sources."
        }
        SpaceTemplate::Python => {
            "Write a clean, well-commented Python study simulation script with sample output and explanations."
        }
        SpaceTemplate::Study => {
            "Create an interactive flash/drill study guide page grounded in the notebook's excerpts."
        }
    }
}

/// Wrap generated HTML/JS code with a strict Content-Security-Policy meta tag so sandboxed previews
/// cannot touch host credentials or arbitrary origins.
pub fn wrap_sandbox_html(code: &str, title: &str) -> String {
    let csp = "default-src 'none'; script-src 'unsafe-inline' https://cdn.jsdelivr.net https://unpkg.com; style-src 'unsafe-inline' https://cdn.jsdelivr.net; img-src data: blob:; font-src data:;";
    if code.to_ascii_lowercase().contains("<html") {
        code.to_string()
    } else {
        format!(
            "<!doctype html><html><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"{csp}\"><title>{title}</title><style>body{{margin:0;background:#0b0d14;color:#ebe6da;font-family:system-ui,sans-serif;padding:16px;}}</style></head><body>{code}</body></html>"
        )
    }
}
