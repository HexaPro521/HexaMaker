//! Makes the finished app for any system, on any system. Each needs a kit: HexaMaker itself for that system, or for
//! Android a small app that shows a page. The website has the kits; `tools/kits.ps1` puts them there.

pub mod apk;
pub mod mac;

use crate::export::{self, LICENCES};
use crate::io;
use crate::lang::Built;
use crate::model::Document;
use std::io::{Cursor, Read, Write};
use std::sync::{Arc, Mutex};
use zip::write::SimpleFileOptions;

/// The end of every program that was made: the project, its length and this.
pub const MARK: &[u8; 16] = b"HexaMaker app 1\n";
/// No kit is as large as this.
const LIMIT: u64 = 200 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Windows,
    Windows32,
    Mac,
    Linux,
    Android,
}
impl System {
    pub const ALL: [System; 5] = [System::Windows, System::Windows32, System::Mac, System::Linux, System::Android];
    pub fn name(self) -> &'static str {
        ["Windows", "Windows, 32-bit", "macOS", "Linux", "Android"][self as usize]
    }
    pub fn about(self) -> &'static str {
        ["Almost every Windows PC", "Only for very old PCs", "Macs with an Apple or Intel chip", "PCs with 64-bit Linux", "Phones and tablets"][self as usize]
    }
    pub fn kit(self) -> &'static str {
        ["windows-x64.kit", "windows-x86.kit", "macos.kit", "linux-x64.kit", "android.kit"][self as usize]
    }
    /// The ending of the file that is made.
    pub fn ext(self) -> &'static str {
        ["zip", "zip", "zip", "tar.gz", "apk"][self as usize]
    }
    /// What the user has to know about the file.
    pub fn after(self) -> &'static str {
        match self {
            System::Windows | System::Windows32 => "Unpack the zip on a Windows PC and start the program in it. Windows may warn about it, because it is not signed: choose More info, then Run anyway.",
            System::Mac => "Unpack the zip on a Mac and open the app in it. macOS refuses it the first time, because Apple does not know it: allow it in System Settings > Privacy & Security.",
            System::Linux => "Unpack it on a Linux PC and start the program in the folder.",
            System::Android => {
                "Send it to an Android phone or tablet and open it there. Android asks for permission to install it.\n\nMake new versions of this app on this device and with the same name. Otherwise Android sees another app, or refuses the update."
            }
        }
    }
}

/// A program for Windows or Linux: the kit, and behind it the project.
pub fn program(mut kit: Vec<u8>, d: &Document) -> Result<Vec<u8>, String> {
    let p = io::encode(d)?;
    kit.extend(&p);
    kit.extend((p.len() as u64).to_le_bytes());
    kit.extend(MARK);
    Ok(kit)
}

/// `kit` is as it came from the website. `key` signs Android apps, and `now` is in seconds.
pub fn make(system: System, kit: &[u8], d: &Document, key: &[u8; 32], now: i64) -> Result<Vec<u8>, String> {
    let name = crate::ui::app::file_name(&d.name);
    let bad = |e: std::io::Error| format!("The app could not be made: {e}");
    match system {
        System::Windows | System::Windows32 => {
            let exe = program(unpack(system, kit)?, d)?;
            pack(&[(format!("{name}.exe"), &exe, false), ("Licences.txt".into(), LICENCES.as_bytes(), false)])
        }
        System::Linux => {
            let exe = program(unpack(system, kit)?, d)?;
            let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
            for (n, b, mode) in [(name.clone(), &exe[..], 0o755), ("Licences.txt".into(), LICENCES.as_bytes(), 0o644)] {
                z.write_all(&tar(&format!("{name}/{n}"), b.len(), mode, now)?).map_err(bad)?;
                z.write_all(b).map_err(bad)?;
                z.write_all(&vec![0; b.len().next_multiple_of(512) - b.len()]).map_err(bad)?;
            }
            z.write_all(&[0; 1024]).map_err(bad)?;
            z.finish().map_err(bad)
        }
        System::Mac => mac::make(kit, d, &name),
        System::Android => {
            let b = Built::new(d).map_err(|(_, f)| f.text)?;
            // The helper gives the page what a browser would.
            let page = export::page(d, &b).replacen("<title>", "<script src=\"shell.js\"></script>\n<title>", 1);
            apk::make(kit, d, &page, key, now)
        }
    }
}

fn unpack(system: System, kit: &[u8]) -> Result<Vec<u8>, String> {
    let mut b = vec![];
    let r = flate2::read::GzDecoder::new(kit).take(LIMIT).read_to_end(&mut b);
    let head: &[u8] = if system == System::Linux { b"\x7fELF" } else { b"MZ" };
    if r.is_err() || !b.starts_with(head) { Err(damaged()) } else { Ok(b) }
}
pub fn damaged() -> String {
    "What is needed for this system did not arrive whole. Try again.".into()
}

/// A zip: names, contents, and whether each is a program.
pub fn pack(files: &[(String, &[u8], bool)]) -> Result<Vec<u8>, String> {
    let run = || -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        for (n, b, run) in files {
            z.start_file(n.as_str(), SimpleFileOptions::default().compression_level(Some(3)).unix_permissions(if *run { 0o755 } else { 0o644 }))?;
            z.write_all(b)?;
        }
        Ok(z.finish()?.into_inner())
    };
    run().map_err(|e| format!("The app could not be made: {e}"))
}

/// The head of a file in a tar. Long names and other alphabets go into a record of their own before it.
fn tar(name: &str, len: usize, mode: u32, now: i64) -> Result<Vec<u8>, String> {
    let head = |name: &[u8], len: usize, kind: u8| {
        let mut h = [0u8; 512];
        let n = name.len().min(100);
        h[..n].copy_from_slice(&name[..n]);
        for (at, wide, v) in [(100, 7, mode as u64), (108, 7, 0), (116, 7, 0), (124, 11, len as u64), (136, 11, now.max(0) as u64)] {
            h[at..at + wide].copy_from_slice(format!("{v:0wide$o}").as_bytes());
        }
        h[148..156].fill(b' ');
        h[156] = kind;
        h[257..265].copy_from_slice(b"ustar\x0000");
        let sum: u32 = h.iter().map(|b| *b as u32).sum();
        h[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
        h
    };
    let mut out = vec![];
    if name.len() > 100 || !name.is_ascii() {
        // The length of the record counts its own digits.
        let rest = format!(" path={name}\n");
        let mut n = rest.len() + 1;
        while n != rest.len() + n.to_string().len() {
            n = rest.len() + n.to_string().len();
        }
        let record = format!("{n}{rest}");
        out.extend(head(b"name", record.len(), b'x'));
        out.extend(record.as_bytes());
        out.resize(out.len().next_multiple_of(512), 0);
    }
    out.extend(head(name.as_bytes(), len, b'0'));
    Ok(out)
}

/// A kit on its way.
#[derive(Clone, Default)]
pub struct Parcel(pub Arc<Mutex<Option<Result<Vec<u8>, String>>>>);
impl Parcel {
    pub fn arrive(&self, r: Result<Vec<u8>, String>) {
        *self.0.lock().unwrap() = Some(r);
    }
    pub fn take(&self) -> Option<Result<Vec<u8>, String>> {
        self.0.lock().unwrap().take()
    }
}

/// Gets a kit from the website, once for each version of HexaMaker.
#[cfg(not(target_arch = "wasm32"))]
pub fn fetch(system: System, keep: Option<std::path::PathBuf>) -> Parcel {
    let p = Parcel::default();
    let there = p.clone();
    std::thread::spawn(move || there.arrive(get(system, keep)));
    p
}
#[cfg(not(target_arch = "wasm32"))]
fn get(system: System, keep: Option<std::path::PathBuf>) -> Result<Vec<u8>, String> {
    let file = keep.map(|k| k.join("kits").join(env!("CARGO_PKG_VERSION")).join(system.kit()));
    if let Some(b) = file.as_ref().and_then(|f| std::fs::read(f).ok()) {
        return Ok(b);
    }
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let s = std::time::Duration::from_secs;
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder().https_only(true).user_agent("HexaMaker").timeout_connect(Some(s(20))).timeout_global(Some(s(900))).build(),
    );
    let mut r = agent.get(format!("https://hexapro521.github.io/HexaMaker/kits/{}", system.kit())).call().map_err(|e| match e {
        ureq::Error::StatusCode(404) => missing(system),
        _ => format!("What is needed for {} could not be downloaded. Is this computer online?\n\n{e}", system.name()),
    })?;
    let b = r.body_mut().with_config().limit(LIMIT).read_to_vec().map_err(|e| format!("The download stopped: {e}"))?;
    if let Some(f) = file
        && let Some(dir) = f.parent()
        && std::fs::create_dir_all(dir).is_ok()
    {
        let _ = io::write_atomic(&f, &b);
    }
    Ok(b)
}
pub fn missing(system: System) -> String {
    format!("Apps for {} cannot be made yet: this part of HexaMaker is not on its website.", system.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gz(b: &[u8]) -> Vec<u8> {
        let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
        z.write_all(b).unwrap();
        z.finish().unwrap()
    }
    #[test]
    fn programs_carry_their_project() {
        let mut d = crate::samples::ALL[1].1();
        d.name = "Größe 数え".into();
        let made = make(System::Windows, &gz(b"MZ program"), &d, &[1; 32], 0).unwrap();
        let mut z = zip::ZipArchive::new(Cursor::new(made)).unwrap();
        let mut b = vec![];
        z.by_name("Größe 数え.exe").unwrap().read_to_end(&mut b).unwrap();
        assert!(b.starts_with(b"MZ program") && b.ends_with(MARK));
        let n = b.len() - 24;
        let len = u64::from_le_bytes(b[n..n + 8].try_into().unwrap()) as usize;
        assert_eq!(io::decode(&b[n - len..n]).unwrap(), d);
        assert!(make(System::Windows, b"nonsense", &d, &[1; 32], 0).is_err());
        assert!(make(System::Linux, &gz(b"MZ"), &d, &[1; 32], 0).is_err());

        let made = make(System::Linux, &gz(b"\x7fELF program"), &d, &[1; 32], 1_700_000_000).unwrap();
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/tmp");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("made.tar.gz"), made).unwrap();
    }
}
