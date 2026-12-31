//! Makes finished apps: one web page, or a program that is a copy of this one with the project inside.

use crate::lang::{Built, block_json};
use crate::model::{COLORS, Document, Event, hex};
use serde_json::{Map, Value as Json, json};

const PAGE: &str = include_str!("page.html");
/// The licences of what is inside a program.
pub const LICENCES: &str = include_str!("../THIRD-PARTY.txt");

/// All that the page needs to run the app.
pub fn tree(d: &Document, b: &Built) -> Json {
    let code = |e: Event| b.code.get(&e).map_or(json!([]), |c| block_json(c));
    let screens: Vec<Json> = d
        .screens
        .iter()
        .map(|s| {
            let items: Vec<Json> = s
                .items
                .iter()
                .map(|i| {
                    let n = i.kind.events().len();
                    json!({
                        "id": i.id, "name": i.name, "kind": i.kind, "x": i.x, "y": i.y, "w": i.w, "h": i.h, "text": i.text, "hint": i.hint, "items": i.items, "chosen": i.chosen,
                        "on": i.on, "value": i.value, "min": i.min, "max": i.max, "step": i.step, "size": i.size, "bold": i.bold, "align": i.align, "round": i.round,
                        "color": i.color.map(hex), "fill": i.fill.map(hex), "visible": i.visible, "picture": i.picture,
                        "code": (0..n).map(|n| code(Event::Item(i.id, n))).collect::<Json>(), "when": (0..n).map(|n| d.when(Event::Item(i.id, n))).collect::<Json>(),
                    })
                })
                .collect();
            json!({ "name": s.name, "color": s.color.map(hex), "every": s.every.max(0.02), "open": code(Event::Screen(s.id, 0)), "tick": code(Event::Screen(s.id, 1)), "items": items })
        })
        .collect();
    let functions: Map<String, Json> = b.functions.iter().map(|(n, f)| (n.clone(), json!({ "takes": f.takes, "body": block_json(&f.body) }))).collect();
    let colors: Map<String, Json> = COLORS.iter().map(|(n, c)| (n.to_string(), hex(*c).into())).collect();
    let pictures: Map<String, Json> = d.pictures.iter().map(|(k, p)| (k.to_string(), format!("data:{};base64,{}", p.kind(), p.0).into())).collect();
    let sounds: Map<String, Json> = crate::sound::SOUNDS.iter().map(|(n, t)| (n.to_string(), t.iter().map(|t| json!([t.0, t.1, t.2, t.3, t.4])).collect())).collect();
    json!({ "id": d.name, "w": d.w, "h": d.h, "dark": d.dark, "accent": hex(d.accent), "start": code(Event::Start), "functions": functions, "colors": colors, "pictures": pictures, "sounds": sounds, "screens": screens })
}

pub fn page(d: &Document, b: &Built) -> String {
    let title = d.name.replace('&', "&amp;").replace('<', "&lt;");
    // Nothing in the project can end the script it is in.
    let app = tree(d, b).to_string().replace('<', "\\u003c");
    let (head, rest) = PAGE.split_once("@TITLE@").unwrap();
    let (middle, end) = rest.split_once("@APP@").unwrap();
    [head, &title, middle, &app, end].concat()
}

#[cfg(any(windows, target_os = "linux"))]
pub mod program {
    use crate::io;
    use crate::model::Document;
    use std::fs::File;
    use std::io::{Read, Seek, SeekFrom};
    use std::path::Path;

    const MARK: &[u8; 16] = b"HexaMaker app 1\n";
    #[cfg(windows)]
    pub const NAME: &str = "Windows program";
    #[cfg(not(windows))]
    pub const NAME: &str = "Linux program";

    /// This program, and behind it the project, its length and a mark.
    pub fn make(d: &Document) -> Result<Vec<u8>, String> {
        let mut b = std::env::current_exe().and_then(std::fs::read).map_err(|e| format!("The program cannot be copied: {e}"))?;
        let p = io::encode(d)?;
        b.extend(&p);
        b.extend((p.len() as u64).to_le_bytes());
        b.extend(MARK);
        Ok(b)
    }
    /// The project inside a program that was made here.
    pub fn inside(program: &Path) -> Option<Document> {
        let mut f = File::open(program).ok()?;
        let all = f.metadata().ok()?.len();
        let mut end = [0; 24];
        f.seek(SeekFrom::Start(all.checked_sub(24)?)).ok()?;
        f.read_exact(&mut end).ok()?;
        if &end[8..] != MARK {
            return None;
        }
        let len = u64::from_le_bytes(end[..8].try_into().unwrap());
        f.seek(SeekFrom::Start((all - 24).checked_sub(len)?)).ok()?;
        let mut b = vec![];
        f.take(len).read_to_end(&mut b).ok()?;
        io::decode(&b).ok()
    }
}
