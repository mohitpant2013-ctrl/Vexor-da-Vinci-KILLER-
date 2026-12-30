# VEXOR — Da Vinci Killer

A lightweight Rust desktop assistant for older Windows PCs, with Groq cloud chat.

## Current features

- Native egui desktop interface with a dark theme and OpenGL (glow) renderer.
- Groq Chat Completions integration over HTTPS.
- API key stored in Windows Credential Manager (never committed to Git).
- Conversation history stored locally in SQLite under `%APPDATA%\\VEXOR`.
- Network calls run on a background thread so the UI stays responsive.
- Configurable Groq model from the Settings panel.
- Search within the loaded chat history.
- Copy individual messages and export the current conversation to a text file.
- Start a new conversation with a confirmation step.
- Regenerate the last prompt.
- Manual Windows speech recognition; transcripts are inserted for review before sending.
- Windows text-to-speech for the latest VEXOR reply.
- Agent Plan mode that produces task plans only; it does not operate the PC.
- Keyboard shortcuts: Ctrl+Enter to send, Ctrl+L to clear the input, and Esc to close settings or confirmation.
- Startup and panic logging under `%APPDATA%\\VEXOR\\startup.log`.

## Configure Groq

1. Create an API key at [Groq Console](https://console.groq.com/keys).
2. Launch VEXOR and open **SETTINGS**.
3. Paste the key and press **SAVE KEY**.
4. Chat with VEXOR. The key is saved in Windows Credential Manager under the VEXOR entry.

The default model is `openai/gpt-oss-20b`. The model ID can be changed in Settings to another model enabled for your Groq account.

For headless testing or development, `GROQ_API_KEY` may be provided as an environment variable. The app checks Windows Credential Manager first.

## Build locally

Install stable Rust with rustup, then run:

```powershell
cargo fmt --all -- --check
cargo check --all-targets
cargo run
cargo build --release
```

## Download a Windows build

Open the repository's **Actions** tab, select the latest successful **Build VEXOR for Windows** run, and download the `VEXOR-Windows-x64` artifact.

## Hardware target

Designed for a low-resource target: Intel Core i3-380M, Intel HD Graphics, and 6 GB RAM. The desktop app performs inference in the cloud, so a large local language model is not required.

## Not implemented yet

- Screen understanding or live desktop preview.
- Mouse and keyboard automation.
- Autonomous app/file operations.
- Streaming token display and multi-model provider routing.

Agent Plan mode is planning-only. VEXOR does not currently execute operating-system commands or claim to control the desktop.

## Security and privacy

- API keys are stored in the Windows Credential Manager via the native credential store.
- Never commit API keys, `.env` files, recordings, screenshots, or local memory databases.
- Chat text is sent to Groq when you submit a message.
- Voice recognition is started manually; recognized text is shown in the input field for review before it is sent.
- No PC automation is enabled in this version.

## License

MIT
