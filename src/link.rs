//! A finished app as a link: for iPhones and iPads, and for everybody who should not have to install anything.
//! The whole app stands behind the `#`, which browsers do not send, and `web/run.html` runs it.

use crate::export;
use crate::lang::Built;
use crate::model::Document;
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use std::io::Write;

pub const SITE: &str = "https://hexapro521.github.io/HexaMaker/run.html";
/// Longer ones are cut off by some programs that send messages.
const LONGEST: usize = 60_000;
/// QR codes with more squares are hard to read for phones.
const FINEST: u8 = 32;

pub fn make(d: &Document, b: &Built) -> Result<String, String> {
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::best());
    let packed = z.write_all(export::tree(d, b).to_string().as_bytes()).and_then(|_| z.finish()).map_err(|e| e.to_string())?;
    let t = format!("{SITE}#1.{}", BASE64_URL_SAFE_NO_PAD.encode(packed));
    if t.len() > LONGEST {
        return Err("This app is too large for a link, usually because of its pictures. Use fewer or smaller pictures, or make a web page and put it on a website.".into());
    }
    Ok(t)
}

/// The width of a QR code and its dark squares. None if the link is too long for one.
pub fn qr(t: &str) -> Option<(usize, Vec<bool>)> {
    use qrcodegen::{Mask, QrCode, QrCodeEcc, QrSegment, Version};
    let (head, digits) = in_digits(t)?;
    let parts = [QrSegment::make_bytes(head.as_bytes()), QrSegment::make_numeric(&digits)];
    let q = QrCode::encode_segments_advanced(&parts, QrCodeEcc::Low, Version::MIN, Version::new(FINEST), None::<Mask>, true).ok()?;
    let n = q.size();
    Some((n as usize, (0..n * n).map(|i| q.get_module(i % n, i / n)).collect()))
}
/// The same link, with the app as digits: 13 bits are four of them. The text is longer, but its QR code much smaller.
pub fn in_digits(t: &str) -> Option<(String, String)> {
    let b = BASE64_URL_SAFE_NO_PAD.decode(t.strip_prefix(SITE)?.strip_prefix("#1.")?).ok()?;
    let (mut all, mut n, mut out) = (0u32, 0, String::new());
    for x in &b {
        (all, n) = (all << 8 | *x as u32, n + 8);
        if n >= 13 {
            n -= 13;
            out += &format!("{:04}", all >> n);
            all &= (1 << n) - 1;
        }
    }
    if n > 0 {
        out += &format!("{:04}", all << (13 - n));
    }
    Some((format!("{SITE}#2.{}.", b.len()), out))
}
