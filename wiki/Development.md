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

The release binary is emitted at `target/release/wizzymark.exe` using LTO, symbol stripping, single codegen unit, and size optimization (`opt-level = "z"`) with `windows_subsystem = "windows"` so no console window appears.

## Testing & Coverage

- All core features follow TDD (failing tests written before implementation).
- Core library coverage target is **> 85%** across all modules in `packages/wizzymark-core`.
