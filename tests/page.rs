//! Exported pages must do the same as the program: runs code in both and compares everything.
//! Needs Node.js; without it, only says so.

use hexamaker::export;
use hexamaker::lang::Built;
use hexamaker::model::*;
use hexamaker::run::{Machine, V, Wish};
use serde_json::{Value as Json, json};
use std::io::Write;
use std::process::{Command, Stdio};

fn doc(code: &str) -> Document {
    let mut d = Document::default();
    for (k, n) in [(Kind::Text, "t"), (Kind::Field, "f"), (Kind::Check, "c"), (Kind::Slider, "s"), (Kind::Choice, "ch"), (Kind::List, "li"), (Kind::Box, "a"), (Kind::Box, "b")] {
        d.add(0, Item { name: n.into(), ..Item::new(k) });
    }
    d.add_screen("Two");
    d.screens[1].code[0] = "seen = \"two\"".into();
    d.code = code.into();
    d
}
fn look(m: &Machine) -> Json {
    let mut vars: Vec<(String, String)> = m.vars.iter().map(|(k, v)| (k.clone(), if matches!(v, V::Nothing) { "nothing".into() } else { v.text() })).collect();
    vars.sort();
    let items: Vec<Json> = m.doc.items().map(|i| json!([i.name, V::Num(i.x).text(), V::Num(i.y).text(), V::Num(i.w).text(), i.text, i.items, i.chosen, i.on, V::Num(i.value).text(), i.visible, i.color.map(hex), i.fill.map(hex)])).collect();
    let heard: Vec<Json> = m.wishes.iter().filter_map(|w| if let Wish::Sound(t) = w { Some(t.iter().map(|t| [t.0, t.1, t.2, t.3, t.4 as f64].map(|x| V::Num(x).text())).collect()) } else { None }).collect();
    json!([vars, items, m.screen, heard, m.messages, m.fault.as_ref().map(|(e, f)| json!([m.doc.when(*e), f.line, f.text]))])
}
const RUN: &str = r#"
const fs = require("fs"), all = JSON.parse(fs.readFileSync(0, "utf8"));
const html = fs.readFileSync(process.argv[1], "utf8"), from = html.lastIndexOf("<script>") + 8;
const Machine = new Function(html.slice(from, html.indexOf("</script>", from)) + "; return Machine")();
process.stdout.write(JSON.stringify(all.map(([app, events]) => {
  const heard = [];
  const m = Machine(app, {}, { keep() {}, open() {}, copy() {}, play(t) { heard.push(t.map((x) => x.map(m.text))) } });
  m.start();
  for (const [s, i, n, set] of events) {
    if (s < 0) { m.messages.length = 0; m.advance(i); continue }
    const it = app.screens[s].items[i];
    Object.assign(it, set);
    m.event(it.code[n], it.when[n]);
  }
  const vars = [...m.vars].map(([k, v]) => [k, v === null ? "nothing" : m.text(v)]).sort((a, b) => a[0] < b[0] ? -1 : 1);
  const items = app.screens.flatMap((s) => s.items).map((i) => [i.name, m.text(i.x), m.text(i.y), m.text(i.w), i.text, i.items, i.chosen, i.on, m.text(i.value), i.visible, i.color, i.fill]);
  const f = m.fault;
  return [vars, items, m.screen, heard, m.messages, f && [f.where, f.line, f.text]];
})))"#;

/// Screen, thing, which code, and what a person has set. A negative screen lets time go on.
type Step = (i32, f64, usize, Json);
fn both(all: Vec<(String, Document, Vec<Step>)>) {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let page = dir.join("page.html");
    std::fs::write(&page, export::page(&all[0].1, &Built::new(&all[0].1).unwrap())).unwrap();
    let mut here = vec![];
    let mut there = vec![];
    for (name, d, steps) in &all {
        let b = Built::new(d).unwrap_or_else(|(e, f)| panic!("{name}, {}: {f:?}", d.when(e)));
        there.push(json!([export::tree(d, &b), steps]));
        let mut m = Machine::new(d, b, Default::default());
        for (s, i, n, set) in steps {
            if *s < 0 {
                m.messages.clear();
                m.advance(*i);
                continue;
            }
            let it = &mut m.doc.screens[*s as usize].items[*i as usize];
            for (k, v) in set.as_object().unwrap() {
                match k.as_str() {
                    "text" => it.text = v.as_str().unwrap().into(),
                    "chosen" => it.chosen = v.as_u64().unwrap() as usize,
                    "value" => it.value = v.as_f64().unwrap(),
                    _ => it.on = v.as_bool().unwrap(),
                }
            }
            let id = it.id;
            m.event(Event::Item(id, *n));
        }
        here.push(look(&m));
    }
    let Ok(mut c) = Command::new("node").args(["-e", RUN]).arg(&page).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn() else {
        println!("Node.js is missing, so pages were not compared");
        return;
    };
    c.stdin.take().unwrap().write_all(serde_json::to_string(&there).unwrap().as_bytes()).unwrap();
    let out = c.wait_with_output().unwrap();
    assert!(out.status.success());
    let got: Vec<Json> = serde_json::from_slice(&out.stdout).unwrap();
    let mut wrong = vec![];
    for ((name, ..), (a, b)) in all.iter().zip(here.iter().zip(&got)) {
        if a != b {
            wrong.push(format!("{name}\n   program {a}\n   page    {b}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
fn var(code: &str, name: &str) -> String {
    let d = doc(code);
    let m = Machine::new(&d, Built::new(&d).unwrap(), Default::default());
    assert_eq!(m.fault, None, "{code}");
    m.vars[name].text()
}

const CODE: &[&str] = &[
    "v1 = add_days(\"2028-02-28\", 1) + add_days(\"2028-02-28\", 2) + add_days(\"2027-01-01\", -1.5) + add_days(\"1970-01-02\", -1)\nv2 = days_between(\"2026-12-31\", \"2027-03-01\") + \" \" + days_between(\"1970-01-01\", \"0001-01-01\")\nv3 = weekday_of(\"2026-12-31\") + weekday_of(\"2027-01-03\") + weekday_of(\"1969-12-29\") * 10\nv4 = days_between(date(), add_days(date(), 40))",
    "v1 = add_days(\"2026-02-30\", 1)",
    "v1 = weekday_of(\"0000-05-05\")",
    "v1 = days_between(\"31.12.2026\", 5)",
    "v1 = add_days(\"9999-12-31\", 1)",
    "v1 = add_days(\"0001-01-01\", -1)",
    "v1 = add_days(\"2026-01-01\", 99999999999)",
    "x = 0.1 + 0.2\ny = 1 / 3\nz = 2 / 3 * -1\nw = 100000\ne = 123456.789012345\nf_ = 1234567890123.9\nbig = power(10, 30)\nsmall = -0.00000000001",
    "x = round(2.5) + \" \" + round(-2.5) + \" \" + round(1.005, 2) + \" \" + round(3.14159, 3)\ny = floor(-1.5) + ceil(-1.5)",
    "x = 7 % 3\ny = -7 % 3\nz = 7.5 % 2\nq = -(2 + 3) * 4 - 6 / 4",
    "x = \"5\" * 2\ny = \"5\" + 2\nz = \"3,5\" * 2\nq = 5 + number(\" 2.5 \")",
    "x = \"5\" == 5\ny = \"a\" = \"b\"\nz = \"10\" > \"9\"\nq = \"abc\" < \"abd\" and \"Z\" < \"a\"\nr = [1, \"2\"] == [1, 2]\ns_ = not 1 == 2",
    "x = 0\nrepeat 5 times\n  x += 2\n  if x > 6 then\n    stop\n  end\nend\ny = 0\nwhile y < 10\n  y += 3\nend",
    "function fact(n)\n  if n <= 1\n    return 1\n  end\n  return n * fact(n - 1)\nend\nx = fact(10)",
    "function f1()\n  local x = 5\n  y = x + 1\nend\nx = 1\nf1()\nz = f1()",
    "l = [3, 1, 2]\nadd(l, 10)\nl[1] = 9\nremove(l, 2)\nx = l\ny = sort(l)\nz = reverse(sort([\"b\", \"a\", \"é\", \"C\"]))\nq = l[3] + length(l)\nclear(l)\nn = length(l)",
    "g = [[1, 2], [3, 4]]\ng[2][1] = 7\nx = g[2]\ny = g\nh = g\nh[1] = 0\nz = g[1]",
    "x = part(\"Hello wörld\", 7, 9)\ny = part(\"abc\", 0, 99) + part(\"abc\", 3, 1) + part(\"abc\", 9, 12)\nz = upper(\"straße\") + lower(\"ÄB\")\nq = length(\"a😀b\")\nr = \"a😀b\"[2]\ns_ = find(\"a😀b\", \"b\")\nk_ = replace(\"a.b.c\", \".\", \"-\")\nm = split(\"a,b,,c\", \",\")\nn = join(m, \"|\") + length(split(\"abc\", \"\"))",
    "x = contains(\"abc\", \"bc\")\ny = contains([1, 2], \"2\")\nz = find([\"a\", \"b\"], \"b\") + find([1], 5)\nw = trim(\"  a b \") + \"!\"",
    "t.text = 12.50\nt.x = \"30\"\nt.color = \"red\"\nt.fill = \"#0f8\"\nf.text = [1, \"a\", true]\nc.on = true\ns.value = 500\nch.chosen = 2\nx = ch.text\nch.text = \"Three\"\ny = ch.chosen\nli.items = range(5, 8)\nli.chosen = 9\nz = li.chosen\nhide(a)\nq = a.visible\nw = t.color + t.fill + f.fill",
    "add(li, \"new\")\nli.chosen = 4\nremove(li, 1)\nx = li.chosen\ny = li.text\nli.items[1] = \"first\"\nclear(ch)\nz = ch.text + ch.chosen",
    "a.x = 0\na.y = 0\nb.x = 100\nb.y = 10\nx = touching(a, b)\nb.x = 120\ny = touching(a, b)\nz = touching(a, a)\nfor i in [a, b]\n  i.y = i.y + 5\nend",
    "go(Two)\nx = 1",
    "go(\"Nowhere\")",
    "message(\"one\")\nmessage(2)\nx = load(\"k\", 7)\nsave(\"k\", [1, \"b\", true, t])\ny = load(\"k\")\nz = load(\"none\")",
    "x = min(3, 1, 2) + max([4, \"9\", 5])\ny = abs(-3) + sqrt(16) + power(2, 0.5)\nz = sin(90) + cos(60)\nq = random(3, 3) + length(shuffle(range(1, 9))) + pick([5])",
    "x = 1\ny = x / 0",
    "x = q",
    "x = \"\" * 2",
    "x = [1, 2][3]",
    "x = [][1]",
    "x = 5\n\nif x\nend",
    "while true\nend",
    "function f1()\n  f1()\nend\nf1()",
    "x = \"ab\"\nrepeat 100\n  x = x + x\nend",
    "l = [1]\nrepeat 100\n  l = l + l\nend",
    "t.items = [1]",
    "x = 5\nx.text = 3",
    "t.color = \"rad\"",
    "add(t, 5)",
    "for x in 5\nend",
    "show(5)",
    "x = sqrt(-1)",
    "x = random(5, 1)",
    "sound(\"coin\")\ntone(\"F#3\", 0.25)\ntone(\"bb5\", 99)\ntone(\"440\", 0)\ntone(5, \"1\")\nsound(\"win\")",
    "sound(\"bang\")",
    "tone(\"H4\", 1)",
    "tone(\"A44\", 1)",
    "open(\"javascript:alert(1)\")",
    "x = \"</script><b>\" + \"\\n\\\"\"",
    "x = 9.999999999999\ny = 99999.999999\nz = 1.15 + 2.3\nq = 1000000 * 1.1\nr = power(2, 0 - 11)",
];

#[test]
fn the_same_in_both() {
    both(CODE.iter().map(|c| (c.to_string(), doc(c), vec![])).collect());
}
#[test]
fn samples_do_the_same() {
    let s = |s: i32, i: usize, n: usize, set: Json| (s, i as f64, n, set);
    let samples = |name: &str| hexamaker::samples::ALL.iter().find(|x| x.0 == name).unwrap().1();
    let press = |k: &[usize]| k.iter().map(|i| s(0, *i, 0, json!({}))).collect::<Vec<_>>();
    // 1 2 . 5 × 4 = then + 1 =
    let sums = press(&[13, 14, 18, 10, 3, 9, 16, 8, 13, 16]);
    let zero = press(&[13, 2, 17, 16]);
    let todo = vec![s(0, 1, 1, json!({ "text": " Milk " })), s(0, 1, 0, json!({ "text": "Bread" })), s(0, 2, 0, json!({})), s(0, 5, 0, json!({})), s(0, 5, 0, json!({ })), s(0, 3, 0, json!({ "chosen": 1 })), s(0, 5, 0, json!({}))];
    let convert = vec![s(0, 1, 0, json!({ "chosen": 3 })), s(0, 2, 0, json!({ "value": 36.6 })), s(0, 4, 0, json!({ "on": true }))];
    both(vec![("Calculator".into(), samples("Calculator"), sums), ("Calculator, by 0".into(), samples("Calculator"), zero), ("To-do list".into(), samples("To-do list"), todo), ("Converter".into(), samples("Converter"), convert),
        ("Shopping list".into(), samples("Shopping list"), vec![s(0, 1, 1, json!({ "text": "Milk" })), s(0, 1, 1, json!({ "text": " Bread" })), s(0, 3, 0, json!({ "chosen": 2 })), s(0, 5, 0, json!({})), s(0, 3, 0, json!({ "chosen": 1 })), s(0, 3, 0, json!({ "chosen": 1 }))]),
        ("Timer".into(), samples("Timer"), vec![s(0, 1, 0, json!({ "value": 12 })), s(0, 4, 0, json!({}))]),
        ("Diary".into(), samples("Diary"), vec![s(0, 2, 0, json!({ "text": "Nice" })), s(0, 3, 0, json!({})), s(0, 5, 0, json!({})), s(0, 5, 0, json!({})), s(0, 3, 0, json!({}))])]);
}
#[test]
fn time_goes_on_the_same() {
    let mut d = doc("n = 0");
    (d.screens[0].code[1], d.screens[0].every) = ("n += 1\nif n == 4\n  x = 1 / 0\nend".into(), 0.5);
    let t = |x: f64| (-1, x, 0, json!({}));
    let mut e = d.clone();
    e.screens[0].code[1] = "n += 1\nmessage(n)\nif n == 3\n  go(Two)\nend".into();
    both(vec![("until a mistake".into(), d, vec![t(0.4), t(1.2), t(9.0), t(9.0)]), ("with messages".into(), e, vec![t(0.4), t(1.2), t(1.2), t(9.0)])]);
}
#[test]
fn results_are_right() {
    for (code, x) in [
        ("x = 0.1 + 0.2", "0.3"),
        ("x = 2 + 3 * 4 - 1", "13"),
        ("x = \"Total: \" + 1.50", "Total: 1.5"),
        ("x = \"2\" * 3 + 1", "7"),
        ("function f1(n)\n if n < 2\n return n\n end\n return f1(n - 1) + f1(n - 2)\nend\nx = f1(15)", "610"),
        ("x = \"\"\nfor w in split(\"a b c\", \" \")\n x = w + x\nend", "cba"),
        ("x = round(2.345, 2)", "2.35"),
        ("x = [1, 2] + [3]", "1, 2, 3"),
    ] {
        assert_eq!(var(code, "x"), x, "{code}");
    }
    let mut d = doc("x = 1");
    d.name = "</title><script>alert(1)</script>@APP@".into();
    d.item_mut(2).unwrap().text = "</script><script>alert(2)</script>".into();
    let p = export::page(&d, &Built::new(&d).unwrap());
    assert!(!p.contains("<script>alert") && p.matches("</script>").count() == 2);
}
