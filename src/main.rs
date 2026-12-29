#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use rusqlite::{params, Connection};
use std::{path::PathBuf, time::SystemTime};

struct VexorApp {
    input: String,
    messages: Vec<(String, String)>,
    status: String,
    db: Option<Connection>,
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

        let mut app = Self {
            input: String::new(),
            messages: Vec::new(),
            status: if db.is_some() { "LOCAL MEMORY ONLINE" } else { "MEMORY UNAVAILABLE" }.into(),
            db,
        };
        app.load_history();
        if app.messages.is_empty() {
            app.messages.push(("VEXOR".into(), "Systems online. I'm VEXOR. The local interface is ready; connect an AI provider in a future setup step to enable cloud reasoning.".into()));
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

    fn send(&mut self) {
        let text = self.input.trim().to_owned();
        if text.is_empty() { return; }
        self.input.clear();
        self.save_message("YOU", &text);
        self.messages.push(("YOU".into(), text.clone()));

        let reply = format!(
            "I received: “{}”\n\nMy local interface is running. Cloud AI, voice, and screen understanding are the next modules to connect.",
            text
        );
        self.save_message("VEXOR", &reply);
        self.messages.push(("VEXOR".into(), reply));
    }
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
        let panel = egui::Color32::from_rgb(13, 15, 20);
        let card = egui::Color32::from_rgb(23, 26, 34);
        let red = egui::Color32::from_rgb(232, 55, 65);
        ctx.set_visuals(egui::Visuals::dark());

        egui::TopBottomPanel::top("header").frame(
            egui::Frame::default().fill(panel).inner_margin(egui::Margin::symmetric(20, 16))
        ).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("V E X O R").size(25.0).strong().color(red));
                ui.add_space(12.0);
                ui.label(egui::RichText::new("DA VINCI KILLER  //  v0.1.0").small().color(egui::Color32::GRAY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
                ui.label("○  Cloud brain");
                ui.label("○  Voice input");
                ui.label("○  Voice output");
                ui.label("○  Screen vision");
                ui.label("○  PC automation");
                ui.add_space(24.0);
                ui.separator();
                ui.label(egui::RichText::new("RESOURCE PROFILE").small().strong());
                ui.label(egui::RichText::new("LOW-MEMORY MODE").color(egui::Color32::LIGHT_GREEN).small());
                ui.label(egui::RichText::new("Cloud inference planned").small().color(egui::Color32::GRAY));
            });

        egui::CentralPanel::default().frame(
            egui::Frame::default().fill(panel).inner_margin(egui::Margin::same(20))
        ).show(ctx, |ui| {
            ui.heading("Command interface");
            ui.label(egui::RichText::new("Local shell ready. No commands are executed by this preview build.").color(egui::Color32::GRAY).small());
            ui.add_space(14.0);

            egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                for (role, body) in &self.messages {
                    let is_user = role == "YOU";
                    egui::Frame::default()
                        .fill(if is_user { egui::Color32::from_rgb(31, 34, 43) } else { card })
                        .rounding(egui::Rounding::same(8))
                        .inner_margin(12.0)
                        .outer_margin(egui::Margin::symmetric(0, 8))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(role).strong().color(if is_user { egui::Color32::LIGHT_BLUE } else { red }));
                            ui.add_space(4.0);
                            ui.label(body);
                        });
                }
            });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let response = ui.add_sized(
                    [ui.available_width() - 90.0, 38.0],
                    egui::TextEdit::singleline(&mut self.input).hint_text("Enter a message...")
                );
                if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.send();
                }
                if ui.add_sized([80.0, 38.0], egui::Button::new(egui::RichText::new("SEND").strong().color(red))).clicked() {
                    self.send();
                }
            });
            ui.add_space(8.0);
            ui.label(egui::RichText::new("VEXOR is a local prototype. Connect a provider before sending private data to any cloud service.").small().color(egui::Color32::GRAY));
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("VEXOR — Da Vinci Killer")
            .with_inner_size([900.0, 600.0])
            .with_min_inner_size([680.0, 440.0]),
        ..Default::default()
    };
    eframe::run_native("VEXOR", options, Box::new(|_cc| Ok(Box::new(VexorApp::new()))))
}
