//! Questions, messages and help.

use super::app::{App, Export, Next};
#[cfg(not(target_arch = "wasm32"))]
use super::recovery::Recovery;
use super::theme;
#[cfg(target_arch = "wasm32")]
use super::web::Recovery;
use eframe::egui::{self, Id, Key, Modal, RichText, Ui};
use crate::make::System;
use hexa_ui::{MAKER, primary};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Dialog {
    #[default]
    None,
    Message(String),
    Unsaved(Next),
    Recover(Vec<PathBuf>),
    Help,
    /// For which system an app is made.
    Systems,
    /// The app is in this link.
    Link(String),
    /// Its kit is on its way.
    Making,
}

const HELP: &[(&str, &str)] = &[
    ("Try your app, stop it", "F5, Escape"),
    ("Add a thing", "Click it, or drag it to its place"),
    ("Choose several", "Shift and click, or drag a box"),
    ("Say what happens", "Double-click a thing"),
    ("Show the code", "Ctrl+E"),
    ("Move by one, by ten", "Arrow keys, with Shift"),
    ("Move without lining up", "Hold Alt"),
    ("Undo, redo", "Ctrl+Z, Ctrl+Y"),
    ("Copy, paste, duplicate, delete", "Ctrl+C, Ctrl+V, Ctrl+D, Delete"),
    ("New, open", "Ctrl+N, Ctrl+O"),
    ("Save, save as", "Ctrl+S, Ctrl+Shift+S"),
    ("Make a web page of it", "Ctrl+Shift+E"),
];
const STEPS: [&str; 4] = [
    "1. Put texts, fields and buttons on the screen.",
    "2. Double-click a button and add an action, for example “Show a message”.",
    "3. Press Play to try it.",
    "4. In the File menu, make a web page or an app of it, for any system.",
];

/// This program is its own kit for the system it runs on.
fn own(s: System) -> Export {
    let here = (s == System::Windows && cfg!(all(windows, target_pointer_width = "64")))
        || (s == System::Windows32 && cfg!(all(windows, target_pointer_width = "32")))
        || (s == System::Linux && cfg!(all(target_os = "linux", target_arch = "x86_64")));
    if here { Export::Program } else { Export::For(s) }
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    app.finish();
    let d = app.dialog.clone();
    if d == Dialog::None {
        return;
    }
    let r = Modal::new(Id::unique("dialog")).frame(egui::Frame::popup(&ctx.global_style()).inner_margin(16)).show(ctx, |ui| {
        ui.set_max_width(hexa_ui::fit(ui.ctx(), 460.0));
        match &d {
            Dialog::Message(t) => {
                ui.label(t);
                ui.add_space(10.0);
                if primary(ui, &MAKER, "OK").clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                    app.dialog = Dialog::None;
                }
            }
            Dialog::Systems => {
                ui.heading("Make an app for");
                ui.add_space(6.0);
                let wide = egui::vec2(ui.available_width(), 44.0);
                for s in System::ALL {
                    if ui.add_sized(wide, egui::Button::new(s.name()).right_text(RichText::new(s.about()).small().weak())).clicked() {
                        app.dialog = Dialog::None;
                        app.export(own(s));
                    }
                }
                let about = RichText::new("A link for the Home Screen").small().weak();
                if ui.add_sized(wide, egui::Button::new("iPhone and iPad").right_text(about)).clicked() {
                    app.dialog = Dialog::None;
                    app.export(Export::Link);
                }
                ui.add_space(6.0);
                ui.label(RichText::new("The link also works in every other browser, without installing anything.").weak());
                ui.add_space(10.0);
                if ui.button("Cancel").clicked() {
                    app.dialog = Dialog::None;
                }
            }
            Dialog::Link(t) => {
                ui.heading("Your app is a link");
                ui.add_space(6.0);
                let code = crate::link::qr(t);
                if let Some((n, dark)) = &code {
                    ui.label("Point the camera of the phone at this:");
                    ui.add_space(4.0);
                    ui.vertical_centered(|ui| {
                        let side = ui.available_width().min(ui.ctx().content_rect().height() * 0.5).min(420.0);
                        let (r, resp) = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::hover());
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "QR code of your app"));
                        ui.painter().rect_filled(r, 6.0, egui::Color32::WHITE);
                        // Readers need the white edge.
                        let k = side / (*n as f32 + 8.0);
                        let mut m = egui::Mesh::default();
                        for i in (0..n * n).filter(|i| dark[*i]) {
                            let p = r.min + egui::vec2((i % n + 4) as f32, (i / n + 4) as f32) * k;
                            m.add_colored_rect(egui::Rect::from_min_size(p, egui::Vec2::splat(k + 0.05)), egui::Color32::BLACK);
                        }
                        ui.painter().add(m);
                    });
                } else {
                    ui.label("Copy the link and send it to the phone, for example by e-mail.");
                }
                ui.add_space(6.0);
                ui.label("On an iPhone or iPad, open it in Safari, tap Share, then Add to Home Screen.");
                ui.label(RichText::new("The whole app is in the link, so nothing is uploaded. If you change the app, make a new link.").weak());
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if primary(ui, &MAKER, "Copy link").clicked() {
                        ui.ctx().copy_text(t.clone());
                        app.say("Copied");
                    }
                    if ui.button("Open").clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(t));
                    }
                    if ui.button("Close").clicked() {
                        app.dialog = Dialog::None;
                    }
                });
            }
            Dialog::Making => {
                let name = app.making.as_ref().map_or("", |m| m.system.name());
                ui.heading(format!("Making your app for {name}"));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Getting what this system needs. The first time takes a little longer.");
                });
                ui.add_space(10.0);
                if ui.button("Cancel").clicked() {
                    (app.making, app.dialog) = (None, Dialog::None);
                }
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            }
            Dialog::Unsaved(next) => {
                ui.heading("Save your changes?");
                ui.label(format!("{} has changes that are not saved.", app.name()));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if primary(ui, &MAKER, "Save").clicked() {
                        app.dialog = Dialog::None;
                        if app.save(false) {
                            app.go(next.clone());
                        }
                    }
                    if ui.button("Don't save").clicked() {
                        app.go(next.clone());
                    }
                    if ui.button("Cancel").clicked() {
                        app.dialog = Dialog::None;
                    }
                });
            }
            Dialog::Recover(files) => recover(app, ui, files),
            Dialog::Help => {
                ui.heading("First steps");
                STEPS.iter().for_each(|t| _ = ui.label(*t));
                ui.label(RichText::new("The Examples menu has finished apps to look into.").weak());
                ui.add_space(8.0);
                ui.heading("Mouse and keys");
                ui.add_space(4.0);
                let narrow = hexa_ui::narrow(ui.ctx());
                egui::ScrollArea::vertical().max_height(ui.ctx().content_rect().height() * 0.42).auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("help").num_columns(if narrow { 1 } else { 2 }).spacing([24.0, 6.0]).show(ui, |ui| {
                        for (what, how) in HELP {
                            ui.label(*what);
                            if narrow {
                                ui.end_row();
                            }
                            ui.label(RichText::new(theme::keys(how)).weak());
                            ui.end_row();
                        }
                    });
                });
                ui.add_space(6.0);
                ui.label(RichText::new(format!("HexaMaker {}  ·  {}", env!("CARGO_PKG_VERSION"), app.graphics)).weak().small());
                ui.add_space(8.0);
                if primary(ui, &MAKER, "Close").clicked() {
                    app.dialog = Dialog::None;
                }
            }
            Dialog::None => {}
        }
    });
    // Left work must be kept or thrown away on purpose.
    if r.should_close() && app.dialog == d && !matches!(d, Dialog::Recover(_)) {
        app.dialog = Dialog::None;
    }
}

fn recover(app: &mut App, ui: &mut Ui, files: &[PathBuf]) {
    ui.heading("Recover unsaved work?");
    ui.label("HexaMaker did not close normally. This work was not saved:");
    ui.add_space(6.0);
    let mut left = files.to_vec();
    let mut open = None;
    for f in files {
        ui.horizontal(|ui| {
            ui.label(Recovery::time(f).unwrap_or_else(|| "Unknown time".into()));
            // One document fits into a window, so the others stay for the next start.
            if primary(ui, &MAKER, "Open").clicked() {
                open = Some(f.clone());
            }
            if ui.button("Delete").clicked() {
                Recovery::discard(f);
                left.retain(|x| x != f);
            }
        });
    }
    ui.add_space(8.0);
    let later = ui.button("Later").clicked();
    if let Some(f) = open {
        app.dialog = Dialog::None;
        app.recover(&f);
    } else if later || left.is_empty() {
        app.dialog = Dialog::None;
    } else {
        app.dialog = Dialog::Recover(left);
    }
}
