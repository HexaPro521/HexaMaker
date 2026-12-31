//! Runs a made app: its things, variables and code. `page.html` does the same in the browser;
//! `tests/page.rs` compares both, so every change has to be made in both.

use crate::lang::{Built, Do, Expr, Fault, Line};
use crate::model::{self, Document, Event, Item, Kind};
use serde_json::Value as Json;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;

const STEPS: usize = 1_000_000;
const DEPTH: usize = 600;
const LONG: usize = 1_000_000;
const MANY: usize = 100_000;

#[derive(Clone, Debug, PartialEq)]
pub enum V {
    Nothing,
    Num(f64),
    Text(Rc<str>),
    Bool(bool),
    List(Rc<Vec<V>>),
    /// A thing on a screen, by its name.
    Item(Rc<str>),
}
use V::{Bool, List, Nothing, Num, Text};
use crate::sound::{self, SOUNDS, Tone};

type R<T> = Result<T, String>;

/// Numbers as people write them: at most ten digits after the dot.
pub fn number_text(x: f64) -> String {
    if x.abs() >= 1e21 {
        return if x < 0.0 { "-∞" } else { "∞" }.into();
    }
    let digits = if x.abs() < 1e5 { 10 } else if x.abs() < 1e10 { 5 } else { 0 };
    let f = 10f64.powi(digits);
    let r = if digits > 0 { (x * f + 0.5).floor() / f } else { (x + 0.5).floor() };
    let t = format!("{r:.*}", digits as usize);
    let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.') } else { &t };
    if t == "-0" { "0".into() } else { t.into() }
}
pub fn to_number(t: &str) -> Option<f64> {
    let t = t.trim();
    let t = if t.contains('.') { t.to_string() } else { t.replacen(',', ".", 1) };
    let b = t.strip_prefix(['+', '-']).unwrap_or(&t);
    let good = b.bytes().any(|c| c.is_ascii_digit()) && b.bytes().all(|c| c.is_ascii_digit() || c == b'.') && b.matches('.').count() <= 1 && b.len() < 300;
    if good { t.parse().ok() } else { None }
}
impl V {
    pub fn text(&self) -> String {
        match self {
            Nothing => String::new(),
            Num(n) => number_text(*n),
            Text(t) | V::Item(t) => t.to_string(),
            Bool(b) => b.to_string(),
            List(l) => l.iter().map(V::text).collect::<Vec<_>>().join(", "),
        }
    }
    fn number(&self) -> R<f64> {
        match self {
            Num(n) => Ok(*n),
            Text(t) => to_number(t).ok_or_else(|| if t.trim().is_empty() { "There is no number here, the text is empty.".into() } else { format!("“{}” is not a number.", short(t)) }),
            v => Err(format!("{} is not a number.", v.what())),
        }
    }
    fn yes(&self) -> R<bool> {
        if let Bool(b) = self { Ok(*b) } else { Err(format!("{} is neither true nor false.", self.what())) }
    }
    fn list(&self) -> R<Rc<Vec<V>>> {
        if let List(l) = self { Ok(l.clone()) } else { Err(format!("{} is not a list.", self.what())) }
    }
    fn what(&self) -> String {
        match self {
            Nothing => "Nothing".into(),
            List(_) => "A list".into(),
            v => format!("“{}”", short(&v.text())),
        }
    }
    fn same(&self, o: &V) -> bool {
        match (self, o) {
            (Num(a), Num(b)) => a == b,
            (Num(a), Text(t)) | (Text(t), Num(a)) => to_number(t) == Some(*a),
            (List(a), List(b)) => a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| a.same(b)),
            (a, b) => a == b,
        }
    }
    pub fn json(&self) -> Json {
        match self {
            Nothing => Json::Null,
            Num(n) => (*n).into(),
            Bool(b) => (*b).into(),
            List(l) => l.iter().map(V::json).collect(),
            v => v.text().into(),
        }
    }
    pub fn from_json(j: &Json) -> V {
        match j {
            Json::Null | Json::Object(_) => Nothing,
            Json::Number(n) => Num(n.as_f64().unwrap_or(0.0)),
            Json::Bool(b) => Bool(*b),
            Json::String(t) => text(t),
            Json::Array(l) => List(Rc::new(l.iter().map(V::from_json).collect())),
        }
    }
}
fn text(t: impl AsRef<str>) -> V {
    Text(t.as_ref().into())
}
fn short(t: &str) -> String {
    if t.chars().count() > 30 { t.chars().take(30).chain(['…']).collect() } else { t.into() }
}
fn compare(a: &V, b: &V) -> R<std::cmp::Ordering> {
    if let (Text(x), Text(y)) = (a, b)
        && (to_number(x).is_none() || to_number(y).is_none())
    {
        return Ok(x.cmp(y));
    }
    let (x, y) = (a.number()?, b.number()?);
    Ok(x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal))
}
/// A place in a list, counted from 1.
fn place(v: &V, len: usize) -> R<usize> {
    let n = v.number()?;
    if n.fract() != 0.0 || n < 1.0 || n > len as f64 {
        return Err(if len == 0 { format!("There is no number {}, because this is empty.", number_text(n)) } else { format!("There is no number {}. The last one is {len}.", number_text(n)) });
    }
    Ok(n as usize - 1)
}

/// What the window has to do for the app.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Open(String),
    Copy(String),
    Sound(Vec<Tone>),
}

/// Why the lines of a block did not go on.
enum Flow {
    On,
    Stop,
    Return(V),
}

pub struct Machine {
    code: Rc<Built>,
    pub doc: Document,
    /// Where each thing is: screen, place.
    at: HashMap<Rc<str>, (usize, usize)>,
    pub screen: usize,
    pub vars: HashMap<String, V>,
    frames: Vec<HashMap<String, V>>,
    steps: usize,
    depth: usize,
    line: usize,
    /// Screens whose code still has to run.
    opened: usize,
    pub messages: VecDeque<String>,
    pub wishes: Vec<Wish>,
    pub keys: HashSet<String>,
    /// The thing that is held with the mouse or a finger.
    pub held: Option<u64>,
    pub kept: BTreeMap<String, Json>,
    pub kept_changed: bool,
    pub fault: Option<(Event, Fault)>,
    /// The repeated code of a screen rests after a mistake.
    broken: HashSet<u64>,
    behind: f64,
    seed: u64,
}

impl Machine {
    /// Starts the app. `kept` is what earlier runs have saved.
    pub fn new(doc: &Document, code: Built, kept: BTreeMap<String, Json>) -> Machine {
        let at = doc.screens.iter().enumerate().flat_map(|(s, x)| x.items.iter().enumerate().map(move |(i, y)| (y.name.as_str().into(), (s, i)))).collect();
        let mut m = Machine {
            code: Rc::new(code),
            doc: doc.clone(),
            at,
            screen: 0,
            vars: HashMap::new(),
            frames: vec![],
            steps: 0,
            depth: 0,
            line: 0,
            opened: 1,
            messages: VecDeque::new(),
            wishes: vec![],
            keys: HashSet::new(),
            held: None,
            kept,
            kept_changed: false,
            fault: None,
            broken: HashSet::new(),
            behind: 0.0,
            seed: (now() * 1000.0) as u64 | 1,
        };
        m.event(Event::Start);
        m
    }
    /// Runs the code for something that has happened.
    pub fn event(&mut self, e: Event) {
        self.steps = 0;
        let mut e = e;
        let mut chain = 0;
        loop {
            self.frames = vec![HashMap::new()];
            self.depth = 0;
            let code = self.code.clone();
            if let Some(b) = code.code.get(&e)
                && let Err(t) = self.block(&code, b)
            {
                if let Event::Screen(id, 1) = e {
                    self.broken.insert(id);
                }
                self.fault = Some((e, Fault { line: self.line, text: t }));
            }
            if self.opened == 0 {
                return;
            }
            (self.opened, self.behind) = (0, 0.0);
            chain += 1;
            if chain > 50 {
                self.fault = Some((e, Fault { line: self.line, text: "Screens open each other without an end.".into() }));
                return;
            }
            e = Event::Screen(self.doc.screens[self.screen].id, 0);
        }
    }
    /// Lets time go on; true if repeated code ran.
    pub fn advance(&mut self, seconds: f64) -> bool {
        let s = &self.doc.screens[self.screen];
        let e = Event::Screen(s.id, 1);
        if self.broken.contains(&s.id) || !self.code.code.contains_key(&e) || !self.messages.is_empty() {
            return false;
        }
        let every = s.every.max(0.02);
        self.behind += seconds;
        let mut ran = 0;
        while self.behind >= every {
            self.behind -= every;
            let on = self.screen;
            self.event(e);
            ran += 1;
            if ran >= 5 || self.screen != on || self.broken.contains(&self.doc.screens[on].id) || !self.messages.is_empty() {
                // A slow computer shows slow motion instead of a jump.
                self.behind = 0.0;
            }
        }
        ran > 0
    }
    pub fn ticks(&self) -> Option<f64> {
        let s = &self.doc.screens[self.screen];
        (self.code.code.contains_key(&Event::Screen(s.id, 1)) && !self.broken.contains(&s.id)).then(|| (s.every.max(0.02) - self.behind).max(0.0))
    }
    /// Whether anything happens when this is pressed.
    pub fn reacts(&self, id: u64) -> bool {
        self.code.code.contains_key(&Event::Item(id, 0))
    }
    fn item(&self, name: &str) -> &Item {
        let (s, i) = self.at[name];
        &self.doc.screens[s].items[i]
    }

    fn block(&mut self, c: &Built, b: &[Line]) -> R<Flow> {
        self.deeper()?;
        for l in b {
            self.line = l.line;
            self.step()?;
            match self.run(c, l)? {
                Flow::On => {}
                f => {
                    self.depth -= 1;
                    return Ok(f);
                }
            }
        }
        self.depth -= 1;
        Ok(Flow::On)
    }
    fn step(&mut self) -> R<()> {
        self.steps += 1;
        if self.steps > STEPS { Err("This takes too long. Does a loop never end?".into()) } else { Ok(()) }
    }
    fn deeper(&mut self) -> R<()> {
        self.depth += 1;
        if self.depth > DEPTH { Err("Functions call each other too often.".into()) } else { Ok(()) }
    }
    fn run(&mut self, c: &Built, l: &Line) -> R<Flow> {
        match &l.what {
            Do::Set(to, how, v) => {
                let mut v = self.eval(c, v)?;
                if *how != "=" {
                    let old = self.eval(c, to)?;
                    v = self.op(how, &old, &v)?;
                }
                self.set(c, to, v)?;
            }
            Do::Local(n, v) => {
                let v = self.eval(c, v)?;
                self.frames.last_mut().unwrap().insert(n.clone(), v);
            }
            Do::If(arms, rest) => {
                for (cond, b) in arms {
                    if self.eval(c, cond)?.yes()? {
                        return self.block(c, b);
                    }
                }
                return self.block(c, rest);
            }
            Do::Repeat(n, b) => {
                let n = self.eval(c, n)?.number()?;
                let mut i = 0.0;
                while i < n.floor() {
                    i += 1.0;
                    self.step()?;
                    match self.block(c, b)? {
                        Flow::On => {}
                        Flow::Stop => break,
                        f => return Ok(f),
                    }
                }
            }
            Do::While(cond, b) => loop {
                self.step()?;
                self.line = l.line;
                if !self.eval(c, cond)?.yes()? {
                    break;
                }
                match self.block(c, b)? {
                    Flow::On => {}
                    Flow::Stop => break,
                    f => return Ok(f),
                }
            },
            Do::For(n, e, b) => {
                for v in self.eval(c, e)?.list()?.iter() {
                    self.step()?;
                    self.frames.last_mut().unwrap().insert(n.clone(), v.clone());
                    match self.block(c, b)? {
                        Flow::On => {}
                        Flow::Stop => break,
                        f => return Ok(f),
                    }
                }
            }
            Do::Return(v) => {
                return Ok(Flow::Return(match v {
                    Some(v) => self.eval(c, v)?,
                    None => Nothing,
                }));
            }
            Do::Stop => return Ok(Flow::Stop),
            Do::Call(e) => drop(self.eval(c, e)?),
        }
        Ok(Flow::On)
    }
    /// Puts a value into a variable, a property or a place of a list.
    fn set(&mut self, c: &Built, to: &Expr, v: V) -> R<()> {
        match to {
            Expr::Var(n) => {
                let f = self.frames.last_mut().unwrap();
                if let Some(x) = f.get_mut(n) {
                    *x = v;
                } else {
                    self.vars.insert(n.clone(), v);
                }
                Ok(())
            }
            Expr::Prop(e, p) => match self.eval(c, e)? {
                V::Item(n) => self.set_prop(&n, p, &v),
                v => Err(format!("{} is not a thing on a screen.", v.what())),
            },
            Expr::At(l, i) => {
                let mut old = self.eval(c, l)?.list()?;
                let i = self.eval(c, i)?;
                let i = place(&i, old.len())?;
                Rc::make_mut(&mut old)[i] = v;
                self.set(c, l, List(old))
            }
            _ => Err("This cannot get a value.".into()),
        }
    }
    fn eval(&mut self, c: &Built, e: &Expr) -> R<V> {
        self.step()?;
        self.deeper()?;
        let v = match e {
            Expr::Num(n) => Num(*n),
            Expr::Text(t) => text(t),
            Expr::Bool(b) => Bool(*b),
            Expr::Item(n) => V::Item(n.as_str().into()),
            Expr::Var(n) => match self.frames.last().unwrap().get(n).or_else(|| self.vars.get(n)) {
                Some(v) => v.clone(),
                None => return Err(format!("“{n}” has no value yet.")),
            },
            Expr::Prop(e, p) => match self.eval(c, e)? {
                V::Item(n) => self.prop(&n, p)?,
                v => return Err(format!("{} is not a thing on a screen.", v.what())),
            },
            Expr::At(l, i) => {
                let (l, i) = (self.eval(c, l)?, self.eval(c, i)?);
                if let Text(t) = &l {
                    let i = place(&i, t.chars().count())?;
                    text(t.chars().nth(i).unwrap().to_string())
                } else {
                    let l = l.list()?;
                    l[place(&i, l.len())?].clone()
                }
            }
            Expr::List(l) => {
                let mut out = vec![];
                for e in l {
                    out.push(self.eval(c, e)?);
                }
                List(Rc::new(out))
            }
            Expr::Minus(e) => Num(-self.eval(c, e)?.number()?),
            Expr::Not(e) => Bool(!self.eval(c, e)?.yes()?),
            Expr::Op("and", a, b) => Bool(self.eval(c, a)?.yes()? && self.eval(c, b)?.yes()?),
            Expr::Op("or", a, b) => Bool(self.eval(c, a)?.yes()? || self.eval(c, b)?.yes()?),
            Expr::Op(o, a, b) => {
                let (a, b) = (self.eval(c, a)?, self.eval(c, b)?);
                self.op(o, &a, &b)?
            }
            Expr::Call(n, args) => {
                let mut v = vec![];
                for a in args {
                    v.push(self.eval(c, a)?);
                }
                if let Some(f) = c.functions.get(n) {
                    self.frames.push(f.takes.iter().cloned().zip(v).collect());
                    let line = self.line;
                    let r = self.block(c, &f.body)?;
                    self.line = line;
                    self.frames.pop();
                    if let Flow::Return(v) = r { v } else { Nothing }
                } else if matches!(n.as_str(), "add" | "remove" | "clear") {
                    self.change_list(c, n, &args[0], &v)?;
                    Nothing
                } else {
                    self.call(n, &v)?
                }
            }
        };
        self.depth -= 1;
        Ok(v)
    }
    fn op(&mut self, o: &str, a: &V, b: &V) -> R<V> {
        Ok(match o {
            "==" => Bool(a.same(b)),
            "!=" => Bool(!a.same(b)),
            "<" => Bool(compare(a, b)?.is_lt()),
            "<=" => Bool(compare(a, b)?.is_le()),
            ">" => Bool(compare(a, b)?.is_gt()),
            ">=" => Bool(compare(a, b)?.is_ge()),
            "+" => match (a, b) {
                (Num(a), Num(b)) => Num(a + b),
                (List(a), List(b)) => {
                    let l: Vec<V> = a.iter().chain(b.iter()).cloned().collect();
                    many(l.len())?;
                    List(Rc::new(l))
                }
                _ => {
                    let t = a.text() + &b.text();
                    if t.len() > LONG {
                        return Err("This text is too long.".into());
                    }
                    text(t)
                }
            },
            _ => {
                let (a, b) = (a.number()?, b.number()?);
                match o {
                    "-" => Num(a - b),
                    "*" => Num(a * b),
                    _ if b == 0.0 => return Err("Nothing can be divided by 0.".into()),
                    "/" => Num(a / b),
                    // The sign of the second number, as on a clock.
                    _ => Num(a - b * (a / b).floor()),
                }
            }
        })
    }
    fn change_list(&mut self, c: &Built, how: &str, to: &Expr, v: &[V]) -> R<()> {
        let item = if let V::Item(n) = &v[0] { Some(n.clone()) } else { None };
        let mut l = match &item {
            Some(n) => self.prop(n, "items")?.list()?,
            None => v[0].list()?,
        };
        let new = Rc::make_mut(&mut l);
        match how {
            "add" => {
                many(new.len() + 1)?;
                self.steps += new.len() / 20;
                new.push(v[1].clone());
            }
            "remove" => drop(new.remove(place(&v[1], new.len())?)),
            _ => new.clear(),
        }
        match item {
            Some(n) => self.set_prop(&n, "items", &List(l)),
            None => self.set(c, to, List(l)),
        }
    }
    fn prop(&self, n: &str, p: &str) -> R<V> {
        let i = self.item(n);
        if !i.kind.has(p) {
            return Err(format!("“{n}” has no {p}."));
        }
        let colour = |c: Option<model::Rgb>| c.map_or(text(""), |c| text(model::hex(c)));
        Ok(match p {
            "x" => Num(i.x),
            "y" => Num(i.y),
            "width" => Num(i.w),
            "height" => Num(i.h),
            "size" => Num(i.size),
            "value" => Num(i.value),
            "chosen" => Num(i.chosen as f64),
            "visible" => Bool(i.visible),
            "on" => Bool(i.on),
            "items" => List(Rc::new(i.items.iter().map(text).collect())),
            "color" => colour(i.color),
            "fill" => colour(i.fill),
            _ if matches!(i.kind, Kind::Choice | Kind::List) => text(i.chosen.checked_sub(1).and_then(|c| i.items.get(c)).map_or("", |t| t)),
            _ => text(&i.text),
        })
    }
    fn set_prop(&mut self, n: &str, p: &str, v: &V) -> R<()> {
        let (s, i) = self.at[n];
        let i = &mut self.doc.screens[s].items[i];
        if !i.kind.has(p) {
            return Err(format!("“{n}” has no {p}."));
        }
        let colour = || -> R<Option<model::Rgb>> {
            let t = v.text();
            if t.is_empty() { Ok(None) } else { model::color(&t).map(Some).ok_or(format!("“{}” is not a colour. Use a name like red, or #ff8800.", short(&t))) }
        };
        match p {
            "x" => i.x = v.number()?.clamp(-1e5, 1e5),
            "y" => i.y = v.number()?.clamp(-1e5, 1e5),
            "width" => i.w = v.number()?.clamp(0.0, 1e4),
            "height" => i.h = v.number()?.clamp(0.0, 1e4),
            "size" => i.size = v.number()?.clamp(4.0, 200.0),
            "value" => i.value = v.number()?.max(i.min).min(i.max),
            "chosen" => {
                let c = v.number()?;
                i.chosen = if c >= 1.0 && c <= i.items.len() as f64 { c as usize } else { 0 };
            }
            "visible" => i.visible = v.yes()?,
            "on" => i.on = v.yes()?,
            "items" => {
                i.items = v.list()?.iter().map(V::text).collect();
                if i.chosen > i.items.len() {
                    i.chosen = 0;
                }
            }
            "color" => i.color = colour()?,
            "fill" => i.fill = colour()?,
            _ if matches!(i.kind, Kind::Choice | Kind::List) => {
                let t = v.text();
                i.chosen = i.items.iter().position(|x| *x == t).map_or(0, |n| n + 1);
            }
            _ => i.text = v.text(),
        }
        Ok(())
    }
    fn random(&mut self) -> f64 {
        // xorshift64*
        self.seed ^= self.seed >> 12;
        self.seed ^= self.seed << 25;
        self.seed ^= self.seed >> 27;
        (self.seed.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
    /// A loop could ask for thousands before the next picture; nobody could hear them.
    fn sound(&mut self, tones: Vec<Tone>) {
        if self.wishes.len() < 24 {
            self.wishes.push(Wish::Sound(tones));
        }
    }
    fn call(&mut self, name: &str, v: &[V]) -> R<V> {
        let thing = |v: &V| if let V::Item(n) = v { Ok(n.clone()) } else { Err(format!("{} is not a thing on a screen.", v.what())) };
        let n = |i: usize| v[i].number();
        let t = |i: usize| v[i].text();
        Ok(match name {
            "go" => {
                let t = t(0);
                let Some(s) = self.doc.screens.iter().position(|s| s.name == t) else { return Err(format!("There is no screen “{}”.", short(&t))) };
                self.screen = s;
                self.opened = 1;
                Nothing
            }
            "message" => {
                if self.messages.len() < 20 {
                    self.messages.push_back(t(0));
                }
                Nothing
            }
            "show" | "hide" => {
                self.set_prop(&thing(&v[0])?, "visible", &Bool(name == "show"))?;
                Nothing
            }
            "save" => {
                self.kept.insert(t(0), v[1].json());
                self.kept_changed = true;
                Nothing
            }
            "load" => match self.kept.get(&t(0)) {
                Some(j) => V::from_json(j),
                None => v.get(1).cloned().unwrap_or(Nothing),
            },
            "open" => {
                let t = t(0);
                if !["https://", "http://", "mailto:"].iter().any(|p| t.starts_with(p)) {
                    return Err("The address has to start with https://".into());
                }
                self.wishes.push(Wish::Open(t));
                Nothing
            }
            "copy" => {
                self.wishes.push(Wish::Copy(t(0)));
                Nothing
            }
            "sound" => {
                let t = t(0);
                let Some((_, tones)) = SOUNDS.iter().find(|s| s.0 == t) else { return Err(format!("There is no sound “{}”.", short(&t))) };
                self.sound(tones.to_vec());
                Nothing
            }
            "tone" => {
                let f = match &v[0] { Text(t) => sound::note(t), _ => None };
                let f = f.map_or_else(|| n(0), Ok)?.clamp(20.0, 20000.0);
                self.sound(vec![Tone(0.0, f, f, n(1)?.clamp(0.02, 10.0), 1)]);
                Nothing
            }
            "number" => Num(n(0)?),
            "round" => {
                let f = 10f64.powi(if v.len() > 1 { n(1)?.clamp(0.0, 10.0) as i32 } else { 0 });
                Num((n(0)? * f + 0.5).floor() / f)
            }
            "floor" => Num(n(0)?.floor()),
            "ceil" => Num(n(0)?.ceil()),
            "random" => {
                let (a, b) = (n(0)?.ceil(), n(1)?.floor());
                if b < a {
                    return Err("The first number has to be the smaller one.".into());
                }
                Num(a + (self.random() * (b - a + 1.0)).floor())
            }
            "min" | "max" => {
                let l = if let [List(l)] = v { l.to_vec() } else { v.to_vec() };
                let mut best: Option<f64> = None;
                for x in &l {
                    let x = x.number()?;
                    best = Some(best.map_or(x, |b| if (x < b) == (name == "min") { x } else { b }));
                }
                Num(best.ok_or("The list is empty.")?)
            }
            "abs" => Num(n(0)?.abs()),
            "sqrt" => {
                let x = n(0)?;
                if x < 0.0 {
                    return Err("A number below 0 has no square root.".into());
                }
                Num(x.sqrt())
            }
            "power" => {
                let r = n(0)?.powf(n(1)?);
                if r.is_nan() {
                    return Err("This power does not exist.".into());
                }
                Num(r)
            }
            "sin" => Num(n(0)?.to_radians().sin()),
            "cos" => Num(n(0)?.to_radians().cos()),
            "text" => text(t(0)),
            "length" => Num(if let List(l) = &v[0] { l.len() } else { t(0).chars().count() } as f64),
            "upper" => text(t(0).to_uppercase()),
            "lower" => text(t(0).to_lowercase()),
            "trim" => text(t(0).trim()),
            "part" => {
                let c: Vec<char> = t(0).chars().collect();
                let (a, b) = (n(1)?.floor().clamp(1.0, 1e9) as usize, n(2)?.floor().clamp(0.0, c.len() as f64) as usize);
                text(c.get(a - 1..b).map_or(String::new(), |c| c.iter().collect()))
            }
            "replace" => {
                let (a, b) = (t(1), t(2));
                let r = if a.is_empty() { t(0) } else { t(0).replace(&a, &b) };
                if r.len() > LONG {
                    return Err("This text is too long.".into());
                }
                text(r)
            }
            "split" => {
                let (a, b) = (t(0), t(1));
                let l: Vec<V> = if a.is_empty() { vec![] } else if b.is_empty() { a.chars().map(|c| text(c.to_string())).collect() } else { a.split(&b).map(text).collect() };
                many(l.len())?;
                List(Rc::new(l))
            }
            "contains" => Bool(match &v[0] {
                List(l) => l.iter().any(|x| x.same(&v[1])),
                x => x.text().contains(&t(1)),
            }),
            "find" => Num(match &v[0] {
                List(l) => l.iter().position(|x| x.same(&v[1])).map_or(0, |n| n + 1),
                x => {
                    let x = x.text();
                    x.find(&t(1)).map_or(0, |n| x[..n].chars().count() + 1)
                }
            } as f64),
            "join" => text(v[0].list()?.iter().map(V::text).collect::<Vec<_>>().join(&t(1))),
            "range" => {
                let (a, b) = (n(0)?, n(1)?);
                let count = (b - a).floor() + 1.0;
                many(count.max(0.0) as usize)?;
                List(Rc::new((0..count.max(0.0) as usize).map(|i| Num(a + i as f64)).collect()))
            }
            "sort" => {
                let mut l = v[0].list()?.to_vec();
                let numbers: R<Vec<f64>> = l.iter().map(V::number).collect();
                if let Ok(mut n) = numbers {
                    // Equal ones keep their order, also as text.
                    let mut all: Vec<(f64, V)> = n.drain(..).zip(l).collect();
                    all.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                    l = all.into_iter().map(|a| a.1).collect();
                } else {
                    l.sort_by_key(V::text);
                }
                List(Rc::new(l))
            }
            "reverse" => List(Rc::new(v[0].list()?.iter().rev().cloned().collect())),
            "shuffle" => {
                let mut l = v[0].list()?.to_vec();
                for i in (1..l.len()).rev() {
                    let j = (self.random() * (i + 1) as f64) as usize;
                    l.swap(i, j);
                }
                List(Rc::new(l))
            }
            "pick" => {
                let l = v[0].list()?;
                if l.is_empty() {
                    return Err("The list is empty.".into());
                }
                l[(self.random() * l.len() as f64) as usize].clone()
            }
            "key" => Bool(self.keys.contains(&t(0).to_lowercase())),
            "pressed" => {
                let n = thing(&v[0])?;
                Bool(self.held == Some(self.item(&n).id))
            }
            "touching" => {
                let (a, b) = (thing(&v[0])?, thing(&v[1])?);
                let here = |n: &Rc<str>| self.at[n].0 == self.screen && self.item(n).visible;
                let (x, y) = (self.item(&a), self.item(&b));
                Bool(a != b && here(&a) && here(&b) && x.x < y.x + y.w && y.x < x.x + x.w && x.y < y.y + y.h && y.y < x.y + x.h)
            }
            "clock" => Num(now()),
            "date" => text(chrono::Local::now().format("%Y-%m-%d").to_string()),
            "time" => text(chrono::Local::now().format("%H:%M").to_string()),
            "add_days" => {
                let by = chrono::Duration::days(n(1)?.floor().clamp(-1e7, 1e7) as i64);
                match day(&v[0])?.checked_add_signed(by).filter(good_day) {
                    Some(d) => text(d.format("%Y-%m-%d").to_string()),
                    None => return Err("This date is too far away.".into()),
                }
            }
            "days_between" => Num((day(&v[1])? - day(&v[0])?).num_days() as f64),
            "weekday_of" => Num(chrono::Datelike::weekday(&day(&v[0])?).number_from_monday() as f64),
            _ => return Err(format!("There is no command “{name}”.")),
        })
    }
}
fn good_day(d: &chrono::NaiveDate) -> bool {
    (1..=9999).contains(&chrono::Datelike::year(d))
}
/// Reads a date as `date()` gives it.
fn day(v: &V) -> R<chrono::NaiveDate> {
    let t = v.text();
    let plain = t.len() == 10 && t.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
    let d = if plain { chrono::NaiveDate::parse_from_str(&t, "%Y-%m-%d").ok().filter(good_day) } else { None };
    d.ok_or_else(|| format!("“{}” is not a date such as 2026-12-31.", short(&t)))
}
fn many(n: usize) -> R<()> {
    if n > MANY { Err("This list is too long.".into()) } else { Ok(()) }
}
fn now() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::now() / 1000.0;
    #[cfg(not(target_arch = "wasm32"))]
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}
