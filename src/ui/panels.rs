//! Menus, the toolbar, screens and things on the left, properties on the right.

use super::app::{App, Export, Next};
use super::dialogs::Dialog;
use super::theme::{self, keys};
use crate::model::*;
use crate::samples;
use eframe::egui::{self, Align, Button, Color32, DragValue, FontId, Layout, Pos2, Rect, Response, RichText, Role, ScrollArea, Sense, Stroke, TextEdit, Ui, WidgetInfo, vec2};
use hexa_ui::{MAKER, primary_sized};
use std::ops::RangeInclusive;

fn item(ui: &mut Ui, on: bool, name: &str, key: &str) -> bool {
    ui.add_enabled(on, Button::new(name).shortcut_text(keys(key))).clicked()
}

pub fn menu(app: &mut App, ui: &mut Ui) {
    egui::MenuBar::new().ui(ui, |ui| {
        ui.menu_button("File", |ui| {
            if item(ui, true, "New", "Ctrl+N") {
                app.guard(Next::New);
            }
            if item(ui, true, "Open…", "Ctrl+O") {
                app.guard(Next::Open(None));
            }
            if item(ui, true, "Save", "Ctrl+S") {
                app.save(false);
            }
            if item(ui, true, "Save as…", "Ctrl+Shift+S") {
                app.save(true);
            }
            ui.separator();
            exports(app, ui);
            if cfg!(not(target_arch = "wasm32")) {
                ui.separator();
                if item(ui, true, "Quit", "") {
                    app.guard(Next::Quit);
                }
            }
        });
        ui.menu_button("Edit", |ui| {
            if item(ui, app.can_undo(), "Undo", "Ctrl+Z") {
                app.undo(true);
            }
            if item(ui, app.can_redo(), "Redo", "Ctrl+Y") {
                app.undo(false);
            }
            ui.separator();
            thing_menu(app, ui);
            ui.separator();
            if item(ui, true, "Select all", "Ctrl+A") {
                app.choose_all();
            }
        });
        ui.menu_button("Examples", |ui| {
            for (i, (name, _)) in samples::ALL.iter().enumerate() {
                if item(ui, true, name, "") {
                    app.guard(Next::Sample(i));
                }
            }
        });
        ui.menu_button("View", |ui| {
            if item(ui, true, if app.code { "Hide the code" } else { "Show the code" }, "Ctrl+E") {
                app.code = !app.code;
            }
            ui.checkbox(&mut app.settings.snap, "Line things up while moving");
            ui.separator();
            ui.menu_button("Theme", |ui| {
                for (name, v) in [("Dark", Some(true)), ("Light", Some(false)), ("Like the system", None)] {
                    ui.radio_value(&mut app.settings.dark, v, name);
                }
            });
            let mut on = app.animated();
            if ui.checkbox(&mut on, "Animations").changed() {
                app.settings.motion = Some(on);
            }
        });
        ui.menu_button("Help", |ui| {
            if item(ui, true, "First steps, mouse and keys", "F1") {
                app.dialog = Dialog::Help;
            }
            if item(ui, true, "All commands of the code", "") {
                (app.code, app.commands, app.sheet) = (true, true, false);
            }
        });
        if app.narrow {
            ui.separator();
            if ui.add_enabled(app.can_undo(), Button::new("Undo")).clicked() {
                app.undo(true);
            }
            if ui.add_enabled(app.can_redo(), Button::new("Redo")).clicked() {
                app.undo(false);
            }
            if ui.add_enabled(!app.chosen.is_empty(), Button::new("Delete")).clicked() {
                app.delete();
            }
        }
    });
}
fn exports(app: &mut App, ui: &mut Ui) {
    if item(ui, true, "Make a web page…", "Ctrl+Shift+E") {
        app.export(Export::Page);
    }
    if item(ui, true, "Make an app…", "") {
        app.take_name();
        app.dialog = super::dialogs::Dialog::Systems;
    }
}
/// What can be done with the chosen things.
pub fn thing_menu(app: &mut App, ui: &mut Ui) {
    let some = !app.chosen.is_empty();
    if item(ui, some, "Copy", "Ctrl+C") {
        app.copy();
    }
    if item(ui, true, "Paste", "Ctrl+V") {
        app.paste();
    }
    if item(ui, some, "Duplicate", "Ctrl+D") {
        app.duplicate();
    }
    if item(ui, some, "Delete", "Delete") {
        app.delete();
    }
    ui.separator();
    if item(ui, some, "To the front", "") {
        app.order(true);
    }
    if item(ui, some, "To the back", "") {
        app.order(false);
    }
}

/// A button with a picture above its name.
fn tile(ui: &mut Ui, sign: &str, tip: &str, on: bool, sense: Sense) -> Response {
    let g = ui.painter().layout_no_wrap(sign.into(), FontId::proportional(11.5), Color32::PLACEHOLDER);
    let (r, resp) = ui.allocate_exact_size(vec2((g.size().x + 14.0).max(46.0), 42.0), sense);
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, sign));
    let v = ui.style().interact(&resp);
    let c = v.text_color();
    let fill = if on { Some(ui.visuals().selection.bg_fill) } else { (resp.hovered() || resp.has_focus()).then_some(v.weak_bg_fill) };
    if let Some(f) = fill {
        ui.painter().rect_filled(r, 6.0, f);
    }
    theme::sign(ui.painter(), Rect::from_center_size(Pos2::new(r.center().x, r.top() + 14.0), vec2(18.0, 18.0)), sign, c);
    ui.painter().galley_with_override_text_color(Pos2::new(r.center().x - g.size().x / 2.0, r.top() + 25.0), g, c);
    resp.on_hover_text(keys(tip))
}
fn play_button(app: &mut App, ui: &mut Ui) {
    let on = app.run.is_some();
    if primary_sized(ui, &MAKER, if on { "Stop" } else { "Play" }, vec2(84.0, 32.0)).on_hover_text(keys(if on { "Back to the editor (Escape)" } else { "Try your app (F5)" })).clicked() {
        if on { app.stop() } else { app.play() }
    }
}
pub fn toolbar(app: &mut App, ui: &mut Ui) {
    // On a phone the tools are in one line that can be swiped.
    let line = Layout::left_to_right(Align::Center).with_main_wrap(!app.narrow);
    ui.with_layout(line, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if !app.narrow {
            play_button(app, ui);
            ui.separator();
        }
        if app.run.is_some() {
            ui.add_enabled_ui(false, |ui| ui.allocate_exact_size(vec2(1.0, 42.0), Sense::hover()));
            ui.label(RichText::new("Your app is running. Values that it saves are kept until you open another project.").weak());
            return;
        }
        for k in Kind::ALL {
            let (name, tip, _) = k.about();
            // Swiping must stay possible on a phone.
            let r = tile(ui, name, tip, false, if app.narrow { Sense::click() } else { Sense::click_and_drag() });
            if r.clicked() {
                app.add(k, None);
            }
            let at = ui.input(|i| i.pointer.latest_pos()).filter(|p| app.stage.0.contains(*p));
            if let Some(p) = at {
                if r.dragged() {
                    let (stage, s) = app.stage;
                    let new = Item::new(k);
                    let g = Rect::from_center_size(p, vec2(new.w.min(app.doc.w) as f32, new.h as f32) * s);
                    let q = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("ghost"))).with_clip_rect(stage);
                    q.rect(g, 4.0, theme::get(ui.ctx()).accent.gamma_multiply(0.2), Stroke::new(1.5, theme::get(ui.ctx()).accent), egui::StrokeKind::Inside);
                } else if r.drag_stopped() {
                    let at = (p - app.stage.0.min) / app.stage.1;
                    app.add(k, Some((at.x as f64, at.y as f64)));
                }
            }
        }
        if !app.narrow {
            ui.separator();
            if tile(ui, "Code", "What happens when something is pressed (Ctrl+E)", app.code, Sense::click()).clicked() {
                app.code = !app.code;
            }
        }
    });
}

/// For screen readers.
pub fn named(r: &Response, name: &str) {
    r.ctx.accesskit_node_builder(r.id, |a| a.set_label(name));
}
fn row(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(78.0, ui.spacing().interact_size.y), Sense::hover());
        ui.painter().with_clip_rect(r).text(r.left_center(), egui::Align2::LEFT_CENTER, name, FontId::proportional(13.0), ui.visuals().weak_text_color());
        add(ui);
    });
}
pub fn head(ui: &mut Ui, t: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(t).font(FontId::new(13.0, egui::FontFamily::Name(hexa_ui::BOLD.into()))));
}
/// A number that can be dragged or typed.
fn num(ui: &mut Ui, name: &str, v: &mut f64, unit: &str, range: RangeInclusive<f64>) -> bool {
    let mut hit = false;
    row(ui, name, |ui| hit = number(ui, name, v, unit, range, ui.available_width()));
    hit
}
fn number(ui: &mut Ui, name: &str, v: &mut f64, unit: &str, range: RangeInclusive<f64>, wide: f32) -> bool {
    let r = ui.add_sized([wide, 22.0], DragValue::new(v).speed(1.0).range(range).max_decimals(3).suffix(unit).update_while_editing(false));
    named(&r, name);
    r.changed()
}
fn two(ui: &mut Ui, name: &str, a: (&str, &mut f64), b: (&str, &mut f64), range: RangeInclusive<f64>) {
    row(ui, name, |ui| {
        let w = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
        number(ui, a.0, a.1, "", range.clone(), w);
        number(ui, b.0, b.1, "", range, w);
    });
}
fn line(ui: &mut Ui, name: &str, t: &mut String) {
    row(ui, name, |ui| named(&ui.add(TextEdit::singleline(t).desired_width(f32::INFINITY).char_limit(1000)), name));
}
/// The usual colour, one of the ready ones, or any.
fn colour(ui: &mut Ui, name: &str, c: &mut Option<Rgb>) {
    row(ui, name, |ui| {
        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(c.is_none(), "Usual").on_hover_text("The usual colour of this kind").clicked() {
                *c = None;
            }
            if let Some(v) = swatches(ui, name, *c) {
                *c = Some(v);
            }
        });
    });
}
fn swatches(ui: &mut Ui, name: &str, now: Option<Rgb>) -> Option<Rgb> {
    let mut out = None;
    for (n, c) in COLORS {
        let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{name}: {n}")));
        ui.painter().rect(r.shrink(1.5), 4.0, super::face::rgb(c), Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color), egui::StrokeKind::Inside);
        if now == Some(c) {
            ui.painter().rect_stroke(r, 5.0, Stroke::new(1.5, ui.visuals().text_color()), egui::StrokeKind::Inside);
        }
        if resp.on_hover_text(n).clicked() {
            out = Some(c);
        }
    }
    let mut c = now.unwrap_or([0x80, 0x80, 0x80]);
    let r = ui.color_edit_button_srgb(&mut c).on_hover_text("Any colour");
    named(&r, &format!("{name}: any colour"));
    if r.changed() { Some(c) } else { out }
}
/// The name of a thing or screen, which the code uses.
fn name(app: &mut App, ui: &mut Ui, id: u64, now: String) {
    row(ui, "Name", |ui| {
        let mut t = app.naming.clone().filter(|n| n.0 == id).map_or(now.clone(), |n| n.1);
        let r = ui.add(TextEdit::singleline(&mut t).desired_width(f32::INFINITY).char_limit(40)).on_hover_text("The code uses this name");
        named(&r, "Name");
        if r.changed() {
            app.naming = Some((id, t));
        }
        if r.lost_focus() {
            app.take_name();
        }
    });
}

/// Screens, and the things on the one that is shown.
pub fn outline(app: &mut App, ui: &mut Ui) {
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal(|ui| {
            head(ui, "Screens");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("+").on_hover_text("New screen").clicked() {
                    app.add_screen();
                }
            });
        });
        for n in 0..app.doc.screens.len() {
            let on = n == app.screen;
            if ui.add(Button::selectable(on, app.doc.screens[n].name.clone()).truncate()).clicked() {
                app.go_to(n);
                app.chosen.clear();
            }
        }
        head(ui, "On this screen");
        let more = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        let all: Vec<(u64, String, Kind, bool)> = app.doc.screens[app.screen].items.iter().rev().map(|i| (i.id, i.name.clone(), i.kind, i.code.iter().any(|c| !c.is_empty()))).collect();
        if all.is_empty() {
            ui.label(RichText::new("Nothing yet").weak());
        }
        for (id, name, kind, code) in all {
            let on = app.chosen.contains(&id);
            let r = ui.add(Button::selectable(on, format!("      {name}{}", if code { "  ·" } else { "" })).truncate());
            let c = ui.style().interact_selectable(&r, on).text_color();
            theme::sign(ui.painter(), Rect::from_center_size(Pos2::new(r.rect.left() + 14.0, r.rect.center().y), vec2(12.0, 12.0)), kind.about().0, c);
            named(&r, &name);
            if r.clicked() {
                app.choose(id, more);
            }
            if r.double_clicked() {
                app.show_code(Event::Item(id, 0));
            }
        }
    });
}

pub fn properties(app: &mut App, ui: &mut Ui) {
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match app.chosen[..] {
        [] => project(app, ui),
        [one] => thing(app, ui, one),
        _ => several(app, ui),
    });
}

fn project(app: &mut App, ui: &mut Ui) {
    if app.narrow {
        head(ui, "Screens");
        ui.horizontal_wrapped(|ui| {
            for n in 0..app.doc.screens.len() {
                if ui.selectable_label(n == app.screen, app.doc.screens[n].name.clone()).clicked() {
                    app.go_to(n);
                }
            }
            if ui.button("+").on_hover_text("New screen").clicked() {
                app.add_screen();
            }
        });
    }
    head(ui, "This screen");
    let (id, now) = (app.doc.screens[app.screen].id, app.doc.screens[app.screen].name.clone());
    name(app, ui, id, now);
    colour(ui, "Colour", &mut app.doc.screens[app.screen].color);
    happens(app, ui, &[(Event::Screen(id, 0), "When it opens"), (Event::Screen(id, 1), "Again and again")]);
    if !app.doc.screens[app.screen].code[1].trim().is_empty() {
        num(ui, "Every", &mut app.doc.screens[app.screen].every, " seconds", 0.02..=86_400.0);
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("Copy this screen").clicked() {
            app.copy_screen();
        }
        if app.doc.screens.len() > 1 && ui.button("Delete this screen").clicked() {
            app.delete_screen();
        }
    });

    head(ui, "The app");
    line(ui, "Title", &mut app.doc.name);
    let d = &mut app.doc;
    row(ui, "Made for", |ui| {
        let now = SIZES.iter().find(|s| (s.1, s.2) == (d.w, d.h)).map_or("Own size", |s| s.0);
        let c = egui::ComboBox::from_id_salt("made for").selected_text(now).width(ui.available_width()).show_ui(ui, |ui| {
            for (n, w, h) in SIZES {
                if ui.selectable_label(now == n, n).clicked() {
                    (d.w, d.h) = (w, h);
                }
            }
        });
        named(&c.response, "Made for");
    });
    two(ui, "Size", ("Width of the app", &mut d.w), ("Height of the app", &mut d.h), 100.0..=4000.0);
    row(ui, "Look", |ui| {
        ui.selectable_value(&mut d.dark, false, "Light");
        ui.selectable_value(&mut d.dark, true, "Dark");
    });
    row(ui, "Main colour", |ui| {
        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
        ui.horizontal_wrapped(|ui| {
            if let Some(c) = swatches(ui, "Main colour", Some(d.accent)) {
                d.accent = c;
            }
        });
    });
    happens(app, ui, &[(Event::Start, "When the app starts")]);
    ui.add_space(8.0);
    head(ui, "Finished?");
    exports(app, ui);
}

/// Buttons that lead to the code.
fn happens(app: &mut App, ui: &mut Ui, all: &[(Event, &str)]) {
    for (e, when) in all {
        let code = app.doc.code_of(*e).map_or("", |c| c.trim());
        let n = code.lines().filter(|l| !l.trim().is_empty()).count();
        let t = match n {
            0 => "Add what happens…".to_string(),
            1 => code.to_string(),
            n => format!("{n} lines of code"),
        };
        ui.add_space(2.0);
        ui.label(RichText::new(*when).weak());
        let r = ui.add_sized([ui.available_width(), 26.0], Button::new(RichText::new(t).font(if n == 1 { FontId::monospace(12.0) } else { FontId::proportional(13.0) })).truncate());
        named(&r, &format!("{when}: code"));
        if r.clicked() {
            app.show_code(*e);
        }
    }
}

fn thing(app: &mut App, ui: &mut Ui, id: u64) {
    let Some(i) = app.doc.item(id) else { return };
    let (kind, now) = (i.kind, i.name.clone());
    head(ui, kind.about().0);
    name(app, ui, id, now);
    if kind == Kind::Picture && ui.button("Choose a picture…").clicked() {
        app.ask_picture();
    }
    let Some(i) = app.doc.item_mut(id) else { return };
    match kind {
        Kind::Text | Kind::Area => {
            row(ui, "Text", |ui| named(&ui.add(TextEdit::multiline(&mut i.text).desired_rows(2).desired_width(f32::INFINITY)), "Text"));
        }
        Kind::Button | Kind::Field | Kind::Check => line(ui, "Text", &mut i.text),
        Kind::Choice | Kind::List => {
            row(ui, "Lines", |ui| {
                let mut t = i.items.join("\n");
                let r = ui.add(TextEdit::multiline(&mut t).desired_rows(3).desired_width(f32::INFINITY));
                named(&r, "Lines");
                if r.changed() {
                    i.items = if t.is_empty() { vec![] } else { t.split('\n').map(String::from).collect() };
                    i.chosen = if i.chosen > i.items.len() { 0 } else { i.chosen };
                }
            });
            let mut c = i.chosen as f64;
            if num(ui, "Chosen", &mut c, "", 0.0..=i.items.len() as f64) {
                i.chosen = c as usize;
            }
        }
        Kind::Slider => {
            two(ui, "From, to", ("From", &mut i.min), ("To", &mut i.max), -1e9..=1e9);
            i.max = i.max.max(i.min);
            num(ui, "Step", &mut i.step, "", 0.0..=1e9);
            num(ui, "Value", &mut i.value, "", i.min..=i.max);
            i.value = i.value.clamp(i.min, i.max);
        }
        Kind::Picture | Kind::Box => {}
    }
    if matches!(kind, Kind::Field | Kind::Area) {
        line(ui, "Hint", &mut i.hint);
    }
    if kind == Kind::Check {
        ui.checkbox(&mut i.on, "Ticked at the start");
    }
    let events: Vec<(Event, String)> = kind.events().iter().enumerate().map(|(n, e)| (Event::Item(id, n), format!("When it {e}"))).collect();
    let events: Vec<(Event, &str)> = events.iter().map(|e| (e.0, e.1.as_str())).collect();
    happens(app, ui, &events);

    let Some(i) = app.doc.item_mut(id) else { return };
    head(ui, "Look");
    if kind.has("size") {
        num(ui, "Letters", &mut i.size, "", 4.0..=200.0);
        row(ui, "", |ui| {
            ui.checkbox(&mut i.bold, "Bold");
        });
        if kind != Kind::Area && kind != Kind::Check {
            row(ui, "Aligned", |ui| {
                for (n, t) in ["Left", "Middle", "Right"].iter().enumerate() {
                    ui.selectable_value(&mut i.align, n as u8, *t);
                }
            });
        }
        colour(ui, "Letters", &mut i.color);
    }
    if kind != Kind::Slider && kind != Kind::Picture {
        colour(ui, "Background", &mut i.fill);
    }
    if kind != Kind::Slider {
        num(ui, "Round", &mut i.round, "", 0.0..=1000.0);
    }
    ui.checkbox(&mut i.visible, "Visible at the start");
    head(ui, "Place");
    two(ui, "Left, top", ("Left", &mut i.x), ("Top", &mut i.y), -1e5..=1e5);
    two(ui, "Size", ("Width", &mut i.w), ("Height", &mut i.h), 0.0..=1e4);
    ui.add_space(8.0);
    ends(app, ui);
}
fn ends(app: &mut App, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        if ui.button("Duplicate").clicked() {
            app.duplicate();
        }
        if ui.button("Delete").clicked() {
            app.delete();
        }
    });
}
fn several(app: &mut App, ui: &mut Ui) {
    head(ui, &format!("{} things", app.chosen.len()));
    ui.label(RichText::new("Line up").weak());
    ui.horizontal_wrapped(|ui| {
        for (n, t) in ["Left", "Centre", "Right", "Top", "Middle", "Bottom"].iter().enumerate() {
            if ui.button(*t).clicked() {
                app.line_up(n);
            }
        }
    });
    let c = app.chosen.clone();
    let mut all: Vec<&mut Item> = app.doc.screens[app.screen].items.iter_mut().filter(|i| c.contains(&i.id)).collect();
    let mut first = all[0].clone();
    let old = first.clone();
    head(ui, "Look");
    num(ui, "Letters", &mut first.size, "", 4.0..=200.0);
    colour(ui, "Letters", &mut first.color);
    colour(ui, "Background", &mut first.fill);
    num(ui, "Round", &mut first.round, "", 0.0..=1000.0);
    two(ui, "Size", ("Width", &mut first.w), ("Height", &mut first.h), 0.0..=1e4);
    // Only what was changed goes to the others.
    for i in &mut all {
        macro_rules! same { ($($f:ident),*) => { $(if first.$f != old.$f { i.$f = first.$f; })* } }
        same!(size, color, fill, round, w, h);
    }
    ui.add_space(8.0);
    ends(app, ui);
}

/// The lowest line: on a phone also the main buttons.
pub fn bar(app: &mut App, ui: &mut Ui) {
    ui.horizontal_centered(|ui| {
        if app.narrow {
            play_button(app, ui);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if app.run.is_none() {
                    if ui.selectable_label(app.sheet && !app.code, "Properties").clicked() {
                        app.sheet = !app.sheet || app.code;
                        app.code = false;
                    }
                    if ui.selectable_label(app.code, "Code").clicked() {
                        app.code = !app.code;
                    }
                }
                if let Some((t, _)) = &app.toast {
                    ui.add(egui::Label::new(RichText::new(t).weak().small()).truncate());
                }
            });
            return;
        }
        let t = match (&app.toast, app.run.is_some(), app.chosen.len()) {
            (Some((t, _)), ..) => RichText::new(t),
            (_, true, _) => RichText::new("Escape goes back to the editor.").weak(),
            (_, _, 0) => RichText::new("Click a thing to change it. Double-click it to say what happens.").weak(),
            (_, _, 1) => RichText::new("Drag to move, drag the corners to change the size. Alt moves freely, arrow keys move by one.").weak(),
            _ => RichText::new("Drag to move them all.").weak(),
        };
        ui.add(egui::Label::new(t.small()).truncate());
    });
}
