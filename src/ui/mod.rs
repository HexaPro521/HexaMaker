//! The user interface.

pub mod app;
pub mod code;
pub mod dialogs;
pub mod face;
#[cfg(not(target_arch = "wasm32"))]
pub mod gpu;
pub mod motion;
pub mod panels;
pub mod play;
#[cfg(not(target_arch = "wasm32"))]
pub mod recovery;
pub mod stage;
pub mod theme;

#[cfg(target_arch = "wasm32")]
pub mod web;

use app::{App, Export, Next};
use eframe::egui::{self, Frame, Key, KeyboardShortcut, Margin, Modifiers, Panel, ViewportCommand};

pub struct Gui {
    pub app: App,
    title: String,
    dark: Option<Option<bool>>,
    /// Counts presses of the pointer, to tell one drag from the next.
    presses: u64,
}

impl Gui {
    pub fn new(cc: &eframe::CreationContext, app: App) -> Gui {
        let ctx = &cc.egui_ctx;
        ctx.set_fonts(hexa_ui::fonts());
        hexa_ui::install(ctx, &hexa_ui::MAKER);
        hexa_ui::motion(ctx, app.animated());
        Gui { app, title: String::new(), dark: None, presses: 0 }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let app = &mut self.app;
        app.now = ctx.input(|i| i.time);
        let on = app.animated();
        if (ctx.global_style().animation_time > 0.0) != on {
            hexa_ui::motion(&ctx, on);
        }
        if self.dark != Some(app.settings.dark) {
            self.dark = Some(app.settings.dark);
            ctx.set_theme(match app.settings.dark {
                None => egui::ThemePreference::System,
                Some(true) => egui::ThemePreference::Dark,
                Some(false) => egui::ThemePreference::Light,
            });
        }
        if ctx.input(|i| i.viewport().close_requested()) && !app.quit {
            app.commit(None);
            if app.dirty() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                app.guard(Next::Quit);
            } else {
                app.quit = true;
            }
        }
        #[cfg(target_arch = "wasm32")]
        web::update(app, &ctx);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(f) = ctx.input(|i| i.raw.dropped_files.first().cloned()) {
            app.arrive(f.path(), true);
        }
        if let Some((_, end)) = &app.toast {
            let left = (*end - app.now) as f32;
            if left < 0.0 { app.toast = None } else { ctx.request_repaint_after_secs(left + 0.05) }
        }
        app.autosave();
        if app.dirty() && app.recovery.is_some() {
            ctx.request_repaint_after_secs(10.0);
        }
        if app.dialog == dialogs::Dialog::None && !egui::Popup::is_any_open(&ctx) {
            keys(app, &ctx);
        }

        let p = theme::get(&ctx);
        let bar = |x: i8, y: i8| Frame::new().inner_margin(Margin::symmetric(x, y)).fill(p.panel);
        hexa_ui::follow_touch(&ctx);
        hexa_ui::strip(ui, &hexa_ui::MAKER);
        app.narrow = hexa_ui::narrow(&ctx);
        let still = app.run.is_none();
        if app.narrow {
            // A phone: the screen stays in sight, and the rest covers its lower part.
            Panel::top("menu").frame(bar(6, 2)).show(ui, |ui| hexa_ui::swipe(ui, "menu", |ui| panels::menu(app, ui)));
            Panel::bottom("bar").frame(bar(8, 0)).exact_size(46.0).show(ui, |ui| panels::bar(app, ui));
            if still {
                Panel::bottom("tools").frame(bar(6, 4)).show(ui, |ui| hexa_ui::swipe(ui, "tools", |ui| panels::toolbar(app, ui)));
                let half = ctx.content_rect().height() * 0.45;
                if app.code {
                    Panel::bottom("code").frame(bar(8, 6)).exact_size(half).resizable(false).show(ui, |ui| code::show(app, ui));
                } else if app.sheet {
                    Panel::bottom("sheet").frame(bar(12, 8)).exact_size(half).resizable(false).show(ui, |ui| panels::properties(app, ui));
                }
            }
        } else {
            Panel::top("menu").frame(bar(6, 2)).show(ui, |ui| panels::menu(app, ui));
            Panel::top("tools").frame(bar(6, 4)).show(ui, |ui| panels::toolbar(app, ui));
            Panel::bottom("bar").frame(bar(8, 0)).exact_size(26.0).show(ui, |ui| panels::bar(app, ui));
            if still {
                Panel::left("outline").frame(bar(10, 8)).default_size(170.0).size_range(130.0..=320.0).show(ui, |ui| panels::outline(app, ui));
                Panel::right("properties").frame(bar(10, 8)).default_size(270.0).size_range(240.0..=420.0).show(ui, |ui| panels::properties(app, ui));
                if app.code {
                    Panel::bottom("code").frame(bar(8, 6)).default_size(250.0).size_range(140.0..=560.0).resizable(true).show(ui, |ui| code::show(app, ui));
                }
            }
        }
        egui::CentralPanel::no_frame().show(ui, |ui| stage::show(app, ui));
        dialogs::show(app, &ctx);
        #[cfg(target_arch = "wasm32")]
        web::can_go_back(app.dialog != dialogs::Dialog::None || app.run.is_some() || (app.narrow && (app.sheet || app.code)) || egui::Popup::is_any_open(&ctx));

        if ctx.input(|i| i.pointer.any_pressed()) {
            self.presses += 1;
        }
        let held = ctx.input(|i| i.pointer.any_down() || i.pointer.any_released());
        let key = match ctx.memory(|m| m.focused()) {
            Some(f) if ctx.text_edit_focused() => Some(f.value()),
            _ if held => Some(self.presses),
            _ => None,
        };
        app.commit(key);
        app.store_settings();
        #[cfg(target_arch = "wasm32")]
        if let Some(kinds) = app.pick.take() {
            web::pick(&ctx, kinds);
        }
        let t = app.title();
        if t != self.title {
            #[cfg(target_arch = "wasm32")]
            web::state(&t, app.dirty());
            ctx.send_viewport_cmd(ViewportCommand::Title(t.clone()));
            self.title = t;
        }
        if app.quit {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

impl eframe::App for Gui {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

/// Runs shortcuts. Those without Ctrl only work while nothing is typed.
fn keys(app: &mut App, ctx: &egui::Context) {
    let hit = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)));
    let (ctrl, shift) = (Modifiers::COMMAND, Modifiers::COMMAND | Modifiers::SHIFT);
    if app.run.is_some() {
        // All other keys belong to the app that is tried out.
        let reading = app.run.as_ref().is_some_and(|m| !m.messages.is_empty());
        if hit(Modifiers::NONE, Key::F5) || (!reading && hit(Modifiers::NONE, Key::Escape)) {
            app.stop();
        }
        return;
    }
    if hit(Modifiers::NONE, Key::F5) {
        app.take_name();
        app.play();
    }
    if hit(shift, Key::E) {
        app.export(Export::Page);
    }
    if hit(shift, Key::S) {
        app.save(true);
    }
    if hit(ctrl, Key::S) {
        app.save(false);
    }
    if hit(ctrl, Key::O) {
        app.guard(Next::Open(None));
    }
    if hit(ctrl, Key::N) {
        app.guard(Next::New);
    }
    if hit(Modifiers::NONE, Key::F1) {
        app.dialog = dialogs::Dialog::Help;
    }
    if hit(ctrl, Key::E) {
        app.code = !app.code;
    }
    if ctx.text_edit_focused() {
        return;
    }
    if hit(shift, Key::Z) || hit(ctrl, Key::Y) {
        app.undo(false);
    }
    if hit(ctrl, Key::Z) {
        app.undo(true);
    }
    if hit(ctrl, Key::D) {
        app.duplicate();
    }
    if hit(ctrl, Key::A) {
        app.choose_all();
    }
    // The system turns Ctrl+C and Ctrl+V into these.
    let (copy, cut, paste) = ctx.input(|i| (i.events.contains(&egui::Event::Copy), i.events.contains(&egui::Event::Cut), i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))));
    if (copy || cut) && !app.chosen.is_empty() {
        app.copy();
        // An empty clipboard would give no Paste.
        ctx.copy_text("HexaMaker".into());
        if cut {
            app.delete();
        }
    }
    if paste || hit(ctrl, Key::V) {
        app.paste();
    }
    if hit(Modifiers::NONE, Key::Delete) || hit(Modifiers::NONE, Key::Backspace) {
        app.delete();
    }
    if !app.chosen.is_empty() && ctx.memory(|m| m.focused()).is_none_or(|f| f == egui::Id::unique("stage")) {
        for (m, by) in [(Modifiers::SHIFT, 10.0), (Modifiers::NONE, 1.0)] {
            for (k, x, y) in [(Key::ArrowLeft, -by, 0.0), (Key::ArrowRight, by, 0.0), (Key::ArrowUp, 0.0, -by), (Key::ArrowDown, 0.0, by)] {
                if hit(m, k) {
                    app.nudge(x, y);
                }
            }
        }
    }
    if hit(Modifiers::NONE, Key::Escape) {
        if app.narrow && (app.sheet || app.code) {
            (app.sheet, app.code) = (false, false);
        } else {
            app.chosen.clear();
        }
    }
}
