# gemini-cli

An **original** Rust CLI that talks to Google's official Gemini API using your
own API key. No reverse engineering involved — this uses the public,
documented API: https://ai.google.dev/gemini-api/docs

## Setup

1. Get a free API key from Google AI Studio: https://aistudio.google.com/app/apikey
2. Install Rust: https://rustup.rs
3. Build:

```sh
cd gemini-cli
cargo build --release
```

## Usage

```sh
export GEMINI_API_KEY="your-key-here"

# interactive chat
./target/release/gemini-cli chat

# ask a question about a local document (simple notebook-style Q&A)
./target/release/gemini-cli ask notes.txt "Summarize the key points"

# list models your key can use
./target/release/gemini-cli models
```

## Notes

- The API key is read from the `GEMINI_API_KEY` environment variable and is
  never hardcoded or logged.
- This sandbox cannot reach `generativelanguage.googleapis.com` (egress is
  allowlisted to github.com / npm / pypi), so build and run this on your own
  machine.
