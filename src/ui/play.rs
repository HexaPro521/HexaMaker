//! An app while it runs: inside HexaMaker, or alone as a program.

use super::face::{self, Look, Pictures};
use crate::model::Event;
use crate::run::{Machine, Wish};
use eframe::egui::{self, Id, Key, Modal, Rect, Ui};

const KEYS: [(Key, &str); 6] = [(Key::ArrowLeft, "left"), (Key::ArrowRight, "right"), (Key::ArrowUp, "up"), (Key::ArrowDown, "down"), (Key::Space, "space"), (Key::Enter, "enter")];

/// Draws the app into a rectangle and lets it react. `most` is the largest scale.
pub fn show(m: &mut Machine, pics: &mut Pictures, ui: &mut Ui, r: Rect, most: f32) {
    let ctx = ui.ctx().clone();
    let look = Look::new(m.doc.dark, m.doc.accent);
    // Written on the back of the app: messages stop everything until they are read.
    let quiet = !m.messages.is_empty();
    m.keys.clear();
    if !quiet && !ctx.text_edit_focused() {
        ctx.input(|i| {
            m.keys.extend(KEYS.iter().filter(|k| i.key_down(k.0)).map(|k| k.1.to_string()));
            m.keys.extend(i.keys_down.iter().map(|k| k.name().to_lowercase()).filter(|k| k.len() == 1));
        });
    }
    // The last frame of the pointer decides what is held, and time comes before new events.
    m.advance(ctx.input(|i| i.stable_dt).min(0.25) as f64);

    let s = m.screen;
    let bg = m.doc.screens[s].color.map_or(look.bg, face::rgb);
    let (stage, k) = face::fit(r, m.doc.w, m.doc.h, most);
    ui.painter().rect_filled(stage, 0.0, bg);
    let mut events = vec![];
    let mut held = None;
    let acts: Vec<bool> = m.doc.screens[s].items.iter().map(|i| m.reacts(i.id)).collect();
    ui.scope_builder(egui::UiBuilder::new().max_rect(stage), |ui| {
        ui.set_clip_rect(stage.intersect(ui.clip_rect()));
        if quiet {
            ui.disable();
        }
        let doc = &mut m.doc;
        for (i, acts) in doc.screens[s].items.iter_mut().zip(acts).filter(|i| i.0.visible) {
            let (e, h) = face::live(ui, i, face::place(stage, i, k), k, &look, pics, &doc.pictures, acts);
            events.extend(e.into_iter().map(|n| Event::Item(i.id, n)));
            if h {
                held = Some(i.id);
            }
        }
    });
    m.held = held;
    for e in events {
        m.event(e);
    }
    if m.screen != s {
        ctx.memory_mut(|m| m.stop_text_input());
        ctx.request_repaint();
    }
    for w in m.wishes.drain(..) {
        match w {
            Wish::Open(u) => ctx.open_url(egui::OpenUrl::new_tab(u)),
            Wish::Copy(t) => ctx.copy_text(t),
            Wish::Sound(t) => crate::sound::play(&t),
        }
    }
    if let Some(t) = m.messages.front().cloned() {
        let done = Modal::new(Id::unique("app message")).show(&ctx, |ui| {
            ui.set_max_width(hexa_ui::fit(ui.ctx(), 380.0));
            egui::ScrollArea::vertical().max_height(ui.ctx().content_rect().height() * 0.6).show(ui, |ui| ui.label(t));
            ui.add_space(10.0);
            let b = ui.add(egui::Button::new(egui::RichText::new("OK").color(egui::Color32::WHITE)).fill(look.accent.lerp_to_gamma(egui::Color32::BLACK, 0.2)).min_size(egui::vec2(90.0, 30.0)));
            // Not the Enter that has just led to this message.
            b.clicked() || (quiet && ui.input(|i| i.key_pressed(Key::Enter)))
        });
        if done.inner || done.should_close() {
            m.messages.pop_front();
            ctx.request_repaint();
        }
    } else if let Some(t) = m.ticks() {
        ctx.request_repaint_after_secs(t as f32);
    }
}

/// The window of an app that was made into a program.
#[cfg(any(windows, target_os = "linux"))]
pub struct Player {
    pub machine: Machine,
    pics: Pictures,
    kept: Option<std::path::PathBuf>,
    pub trouble: Option<String>,
}
#[cfg(any(windows, target_os = "linux"))]
impl Player {
    pub fn new(cc: &eframe::CreationContext, doc: &crate::model::Document, code: crate::lang::Built, kept: Option<std::path::PathBuf>) -> Player {
        let ctx = &cc.egui_ctx;
        ctx.set_fonts(hexa_ui::fonts());
        hexa_ui::install(ctx, &hexa_ui::MAKER);
        ctx.set_theme(if doc.dark { egui::ThemePreference::Dark } else { egui::ThemePreference::Light });
        let old = kept.as_ref().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Player { machine: Machine::new(doc, code, old), pics: Pictures::default(), kept, trouble: None }
    }
}
#[cfg(any(windows, target_os = "linux"))]
impl eframe::App for Player {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let m = &mut self.machine;
        let bg = m.doc.screens[m.screen].color.map_or(Look::new(m.doc.dark, m.doc.accent).bg, face::rgb);
        let r = ui.max_rect();
        ui.painter().rect_filled(r, 0.0, bg);
        show(m, &mut self.pics, ui, r, 10.0);
        if let Some((e, f)) = m.fault.take() {
            m.messages.push_back(format!("There is a mistake in this app.\n{}, line {}: {}", m.doc.when(e), f.line, f.text));
        }
        if std::mem::take(&mut m.kept_changed)
            && let Some(f) = &self.kept
        {
            let _ = f.parent().map(std::fs::create_dir_all);
            let r = crate::io::write_atomic(f, &serde_json::to_vec(&m.kept).unwrap_or_default());
            if let (Err(e), None) = (r, &self.trouble) {
                m.messages.push_back(format!("Nothing can be kept. {e}"));
                self.trouble = Some(e);
            }
        }
    }
}
