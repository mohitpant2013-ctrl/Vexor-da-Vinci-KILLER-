#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::{
    fs::OpenOptions,
    io::Write,
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, SystemTime},
};

const GROQ_ENDPOINT: &str = "https://api.groq.com/openai/v1/chat/completions";
const DEFAULT_MODEL: &str = "openai/gpt-oss-20b";
const SYSTEM_PROMPT: &str = "You are VEXOR, a sharp, capable desktop AI assistant. Be helpful, direct, technically accurate, and concise. You run as a cloud AI connected to a lightweight Windows desktop client. Never claim to have performed actions on the user's PC unless a separately implemented and approved tool confirms it.";

struct VexorApp {
    input: String,
    messages: Vec<(String, String)>,
    status: String,
    db: Option<Connection>,
    api_key: Option<String>,
    api_key_input: String,
    model_input: String,
    settings_open: bool,
    clear_confirm: bool,
    search_query: String,
    voice_pending: Option<Receiver<Result<String, String>>>,
    pending: Option<Receiver<Result<String, String>>>,
    last_prompt: Option<String>,
    agent_mode: bool,
}

impl VexorApp {
    fn new() -> Self {
        let db_path = data_dir().join("memory.db");
        let db = Connection::open(db_path).ok().and_then(|conn| {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS messages (
                    id INTEGER PRIMARY KEY,
                    role TEXT NOT NULL,
                    body TEXT NOT NULL,
                    created_at INTEGER NOT NULL
                );"
            ).ok()?;
            Some(conn)
        });

        let api_key = load_groq_key();
        let mut app = Self {
            input: String::new(),
            messages: Vec::new(),
            status: if api_key.is_some() { "GROQ CLOUD READY" } else { "GROQ KEY REQUIRED" }.into(),
            db,
            api_key,
            api_key_input: String::new(),
            model_input: DEFAULT_MODEL.to_owned(),
            settings_open: false,
            clear_confirm: false,
            search_query: String::new(),
            voice_pending: None,
            pending: None,
            last_prompt: None,
            agent_mode: false,
        };
        app.load_history();
        if app.messages.is_empty() {
            app.messages.push(("VEXOR".into(), "VEXOR v0.2 online. Groq cloud chat is integrated. Open SETTINGS to securely save your Groq API key, then send a message.".into()));
        }
        app
    }

    fn save_message(&self, role: &str, body: &str) {
        if let Some(db) = &self.db {
            let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default().as_secs() as i64;
            let _ = db.execute(
                "INSERT INTO messages (role, body, created_at) VALUES (?1, ?2, ?3)",
                params![role, body, stamp],
            );
        }
    }

    fn load_history(&mut self) {
        if let Some(db) = &self.db {
            if let Ok(mut stmt) = db.prepare(
                "SELECT role, body FROM messages ORDER BY id DESC LIMIT 40"
            ) {
                let rows = stmt.query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                });
                if let Ok(rows) = rows {
                    let mut history: Vec<_> = rows.flatten().collect();
                    history.reverse();
                    self.messages = history;
                }
            }
        }
    }

    fn clear_history(&mut self) {
        if let Some(db) = &self.db {
            if let Err(err) = db.execute("DELETE FROM messages", []) {
                self.status = format!("HISTORY CLEAR FAILED: {err}");
                return;
            }
        }
        self.messages.clear();
        self.messages.push(("VEXOR".into(), "New conversation started. Your previous chat history was cleared.".into()));
        self.save_message("VEXOR", "New conversation started. Your previous chat history was cleared.");
        self.clear_confirm = false;
        self.status = "NEW CONVERSATION".into();
    }

    fn export_chat(&mut self) {
        let path = data_dir().join("chat-export.txt");
        let mut output = String::from("VEXOR CHAT EXPORT\n=================\n\n");
        for (role, body) in &self.messages {
            output.push_str(role);
            output.push_str(":\n");
            output.push_str(body);
            output.push_str("\n\n");
        }
        match std::fs::write(&path, output) {
            Ok(()) => self.status = format!("CHAT EXPORTED: {}", path.display()),
            Err(err) => self.status = format!("CHAT EXPORT FAILED: {err}"),
        }
    }

    fn save_api_key(&mut self) {
        let key = self.api_key_input.trim().to_owned();
        if key.is_empty() {
            self.status = "ENTER A GROQ API KEY".into();
            return;
        }
        match keyring::Entry::new("VEXOR", "groq-api-key")
            .and_then(|entry| entry.set_password(&key))
        {
            Ok(()) => {
                self.api_key = Some(key);
                self.api_key_input.clear();
                self.status = "GROQ CLOUD READY".into();
                self.messages.push(("VEXOR".into(), "Groq API key saved in Windows Credential Manager. It is not stored in the repository or SQLite.".into()));
            }
            Err(err) => {
                self.status = "SECURE KEY SAVE FAILED".into();
                self.messages.push(("VEXOR".into(), format!("Could not save the key to Windows Credential Manager: {err}. No plaintext file fallback was used.")));
            }
        }
    }

    fn start_voice_input(&mut self) {
        if self.voice_pending.is_some() {
            self.status = "VOICE LISTENING ALREADY".into();
            return;
        }
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let script = "$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.Speech; $r=New-Object System.Speech.Recognition.SpeechRecognitionEngine; $r.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar)); $r.SetInputToDefaultAudioDevice(); Write-Output 'Listening'; $x=$r.Recognize(); if ($null -eq $x) { throw 'No speech detected or recognition timed out.' }; [Console]::WriteLine($x.Text)";
            let result = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", script])
                .output()
                .map_err(|e| format!("Could not start Windows speech recognition: {e}"))
                .and_then(|o| {
                    if o.status.success() {
                        let text = String::from_utf8_lossy(&o.stdout).lines()
                            .filter(|line| *line != "Listening").collect::<Vec<_>>().join(" ").trim().to_owned();
                        if text.is_empty() { Err("No speech was recognized.".into()) } else { Ok(text) }
                    } else {
                        Err(format!("Windows speech recognition unavailable: {}", String::from_utf8_lossy(&o.stderr).trim()))
                    }
                });
            let _ = tx.send(result);
        });
        self.voice_pending = Some(rx);
        self.status = "VOICE INPUT ACTIVE — SPEAK NOW".into();
    }

    fn speak_last_reply(&mut self) {
        let Some((_, reply)) = self.messages.iter().rev().find(|(role, _)| role == "VEXOR") else {
            self.status = "NO VEXOR REPLY TO SPEAK".into();
            return;
        };
        let reply = reply.clone();
        thread::spawn(move || {
            let script = "$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.Speech; $s=New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Speak([Console]::In.ReadToEnd())";
            if let Ok(mut child) = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", script])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(reply.as_bytes());
                }
                let _ = child.wait();
            }
        });
        self.status = "SPEAKING LAST REPLY".into();
    }

    fn send(&mut self) {
        if self.pending.is_some() {
            self.status = "WAIT FOR CURRENT RESPONSE".into();
            return;
        }
        let text = self.input.trim().to_owned();
        if text.is_empty() { return; }
        let Some(api_key) = self.api_key.clone() else {
            self.settings_open = true;
            self.status = "ADD GROQ API KEY IN SETTINGS".into();
            return;
        };

        self.input.clear();
        self.last_prompt = Some(text.clone());
        self.save_message("YOU", &text);
        self.messages.push(("YOU".into(), text));

        let mut history: Vec<(String, String)> = self.messages.iter()
            .filter(|(role, _)| role == "YOU" || role == "VEXOR")
            .rev()
            .take(20)
            .cloned()
            .collect();
        history.reverse();

        let model = if self.model_input.trim().is_empty() { DEFAULT_MODEL.to_owned() } else { self.model_input.trim().to_owned() };
        let agent_mode = self.agent_mode;
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let result = groq_chat(&api_key, &history, &model, agent_mode);
            let _ = tx.send(result);
        });
        self.pending = Some(rx);
        self.status = "CONTACTING GROQ CLOUD...".into();
    }

    fn poll_response(&mut self) {
        if let Some(rx) = &self.voice_pending {
            if let Ok(result) = rx.try_recv() {
                self.voice_pending = None;
                match result {
                    Ok(text) => {
                        self.input = text;
                        self.status = "VOICE TEXT READY — REVIEW AND SEND".into();
                    }
                    Err(error) => self.status = error,
                }
            }
        }
        let result = self.pending.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(result) = result {
            self.pending = None;
            match result {
                Ok(reply) => {
                    self.save_message("VEXOR", &reply);
                    self.messages.push(("VEXOR".into(), reply));
                    self.status = "GROQ CLOUD READY".into();
                }
                Err(error) => {
                    let message = format!("Groq request failed: {error}");
                    self.save_message("VEXOR", &message);
                    self.messages.push(("VEXOR".into(), message));
                    self.status = "GROQ REQUEST ERROR".into();
                }
            }
        }
    }
}

fn groq_chat(api_key: &str, history: &[(String, String)], model: &str, agent_mode: bool) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(90))
        .build()
        .map_err(|e| format!("HTTP client: {e}"))?;

    let system_prompt = if agent_mode { format!("{SYSTEM_PROMPT} You are in VEXOR AGENT PLANNING MODE. Help plan desktop tasks as clear, numbered, verifiable steps. Never claim to see or control the screen, mouse, keyboard, files, or apps. Never imply an action was executed. Ask before destructive or irreversible steps.") } else { SYSTEM_PROMPT.to_owned() };
    let mut messages = vec![json!({"role":"system","content":system_prompt})];
    for (role, body) in history {
        let api_role = if role == "YOU" { "user" } else { "assistant" };
        messages.push(json!({"role":api_role,"content":body}));
    }

    let response = client.post(GROQ_ENDPOINT)
        .bearer_auth(api_key)
        .json(&json!({
            "model": model,
            "messages": messages,
            "temperature": 0.7,
            "max_completion_tokens": 1200,
            "stream": false
        }))
        .send()
        .map_err(|e| format!("Network error: {e}"))?;

    let status = response.status();
    let body: Value = response.json()
        .map_err(|e| format!("Could not read Groq response ({status}): {e}"))?;

    if !status.is_success() {
        let detail = body.get("error")
            .and_then(|v| v.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("Unknown API error");
        return Err(format!("HTTP {status}: {detail}"));
    }

    body.get("choices")
        .and_then(|v| v.get(0))
        .and_then(|v| v.get("message"))
        .and_then(|v| v.get("content"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "Groq returned no text. Try another model using VEXOR_GROQ_MODEL.".to_owned())
}

fn load_groq_key() -> Option<String> {
    keyring::Entry::new("VEXOR", "groq-api-key")
        .ok()
        .and_then(|entry| entry.get_password().ok())
        .or_else(|| std::env::var("GROQ_API_KEY").ok().filter(|v| !v.trim().is_empty()))
}

fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("VEXOR");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

impl eframe::App for VexorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_response();
        if self.pending.is_some() || self.voice_pending.is_some() { ctx.request_repaint_after(Duration::from_millis(150)); }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.settings_open = false; self.clear_confirm = false; }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Enter)) { self.send(); }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::L)) {
            self.input.clear();
            self.status = "INPUT CLEARED".into();
        }

        let panel = egui::Color32::from_rgb(13, 15, 20);
        let card = egui::Color32::from_rgb(23, 26, 34);
        let red = egui::Color32::from_rgb(232, 55, 65);
        ctx.set_visuals(egui::Visuals::dark());

        egui::TopBottomPanel::top("header").frame(
            egui::Frame::default().fill(panel).inner_margin(egui::Margin::symmetric(20.0, 16.0))
        ).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("V E X O R").size(25.0).strong().color(red));
                ui.add_space(12.0);
                ui.label(egui::RichText::new("DA VINCI KILLER  //  v0.2.0").small().color(egui::Color32::GRAY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("SETTINGS").clicked() { self.settings_open = !self.settings_open; }
                    if ui.button("NEW CHAT").clicked() { self.clear_confirm = true; }
                    ui.label(egui::RichText::new(&self.status).small().color(egui::Color32::LIGHT_GREEN));
                });
            });
        });

        egui::SidePanel::left("sidebar").resizable(false).default_width(175.0)
            .frame(egui::Frame::default().fill(card).inner_margin(16.0))
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("SYSTEM").strong().color(red));
                ui.add_space(12.0);
                ui.label("●  Core interface");
                ui.label(if self.api_key.is_some() { "●  Groq cloud brain" } else { "○  Groq cloud brain" });
                ui.label(if self.voice_pending.is_some() { "●  Voice input active" } else { "○  Voice input (on demand)" });
                ui.label("○  Voice output (on demand)");
                ui.label("○  Screen vision");
                ui.label("○  PC automation");
                ui.add_space(24.0);
                ui.separator();
                ui.label(egui::RichText::new("RESOURCE PROFILE").small().strong());
                ui.label(egui::RichText::new("LOW-MEMORY MODE").color(egui::Color32::LIGHT_GREEN).small());
                ui.label(egui::RichText::new("Cloud inference").small().color(egui::Color32::GRAY));
            });

        egui::CentralPanel::default().frame(
            egui::Frame::default().fill(panel).inner_margin(egui::Margin::same(20.0))
        ).show(ctx, |ui| {
            if self.clear_confirm {
                egui::Frame::default().fill(card).rounding(egui::Rounding::same(8.0))
                    .inner_margin(12.0).show(ui, |ui| {
                        ui.label(egui::RichText::new("Start a new conversation?").strong().color(red));
                        ui.label("This clears the locally saved chat history from this VEXOR database.");
                        ui.horizontal(|ui| {
                            if ui.button("CANCEL").clicked() { self.clear_confirm = false; }
                            if ui.button("CLEAR HISTORY").clicked() { self.clear_history(); }
                        });
                    });
                ui.add_space(12.0);
            }

            if self.settings_open {
                egui::Frame::default().fill(card).rounding(egui::Rounding::same(8.0))
                    .inner_margin(12.0).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("GROQ API CONFIGURATION").strong().color(red));
                            if self.api_key.is_some() {
                                ui.label(egui::RichText::new("KEY SAVED").small().color(egui::Color32::LIGHT_GREEN));
                            }
                        });
                        ui.label("Paste your Groq API key. It is saved in Windows Credential Manager, not in a file.");
                        ui.horizontal(|ui| {
                            ui.label("MODEL");
                            ui.add_sized([ui.available_width(), 28.0], egui::TextEdit::singleline(&mut self.model_input).hint_text("Groq model ID"));
                        });
                        ui.horizontal(|ui| {
                            ui.add_sized([ui.available_width() - 105.0, 34.0],
                                egui::TextEdit::singleline(&mut self.api_key_input)
                                    .password(true).hint_text("gsk_..."));
                            if ui.add_sized([95.0, 34.0], egui::Button::new("SAVE KEY")).clicked() {
                                self.save_api_key();
                            }
                        });
                        ui.label(egui::RichText::new("Create a key at console.groq.com. Never paste it into GitHub.").small().color(egui::Color32::GRAY));
                    });
                ui.add_space(12.0);
            }

            ui.heading("Command interface");
            ui.label(egui::RichText::new(format!("Groq cloud chat · HTTPS · local SQLite history · {} messages", self.messages.len())).color(egui::Color32::GRAY).small());
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.agent_mode, "AGENT PLAN");
                ui.label(egui::RichText::new(if self.agent_mode { "PLANNING MODE — no PC actions executed" } else { "CHAT MODE" }).small().color(egui::Color32::GRAY));
            });
            ui.horizontal(|ui| {
                ui.add_sized([ui.available_width() - 205.0, 30.0],
                    egui::TextEdit::singleline(&mut self.search_query).hint_text("Search loaded chat history..."));
                if ui.button("VOICE INPUT").clicked() { self.start_voice_input(); }
                if ui.button("SPEAK LAST").clicked() { self.speak_last_reply(); }
                if ui.button("EXPORT CHAT").clicked() { self.export_chat(); }
                if ui.add_enabled(self.pending.is_some(), egui::Button::new("STOP")).clicked() {
                    self.pending = None;
                    self.status = "RESPONSE HIDDEN — NETWORK REQUEST MAY CONTINUE".into();
                }
                if ui.add_enabled(self.pending.is_none() && self.last_prompt.is_some(), egui::Button::new("REGENERATE")).clicked() {
                    if let Some(prompt) = self.last_prompt.clone() { self.input = prompt; self.send(); }
                }
            });
            ui.add_space(14.0);

            egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                for (role, body) in &self.messages {
                    if !self.search_query.trim().is_empty()
                        && !role.to_lowercase().contains(&self.search_query.to_lowercase())
                        && !body.to_lowercase().contains(&self.search_query.to_lowercase()) {
                        continue;
                    }
                    let is_user = role == "YOU";
                    egui::Frame::default()
                        .fill(if is_user { egui::Color32::from_rgb(31, 34, 43) } else { card })
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(12.0)
                        .outer_margin(egui::Margin::symmetric(0.0, 8.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(role).strong().color(if is_user { egui::Color32::LIGHT_BLUE } else { red }));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("COPY").clicked() {
                                        ctx.copy_text(body.clone());
                                        self.status = "MESSAGE COPIED".into();
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(body).size(14.0));
                        });
                }
                if self.pending.is_some() {
                    ui.label(egui::RichText::new("VEXOR is thinking...").italics().color(egui::Color32::LIGHT_GREEN));
                }
            });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let response = ui.add_sized(
                    [ui.available_width() - 90.0, 38.0],
                    egui::TextEdit::singleline(&mut self.input).hint_text("Message VEXOR... (Ctrl+Enter to send)")
                );
                if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.send();
                }
                if ui.add_enabled(self.pending.is_none(), egui::Button::new(
                    egui::RichText::new("SEND").strong().color(red)
                )).clicked() {
                    self.send();
                }
                if ui.button("CLEAR").clicked() {
                    self.input.clear();
                    self.status = "INPUT CLEARED".into();
                }
            });
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Voice input is manual and uses Windows Speech Recognition; review the transcript before sending. SPEAK LAST uses Windows text-to-speech. Cloud requests send chat messages to Groq.").small().color(egui::Color32::GRAY));
        });
    }
}

fn log_startup(message: &str) {
    let path = data_dir().join("startup.log");
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{message}");
    }
}

fn main() -> eframe::Result<()> {
    std::panic::set_hook(Box::new(|info| {
        log_startup(&format!("PANIC: {info}"));
    }));
    log_startup("VEXOR starting; initializing native graphics window...");
    // Use the lightweight desktop OpenGL renderer; do not force WGPU/DX12.
    log_startup("Graphics backend selected: OpenGL (glow)");
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        vsync: true,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        viewport: egui::ViewportBuilder::default()
            .with_title("VEXOR — Da Vinci Killer")
            .with_inner_size([900.0, 600.0])
            .with_min_inner_size([680.0, 440.0]),
        ..Default::default()
    };
    let result = eframe::run_native("VEXOR", options, Box::new(|_cc| Ok(Box::new(VexorApp::new()))));
    if let Err(error) = &result {
        log_startup(&format!("WINDOW STARTUP ERROR: {error}"));
    } else {
        log_startup("VEXOR window closed normally.");
    }
    result
}
