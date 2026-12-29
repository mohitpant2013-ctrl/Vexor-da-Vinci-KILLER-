# VEXOR — Da Vinci Killer

A lightweight Rust desktop assistant prototype designed for older Windows PCs.

## Current status

VEXOR v0.1.0 is the first interface milestone:
- Native egui desktop window with a dark tactical theme.
- Local SQLite conversation history stored under %APPDATA%/VEXOR.
- Low-memory-oriented architecture.
- GitHub Actions workflow that builds a Windows x64 release executable.

**Not implemented yet:** cloud AI responses, microphone capture, speech synthesis, screen understanding, and computer automation. The current chat UI is a local prototype and does not execute system commands.

## Build locally

Install stable Rust with rustup, then run:

```powershell
cargo run
cargo build --release
```

## Download a Windows build

Open the repository's **Actions** tab, select the latest successful **Build VEXOR for Windows** run, and download the `VEXOR-Windows-x64` artifact.

## Hardware target

Designed with a low-resource target in mind: Intel Core i3-380M, Intel HD Graphics, and 6 GB RAM. The Windows build is x86-64; cloud inference is planned so a large local language model is not required.

## Security

Do not commit API keys, personal recordings, screenshots, or your local memory database. PC automation will require explicit user approval before potentially destructive actions.

## License

MIT
