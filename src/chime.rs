//! Short sounds that tell what happened while the window is hidden by a game.
//! They are drawn in code, so there is no file to ship, and `record::sound`
//! leaves this process out, so they never end up inside a video.
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// Rises: the recording is running.
    RecOn,
    /// The same two notes falling: it has ended.
    RecOff,
    /// The first of them, alone: on hold.
    Pause,
    ReplayOn,
    ReplayOff,
    /// Three light notes: the clip is in the folder.
    Clip,
    /// Low and dull: it did not work.
    Fail,
}
const ALL: [Cue; 7] = [Cue::RecOn, Cue::RecOff, Cue::Pause, Cue::ReplayOn, Cue::ReplayOff, Cue::Clip, Cue::Fail];
const RATE: usize = 48000;
/// Loudest point of every sound, out of 1: heard over a game, never a scare.
const PEAK: f64 = 0.16;

impl Cue {
    /// Start in seconds, pitch in hertz and how fast each note fades.
    fn notes(self) -> &'static [(f64, f64, f64)] {
        const E4: f64 = 329.63;
        const A4: f64 = 440.;
        const E5: f64 = 659.26;
        const B5: f64 = 987.77;
        const E6: f64 = 1318.51;
        const G6: f64 = 1661.22;
        match self {
            Cue::RecOn => &[(0., E5, 14.), (0.1, B5, 9.)],
            Cue::RecOff => &[(0., B5, 14.), (0.1, E5, 9.)],
            Cue::Pause => &[(0., E5, 11.)],
            Cue::ReplayOn => &[(0., A4, 16.), (0.09, E5, 11.)],
            Cue::ReplayOff => &[(0., E5, 16.), (0.09, A4, 11.)],
            Cue::Clip => &[(0., B5, 18.), (0.07, E6, 16.), (0.14, G6, 9.)],
            Cue::Fail => &[(0., E4, 16.), (0.13, E4 * 0.84, 11.)],
        }
    }
    fn samples(self) -> Vec<f64> {
        const LONG: f64 = 0.6;
        let mut out: Vec<f64> = (0..(RATE as f64 * LONG) as usize)
            .map(|i| {
                let now = i as f64 / RATE as f64;
                let sum: f64 = self
                    .notes()
                    .iter()
                    .filter(|n| now >= n.0)
                    .map(|&(from, pitch, fade)| {
                        let t = now - from;
                        // Soft mallet: the overtones die before the note itself.
                        let tone = (t * pitch * TAU).sin()
                            + 0.28 * (t * pitch * 2. * TAU).sin() * (-t * 18.).exp()
                            + 0.10 * (t * pitch * 4. * TAU).sin() * (-t * 40.).exp();
                        tone * (t / 0.005).min(1.) * (-t * fade).exp()
                    })
                    .sum();
                sum * ((LONG - now) / 0.05).min(1.)
            })
            .collect();
        let top = out.iter().fold(0f64, |a, b| a.max(b.abs()));
        out.iter_mut().for_each(|v| *v *= PEAK / top);
        out
    }
    /// A whole WAV file: mono, 16 bits.
    fn wav(self) -> Vec<u8> {
        let pcm: Vec<u8> = self.samples().iter().flat_map(|v| ((v * 32767.) as i16).to_le_bytes()).collect();
        let mut out = Vec::with_capacity(44 + pcm.len());
        out.extend(b"RIFF");
        out.extend((36 + pcm.len() as u32).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend((RATE as u32).to_le_bytes());
        out.extend((RATE as u32 * 2).to_le_bytes());
        out.extend(2u16.to_le_bytes());
        out.extend(16u16.to_le_bytes());
        out.extend(b"data");
        out.extend((pcm.len() as u32).to_le_bytes());
        out.extend(pcm);
        out
    }
    /// Returns at once. A new sound takes the place of the one playing.
    pub fn play(self) {
        use windows_sys::Win32::Media::Audio::*;
        // Windows reads the memory while it plays, so it has to stay.
        static READY: std::sync::OnceLock<Vec<Vec<u8>>> = std::sync::OnceLock::new();
        let all = READY.get_or_init(|| ALL.iter().map(|c| c.wav()).collect());
        unsafe {
            PlaySoundW(all[self as usize].as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chimes_are_short_and_soft() {
        std::fs::create_dir_all("target/qa").unwrap();
        for (i, cue) in ALL.into_iter().enumerate() {
            assert_eq!(cue as usize, i);
            let s = cue.samples();
            let top = s.iter().fold(0f64, |a, b| a.max(b.abs()));
            assert!((top - PEAK).abs() < 1e-9);
            // No click at either end.
            assert!(s[0].abs() < 0.001 && s.last().unwrap().abs() < 0.001, "{cue:?}");
            let wav = cue.wav();
            assert_eq!(wav.len(), 44 + s.len() * 2);
            std::fs::write(format!("target/qa/som-{cue:?}.wav"), wav).unwrap();
        }
    }
}
