//! Android apps: the kit with another page, name and icon, signed with the user's own key.

use crate::model::Document;
use p256::ecdsa::{Signature, SigningKey, signature::Signer};
use p256::pkcs8::EncodePublicKey;
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read, Write};
use zip::{CompressionMethod, write::SimpleFileOptions};

/// What `tools/kits.ps1` calls the app in the kit.
const KIT_ID: &str = "app.hexakit";
const KIT_NAME: &str = "HexaKit";

pub fn make(kit: &[u8], d: &Document, page: &str, key: &[u8; 32], now: i64) -> Result<Vec<u8>, String> {
    let key = SigningKey::from_slice(key).map_err(|_| "The key for Android apps is damaged.")?;
    let run = || -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut from = zip::ZipArchive::new(Cursor::new(kit))?;
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        for i in 0..from.len() {
            let mut f = from.by_index(i)?;
            let name = f.name()?.to_string();
            let mut b = vec![];
            f.by_ref().take(20 << 20).read_to_end(&mut b)?;
            if name.starts_with("META-INF/") {
                continue;
            }
            match name.as_str() {
                "AndroidManifest.xml" => b = manifest(&b, &id(d, &key), &label(&d.name), now).ok_or("the kit is damaged")?,
                "assets/web/index.html" => b = page.as_bytes().to_vec(),
                n if n.ends_with("front.png") => b = icon(d.accent)?,
                _ => {}
            }
            // Android reads some files in place: they stay as they are, at an address that divides by four.
            let how = if f.compression() == CompressionMethod::Stored { CompressionMethod::Stored } else { CompressionMethod::Deflated };
            z.start_file(name, SimpleFileOptions::default().compression_method(how).with_alignment(4))?;
            z.write_all(&b)?;
        }
        Ok(z.finish()?.into_inner())
    };
    sign(run().map_err(|e| format!("The Android app could not be made: {e}"))?, &key)
}

fn label(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(50).collect()
}
/// Unlike that of any other app, and the same each time this one is made.
fn id(d: &Document, key: &SigningKey) -> String {
    let word: String = d.name.to_lowercase().chars().filter(char::is_ascii_alphanumeric).take(20).collect();
    let h = Sha256::new().chain_update(key.verifying_key().to_sec1_point(true).as_bytes()).chain_update(d.name.as_bytes()).finalize();
    format!("app.hexamade.a{word}_{:02x}{:02x}{:02x}{:02x}", h[0], h[1], h[2], h[3])
}
/// A white window on the colour of the app.
fn icon([r, g, b]: [u8; 3]) -> image::ImageResult<Vec<u8>> {
    let inside = |x: f32, y: f32, w: f32, h: f32, round: f32| {
        let (dx, dy) = ((x.abs() - w + round).max(0.0), (y.abs() - h + round).max(0.0));
        (round - dx.hypot(dy) + 0.5).clamp(0.0, 1.0)
    };
    let mix = |a: [f32; 4], b: [f32; 4], t: f32| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
    let color = [r as f32, g as f32, b as f32, 255.0];
    let picture = image::RgbaImage::from_fn(432, 432, |x, y| {
        let (x, y) = (x as f32 - 215.5, y as f32 - 215.5);
        let mut c = color;
        c = mix(c, [255.0; 4], inside(x, y, 84.0, 92.0, 22.0));
        c = mix(c, color, inside(x, y + 52.0, 60.0, 16.0, 10.0));
        c = mix(c, color, inside(x, y, 60.0, 8.0, 8.0));
        c = mix(c, color, inside(x + 24.0, y - 34.0, 36.0, 8.0, 8.0));
        image::Rgba(c.map(|v| v.round() as u8))
    });
    let mut out = vec![];
    picture.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)?;
    Ok(out)
}

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize)
}
fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}
/// Android's own form of XML: a list of all texts, then the tags, which name them by number.
fn manifest(b: &[u8], id: &str, name: &str, now: i64) -> Option<Vec<u8>> {
    let (pool, count, flags) = (8, u32_at(b, 16)?, u32_at(b, 24)?);
    if u16_at(b, 0)? != 3 || u16_at(b, pool)? != 1 || u32_at(b, 20)? != 0 {
        return None;
    }
    let (head, size, start) = (u16_at(b, pool + 2)?, u32_at(b, pool + 4)?, u32_at(b, pool + 20)?);
    let mut texts = vec![];
    for i in 0..count {
        let at = pool + start + u32_at(b, pool + head + i * 4)?;
        // No text in the kit is long enough for the longer way to write lengths.
        let t = if flags & 0x100 != 0 {
            let n = *b.get(at + 1)? as usize;
            if n > 127 || b[at] > 127 {
                return None;
            }
            String::from_utf8(b.get(at + 2..at + 2 + n)?.to_vec()).ok()?
        } else {
            let n = u16_at(b, at)?;
            let units: Vec<u16> = b.get(at + 2..at + 2 + n * 2)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            String::from_utf16(&units).ok()?
        };
        texts.push(t);
    }
    let code = texts.iter().position(|t| t == "versionCode")?;
    let mut tags = b.get(pool + size..)?.to_vec();
    let (mut at, mut dated) = (0, false);
    while at < tags.len() {
        if u16_at(&tags, at)? == 0x0102 {
            let first = at + 16 + u16_at(&tags, at + 24)?;
            for i in 0..u16_at(&tags, at + 28)? {
                let a = first + i * 20;
                if u32_at(&tags, a + 4)? == code {
                    // A later one replaces an earlier one: minutes since 2024.
                    let v = ((now - 1_704_067_200) / 60).clamp(1, 2_000_000_000) as u32;
                    tags.get_mut(a + 16..a + 20)?.copy_from_slice(&v.to_le_bytes());
                    dated = true;
                }
            }
        }
        at += u32_at(&tags, at + 4)?.max(8);
    }
    let mut changed = 0;
    for t in &mut texts {
        let new = if t == KIT_ID { id } else if t == KIT_NAME { name } else { continue };
        *t = new.into();
        changed += 1;
    }
    if changed != 2 || !dated {
        return None;
    }
    let (mut places, mut data) = (vec![], vec![]);
    for t in &texts {
        places.extend((data.len() as u32).to_le_bytes());
        let units: Vec<u16> = t.encode_utf16().collect();
        data.extend((units.len() as u16).to_le_bytes());
        data.extend(units.iter().flat_map(|u| u.to_le_bytes()));
        data.extend([0, 0]);
    }
    data.resize(data.len().next_multiple_of(4), 0);
    let start = 28 + places.len();
    let mut out = vec![3, 0, 8, 0];
    out.extend(((8 + start + data.len() + tags.len()) as u32).to_le_bytes());
    out.extend([1, 0, 28, 0]);
    for v in [start + data.len(), count, 0, 0, start, 0] {
        out.extend((v as u32).to_le_bytes());
    }
    Some([out, places, data, tags].concat())
}

/// A piece with its length before it.
fn sized(b: &[u8]) -> Vec<u8> {
    [&(b.len() as u32).to_le_bytes(), b].concat()
}
/// The APK Signature Scheme v2, which every Android from 7 on knows.
fn sign(zip: Vec<u8>, key: &SigningKey) -> Result<Vec<u8>, String> {
    const ECDSA_SHA256: [u8; 4] = 0x0201u32.to_le_bytes();
    let bad = || "The Android app could not be signed.".to_string();
    // The zip writer adds no comment, so the end has a fixed length.
    let end = zip.len().checked_sub(22).filter(|e| zip[*e..].starts_with(b"PK\x05\x06")).ok_or_else(bad)?;
    let list = u32_at(&zip, end + 16).filter(|l| *l <= end).ok_or_else(bad)?;
    let (mut count, mut sums) = (0u32, vec![]);
    for part in [&zip[..list], &zip[list..end], &zip[end..]] {
        for c in part.chunks(1 << 20) {
            count += 1;
            sums.extend(Sha256::new().chain_update([0xa5]).chain_update((c.len() as u32).to_le_bytes()).chain_update(c).finalize());
        }
    }
    let digest = Sha256::new().chain_update([0x5a]).chain_update(count.to_le_bytes()).chain_update(&sums).finalize();
    let public = key.verifying_key().to_public_key_der().map_err(|_| bad())?;
    let signature = |b: &[u8]| -> Vec<u8> {
        let s: Signature = key.sign(b);
        s.to_der().as_bytes().to_vec()
    };
    let digests = sized(&[&ECDSA_SHA256[..], &sized(&digest)].concat());
    let signed = [sized(&digests), sized(&sized(&certificate(public.as_bytes(), signature))), sized(&[])].concat();
    let signatures = sized(&[&ECDSA_SHA256[..], &sized(&signature(&signed))].concat());
    let signer = [sized(&signed), sized(&signatures), sized(public.as_bytes())].concat();
    let block = sized(&sized(&signer));
    let mut pairs = ((block.len() + 4) as u64).to_le_bytes().to_vec();
    pairs.extend(0x7109_871au32.to_le_bytes());
    pairs.extend(block);
    let size = ((pairs.len() + 24) as u64).to_le_bytes();
    let block = [&size[..], &pairs, &size, b"APK Sig Block 42"].concat();
    let mut out = [&zip[..list], &block, &zip[list..]].concat();
    let at = out.len() - 6;
    out[at..at + 4].copy_from_slice(&((list + block.len()) as u32).to_le_bytes());
    Ok(out)
}

/// One value in DER, the form of certificates.
fn der(tag: u8, parts: &[&[u8]]) -> Vec<u8> {
    let b = parts.concat();
    let mut out = vec![tag];
    match b.len() {
        n @ 0..=127 => out.push(n as u8),
        n @ 128..=255 => out.extend([0x81, n as u8]),
        n => out.extend([0x82, (n >> 8) as u8, n as u8]),
    }
    out.extend(b);
    out
}
/// Android wants a certificate, but only compares it with that of the version before.
fn certificate(public: &[u8], sign: impl Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
    let how = der(0x30, &[&[0x06, 8, 0x2a, 0x86, 0x48, 0xce, 0x3d, 4, 3, 2]]);
    let who = der(0x30, &[&der(0x31, &[&der(0x30, &[&[0x06, 3, 0x55, 4, 3], &der(0x0c, &[b"Made with HexaMaker"])])])]);
    let when = der(0x30, &[&der(0x17, &[b"240101000000Z"]), &der(0x18, &[b"20800101000000Z"])]);
    let serial = der(0x02, &[&[0x01], &Sha256::digest(public)[..8]]);
    let body = der(0x30, &[&der(0xa0, &[&der(0x02, &[&[2]])]), &serial, &how, &who, &when, &who, public]);
    let s = sign(&body);
    der(0x30, &[&body, &how, &der(0x03, &[&[0], &s])])
}
