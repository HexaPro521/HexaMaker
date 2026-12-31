//! Uses the real program off-screen: with the mouse, the keys and by touch.
//! Pictures are left in target/tmp/shots.

use eframe::egui::{Event as Ev, Key, Modifiers, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use hexamaker::model::*;
use hexamaker::ui::{Gui, app::App, app::Export, app::Next, dialogs::Dialog};
use std::path::{Path, PathBuf};

type H = Harness<'static, Gui>;
const CTRL: Modifiers = Modifiers::COMMAND;

fn start() -> H {
    hexamaker::sound::SILENT.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut h = Harness::builder().with_step_dt(1.0 / 60.0).with_size(vec2(1280.0, 860.0)).wgpu().build_eframe(|cc| {
        let mut app = App::new(None);
        app.settings.motion = Some(false);
        Gui::new(cc, app)
    });
    h.run_steps(4);
    h
}
fn dir() -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shots");
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn shot(h: &mut H, name: &str) {
    h.render().unwrap().save(dir().join(format!("{name}.png"))).unwrap();
}
fn app(h: &mut H) -> &mut App {
    &mut h.state_mut().app
}
fn press(h: &mut H, name: &str) {
    // The tools come before the properties, which can have the same names.
    h.get_all_by_label(name).next().unwrap_or_else(|| panic!("no {name}")).click();
    h.run_steps(3);
}
fn key(h: &mut H, m: Modifiers, k: Key) {
    h.key_press_modifiers(m, k);
    h.run_steps(3);
}
fn write(h: &mut H, t: &str) {
    h.event(Ev::Text(t.into()));
    h.run_steps(2);
}
/// Where a point of the design is in the window.
fn at(h: &mut H, x: f64, y: f64) -> Pos2 {
    let (r, k) = app(h).stage;
    r.min + vec2(x as f32, y as f32) * k
}
fn button(h: &mut H, p: Pos2, down: bool, m: Modifiers) {
    h.event(Ev::PointerMoved(p));
    h.event(Ev::PointerButton { pos: p, button: PointerButton::Primary, pressed: down, modifiers: m });
    h.run_steps(1);
}
fn drag(h: &mut H, a: Pos2, b: Pos2) {
    button(h, a, true, Modifiers::NONE);
    for i in 1..=8 {
        h.event(Ev::PointerMoved(a + (b - a) * (i as f32 / 8.0)));
        h.run_steps(1);
    }
    button(h, b, false, Modifiers::NONE);
    h.run_steps(30);
}
fn click(h: &mut H, p: Pos2) {
    button(h, p, true, Modifiers::NONE);
    button(h, p, false, Modifiers::NONE);
    h.run_steps(30);
}
fn one(h: &mut H, name: &str) -> Item {
    let a = app(h);
    a.run.as_ref().map_or(&a.doc, |m| &m.doc).items().find(|i| i.name == name).unwrap_or_else(|| panic!("no {name}")).clone()
}
fn sample(h: &mut H, name: &str) {
    let n = hexamaker::samples::ALL.iter().position(|s| s.0 == name).unwrap();
    app(h).go(Next::Sample(n));
    h.run_steps(3);
}

/// A first app, made only with the mouse and the keys.
#[test]
fn make_an_app() {
    let mut h = start();
    shot(&mut h, "empty");
    press(&mut h, "Field");
    press(&mut h, "Button");
    press(&mut h, "Text");
    let (f, b, t) = (one(&mut h, "field1"), one(&mut h, "button1"), one(&mut h, "text1"));
    assert!(b.y >= f.y + f.h && t.y >= b.y + b.h, "{} {} {}", f.y, b.y, t.y);
    // The code panel, by a double click, and a ready-made action.
    let p = at(&mut h, b.x + b.w / 2.0, b.y + b.h / 2.0);
    for _ in 0..2 {
        button(&mut h, p, true, Modifiers::NONE);
        button(&mut h, p, false, Modifiers::NONE);
    }
    h.run_steps(30);
    assert!(app(&mut h).code && app(&mut h).event == Event::Item(b.id, 0));
    press(&mut h, "Add an action");
    press(&mut h, "Change a text");
    shot(&mut h, "action");
    h.get_all_by_label("text1").last().unwrap().click();
    h.run_steps(3);
    assert_eq!(one(&mut h, "button1").code[0], "text1.text = \"New text\"");
    app(&mut h).doc.item_mut(b.id).unwrap().code[0] = "text1.text = \"Hello \" + field1.text".into();
    // A better name changes the code too.
    let p = at(&mut h, t.x + 10.0, t.y + 10.0);
    click(&mut h, p);
    h.get_by_label("Name").click();
    h.run_steps(2);
    key(&mut h, CTRL, Key::A);
    write(&mut h, "greeting");
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(one(&mut h, "button1").code[0], "greeting.text = \"Hello \" + field1.text");
    shot(&mut h, "made");
    // Try it.
    press(&mut h, "Play");
    let p = at(&mut h, f.x + 50.0, f.y + 20.0);
    click(&mut h, p);
    write(&mut h, "Ada");
    press(&mut h, "Button");
    assert_eq!(one(&mut h, "greeting").text, "Hello Ada");
    shot(&mut h, "running");
    press(&mut h, "Stop");
    assert_eq!((one(&mut h, "greeting").text.as_str(), one(&mut h, "field1").text.as_str()), ("Text", ""));
    while app(&mut h).can_undo() {
        key(&mut h, CTRL, Key::Z);
    }
    assert!(app(&mut h).doc == Document::default() && !app(&mut h).dirty());
}

#[test]
fn move_size_and_line_up() {
    let mut h = start();
    press(&mut h, "Box");
    let b = one(&mut h, "box1");
    // To the left edge, where it snaps to the usual distance.
    let (p, q) = (at(&mut h, b.x + 60.0, b.y + 40.0), at(&mut h, 86.0, 341.0));
    drag(&mut h, p, q);
    let b = one(&mut h, "box1");
    assert_eq!(b.x, 24.0);
    let (p, q) = (at(&mut h, b.x + b.w, b.y + b.h), at(&mut h, 250.0, 500.0));
    drag(&mut h, p, q);
    let c = one(&mut h, "box1");
    assert_eq!((c.x, c.y, c.w, c.h), (24.0, b.y, 226.0, 500.0 - b.y));
    key(&mut h, Modifiers::SHIFT, Key::ArrowRight);
    key(&mut h, Modifiers::NONE, Key::ArrowUp);
    assert_eq!((one(&mut h, "box1").x, one(&mut h, "box1").y), (34.0, b.y - 1.0));
    key(&mut h, CTRL, Key::D);
    assert_eq!((one(&mut h, "box2").x, app(&mut h).doc.items().count()), (50.0, 2));
    key(&mut h, CTRL, Key::A);
    press(&mut h, "Left");
    assert_eq!(one(&mut h, "box2").x, 34.0);
    shot(&mut h, "several");
    key(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(app(&mut h).doc.items().count(), 0);
    // From the toolbar to a place on the screen.
    let from = h.get_by_label("Button").rect().center();
    let to = at(&mut h, 200.0, 600.0);
    drag(&mut h, from, to);
    let b = one(&mut h, "button1");
    assert!((b.x + b.w / 2.0 - 200.0).abs() < 2.0 && (b.y + b.h / 2.0 - 600.0).abs() < 2.0, "{} {}", b.x, b.y);
}

#[test]
fn mistakes_are_shown() {
    let mut h = start();
    press(&mut h, "Button");
    let b = one(&mut h, "button1");
    app(&mut h).show_code(Event::Item(b.id, 0));
    h.run_steps(3);
    h.get_all_by_label("Code").last().unwrap().click();
    h.run_steps(2);
    write(&mut h, "x = 1\nmesage(x)");
    assert_eq!(app(&mut h).fault.as_ref().unwrap().1.line, 2);
    shot(&mut h, "mistake");
    press(&mut h, "Play");
    assert!(app(&mut h).run.is_none());
    app(&mut h).doc.item_mut(b.id).unwrap().code[0] = "x = 1 / 0".into();
    press(&mut h, "Play");
    let p = at(&mut h, b.x + 20.0, b.y + 20.0);
    click(&mut h, p);
    assert!(app(&mut h).run.is_none() && app(&mut h).fault.as_ref().unwrap().1.text.contains("divided by 0"));
    // The mistake is shown with its thing, and the panel has not grown.
    assert_eq!(app(&mut h).chosen, [b.id]);
    h.run_steps(20);
    assert!(h.get_by_label("Commands").rect().top() > 500.0);
    press(&mut h, "Commands");
    assert!(app(&mut h).commands);
    shot(&mut h, "commands");
}

#[test]
fn samples_can_be_used() {
    let mut h = start();
    sample(&mut h, "To-do list");
    press(&mut h, "Play");
    for t in ["Milk", "Bread"] {
        h.get_by_label("What has to be done?").click();
        h.run_steps(2);
        write(&mut h, t);
        key(&mut h, Modifiers::NONE, Key::Enter);
    }
    assert_eq!((one(&mut h, "tasks").items, one(&mut h, "count").text.as_str()), (vec!["Milk".to_string(), "Bread".into()], "2 to do"));
    press(&mut h, "Milk");
    shot(&mut h, "todo");
    press(&mut h, "Done");
    assert_eq!(one(&mut h, "tasks").items, ["Bread"]);
    press(&mut h, "Done");
    shot(&mut h, "message");
    press(&mut h, "OK");
    // What was saved is there again in the next try.
    press(&mut h, "Stop");
    press(&mut h, "Play");
    assert_eq!(one(&mut h, "tasks").items, ["Bread"]);

    sample(&mut h, "Calculator");
    shot(&mut h, "calculator");
    press(&mut h, "Play");
    for k in ["1", "2", ".", "5", "×", "4", "=", "-", "8", "="] {
        press(&mut h, k);
    }
    assert_eq!(one(&mut h, "display").text, "42");

    sample(&mut h, "Quiz");
    press(&mut h, "Play");
    press(&mut h, "Start");
    for right in ["Paris", "Ottawa", "Canberra", "Tokyo", "Osaka"] {
        if h.query_by_label(right).is_some() {
            press(&mut h, right);
        }
    }
    shot(&mut h, "quiz");
    press(&mut h, "Rio de Janeiro");
    assert!(app(&mut h).run.as_ref().unwrap().messages[0].contains("4 of 5"));
    key(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(one(&mut h, "bestText").text, "Best so far: 4 of 5");

    sample(&mut h, "Converter");
    press(&mut h, "Play");
    press(&mut h, "kind");
    press(&mut h, "Celsius to Fahrenheit");
    assert_eq!(one(&mut h, "answer").text, "20 °C = 68 °F");
    let s = one(&mut h, "amount");
    let (p, q) = (at(&mut h, s.x + 80.0, s.y + 20.0), at(&mut h, s.x + s.w, s.y + 20.0));
    drag(&mut h, p, q);
    press(&mut h, "More digits");
    assert_eq!(one(&mut h, "answer").text, "100 °C = 212 °F");
    shot(&mut h, "converter");
}
#[test]
fn a_game_runs() {
    let mut h = start();
    sample(&mut h, "Catch the stars");
    press(&mut h, "Play");
    // The button of the app, not the one of HexaMaker.
    let p = at(&mut h, 195.0, 358.0);
    click(&mut h, p);
    let (b, y) = (one(&mut h, "basket").x, one(&mut h, "star").y);
    h.key_down(Key::ArrowRight);
    h.run_steps(20);
    shot(&mut h, "game");
    h.key_up(Key::ArrowRight);
    h.run_steps(2);
    let c = one(&mut h, "basket").x;
    assert!(c > b + 30.0 && one(&mut h, "star").y > y, "{b} {c}");
    let p = at(&mut h, 100.0, 640.0);
    button(&mut h, p, true, Modifiers::NONE);
    h.run_steps(20);
    button(&mut h, p, false, Modifiers::NONE);
    assert!(one(&mut h, "basket").x < c - 30.0);
    key(&mut h, Modifiers::NONE, Key::Escape);
    assert!(app(&mut h).run.is_none());
}

#[test]
fn files_and_pictures() {
    let mut h = start();
    let mut png = vec![];
    image::RgbaImage::from_fn(2000, 1000, |x, y| image::Rgba([(x / 8) as u8, (y / 4) as u8, 140, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    app(&mut h).take_picture(&png);
    h.run_steps(3);
    let i = one(&mut h, "picture1");
    assert_eq!((i.w, i.h, app(&mut h).doc.pictures.len()), (240.0, 120.0, 1));
    app(&mut h).copy();
    press(&mut h, "+");
    app(&mut h).paste();
    h.run_steps(3);
    assert!(app(&mut h).doc.pictures.len() == 1 && app(&mut h).doc.screens[1].items[0].picture == i.picture);
    shot(&mut h, "picture");
    let p = dir().join("saved.hexamaker");
    assert!(app(&mut h).save_to(&p) && !app(&mut h).dirty());
    let doc = app(&mut h).doc.clone();
    press(&mut h, "Slider");
    app(&mut h).guard(Next::Open(Some(p.clone())));
    h.run_steps(3);
    assert!(matches!(app(&mut h).dialog, Dialog::Unsaved(_)));
    press(&mut h, "Don't save");
    assert_eq!(app(&mut h).doc, doc);
    app(&mut h).export_to(Export::Page, &dir().join("picture.html"));
    let t = std::fs::read_to_string(dir().join("picture.html")).unwrap();
    assert!(t.contains("data:image/png;base64,") || t.contains("data:image/jpeg;base64,"));
    app(&mut h).take_picture(b"nonsense");
    assert!(matches!(&app(&mut h).dialog, Dialog::Message(t) if t.contains("cannot be opened")));
    app(&mut h).dialog = Dialog::Help;
    h.run_steps(3);
    shot(&mut h, "help");
    // All examples as pages, to look at them in a browser.
    for (n, make) in hexamaker::samples::ALL {
        let mut a = App::new(None);
        a.set(make(), None);
        a.export_to(Export::Page, &dir().join(format!("{n}.html")));
    }
}
#[cfg(any(windows, target_os = "linux"))]
#[test]
fn a_program_has_its_project_inside() {
    use hexamaker::export::program;
    let mut a = App::new(None);
    a.set(hexamaker::samples::ALL[1].1(), None);
    let p = dir().join("Calculator.bin");
    a.export_to(Export::Program, &p);
    assert_eq!(program::inside(&p), Some(a.doc.clone()));
    assert!(dir().join("Calculator - licences.txt").exists());
    assert_eq!(program::inside(&std::env::current_exe().unwrap()), None);
    std::fs::remove_file(&p).unwrap();
}

fn touch(h: &mut H, p: Pos2) {
    for (phase, down) in [(TouchPhase::Start, true), (TouchPhase::End, false)] {
        h.event(Ev::Touch { device_id: TouchDeviceId(0), id: TouchId(1), phase, pos: p, force: None });
        h.event(Ev::PointerMoved(p));
        h.event(Ev::PointerButton { pos: p, button: PointerButton::Primary, pressed: down, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(3);
}
#[test]
fn phone() {
    let mut h = start();
    h.set_size(vec2(390.0, 844.0));
    h.run_steps(4);
    shot(&mut h, "phone");
    press(&mut h, "Button");
    let b = one(&mut h, "button1");
    let p = at(&mut h, b.x + 60.0, b.y + 20.0);
    touch(&mut h, p);
    assert_eq!(app(&mut h).chosen, [b.id]);
    press(&mut h, "Properties");
    shot(&mut h, "phone-properties");
    for n in ["Play", "Properties", "Undo", "Name", "Left", "Middle"] {
        let r = h.get_all_by_label(n).next().unwrap().rect();
        assert!(r.left() >= 0.0 && r.right() <= 390.0, "{n} sticks out: {r}");
    }
    app(&mut h).chosen.clear();
    h.run_steps(3);
    for n in ["Title", "Width of the app", "Height of the app", "Dark"] {
        let r = h.get_all_by_label(n).next().unwrap().rect();
        assert!(r.left() >= 0.0 && r.right() <= 390.0, "{n} sticks out: {r}");
    }
    h.get_all_by_label("Code").last().unwrap().click();
    h.run_steps(3);
    assert!(app(&mut h).code);
    shot(&mut h, "phone-code");
    let r = h.get_by_label("Add an action").rect();
    assert!(r.right() <= 390.0, "{r}");
    sample(&mut h, "Quiz");
    press(&mut h, "Play");
    let p = at(&mut h, 195.0, 358.0);
    touch(&mut h, p);
    shot(&mut h, "phone-play");
    assert_eq!(app(&mut h).run.as_ref().unwrap().screen, 1);
}
/// Every system is offered, and an app is made as soon as its kit arrives.
#[test]
fn apps_for_all_systems() {
    use hexamaker::make::{Parcel, System};
    for (size, name) in [(vec2(1280.0, 860.0), "systems"), (vec2(390.0, 844.0), "systems_phone")] {
        let mut h = start();
        h.set_size(size);
        app(&mut h).dialog = Dialog::Systems;
        h.run_steps(4);
        for s in System::ALL {
            h.get_by_label_contains(s.about());
        }
        shot(&mut h, name);
    }
    let kit = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("kits/android.kit");
    let Ok(kit) = std::fs::read(kit) else { return };
    let mut h = start();
    let to = dir().join("made.apk");
    let _ = std::fs::remove_file(&to);
    let parcel = Parcel::default();
    app(&mut h).wait_for(System::Android, &to, parcel.clone());
    h.run_steps(4);
    shot(&mut h, "making");
    assert_eq!(app(&mut h).dialog, Dialog::Making);
    parcel.arrive(Ok(kit));
    h.run_steps(4);
    assert!(matches!(&app(&mut h).dialog, Dialog::Message(t) if t.contains("made.apk") && t.contains("Android")));
    assert!(std::fs::read(&to).unwrap().starts_with(b"PK"));
    // What goes wrong is said, and nothing waits any longer.
    let parcel = Parcel::default();
    app(&mut h).wait_for(System::Mac, &to, parcel.clone());
    parcel.arrive(Ok(vec![1, 2, 3]));
    h.run_steps(4);
    assert!(app(&mut h).making.is_none() && matches!(&app(&mut h).dialog, Dialog::Message(t) if t.contains("did not arrive")));
}

/// The link holds the whole app. Leaves the links in target/tmp/links.json to try in a browser.
#[test]
fn an_app_as_a_link() {
    use base64::Engine;
    use hexamaker::{export, lang::Built, link, samples};
    use std::io::Read;
    let mut all = vec![];
    for (name, make) in samples::ALL {
        let d = make();
        let b = Built::new(&d).ok().unwrap();
        let t = link::make(&d, &b).unwrap();
        println!("{name}: {} letters, QR {}", t.len(), link::qr(&t).unwrap().0);
        let z = base64::prelude::BASE64_URL_SAFE_NO_PAD.decode(t.split_once("#1.").unwrap().1).unwrap();
        let mut back = String::new();
        flate2::read::ZlibDecoder::new(&z[..]).read_to_string(&mut back).unwrap();
        assert_eq!(serde_json::from_str::<serde_json::Value>(&back).unwrap(), export::tree(&d, &b));
        let (head, digits) = link::in_digits(&t).unwrap();
        all.extend([t, head + &digits]);
    }
    std::fs::write(dir().join("links.json"), serde_json::to_string(&all).unwrap()).unwrap();
    for (size, name) in [(vec2(1280.0, 860.0), "link"), (vec2(390.0, 844.0), "link_phone")] {
        let mut h = start();
        h.set_size(size);
        app(&mut h).go(hexamaker::ui::app::Next::Sample(1));
        app(&mut h).dialog = Dialog::Systems;
        h.run_steps(4);
        h.get_by_label_contains("iPhone and iPad").click();
        h.run_steps(4);
        let Dialog::Link(t) = app(&mut h).dialog.clone() else { panic!() };
        assert!(t.starts_with("https://hexapro521.github.io/HexaMaker/run.html#1."));
        for n in ["Copy link", "Open", "Close"] {
            let r = h.get_by_label(n).rect();
            assert!(r.left() >= 0.0 && r.right() <= size.x && r.bottom() <= size.y, "{n}");
        }
        shot(&mut h, name);
        h.get_by_label("Close").click();
        h.run_steps(3);
        assert_eq!(app(&mut h).dialog, Dialog::None);
    }
}

/// The copy does the same with its own things, and the first screen stays as it was.
#[test]
fn a_screen_can_be_copied() {
    let mut h = start();
    sample(&mut h, "Shopping list");
    let old = app(&mut h).doc.clone();
    h.get_by_label("Copy this screen").click();
    h.run_steps(3);
    let d = app(&mut h).doc.clone();
    assert_eq!((app(&mut h).screen, d.screens.len(), &d.screens[0]), (1, 2, &old.screens[0]));
    assert_eq!(d.screens[1].items.len(), old.screens[0].items.len());
    let names: std::collections::HashSet<&str> = d.items().map(|i| i.name.as_str()).collect();
    assert_eq!(names.len(), d.items().count());
    let list = d.screens[1].items.iter().find(|i| i.kind == Kind::List).unwrap();
    assert_eq!(list.code[0], format!("tick({}.chosen)", list.name));
    assert!(hexamaker::lang::Built::new(&d).is_ok());
    for n in ["Shopping list", "Timer", "Diary"] {
        sample(&mut h, n);
        app(&mut h).play();
        h.run_steps(4);
        assert!(app(&mut h).run.as_ref().unwrap().fault.is_none(), "{n}");
        shot(&mut h, n);
        app(&mut h).stop();
        h.run_steps(2);
    }
}
