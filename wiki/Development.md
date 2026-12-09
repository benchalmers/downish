# Development & Testing

## Prerequisites

- Rust toolchain (`stable-x86_64-pc-windows-gnu`, pinned in `rust-toolchain.toml`)
- Rust `llvm-tools` component (`rustup component add llvm-tools`)

## Commands

Use the included PowerShell build script (which wires up Rust's bundled `rust-lld` and `llvm-dlltool` so no MSVC Build Tools or external MinGW installation is needed):

```powershell
# Run all core unit & integration tests
.\scripts\build.ps1 test

# Run in debug mode (optionally opening files on startup)
.\scripts\build.ps1 run README.md

# Build optimized standalone native Windows executable
.\scripts\build.ps1 release
```

The release binary is emitted at `target/release/downish.exe` using LTO, symbol stripping, single codegen unit, size optimization (`opt-level = "z"`), `windows_subsystem = "windows"`, and an embedded multi-resolution Windows feather `.ico` resource via `scripts/embed-icon.ps1`.

## Testing & Coverage

- All core features follow TDD (failing tests written before implementation).
- Core library coverage target is **> 85%** across all modules in `packages/downish-core`.

## Automated Releases (GitHub Actions)

Pushing (or updating) any `v*` version tag (e.g. `git tag v0.1.0 && git push origin v0.1.0`) triggers `.github/workflows/release.yml`, which runs the full test suite, builds `downish.exe` with the embedded feather icon, generates `downish.exe.sha256`, and creates or updates the corresponding GitHub Release.
