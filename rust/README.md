# Marginalia — Pure Rust Cross-Platform Study App

A complete pure-Rust rewrite of **Marginalia** (extracted from `mhammedamazil-hub/Things/fablenotebook.zip`), structured with **Dioxus 0.7** so **one single Rust codebase** compiles into:

- **Android** (`.apk`)
- **iOS** (`.app` / unsigned `.ipa` for AltStore, Sideloadly, or Xcode signing)
- **Linux** (`.deb`)
- **Windows** (`.exe` / NSIS installer)

No TypeScript, no Node.js, no npm, and no OpenSSL C dependencies (`reqwest` uses pure-Rust `rustls-tls`).

## Workspace layout

```text
.
├── Cargo.toml                     # Workspace manifest (release profile tuned for mobile/desktop)
├── Dioxus.toml                    # Cross-platform app metadata & bundle settings
├── .github/workflows/build-all.yml # GitHub Actions CI matrix (apk, ipa, deb, exe)
├── assets/                        # App icons (PNG + SVG) & Midnight & Gold / Amber Light CSS
├── rust-anything/                 # Migration analysis output from erkamyaman/rust-anything v6.1.0
└── crates/
    ├── marginalia-core/           # Pure-Rust engine (verified with cargo test + clippy)
    │   ├── types.rs               # Full domain schema (Notebook, Source, Artifact, Space, Skill, Prefs)
    │   ├── utils.rs               # UTF-8 safe truncate, normalize_text, extract_json, sanitize_skill_name
    │   ├── context.rs             # Paragraph chunking, TF-IDF retrieval, citation linking & verification
    │   ├── artifacts.rs           # All 12 Studio specs + strict parsers (flat mindmap, quiz, flashcards, slides, audio, lesson)
    │   ├── ai.rs                  # Gemini, OpenAI, Groq, OpenRouter, Ollama REST + SSE streaming (`rustls-tls`)
    │   ├── parsers.rs             # Pure-Rust TXT / MD / HTML / CSV / PDF (`flate2` FlateDecode) extractor
    │   ├── skills.rs              # 6 built-in tutoring skills + GitHub SKILL.md parser
    │   ├── handwriting.rs         # Otsu binarization threshold, ink mask trimming, glyph fallbacks
    │   ├── sample.rs              # Sample notebook ("How glass bends light")
    │   ├── lab.rs                 # Build Spaces lab prompts & CSP sandbox wrapper
    │   └── storage.rs             # Atomic local persistence, full-text search, key-safe export/import
    └── marginalia-app/            # Pure-Rust Dioxus 0.7 responsive UI (desktop 3-pane + mobile bottom tabs)
```

## Build on GitHub Actions (Recommended — Zero local SDK setup!)

1. Unzip `marginalia-rust.zip` into a new GitHub repository root (make sure `.github/workflows/build-all.yml` is preserved!).
2. Push to `main` (or trigger **Actions → Build Marginalia → Run workflow**).
3. Download all four compiled installers right from the workflow run **Artifacts**:
   - `marginalia-android-apk` (`.apk` for arm64 phones)
   - `marginalia-ios` (`marginalia-ios-unsigned.ipa` + `.app`)
   - `marginalia-linux-deb` (`.deb`)
   - `marginalia-windows-exe` (`.exe` / `.msi`)

## Run locally

```bash
# Run unit tests for core logic
cargo test -p marginalia-core

# Install Dioxus CLI once
curl -fsSL https://dioxus.dev/install.sh | bash

# Run desktop app
dx serve --package marginalia-app --platform desktop

# Bundle for each platform
dx bundle --package marginalia-app --platform desktop --release --package-types deb
dx bundle --package marginalia-app --platform desktop --release --package-types nsis
dx bundle --package marginalia-app --platform android --target aarch64-linux-android --release --package-types apk
dx bundle --package marginalia-app --platform ios --release
```

## Verification notes

The original TypeScript repo was analyzed using **`erkamyaman/rust-anything` v6.1.0** (full JSON/Markdown reports included under `rust-anything/`). The core crate (`marginalia-core`) compiles cleanly with `rustc`, passes all unit tests (`cargo test -p marginalia-core`), and passes `cargo clippy --all-targets -- -D warnings`.
