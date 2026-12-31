//! An app that is being made: screens with things on them, and code for what happens.

use crate::lang;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

pub type Rgb = [u8; 3];
pub const MAX_CODE: usize = 100_000;
pub const MAX_ITEMS: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Text,
    Button,
    Field,
    Area,
    Check,
    Slider,
    Choice,
    List,
    Picture,
    Box,
}
impl Kind {
    pub const ALL: [Kind; 10] = [Kind::Text, Kind::Button, Kind::Field, Kind::Area, Kind::Check, Kind::Slider, Kind::Choice, Kind::List, Kind::Picture, Kind::Box];
    /// The name on the button, what it is for, and how its things are called.
    pub fn about(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Kind::Text => ("Text", "Words that people read", "text"),
            Kind::Button => ("Button", "Something happens when it is pressed", "button"),
            Kind::Field => ("Field", "People type one line here", "field"),
            Kind::Area => ("Long field", "People type several lines here", "area"),
            Kind::Check => ("Tick box", "On or off", "check"),
            Kind::Slider => ("Slider", "Chooses a number", "slider"),
            Kind::Choice => ("Choice", "Opens a list to choose one from", "choice"),
            Kind::List => ("List", "Several lines, one can be chosen", "list"),
            Kind::Picture => ("Picture", "A picture from a file", "picture"),
            Kind::Box => ("Box", "A coloured shape, for backgrounds and games", "box"),
        }
    }
    /// What can start its code.
    pub fn events(self) -> &'static [&'static str] {
        match self {
            Kind::Text | Kind::Button | Kind::Picture | Kind::Box => &["is pressed"],
            Kind::Field => &["changes", "gets the Enter key"],
            Kind::List | Kind::Choice => &["gets a new choice"],
            _ => &["changes"],
        }
    }
    pub fn has(self, prop: &str) -> bool {
        use Kind::*;
        match prop {
            "x" | "y" | "width" | "height" | "visible" | "color" | "fill" => true,
            "text" => !matches!(self, Slider | Picture | Box),
            "size" => !matches!(self, Slider | Picture | Box),
            "on" => self == Check,
            "value" => self == Slider,
            "items" | "chosen" => matches!(self, Choice | List),
            _ => false,
        }
    }
}

/// One thing on a screen. Places and sizes are in points of the design.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub id: u64,
    pub name: String,
    pub kind: Kind,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub text: String,
    /// Grey words in an empty field.
    pub hint: String,
    pub items: Vec<String>,
    /// Counted from 1; 0 is none.
    pub chosen: usize,
    pub on: bool,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub size: f64,
    pub bold: bool,
    /// Left, middle, right.
    pub align: u8,
    pub round: f64,
    /// None is the usual colour of its kind.
    pub color: Option<Rgb>,
    pub fill: Option<Rgb>,
    pub visible: bool,
    /// The key of a picture in the project.
    pub picture: Option<u64>,
    /// One for each of `Kind::events`.
    pub code: [String; 2],
}
impl Default for Item {
    fn default() -> Self {
        Item { id: 0, name: String::new(), kind: Kind::Text, x: 0.0, y: 0.0, w: 100.0, h: 40.0, text: String::new(), hint: String::new(), items: vec![], chosen: 0, on: false, value: 50.0, min: 0.0, max: 100.0, step: 1.0, size: 16.0, bold: false, align: 0, round: 8.0, color: None, fill: None, visible: true, picture: None, code: Default::default() }
    }
}
impl Item {
    pub fn new(kind: Kind) -> Item {
        let i = Item { kind, ..Default::default() };
        match kind {
            Kind::Text => Item { text: "Text".into(), w: 160.0, h: 32.0, ..i },
            Kind::Button => Item { text: "Button".into(), w: 140.0, h: 44.0, align: 1, ..i },
            Kind::Field => Item { hint: "Type here".into(), w: 220.0, h: 40.0, ..i },
            Kind::Area => Item { hint: "Type here".into(), w: 260.0, h: 120.0, ..i },
            Kind::Check => Item { text: "Tick me".into(), w: 160.0, h: 32.0, ..i },
            Kind::Slider => Item { w: 220.0, h: 32.0, ..i },
            Kind::Choice => Item { items: vec!["One".into(), "Two".into(), "Three".into()], chosen: 1, w: 180.0, h: 40.0, ..i },
            Kind::List => Item { items: vec!["One".into(), "Two".into(), "Three".into()], w: 240.0, h: 180.0, ..i },
            Kind::Picture => Item { w: 200.0, h: 150.0, round: 0.0, ..i },
            Kind::Box => Item { w: 120.0, h: 80.0, ..i },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Screen {
    pub id: u64,
    pub name: String,
    pub color: Option<Rgb>,
    pub items: Vec<Item>,
    /// When it opens, and again and again.
    pub code: [String; 2],
    /// Seconds between two runs of the second.
    pub every: f64,
}
impl Default for Screen {
    fn default() -> Self {
        Screen { id: 0, name: String::new(), color: None, items: vec![], code: Default::default(), every: 1.0 }
    }
}

/// A picture file as base64. Copies share it, so that comparing documents stays quick.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Picture(pub Arc<str>);
impl PartialEq for Picture {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.0, &o.0) || self.0 == o.0
    }
}
impl Picture {
    pub fn kind(&self) -> &'static str {
        if self.0.starts_with("/9j/") { "image/jpeg" } else { "image/png" }
    }
    pub fn bytes(&self) -> Vec<u8> {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.decode(self.0.as_bytes()).unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Document {
    pub name: String,
    pub w: f64,
    pub h: f64,
    pub dark: bool,
    pub accent: Rgb,
    pub screens: Vec<Screen>,
    /// Runs when the app starts; functions are here too.
    pub code: String,
    pub pictures: BTreeMap<u64, Picture>,
    pub next: u64,
}
impl Default for Document {
    fn default() -> Self {
        let first = Screen { id: 1, name: "Start".into(), ..Default::default() };
        Document { name: "My app".into(), w: 390.0, h: 700.0, dark: false, accent: [0x43, 0x38, 0xCA], screens: vec![first], code: String::new(), pictures: BTreeMap::new(), next: 2 }
    }
}
pub const SIZES: [(&str, f64, f64); 4] = [("Phone", 390.0, 700.0), ("Tablet", 800.0, 1000.0), ("Computer", 960.0, 600.0), ("Square", 600.0, 600.0)];

/// A piece of code: at the start, of a screen, of a thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Event {
    Start,
    Screen(u64, usize),
    Item(u64, usize),
}

impl Document {
    pub fn fresh(&mut self) -> u64 {
        self.next += 1;
        self.next - 1
    }
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.screens.iter().flat_map(|s| &s.items)
    }
    pub fn item(&self, id: u64) -> Option<&Item> {
        self.items().find(|i| i.id == id)
    }
    pub fn item_mut(&mut self, id: u64) -> Option<&mut Item> {
        self.screens.iter_mut().flat_map(|s| &mut s.items).find(|i| i.id == id)
    }
    fn names(&self) -> HashSet<&str> {
        self.screens.iter().map(|s| s.name.as_str()).chain(self.items().map(|i| i.name.as_str())).collect()
    }
    /// A name that nothing else has: button1, button2, …
    pub fn free_name(&self, base: &str) -> String {
        let used = self.names();
        (1..).map(|n| format!("{base}{n}")).find(|n| !used.contains(n.as_str())).unwrap()
    }
    pub fn add(&mut self, screen: usize, mut item: Item) -> u64 {
        item.id = self.fresh();
        if !lang::good_name(&item.name) || self.names().contains(item.name.as_str()) {
            let base = item.name.trim_end_matches(|c: char| c.is_ascii_digit());
            item.name = self.free_name(if lang::good_name(base) { base } else { item.kind.about().2 });
        }
        self.screens[screen].items.push(item);
        self.next - 1
    }
    pub fn add_screen(&mut self, name: &str) -> usize {
        let id = self.fresh();
        let name = if lang::good_name(name) && !self.names().contains(name) { name.to_string() } else { self.free_name("Screen") };
        self.screens.push(Screen { id, name, ..Default::default() });
        self.screens.len() - 1
    }
    /// A screen once more, with its things and code. All get names of their own, and the code of the copy uses those.
    pub fn copy_screen(&mut self, n: usize) -> Result<usize, String> {
        if self.screens.len() >= 200 || self.items().count() + self.screens[n].items.len() > MAX_ITEMS {
            return Err("This app has too many things already.".into());
        }
        let old = self.screens[n].clone();
        let at = self.add_screen("");
        let mut names = vec![(old.name.clone(), self.screens[at].name.clone())];
        let (id, name) = (self.screens[at].id, self.screens[at].name.clone());
        self.screens[at] = Screen { id, name, items: vec![], ..old.clone() };
        for i in old.items {
            let was = i.name.clone();
            self.add(at, i);
            names.push((was, self.screens[at].items.last().unwrap().name.clone()));
        }
        let s = &mut self.screens[at];
        for c in s.code.iter_mut().chain(s.items.iter_mut().flat_map(|i| &mut i.code)) {
            for (a, b) in &names {
                *c = lang::rename(c, a, b);
            }
        }
        Ok(at)
    }
    /// Gives a thing or screen a new name, also in all code. Says why if it cannot.
    pub fn rename(&mut self, old: &str, new: &str) -> Result<(), String> {
        if old == new {
            return Ok(());
        }
        if !lang::good_name(new) {
            return Err(if lang::reserved(new) { format!("“{new}” is a word of the language. Choose another name.") } else { "A name starts with a letter and has only letters, digits and _.".into() });
        }
        if self.names().contains(new) || lang::functions(&self.code).iter().any(|f| f == new) {
            return Err(format!("Something else is called “{new}”."));
        }
        self.codes(|c| *c = lang::rename(c, old, new));
        self.screens.iter_mut().filter(|s| s.name == old).for_each(|s| s.name = new.into());
        self.screens.iter_mut().flat_map(|s| &mut s.items).filter(|i| i.name == old).for_each(|i| i.name = new.into());
        Ok(())
    }
    fn codes(&mut self, mut f: impl FnMut(&mut String)) {
        f(&mut self.code);
        for s in &mut self.screens {
            s.code.iter_mut().for_each(&mut f);
            s.items.iter_mut().flat_map(|i| &mut i.code).for_each(&mut f);
        }
    }
    pub fn events(&self) -> Vec<Event> {
        let mut all = vec![Event::Start];
        for s in &self.screens {
            all.extend([Event::Screen(s.id, 0), Event::Screen(s.id, 1)]);
            all.extend(s.items.iter().flat_map(|i| (0..i.kind.events().len()).map(|n| Event::Item(i.id, n))));
        }
        all
    }
    pub fn code_of(&self, e: Event) -> Option<&String> {
        match e {
            Event::Start => Some(&self.code),
            Event::Screen(id, n) => self.screens.iter().find(|s| s.id == id).map(|s| &s.code[n]),
            Event::Item(id, n) => self.item(id).filter(|i| n < i.kind.events().len()).map(|i| &i.code[n]),
        }
    }
    pub fn code_mut(&mut self, e: Event) -> Option<&mut String> {
        match e {
            Event::Start => Some(&mut self.code),
            Event::Screen(id, n) => self.screens.iter_mut().find(|s| s.id == id).map(|s| &mut s.code[n]),
            Event::Item(id, n) => self.item_mut(id).map(|i| &mut i.code[n]),
        }
    }
    /// When a piece of code runs, in words.
    pub fn when(&self, e: Event) -> String {
        match e {
            Event::Start => "When the app starts".into(),
            Event::Screen(id, n) => {
                let Some(s) = self.screens.iter().find(|s| s.id == id) else { return String::new() };
                if n == 0 { format!("When {} opens", s.name) } else { format!("Again and again on {}", s.name) }
            }
            Event::Item(id, n) => self.item(id).map_or(String::new(), |i| format!("When {} {}", i.name, i.kind.events()[n])),
        }
    }
    /// Forgets pictures that nothing shows.
    pub fn tidy(&mut self) {
        let used: HashSet<u64> = self.items().filter_map(|i| i.picture).collect();
        self.pictures.retain(|k, _| used.contains(k));
    }
    /// Makes sure that a file from somewhere else cannot break anything.
    pub fn check(&mut self) -> Result<(), String> {
        let bad = || Err("The file is damaged.".to_string());
        if self.screens.is_empty() || self.screens.len() > 200 || self.items().count() > MAX_ITEMS || !self.w.is_finite() || !self.h.is_finite() {
            return bad();
        }
        self.w = self.w.clamp(100.0, 4000.0);
        self.h = self.h.clamp(100.0, 4000.0);
        let mut long = false;
        self.codes(|c| long |= c.len() > MAX_CODE);
        let mut names = HashSet::new();
        let mut ids = HashSet::new();
        for s in &mut self.screens {
            if !s.every.is_finite() || !lang::good_name(&s.name) || !names.insert(s.name.clone()) || !ids.insert(s.id) {
                return bad();
            }
            s.every = s.every.clamp(0.02, 86_400.0);
            for i in &mut s.items {
                if !lang::good_name(&i.name) || !names.insert(i.name.clone()) || !ids.insert(i.id) || [i.x, i.y, i.w, i.h, i.value, i.min, i.max, i.step, i.size, i.round].iter().any(|v| !v.is_finite() || v.abs() > 1e9) {
                    return bad();
                }
                (i.x, i.y) = (i.x.clamp(-1e5, 1e5), i.y.clamp(-1e5, 1e5));
                (i.w, i.h) = (i.w.clamp(0.0, 1e4), i.h.clamp(0.0, 1e4));
                i.size = i.size.clamp(4.0, 200.0);
                i.round = i.round.clamp(0.0, 1e4);
                i.max = i.max.max(i.min);
                i.step = i.step.max(0.0);
                i.value = i.value.clamp(i.min, i.max);
                i.chosen = if i.chosen > i.items.len() { 0 } else { i.chosen };
                i.align = i.align.min(2);
                i.picture = i.picture.filter(|p| self.pictures.contains_key(p));
            }
        }
        self.next = self.next.max(ids.iter().chain(self.pictures.keys()).max().map_or(1, |m| m.saturating_add(1)));
        if long || self.next > 1 << 50 { bad() } else { Ok(()) }
    }
}

/// `#rrggbb`, `#rgb`, or the name of a colour.
pub fn color(t: &str) -> Option<Rgb> {
    let t = t.trim().to_lowercase();
    if let Some((_, c)) = COLORS.iter().find(|c| c.0 == t) {
        return Some(*c);
    }
    let h = t.strip_prefix('#').filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let n = u32::from_str_radix(h, 16).ok()?;
    match h.len() {
        6 => Some([(n >> 16) as u8, (n >> 8) as u8, n as u8]),
        3 => Some([(n >> 8 & 15) as u8 * 17, (n >> 4 & 15) as u8 * 17, (n & 15) as u8 * 17]),
        _ => None,
    }
}
pub fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}
pub const COLORS: [(&str, Rgb); 14] = [
    ("black", [0x1B, 0x1B, 0x1D]),
    ("white", [0xFF, 0xFF, 0xFF]),
    ("grey", [0x8E, 0x8E, 0x96]),
    ("red", [0xE1, 0x1D, 0x48]),
    ("orange", [0xF9, 0x73, 0x16]),
    ("yellow", [0xFA, 0xCC, 0x15]),
    ("lime", [0x84, 0xCC, 0x16]),
    ("green", [0x16, 0xA3, 0x4A]),
    ("teal", [0x0D, 0x94, 0x88]),
    ("cyan", [0x22, 0xB8, 0xE0]),
    ("blue", [0x25, 0x63, 0xEB]),
    ("indigo", [0x43, 0x38, 0xCA]),
    ("violet", [0x93, 0x33, 0xEA]),
    ("pink", [0xEC, 0x48, 0x99]),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_change_everywhere() {
        let mut d = Document::default();
        let b = d.add(0, Item::new(Kind::Button));
        d.add(0, Item::new(Kind::Text));
        d.item_mut(b).unwrap().code[0] = "text1.text = \"text1\" + text1.x // text1".into();
        d.rename("text1", "total").unwrap();
        assert_eq!(d.item(b).unwrap().code[0], "total.text = \"text1\" + total.x // text1");
        assert!(d.rename("total", "button1").is_err() && d.rename("total", "if").is_err() && d.rename("total", "9x").is_err());
        assert!(d.check().is_ok());
        let twin = d.item(b).unwrap().clone();
        let c = d.add(0, twin);
        assert_eq!(d.item(c).unwrap().name, "button2");
        d.screens[0].items[0].name = "button2".into();
        assert!(d.check().is_err());
    }
    #[test]
    fn colours() {
        assert_eq!((color("Red"), color("#0f8"), color("#102030")), (Some([0xE1, 0x1D, 0x48]), Some([0, 255, 0x88]), Some([16, 32, 48])));
        assert!(color("#12").is_none() && color("").is_none() && color("#ééé").is_none());
    }
}
