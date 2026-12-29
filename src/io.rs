//! Files: the app's own `.hexamaker`, a zip with `document.json`, pictures included.

use crate::model::Document;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;

pub const EXT: &str = hexa_ui::MAKER.ext;
/// Raised when older versions could no longer read the files.
const VERSION: u64 = 1;

#[derive(serde::Serialize, serde::Deserialize)]
struct File<D> {
    app: String,
    version: u64,
    document: D,
}

pub fn extension(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
pub fn encode(d: &Document) -> Result<Vec<u8>, String> {
    let run = || -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        z.start_file("document.json", SimpleFileOptions::default())?;
        z.write_all(&serde_json::to_vec(&File { app: "HexaMaker".into(), version: VERSION, document: d })?)?;
        Ok(z.finish()?.into_inner())
    };
    run().map_err(|e| format!("The file could not be made: {e}"))
}
pub fn decode(b: &[u8]) -> Result<Document, String> {
    let bad = |_| "This is not a HexaMaker file, or it is damaged.".to_string();
    let mut z = zip::ZipArchive::new(Cursor::new(b)).map_err(|_| bad(()))?;
    let mut text = vec![];
    z.by_name("document.json").map_err(|_| bad(()))?.take(100_000_000).read_to_end(&mut text).map_err(|_| bad(()))?;
    let head: File<serde_json::Value> = serde_json::from_slice(&text).map_err(|_| bad(()))?;
    if head.version > VERSION {
        return Err("This file was made by a newer version of HexaMaker.".into());
    }
    let mut d: Document = serde_json::from_value(head.document).map_err(|e| format!("The file is damaged: {e}"))?;
    d.check()?;
    Ok(d)
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let tmp = std::path::PathBuf::from(tmp);
    let run = || -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    };
    run().map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        match e.kind() {
            std::io::ErrorKind::PermissionDenied => "This file cannot be written. It may be open in another program or read-only.".to_string(),
            _ => format!("The file cannot be written: {e}"),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_come_back_the_same() {
        for (name, make) in crate::samples::ALL {
            let mut d = make();
            assert_eq!(d.clone().check(), Ok(()), "{name}");
            let back = decode(&encode(&d).unwrap()).unwrap();
            assert_eq!(back, d);
            d.screens[0].name = "if".into();
            assert!(encode(&d).and_then(|b| decode(&b)).is_err());
        }
        assert!(decode(b"PK nonsense").is_err());
    }
}
