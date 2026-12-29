# VEXOR — Da Vinci Killer

A lightweight Rust desktop assistant for older Windows PCs, with Groq cloud chat.

## v0.2.0 features

- Native egui desktop interface with a dark tactical theme.
- Groq Chat Completions integration over HTTPS.
- API key stored in Windows Credential Manager (never committed to Git).
- Conversation history stored locally in SQLite under `%APPDATA%\\VEXOR`.
- Network calls run on a background thread so the UI stays responsive.
- Configurable Groq model via the `VEXOR_GROQ_MODEL` environment variable.

## Configure Groq

1. Create an API key at [Groq Console](https://console.groq.com/keys).
2. Launch VEXOR and open **SETTINGS**.
3. Paste the key and press **SAVE KEY**.
4. Chat with VEXOR. The key is saved in Windows Credential Manager under the VEXOR entry.

The default model is `openai/gpt-oss-20b`. To override it, set a Windows user environment variable named `VEXOR_GROQ_MODEL` to a model ID enabled for your Groq account.

For headless testing or development, `GROQ_API_KEY` may be provided as an environment variable. The app checks Windows Credential Manager first.

## Build locally

Install stable Rust with rustup, then run:

```powershell
cargo run
cargo build --release
```

## Download a Windows build

Open the repository's **Actions** tab, select the latest successful **Build VEXOR for Windows** run, and download the `VEXOR-Windows-x64` artifact.

## Hardware target

Designed for a low-resource target: Intel Core i3-380M, Intel HD Graphics, and 6 GB RAM. The desktop app performs inference in the cloud, so a large local language model is not required.

## Not implemented yet

Microphone capture, speech synthesis, screen understanding, and PC automation are future modules. VEXOR currently only chats with Groq and does not execute operating-system commands.

## Security

- API keys are stored in the Windows Credential Manager via the native credential store.
- Never commit API keys, `.env` files, recordings, screenshots, or local memory databases.
- Chat text is sent to Groq when you submit a message.
- No PC automation is enabled in this version.

## License

MIT
