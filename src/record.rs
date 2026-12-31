//! One encoder session feeds both manual recordings and a bounded replay cache.
use super::*;
use gpu::{Kind, Plan, Way};
use std::{
    collections::VecDeque,
    io::{self, BufWriter, Read, Write},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
const HIDDEN: u32 = 0x08000000;
const PACKET: usize = 188;
type Res<T> = Result<T, String>;
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
/// The instant both sound and picture count from. FFmpeg only takes the first
/// picture some 300 ms after it starts, while the sound is already being kept:
/// without a common zero the sound plays that much later than the picture.
#[derive(Clone, Copy)]
pub struct Epoch {
    clock: Instant,
    unix: u128,
}
impl Epoch {
    pub fn now() -> Self {
        Self {
            clock: Instant::now(),
            unix: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_micros()),
        }
    }
}
pub const RESOLUTIONS: [u32; 4] = [720, 1080, 1440, 2160];
pub const BITRATES: [u32; 5] = [6, 12, 18, 24, 40];
/// Holds the longest replay at the highest rate, with room for its peaks. Only
/// what the chosen length needs is ever used.
const MAX_RING_BYTES: usize = 768 * 1024 * 1024;
#[derive(Clone)]
pub struct Config {
    pub ff: PathBuf,
    pub folder: PathBuf,
    pub seconds: u32,
    pub fps: u32,
    pub rate: u32,
    pub game: bool,
    pub pid: Option<u32>,
    pub res: u32,
    pub vbr: bool,
    /// Voice to add to the sound; silent while the microphone is off.
    pub mic: mic::Line,
    /// A drawn picture in place of the screen, to test an encoder.
    sample: bool,
    #[cfg(test)]
    pub pattern: bool,
    /// Encoder to test, instead of the best one.
    #[cfg(test)]
    pub only: Option<Kind>,
    /// Cards to pretend this computer has.
    #[cfg(test)]
    pub pretend: Option<Plan>,
}
impl Config {
    pub fn parse_prefs(text: &str) -> (u32, u32, u32, bool, u32, bool) {
        let mut fields = text
            .split_whitespace()
            .map(|x| x.parse::<u32>().unwrap_or(0));
        let seconds = fields
            .next()
            .filter(|n| (5..=120).contains(n))
            .unwrap_or(30);
        let fps = fields.next().filter(|n| [30, 60].contains(n)).unwrap_or(60);
        let rate = fields
            .next()
            .filter(|n| BITRATES.contains(n))
            .unwrap_or(12);
        let game = fields.next() == Some(1);
        let res = match fields.next() {
            Some(1) => 720,
            Some(n) if RESOLUTIONS.contains(&n) => n,
            _ => 1080,
        };
        // Up to 2.1.2 this field chose HEVC, which Windows cannot play by itself.
        let _ = fields.next();
        let vbr = fields.next() != Some(0);
        (seconds, fps, rate, game, res, vbr)
    }
    pub fn load(p: &Prefs) -> Self {
        let path = std::env::current_exe().unwrap();
        let video_dir = if path.with_file_name("SuitePrint.language").exists() {
            let mut dir = [0; 260];
            if unsafe {
                SHGetFolderPathW(
                    null_mut(),
                    CSIDL_MYVIDEO as _,
                    null_mut(),
                    0,
                    dir.as_mut_ptr(),
                )
            } == 0
            {
                PathBuf::from(from_buf(&dir)).join("Suite Print")
            } else {
                p.shots.join("Videos")
            }
        } else {
            path.with_file_name("Videos")
        };
        let text = fs::read_to_string(p.dir.join("video.txt")).unwrap_or_default();
        let (seconds, fps, rate, game, res, vbr) = Self::parse_prefs(&text);
        Self {
            ff: path.with_file_name("Media").join("ffmpeg.exe"),
            folder: video_dir,
            seconds,
            fps,
            rate,
            game,
            pid: None,
            res,
            vbr,
            mic: mic::Line::default(),
            sample: false,
            #[cfg(test)]
            pattern: false,
            #[cfg(test)]
            only: None,
            #[cfg(test)]
            pretend: None,
        }
    }
    pub fn dimensions(&self) -> (i32, i32) {
        match self.res {
            720 => (1280, 720),
            1440 => (2560, 1440),
            2160 => (3840, 2160),
            _ => (1920, 1080),
        }
    }
    pub fn res_label(&self) -> &'static str {
        match self.res {
            720 => "720p",
            1440 => "2K",
            2160 => "4K",
            _ => "1080p",
        }
    }
    pub fn estimate_mb(&self) -> (u32, u32) {
        let total_mbps = self.rate as f64 + 0.16;
        let disk_per_min = (total_mbps * 60.0 / 8.0).round().max(1.0) as u32;
        let ram = ((total_mbps * self.seconds as f64 / 8.0) * 1.15)
            .ceil()
            .max(1.0) as u32;
        (ram.min((MAX_RING_BYTES / (1024 * 1024)) as u32), disk_per_min)
    }
    pub fn prefs(&self) -> String {
        format!(
            "{} {} {} {} {} 0 {}",
            self.seconds,
            self.fps,
            self.rate,
            self.game as u8,
            self.res,
            self.vbr as u8
        )
    }
    fn encoder(&self, plan: &Plan, way: Way, screen: (i32, i32), offset: f64, epoch: Epoch) -> Command {
        let (w, h) = self.dimensions();
        let fps = self.fps;
        let mut source = format!(
            "ddagrab=output_idx={}:framerate={fps}:draw_mouse=1:dup_frames=1",
            plan.output
        );
        if self.sample {
            source = format!("testsrc2=s={w}x{h}:r={fps}:d=1,format=bgra,hwupload");
        }
        // Shift every picture by the time the first one took to arrive. The fps filter
        // below repeats that picture back to zero: `-shortest` stalls on a late start.
        let align = format!(",setpts='if(eq(N,0),st(0,max(0,(RTCTIME-{})/1000000/TB)),0);PTS+ld(0)'", epoch.unix);
        source += &align;
        // At native resolution Direct3D textures go straight into NVENC or AMF (zero-copy).
        // When scaling to 720p/2K/4K, fall back to fast_bilinear because ffmpeg's
        // scale_d3d11 rejects ddagrab texture pools on current Windows builds.
        let pixels = if way.kind == Kind::Cpu { "yuv420p" } else { "nv12" };
        if screen != (w, h) || !way.direct {
            source +=
                &format!(",hwdownload,format=bgra,scale={w}:{h}:flags=fast_bilinear,format={pixels}");
        }
        #[cfg(test)]
        if self.pattern {
            source = format!("testsrc2=s=640x480:r={fps},drawtext=fontfile='C\\:/Windows/Fonts/arial.ttf':text='%{{pts}}':fontsize=45:fontcolor=white:box=1:boxcolor=black:x=120:y=200,realtime,scale={w}:{h},format={pixels}") + &align;
        }
        let mut cmd = command(&self.ff);
        let target = format!("{}M", self.rate);
        let peak_mbps = (self.rate * 3 / 2).max(self.rate + 4);
        let peak = format!("{peak_mbps}M");
        let buf = format!("{}M", peak_mbps * 2);
        // The card that drives the main display captures it.
        let device = format!("d3d11va=dx:{}", plan.adapter);
        cmd.args(["-init_hw_device", &device, "-filter_hw_device", "dx"]);
        cmd.args([
            "-f",
            "f32le",
            "-ar",
            "48000",
            "-ac",
            "2",
            "-probesize",
            "32",
            "-analyzeduration",
            "0",
            "-i",
            "pipe:0",
            "-filter_complex",
            &format!("{source},fps={fps}:start_time=0,setsar=1[v]"),
            "-map",
            "[v]",
            "-map",
            "0:a",
        ]);
        let options = match (way.kind, self.vbr) {
            (Kind::Nvenc, true) => "h264_nvenc -preset p4 -tune hq -rc vbr -cq 23",
            (Kind::Nvenc, false) => "h264_nvenc -preset p3 -tune ll -rc cbr",
            (Kind::Amf, true) => "h264_amf -usage transcoding -quality balanced -profile:v high -rc vbr_peak",
            (Kind::Amf, false) => "h264_amf -usage transcoding -quality speed -profile:v high -rc cbr",
            // Quick Sync takes equal average and peak as a constant rate.
            (Kind::Qsv, true) => "h264_qsv -preset medium -profile:v high",
            (Kind::Qsv, false) => "h264_qsv -preset faster -profile:v high",
            (Kind::Windows, true) => "h264_mf -hw_encoding 1 -profile:v 100 -rate_control pc_vbr",
            (Kind::Windows, false) => "h264_mf -hw_encoding 1 -profile:v 100 -rate_control cbr",
            (Kind::Cpu, _) => "libopenh264 -profile:v high -rc_mode bitrate -slices 4",
        };
        cmd.arg("-c:v").args(options.split(' ')).args(["-b:v", &target]);
        if self.vbr {
            cmd.args(["-maxrate", &peak, "-bufsize", &buf]);
        } else if way.kind != Kind::Nvenc {
            cmd.args(["-maxrate", &target, "-bufsize", &target]);
        }
        if way.kind != Kind::Nvenc {
            // A clip may start at any keyframe, so each one carries the headers.
            // NVENC already does it by itself.
            cmd.args(["-bsf:v", "dump_extra=freq=keyframe"]);
        }
        cmd.args([
            "-bf",
            "0",
            "-g",
            &fps.to_string(),
            "-c:a",
            "aac",
            "-b:a",
            "160k",
            "-shortest",
            "-output_ts_offset",
            &format!("{offset:.4}"),
            "-mpegts_start_pid",
            "256",
            "-mpegts_pmt_start_pid",
            "4096",
            "-muxdelay",
            "0",
            "-flush_packets",
            "1",
            "-f",
            "mpegts",
            "pipe:1",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        cmd
    }
}
/// Encodes half a second of a drawn picture, in silence and in memory only. The
/// screen is never looked at: the user has not asked to record yet.
pub fn works(cfg: &Config, plan: &Plan, way: Way) -> bool {
    let cfg = Config { sample: true, ..cfg.clone() };
    let Ok(mut child) = cfg.encoder(plan, way, cfg.dimensions(), 0., Epoch::now()).stderr(Stdio::null()).spawn() else {
        return false;
    };
    let mut pipe = child.stdin.take().unwrap();
    let feed = thread::spawn(move || {
        let _ = pipe.write_all(&vec![0; 48000 / 2 * 8]);
    });
    let mut output = child.stdout.take().unwrap();
    let read = thread::spawn(move || {
        let mut data = vec![];
        let _ = output.read_to_end(&mut data);
        data
    });
    let begun = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if begun.elapsed() < Duration::from_secs(8) => thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    let _ = feed.join();
    let data = read.join().unwrap_or_default();
    let mut ring = Ring::default();
    status && ring.push(&data, 5, cfg.fps, &mut None).is_ok() && !ring.chunks.is_empty()
}
fn command(ff: &Path) -> Command {
    let mut c = Command::new(ff);
    c.creation_flags(HIDDEN).args([
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostats",
        "-n",
    ]);
    c
}
pub enum Action {
    Set(bool, bool),
    /// Holds the recording, or lets it go on. The replay does not stop.
    Pause(bool),
    Clip,
    Exit,
}
pub enum Event {
    Ready,
    /// The recording goes on after a pause, since this instant.
    Resumed(Instant),
    Buffer(u32, u32),
    Saved(PathBuf),
    Info(String),
    Fail(String),
    /// The recording could not go on; the replay does.
    Lost(String),
    Stopped,
}
pub struct Job {
    pub tx: Sender<Action>,
    pub rx: Receiver<Event>,
    pub handle: JoinHandle<()>,
}
pub fn start(cfg: Config, rec: bool, replay: bool) -> Job {
    let (tx, input) = mpsc::channel();
    let (notify, rx) = mpsc::channel();
    let handle = thread::spawn(move || {
        if let Err(e) = run(cfg, rec, replay, input, notify.clone()) {
            let _ = notify.send(Event::Fail(e));
        }
        let _ = notify.send(Event::Stopped);
    });
    Job { tx, rx, handle }
}

pub fn sound(
    pid: Option<u32>,
    mic: mic::Line,
    epoch: Epoch,
    mut pipe: impl Write,
    stop: Arc<AtomicBool>,
) -> Result<(), Box<dyn std::error::Error>> {
    use wasapi::*;
    initialize_mta().ok()?;
    let mut client = if let Some(pid) = pid {
        AudioClient::new_application_loopback_client(pid, true)?
    } else {
        // Everything but this process, so that its own chimes stay out of the
        // video. A Windows without this mode records them too.
        match AudioClient::new_application_loopback_client(std::process::id(), false) {
            Ok(client) => client,
            Err(_) => get_default_device(&Direction::Render)?.get_iaudioclient()?,
        }
    };
    let fmt = WaveFormat::new(32, 32, &SampleType::Float, 48000, 2, None);
    client.initialize_client(
        &fmt,
        &Direction::Capture,
        &StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: 0,
        },
    )?;
    let event = client.set_get_eventhandle()?;
    let capture = client.get_audiocaptureclient()?;
    client.start_stream()?;
    let mut data = vec![0u8; 48000 * 8];
    let mut gap = [0u8; 3840];
    let base = epoch.clock;
    let elapsed = || (base.elapsed().as_micros() * 48 / 1000) as u64;
    // Silence for the time it took to get here, so that the first sound falls
    // at the moment it was heard.
    let mut sent = elapsed();
    pipe.write_all(&vec![0u8; sent as usize * 8])?;
    mic.flush();
    while !stop.load(Ordering::Relaxed) {
        let _ = event.wait_for_event(20);
        // WASAPI may deliver no packets while the render device is idle. Advance
        // the PCM clock with silence, keeping a small allowance for device jitter.
        let now = elapsed();
        while capture.get_next_packet_size()?.unwrap_or(0) > 0 {
            let (frames, flags) = capture.read_from_device(&mut data)?;
            if frames == 0 {
                break;
            }
            let n = frames as usize * 8;
            if flags.silent {
                data[..n].fill(0);
            }
            if sent < now + 2400 {
                mic.mix(&mut data[..n]);
                pipe.write_all(&data[..n])?;
                sent += frames as u64;
            }
        }
        while sent + 1920 < now {
            gap.fill(0);
            mic.mix(&mut gap);
            pipe.write_all(&gap)?;
            sent += 480;
        }
    }
    client.stop_stream()?;
    Ok(())
}

struct Encoder {
    child: Child,
    stop: Arc<AtomicBool>,
    feed: JoinHandle<Res<()>>,
    errors: JoinHandle<String>,
    output: Receiver<Vec<u8>>,
    reader: Option<JoinHandle<()>>,
    name: &'static str,
}
impl Encoder {
    fn open(cfg: &Config, plan: &Plan, way: Way, screen: (i32, i32), offset: f64) -> Res<Self> {
        let epoch = Epoch::now();
        let mut child = cfg
            .encoder(plan, way, screen, offset, epoch)
            .spawn()
            .map_err(|e| format!("FFmpeg: {e}"))?;
        let pipe = child.stdin.take().unwrap();
        let mut output = child.stdout.take().unwrap();
        let mut log = child.stderr.take().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let quit = stop.clone();
        let (pid, mic) = (cfg.pid, cfg.mic.clone());
        let feed = thread::spawn(move || sound(pid, mic, epoch, pipe, quit).map_err(err));
        let errors = thread::spawn(move || {
            let mut last = VecDeque::new();
            let mut buf = [0; 2048];
            while let Ok(n) = log.read(&mut buf) {
                if n == 0 {
                    break;
                }
                last.extend(&buf[..n]);
                if last.len() > 4096 {
                    last.drain(..last.len() - 4096);
                }
            }
            String::from_utf8_lossy(last.make_contiguous()).to_string()
        });
        let (tx, rx) = mpsc::sync_channel(12);
        let reader = thread::spawn(move || {
            let mut buf = [0u8; 32768];
            // A Windows pipe can split an encoded frame at any byte. Hand off
            // only at PES boundaries so clipping during a keyframe is safe.
            let mut bytes = Vec::with_capacity(65536);
            let mut cursor = 0;
            while let Ok(n) = output.read(&mut buf) {
                if n == 0 {
                    if !bytes.is_empty() {
                        let _ = tx.send(bytes);
                    }
                    return;
                }
                bytes.extend_from_slice(&buf[..n]);
                while cursor + PACKET <= bytes.len() {
                    let p = &bytes[cursor..cursor + PACKET];
                    if p[0] != 0x47 || bytes.len() > 16 * 1024 * 1024 {
                        return;
                    }
                    if cursor > 0 && p[1] & 0x5f == 0x41 && p[2] == 0 {
                        let tail = bytes.split_off(cursor);
                        if tx.send(std::mem::replace(&mut bytes, tail)).is_err() {
                            return;
                        }
                        cursor = 0;
                    }
                    cursor += PACKET;
                }
            }
        });
        Ok(Self {
            child,
            stop,
            feed,
            errors,
            output: rx,
            reader: Some(reader),
            name: way.kind.name(),
        })
    }
    fn close(mut self) -> String {
        self.stop.store(true, Ordering::Relaxed);
        drop(self.output);
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
        if let Some(j) = self.reader.take() {
            let _ = j.join();
        }
        let log = self.errors.join().unwrap_or_default();
        let audio = self
            .feed
            .join()
            .unwrap_or_else(|_| Err("WASAPI".into()))
            .err()
            .unwrap_or_default();
        if !audio.is_empty() && !audio.contains("109") && !audio.contains("232") {
            format!("WASAPI: {audio}")
        } else {
            format!(
                "{} / DXGI: {}",
                self.name,
                log.lines()
                    .find(|s| !s.contains("DTS"))
                    .unwrap_or("sem quadros")
            )
        }
    }
}

// MPEG-TS is carried only inside the app. Keep PAT/PMT and complete GOPs
// starting at random-access H.264 frames, never raw screen images.
#[derive(Default)]
struct Ring {
    pat: Vec<u8>,
    pmt: Vec<u8>,
    chunks: VecDeque<(u64, Arc<Vec<u8>>)>,
    end: u64,
    last_pts: Option<u64>,
    frames: u32,
    bytes: usize,
    partial: Vec<u8>,
    /// Why the recording that was being written had to end.
    lost: Option<(io::Error, PathBuf)>,
}
const HZ: u64 = 90000;
// MPEG-TS presentation timestamps wrap after 2^33 ticks.
const WRAP: u64 = (1 << 33) - 1;
/// Where the payload of a packet begins.
fn payload(packet: &[u8]) -> usize {
    4 + if packet[3] & 32 != 0 { packet[4] as usize + 1 } else { 0 }
}
/// Whether `a` comes before `b`, on a clock that starts over.
fn before(a: u64, b: u64) -> bool {
    a.wrapping_sub(b) & WRAP > WRAP / 2
}
/// Moves every time in a packet back by `shift`.
fn retime(p: &mut [u8], shift: u64) {
    // The clock of the stream: 33 bits, apart from the times of the pictures.
    if p[3] & 32 != 0 && p[4] >= 7 && p[5] & 16 != 0 {
        let c = &mut p[6..11];
        let t = (c[0] as u64) << 25 | (c[1] as u64) << 17 | (c[2] as u64) << 9 | (c[3] as u64) << 1 | (c[4] >> 7) as u64;
        let t = t.wrapping_sub(shift) & WRAP;
        (c[0], c[1], c[2], c[3]) = ((t >> 25) as u8, (t >> 17) as u8, (t >> 9) as u8, (t >> 1) as u8);
        c[4] = c[4] & 0x7f | (t as u8 & 1) << 7;
    }
    if p[1] & 64 == 0 || pts(p).is_none() {
        return;
    }
    let from = payload(p);
    // The time to show, and the time to decode when it is another.
    let both = p[from + 7] & 64 != 0 && p[from + 8] >= 10;
    for at in [Some(from + 9), both.then_some(from + 14)].into_iter().flatten() {
        let Some(b) = p.get_mut(at..at + 5) else { return };
        let t = time(b).wrapping_sub(shift) & WRAP;
        b[0] = b[0] & 0xf1 | (t >> 29) as u8 & 14;
        b[1] = (t >> 22) as u8;
        b[2] = (t >> 14) as u8 & 0xfe | 1;
        b[3] = (t >> 7) as u8;
        b[4] = (t << 1) as u8 | 1;
    }
}
fn time(p: &[u8]) -> u64 {
    ((p[0] as u64 & 14) << 29) | ((p[1] as u64) << 22) | ((p[2] as u64 & 254) << 14) | ((p[3] as u64) << 7) | (p[4] as u64 >> 1)
}
fn pts(packet: &[u8]) -> Option<u64> {
    let offset = payload(packet);
    let pes = packet.get(offset..offset + 14)?;
    if !pes.starts_with(&[0, 0, 1]) || pes[7] & 128 == 0 || pes[8] < 5 {
        return None;
    }
    Some(time(&pes[9..]))
}
struct Snapshot {
    blocks: Vec<Arc<Vec<u8>>>,
    preroll: u64,
}
impl Ring {
    fn clear(&mut self) {
        self.chunks.clear();
        self.end = 0;
        self.last_pts = None;
        self.frames = 0;
        self.bytes = 0;
    }
    fn push(
        &mut self,
        data: &[u8],
        max: u32,
        fps: u32,
        out: &mut Option<Recording>,
    ) -> io::Result<()> {
        let mut all = std::mem::take(&mut self.partial);
        all.extend_from_slice(data);
        let mut packets = all.chunks_exact(PACKET);
        for p in &mut packets {
            if p[0] != 0x47 {
                return Err(io::Error::other("MPEG-TS"));
            }
            let pid = ((p[1] as u16 & 31) << 8) | p[2] as u16;
            if pid == 0 {
                self.pat = p.to_vec();
            }
            if pid == 4096 {
                self.pmt = p.to_vec();
            }
            let first = pid == 256 && p[1] & 64 != 0;
            let key = first && p[3] & 32 != 0 && p[4] > 0 && p[5] & 64 != 0;
            let opens = key && !self.pat.is_empty() && !self.pmt.is_empty();
            match out.as_mut().map_or(Take::Nothing, |f| f.admit(p, pid, opens, HZ / fps as u64)) {
                Take::Nothing => {}
                Take::Packet(p) => self.save(out, &[&p]),
                Take::Opening(p) => {
                    let head = [self.pat.as_slice(), self.pmt.as_slice()].concat();
                    self.save(out, &[&head, &p]);
                }
            }
            if first {
                if opens {
                    let head = [self.pat.as_slice(), self.pmt.as_slice()].concat();
                    if max > 0 {
                        self.frames = 0;
                        self.bytes += head.len();
                        self.chunks.push_back((self.end, Arc::new(head)));
                    }
                }
                if max > 0 && !self.chunks.is_empty() {
                    let tick = HZ / fps as u64;
                    let current = pts(p);
                    let delta = current
                        .zip(self.last_pts)
                        .map(|(now, prev)| now.wrapping_sub(prev) & ((1 << 33) - 1))
                        .filter(|d| *d > 0 && *d < 60 * HZ)
                        .unwrap_or(tick);
                    self.last_pts = current;
                    self.end += delta;
                    if key {
                        self.chunks.back_mut().unwrap().0 = self.end.saturating_sub(tick);
                    }
                    // Evict on every frame. Retain just the one preceding keyframe
                    // needed for decoding the start of the requested interval.
                    let from = self.end.saturating_sub(max as u64 * HZ);
                    while self.chunks.len() > 1
                        && (self.chunks[1].0 <= from || self.bytes > MAX_RING_BYTES)
                    {
                        self.bytes -= self.chunks.pop_front().unwrap().1.len();
                    }
                }
                self.frames = self.frames.saturating_add(1);
            }
            if max > 0 {
                if let Some((_, buf)) = self.chunks.back_mut() {
                    if self.frames > fps * 4 || buf.len() > 32 * 1024 * 1024 {
                        return Err(io::Error::other("Vídeo: intervalo de quadros inválido"));
                    }
                    Arc::make_mut(buf).extend_from_slice(p);
                    self.bytes += PACKET;
                }
            }
        }
        self.partial = packets.remainder().to_vec();
        Ok(())
    }
    /// Writes to the recording. A full disk ends only the recording: what is in
    /// memory, and the part already on disk, are still worth keeping.
    fn save(&mut self, out: &mut Option<Recording>, parts: &[&[u8]]) {
        let Some(f) = out.as_mut() else { return };
        if let Err(e) = parts.iter().try_for_each(|p| f.writer.write_all(p)) {
            self.lost = out.take().map(|f| (e, f.path));
        }
    }
    fn snapshot(&self, seconds: u32) -> Snapshot {
        let from = self.end.saturating_sub(seconds as u64 * HZ);
        let first = self.chunks.front().map_or(from, |b| b.0);
        Snapshot {
            blocks: self.chunks.iter().map(|b| b.1.clone()).collect(),
            preroll: from.saturating_sub(first),
        }
    }
    fn duration(&self, _fps: u32) -> u32 {
        self.chunks
            .front()
            .map_or(0, |b| ((self.end - b.0) / HZ) as u32)
    }
}
fn filename(cfg: &Config, clip: bool) -> PathBuf {
    let mut t = unsafe { zeroed() };
    unsafe {
        GetLocalTime(&mut t);
    }
    let prefix = if clip { "Clip" } else { "Video" };
    cfg.folder.join(format!(
        "{prefix}-{:04}-{:02}-{:02}_{:02}-{:02}-{:02}-{:03}.mp4",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
    ))
}
/// What a recording takes of the stream now.
#[derive(Clone, Copy, PartialEq)]
enum Flow {
    /// Nothing until the next whole picture.
    Wait,
    Run,
    Paused,
}
/// What to write of a packet.
enum Take {
    Nothing,
    Packet([u8; PACKET]),
    /// It starts a stretch of the file, so the tables go before it.
    Opening([u8; PACKET]),
}
struct Recording {
    path: PathBuf,
    writer: Box<dyn Write>,
    started: bool,
    flow: Flow,
    /// Taken from every time, so that a pause leaves no hole in the file.
    shift: u64,
    /// Where the picture and the sound already written end, in the file.
    end: [u64; 2],
    /// Where the picture ended in the stream: the sound goes up to here.
    until: Option<u64>,
    /// Where it went on after a pause: the sound starts here.
    from: Option<u64>,
    /// Whether the rest of the current piece of picture and sound is wanted.
    keep: [bool; 2],
    /// Asked to go on, and it did: to be told once.
    asked: bool,
    resumed: bool,
}
impl Recording {
    fn pause(&mut self, on: bool) {
        if on {
            self.flow = Flow::Paused;
        } else if self.flow == Flow::Paused {
            (self.flow, self.asked) = (Flow::Wait, true);
        }
    }
    /// Decides what to do with a packet; `key` is one a stretch can start at. The
    /// stream comes in order of time, so cutting it here cuts picture and sound at
    /// the same moment, and the next stretch is moved back to where this one ended.
    fn admit(&mut self, p: &[u8], pid: u16, key: bool, tick: u64) -> Take {
        let now = if p[1] & 64 != 0 { Some(pts(p)) } else { None };
        let mut opening = false;
        let keep = match (pid, now) {
            (256, Some(now)) => {
                if self.flow == Flow::Wait && key {
                    if let (true, Some(now)) = (self.started, now) {
                        let [picture, sound] = self.end;
                        let next = if before(picture, sound) { sound } else { picture };
                        self.shift = now.wrapping_sub(next) & WRAP;
                        self.from = Some(now);
                    }
                    self.resumed |= std::mem::take(&mut self.asked);
                    (self.started, self.flow, opening) = (true, Flow::Run, true);
                }
                self.keep[0] = self.flow == Flow::Run;
                if let (true, Some(now)) = (self.keep[0], now) {
                    self.until = Some(now + tick & WRAP);
                    self.end[0] = (now + tick).wrapping_sub(self.shift) & WRAP;
                }
                self.keep[0]
            }
            (257, Some(now)) => {
                let now = now.unwrap_or(0);
                self.keep[1] = self.started
                    && match self.flow {
                        Flow::Run => self.from.is_none_or(|from| !before(now, from)),
                        _ => self.until.is_some_and(|until| before(now, until)),
                    };
                if self.keep[1] {
                    if self.flow == Flow::Run {
                        // Told apart once; hours later the clock wraps around.
                        self.from = None;
                    }
                    // 1024 samples of sound at a time.
                    self.end[1] = (now + 1920).wrapping_sub(self.shift) & WRAP;
                }
                self.keep[1]
            }
            (256 | 257, None) => self.keep[pid as usize - 256],
            _ => self.started && self.flow == Flow::Run,
        };
        if !keep {
            return Take::Nothing;
        }
        let mut out = [0; PACKET];
        out.copy_from_slice(p);
        if self.shift != 0 {
            retime(&mut out, self.shift);
        }
        if opening { Take::Opening(out) } else { Take::Packet(out) }
    }
    fn new(cfg: &Config) -> Res<Self> {
        let path = filename(cfg, false).with_extension("ts");
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(err)?;
        }
        let file = fs::File::create_new(&path).map_err(trouble)?;
        Ok(Self::to(path, Box::new(BufWriter::with_capacity(256 * 1024, file))))
    }
    fn to(path: PathBuf, writer: Box<dyn Write>) -> Self {
        Self {
            path,
            writer,
            started: false,
            flow: Flow::Wait,
            shift: 0,
            end: [0; 2],
            until: None,
            from: None,
            keep: [false; 2],
            asked: false,
            resumed: false,
        }
    }
}
fn export(ff: &Path, path: PathBuf, stream: Option<Snapshot>) -> Res<PathBuf> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(err)?;
    }
    let mp4 = path.with_extension("mp4");
    let tmp = mp4.with_extension("partial.mp4");
    let mut cmd = command(ff);
    if let Some(clip) = &stream {
        cmd.args(["-f", "mpegts", "-i", "pipe:0"])
            .stdin(Stdio::piped());
        // Hide the decoder preroll via an MP4 edit list; avoid re-encoding.
        cmd.args([
            "-output_ts_offset",
            &format!("{:.9}", -(clip.preroll as f64) / HZ as f64),
            "-avoid_negative_ts",
            "disabled",
            "-use_editlist",
            "1",
        ]);
    } else {
        cmd.arg("-i")
            .arg(&path)
            .args(["-avoid_negative_ts", "make_zero"]);
    }
    cmd.args([
        "-map",
        "0:v:0",
        "-map",
        "0:a:0",
        "-c",
        "copy",
        "-bsf:a",
        "aac_adtstoasc",
        "-movflags",
        "+faststart",
    ]);
    cmd.arg(&tmp)
        .stderr(Stdio::piped())
        .stdout(Stdio::null());
    let mut task = cmd.spawn().map_err(err)?;
    let writing = stream.map(|blocks| {
        let mut stdin = task.stdin.take().unwrap();
        thread::spawn(move || {
            blocks
                .blocks
                .iter()
                .try_for_each(|bytes| stdin.write_all(bytes))
        })
    });
    let output = task.wait_with_output().map_err(err)?;
    let ok = writing.is_none_or(|j| j.join().is_ok_and(|r| r.is_ok()));
    if !output.status.success() || !ok {
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "MP4: {}",
            String::from_utf8_lossy(&output.stderr)
                .lines()
                .next()
                .unwrap_or("erro")
        ));
    }
    fs::rename(&tmp, &mp4).map_err(err)?;
    if path.extension().is_some_and(|s| s == "ts") {
        let _ = fs::remove_file(path);
    }
    Ok(mp4)
}

/// `Video-YYYY-MM-DD_HH-MM-SS-mmm.ts`, as `filename` writes it.
fn left_by_crash(name: &str) -> bool {
    const SHAPE: &[u8] = b"Video-####-##-##_##-##-##-###.ts";
    let b = name.as_bytes();
    b.len() == SHAPE.len()
        && b.iter().zip(SHAPE).all(|(&c, &s)| match s {
            b'#' => c.is_ascii_digit(),
            _ => c == s,
        })
}
/// Finishes the `.ts` files a crash or power cut left behind. The folder is listed
/// now, before any recording can start, so a new file is never taken for one.
pub fn recover(ff: PathBuf, folder: PathBuf) {
    let Ok(entries) = fs::read_dir(&folder) else {
        return;
    };
    let found: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(left_by_crash)
                && p.is_file()
                && fs::metadata(p).is_ok_and(|m| m.len() > 0)
                && !p.with_extension("mp4").exists()
        })
        .collect();
    if found.is_empty() {
        return;
    }
    // A failed export leaves its .ts in place.
    thread::spawn(move || {
        for path in found {
            // Cut off halfway, it would make FFmpeg refuse to write again.
            let _ = fs::remove_file(path.with_extension("partial.mp4"));
            let _ = export(&ff, path, None);
        }
    });
}
fn finish(
    mut rec: Recording,
    cfg: &Config,
    workers: &mut Vec<JoinHandle<()>>,
    notify: &Sender<Event>,
) -> Res<()> {
    // Cancelled before the first frame: nothing to keep.
    if !rec.started {
        drop(rec.writer);
        let _ = fs::remove_file(rec.path);
        return Ok(());
    }
    rec.writer
        .flush()
        .map_err(|e| format!("{e} • original: {}", rec.path.display()))?;
    drop(rec.writer);
    let tx = notify.clone();
    let ff = cfg.ff.clone();
    workers.push(thread::spawn(move || {
        let result = export(&ff, rec.path.clone(), None);
        let _ = tx.send(match result {
            Ok(p) => Event::Saved(p),
            Err(e) => Event::Fail(format!("{e} • original: {}", rec.path.display())),
        });
    }));
    Ok(())
}
/// What to tell when a file cannot be written.
fn trouble(e: io::Error) -> String {
    if e.kind() == io::ErrorKind::StorageFull {
        "Disco cheio. A gravação parou.".into()
    } else {
        e.to_string()
    }
}
fn screen() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }
}
fn run(
    cfg: Config,
    manual: bool,
    mut replay: bool,
    input: Receiver<Action>,
    notify: Sender<Event>,
) -> Res<()> {
    if cfg.game && cfg.pid.is_none() {
        return Err("Selecione o jogo ou use o atalho nele.".into());
    }
    fs::create_dir_all(&cfg.folder).map_err(err)?;
    let mut workers: Vec<JoinHandle<()>> = vec![];
    let mut ring = Ring::default();
    let mut out = None;
    if manual {
        match Recording::new(&cfg) {
            Ok(f) => out = Some(f),
            Err(e) if replay => {
                let _ = notify.send(Event::Lost(e));
            }
            Err(e) => return Err(e),
        }
    }
    let mut size = screen();
    let clock = Instant::now();
    let mut ready = false;
    let mut previous = 0;
    let mut retries = 0;
    let mut health = Instant::now();
    #[cfg(not(test))]
    let plan = gpu::plan();
    #[cfg(test)]
    let plan = {
        let mut plan = cfg.pretend.clone().unwrap_or_else(gpu::plan);
        plan.ways.retain(|w| cfg.only.is_none_or(|kind| w.kind == kind));
        plan
    };
    let mut ways = plan.ways.clone().into_iter();
    let mut way = ways.next().ok_or("Sem codificador de vídeo.")?;
    // The first refusal says more than the one of the last resort.
    let mut refusal = None;
    let result = 'session: loop {
        let enc = match Encoder::open(&cfg, &plan, way, size, clock.elapsed().as_secs_f64()) {
            Ok(e) => e,
            Err(e) => break Err(e),
        };
        let opened = Instant::now();
        let mut last = Instant::now();
        let mut stopping = None;
        let mut changed = false;
        let mut failure = None;
        loop {
            workers.retain(|j| !j.is_finished());
            if stopping.is_none() {
                let probe = health.elapsed() >= Duration::from_millis(250);
                if probe {
                    health = Instant::now();
                }
                if probe && cfg.pid.is_some_and(|pid| !alive(pid)) {
                    let _ =
                        notify.send(Event::Info("Jogo encerrado. Captura interrompida.".into()));
                    stopping = Some(Instant::now());
                }
                while let Ok(cmd) = input.try_recv() {
                    match cmd {
                        Action::Exit => {
                            stopping = Some(Instant::now());
                            break;
                        }
                        Action::Set(rec, buffer) => {
                            if !rec && !buffer {
                                stopping = Some(Instant::now());
                                break;
                            }
                            replay = buffer;
                            if !buffer {
                                ring.clear();
                                previous = 0;
                            }
                            if rec && out.is_none() {
                                match Recording::new(&cfg) {
                                    Ok(f) => out = Some(f),
                                    Err(e) => {
                                        let _ = notify.send(Event::Lost(e));
                                        if !replay {
                                            stopping = Some(Instant::now());
                                            break;
                                        }
                                    }
                                }
                            } else if !rec {
                                if let Some(f) = out.take() {
                                    if let Err(e) = finish(f, &cfg, &mut workers, &notify) {
                                        let _ = notify.send(Event::Fail(e));
                                    }
                                }
                            }
                        }
                        Action::Pause(on) => {
                            if let Some(f) = &mut out {
                                f.pause(on);
                            }
                        }
                        Action::Clip => {
                            if !replay || ring.chunks.is_empty() {
                                let _ =
                                    notify.send(Event::Info("Replay ainda sem quadros.".into()));
                                continue;
                            }
                            if workers.len() >= 2 {
                                let _ =
                                    notify.send(Event::Info("Aguarde o clipe anterior.".into()));
                                continue;
                            }
                            let snapshot = ring.snapshot(cfg.seconds);
                            let path = filename(&cfg, true);
                            let ff = cfg.ff.clone();
                            let tx = notify.clone();
                            workers.push(thread::spawn(move || {
                                let _ = tx.send(match export(&ff, path, Some(snapshot)) {
                                    Ok(p) => Event::Saved(p),
                                    Err(e) => Event::Fail(e),
                                });
                            }));
                        }
                    }
                }
                if probe && screen() != size {
                    changed = true;
                    break;
                }
            }
            if let Some(when) = stopping {
                enc.stop.store(true, Ordering::Relaxed);
                if when.elapsed() > Duration::from_secs(2) {
                    break;
                }
            }
            match enc.output.recv_timeout(Duration::from_millis(30)) {
                Ok(data) => {
                    last = Instant::now();
                    if let Err(e) = ring.push(
                        &data,
                        if replay { cfg.seconds } else { 0 },
                        cfg.fps,
                        &mut out,
                    ) {
                        failure = Some(err(e));
                        break;
                    }
                    if out.as_mut().is_some_and(|f| std::mem::take(&mut f.resumed)) {
                        let _ = notify.send(Event::Resumed(Instant::now()));
                    }
                    if let Some(e) = ring.lost.take() {
                        // The part on disk becomes a video when the app opens again.
                        let _ = notify.send(Event::Lost(format!("{} • original: {}", trouble(e.0), e.1.display())));
                        if !replay {
                            stopping.get_or_insert(Instant::now());
                        }
                    }
                    if !ready
                        && (out.as_ref().is_some_and(|r| r.started) || !ring.chunks.is_empty())
                    {
                        ready = true;
                        let _ = notify.send(Event::Ready);
                    }
                    let available = ring.duration(cfg.fps).min(cfg.seconds);
                    let elapsed = (ring.end / HZ) as u32;
                    if previous != elapsed {
                        previous = elapsed;
                        let _ = notify.send(Event::Buffer(available, elapsed));
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(_) => {
                    if stopping.is_none()
                        && (enc.feed.is_finished() || last.elapsed() > Duration::from_secs(5))
                    {
                        break;
                    }
                }
            }
        }
        let why = enc.close();
        if let Some(e) = failure {
            break 'session Err(e);
        }
        if stopping.is_some() {
            break 'session Ok(());
        }
        // A long-lived encoder means the trouble is over: start counting again.
        if opened.elapsed() >= Duration::from_secs(20) {
            retries = 0;
        }
        if changed || screen() != size || ready && retries < 5 && !why.starts_with("WASAPI") {
            retries += 1;
            if retries > 10 {
                break Err(why);
            }
            thread::sleep(Duration::from_millis((180 * retries).min(1500) as u64));
            size = screen();
            ring.partial.clear();
            ring.pat.clear();
            ring.pmt.clear();
            continue;
        }
        // An encoder that never gave a picture gives way to the next one. When the
        // capture itself or the sound is at fault, another encoder would not help.
        if !ready && !why.starts_with("WASAPI") && !why.contains("ddagrab") {
            refusal.get_or_insert(why.clone());
            if let Some(next) = ways.next() {
                way = next;
                ring.partial.clear();
                ring.pat.clear();
                ring.pmt.clear();
                continue;
            }
        }
        break Err(refusal.unwrap_or(why));
    };
    if let Some(f) = out {
        if let Err(e) = finish(f, &cfg, &mut workers, &notify) {
            // It names the kept file, so it goes out even when the session failed too.
            let _ = notify.send(Event::Fail(e));
        }
    }
    for j in workers {
        let _ = j.join();
    }
    result
}
pub fn alive(pid: u32) -> bool {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut code = 0;
        let ok = GetExitCodeProcess(h, &mut code) != 0 && code == 259;
        CloseHandle(h);
        ok
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A power cut in the middle of a recording: cut file, half-written MP4.
    #[test]
    fn crash_recovery_makes_the_video() {
        let ff = std::env::current_dir().unwrap().join("Media/ffmpeg.exe");
        let dir = std::env::temp_dir().join(format!("suite-print-recover-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let ts = dir.join("Video-2026-12-28_18-36-05-123.ts");
        let made = command(&ff)
            .args(["-f", "lavfi", "-i", "testsrc=size=320x180:rate=30", "-f", "lavfi", "-i", "sine", "-t", "3"])
            .args(["-c:v", "libopenh264", "-g", "30", "-pix_fmt", "yuv420p", "-c:a", "aac", "-f", "mpegts"])
            .arg(&ts)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
        let all = fs::read(&ts).unwrap();
        fs::write(&ts, &all[..all.len() * 2 / 3]).unwrap();
        fs::write(ts.with_extension("partial.mp4"), b"half").unwrap();
        let other = dir.join("aula.ts");
        fs::write(&other, b"not ours").unwrap();
        recover(ff, dir.clone());
        let begun = Instant::now();
        while ts.exists() && begun.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(50));
        }
        assert!(fs::metadata(ts.with_extension("mp4")).unwrap().len() > 5000);
        assert!(!ts.exists() && !ts.with_extension("partial.mp4").exists() && other.exists());
        fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn crash_recovery_names() {
        assert!(left_by_crash("Video-2026-12-28_18-36-05-123.ts"));
        assert!(!left_by_crash("Clip-2026-12-28_18-36-05-123.ts"));
        assert!(!left_by_crash("Video-2026-12-28_18-36-05-12a.ts"));
        assert!(!left_by_crash("Video-2026-12-28_18-36-05-123.mp4"));
        assert!(!left_by_crash("Video-2026-12-28_18-36-05-123.ts.bak"));
        assert!(!left_by_crash("Video-2026-12-28_18-36-05-1234.ts"));
    }
    #[test]
    fn config_compat_and_estimate() {
        assert_eq!(
            Config::parse_prefs("45 30 24 1 1"),
            (45, 30, 24, true, 720, true)
        );
        assert_eq!(
            Config::parse_prefs("30 60 12 0 0"),
            (30, 60, 12, false, 1080, true)
        );
        assert_eq!(
            Config::parse_prefs("60 60 40 0 1440 1 1"),
            (60, 60, 40, false, 1440, true)
        );
        assert_eq!(
            Config::parse_prefs("15 60 40 1 2160 1 0"),
            (15, 60, 40, true, 2160, false)
        );
        let mut c = Config::load(&Prefs::load());
        c.seconds = 30;
        c.rate = 12;
        c.res = 1440;
        assert_eq!(c.dimensions(), (2560, 1440));
        assert_eq!(c.res_label(), "2K");
        let (ram, disk) = c.estimate_mb();
        assert!((45..=70).contains(&ram));
        assert!((85..=100).contains(&disk));
        c.res = 2160;
        assert_eq!(c.dimensions(), (3840, 2160));
        assert_eq!(c.res_label(), "4K");
    }
    #[test]
    fn bounded() {
        let mut r = Ring::default();
        for i in 0..150 {
            for pid in [0u16, 4096, 256] {
                let mut p = [0; 188];
                p[0] = 0x47;
                p[1] = 64 | (pid >> 8) as u8;
                p[2] = pid as u8;
                p[3] = 48;
                p[4] = 1;
                p[5] = 64;
                p[10] = i;
                r.push(&p[..63], 30, 1, &mut None).unwrap();
                r.push(&p[63..], 30, 1, &mut None).unwrap();
            }
        }
        assert_eq!(r.chunks.len(), 30);
        assert_eq!(r.duration(60), 30);
        assert_eq!(r.snapshot(30).blocks.last().unwrap()[386], 149);
        assert!(r.bytes < 188 * 6 * 31);
    }
    /// The disk fills up halfway: the recording ends, the replay goes on.
    #[test]
    fn full_disk_keeps_the_replay() {
        struct Disk(usize);
        impl Write for Disk {
            fn write(&mut self, data: &[u8]) -> io::Result<usize> {
                self.0 = self.0.checked_sub(data.len()).ok_or(io::ErrorKind::StorageFull)?;
                Ok(data.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut r = Ring::default();
        let mut out = Some(Recording::to(PathBuf::new(), Box::new(Disk(20 * PACKET))));
        for i in 0..60 {
            for pid in [0u16, 4096, 256] {
                let mut p = [0; PACKET];
                (p[0], p[1], p[2], p[3]) = (0x47, 64 | (pid >> 8) as u8, pid as u8, 48);
                (p[4], p[5], p[10]) = (1, 64, i);
                r.push(&p, 30, 1, &mut out).unwrap();
            }
            assert_eq!(out.is_some(), r.lost.is_none());
        }
        assert!(out.is_none());
        assert_eq!(trouble(r.lost.take().unwrap().0), "Disco cheio. A gravação parou.");
        assert_eq!((r.duration(1), r.snapshot(30).blocks.last().unwrap()[386]), (30, 59));
    }
    /// Every length offered fits in memory at every quality offered.
    #[test]
    fn longest_replay_fits() {
        for rate in BITRATES {
            // Each second of data, packed as MPEG-TS, and one more group of frames.
            let bytes = (rate as f64 + 0.16) * 1e6 / 8. * 188. / 184. * 122. * 1.1;
            assert!(bytes < MAX_RING_BYTES as f64, "{rate} Mb/s");
        }
    }
    #[test]
    #[ignore = "requires audio device and NVENC"]
    fn nvenc_pipeline() {
        pipeline(Some(Kind::Nvenc));
    }
    #[test]
    #[ignore = "requires audio device; the two encoders for cards without their own"]
    fn fallback_pipeline() {
        pipeline(Some(Kind::Windows));
        pipeline(Some(Kind::Cpu));
    }
    #[test]
    #[ignore = "uses the GPU, once for each encoder"]
    fn encoders_of_this_computer() {
        let mut cfg = Config::load(&Prefs::load());
        cfg.ff = std::env::current_dir().unwrap().join("Media/ffmpeg.exe");
        println!("{:#?}", unsafe { capture::adapters() });
        let plan = gpu::plan();
        println!("{plan:?}");
        for vbr in [true, false] {
            cfg.vbr = vbr;
            for kind in [Kind::Nvenc, Kind::Amf, Kind::Qsv, Kind::Windows, Kind::Cpu] {
                for direct in [true, false] {
                    if direct && !matches!(kind, Kind::Nvenc | Kind::Amf) {
                        continue;
                    }
                    let begun = Instant::now();
                    let ok = works(&cfg, &plan, Way { kind, direct });
                    println!("vbr={vbr} {kind:?} direct={direct}: {ok}, {} ms", begun.elapsed().as_millis());
                    // Whatever the cards, these must be there; so must the preferred one.
                    assert!(ok || kind != Kind::Cpu && Some(kind) != plan.ways.first().map(|w| w.kind));
                }
            }
        }
    }
    /// A refused encoder must give way to one that works, by itself.
    #[test]
    #[ignore = "requires audio device and a computer without an AMD card"]
    fn refused_encoder_gives_way() {
        let mut cfg = Config::load(&Prefs::load());
        cfg.ff = std::env::current_dir().unwrap().join("Media/ffmpeg.exe");
        cfg.folder = std::env::current_dir().unwrap().join("target/qa/video");
        (cfg.game, cfg.pid) = (true, Some(std::process::id()));
        // The plan of a computer with an AMD card.
        let amd = gpu::Adapter { index: 0, vendor: 0x1002, name: "AMD".into(), driver: 0, output: Some(0) };
        cfg.pretend = Some(Plan::new(&[amd]));
        let job = start(cfg, true, false);
        let mut saved = None;
        while let Ok(e) = job.rx.recv_timeout(Duration::from_secs(20)) {
            match e {
                Event::Ready => {
                    thread::sleep(Duration::from_secs(2));
                    job.tx.send(Action::Exit).unwrap();
                }
                Event::Saved(p) => saved = Some(p),
                Event::Fail(e) | Event::Lost(e) => panic!("{e}"),
                Event::Stopped => break,
                _ => {}
            }
        }
        let file = saved.expect("nothing saved");
        println!("{}", file.display());
        let _ = fs::remove_file(file);
    }
    fn pipeline(only: Option<Kind>) {
        let p = Prefs::load();
        let mut cfg = Config::load(&p);
        cfg.ff = std::env::current_dir().unwrap().join("Media/ffmpeg.exe");
        cfg.folder = std::env::current_dir().unwrap().join("target/qa/video");
        cfg.pattern = true;
        cfg.only = only;
        cfg.seconds = 5;
        cfg.fps = 60;
        cfg.rate = 6;
        cfg.res = 1080;
        cfg.game = true;
        cfg.pid = Some(std::process::id());
        if std::env::var_os("SUITE_AUDIO_TEST").is_some() {
            audio_check::play();
        }
        let job = start(cfg, true, true);
        let mut saved = 0;
        let mut clipped = false;
        loop {
            match job
                .rx
                .recv_timeout(Duration::from_secs(14))
                .expect("timeout")
            {
                Event::Resumed(_) => {}
                Event::Ready => println!("{only:?} ready"),
                Event::Buffer(n, _) => {
                    println!("buffer {n}");
                    if n == 5 && !clipped {
                        thread::sleep(Duration::from_millis(2650));
                        job.tx.send(Action::Clip).unwrap();
                        clipped = true;
                    }
                }
                Event::Saved(p) => {
                    println!("saved {}", p.display());
                    saved += 1;
                    if saved == 1 {
                        job.tx.send(Action::Set(false, true)).unwrap();
                    } else {
                        job.tx.send(Action::Exit).unwrap();
                    }
                }
                Event::Info(s) => println!("{s}"),
                Event::Fail(e) | Event::Lost(e) => panic!("{e}"),
                Event::Stopped => break,
            }
        }
        job.handle.join().unwrap();
        assert_eq!(saved, 2);
    }
}

#[cfg(test)]
pub fn live_frame_test() {
    let mut cfg = Config::load(&Prefs::load());
    cfg.ff = std::env::current_dir().unwrap().join("Media/ffmpeg.exe");
    cfg.game = false;
    cfg.pid = None;
    cfg.rate = 6;
    cfg.fps = 60;
    for res in [1080u32, 720] {
        cfg.res = res;
        let plan = gpu::plan();
        let enc = Encoder::open(&cfg, &plan, plan.ways[0], screen(), 0.).unwrap();
        let mut r = Ring::default();
        let deadline = Instant::now() + Duration::from_secs(7);
        while r.duration(60) < 1 && Instant::now() < deadline {
            if let Ok(data) = enc.output.recv_timeout(Duration::from_millis(400)) {
                r.push(&data, 5, 60, &mut None).unwrap();
            } else if enc.feed.is_finished() {
                break;
            }
        }
        let msg = enc.close();
        assert!(r.duration(60) >= 1, "{msg}");
        println!("Live DDA + desktop WASAPI + NVENC: {res}p OK");
    }
}
#[cfg(test)]
mod audio_check {
    use super::*;
    // Compare two different low-level test tones without saving desktop sound.
    pub fn play() {
        let file = std::env::current_dir().unwrap().join("target/qa/game.wav");
        unsafe {
            let dll = LoadLibraryExW(
                wide("winmm.dll").as_ptr(),
                null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            );
            assert!(!dll.is_null());
            let play: unsafe extern "system" fn(*const u16, HMODULE, u32) -> i32 =
                std::mem::transmute(GetProcAddress(dll, c"PlaySoundW".as_ptr().cast()).unwrap());
            assert_ne!(
                play(wide(&file.to_string_lossy()).as_ptr(), null_mut(), 0x2000b),
                0
            );
        }
    }
    #[test]
    #[ignore = "plays two of the app's own chimes"]
    fn chimes_are_heard() {
        let stop = Arc::new(AtomicBool::new(false));
        let quit = stop.clone();
        let task = thread::spawn(move || {
            let mut data = Vec::new();
            sound(Some(std::process::id()), mic::Line::default(), Epoch::now(), &mut data, quit).unwrap();
            data
        });
        for cue in [chime::Cue::RecOn, chime::Cue::Clip] {
            thread::sleep(Duration::from_millis(700));
            cue.play();
        }
        thread::sleep(Duration::from_millis(900));
        stop.store(true, Ordering::Relaxed);
        let data = task.join().unwrap();
        let loud: Vec<f32> = data
            .chunks_exact(48000 / 10 * 8)
            .map(|p| p.chunks_exact(4).map(|v| f32::from_le_bytes(v.try_into().unwrap()).abs()).fold(0., f32::max))
            .collect();
        println!("loudness every 0.1 s: {loud:.2?}");
        assert!(loud.iter().cloned().fold(0., f32::max) > 0.02);
    }
    #[test]
    #[ignore = "two quiet tones for a few seconds, one of them from PowerShell"]
    fn audio_sources() {
        play();
        let other = std::env::current_dir().unwrap().join("target/qa/other.wav");
        // Started by WMI: a child of this process would be left out with it.
        // It ends by itself.
        let script = format!(
            "$c='powershell.exe -NoProfile -WindowStyle Hidden -Command \"(New-Object Media.SoundPlayer ''{}'').PlayLooping(); Start-Sleep 8\"'; \
             $s=New-CimInstance -ClassName Win32_ProcessStartup -ClientOnly -Property @{{ShowWindow=[uint16]0}}; \
             exit (Invoke-CimMethod Win32_Process Create -Arguments @{{CommandLine=$c;ProcessStartupInformation=$s}}).ReturnValue",
            other.display()
        );
        let begun = Command::new("powershell.exe")
            .creation_flags(HIDDEN)
            .args(["-NoProfile", "-Command", &script])
            .status()
            .unwrap();
        assert!(begun.success());
        thread::sleep(Duration::from_millis(2500));
        for pid in [None, Some(std::process::id())] {
            let stop = Arc::new(AtomicBool::new(false));
            let quit = stop.clone();
            let thread = thread::spawn(move || {
                let mut data = Vec::new();
                sound(pid, mic::Line::default(), Epoch::now(), &mut data, quit).unwrap();
                data
            });
            thread::sleep(Duration::from_millis(1500));
            stop.store(true, Ordering::Relaxed);
            let data = thread.join().unwrap();
            assert!(data.len() > 48000 * 8);
            let amplitude = |hz: f64| {
                let mut strength = 0f64;
                for packet in data.chunks_exact(4800 * 8).skip(2) {
                    let (mut x, mut y) = (0., 0.);
                    for (n, s) in packet.chunks_exact(8).enumerate() {
                        let f = f32::from_le_bytes(s[..4].try_into().unwrap()) as f64;
                        let angle = n as f64 * std::f64::consts::TAU * hz / 48000.;
                        x += f * angle.sin();
                        y += f * angle.cos();
                    }
                    strength += x.hypot(y);
                }
                strength
            };
            let (a, b) = (amplitude(440.), amplitude(660.));
            println!(
                "Game-only={} 440Hz={a:.3} other-process 660Hz={b:.3}",
                pid.is_some()
            );
            if pid.is_some() {
                assert!(a > 0.01 && b < a * 0.04);
            } else {
                // The whole desktop, except this process and its chimes.
                assert!(b > 0.01 && a < b * 0.04);
            }
        }
    }
}

#[cfg(test)]
mod rolling_tests {
    use super::*;
    #[test]
    fn thirty_minutes() {
        let mut r = Ring::default();
        let mut saved = None;
        for n in 0..(1800u32 * 30 + 11) {
            for pid in [0u16, 4096, 256] {
                if n % 30 != 0 && pid != 256 {
                    continue;
                }
                let mut p = [0u8; PACKET];
                p[0] = 0x47;
                p[1] = 64 | (pid >> 8) as u8;
                p[2] = pid as u8;
                p[3] = 48;
                p[4] = 1;
                p[5] = if n % 30 == 0 { 64 } else { 0 };
                p[6..9].copy_from_slice(&[0, 0, 1]);
                p[13] = 128;
                p[14] = 5;
                let pts = ((1u64 << 33) - HZ * 60 + n as u64 * 3000) % (1u64 << 33);
                p[15..20].copy_from_slice(&[
                    33 | ((pts >> 29) as u8 & 14),
                    (pts >> 22) as u8,
                    1 | ((pts >> 14) as u8 & 254),
                    (pts >> 7) as u8,
                    1 | ((pts << 1) as u8 & 254),
                ]);
                r.push(&p, 20, 30, &mut None).unwrap();
            }
            if n == 30000 {
                saved = Some(r.snapshot(20));
            }
            assert!(r.chunks.len() <= 21);
        }
        let clip = r.snapshot(20);
        assert_eq!(clip.preroll, 11 * 3000);
        let first = |s: &Snapshot| pts(&s.blocks[0][376..]).unwrap() + s.preroll;
        assert_eq!(first(&clip), (1800 - 60 - 20) * HZ + 33000);
        assert_eq!(first(&saved.unwrap()), (1000 - 60 - 20) * HZ + 3000);
    }
    #[test]
    #[ignore = "real-time synthetic replay, NVENC"]
    fn two_clips() {
        let mut c = Config::load(&Prefs::load());
        c.ff = std::env::current_dir().unwrap().join("Media/ffmpeg.exe");
        c.folder = std::env::current_dir().unwrap().join("target/qa/rolling");
        c.pattern = true;
        c.seconds = 20;
        c.fps = 30;
        c.rate = 6;
        c.res = 720;
        c.game = true;
        c.pid = Some(std::process::id());
        let job = start(c, false, true);
        let mut count = 0;
        loop {
            match job.rx.recv_timeout(Duration::from_secs(12)).unwrap() {
                Event::Buffer(n, t) if t == 26 || t == 51 => {
                    assert_eq!(n, 20);
                    thread::sleep(Duration::from_millis(370));
                    job.tx.send(Action::Clip).unwrap();
                    println!("clip at {t}.37");
                }
                Event::Saved(path) => {
                    println!("{}", path.display());
                    count += 1;
                    if count == 2 {
                        job.tx.send(Action::Exit).unwrap();
                    }
                }
                Event::Fail(e) | Event::Lost(e) => panic!("{e}"),
                Event::Buffer(_, n) if n > 60 => panic!("timeout"),
                Event::Stopped => break,
                _ => {}
            }
        }
        job.handle.join().unwrap();
        assert_eq!(count, 2);
    }
}

#[cfg(test)]
mod sync_tests {
    use super::*;
    const EVERY: f64 = 1.3;
    const LONG: f64 = 0.1;
    fn lit(t: f64) -> bool {
        t > 0. && t % EVERY < LONG
    }
    /// A very quiet tone, heard by the app through the loopback of this process.
    fn beeps(zero: Instant, stop: &AtomicBool) -> Result<(), Box<dyn std::error::Error>> {
        use wasapi::*;
        initialize_mta().ok()?;
        let mut client = get_default_device(&Direction::Render)?.get_iaudioclient()?;
        let fmt = WaveFormat::new(32, 32, &SampleType::Float, 48000, 2, None);
        let mode = StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 0 };
        client.initialize_client(&fmt, &Direction::Render, &mode)?;
        let event = client.set_get_eventhandle()?;
        let render = client.get_audiorenderclient()?;
        client.start_stream()?;
        while !stop.load(Ordering::Relaxed) {
            let room = client.get_available_space_in_frames()? as usize;
            let queued = client.get_current_padding()? as f64 / 48000.;
            let from = zero.elapsed().as_secs_f64() + queued;
            let data: Vec<u8> = (0..room)
                .flat_map(|i| {
                    let t = from + i as f64 / 48000.;
                    let on = if lit(t) { 0.004 } else { 0. };
                    let v = ((t * 1000. * std::f64::consts::TAU).sin() * on) as f32;
                    [v.to_le_bytes(), v.to_le_bytes()].concat()
                })
                .collect();
            render.write_to_device(room, &data, None)?;
            let _ = event.wait_for_event(100);
        }
        client.stop_stream()?;
        Ok(())
    }
    /// A small square in the corner of the screen, white while the tone plays.
    unsafe fn flashes(zero: Instant, stop: &AtomicBool) {
        let h = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            wide("STATIC").as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            64,
            64,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        assert!(!h.is_null());
        ShowWindow(h, SW_SHOWNOACTIVATE);
        let dc = GetDC(h);
        while !stop.load(Ordering::Relaxed) {
            let on = lit(zero.elapsed().as_secs_f64());
            fill(dc, R(0, 0, 64, 64), if on { 0xffffff } else { 0 });
            GdiFlush();
            // Windows covers a window that answers nothing for five seconds.
            let mut msg = zeroed();
            while PeekMessageW(&mut msg, h, 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
            thread::sleep(Duration::from_millis(3));
        }
        ReleaseDC(h, dc);
        DestroyWindow(h);
    }
    fn decode(ff: &Path, file: &Path, args: &[&str]) -> Vec<u8> {
        let out = command(ff).arg("-i").arg(file).args(args).arg("-").output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        out.stdout
    }
    /// Moments, in seconds, when the level rises above half of its peak.
    fn rises(level: &[f32], step: f64) -> Vec<f64> {
        let half = level.iter().cloned().fold(0., f32::max) / 2.;
        let mut found: Vec<f64> = vec![];
        for i in 1..level.len() {
            let t = i as f64 * step;
            if level[i] > half && level[i - 1] <= half && found.last().is_none_or(|p| t - p > 0.6) {
                found.push(t);
            }
        }
        found
    }
    /// How late the sound is, in milliseconds, at each flash.
    fn lag(ff: &Path, file: &Path) -> Vec<f64> {
        let video = decode(ff, file, &["-map", "0:v:0", "-vf", "fps=60:start_time=0,crop=32:32:16:16,scale=1:1:flags=area,format=gray", "-f", "rawvideo"]);
        let audio = decode(ff, file, &["-map", "0:a:0", "-af", "aresample=async=1:first_pts=0", "-ac", "1", "-ar", "48000", "-f", "f32le"]);
        let light: Vec<f32> = video.iter().map(|v| *v as f32).collect();
        assert!(light.iter().cloned().fold(0., f32::max) > 150., "the square is not visible on screen 1");
        let level: Vec<f32> = audio
            .chunks_exact(48 * 4)
            .map(|ms| ms.chunks_exact(4).map(|s| f32::from_le_bytes(s.try_into().unwrap()).abs()).fold(0., f32::max))
            .collect();
        let (seen, heard) = (rises(&light, 1. / 60.), rises(&level, 0.001));
        seen.iter()
            .filter_map(|s| {
                let near = heard.iter().map(|h| (h - s) * 1000.).min_by(|a, b| a.abs().total_cmp(&b.abs()))?;
                (near.abs() < 600.).then_some(near)
            })
            .collect()
    }
    #[test]
    #[ignore = "small flashing square on screen 1, very quiet tone and NVENC"]
    fn sound_matches_picture() {
        // The two paths of a picture: straight to the encoder, and resized.
        for res in [1080, 720] {
            measure(res, false);
        }
    }
    /// The pause leaves the file as if it had never happened.
    #[test]
    #[ignore = "small flashing square on screen 1, very quiet tone and NVENC"]
    fn pause_leaves_no_hole() {
        measure(1080, true);
    }
    fn measure(res: u32, pause: bool) {
        let mut c = Config::load(&Prefs::load());
        c.ff = std::env::current_dir().unwrap().join("Media/ffmpeg.exe");
        c.folder = std::env::current_dir().unwrap().join("target/qa/sync");
        (c.seconds, c.fps, c.rate, c.res) = (5, 60, 12, res);
        c.game = true;
        c.pid = Some(std::process::id());
        let ff = c.ff.clone();
        let stop = AtomicBool::new(false);
        let zero = Instant::now();
        let mut kept = 0.;
        let files = thread::scope(|s| {
            s.spawn(|| beeps(zero, &stop).unwrap());
            s.spawn(|| unsafe { flashes(zero, &stop) });
            thread::sleep(Duration::from_millis(400));
            let job = start(c, true, true);
            let mut files = vec![];
            let mut asked = false;
            let mut fault = None;
            let mut began = Instant::now();
            let mut held = None;
            while let Ok(e) = job.rx.recv_timeout(Duration::from_secs(12)) {
                match e {
                    Event::Ready => began = Instant::now(),
                    Event::Buffer(_, 4) if pause && held.is_none() => {
                        held = Some(Instant::now());
                        job.tx.send(Action::Pause(true)).unwrap();
                    }
                    Event::Buffer(_, 7) if pause => job.tx.send(Action::Pause(false)).unwrap(),
                    Event::Resumed(at) => {
                        let away = at - held.unwrap();
                        assert!(away > Duration::from_secs(2));
                        began += away;
                    }
                    Event::Buffer(_, n) if !asked && n == if pause { 12 } else { 8 } => {
                        asked = true;
                        kept = began.elapsed().as_secs_f64();
                        job.tx.send(Action::Clip).unwrap();
                        job.tx.send(Action::Set(false, true)).unwrap();
                    }
                    Event::Saved(p) => {
                        files.push(p);
                        if files.len() == 2 {
                            job.tx.send(Action::Exit).unwrap();
                        }
                    }
                    Event::Fail(e) | Event::Lost(e) => fault = Some(e),
                    Event::Stopped => break,
                    _ => {}
                }
            }
            stop.store(true, Ordering::Relaxed);
            assert!(fault.is_none(), "{fault:?}");
            files
        });
        assert_eq!(files.len(), 2);
        if pause {
            // Every picture and every sound in its place, and only what was wanted.
            let name = |p: &&PathBuf| p.file_name().unwrap().to_string_lossy().starts_with("Video");
            let video = files.iter().find(name).unwrap();
            for (stream, step) in [("0:v:0", 1. / 60.), ("0:a:0", 1024. / 48000.)] {
                let list = decode(&ff, video, &["-map", stream, "-c", "copy", "-f", "framecrc"]);
                let list = String::from_utf8(list).unwrap();
                let base = list.lines().find_map(|l| l.strip_prefix("#tb 0: 1/")).unwrap().parse::<f64>().unwrap();
                let at: Vec<f64> = list.lines().filter(|l| !l.starts_with('#')).map(|l| l.split(',').nth(1).unwrap().trim().parse::<f64>().unwrap() / base).collect();
                let worst = at.windows(2).map(|w| w[1] - w[0]).fold(0., f64::max);
                let least = at.windows(2).map(|w| w[1] - w[0]).fold(1., f64::min);
                let long = at.last().unwrap() - at[0];
                println!("{stream}: {long:.2} s for {kept:.2} s recorded, steps from {least:.4} to {worst:.4} s");
                assert!(least > 0. && worst < step * 3.5, "a hole of {worst} s in {stream}");
                assert!((long - kept).abs() < 0.8);
            }
        }
        let late: Vec<Vec<f64>> = files.iter().map(|f| lag(&ff, f)).collect();
        for (f, l) in files.iter().zip(&late) {
            let shown: Vec<i32> = l.iter().map(|v| *v as i32).collect();
            println!("{res}p {}: sound late by {shown:?} ms", f.file_name().unwrap().to_string_lossy());
            let _ = fs::remove_file(f);
        }
        for l in late {
            assert!(l.len() >= 3, "too few flashes: {l:?}");
            assert!(l.iter().all(|v| v.abs() <= 60.), "{l:?}");
        }
    }
}
