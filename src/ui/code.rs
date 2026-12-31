//! The code of the app: which piece, the editor, ready-made actions, and the list of commands.

use super::app::App;
use super::panels::named;
use super::theme;
use crate::lang::{self, COMMANDS, PROPS, Tok, WORDS};
use crate::model::{Event, Kind, MAX_CODE};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, RichText, ScrollArea, TextEdit, TextFormat, Ui, text::LayoutJob, vec2};

const SIZE: f32 = 13.0;

/// Text, words of the language, commands and things, numbers, texts, notes.
struct Tint([Color32; 6]);
impl Tint {
    fn new(ui: &Ui) -> Tint {
        let p = theme::get(ui.ctx());
        let c = |dark: [u8; 3], light: [u8; 3]| {
            let c = if ui.visuals().dark_mode { dark } else { light };
            Color32::from_rgb(c[0], c[1], c[2])
        };
        Tint([p.text, c([0xC6, 0x9B, 0xF2], [0x7B, 0x2F, 0xBE]), c([0x7C, 0xB8, 0xF0], [0x1B, 0x62, 0xB0]), c([0xF0, 0xB0, 0x72], [0xA8, 0x55, 0x00]), c([0x9C, 0xCF, 0x84], [0x2E, 0x7A, 0x1E]), ui.visuals().weak_text_color()])
    }
}
/// Cuts the code into coloured pieces.
fn colored(code: &str, t: &Tint, known: &dyn Fn(&str) -> bool) -> LayoutJob {
    let mut job = LayoutJob::default();
    let b = code.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let from = i;
        let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c >= 128;
        let kind = if b[i] == b'#' || b[i..].starts_with(b"//") {
            i += code[i..].find('\n').unwrap_or(b.len() - i);
            5
        } else if b[i] == b'"' {
            i += 1;
            while i < b.len() && b[i] != b'"' && b[i] != b'\n' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i = (i + 1).min(b.len());
            while !code.is_char_boundary(i) {
                i += 1;
            }
            4
        } else if b[i].is_ascii_digit() {
            while i < b.len() && (word(b[i]) || (b[i] == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit))) {
                i += 1;
            }
            3
        } else if word(b[i]) {
            while i < b.len() && word(b[i]) {
                i += 1;
            }
            let w = &code[from..i];
            if WORDS.contains(&w) { 1 } else if known(w) { 2 } else { 0 }
        } else {
            while i < b.len() && !word(b[i]) && b[i] != b'"' && b[i] != b'#' && !b[i..].starts_with(b"//") {
                i += 1;
            }
            0
        };
        job.append(&code[from..i], 0.0, TextFormat::simple(FontId::monospace(SIZE), t.0[kind]));
    }
    job.wrap.max_width = f32::INFINITY;
    job
}

/// Moves the lines inside of blocks to the right.
pub fn tidy(code: &str) -> String {
    let toks = lang::cut(code);
    let mut out = String::new();
    let (mut deep, mut from) = (0usize, 0);
    for line in code.split('\n') {
        let here: Vec<&Tok> = toks.iter().filter(|t| t.1.start >= from && t.1.start < from + line.len()).map(|t| &t.0).collect();
        from += line.len() + 1;
        let word = |t: Option<&&Tok>, w: &[&str]| matches!(t, Some(Tok::Word(x)) if w.contains(&x.as_str()));
        let count = |o: &[&str]| here.iter().filter(|t| matches!(t, Tok::Op(x) if o.contains(x))).count();
        let (open, close) = (count(&["[", "("]), count(&["]", ")"]));
        let first_closes = matches!(here.first(), Some(Tok::Op("]" | ")")));
        let at = deep.saturating_sub((word(here.first(), &["end", "else"]) || first_closes) as usize);
        if !line.trim().is_empty() {
            out += &"  ".repeat(at);
            out += line.trim();
        }
        out.push('\n');
        deep += open + word(here.first(), &["if", "repeat", "while", "for", "function"]) as usize;
        deep = deep.saturating_sub(close + word(here.first(), &["end"]) as usize);
    }
    out.pop();
    out
}

fn events(app: &mut App, ui: &mut Ui) {
    let wide = (ui.available_width() - if app.narrow { 150.0 } else { 330.0 }).clamp(110.0, 320.0);
    let c = egui::ComboBox::from_id_salt("event").selected_text(app.doc.when(app.event)).width(wide).truncate().height(320.0).show_ui(ui, |ui| {
        let here = app.doc.screens[app.screen].id;
        for e in app.doc.events() {
            let code = app.doc.code_of(e).is_some_and(|c| !c.trim().is_empty());
            // All pieces that have code, and those of this screen.
            let on_screen = match e {
                Event::Start => true,
                Event::Screen(s, _) => s == here,
                Event::Item(i, _) => app.doc.screens[app.screen].items.iter().any(|x| x.id == i),
            };
            if (code || on_screen) && ui.selectable_label(e == app.event, RichText::new(app.doc.when(e) + if code { "  ·" } else { "" })).clicked() {
                app.show_code(e);
            }
        }
    });
    named(&c.response, "When the code runs");
}

/// Ready-made lines for people who do not know the commands yet.
fn actions(app: &mut App, ui: &mut Ui) {
    let mut add: Option<String> = None;
    let pick = |ui: &mut Ui, title: &str, all: Vec<(String, String)>, add: &mut Option<String>| {
        if all.is_empty() {
            return;
        }
        ui.menu_button(title, |ui| {
            ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for (name, code) in all {
                    if ui.button(name).clicked() {
                        *add = Some(code);
                    }
                }
            });
        });
    };
    let of = |prop: &str, code: &dyn Fn(&str) -> String| app.doc.items().filter(|i| i.kind.has(prop)).map(|i| (i.name.clone(), code(&i.name))).collect::<Vec<_>>();
    let field = app.doc.screens[app.screen].items.iter().find(|i| i.kind == Kind::Field).map(|i| i.name.clone());
    let r = ui.menu_button("Add an action", |ui| {
        if ui.button("Show a message").clicked() {
            add = Some("message(\"Hello\")".into());
        }
        pick(ui, "Play a sound", crate::sound::SOUNDS.iter().map(|s| (s.0.to_string(), format!("sound(\"{}\")", s.0))).collect(), &mut add);
        pick(ui, "Go to a screen", app.doc.screens.iter().map(|s| (s.name.clone(), format!("go({})", s.name))).collect(), &mut add);
        ui.separator();
        pick(ui, "Change a text", of("text", &|n| format!("{n}.text = \"New text\"")), &mut add);
        pick(ui, "Change a colour", of("fill", &|n| format!("{n}.fill = \"red\"")), &mut add);
        pick(ui, "Show or hide", of("visible", &|n| format!("{n}.visible = not {n}.visible")), &mut add);
        pick(ui, "Move a thing", of("x", &|n| format!("{n}.x = {n}.x + 10")), &mut add);
        pick(ui, "Add a line to a list", of("items", &|n| format!("add({n}, {})", field.as_ref().map_or("\"Something\"".into(), |f| format!("{f}.text")))), &mut add);
        pick(ui, "Remove the chosen line", of("items", &|n| format!("if {n}.chosen > 0\n  remove({n}, {n}.chosen)\nend")), &mut add);
        ui.separator();
        if ui.button("Count up").clicked() {
            add = Some("points = load(\"points\", 0) + 1\nsave(\"points\", points)".into());
        }
        if ui.button("Only if something is true").clicked() {
            add = Some(format!("if {}\n  \nend", field.as_ref().map_or("points > 10".into(), |f| format!("{f}.text == \"\""))));
        }
        if ui.button("Several times").clicked() {
            add = Some("repeat 3 times\n  \nend".into());
        }
        if ui.button("Open a web page").clicked() {
            add = Some("open(\"https://example.org\")".into());
        }
    });
    r.response.on_hover_text("Adds finished lines, which you can change");
    if let Some(new) = add {
        if let Some(c) = app.doc.code_mut(app.event) {
            let old = c.trim_end();
            *c = if old.is_empty() { new } else { format!("{old}\n{new}") };
        }
        app.commands = false;
    }
}

/// Fills the panel, and never makes it larger.
pub fn show(app: &mut App, ui: &mut Ui) {
    let r = ui.available_rect_before_wrap();
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(r));
    inside.set_clip_rect(r.expand(4.0).intersect(ui.clip_rect()));
    panel(app, &mut inside);
    ui.advance_cursor_after_rect(r);
}
fn panel(app: &mut App, ui: &mut Ui) {
    let pal = theme::get(ui.ctx());
    ui.horizontal(|ui| {
        events(app, ui);
        actions(app, ui);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !app.narrow {
                if ui.button("Close").clicked() {
                    app.code = false;
                }
                if ui.selectable_label(app.commands, "Commands").on_hover_text("All commands and what they do").clicked() {
                    app.commands = !app.commands;
                }
                if ui.button("Tidy").on_hover_text("Moves the lines inside of blocks to the right").clicked()
                    && let Some(c) = app.doc.code_mut(app.event)
                {
                    *c = tidy(c);
                }
            }
        });
    });
    if app.narrow {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut app.commands, false, "Editor");
            ui.selectable_value(&mut app.commands, true, "Commands");
        });
    }
    ui.add_space(2.0);
    if app.commands {
        commands(ui);
        return;
    }
    app.look_over();
    let fault = app.fault.clone();
    let below = if fault.is_some() { 44.0 } else { 0.0 };
    let tint = Tint::new(ui);
    let e = app.event;
    let Some(mut code) = app.doc.code_of(e).cloned() else { return };
    let names: std::collections::HashSet<String> = app.doc.items().map(|i| i.name.clone()).chain(app.doc.screens.iter().map(|s| s.name.clone())).chain(lang::functions(&app.doc.code)).collect();
    let known = |w: &str| lang::command(w).is_some() || names.contains(w);
    let lines = code.split('\n').count();
    let gutter = 14.0 + 8.0 * lines.max(10).ilog10() as f32 + 8.0;
    let bad = fault.as_ref().filter(|f| f.0 == e).map(|f| f.1.line);
    let size = vec2(ui.available_width(), (ui.available_height() - below).max(40.0));
    let old = code.clone();
    egui::Frame::new().fill(pal.bg).corner_radius(4).show(ui, |ui| {
        ui.set_min_size(size);
        ScrollArea::both().id_salt(("code", e)).max_height(size.y).auto_shrink([false, false]).show(ui, |ui| {
            let mut layout = |ui: &Ui, t: &dyn egui::TextBuffer, _: f32| ui.fonts_mut(|f| f.layout_job(colored(t.as_str(), &tint, &known)));
            let edit = TextEdit::multiline(&mut code)
                .id(egui::Id::unique(("code", e)))
                .code_editor()
                .frame(egui::Frame::NONE.inner_margin(egui::Margin { left: gutter as i8, right: 8, top: 6, bottom: 6 }))
                .hint_text("Choose an action above, or write: message(\"Hello\")")
                .desired_width(f32::INFINITY)
                .min_size(size)
                .layouter(&mut layout);
            let out = edit.show(ui);
            named(&out.response, "Code");
            // Numbers of the lines.
            let mut n = 1;
            let mut first = true;
            for row in &out.galley.rows {
                let y = out.galley_pos.y + row.pos.y;
                if first {
                    let hit = bad == Some(n);
                    if hit {
                        ui.painter().rect_filled(Rect::from_min_size(Pos2::new(ui.clip_rect().left(), y), vec2(ui.clip_rect().width(), row.size.y)), 0.0, pal.error.gamma_multiply(0.18));
                    }
                    let c = if hit { pal.error } else { ui.visuals().weak_text_color().gamma_multiply(0.7) };
                    ui.painter().text(Pos2::new(out.galley_pos.x - 8.0, y), egui::Align2::RIGHT_TOP, n, FontId::monospace(SIZE - 1.0), c);
                }
                first = row.ends_with_newline;
                n += first as usize;
            }
        });
    });
    if code != old {
        if code.len() <= MAX_CODE {
            if let Some(c) = app.doc.code_mut(e) {
                *c = code;
            }
        } else {
            app.say("This is too much code");
        }
    }
    if let Some((at, f)) = fault {
        let t = if at == e { format!("Line {}: {}", f.line, f.text) } else { format!("{}, line {}: {}", app.doc.when(at), f.line, f.text) };
        ScrollArea::vertical().id_salt("fault").auto_shrink([false, false]).show(ui, |ui| {
            let r = ui.add(egui::Label::new(RichText::new(t).color(pal.error)).sense(if at == e { egui::Sense::hover() } else { egui::Sense::click() }));
            if at != e && r.on_hover_text("Show it").clicked() {
                app.show_code(at);
            }
        });
    }
}

const BASICS: &[(&str, &str)] = &[
    ("text1.text = \"Hello\"", "Changes a property of a thing"),
    ("points = 5", "Remembers a value under a name"),
    ("points += 1", "One more. Also -=, *= and /="),
    ("if points > 10 and check1.on\n  message(\"You win\")\nelse if points == 0\n  message(\"Try again\")\nelse\n  go(Start)\nend", "Only does something if it is true. Also <, <=, >=, !=, or, not"),
    ("repeat 10 times\n  points += 1\nend", "Does something several times. stop leaves it early"),
    ("while points < 10\n  points += 1\nend", "As long as something is true"),
    ("for name in list1.items\n  message(name)\nend", "Once for each line of a list"),
    ("names = [\"Ada\", \"Bob\"]\nnames[1] = \"Eve\"", "A list. The first one is number 1"),
    ("function double(n)\n  return n * 2\nend", "Your own command, for x = double(4). Write it at “When the app starts”"),
    ("local n = 5", "A value that only this piece of code knows"),
    ("// This is a note", "The app skips it"),
];

fn commands(ui: &mut Ui) {
    let accent = theme::get(ui.ctx()).accent;
    let head = |ui: &mut Ui, t: &str| {
        ui.add_space(8.0);
        ui.label(RichText::new(t).font(FontId::new(13.0, egui::FontFamily::Name(hexa_ui::BOLD.into()))));
    };
    let one = |ui: &mut Ui, code: &str, what: &str| {
        ui.add_space(2.0);
        ui.label(RichText::new(code).monospace().size(12.0).color(accent));
        ui.label(RichText::new(what).weak().small());
    };
    ScrollArea::vertical().id_salt("commands").auto_shrink([false, false]).show(ui, |ui| {
        head(ui, "The language");
        BASICS.iter().for_each(|(c, w)| one(ui, c, w));
        head(ui, "Properties");
        PROPS.iter().for_each(|(c, w)| one(ui, &format!(".{c}"), w));
        for (group, all) in COMMANDS {
            head(ui, group);
            all.iter().for_each(|c| one(ui, c.3, c.4));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::{Names, parse};
    #[test]
    fn colouring_keeps_every_letter() {
        let t = Tint([Color32::WHITE; 6]);
        for code in ["", "a = \"é\\\"x\" // ö\n# b\nmessage(1.5)", "\"open", "\"\\", "é = \"\\é", "a/b # c", "“x”"] {
            assert_eq!(colored(code, &t, &|_| false).text, code);
        }
    }
    #[test]
    fn help_and_tidy_are_right() {
        let names = Names { items: ["text1", "list1", "check1"].map(String::from).into(), screens: ["Start".to_string()].into(), ..Default::default() };
        for (c, _) in BASICS {
            assert!(parse(c, &names, true).is_ok(), "{c}");
            assert_eq!(tidy(c), *c);
        }
        assert_eq!(tidy("if a\nx = [\n1,\n2\n]\nelse\nrepeat 2\n    y = 1\nend\nend"), "if a\n  x = [\n    1,\n    2\n  ]\nelse\n  repeat 2\n    y = 1\n  end\nend");
        for (n, make) in crate::samples::ALL {
            assert_eq!(tidy(&make().code), make().code, "{n}");
        }
    }
}
