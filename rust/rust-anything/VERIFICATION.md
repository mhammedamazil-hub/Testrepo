# Verification & Migration Report (`rust-anything` v6.1.0)

Original source: `https://github.com/mhammedamazil-hub/Things` (`fablenotebook.zip` — **Marginalia**, Next.js / TypeScript study workspace).

## Key Findings from `rust-anything analyze`

- **1 package, 23 source files (8,621 lines), 5 test files, 29 UI files, grouped into 10 units.**
- Original app relied on browser-only IndexedDB (`idb`), `pdfjs-dist` dynamic worker (`public/pdf.worker.min.mjs`, flagged **blocked** by `rust-anything` due to dynamic `eval`!), Next.js API route (`src/app/api/health/`), and Drizzle/Postgres template scaffolding.
- Top risks flagged by `rust-anything`:
  1. **String offsets and slicing** (66 sites in `src/lib/`) → Fixed in `marginalia-core` with Unicode `chars()` boundary-safe slicing in `utils.rs`, `context.rs`, `parsers.rs`, and `storage.rs`.
  2. **Regex features** (`lookbehind`, Unicode flags) → Fixed by replacing JS lookbehind sentence splitting (`/(?<=[.!?])\s+/`) with a deterministic byte/punctuation scanner in `context.rs`, and explicit case-insensitive flags `(?i)` in `artifacts.rs` & `parsers.rs`.
  3. **Dynamic code (`public/pdf.worker.min.mjs`)** → Replaced entirely with pure-Rust PDF stream scanning + `flate2` zlib decompression in `parsers.rs` (zero JS worker, zero eval).
  4. **State outside arguments** → Replaced browser `IndexedDB` and module singletons with explicit `AppData` atomic JSON persistence (`storage.rs`).
  5. **Browser CORS & API key handling** → Replaced browser `fetch` with direct native `reqwest` (`rustls-tls`, zero OpenSSL C deps) and guaranteed API key stripping on `WorkspaceExport`.

## Target Architecture

To ship **true native `.apk`, iOS, `.deb`, and `.exe` apps from ONE pure-Rust codebase** without shipping Node.js/TypeScript:

- `marginalia-core`: Pure-Rust business logic crate (tested with `cargo test` & `cargo clippy -- -D warnings`).
- `marginalia-app`: Pure-Rust **Dioxus 0.7** cross-platform GUI (`desktop` + `mobile` responsive layout, Midnight & Gold + Amber Light themes).
- `.github/workflows/build-all.yml`: Automated 4-platform CI build matrix using `dx bundle`.
