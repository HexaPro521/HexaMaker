//! Finished apps to look into and to change.

use crate::model::*;

pub const ALL: [(&str, fn() -> Document); 8] = [("To-do list", todo), ("Calculator", calculator), ("Quiz", quiz), ("Catch the stars", catch), ("Converter", converter),
    ("Shopping list", shopping), ("Timer", timer), ("Diary", diary)];

struct Make(Document);
impl Make {
    fn new(name: &str, accent: Rgb, dark: bool) -> Make {
        Make(Document { name: name.into(), accent, dark, ..Default::default() })
    }
    /// Adds a thing to the last screen.
    fn put(&mut self, kind: Kind, name: &str, at: [f64; 4], f: impl FnOnce(&mut Item)) -> &mut Self {
        let mut i = Item { name: name.into(), x: at[0], y: at[1], w: at[2], h: at[3], ..Item::new(kind) };
        f(&mut i);
        let last = self.0.screens.len() - 1;
        self.0.add(last, i);
        self
    }
    fn screen(&mut self, name: &str) -> &mut Self {
        self.0.add_screen(name);
        self
    }
    fn last(&mut self) -> &mut Screen {
        self.0.screens.last_mut().unwrap()
    }
}
fn title(t: &str) -> impl FnOnce(&mut Item) + '_ {
    move |i| (i.text, i.size, i.bold) = (t.into(), 28.0, true)
}
fn button(t: &str, code: &str) -> impl FnOnce(&mut Item) {
    let (t, c) = (t.to_string(), code.to_string());
    move |i| (i.text, i.code[0]) = (t, c)
}

fn todo() -> Document {
    let mut m = Make::new("To-do list", [0x0D, 0x94, 0x88], false);
    m.put(Kind::Text, "heading", [24.0, 24.0, 342.0, 44.0], title("To do"))
        .put(Kind::Field, "entry", [24.0, 84.0, 252.0, 44.0], |i| {
            i.hint = "What has to be done?".into();
            i.code[1] = "addEntry()".into();
        })
        .put(Kind::Button, "addButton", [286.0, 84.0, 80.0, 44.0], button("Add", "addEntry()"))
        .put(Kind::List, "tasks", [24.0, 144.0, 342.0, 440.0], |i| i.items = vec![])
        .put(Kind::Text, "count", [24.0, 604.0, 180.0, 44.0], |i| i.text = String::new())
        .put(
            Kind::Button,
            "doneButton",
            [226.0, 604.0, 140.0, 44.0],
            button("Done", "if tasks.chosen == 0\n  message(\"Choose a line first.\")\nelse\n  remove(tasks, tasks.chosen)\n  tasks.chosen = 0\n  changed()\nend"),
        );
    m.0.code = "// The list is kept, also when the app is closed.\ntasks.items = load(\"tasks\", [])\nchanged()\n\nfunction addEntry()\n  if trim(entry.text) != \"\"\n    add(tasks, trim(entry.text))\n    entry.text = \"\"\n    changed()\n  end\nend\n\nfunction changed()\n  save(\"tasks\", tasks.items)\n  count.text = length(tasks.items) + \" to do\"\nend\n".into();
    m.0
}

fn calculator() -> Document {
    let mut m = Make::new("Calculator", [0xF9, 0x73, 0x16], true);
    m.put(Kind::Text, "display", [24.0, 40.0, 342.0, 90.0], |i| (i.text, i.size, i.align) = ("0".into(), 52.0, 2));
    let keys = ["C", "÷", "×", "-", "7", "8", "9", "+", "4", "5", "6", "%", "1", "2", "3", "=", "0", "."];
    for (n, k) in keys.iter().enumerate() {
        let (col, row) = (n % 4, n / 4);
        let digit = k.chars().all(|c| c.is_ascii_digit() || c == '.');
        let w = if *k == "0" { 168.0 } else { 78.0 };
        let x = if *k == "." { 200.0 } else { 24.0 + col as f64 * 88.0 };
        let code = match *k {
            "C" => "clearAll()".to_string(),
            "=" => "calculate()\nsign = \"\"".into(),
            k if digit => format!("press(\"{k}\")"),
            k => format!("choose(\"{k}\")"),
        };
        m.put(Kind::Button, &format!("key{}", n + 1), [x, 160.0 + row as f64 * 100.0, w, 88.0], |i| {
            (i.text, i.size, i.round) = (k.to_string(), 28.0, 18.0);
            i.code[0] = code;
            if digit {
                i.fill = Some([0x38, 0x38, 0x3E]);
            }
        });
    }
    m.0.code = "clearAll()\n\nfunction clearAll()\n  display.text = \"0\"\n  first = 0\n  sign = \"\"\n  fresh = true\nend\n\nfunction press(digit)\n  if fresh\n    display.text = \"0\"\n    fresh = false\n  end\n  if digit == \".\" and contains(display.text, \".\")\n    return\n  end\n  if display.text == \"0\" and digit != \".\"\n    display.text = digit\n  else if length(display.text) < 12\n    display.text = display.text + digit\n  end\nend\n\nfunction choose(newSign)\n  calculate()\n  sign = newSign\nend\n\nfunction calculate()\n  second = number(display.text)\n  if fresh and sign != \"\"\n    return\n  end\n  if sign == \"+\"\n    first = first + second\n  else if sign == \"-\"\n    first = first - second\n  else if sign == \"×\"\n    first = first * second\n  else if (sign == \"÷\" or sign == \"%\") and second == 0\n    clearAll()\n    message(\"Nothing can be divided by 0.\")\n    return\n  else if sign == \"÷\"\n    first = first / second\n  else if sign == \"%\"\n    first = first % second\n  else\n    first = second\n  end\n  display.text = first\n  fresh = true\nend\n".into();
    // A digit is text here, so that a point can be typed after a 0.
    m.0
}

fn quiz() -> Document {
    let mut m = Make::new("Quiz", [0x93, 0x33, 0xEA], false);
    m.put(Kind::Text, "quizTitle", [24.0, 180.0, 342.0, 60.0], |i| (i.text, i.size, i.bold, i.align) = ("Capital cities".into(), 34.0, true, 1))
        .put(Kind::Text, "bestText", [24.0, 250.0, 342.0, 40.0], |i| (i.text, i.align) = (String::new(), 1))
        .put(Kind::Button, "startButton", [95.0, 330.0, 200.0, 56.0], button("Start", "points = 0\nround_ = 0\ngo(Question)"));
    m.last().code[0] = "bestText.text = \"Best so far: \" + load(\"best\", 0) + \" of \" + length(questions)".into();
    m.screen("Question");
    m.put(Kind::Text, "progress", [24.0, 24.0, 342.0, 32.0], |i| i.text = String::new())
        .put(Kind::Text, "question", [24.0, 80.0, 342.0, 140.0], |i| (i.text, i.size, i.bold) = (String::new(), 26.0, true));
    for n in 0..3 {
        m.put(Kind::Button, &format!("answer{}", n + 1), [24.0, 250.0 + n as f64 * 76.0, 342.0, 60.0], button("", &format!("check(answer{}.text)", n + 1)));
    }
    m.put(Kind::Text, "result", [24.0, 500.0, 342.0, 60.0], |i| (i.text, i.align, i.size) = (String::new(), 1, 20.0));
    m.last().code[0] = "nextQuestion()".into();
    m.0.code = "// Question, right answer, two wrong ones. Add your own!\nquestions = [\n  [\"What is the capital of France?\", \"Paris\", \"Lyon\", \"Nice\"],\n  [\"What is the capital of Canada?\", \"Ottawa\", \"Toronto\", \"Montreal\"],\n  [\"What is the capital of Australia?\", \"Canberra\", \"Sydney\", \"Melbourne\"],\n  [\"What is the capital of Japan?\", \"Tokyo\", \"Osaka\", \"Kyoto\"],\n  [\"What is the capital of Brazil?\", \"Brasília\", \"Rio de Janeiro\", \"São Paulo\"]\n]\npoints = 0\nround_ = 0\n\nfunction nextQuestion()\n  round_ += 1\n  if round_ > length(questions)\n    if points > load(\"best\", 0)\n      save(\"best\", points)\n    end\n    message(\"You have \" + points + \" of \" + length(questions) + \" points.\")\n    go(Start)\n    return\n  end\n  now = questions[round_]\n  progress.text = \"Question \" + round_ + \" of \" + length(questions)\n  question.text = now[1]\n  mixed = shuffle([now[2], now[3], now[4]])\n  answer1.text = mixed[1]\n  answer2.text = mixed[2]\n  answer3.text = mixed[3]\nend\n\nfunction check(answer)\n  if answer == now[2]\n    sound(\"right\")\n    points += 1\n    result.color = \"green\"\n    result.text = \"Right!\"\n  else\n    sound(\"wrong\")\n    result.color = \"red\"\n    result.text = \"No, it is \" + now[2] + \".\"\n  end\n  nextQuestion()\nend\n".into();
    m.0
}

fn catch() -> Document {
    let mut m = Make::new("Catch the stars", [0xFA, 0xCC, 0x15], true);
    let dark = Some([0x14, 0x18, 0x3A]);
    m.last().color = dark;
    m.put(Kind::Text, "gameTitle", [24.0, 200.0, 342.0, 60.0], |i| (i.text, i.size, i.bold, i.align) = ("Catch the stars".into(), 34.0, true, 1))
        .put(Kind::Text, "record", [24.0, 262.0, 342.0, 40.0], |i| (i.text, i.align) = (String::new(), 1))
        .put(Kind::Button, "playButton", [95.0, 330.0, 200.0, 56.0], button("Play", "go(Game)"));
    m.last().code[0] = "record.text = \"Record: \" + load(\"record\", 0)".into();
    m.screen("Game");
    (m.last().color, m.last().every) = (dark, 0.03);
    m.put(Kind::Text, "score", [24.0, 16.0, 200.0, 40.0], |i| (i.text, i.size, i.bold) = ("0".into(), 26.0, true))
        .put(Kind::Text, "lives", [226.0, 16.0, 140.0, 40.0], |i| (i.text, i.size, i.align) = (String::new(), 20.0, 2))
        .put(Kind::Box, "star", [180.0, 60.0, 26.0, 26.0], |i| (i.round, i.fill) = (13.0, Some([0xFA, 0xCC, 0x15])))
        .put(Kind::Box, "basket", [150.0, 560.0, 90.0, 22.0], |i| (i.round, i.fill) = (8.0, Some([0x22, 0xB8, 0xE0])))
        .put(Kind::Button, "leftButton", [24.0, 610.0, 165.0, 70.0], |i| (i.text, i.size, i.fill) = ("◀".into(), 26.0, Some([0x2B, 0x31, 0x5E])))
        .put(Kind::Button, "rightButton", [201.0, 610.0, 165.0, 70.0], |i| (i.text, i.size, i.fill) = ("▶".into(), 26.0, Some([0x2B, 0x31, 0x5E])));
    m.last().code = [
        "points = 0\nleft = 3\nspeed = 5\nnewStar()".into(),
        "if key(\"left\") or pressed(leftButton)\n  basket.x = max(0, basket.x - 9)\nend\nif key(\"right\") or pressed(rightButton)\n  basket.x = min(300, basket.x + 9)\nend\nstar.y += speed\nif touching(star, basket)\n  sound(\"coin\")\n  points += 1\n  speed += 0.3\n  newStar()\nelse if star.y > 600\n  sound(\"hit\")\n  left -= 1\n  newStar()\nend\nif left == 0\n  sound(\"lose\")\n  save(\"record\", max(points, load(\"record\", 0)))\n  message(\"You caught \" + points + \" stars.\")\n  go(Start)\nend".into(),
    ];
    m.0.code = "// Runs for each new star.\nfunction newStar()\n  star.x = random(0, 364)\n  star.y = 50\n  score.text = points\n  lives.text = \"Lives: \" + left\nend\n".into();
    m.0
}

fn converter() -> Document {
    let mut m = Make::new("Converter", [0x25, 0x63, 0xEB], false);
    m.put(Kind::Text, "heading", [24.0, 24.0, 342.0, 44.0], title("Converter"))
        .put(Kind::Choice, "kind", [24.0, 90.0, 342.0, 46.0], |i| {
            i.items = ["Kilometres to miles", "Kilograms to pounds", "Celsius to Fahrenheit"].map(String::from).to_vec();
            i.code[0] = "show_()".into();
        })
        .put(Kind::Slider, "amount", [24.0, 160.0, 342.0, 40.0], |i| (i.value, i.code[0]) = (20.0, "show_()".into()))
        .put(Kind::Text, "answer", [24.0, 230.0, 342.0, 90.0], |i| (i.text, i.size, i.bold, i.align) = (String::new(), 26.0, true, 1))
        .put(Kind::Check, "exact", [24.0, 340.0, 200.0, 36.0], |i| (i.text, i.code[0]) = ("More digits".into(), "show_()".into()));
    m.0.code = "show_()\n\nfunction show_()\n  a = amount.value\n  if kind.chosen == 1\n    write(a, \"km\", a * 0.621371, \"mi\")\n  else if kind.chosen == 2\n    write(a, \"kg\", a * 2.204623, \"lb\")\n  else\n    write(a, \"°C\", a * 1.8 + 32, \"°F\")\n  end\nend\n\nfunction write(a, unit, b, other)\n  digits = 1\n  if exact.on\n    digits = 5\n  end\n  answer.text = a + \" \" + unit + \" = \" + round(b, digits) + \" \" + other\nend\n".into();
    m.0
}

fn shopping() -> Document {
    let mut m = Make::new("Shopping list", [0x16, 0xA3, 0x4A], false);
    m.put(Kind::Text, "heading", [24.0, 24.0, 342.0, 44.0], title("Shopping"))
        .put(Kind::Field, "entry", [24.0, 84.0, 252.0, 44.0], |i| {
            i.hint = "What do you need?".into();
            i.code[1] = "put()".into();
        })
        .put(Kind::Button, "addButton", [286.0, 84.0, 80.0, 44.0], button("Add", "put()"))
        .put(Kind::List, "things", [24.0, 144.0, 342.0, 440.0], |i| (i.items, i.code[0]) = (vec![], "tick(things.chosen)".into()))
        .put(Kind::Text, "count", [24.0, 604.0, 160.0, 44.0], |i| i.text = String::new())
        .put(Kind::Button, "tidyButton", [196.0, 604.0, 170.0, 44.0], button("Remove bought", "tidy()"));
    m.0.code = r#"// Press a line when it is in the basket.
things.items = load("things", [])
changed()

function put()
  if trim(entry.text) != ""
    add(things, trim(entry.text))
    entry.text = ""
    changed()
  end
end

function tick(number_)
  if number_ == 0
    return
  end
  all = things.items
  if part(all[number_], 1, 1) == "✓"
    all[number_] = part(all[number_], 3, 999)
  else
    all[number_] = "✓ " + all[number_]
    sound("click")
  end
  things.items = all
  things.chosen = 0
  changed()
end

function tidy()
  rest = []
  for one in things.items
    if part(one, 1, 1) != "✓"
      add(rest, one)
    end
  end
  things.items = rest
  changed()
end

function changed()
  open_ = 0
  for one in things.items
    if part(one, 1, 1) != "✓"
      open_ += 1
    end
  end
  count.text = open_ + " to buy"
  save("things", things.items)
end
"#.into();
    m.0
}

fn timer() -> Document {
    let mut m = Make::new("Timer", [0xDC, 0x26, 0x26], true);
    m.put(Kind::Text, "display", [24.0, 130.0, 342.0, 130.0], |i| (i.text, i.size, i.bold, i.align) = ("5:00".into(), 84.0, true, 1))
        .put(Kind::Slider, "minutes", [24.0, 290.0, 342.0, 40.0], |i| (i.min, i.max, i.value, i.code[0]) = (1.0, 60.0, 5.0, "reset()".into()))
        .put(Kind::Text, "help", [24.0, 330.0, 342.0, 36.0], |i| (i.text, i.align) = ("Choose the minutes".into(), 1))
        .put(Kind::Button, "startButton", [24.0, 420.0, 166.0, 64.0], |i| (i.text, i.size, i.code[0]) = ("Start".into(), 22.0, "startOrStop()".into()))
        .put(Kind::Button, "againButton", [200.0, 420.0, 166.0, 64.0], |i| (i.text, i.size, i.fill, i.code[0]) = ("Reset".into(), 22.0, Some([0x38, 0x38, 0x3E]), "reset()".into()));
    m.last().every = 0.2;
    m.last().code[1] = "if running\n  rest = max(0, till - clock())\n  write()\n  if rest == 0\n    reset()\n    sound(\"win\")\n    message(\"Time is up!\")\n  end\nend".into();
    m.0.code = r#"// Runs by the clock, so it stays right when the app was busy.
till = 0
reset()

function reset()
  running = false
  rest = floor(minutes.value) * 60
  startButton.text = "Start"
  write()
end

function startOrStop()
  running = not running
  if running
    till = clock() + rest
    startButton.text = "Pause"
  else
    startButton.text = "Go on"
  end
end

function write()
  all = ceil(rest)
  seconds = all % 60
  if seconds < 10
    seconds = "0" + seconds
  end
  display.text = floor(all / 60) + ":" + seconds
end
"#.into();
    m.0
}

fn diary() -> Document {
    let mut m = Make::new("Diary", [0x7C, 0x3A, 0xED], false);
    m.put(Kind::Text, "dayName", [24.0, 20.0, 342.0, 44.0], title("Monday"))
        .put(Kind::Text, "dayText", [24.0, 62.0, 342.0, 34.0], |i| i.text = String::new())
        .put(Kind::Area, "entry", [24.0, 110.0, 342.0, 470.0], |i| (i.hint, i.code[0]) = ("How was your day?".into(), "save(\"day \" + day, entry.text)".into()))
        .put(Kind::Button, "backButton", [24.0, 604.0, 104.0, 48.0], button("Before", "turn(-1)"))
        .put(Kind::Button, "todayButton", [143.0, 604.0, 104.0, 48.0], button("Today", "day = date()\nturn(0)"))
        .put(Kind::Button, "nextButton", [262.0, 604.0, 104.0, 48.0], button("After", "turn(1)"));
    m.0.code = r#"// Every day has its own text, kept on this device only.
names = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
day = date()
turn(0)

function turn(by)
  day = add_days(day, by)
  dayName.text = names[weekday_of(day)]
  away = days_between(date(), day)
  if away == 0
    dayText.text = day + ", today"
  else if away < 0
    dayText.text = day + ", " + abs(away) + " days ago"
  else
    dayText.text = day + ", in " + away + " days"
  end
  entry.text = load("day " + day, "")
end
"#.into();
    m.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Built;
    #[test]
    fn all_can_be_read() {
        for (name, make) in ALL {
            let mut d = make();
            assert_eq!(d.check(), Ok(()), "{name}");
            if let Err((e, f)) = Built::new(&d) {
                panic!("{name}, {}: {f:?}", d.when(e));
            }
        }
    }
}
