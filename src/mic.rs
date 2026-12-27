//! Microphone: which one, whether it is captured, and how loud it is. A thread
//! of its own listens only while the microphone is on and someone needs it: the
//! level meter on screen or a running video session. Muting closes the device.
use std::{
    collections::VecDeque,
    error::Error,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard,
    },
    thread,
    time::{Duration, Instant},
};
use wasapi::*;

/// Samples at 48 kHz kept before the voice starts, against uneven delivery, and
/// the most that may wait: older ones are dropped so the voice is never late.
const PRIME: usize = 1440;
const LIMIT: usize = 4800;
/// Quietest sound the meter shows, in decibels below full scale.
const FLOOR: f32 = 50.;
/// Lights of the meter.
pub const LIGHTS: u32 = 16;
const SEP: char = '\n';

#[derive(Default)]
struct State {
    queue: VecDeque<f32>,
    primed: bool,
    level: f32,
    fault: bool,
}
/// Carries the voice from the microphone to the recorder.
#[derive(Clone, Default)]
pub struct Line(Arc<Mutex<State>>);
impl Line {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Forgets what was heard before a recording starts.
    pub fn flush(&self) {
        let mut s = self.lock();
        s.queue.clear();
        s.primed = false;
    }
    /// Adds the voice to stereo 32-bit float sound, on both sides.
    pub fn mix(&self, pcm: &mut [u8]) {
        let mut s = self.lock();
        if !s.primed && s.queue.len() < PRIME {
            return;
        }
        s.primed = true;
        for frame in pcm.chunks_exact_mut(8) {
            let Some(voice) = s.queue.pop_front() else {
                s.primed = false;
                return;
            };
            for side in frame.chunks_exact_mut(4) {
                let sound = f32::from_le_bytes([side[0], side[1], side[2], side[3]]);
                side.copy_from_slice(&(sound + voice).clamp(-1., 1.).to_le_bytes());
            }
        }
    }
    /// Checked under the lock, so nothing arrives after the microphone is muted.
    fn push(&self, voice: &[f32], stop: &AtomicBool) {
        let mut s = self.lock();
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let peak = voice.iter().fold(0f32, |m, v| m.max(v.abs()));
        let now = (1. + 20. * peak.max(1e-6).log10() / FLOOR).clamp(0., 1.);
        // Rises at once and falls slowly enough to be read.
        s.level = now.max(s.level - 1.4 * voice.len() as f32 / 48000.);
        s.fault = false;
        s.queue.extend(voice);
        if s.queue.len() > LIMIT {
            let old = s.queue.len() - PRIME;
            s.queue.drain(..old);
        }
    }
    fn fail(&self, stop: &AtomicBool) {
        let mut s = self.lock();
        if !stop.load(Ordering::Relaxed) {
            *s = State { fault: true, ..State::default() };
        }
    }
}

pub struct Mic {
    pub on: bool,
    /// Id and name of the chosen device; `None` follows the Windows default.
    pub device: Option<(String, String)>,
    /// What the open menu offers.
    list: Vec<(String, String)>,
    line: Line,
    stop: Option<Arc<AtomicBool>>,
    /// The current fault was already announced.
    pub told: bool,
    shown: u32,
}
impl Mic {
    /// Off until the user turns it on.
    pub fn new(prefs: &str, line: Line) -> Self {
        let mut rows = prefs.split(SEP).map(str::trim);
        let on = rows.next() == Some("1");
        let device = rows
            .next()
            .zip(rows.next())
            .filter(|(id, _)| !id.is_empty())
            .map(|(id, name)| (id.into(), name.into()));
        Self { on, device, list: vec![], line, stop: None, told: false, shown: 0 }
    }
    pub fn prefs(&self) -> String {
        let (id, name) = self.device.clone().unwrap_or_default();
        format!("{}{SEP}{id}{SEP}{name}", self.on as u8)
    }
    /// Opens or closes the device. Called after every event, so it must be cheap.
    pub fn listen(&mut self, want: bool) {
        if want && self.stop.is_none() {
            let stop = Arc::new(AtomicBool::new(false));
            self.stop = Some(stop.clone());
            let id = self.device.as_ref().map(|d| d.0.clone());
            let line = self.line.clone();
            thread::spawn(move || run(id, line, stop));
        } else if !want {
            if let Some(stop) = self.stop.take() {
                let mut s = self.line.lock();
                stop.store(true, Ordering::Relaxed);
                *s = State::default();
            }
        }
    }
    pub fn fault(&self) -> bool {
        self.line.lock().fault
    }
    /// Lights to turn on now.
    pub fn lights(&self) -> u32 {
        (self.line.lock().level * LIGHTS as f32).round() as u32
    }
    /// Whether the meter differs from the last time this was asked.
    pub fn moved(&mut self) -> bool {
        let now = self.lights();
        std::mem::replace(&mut self.shown, now) != now
    }
    /// Items of the device menu, after `first`, and the current one.
    pub fn menu(&mut self, first: &str) -> (Vec<(usize, String)>, usize) {
        self.list = devices();
        let current = self.device.as_ref();
        let active = current.map_or(Some(0), |d| {
            self.list.iter().position(|x| x.0 == d.0).map(|i| i + 1)
        });
        let names = self.list.iter().map(|d| d.1.clone());
        let items = std::iter::once(first.to_string()).chain(names).enumerate().collect();
        (items, active.unwrap_or(usize::MAX))
    }
    pub fn choose(&mut self, item: usize) {
        self.device = item.checked_sub(1).and_then(|i| self.list.get(i).cloned());
        // The next `listen` opens the new one.
        self.listen(false);
    }
    #[cfg(test)]
    pub fn pretend(&self, level: f32, fault: bool) {
        let mut s = self.line.lock();
        (s.level, s.fault) = (level, fault);
    }
}

/// Active microphones, as id and name. COM stays out of the window thread,
/// where the file dialogs need another mode.
fn devices() -> Vec<(String, String)> {
    let list = || -> Result<Vec<_>, Box<dyn Error>> {
        let all = DeviceCollection::new(&Direction::Capture)?;
        let mut out = vec![];
        for i in 0..all.get_nbr_devices()? {
            let d = all.get_device_at_index(i)?;
            if let (Ok(id), Ok(name)) = (d.get_id(), d.get_friendlyname()) {
                out.push((id, name));
            }
        }
        Ok(out)
    };
    let task = thread::spawn(move || {
        if initialize_mta().is_err() {
            return vec![];
        }
        let out = list().unwrap_or_default();
        deinitialize();
        out
    });
    task.join().unwrap_or_default()
}
/// Keeps the microphone open until told to stop, trying again if it is unplugged.
fn run(id: Option<String>, line: Line, stop: Arc<AtomicBool>) {
    if initialize_mta().is_err() {
        line.fail(&stop);
        return;
    }
    while !stop.load(Ordering::Relaxed) {
        if capture(id.as_deref(), &line, &stop).is_err() {
            line.fail(&stop);
            for _ in 0..10 {
                if !stop.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_millis(100));
                }
            }
        }
    }
    deinitialize();
}
fn find(id: Option<&str>) -> Result<Device, Box<dyn Error>> {
    let Some(id) = id else {
        return Ok(get_default_device(&Direction::Capture)?);
    };
    let all = DeviceCollection::new(&Direction::Capture)?;
    for i in 0..all.get_nbr_devices()? {
        let d = all.get_device_at_index(i)?;
        if d.get_id()? == id {
            return Ok(d);
        }
    }
    // Never another one instead: it would record what the user did not choose.
    Err("microphone not found".into())
}
/// Returns without error when stopped or when the Windows default changed.
fn capture(id: Option<&str>, line: &Line, stop: &AtomicBool) -> Result<(), Box<dyn Error>> {
    let device = find(id)?;
    let opened = device.get_id()?;
    let mut client = device.get_iaudioclient()?;
    // One channel: the voice stays in the middle even if the device uses one side.
    let fmt = WaveFormat::new(32, 32, &SampleType::Float, 48000, 1, None);
    let mode = StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 0 };
    client.initialize_client(&fmt, &Direction::Capture, &mode)?;
    let event = client.set_get_eventhandle()?;
    let input = client.get_audiocaptureclient()?;
    client.start_stream()?;
    let mut data = vec![0u8; 48000 * 4];
    let mut voice = Vec::with_capacity(4800);
    let mut checked = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        let _ = event.wait_for_event(50);
        while input.get_next_packet_size()?.unwrap_or(0) > 0 {
            let (frames, flags) = input.read_from_device(&mut data)?;
            if frames == 0 {
                break;
            }
            let bytes = &mut data[..frames as usize * 4];
            if flags.silent {
                bytes.fill(0);
            }
            voice.clear();
            voice.extend(bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])));
            line.push(&voice, stop);
        }
        if id.is_none() && checked.elapsed() > Duration::from_secs(2) {
            checked = Instant::now();
            if get_default_device(&Direction::Capture)?.get_id()? != opened {
                break;
            }
        }
    }
    client.stop_stream()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pcm(frames: usize, v: f32) -> Vec<u8> {
        std::iter::repeat_n(v.to_le_bytes(), frames * 2).flatten().collect()
    }
    fn read(b: &[u8]) -> Vec<f32> {
        b.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect()
    }
    #[test]
    fn voice_joins_the_sound() {
        let (line, go) = (Line::default(), AtomicBool::new(false));
        // Too little to start with: the sound passes untouched.
        line.push(&[0.25; 480], &go);
        let mut out = pcm(480, 0.5);
        line.mix(&mut out);
        assert!(read(&out).iter().all(|v| *v == 0.5));
        line.push(&[0.25; 960], &go);
        line.mix(&mut out);
        assert!(read(&out).iter().all(|v| *v == 0.75));
        // Never beyond full scale.
        let mut loud = pcm(480, 0.9);
        line.mix(&mut loud);
        assert!(read(&loud).iter().all(|v| *v == 1.));
        // The rest, then only the sound, and it waits again for enough voice.
        let mut out = pcm(600, 0.);
        line.mix(&mut out);
        let got = read(&out);
        assert!(got[..960].iter().all(|v| *v == 0.25) && got[960..].iter().all(|v| *v == 0.));
        assert!(!line.lock().primed);
        // A recorder that falls behind never makes the voice late.
        for _ in 0..100 {
            line.push(&[0.1; 480], &go);
            assert!(line.lock().queue.len() <= LIMIT);
        }
    }
    #[test]
    fn meter_and_mute() {
        let mut mic = Mic::new("", Line::default());
        assert!(!mic.on && mic.device.is_none(), "off by default");
        let stop = Arc::new(AtomicBool::new(false));
        mic.stop = Some(stop.clone());
        mic.line.push(&[1.; 480], &stop);
        assert_eq!(mic.lights(), LIGHTS);
        assert!(mic.moved() && !mic.moved());
        mic.line.push(&[0.; 480], &stop);
        let falling = mic.line.lock().level;
        assert!(falling < 1. && falling > 0.9);
        mic.listen(false);
        assert!(mic.lights() == 0 && mic.moved());
        // What the closing thread still delivers is ignored.
        mic.line.push(&[1.; 4800], &stop);
        assert!(mic.lights() == 0 && mic.line.lock().queue.is_empty());
    }
    #[test]
    fn choice_is_remembered() {
        let mut mic = Mic::new("", Line::default());
        mic.list = vec![("{id-1}".into(), "Microfone (USB)".into())];
        mic.on = true;
        mic.choose(1);
        let again = Mic::new(&mic.prefs(), Line::default());
        assert!(again.on && again.device == mic.device && again.device.is_some());
        mic.choose(0);
        assert!(Mic::new(&mic.prefs(), Line::default()).device.is_none());
        for broken in ["1", "0\n\n", "x\r\ny", "\n\n\n"] {
            assert!(Mic::new(broken, Line::default()).device.is_none());
        }
    }
    /// A made-up voice goes through the recorder's own loop and must come out
    /// whole, at the same volume, on both sides. The real microphone stays shut.
    #[test]
    #[ignore = "listens to the desktop sound for two seconds"]
    fn voice_reaches_the_recording() {
        let (line, stop) = (Line::default(), Arc::new(AtomicBool::new(false)));
        let (to, quit) = (line.clone(), stop.clone());
        let task = thread::spawn(move || {
            let mut out = Vec::new();
            crate::record::sound(None, to, crate::record::Epoch::now(), &mut out, quit).unwrap();
            out
        });
        let turn = std::f64::consts::TAU * 1000. / 48000.;
        let (start, go, mut sent) = (Instant::now(), AtomicBool::new(false), 0usize);
        while start.elapsed().as_millis() < 2000 {
            while sent < start.elapsed().as_millis() as usize * 48 {
                let tone: Vec<f32> = (sent..sent + 480).map(|i| ((i as f64 * turn).sin() * 0.25) as f32).collect();
                line.push(&tone, &go);
                sent += 480;
            }
            thread::sleep(Duration::from_millis(3));
        }
        stop.store(true, Ordering::Relaxed);
        let all = read(&task.join().unwrap());
        for side in 0..2 {
            // One second from the middle: a gap or a repeated piece would weaken it.
            let part = all.chunks_exact(2).map(|f| f[side] as f64).skip(24000).take(48000);
            let (mut x, mut y, mut n) = (0., 0., 0);
            for (i, v) in part.enumerate() {
                (x, y, n) = (x + v * (i as f64 * turn).sin(), y + v * (i as f64 * turn).cos(), n + 1);
            }
            let volume = x.hypot(y) * 2. / n as f64;
            println!("side {side}: {volume:.3} of 0.250 in {n} samples");
            assert!(n == 48000 && (0.22..0.28).contains(&volume));
        }
    }
    /// Only measures the level: nothing heard is kept.
    #[test]
    #[ignore = "opens the real microphone for two seconds"]
    fn live_microphone() {
        let at = Instant::now();
        let found = devices();
        println!("{} microphones in {} ms", found.len(), at.elapsed().as_millis());
        for d in std::iter::once(None).chain(found.into_iter().map(Some)) {
            let mut mic = Mic::new("1", Line::default());
            mic.device = d;
            mic.listen(true);
            let mut top = 0f32;
            for _ in 0..40 {
                thread::sleep(Duration::from_millis(50));
                top = top.max(mic.line.lock().level);
            }
            let (fault, queue) = (mic.fault(), mic.line.lock().queue.len());
            mic.listen(false);
            println!("{:?}: fault {fault}, level {top:.2}, {queue} samples", mic.device.map(|d| d.1));
            assert!(fault || queue > 0);
        }
    }
    #[test]
    #[ignore = "asks Windows for a microphone that does not exist"]
    fn missing_microphone() {
        let mut mic = Mic::new("1\n{nothing}\nX", Line::default());
        mic.listen(true);
        thread::sleep(Duration::from_millis(600));
        assert!(mic.fault());
        mic.listen(false);
        assert!(!mic.fault());
    }
}
