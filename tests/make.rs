//! Makes real apps with the kits in `kits`, when tools/kits.ps1 has made them, and looks into them.
//! What comes out is in target/tmp/made, to try it on the systems themselves.

use hexamaker::make::{System, make};
use std::io::{Cursor, Read};
use std::path::PathBuf;

fn made(system: System, name: &str) -> Option<Vec<u8>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let Ok(kit) = std::fs::read(root.join("kits").join(system.kit())) else {
        eprintln!("no kit for {}", system.name());
        return None;
    };
    let mut d = hexamaker::samples::ALL[1].1();
    d.name = name.into();
    let b = make(system, &kit, &d, &[7; 32], 1_800_000_000).unwrap();
    let dir = root.join("target/tmp/made");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{}.{}", system.kit().split('.').next().unwrap(), system.ext())), &b).unwrap();
    Some(b)
}

#[test]
fn android() {
    let Some(b) = made(System::Android, "Größe & Zähler") else { return };
    let mut z = zip::ZipArchive::new(Cursor::new(&b)).unwrap();
    let mut page = String::new();
    z.by_name("assets/web/index.html").unwrap().read_to_string(&mut page).unwrap();
    assert!(page.contains("shell.js") && page.contains("Größe &amp; Zähler"));
    assert_eq!(z.by_name("resources.arsc").unwrap().data_start().unwrap() % 4, 0);
    // The same project gives the same file.
    assert_eq!(made(System::Android, "Größe & Zähler").unwrap(), b);
}
#[test]
fn computers() {
    for s in [System::Windows, System::Windows32, System::Linux, System::Mac] {
        made(s, "My calculator");
    }
}
