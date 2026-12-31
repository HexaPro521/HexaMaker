//! Apps for macOS: the kit is HexaMaker.app in a zip. The project goes into its folder, and the signature is told.
//! That signature is of the kind without a name, which only says that nothing was changed, so it can be corrected here.

use super::pack;
use crate::export::LICENCES;
use crate::io;
use crate::model::Document;
use base64::Engine;
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read};

/// Where the project is, from the folder of the program.
pub const PROJECT: &str = "../Resources/app.hexamaker";

pub fn make(kit: &[u8], d: &Document, name: &str) -> Result<Vec<u8>, String> {
    let bad = |_| super::damaged();
    let mut z = zip::ZipArchive::new(Cursor::new(kit)).map_err(bad)?;
    let mut get = |n: &str| -> Result<Vec<u8>, String> {
        let mut b = vec![];
        z.by_name(&format!("HexaMaker.app/Contents/{n}")).map_err(|_| super::damaged())?.take(super::LIMIT).read_to_end(&mut b).map_err(|_| super::damaged())?;
        Ok(b)
    };
    let (mut exe, icon, info) = (get("MacOS/hexamaker")?, get("Resources/icon.icns")?, get("Info.plist")?);
    let (project, id) = (io::encode(d)?, Sha256::digest(d.name.as_bytes()));
    let info = String::from_utf8(info).map_err(|_| super::damaged())?;
    let title = d.name.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let title: String = title.chars().filter(|c| !c.is_control()).collect();
    let info = info
        .replace("<string>HexaMaker</string>", &format!("<string>{title}</string>"))
        .replace("<string>io.github.hexapro521.hexamaker</string>", &format!("<string>app.hexamade.a{:02x}{:02x}{:02x}{:02x}</string>", id[0], id[1], id[2], id[3]));
    // Files of HexaMaker belong to HexaMaker, not to this app.
    let info = match (info.find("<key>CFBundleDocumentTypes</key>"), info.rfind("</dict>")) {
        (Some(a), Some(b)) if a < b => [&info[..a], &info[b..]].concat(),
        _ => info,
    };
    let files = [("Resources/Licences.txt", LICENCES.as_bytes()), ("Resources/app.hexamaker", &project[..]), ("Resources/icon.icns", &icon[..])];
    let seal = seal(&files);
    if !correct(&mut exe, info.as_bytes(), seal.as_bytes()) {
        return Err(super::damaged());
    }
    let at = |n: &str| format!("{name}.app/Contents/{n}");
    let mut all = vec![(at("Info.plist"), info.as_bytes(), false), (at("MacOS/hexamaker"), &exe[..], true), (at("_CodeSignature/CodeResources"), seal.as_bytes(), false)];
    all.extend(files.iter().map(|(n, b)| (at(n), *b, false)));
    pack(&all)
}

/// The list of all files and what is in them, as macOS keeps it.
fn seal(files: &[(&str, &[u8])]) -> String {
    let list: String = files
        .iter()
        .map(|(n, b)| format!("<key>{n}</key><dict><key>hash2</key><data>{}</data></dict>\n", base64::engine::general_purpose::STANDARD.encode(Sha256::digest(b))))
        .collect();
    let old: String = files
        .iter()
        .map(|(n, b)| format!("<key>{n}</key><data>{}</data>\n", base64::engine::general_purpose::STANDARD.encode(sha1(b))))
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>files</key><dict>
{old}</dict>
<key>files2</key><dict>
{list}</dict>
<key>rules</key><dict><key>^Resources/</key><true/><key>^version.plist$</key><true/></dict>
<key>rules2</key><dict>
<key>.*\.dSYM($|/)</key><dict><key>weight</key><real>11</real></dict>
<key>^(.*/)?\.DS_Store$</key><dict><key>omit</key><true/><key>weight</key><real>2000</real></dict>
<key>^.*</key><true/>
<key>^Info\.plist$</key><dict><key>omit</key><true/><key>weight</key><real>20</real></dict>
<key>^PkgInfo$</key><dict><key>omit</key><true/><key>weight</key><real>20</real></dict>
<key>^Resources/</key><dict><key>weight</key><real>20</real></dict>
</dict>
</dict></plist>
"#
    )
}

/// The old list still wants the old kind of sum.
fn sha1(b: &[u8]) -> [u8; 20] {
    let mut h = [0x6745_2301u32, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476, 0xc3d2_e1f0];
    let mut m = b.to_vec();
    m.push(0x80);
    m.resize((m.len() + 8).next_multiple_of(64) - 8, 0);
    m.extend((b.len() as u64 * 8).to_be_bytes());
    for block in m.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..80 {
            w[i] = if i < 16 { u32::from_be_bytes(block[i * 4..i * 4 + 4].try_into().unwrap()) } else { (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1) };
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, w) in w.iter().enumerate() {
            let (f, k) = match i / 20 {
                0 => ((b & c) | (!b & d), 0x5a82_7999u32),
                1 => (b ^ c ^ d, 0x6ed9_eba1),
                2 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdc),
                _ => (b ^ c ^ d, 0xca62_c1d6),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*w);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
        }
        for (h, v) in h.iter_mut().zip([a, b, c, d, e]) {
            *h = h.wrapping_add(v);
        }
    }
    let mut out = [0; 20];
    out.chunks_exact_mut(4).zip(h).for_each(|(o, h)| o.copy_from_slice(&h.to_be_bytes()));
    out
}

fn be(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}
fn le(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}
/// Puts the sums of Info.plist and of the list into the signature of each processor's half. Says whether it found all.
fn correct(exe: &mut [u8], info: &[u8], seal: &[u8]) -> bool {
    let mut parts = vec![];
    if be(exe, 0) == Some(0xcafe_babe) {
        for i in 0..be(exe, 4).unwrap_or(0).min(8) {
            parts.extend(be(exe, 8 + i * 20 + 8));
        }
    } else {
        parts.push(0);
    }
    !parts.is_empty() && parts.into_iter().all(|p| half(exe, p, info, seal).is_some())
}
fn half(exe: &mut [u8], start: usize, info: &[u8], seal: &[u8]) -> Option<()> {
    if le(exe, start)? != 0xfeed_facf {
        return None;
    }
    let mut at = start + 32;
    let mut signature = None;
    for _ in 0..le(exe, start + 16)? {
        if le(exe, at)? == 0x1d {
            signature = Some(start + le(exe, at + 8)?);
        }
        at += le(exe, at + 4)?.max(8);
    }
    let s = signature?;
    if be(exe, s)? != 0xfade_0cc0 {
        return None;
    }
    let mut done = false;
    for i in 0..be(exe, s + 8)? {
        let cd = s + be(exe, s + 12 + i * 8 + 4)?;
        if be(exe, cd)? != 0xfade_0c02 {
            continue;
        }
        let (sums, special, size, kind) = (cd + be(exe, cd + 16)?, be(exe, cd + 24)?, *exe.get(cd + 36)? as usize, *exe.get(cd + 37)?);
        // 2 is SHA-256. Older Macs than ours would need another.
        if kind != 2 || size != 32 || special < 3 {
            return None;
        }
        for (slot, b) in [(1, info), (3, seal)] {
            let to = sums.checked_sub(slot * 32)?;
            exe.get_mut(to..to + 32)?.copy_from_slice(&Sha256::digest(b));
        }
        done = true;
    }
    done.then_some(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_old_sum() {
        let hex = |b: &[u8]| super::sha1(b).iter().map(|v| format!("{v:02x}")).collect::<String>();
        assert_eq!(hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }
}
