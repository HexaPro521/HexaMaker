//! The sounds that apps can make. All are computed from a few tones, so that nothing has to be stored.

/// When it starts, the pitch at its start and end in Hertz, how long it lasts, and the wave:
/// 0 sine, 1 triangle, 2 square, 3 saw. Times are seconds.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tone(pub f64, pub f64, pub f64, pub f64, pub u8);

/// The exported page gets this list too.
pub const SOUNDS: [(&str, &[Tone]); 10] = [
    ("click", &[Tone(0.0, 1200.0, 1200.0, 0.03, 0)]),
    ("pop", &[Tone(0.0, 300.0, 900.0, 0.09, 0)]),
    ("ding", &[Tone(0.0, 1318.5, 1318.5, 0.6, 0), Tone(0.0, 2637.0, 2637.0, 0.25, 0)]),
    ("coin", &[Tone(0.0, 987.8, 987.8, 0.08, 2), Tone(0.08, 1318.5, 1318.5, 0.35, 2)]),
    ("jump", &[Tone(0.0, 250.0, 700.0, 0.2, 2)]),
    ("hit", &[Tone(0.0, 220.0, 55.0, 0.2, 3)]),
    ("right", &[Tone(0.0, 659.3, 659.3, 0.14, 1), Tone(0.12, 880.0, 880.0, 0.35, 1)]),
    ("wrong", &[Tone(0.0, 220.0, 220.0, 0.18, 2), Tone(0.18, 164.8, 164.8, 0.35, 2)]),
    ("win", &[Tone(0.0, 523.3, 523.3, 0.14, 1), Tone(0.12, 659.3, 659.3, 0.14, 1), Tone(0.24, 784.0, 784.0, 0.14, 1), Tone(0.36, 1046.5, 1046.5, 0.6, 1)]),
    ("lose", &[Tone(0.0, 392.0, 392.0, 0.2, 1), Tone(0.2, 349.2, 349.2, 0.2, 1), Tone(0.4, 311.1, 311.1, 0.2, 1), Tone(0.6, 261.6, 196.0, 0.7, 1)]),
];

/// The pitch of a note such as C4, F#3 or Bb5.
pub fn note(t: &str) -> Option<f64> {
    let mut c = t.chars();
    let base = match c.next()?.to_ascii_uppercase() { 'C' => 0, 'D' => 2, 'E' => 4, 'F' => 5, 'G' => 7, 'A' => 9, 'B' => 11, _ => return None };
    let mut next = c.next()?;
    let half = match next { '#' => 1, 'b' => -1, _ => 0 };
    if half != 0 {
        next = c.next()?;
    }
    let octave = next.to_digit(10).filter(|o| *o <= 8 && c.next().is_none())? as i32;
    Some(440.0 * 2f64.powf((base + half + octave * 12 - 57) as f64 / 12.0))
}

/// Set by tests, which must not make a noise.
pub static SILENT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// More tones at once are not started.
#[cfg(not(target_arch = "wasm32"))]
const MOST: usize = 24;
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Voices(Vec<(Tone, f64, f64)>);
#[cfg(not(target_arch = "wasm32"))]
impl Voices {
    fn next(&mut self, dt: f64) -> f32 {
        let mut x = 0.0;
        for (Tone(start, from, to, len, wave), t, phase) in &mut self.0 {
            let at = *t - *start;
            *t += dt;
            if at < 0.0 || at >= *len {
                continue;
            }
            *phase = (*phase + (*from + (*to - *from) * at / *len) * dt).fract();
            let p = *phase;
            // Loudness falls to nothing, so that no end clicks.
            x += (at / 0.005).min(1.0) * (1.0 - at / *len) * match wave {
                0 => (p * std::f64::consts::TAU).sin() * 0.4,
                1 => (1.0 - 4.0 * (p - 0.5).abs()) * 0.4,
                2 => if p < 0.5 { 0.12 } else { -0.12 },
                _ => (p * 2.0 - 1.0) * 0.2,
            };
        }
        self.0.retain(|(Tone(start, _, _, len, _), t, _)| *t - start < *len);
        x.tanh() as f32
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod speaker {
    use super::{MOST, Tone, Voices};
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::cell::RefCell;
    use std::sync::Mutex;
    static VOICES: Mutex<Voices> = Mutex::new(Voices(vec![]));
    thread_local! {
        static STREAM: RefCell<Option<cpal::Stream>> = const { RefCell::new(None) };
    }
    pub fn play(tones: &[Tone]) {
        if super::SILENT.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        // Without a speaker the app goes on in silence.
        if !STREAM.with_borrow_mut(|s| { if s.is_none() { *s = open() } s.is_some() }) {
            return;
        }
        let mut v = VOICES.lock().unwrap_or_else(|e| e.into_inner());
        let room = MOST.saturating_sub(v.0.len());
        v.0.extend(tones.iter().take(room).map(|t| (*t, 0.0, 0.0)));
    }
    fn open() -> Option<cpal::Stream> {
        let dev = cpal::default_host().default_output_device()?;
        let cfg = dev.default_output_config().ok()?;
        if cfg.sample_format() != cpal::SampleFormat::F32 {
            return None;
        }
        let config: cpal::StreamConfig = cfg.into();
        let (channels, dt) = ((config.channels as usize).max(1), 1.0 / config.sample_rate as f64);
        let s = dev.build_output_stream(config, move |o: &mut [f32], _: &cpal::OutputCallbackInfo| {
            let mut v = VOICES.lock().unwrap_or_else(|e| e.into_inner());
            for f in o.chunks_mut(channels) {
                f.fill(v.next(dt));
            }
        }, |_| {}, None).ok()?;
        s.play().ok()?;
        Some(s)
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub use speaker::play;
#[cfg(target_arch = "wasm32")]
pub fn play(tones: &[Tone]) {
    let flat: Vec<f64> = tones.iter().flat_map(|t| [t.0, t.1, t.2, t.3, t.4 as f64]).collect();
    crate::ui::web::play_tones(&flat);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notes_and_tones() {
        assert_eq!(note("A4"), Some(440.0));
        assert!((note("c4").unwrap() - 261.6256).abs() < 1e-3);
        assert_eq!(note("C#4"), note("Db4"));
        assert!(["", "H2", "A", "A9", "A44", "A#", "440", "Hello"].iter().all(|t| note(t).is_none()));
        for (name, tones) in SOUNDS {
            let mut v = Voices(tones.iter().map(|t| (*t, 0.0, 0.0)).collect());
            let mut loud = 0f32;
            let mut n = 0;
            while !v.0.is_empty() {
                let x = v.next(1.0 / 48000.0);
                loud = loud.max(x.abs());
                n += 1;
                assert!(x.is_finite() && n < 48000 * 2, "{name}");
            }
            assert!((0.05..0.9).contains(&loud), "{name} {loud}");
            assert_eq!(v.next(0.001), 0.0);
        }
    }
}
