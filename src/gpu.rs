//! Which video encoder this computer has. The graphics cards say what to try,
//! and a short silent test says what really works. The answer is kept until a
//! card or its driver changes.
use super::*;
use std::sync::Mutex;

const NVIDIA: u32 = 0x10de;
const AMD: [u32; 2] = [0x1002, 0x1022];
const INTEL: u32 = 0x8086;

#[derive(Clone, Debug, PartialEq)]
pub struct Adapter {
    pub index: u32,
    pub vendor: u32,
    pub name: String,
    pub driver: i64,
    /// Which of its outputs is the main display, if it drives it.
    pub output: Option<u32>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Nvenc,
    Amf,
    Qsv,
    /// Whatever hardware encoder Windows itself offers.
    Windows,
    Cpu,
}
const KINDS: [Kind; 5] = [Kind::Nvenc, Kind::Amf, Kind::Qsv, Kind::Windows, Kind::Cpu];
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Nvenc => "NVIDIA NVENC",
            Kind::Amf => "AMD AMF",
            Kind::Qsv => "Intel Quick Sync",
            Kind::Windows => "GPU",
            Kind::Cpu => "CPU",
        }
    }
    fn of(vendor: u32) -> Option<Self> {
        match vendor {
            NVIDIA => Some(Kind::Nvenc),
            INTEL => Some(Kind::Qsv),
            v if AMD.contains(&v) => Some(Kind::Amf),
            _ => None,
        }
    }
}
/// One way to encode. `direct` hands the picture over inside the graphics card;
/// otherwise it goes through the memory of the computer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    pub kind: Kind,
    pub direct: bool,
}
impl Way {
    fn text(self) -> String {
        format!("{} {}", self.kind as u8, self.direct as u8)
    }
    fn parse(text: &str) -> Option<Self> {
        let (kind, direct) = text.trim().split_once(' ')?;
        let kind = *KINDS.get(kind.parse::<usize>().ok()?)?;
        Some(Self { kind, direct: direct == "1" })
    }
}
/// Where the main display is and how to encode it, best way first.
#[derive(Clone, Debug)]
pub struct Plan {
    pub adapter: u32,
    pub output: u32,
    pub ways: Vec<Way>,
    key: String,
}
impl Plan {
    pub fn new(adapters: &[Adapter]) -> Self {
        let shown = adapters.iter().find(|a| a.output.is_some());
        let mut ways = vec![];
        if let Some(kind) = shown.and_then(|a| Kind::of(a.vendor)) {
            // Quick Sync does not take the captured picture as it is.
            if kind != Kind::Qsv {
                ways.push(Way { kind, direct: true });
            }
            ways.push(Way { kind, direct: false });
        }
        let others = adapters.iter().filter_map(|a| Kind::of(a.vendor));
        for kind in others.chain([Kind::Windows, Kind::Cpu]) {
            if ways.iter().all(|w| w.kind != kind) {
                ways.push(Way { kind, direct: false });
            }
        }
        let mut key = env!("CARGO_PKG_VERSION").to_string();
        for a in adapters {
            key += &format!("|{} {:x} {} {:x} {:?}", a.index, a.vendor, a.name, a.driver, a.output);
        }
        Self {
            adapter: shown.map_or(0, |a| a.index),
            output: shown.and_then(|a| a.output).unwrap_or(0),
            ways,
            key,
        }
    }
    fn prefer(&mut self, way: Way) {
        if let Some(i) = self.ways.iter().position(|w| *w == way) {
            self.ways[..=i].rotate_right(1);
        }
    }
}

/// The way that passed the test, and the cards it was tested on.
static FOUND: Mutex<Option<(String, Way)>> = Mutex::new(None);

/// The way to show in the window.
pub fn found() -> Option<Kind> {
    FOUND.lock().unwrap().as_ref().map(|f| f.1.kind)
}
#[cfg(test)]
pub fn pretend(kind: Option<Kind>) {
    *FOUND.lock().unwrap() = kind.map(|kind| (String::new(), Way { kind, direct: false }));
}
pub fn plan() -> Plan {
    let mut plan = Plan::new(&unsafe { capture::adapters() });
    if let Some((key, way)) = &*FOUND.lock().unwrap() {
        if *key == plan.key {
            plan.prefer(*way);
        }
    }
    plan
}
fn recall(text: &str, key: &str) -> Option<Way> {
    let (way, known) = text.split_once('\n')?;
    (known == key).then(|| Way::parse(way))?
}
/// Finds the encoder in the background, so that the first recording is ready to go.
pub fn prepare(cfg: record::Config, dir: PathBuf, hwnd: HWND) {
    let hwnd = hwnd as usize;
    std::thread::spawn(move || {
        let plan = plan();
        let file = dir.join("encoder.txt");
        let known = fs::read_to_string(&file).ok().and_then(|t| recall(&t, &plan.key));
        let way = known.or_else(|| {
            let way = plan.ways.iter().copied().find(|w| record::works(&cfg, &plan, *w))?;
            // Without a card that works, look again next time.
            if way.kind != Kind::Cpu {
                let _ = fs::create_dir_all(&dir);
                let _ = fs::write(&file, format!("{}\n{}", way.text(), plan.key));
            }
            Some(way)
        });
        if let Some(way) = way {
            *FOUND.lock().unwrap() = Some((plan.key, way));
            unsafe {
                InvalidateRect(hwnd as HWND, null(), 0);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn card(index: u32, vendor: u32, output: Option<u32>) -> Adapter {
        Adapter { index, vendor, name: format!("card {index}"), driver: 7, output }
    }
    fn kinds(p: &Plan) -> Vec<(Kind, bool)> {
        p.ways.iter().map(|w| (w.kind, w.direct)).collect()
    }
    #[test]
    fn each_card_uses_its_own_encoder() {
        use Kind::*;
        let one = |vendor| kinds(&Plan::new(&[card(0, vendor, Some(0))]));
        let rest = [(Windows, false), (Cpu, false)];
        assert_eq!(one(NVIDIA), [&[(Nvenc, true), (Nvenc, false)][..], &rest].concat());
        assert_eq!(one(0x1002), [&[(Amf, true), (Amf, false)][..], &rest].concat());
        assert_eq!(one(INTEL), [&[(Qsv, false)][..], &rest].concat());
        assert_eq!(one(0x1234), rest);
        assert_eq!(kinds(&Plan::new(&[])), rest);
    }
    #[test]
    fn two_cards() {
        use Kind::*;
        // A notebook: Intel shows the picture, NVIDIA only helps.
        let p = Plan::new(&[card(0, NVIDIA, None), card(1, INTEL, Some(2))]);
        assert_eq!((p.adapter, p.output), (1, 2));
        assert_eq!(kinds(&p), [(Qsv, false), (Nvenc, false), (Windows, false), (Cpu, false)]);
    }
    #[test]
    #[ignore = "uses the GPU for a moment"]
    fn first_opening_then_remembered() {
        let mut cfg = record::Config::load(&Prefs::load());
        cfg.ff = std::env::current_dir().unwrap().join("Media/ffmpeg.exe");
        let dir = std::env::current_dir().unwrap().join("target/qa/first-opening");
        let _ = fs::remove_file(dir.join("encoder.txt"));
        for round in ["first", "second"] {
            pretend(None);
            let begun = std::time::Instant::now();
            // Not a window: nothing to redraw.
            prepare(cfg.clone(), dir.clone(), 1 as HWND);
            while found().is_none() {
                assert!(begun.elapsed().as_secs() < 30);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            println!("{round}: {:?} in {} ms", found(), begun.elapsed().as_millis());
            // Without the encoder, only what was written down can answer.
            cfg.ff = dir.join("missing.exe");
        }
        assert_eq!(plan().ways[0].kind, found().unwrap());
        pretend(None);
    }
    #[test]
    fn remembers_until_something_changes() {
        let mut p = Plan::new(&[card(0, 0x1002, Some(0))]);
        let way = Way { kind: Kind::Windows, direct: false };
        let text = format!("{}\n{}", way.text(), p.key);
        assert_eq!(recall(&text, &p.key), Some(way));
        let mut newer = card(0, 0x1002, Some(0));
        newer.driver = 8;
        assert_eq!(recall(&text, &Plan::new(&[newer]).key), None);
        assert_eq!(recall("9 1\nx", "x"), None);
        assert_eq!(recall("", "x"), None);
        let n = p.ways.len();
        p.prefer(way);
        assert_eq!((p.ways[0], p.ways[1].kind, p.ways.len()), (way, Kind::Amf, n));
    }
}
