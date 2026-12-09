# Downish

A fast, lightweight, pure-Rust **native Windows WYSIWYG Markdown editor** with multi-file tabs.

- **Zero browser engine** — GPU-rendered via `eframe`/`egui` + native Win32 file dialogs (`rfd`)
- **Typora-style seamless WYSIWYG** — live block auto-transforms (`# `, `- `, `- [ ] `, `> `, ```` ``` ````, `---`), clickable task checkboxes, live inline formatting, and instant `Ctrl+/` raw Source Mode toggle
- **Multi-file tabs** — `Ctrl+T` / `Ctrl+W` / `Ctrl+Tab`, dirty indicators, unsaved-changes guard, drag-and-drop file opening, CLI file arguments
- **Fast & small** — LTO + stripped release binary in `target/release/downish.exe` with embedded feather icon

## Documentation

See the OpenWiki in [wiki/Home.md](wiki/Home.md):

- [Architecture](wiki/Architecture.md)
- [Keyboard Shortcuts](wiki/Keyboard-Shortcuts.md)
- [Markdown & WYSIWYG Guide](wiki/Markdown-Guide.md)
- [Development & Testing](wiki/Development.md)

## Quick Start

```powershell
.\scripts\build.ps1 test
.\scripts\build.ps1 release
.\target\release\downish.exe
```
