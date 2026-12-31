//! The language of HexaMaker: from text to something that can run, and mistakes in plain words.
//! `run.rs` runs it here and `page.html` in exported pages, both from the same tree.

use crate::model::{Document, Event};
use serde_json::{Value as Json, json};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// Counted from 1.
    pub line: usize,
    pub text: String,
}
type R<T> = Result<T, Fault>;

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(f64),
    Text(String),
    Bool(bool),
    Var(String),
    /// A thing by its name.
    Item(String),
    Prop(Box<Expr>, String),
    At(Box<Expr>, Box<Expr>),
    List(Vec<Expr>),
    Call(String, Vec<Expr>),
    Op(&'static str, Box<Expr>, Box<Expr>),
    Minus(Box<Expr>),
    Not(Box<Expr>),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Where, how (`=`, `+`, `-`, `*`, `/`), what.
    Set(Expr, &'static str, Expr),
    Local(String, Expr),
    If(Vec<(Expr, Vec<Line>)>, Vec<Line>),
    Repeat(Expr, Vec<Line>),
    While(Expr, Vec<Line>),
    For(String, Expr, Vec<Line>),
    Return(Option<Expr>),
    Stop,
    Call(Expr),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub line: usize,
    pub what: Do,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Function {
    pub takes: Vec<String>,
    pub body: Vec<Line>,
}

pub const WORDS: [&str; 20] = ["if", "then", "else", "end", "repeat", "times", "while", "for", "in", "function", "return", "stop", "local", "and", "or", "not", "true", "false", "yes", "no"];

/// Name, fewest and most values, how it is written, what it does.
pub type Command = (&'static str, usize, usize, &'static str, &'static str);
pub const COMMANDS: [(&str, &[Command]); 5] = [
    (
        "App",
        &[
            ("go", 1, 1, "go(Screen2)", "Shows another screen"),
            ("message", 1, 1, "message(\"Hello\")", "Shows a message until OK is pressed"),
            ("show", 1, 1, "show(text1)", "Makes a thing visible"),
            ("hide", 1, 1, "hide(text1)", "Makes a thing invisible"),
            ("save", 2, 2, "save(\"points\", 12)", "Keeps a value, also when the app is closed"),
            ("load", 1, 2, "load(\"points\", 0)", "Gives a kept value, or the second one if there is none"),
            ("open", 1, 1, "open(\"https://example.org\")", "Opens a web page"),
            ("copy", 1, 1, "copy(text1.text)", "Copies text, to paste it elsewhere"),
        ],
    ),
    (
        "Numbers",
        &[
            ("number", 1, 1, "number(field1.text)", "Makes a number of text. Needed before + with typed numbers"),
            ("round", 1, 2, "round(3.456, 1)", "Rounds, here to one digit: 3.5"),
            ("floor", 1, 1, "floor(3.9)", "The whole number below: 3"),
            ("ceil", 1, 1, "ceil(3.1)", "The whole number above: 4"),
            ("random", 2, 2, "random(1, 6)", "A whole number by luck, from 1 to 6"),
            ("min", 1, 20, "min(a, b)", "The smallest"),
            ("max", 1, 20, "max(a, b)", "The largest"),
            ("abs", 1, 1, "abs(-5)", "Without the minus: 5"),
            ("sqrt", 1, 1, "sqrt(16)", "The square root: 4"),
            ("power", 2, 2, "power(2, 8)", "2 times itself, 8 times: 256"),
            ("sin", 1, 1, "sin(90)", "The sine of degrees: 1"),
            ("cos", 1, 1, "cos(0)", "The cosine of degrees: 1"),
        ],
    ),
    (
        "Text",
        &[
            ("text", 1, 1, "text(12)", "Makes text of anything"),
            ("length", 1, 1, "length(field1.text)", "How many letters, or how many in a list"),
            ("upper", 1, 1, "upper(\"abc\")", "Capital letters"),
            ("lower", 1, 1, "lower(\"ABC\")", "Small letters"),
            ("trim", 1, 1, "trim(field1.text)", "Without spaces around it"),
            ("part", 3, 3, "part(\"Hello\", 1, 3)", "Some letters, from and to: Hel"),
            ("replace", 3, 3, "replace(t, \"a\", \"b\")", "Every a becomes b"),
            ("split", 2, 2, "split(\"a,b\", \",\")", "Cuts text into a list"),
            ("contains", 2, 2, "contains(t, \"a\")", "Whether text or a list has this"),
            ("find", 2, 2, "find(t, \"a\")", "Where it is, counted from 1. 0 if it is not there"),
        ],
    ),
    (
        "Lists",
        &[
            ("add", 2, 2, "add(list1, \"Milk\")", "Puts something at the end"),
            ("remove", 2, 2, "remove(list1, 2)", "Takes out number 2"),
            ("clear", 1, 1, "clear(list1)", "Takes out everything"),
            ("join", 2, 2, "join(names, \", \")", "Makes one text of a list"),
            ("range", 2, 2, "range(1, 10)", "The list 1, 2, 3 … 10"),
            ("sort", 1, 1, "sort(names)", "From small to large"),
            ("reverse", 1, 1, "reverse(names)", "The other way round"),
            ("shuffle", 1, 1, "shuffle(names)", "Mixes a list"),
            ("pick", 1, 1, "pick(names)", "One of a list, by luck"),
        ],
    ),
    (
        "Games and time",
        &[
            ("key", 1, 1, "key(\"left\")", "Whether a key is held: left, right, up, down, space, enter, a … z, 0 … 9"),
            ("pressed", 1, 1, "pressed(button1)", "Whether a thing is held with the mouse or a finger"),
            ("touching", 2, 2, "touching(box1, box2)", "Whether two things lie over each other"),
            ("sound", 1, 1, "sound(\"ding\")", "Plays click, pop, ding, coin, jump, hit, right, wrong, win or lose"),
            ("tone", 2, 2, "tone(\"C4\", 0.5)", "Plays a note, or a pitch such as 440, for some seconds"),
            ("clock", 0, 0, "clock()", "Seconds, to measure time"),
            ("date", 0, 0, "date()", "Today, as 2026-12-31"),
            ("time", 0, 0, "time()", "Now, as 18:30"),
            ("add_days", 2, 2, "add_days(date(), 7)", "A date some days later, or earlier with a minus"),
            ("days_between", 2, 2, "days_between(date(), \"2030-01-01\")", "How many days from one date to another"),
            ("weekday_of", 1, 1, "weekday_of(date())", "1 for Monday to 7 for Sunday"),
        ],
    ),
];
pub const PROPS: [(&str, &str); 13] = [
    ("text", "The words on it, or what was typed or chosen"),
    ("visible", "true or false"),
    ("x", "Distance from the left"),
    ("y", "Distance from the top"),
    ("width", "Its width"),
    ("height", "Its height"),
    ("color", "Colour of the letters: \"red\" or \"#ff8800\""),
    ("fill", "Colour of the background"),
    ("size", "Size of the letters"),
    ("on", "Tick box: true or false"),
    ("value", "Slider: its number"),
    ("items", "List, choice: all lines"),
    ("chosen", "List, choice: number of the chosen line, 0 if none"),
];
pub fn command(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().flat_map(|c| c.1).find(|c| c.0 == name)
}
pub fn reserved(name: &str) -> bool {
    WORDS.contains(&name) || command(name).is_some()
}
pub fn good_name(n: &str) -> bool {
    n.chars().next().is_some_and(char::is_alphabetic) && n.chars().all(|c| c.is_alphanumeric() || c == '_') && n.chars().count() <= 40 && !reserved(n)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Num(f64),
    Text(String),
    Word(String),
    Op(&'static str),
    Note,
    /// End of a line.
    Line,
    /// Something that does not belong here.
    Bad(String),
}
const OPS: [&str; 26] = ["==", "!=", "<>", "<=", ">=", "+=", "-=", "*=", "/=", "+", "-", "*", "/", "%", "=", "<", ">", "(", ")", "[", "]", ",", ".", "×", "÷", "≠"];

/// Cuts code into words, with the place of each.
pub fn cut(code: &str) -> Vec<(Tok, std::ops::Range<usize>)> {
    let mut out = vec![];
    let mut i = 0;
    while let Some(c) = code[i..].chars().next() {
        let from = i;
        let rest = &code[i..];
        let tok = if c == '\n' {
            i += 1;
            Tok::Line
        } else if c.is_whitespace() {
            i += c.len_utf8();
            continue;
        } else if rest.starts_with("//") || c == '#' {
            i += rest.find('\n').unwrap_or(rest.len());
            Tok::Note
        } else if matches!(c, '"' | '“' | '”') {
            let mut t = String::new();
            i += c.len_utf8();
            let mut closed = false;
            let mut it = code[i..].char_indices();
            let start = i;
            i = code.len();
            while let Some((n, c)) = it.next() {
                match c {
                    '"' | '“' | '”' => {
                        (closed, i) = (true, start + n + c.len_utf8());
                        break;
                    }
                    '\n' => {
                        i = start + n;
                        break;
                    }
                    '\\' => match it.next() {
                        Some((_, 'n')) => t.push('\n'),
                        Some((n, '\n')) => {
                            i = start + n;
                            break;
                        }
                        Some((_, c)) => t.push(c),
                        None => break,
                    },
                    c => t.push(c),
                }
            }
            if closed { Tok::Text(t) } else { Tok::Bad("This text has no \" at its end.".into()) }
        } else if c.is_ascii_digit() || (c == '.' && rest[1..].starts_with(|c: char| c.is_ascii_digit())) {
            let mut dot = false;
            let n = rest.char_indices().find(|(n, c)| {
                let first_dot = *c == '.' && !dot && rest[n + 1..].starts_with(|c: char| c.is_ascii_digit());
                dot |= first_dot;
                !(c.is_ascii_digit() || first_dot)
            });
            i += n.map_or(rest.len(), |n| n.0);
            Tok::Num(code[from..i].parse().unwrap_or(0.0))
        } else if c.is_alphabetic() || c == '_' {
            i += rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len());
            Tok::Word(code[from..i].into())
        } else if let Some(o) = OPS.iter().find(|o| rest.starts_with(**o)) {
            i += o.len();
            Tok::Op(match *o {
                "<>" | "≠" => "!=",
                "×" => "*",
                "÷" => "/",
                o => o,
            })
        } else {
            i += c.len_utf8();
            Tok::Bad(format!("“{c}” does not belong here."))
        };
        out.push((tok, from..i));
    }
    out
}
pub fn rename(code: &str, old: &str, new: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    let mut dot = false;
    for (t, r) in cut(code) {
        // What follows a dot is a property and not a name.
        if !dot && matches!(&t, Tok::Word(w) if w == old) {
            out += &code[at..r.start];
            out += new;
            at = r.end;
        }
        dot = t == Tok::Op(".");
    }
    out + &code[at..]
}
/// Names of the functions in the code of the app.
pub fn functions(code: &str) -> Vec<String> {
    let t = cut(code);
    t.windows(2).filter_map(|w| if let (Tok::Word(f), Tok::Word(n)) = (&w[0].0, &w[1].0) && f == "function" { Some(n.clone()) } else { None }).collect()
}

/// What names mean in a project.
#[derive(Clone, Default)]
pub struct Names {
    pub items: HashSet<String>,
    pub screens: HashSet<String>,
    /// With the number of values that each takes.
    pub functions: HashMap<String, usize>,
}

struct Parser<'a> {
    toks: Vec<(Tok, usize)>,
    at: usize,
    names: &'a Names,
    depth: usize,
    functions: Option<Vec<(String, Function)>>,
    in_function: bool,
    loops: usize,
}

impl Parser<'_> {
    fn line(&self) -> usize {
        self.toks.get(self.at.min(self.toks.len().saturating_sub(1))).map_or(1, |t| t.1)
    }
    fn fail<T>(&self, t: impl Into<String>) -> R<T> {
        if let Some((Tok::Bad(t), line)) = self.toks.get(self.at) {
            return Err(Fault { line: *line, text: t.clone() });
        }
        Err(Fault { line: self.line(), text: t.into() })
    }
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at).map(|t| &t.0)
    }
    fn word(&mut self, w: &str) -> bool {
        let hit = matches!(self.peek(), Some(Tok::Word(x)) if x == w);
        self.at += hit as usize;
        hit
    }
    fn op(&mut self, o: &str) -> bool {
        let hit = matches!(self.peek(), Some(Tok::Op(x)) if *x == o);
        self.at += hit as usize;
        hit
    }
    fn need(&mut self, o: &str) -> R<()> {
        if self.op(o) { Ok(()) } else { self.fail(format!("“{o}” is missing here.")) }
    }
    /// Lines may break between brackets.
    fn breaks(&mut self) {
        while self.peek() == Some(&Tok::Line) {
            self.at += 1;
        }
    }
    fn name(&mut self, what: &str) -> R<String> {
        let Some(Tok::Word(w)) = self.peek().cloned() else { return self.fail(format!("The name of {what} is missing here.")) };
        if reserved(&w) {
            return self.fail(format!("“{w}” is a word of the language and cannot be a name."));
        }
        if self.names.items.contains(&w) || self.names.screens.contains(&w) || self.names.functions.contains_key(&w) {
            return self.fail(format!("“{w}” is already the name of something else."));
        }
        self.at += 1;
        Ok(w)
    }
    fn end_of_line(&mut self) -> R<()> {
        match self.peek() {
            None => Ok(()),
            Some(Tok::Line) => {
                self.at += 1;
                Ok(())
            }
            Some(Tok::Word(w)) => {
                let t = format!("“{w}” does not fit here. Each command needs its own line.");
                self.fail(t)
            }
            Some(Tok::Op(o)) => {
                let t = format!("“{o}” does not fit here.");
                self.fail(t)
            }
            _ => self.fail("This does not fit here. Each command needs its own line."),
        }
    }
    /// Lines up to `end` or `else`, which stay. At the top: up to the end of the code.
    fn block(&mut self, top: bool) -> R<Vec<Line>> {
        self.depth += 1;
        if self.depth > 40 {
            return self.fail("Too many blocks inside each other.");
        }
        let from = self.line();
        let mut out = vec![];
        loop {
            match self.peek() {
                None if top => break,
                None => return Err(Fault { line: from, text: "“end” is missing for this block.".into() }),
                Some(Tok::Line) => self.at += 1,
                Some(Tok::Word(w)) if w == "end" || w == "else" => {
                    if top {
                        let t = format!("This “{w}” belongs to nothing.");
                        return self.fail(t);
                    }
                    break;
                }
                _ => {
                    let line = self.line();
                    if let Some(what) = self.command(top)? {
                        out.push(Line { line, what });
                    }
                }
            }
        }
        self.depth -= 1;
        Ok(out)
    }
    fn end(&mut self) -> R<()> {
        if !self.word("end") {
            return self.fail("“end” is missing here.");
        }
        self.end_of_line()
    }
    fn looped(&mut self) -> R<Vec<Line>> {
        self.loops += 1;
        self.end_of_line()?;
        let b = self.block(false)?;
        self.loops -= 1;
        self.end()?;
        Ok(b)
    }
    fn command(&mut self, top: bool) -> R<Option<Do>> {
        if self.word("if") {
            let mut arms = vec![];
            let mut rest = vec![];
            loop {
                let c = self.expr()?;
                self.word("then");
                self.end_of_line()?;
                arms.push((c, self.block(false)?));
                if !self.word("else") {
                    break;
                }
                if self.word("if") {
                    continue;
                }
                self.end_of_line()?;
                rest = self.block(false)?;
                break;
            }
            self.end()?;
            return Ok(Some(Do::If(arms, rest)));
        }
        if self.word("repeat") {
            let n = self.expr()?;
            self.word("times");
            return Ok(Some(Do::Repeat(n, self.looped()?)));
        }
        if self.word("while") {
            let c = self.expr()?;
            return Ok(Some(Do::While(c, self.looped()?)));
        }
        if self.word("for") {
            let n = self.name("the variable")?;
            if !self.word("in") {
                return self.fail("“in” is missing here: for x in names");
            }
            let l = self.expr()?;
            return Ok(Some(Do::For(n, l, self.looped()?)));
        }
        if matches!(self.peek(), Some(Tok::Word(w)) if w == "function") {
            if !top || self.functions.is_none() {
                return self.fail("Functions belong into the code “When the app starts”, outside of other blocks.");
            }
            self.at += 1;
            let Some(Tok::Word(name)) = self.peek().cloned() else { return self.fail("The name of the function is missing here.") };
            if !good_name(&name) || self.names.items.contains(&name) || self.names.screens.contains(&name) || self.functions.iter().flatten().any(|f| f.0 == name) {
                return self.fail(format!("“{name}” is already the name of something else."));
            }
            self.at += 1;
            self.need("(")?;
            let mut takes = vec![];
            while !self.op(")") {
                if !takes.is_empty() {
                    self.need(",")?;
                }
                let n = self.name("a value")?;
                if takes.contains(&n) {
                    return self.fail(format!("“{n}” is here twice."));
                }
                takes.push(n);
            }
            self.end_of_line()?;
            self.in_function = true;
            let body = self.block(false)?;
            self.in_function = false;
            self.end()?;
            self.functions.as_mut().unwrap().push((name, Function { takes, body }));
            return Ok(None);
        }
        if self.word("return") {
            if !self.in_function {
                self.at -= 1;
                return self.fail("“return” only works inside a function.");
            }
            let v = if matches!(self.peek(), None | Some(Tok::Line)) { None } else { Some(self.expr()?) };
            self.end_of_line()?;
            return Ok(Some(Do::Return(v)));
        }
        if self.word("stop") {
            if self.loops == 0 {
                self.at -= 1;
                return self.fail("“stop” only works inside repeat, while and for.");
            }
            self.end_of_line()?;
            return Ok(Some(Do::Stop));
        }
        if self.word("local") {
            let n = self.name("the variable")?;
            self.need("=")?;
            let v = self.expr()?;
            self.end_of_line()?;
            return Ok(Some(Do::Local(n, v)));
        }
        let start = self.at;
        let to = self.unary()?;
        for (o, how) in [("=", "="), ("+=", "+"), ("-=", "-"), ("*=", "*"), ("/=", "/")] {
            if self.op(o) {
                self.place(&to, start)?;
                let v = self.expr()?;
                self.end_of_line()?;
                return Ok(Some(Do::Set(to, how, v)));
            }
        }
        if !matches!(to, Expr::Call(..)) {
            // Shows the word that was meant as a command.
            if !matches!(self.peek(), None | Some(Tok::Line) | Some(Tok::Bad(_))) {
                self.end_of_line()?;
            }
            self.at = start;
            return self.fail("This does nothing. Did you mean name = value, or a command like message(\"Hello\")?");
        }
        self.end_of_line()?;
        Ok(Some(Do::Call(to)))
    }
    fn place(&mut self, e: &Expr, start: usize) -> R<()> {
        match e {
            Expr::Var(_) | Expr::Prop(..) => Ok(()),
            Expr::At(l, _) => self.place(l, start),
            Expr::Item(n) => {
                self.at = start;
                self.fail(format!("“{n}” is a thing on a screen. Write what should change, for example {n}.text"))
            }
            _ => {
                self.at = start;
                self.fail("Only a variable or a property can get a value.")
            }
        }
    }
    fn expr(&mut self) -> R<Expr> {
        self.binary(0)
    }
    fn binary(&mut self, level: usize) -> R<Expr> {
        const LEVELS: [&[&str]; 5] = [&["or"], &["and"], &["=", "==", "!=", "<", "<=", ">", ">="], &["+", "-"], &["*", "/", "%"]];
        let Some(ops) = LEVELS.get(level) else { return self.unary() };
        if level == 2 && self.word("not") {
            self.deeper()?;
            let e = self.binary(2)?;
            self.depth -= 1;
            return Ok(Expr::Not(Box::new(e)));
        }
        let mut a = self.binary(level + 1)?;
        let mut n = 0;
        while let Some(o) = ops.iter().find(|o| if level < 2 { self.word(o) } else { self.op(o) }) {
            n += 1;
            if n > 200 {
                return self.fail("This line is too long.");
            }
            let b = self.binary(level + 1)?;
            a = Expr::Op(if *o == "=" { "==" } else { o }, Box::new(a), Box::new(b));
        }
        Ok(a)
    }
    fn deeper(&mut self) -> R<()> {
        self.depth += 1;
        if self.depth > 60 { self.fail("Too many brackets inside each other.") } else { Ok(()) }
    }
    fn unary(&mut self) -> R<Expr> {
        if self.op("-") {
            self.deeper()?;
            let e = self.unary()?;
            self.depth -= 1;
            return Ok(Expr::Minus(Box::new(e)));
        }
        let mut e = self.atom()?;
        let mut n = 0;
        loop {
            n += 1;
            if n > 50 {
                return self.fail("This line is too long.");
            }
            if self.op(".") {
                let Some(Tok::Word(p)) = self.peek().cloned() else { return self.fail("A property is missing after the dot, for example text1.text") };
                if !PROPS.iter().any(|x| x.0 == p) {
                    return self.fail(format!("There is no property “{p}”. These exist: {}.", PROPS.map(|p| p.0).join(", ")));
                }
                self.at += 1;
                e = Expr::Prop(Box::new(e), p);
            } else if self.op("[") {
                self.deeper()?;
                let i = self.expr()?;
                self.depth -= 1;
                self.need("]")?;
                e = Expr::At(Box::new(e), Box::new(i));
            } else {
                return Ok(e);
            }
        }
    }
    fn values(&mut self, close: &str) -> R<Vec<Expr>> {
        self.deeper()?;
        let mut out = vec![];
        self.breaks();
        while !self.op(close) {
            if !out.is_empty() {
                self.need(",")?;
                self.breaks();
            }
            out.push(self.expr()?);
            self.breaks();
            if self.peek().is_none() {
                return self.fail(format!("“{close}” is missing here."));
            }
        }
        self.depth -= 1;
        Ok(out)
    }
    fn atom(&mut self) -> R<Expr> {
        let Some(t) = self.peek().cloned() else { return self.fail("Something is missing at the end.") };
        self.at += 1;
        Ok(match t {
            Tok::Num(n) => Expr::Num(n),
            Tok::Text(t) => Expr::Text(t),
            Tok::Op("(") => {
                self.deeper()?;
                self.breaks();
                let e = self.expr()?;
                self.breaks();
                self.depth -= 1;
                self.need(")")?;
                e
            }
            Tok::Op("[") => Expr::List(self.values("]")?),
            Tok::Word(w) if w == "true" || w == "yes" => Expr::Bool(true),
            Tok::Word(w) if w == "false" || w == "no" => Expr::Bool(false),
            Tok::Word(w) if self.op("(") => {
                let (from, line) = (self.at - 2, self.toks[self.at - 2].1);
                let args = self.values(")")?;
                let (lo, hi, how) = match (command(&w), self.names.functions.get(&w)) {
                    (Some(c), _) => (c.1, c.2, c.3.to_string()),
                    (_, Some(n)) => (*n, *n, format!("{w} with {n}")),
                    _ => {
                        self.at = from;
                        return self.fail(format!("There is no command “{w}”."));
                    }
                };
                if args.len() < lo || args.len() > hi {
                    return Err(Fault { line, text: format!("“{w}” needs {} value{} in brackets, for example {how}.", if lo == hi { lo.to_string() } else { format!("{lo} to {hi}") }, if hi == 1 { "" } else { "s" }) });
                }
                if matches!(w.as_str(), "add" | "remove" | "clear") && !matches!(args[0], Expr::Item(_)) {
                    self.place(&args[0], from)?;
                }
                Expr::Call(w, args)
            }
            Tok::Word(w) if self.names.items.contains(&w) => Expr::Item(w),
            Tok::Word(w) if self.names.screens.contains(&w) => Expr::Text(w),
            Tok::Word(w) if command(&w).is_some() || self.names.functions.contains_key(&w) => {
                self.at -= 1;
                return self.fail(format!("“{w}” needs brackets: {}", command(&w).map_or(format!("{w}()"), |c| c.3.into())));
            }
            Tok::Word(w) if !reserved(&w) => Expr::Var(w),
            Tok::Word(w) => {
                self.at -= 1;
                return self.fail(format!("“{w}” does not fit here."));
            }
            Tok::Line => {
                self.at -= 1;
                return self.fail("Something is missing at the end of this line.");
            }
            Tok::Op(o) => {
                self.at -= 1;
                return self.fail(format!("“{o}” does not fit here."));
            }
            Tok::Bad(_) | Tok::Note => {
                self.at -= 1;
                return self.fail("This does not fit here.");
            }
        })
    }
}

/// Reads one piece of code. Only that of the app may have functions.
pub fn parse(code: &str, names: &Names, app: bool) -> R<(Vec<Line>, Vec<(String, Function)>)> {
    let mut line = 1;
    let mut toks = vec![];
    for (t, _) in cut(code) {
        let end = t == Tok::Line;
        if t != Tok::Note {
            toks.push((t, line));
        }
        line += end as usize;
    }
    let mut p = Parser { toks, at: 0, names, depth: 0, functions: app.then(Vec::new), in_function: false, loops: 0 };
    let b = p.block(true)?;
    Ok((b, p.functions.unwrap_or_default()))
}

/// A project that is ready to run.
#[derive(Clone, Debug, Default)]
pub struct Built {
    pub code: HashMap<Event, Vec<Line>>,
    pub functions: HashMap<String, Function>,
}
impl Built {
    /// Reads all code, or gives the first mistake.
    pub fn new(d: &Document) -> Result<Built, (Event, Fault)> {
        let mut names = Names { items: d.items().map(|i| i.name.clone()).collect(), screens: d.screens.iter().map(|s| s.name.clone()).collect(), ..Default::default() };
        // Functions may be used before their line, so their names come first.
        let t: Vec<Tok> = cut(&d.code).into_iter().map(|t| t.0).collect();
        for (i, w) in t.iter().enumerate() {
            if *w == Tok::Word("function".into())
                && let Some(Tok::Word(n)) = t.get(i + 1)
                && good_name(n)
            {
                let takes = t[i + 2..].iter().take_while(|t| **t != Tok::Op(")") && **t != Tok::Line).filter(|t| matches!(t, Tok::Word(_))).count();
                names.functions.insert(n.clone(), takes);
            }
        }
        let mut b = Built::default();
        for e in d.events() {
            let code = d.code_of(e).map_or("", |c| c.as_str());
            let (lines, functions) = parse(code, &names, e == Event::Start).map_err(|f| (e, f))?;
            if !lines.is_empty() {
                b.code.insert(e, lines);
            }
            b.functions.extend(functions);
        }
        Ok(b)
    }
}

// For exported pages ---------------------------------------------------------

pub fn block_json(b: &[Line]) -> Json {
    b.iter().map(Line::json).collect()
}
impl Line {
    fn json(&self) -> Json {
        let l = self.line;
        match &self.what {
            Do::Set(to, how, v) => json!(["set", l, to.json(), how, v.json()]),
            Do::Local(n, v) => json!(["local", l, n, v.json()]),
            Do::If(arms, rest) => json!(["if", l, arms.iter().map(|(c, b)| json!([c.json(), block_json(b)])).collect::<Json>(), block_json(rest)]),
            Do::Repeat(n, b) => json!(["repeat", l, n.json(), block_json(b)]),
            Do::While(c, b) => json!(["while", l, c.json(), block_json(b)]),
            Do::For(n, e, b) => json!(["for", l, n, e.json(), block_json(b)]),
            Do::Return(v) => json!(["return", l, v.as_ref().map(Expr::json)]),
            Do::Stop => json!(["stop", l]),
            Do::Call(e) => json!(["call", l, e.json()]),
        }
    }
}
impl Expr {
    fn json(&self) -> Json {
        match self {
            Expr::Num(n) => json!(["num", n]),
            Expr::Text(t) => json!(["text", t]),
            Expr::Bool(b) => json!(["bool", b]),
            Expr::Var(n) => json!(["var", n]),
            Expr::Item(n) => json!(["item", n]),
            Expr::Prop(e, p) => json!(["prop", e.json(), p]),
            Expr::At(e, i) => json!(["at", e.json(), i.json()]),
            Expr::List(l) => json!(["list", l.iter().map(Expr::json).collect::<Json>()]),
            Expr::Call(n, a) => json!(["call", n, a.iter().map(Expr::json).collect::<Json>()]),
            Expr::Op(o, a, b) => json!(["op", o, a.json(), b.json()]),
            Expr::Minus(a) => json!(["minus", a.json()]),
            Expr::Not(a) => json!(["not", a.json()]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wrong(code: &str) -> (usize, String) {
        let names = Names { items: ["text1".to_string(), "list1".into()].into(), screens: ["Start".to_string()].into(), functions: [("twice".to_string(), 1)].into() };
        let f = parse(code, &names, true).map(|b| b.0).unwrap_err();
        (f.line, f.text)
    }
    #[test]
    fn mistakes_are_found_in_the_right_line() {
        for (code, line, says) in [
            ("x = 1\nif x > 0\nx = 2", 3, "end"),
            ("end", 1, "belongs to nothing"),
            ("x = \"abc\ny = 2", 1, "no \""),
            ("x = 1 +\ny = 2", 1, "missing at the end"),
            ("\nmesage(\"a\")", 2, "no command “mesage”"),
            ("message()", 1, "needs 1 value"),
            ("text1 = 5", 1, "text1.text"),
            ("text1.colour = 5", 1, "no property “colour”"),
            ("x = 1 y = 2", 1, "own line"),
            ("5 + 3", 1, "does not fit"),
            ("x", 1, "does nothing"),
            ("message \"Hi\"", 1, "needs brackets"),
            ("return 5", 1, "inside a function"),
            ("stop", 1, "inside repeat"),
            ("if true\nfunction a()\nend\nend", 2, "outside"),
            ("x = (1 + 2", 1, "“)” is missing"),
            ("x = @", 1, "“@”"),
            ("for if in list1.items\nend", 1, "word of the language"),
            ("add(5, 6)", 1, "Only a variable"),
            ("twice(1, 2)", 1, "needs 1 value"),
        ] {
            let (l, t) = wrong(code);
            assert!(l == line && t.contains(says), "{code:?}: {l}: {t}");
        }
        let deep = format!("x = {}1{}", "(".repeat(5000), ")".repeat(5000));
        assert!(wrong(&deep).1.contains("Too many"));
        assert!(wrong(&format!("x = {}1", "-".repeat(5000))).1.contains("Too many"));
    }
    #[test]
    fn any_letters_can_be_cut() {
        for c in ["", "\"", "\"\\", "\"a\\\n", "é = “ü” ≠ 1.5.2 ..5 #x\n//", "a\r\nb", "1.", ".", "\u{1F600}"] {
            let t = cut(c);
            assert!(t.windows(2).all(|w| w[0].1.end <= w[1].1.start) && t.iter().all(|t| c.get(t.1.clone()).is_some()), "{c:?}");
        }
        for (_, all) in COMMANDS {
            for c in all.iter() {
                assert!(c.3.starts_with(&format!("{}(", c.0)));
            }
        }
    }
}
