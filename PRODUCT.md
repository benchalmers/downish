# Product

<!-- impeccable:product-schema 1 -->

## Platform

windows

## Users

Primary user: a single developer/writer (Ben) using Wizzymark as a personal daily driver on Windows for fast, loose-file Markdown editing — notes, project READMEs, specs, and local wikis.

## Product Purpose

Wizzymark lets you open, read, and edit multiple plain Markdown files side-by-side in tabs with Typora-style seamless WYSIWYG rendering and instant raw Source Mode fallback. Success means the app opens near-instantly, stays out of the way of writing, and never corrupts or locks you into anything other than standard `.md` files on disk.

## Positioning

A single portable native Windows `.exe` (~3–5 MB) with zero Electron, zero WebView2, near-instant cold start, and zero vault/workspace lock-in — delivering Typora-style WYSIWYG editing with the speed and loose-file simplicity of a native lightweight editor.

## Operating Context

- Native Windows desktop environment (`x86_64`), launched directly from Explorer, terminal (`wizzymark.exe file1.md file2.md`), or via drag-and-drop onto the window.
- Edits arbitrary local `.md` / `.markdown` / `.txt` files across repositories and folders without creating project indexes, databases, or hidden folders.
- Multi-file tab workflow (`Ctrl+T`, `Ctrl+W`, `Ctrl+Tab`, unsaved-changes guard) with instant WYSIWYG ↔ Source Mode toggle (`Ctrl+/`), inline find (`Ctrl+F`), and bounded Undo/Redo.

## Capabilities and Constraints

- **Single portable Windows executable**: pure Rust (`eframe`/`egui` GPU rendering + native Win32 file dialogs via `rfd`), targeting ~3–5 MB release binary with no Electron or WebView2 runtime.
- **Fast startup time**: cold launch and file open must remain near-instant; avoid heavy startup work, background indexing, or network calls.
- **Standard Markdown only**: operates strictly on plain `.md` files with no proprietary vault, database, or hidden metadata.
- **Offline-only local editing**: no accounts, cloud sync, telemetry, or network dependencies.
- **Externalized UI strings**: all user-facing copy lives in `packages/wizzymark-core/locales/en.json` for clean i18n and content separation.
- **Architecture**: Cargo monorepo under `packages/` (`wizzymark-core` pure functional/immutable engine + `wizzymark-app` native Windows UI).

## Brand Commitments

- Name: **Wizzymark**
- Voice: concise, utility-first, unobtrusive.

## Evidence on Hand

- Working native Windows release executable at `target/release/wizzymark.exe` (3.13 MB).
- Pure core engine and 21 passing tests in `packages/wizzymark-core/`.
- OpenWiki documentation in `wiki/` (`Home.md`, `Architecture.md`, `Keyboard-Shortcuts.md`, `Markdown-Guide.md`, `Development.md`) and `README.md`.
- Externalized English strings in `packages/wizzymark-core/locales/en.json`.
- No public marketing site, external testimonials, or distribution installer exist; future work must not fabricate them.

## Product Principles

1. **Speed first**: startup latency, typing responsiveness, and binary size are first-class product features.
2. **Files, not vaults**: every document is a plain Markdown file on disk with zero proprietary state.
3. **Seamless WYSIWYG with an escape hatch**: Markdown syntax stays invisible during flow and is one shortcut (`Ctrl+/`) away in raw Source Mode.
4. **Native desktop restraint**: honor familiar Windows file dialogs, tab semantics, and keyboard shortcuts without browser-app bloat.
5. **Clean separation**: pure functional core logic and externalized UI copy keep the app predictable, testable, and maintainable.
