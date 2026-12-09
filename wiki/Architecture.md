# Architecture

Downish is structured as a Cargo monorepo under `packages/` to keep pure domain logic cleanly separated from native Windows rendering.

## Workspace Layout

```text
downish/
├── Cargo.toml                   # Cargo workspace & size-optimized release profile
├── rust-toolchain.toml          # Pinned Windows GNU Rust toolchain
├── wiki/                        # OpenWiki documentation
└── packages/
    ├── downish-core/            # Pure functional, UI-free Markdown & workspace engine
    │   ├── locales/en.json      # Externalized UI strings (zero hardcoded copy in UI)
    │   ├── src/
    │   │   ├── strings.rs       # Typed i18n loader and template formatter
    │   │   ├── markdown.rs      # Block AST, parser, lossless-friendly serializer, stats
    │   │   ├── inline.rs        # Inline span parser, styled segments, wrap/link transforms
    │   │   ├── editor.rs        # Immutable block editing ops & Typora-style prefix shortcuts
    │   │   ├── history.rs       # Immutable bounded Undo/Redo stack
    │   │   ├── recovery.rs      # Crash-recovery snapshot serialization & restore
    │   │   ├── search.rs        # Case-insensitive document search with wrap-around
    │   │   └── tabs.rs          # Immutable multi-file TabWorkspace manager
    │   └── tests/core_tests.rs  # Comprehensive unit & integration test suite
    └── downish-app/             # Native Windows GPU-accelerated GUI (eframe/egui + rfd)
        ├── assets/              # Feather PNG + multi-size Windows ICO
        └── src/
            ├── main.rs          # Windows GUI entry point (no console window in release)
            ├── app.rs           # Application controller, shortcuts, file I/O, drag-and-drop
            ├── prefs.rs         # Windows Registry theme persistence & atomic recovery I/O
            ├── wysiwyg.rs       # Typora-style block WYSIWYG & syntax-colored Source editor
            ├── chrome.rs        # Tab bar, formatting bar, Find bar, status bar, dialogs
            └── theme.rs         # Light & Dark palettes, native Windows fonts, feather icon
```

## Design Principles

- **Zero browser engine**: No Electron, no WebView2, no Chromium — pure native Rust compiled to a single lightweight Windows `.exe`.
- **Functional & immutable core**: All state transitions in `downish-core` take immutable references and return new values, making every editing, tab, and undo/redo transition deterministic and trivially testable.
- **Externalized UI strings**: All user-facing text lives in `packages/downish-core/locales/en.json`, loaded via `Strings::load_default()`.
