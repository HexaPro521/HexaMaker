//! What the program knows and can do, without drawing it.

use super::dialogs::Dialog;
use super::face::Pictures;
#[cfg(not(target_arch = "wasm32"))]
use super::recovery::Recovery;
#[cfg(target_arch = "wasm32")]
use super::web::{self, Recovery};
use crate::lang::{Built, Fault};
use crate::make::{self, Parcel, System};
use crate::model::*;
use crate::run::Machine;
use crate::{export, io};
use base64::Engine;
use eframe::egui::{Pos2, Rect};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const TOAST_TIME: f64 = 3.5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// None follows the system.
    pub dark: Option<bool>,
    pub motion: Option<bool>,
    /// Things line up with others while they are moved.
    pub snap: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { dark: Some(true), motion: None, snap: true }
    }
}

/// What waits until unsaved work is saved or given up.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    New,
    Sample(usize),
    /// None asks for a file.
    Open(Option<PathBuf>),
    Quit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Export {
    Page,
    Program,
    /// A link with the app in it.
    Link,
    /// The app for any system, made with a kit.
    For(System),
}
/// An app that waits for its kit: the project as it was, and where the app goes.
pub struct Making {
    pub system: System,
    doc: Document,
    to: PathBuf,
    kit: Parcel,
}
/// What the pointer is doing on the screen that is made.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Where the pointer was, and where the things were.
    Move(Pos2, Vec<(u64, f64, f64)>),
    /// Which side: -1, 0 or 1 to the right and down, and the old place.
    Size(i8, i8, [f64; 4]),
    Lasso(Pos2),
}

#[derive(Clone)]
struct State {
    doc: Document,
    rev: u64,
}

pub struct App {
    pub doc: Document,
    /// The app while it is tried out.
    pub run: Option<Machine>,
    /// What it has saved in earlier tries.
    kept: BTreeMap<String, serde_json::Value>,
    /// What is wrong with the code; from a try or from the last change.
    pub fault: Option<(Event, Fault)>,
    built: u64,

    pub screen: usize,
    pub chosen: Vec<u64>,
    pub act: Option<Act>,
    /// Lines that show what things line up with: upright or not, and where.
    pub guides: Vec<(bool, f64)>,
    clipboard: Vec<Item>,
    copied: BTreeMap<u64, Picture>,
    pub pics: Pictures,
    /// Where the screen is drawn, and its scale.
    pub stage: (Rect, f32),
    /// A new name that is being typed, and whose it is.
    pub naming: Option<(u64, String)>,

    prev: Document,
    undo: Vec<State>,
    redo: Vec<State>,
    /// The field or drag that made the last change. More changes by it are one step.
    last_key: Option<u64>,
    pub rev: u64,
    next_rev: u64,
    saved: u64,

    pub path: Option<PathBuf>,
    pub settings: Settings,
    stored: Settings,
    #[cfg(not(target_arch = "wasm32"))]
    settings_file: Option<PathBuf>,
    pub recovery: Option<Recovery>,
    pub dialog: Dialog,
    pub making: Option<Making>,
    /// Signs Android apps. Made when it is first needed, and kept, because updates need the same one.
    key: Option<[u8; 32]>,
    /// The folder for the key and the kits.
    #[cfg(not(target_arch = "wasm32"))]
    data: Option<PathBuf>,
    /// On a phone: whether the properties are shown.
    pub sheet: bool,
    /// Whether the code is shown, whose, and whether the list of commands is instead.
    pub code: bool,
    pub event: Event,
    pub commands: bool,
    pub narrow: bool,
    pub toast: Option<(String, f64)>,
    pub now: f64,
    pub quit: bool,
    /// The browser asks for a file after the frame: these endings.
    pub pick: Option<&'static str>,
    pub graphics: String,
}

impl App {
    pub fn new(data: Option<PathBuf>) -> App {
        #[allow(unused_mut)]
        let mut app = App {
            doc: Document::default(),
            run: None,
            kept: BTreeMap::new(),
            fault: None,
            built: 0,
            screen: 0,
            chosen: vec![],
            act: None,
            guides: vec![],
            clipboard: vec![],
            copied: BTreeMap::new(),
            pics: Pictures::default(),
            stage: (Rect::NOTHING, 1.0),
            naming: None,
            prev: Document::default(),
            undo: vec![],
            redo: vec![],
            last_key: None,
            rev: 0,
            next_rev: 1,
            saved: 0,
            path: None,
            settings: Settings::default(),
            stored: Settings::default(),
            #[cfg(not(target_arch = "wasm32"))]
            settings_file: None,
            recovery: None,
            making: None,
            key: None,
            #[cfg(not(target_arch = "wasm32"))]
            data: data.clone(),
            dialog: Dialog::None,
            sheet: false,
            code: false,
            event: Event::Start,
            commands: false,
            narrow: false,
            toast: None,
            now: 0.0,
            quit: false,
            pick: None,
            graphics: String::new(),
        };
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(dir) = data {
            let file = dir.join("settings.json");
            app.settings = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            app.stored = app.settings.clone();
            app.settings_file = Some(file);
            let dir = dir.join("recovery");
            let left = Recovery::orphans(&dir);
            if !left.is_empty() {
                app.dialog = Dialog::Recover(left);
            }
            app.recovery = Recovery::new(&dir);
        }
        #[cfg(target_arch = "wasm32")]
        let _ = data;
        app
    }

    pub fn title(&self) -> String {
        format!("{}{} - HexaMaker", if self.dirty() { "● " } else { "" }, self.name())
    }
    pub fn name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".into(), |n| n.to_string_lossy().to_string())
    }
    pub fn dirty(&self) -> bool {
        self.rev != self.saved
    }
    pub fn animated(&self) -> bool {
        self.settings.motion.unwrap_or(!super::motion::reduced())
    }
    pub fn say(&mut self, t: impl Into<String>) {
        self.toast = Some((super::theme::keys(&t.into()), self.now + TOAST_TIME));
    }
    pub fn error(&mut self, t: impl Into<String>) {
        self.dialog = Dialog::Message(t.into());
    }
    pub fn store_settings(&mut self) {
        if self.settings == self.stored {
            return;
        }
        self.stored = self.settings.clone();
        #[cfg(target_arch = "wasm32")]
        web::save_settings(&serde_json::to_string(&self.settings).unwrap_or_default());
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(f) = &self.settings_file {
            let _ = io::write_atomic(f, &serde_json::to_vec_pretty(&self.settings).unwrap_or_default());
        }
    }

    // Changes ------------------------------------------------------------------

    /// Notices what has changed since the last call. `key` names the field or the movement in progress.
    pub fn commit(&mut self, key: Option<u64>) {
        if self.doc == self.prev {
            return;
        }
        let old = std::mem::replace(&mut self.prev, self.doc.clone());
        if key.is_none() || key != self.last_key {
            self.undo.push(State { doc: old, rev: self.rev });
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
        }
        self.last_key = key;
        self.redo.clear();
        self.rev = self.next_rev;
        self.next_rev += 1;
        self.forget();
    }
    /// Lets go of what is no longer there.
    fn forget(&mut self) {
        self.screen = self.screen.min(self.doc.screens.len() - 1);
        let here = &self.doc.screens[self.screen].items;
        self.chosen.retain(|c| here.iter().any(|i| i.id == *c));
        if self.doc.code_of(self.event).is_none() {
            self.event = Event::Start;
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo(&mut self, back: bool) {
        self.commit(None);
        self.stop();
        let now = State { doc: self.doc.clone(), rev: self.rev };
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some(s) = from.pop() else { return };
        to.push(now);
        self.prev = s.doc.clone();
        (self.doc, self.rev, self.last_key, self.act, self.naming) = (s.doc, s.rev, None, None, None);
        self.forget();
    }
    /// Reads the code again after a change, to show mistakes while it is written.
    pub fn look_over(&mut self) {
        if self.built != self.rev && self.run.is_none() {
            self.built = self.rev;
            self.fault = Built::new(&self.doc).err();
        }
    }

    // Trying it out ------------------------------------------------------------

    pub fn play(&mut self) {
        self.commit(None);
        self.fault = None;
        self.built = self.rev;
        match Built::new(&self.doc) {
            Ok(b) => {
                self.act = None;
                self.run = Some(Machine::new(&self.doc, b, self.kept.clone()));
            }
            Err((e, f)) => {
                self.say("There is a mistake in the code");
                self.wrong(e, f);
            }
        }
    }
    pub fn stop(&mut self) {
        if let Some(m) = self.run.take() {
            self.kept = m.kept;
        }
    }
    fn wrong(&mut self, e: Event, f: Fault) {
        self.show_code(e);
        self.fault = Some((e, f));
    }
    /// After each frame of the running app: a mistake ends the try.
    pub fn after_play(&mut self) {
        if let Some((e, f)) = self.run.as_mut().and_then(|m| m.fault.take()) {
            self.stop();
            self.wrong(e, f);
        }
    }
    pub fn show_code(&mut self, e: Event) {
        (self.code, self.commands, self.event, self.sheet) = (true, false, e, false);
        match e {
            Event::Start => {}
            Event::Screen(id, _) => self.screen = self.doc.screens.iter().position(|s| s.id == id).unwrap_or(self.screen),
            Event::Item(id, _) => {
                if let Some(n) = self.doc.screens.iter().position(|s| s.items.iter().any(|i| i.id == id)) {
                    (self.screen, self.chosen) = (n, vec![id]);
                }
            }
        }
    }

    // Commands -----------------------------------------------------------------

    pub fn go_to(&mut self, screen: usize) {
        if screen != self.screen {
            (self.screen, self.chosen, self.act, self.naming) = (screen, vec![], None, None);
            self.event = Event::Screen(self.doc.screens[screen].id, 0);
        }
    }
    pub fn choose(&mut self, id: u64, more: bool) {
        if more {
            if let Some(n) = self.chosen.iter().position(|c| *c == id) {
                self.chosen.remove(n);
            } else {
                self.chosen.push(id);
            }
        } else {
            self.chosen = vec![id];
        }
        self.naming = None;
        // The code follows what is chosen.
        if let [one] = self.chosen[..] {
            self.event = Event::Item(one, 0);
        }
    }
    /// Puts a new thing on the screen, with its middle at `at`.
    pub fn add(&mut self, kind: Kind, at: Option<(f64, f64)>) {
        if self.doc.items().count() >= MAX_ITEMS {
            return self.error("This app has too many things.");
        }
        let mut i = Item::new(kind);
        let (w, h) = (self.doc.w, self.doc.h);
        i.w = i.w.min(w);
        let (x, y) = at.unwrap_or((w / 2.0, h * 0.35));
        (i.x, i.y) = ((x - i.w / 2.0).round(), (y - i.h / 2.0).round());
        // Not exactly over another one.
        while at.is_none() && i.y + i.h + 10.0 < h && self.doc.screens[self.screen].items.iter().any(|o| i.x < o.x + o.w && o.x < i.x + i.w && i.y < o.y + o.h && o.y < i.y + i.h && o.kind != Kind::Box) {
            i.y += 10.0;
        }
        let id = self.doc.add(self.screen, i);
        self.choose(id, false);
    }
    pub fn add_screen(&mut self) {
        let n = self.doc.add_screen("");
        self.commit(None);
        self.go_to(n);
    }
    pub fn copy_screen(&mut self) {
        match self.doc.copy_screen(self.screen) {
            Ok(n) => {
                self.commit(None);
                self.go_to(n);
                self.chosen.clear();
            }
            Err(e) => self.say(e),
        }
    }
    pub fn delete_screen(&mut self) {
        if self.doc.screens.len() > 1 {
            self.doc.screens.remove(self.screen);
            self.screen = self.screen.saturating_sub(1);
            self.chosen.clear();
            self.commit(None);
        }
    }
    pub fn delete(&mut self) {
        let c = std::mem::take(&mut self.chosen);
        self.doc.screens[self.screen].items.retain(|i| !c.contains(&i.id));
    }
    pub fn copy(&mut self) {
        self.clipboard = self.doc.screens[self.screen].items.iter().filter(|i| self.chosen.contains(&i.id)).cloned().collect();
        self.copied = self.clipboard.iter().filter_map(|i| i.picture).filter_map(|p| Some((p, self.doc.pictures.get(&p)?.clone()))).collect();
    }
    pub fn paste(&mut self) {
        self.chosen.clear();
        for mut i in self.clipboard.clone() {
            if self.doc.items().count() >= MAX_ITEMS {
                break;
            }
            // Only moved aside if it would hide the first one.
            while self.doc.screens[self.screen].items.iter().any(|o| (o.x, o.y) == (i.x, i.y)) {
                (i.x, i.y) = (i.x + 16.0, i.y + 16.0);
            }
            if let Some(p) = i.picture
                && let Some(new) = self.copied.get(&p)
                && self.doc.pictures.get(&p) != Some(new)
            {
                let k = self.doc.fresh();
                self.doc.pictures.insert(k, new.clone());
                i.picture = Some(k);
            }
            let id = self.doc.add(self.screen, i);
            self.chosen.push(id);
        }
        self.naming = None;
    }
    pub fn duplicate(&mut self) {
        let old = (self.clipboard.clone(), self.copied.clone());
        self.copy();
        self.paste();
        (self.clipboard, self.copied) = old;
    }
    pub fn choose_all(&mut self) {
        self.chosen = self.doc.screens[self.screen].items.iter().map(|i| i.id).collect();
    }
    /// Draws the chosen things in front of the others, or behind them.
    pub fn order(&mut self, front: bool) {
        let c = &self.chosen;
        self.doc.screens[self.screen].items.sort_by_key(|i| c.contains(&i.id) == front);
    }
    pub fn nudge(&mut self, x: f64, y: f64) {
        for i in self.doc.screens[self.screen].items.iter_mut().filter(|i| self.chosen.contains(&i.id)) {
            (i.x, i.y) = ((i.x + x).clamp(-1e5, 1e5), (i.y + y).clamp(-1e5, 1e5));
        }
    }
    /// Lines the chosen things up: 0 to 2 for left, middle, right, 3 to 5 for top, middle, bottom.
    pub fn line_up(&mut self, how: usize) {
        let mut all: Vec<&mut Item> = self.doc.screens[self.screen].items.iter_mut().filter(|i| self.chosen.contains(&i.id)).collect();
        let ends = |i: &Item| if how < 3 { (i.x, i.x + i.w) } else { (i.y, i.y + i.h) };
        let (a, b) = all.iter().map(|i| ends(i)).fold((f64::MAX, f64::MIN), |m, e| (m.0.min(e.0), m.1.max(e.1)));
        for i in &mut all {
            let e = ends(i);
            let to = [a, (a + b - (e.1 - e.0)) / 2.0, b - (e.1 - e.0)][how % 3];
            *if how < 3 { &mut i.x } else { &mut i.y } = to;
        }
    }
    /// Gives the thing or screen the name that was typed.
    pub fn take_name(&mut self) {
        let Some((id, new)) = self.naming.take() else { return };
        let old = self.doc.screens.iter().find(|s| s.id == id).map(|s| s.name.clone()).or_else(|| self.doc.item(id).map(|i| i.name.clone()));
        if let Some(old) = old
            && let Err(e) = self.doc.rename(&old, new.trim())
        {
            self.say(e);
        }
    }

    // Files --------------------------------------------------------------------

    /// Asks first if there is unsaved work.
    pub fn guard(&mut self, next: Next) {
        self.commit(None);
        if self.dirty() {
            self.dialog = Dialog::Unsaved(next);
        } else {
            self.go(next);
        }
    }
    pub fn go(&mut self, next: Next) {
        self.dialog = Dialog::None;
        match next {
            Next::New => self.set(Document::default(), None),
            Next::Sample(i) => {
                let (name, make) = crate::samples::ALL[i];
                self.set(make(), None);
                self.say(format!("{name}: press Play to try it"));
            }
            Next::Open(Some(p)) => self.open(&p),
            Next::Open(None) => self.ask_open(),
            Next::Quit => self.quit = true,
        }
    }
    pub fn set(&mut self, d: Document, path: Option<PathBuf>) {
        self.prev = d.clone();
        (self.doc, self.path) = (d, path);
        (self.undo, self.redo, self.last_key) = (vec![], vec![], None);
        self.rev = self.next_rev;
        self.next_rev += 1;
        self.saved = self.rev;
        (self.run, self.fault, self.act, self.naming) = (None, None, None, None);
        self.kept.clear();
        (self.screen, self.chosen, self.event, self.code, self.sheet) = (0, vec![], Event::Start, false, false);
        self.pics = Pictures::default();
        if let Some(r) = &self.recovery {
            r.clear();
        }
    }
    fn read(p: &Path) -> Result<Vec<u8>, String> {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = p;
            Ok(web::take_file())
        }
        #[cfg(not(target_arch = "wasm32"))]
        std::fs::read(p).map_err(|e| e.to_string())
    }
    pub fn open(&mut self, p: &Path) {
        match Self::read(p).and_then(|b| io::decode(&b)) {
            Ok(d) => self.set(d, Some(p.into())),
            Err(e) => self.error(format!("Cannot open {}.\n{e}", p.file_name().unwrap_or_default().to_string_lossy())),
        }
    }
    /// A file that was dropped or picked: a project, or a picture for the app.
    pub fn arrive(&mut self, p: &Path, ask: bool) {
        if matches!(io::extension(p).as_str(), "png" | "jpg" | "jpeg") {
            match Self::read(p) {
                Ok(b) => self.take_picture(&b),
                Err(e) => self.error(format!("This picture cannot be opened: {e}")),
            }
        } else if ask {
            self.guard(Next::Open(Some(p.into())))
        } else {
            self.open(p)
        }
    }
    pub fn ask_open(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            self.pick = Some(".hexamaker");
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = rfd::FileDialog::new().add_filter("HexaMaker projects", &[io::EXT]).pick_file() {
            self.open(&p);
        }
    }
    pub fn ask_picture(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            self.pick = Some(".png,.jpg,.jpeg");
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg"]).pick_file() {
            self.arrive(&p, false);
        }
    }
    /// Puts a picture into the chosen picture thing, or into a new one. Large ones become smaller.
    pub fn take_picture(&mut self, b: &[u8]) {
        self.stop();
        let i = match image::load_from_memory(b) {
            Ok(i) => i,
            Err(e) => return self.error(format!("This picture cannot be opened: {e}")),
        };
        let (mut w, mut h) = (i.width(), i.height());
        let mut bytes = b.to_vec();
        if w > 1600 || h > 1600 || b.len() > 2_000_000 {
            let small = if w > 1600 || h > 1600 { i.resize(1600, 1600, image::imageops::FilterType::Triangle) } else { i };
            (w, h) = (small.width(), small.height());
            let clear = small.color().has_alpha();
            let mut out = std::io::Cursor::new(vec![]);
            let r = if clear { small.write_to(&mut out, image::ImageFormat::Png) } else { small.into_rgb8().write_to(&mut out, image::ImageFormat::Jpeg) };
            if let Err(e) = r {
                return self.error(format!("This picture cannot be used: {e}"));
            }
            bytes = out.into_inner();
        }
        let k = self.doc.fresh();
        self.doc.pictures.insert(k, Picture(base64::engine::general_purpose::STANDARD.encode(&bytes).into()));
        let one = if let [one] = self.chosen[..] { self.doc.item(one).filter(|i| i.kind == Kind::Picture).map(|i| i.id) } else { None };
        let id = one.unwrap_or_else(|| {
            self.add(Kind::Picture, None);
            self.chosen[0]
        });
        let (sw, sh) = (self.doc.w, self.doc.h);
        if let Some(i) = self.doc.item_mut(id) {
            i.picture = Some(k);
            if one.is_none() {
                let f = (240.0f64.min(sw) / w as f64).min(320.0f64.min(sh) / h as f64).min(1.0);
                (i.w, i.h) = ((w as f64 * f).round().max(8.0), (h as f64 * f).round().max(8.0));
                i.x = ((sw - i.w) / 2.0).round();
            }
        }
        self.doc.tidy();
        self.commit(None);
    }
    fn stem(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_stem()).map_or_else(|| file_name(&self.doc.name), |n| n.to_string_lossy().to_string())
    }
    /// Returns whether the file was written.
    pub fn save(&mut self, elsewhere: bool) -> bool {
        self.take_name();
        self.commit(None);
        let p = match &self.path {
            Some(p) if !elsewhere => p.clone(),
            _ => match ask_save(&self.stem(), "HexaMaker projects", io::EXT) {
                Some(p) => p,
                None => return false,
            },
        };
        self.save_to(&p)
    }
    pub fn save_to(&mut self, p: &Path) -> bool {
        match io::encode(&self.doc).and_then(|b| write(p, &b)) {
            Ok(()) => {
                self.saved = self.rev;
                self.path = Some(p.into());
                if let Some(r) = &self.recovery {
                    r.clear();
                }
                self.say(format!("Saved {}", self.name()));
                true
            }
            Err(e) => {
                self.error(e);
                false
            }
        }
    }
    /// Makes the finished app and asks where it goes.
    pub fn export(&mut self, what: Export) {
        self.take_name();
        self.commit(None);
        if let Err((e, f)) = Built::new(&self.doc) {
            self.say("There is a mistake in the code");
            return self.wrong(e, f);
        }
        if what == Export::Link {
            self.dialog = match Built::new(&self.doc).map_err(|e| e.1.text).and_then(|b| crate::link::make(&self.doc, &b)) {
                Ok(t) => Dialog::Link(t),
                Err(e) => Dialog::Message(e),
            };
            return;
        }
        let name = file_name(&self.doc.name);
        let p = match what {
            Export::Link => return,
            Export::Page => ask_save(&name, "Web pages", "html"),
            Export::Program if cfg!(windows) => ask_save(&name, "Programs", "exe"),
            Export::Program => ask_save(&name, "Programs", ""),
            Export::For(s) => ask_save(&format!("{name} for {}", s.name().split(',').next().unwrap()), "Apps", s.ext()),
        };
        if let Some(p) = p {
            self.export_to(what, &p);
        }
    }
    pub fn export_to(&mut self, what: Export, p: &Path) {
        let r = match (what, Built::new(&self.doc)) {
            (_, Err((_, f))) => Err(f.text),
            (Export::Link, Ok(_)) => return,
            (Export::Page, Ok(b)) => write(p, export::page(&self.doc, &b).as_bytes()),
            (Export::Program, Ok(_)) => program(&self.doc, p),
            (Export::For(system), Ok(_)) => {
                #[cfg(target_arch = "wasm32")]
                let kit = web::fetch_kit(system);
                #[cfg(not(target_arch = "wasm32"))]
                let kit = make::fetch(system, self.data.clone());
                return self.wait_for(system, p, kit);
            }
        };
        let file = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        match (r, what) {
            (Err(e), _) => self.error(e),
            (_, Export::Page) => self.error(format!("Your app is ready: {file}\n\nIt is one web page. Open it in any browser, on a computer or a phone, send it to others, or put it on a website. It needs no internet.")),
            (_, Export::For(_) | Export::Link) => {}
            (_, Export::Program) => self.error(format!("Your app is ready: {file}\n\nIt runs without HexaMaker. If you give it to others, also give them the file with the licences next to it. Windows may warn about it, because it does not know who made it.")),
        }
    }
    pub fn wait_for(&mut self, system: System, to: &Path, kit: Parcel) {
        self.making = Some(Making { system, doc: self.doc.clone(), to: to.into(), kit });
        self.dialog = Dialog::Making;
    }
    /// Finishes the app when its kit is here.
    pub fn finish(&mut self) {
        let Some(kit) = self.making.as_ref().and_then(|m| m.kit.take()) else { return };
        let m = self.making.take().unwrap();
        let r = kit.and_then(|k| {
            let key = if m.system == System::Android { self.key()? } else { [1; 32] };
            write(&m.to, &make::make(m.system, &k, &m.doc, &key, chrono::Utc::now().timestamp())?)
        });
        let file = m.to.file_name().unwrap_or_default().to_string_lossy();
        self.error(match r {
            Ok(()) => format!("Your app is ready: {file}\n\n{}", m.system.after()),
            Err(e) => e,
        });
    }
    fn key(&mut self) -> Result<[u8; 32], String> {
        if let Some(k) = self.key {
            return Ok(k);
        }
        #[cfg(target_arch = "wasm32")]
        let old = web::load_key();
        #[cfg(not(target_arch = "wasm32"))]
        let file = self.data.as_ref().map(|d| d.join("android.key"));
        #[cfg(not(target_arch = "wasm32"))]
        let old = match file.as_ref().map(std::fs::read) {
            Some(Ok(b)) => Some(b),
            Some(Err(e)) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("The key for Android apps cannot be read: {e}")),
            _ => None,
        };
        let k = match old {
            Some(b) => b.try_into().map_err(|_| "The key for Android apps is damaged.")?,
            None => {
                let mut k = [0; 32];
                getrandom::fill(&mut k).map_err(|e| format!("No key could be made: {e}"))?;
                #[cfg(target_arch = "wasm32")]
                web::store_key(&k);
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(f) = file {
                    let _ = std::fs::create_dir_all(f.parent().unwrap());
                    io::write_atomic(&f, &k)?;
                }
                k
            }
        };
        self.key = Some(k);
        Ok(k)
    }
    pub fn autosave(&mut self) {
        let (rev, now) = (self.rev, self.now);
        if !self.dirty() || !self.recovery.as_ref().is_some_and(|r| r.rev != rev && now - r.at > 20.0) {
            return;
        }
        let Ok(b) = io::encode(&self.doc) else { return };
        if let Some(r) = &mut self.recovery
            && r.store(&b)
        {
            (r.rev, r.at) = (rev, now);
        }
    }
    pub fn recover(&mut self, file: &Path) {
        match Recovery::read(file).and_then(|b| io::decode(&b)) {
            Ok(d) => {
                self.set(d, None);
                // It is not saved anywhere the user knows.
                self.saved = 0;
                Recovery::discard(file);
            }
            Err(e) => self.error(format!("This work cannot be recovered: {e}")),
        }
    }
}

fn write(p: &Path, b: &[u8]) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    {
        web::save_file(p, b);
        Ok(())
    }
    #[cfg(not(target_arch = "wasm32"))]
    io::write_atomic(p, b)
}
#[cfg(any(windows, target_os = "linux"))]
fn program(d: &Document, p: &Path) -> Result<(), String> {
    if std::env::current_exe().is_ok_and(|e| same_file(&e, p)) {
        return Err("This would replace HexaMaker itself. Choose another name.".into());
    }
    write(p, &export::program::make(d)?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    let stem = p.file_stem().unwrap_or_default().to_string_lossy();
    write(&p.with_file_name(format!("{stem} - licences.txt")), export::LICENCES.as_bytes())
}
#[cfg(any(windows, target_os = "linux"))]
fn same_file(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}
#[cfg(not(any(windows, target_os = "linux")))]
fn program(_: &Document, _: &Path) -> Result<(), String> {
    Err("Programs can only be made in the Windows and Linux versions.".into())
}
/// The name of the app without what files cannot have.
pub fn file_name(t: &str) -> String {
    let t: String = t.chars().filter(|c| !c.is_control() && !"\\/:*?\"<>|".contains(*c)).collect();
    let t = t.trim().trim_end_matches('.');
    if t.is_empty() { "My app".into() } else { t.into() }
}

fn ask_save(name: &str, kind: &str, ext: &str) -> Option<PathBuf> {
    let name = if ext.is_empty() { name.to_string() } else { format!("{name}.{ext}") };
    #[cfg(target_arch = "wasm32")]
    {
        let _ = kind;
        return Some(name.into());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut d = rfd::FileDialog::new().set_file_name(name);
        if !ext.is_empty() {
            d = d.add_filter(kind, &[ext]);
        }
        let p = d.save_file()?;
        Some(if ext.is_empty() || io::extension(&p) == ext {
            p
        } else {
            let mut n = p.into_os_string();
            n.push(format!(".{ext}"));
            n.into()
        })
    }
}
