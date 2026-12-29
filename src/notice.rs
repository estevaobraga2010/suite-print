//! "Suite Print is already open", in a small window of its own: when it shows up
//! there is no application window yet. Drawn like the rest of the application.
use super::*;
use super::tray::{lay, room, show};

const CARD: P = (440, 232);
const ROUND: i32 = 14;
const OK: usize = 1;
const WORDS: [[&str; 5]; 3] = [
    [
        "Suite Print is already open",
        "O Suite Print já está aberto",
        "Suite Print уже запущен",
        "Suite Print 已在运行",
        "Suite Print はすでに起動しています",
    ],
    [
        "Another version is running next to the clock. Right-click its icon, choose Exit and open this one again.",
        "Há outra versão aberta na bandeja, perto do relógio. Clique com o botão direito no ícone dela, escolha Sair e abra esta de novo.",
        "Другая версия работает рядом с часами. Щёлкните её значок правой кнопкой, выберите «Выход» и откройте эту снова.",
        "时钟旁的托盘中有另一个版本正在运行。右键点击其图标，选择退出，然后重新打开此版本。",
        "時計の横のトレイで別のバージョンが動いています。アイコンを右クリックして終了し、もう一度開いてください。",
    ],
    ["Got it", "Entendi", "Понятно", "知道了", "わかりました"],
];
pub struct Notice {
    hwnd: HWND,
    lang: usize,
    scale: f64,
    at: P,
    stage: Stage,
    mouse: P,
    pressed: usize,
    hits: Vec<(usize, R)>,
    closing: bool,
    dirty: bool,
}
thread_local! {static OPEN: RefCell<Option<Notice>> = const { RefCell::new(None) };}

impl Notice {
    pub unsafe fn new(lang: usize, scale: f64, work: R, reduced: bool) -> Self {
        let mut stage = Stage::new(Motion::new(false));
        stage.motion.reduced = reduced;
        let mut n = Self {
            hwnd: null_mut(),
            lang,
            scale,
            at: (0, 0),
            stage,
            mouse: (-1, -1),
            pressed: 0,
            hits: vec![],
            closing: false,
            dirty: true,
        };
        let (w, h) = n.size();
        n.at = (work.0 + (work.2 - w) / 2, work.1 + (work.3 - h) / 2);
        n
    }
    fn size(&self) -> P {
        let u = |n: i32| (n as f64 * self.scale).round() as i32;
        (u(CARD.0), u(CARD.1))
    }
    /// Draws this frame. `None` when it has finished closing.
    pub unsafe fn frame(&mut self) -> Option<Surface> {
        self.dirty = false;
        self.stage.motion.begin(std::time::Instant::now());
        let (to, ms) = if self.closing { (0., 150.) } else { (1., 230.) };
        let v = self.stage.motion.enter((Part::Layer, DIALOG), to, ms, Curve::Out);
        if self.closing && v <= 0. {
            return None;
        }
        let (w, h) = self.size();
        let buf = Surface::new(w, h)?;
        let mut ui = Ui {
            dc: buf.dc,
            buf,
            scale: self.scale,
            mouse: self.mouse,
            hits: vec![],
            w,
            h,
            stage: std::mem::replace(&mut self.stage, Stage::new(Motion::new(true))),
            lifted: vec![],
            held: self.pressed,
            menu: 0,
            hwnd: null_mut(),
            face: 0,
            vidro: true,
            ctl: CTL,
        };
        ui.notice(self.lang);
        self.hits = std::mem::take(&mut ui.hits);
        std::mem::swap(&mut self.stage, &mut ui.stage);
        let zoom = if self.stage.motion.reduced { 1. } else { lerp(0.95, 1., v) };
        lay(&ui.buf, self.scale, ROUND, (0.5, 0.5), zoom, v)
    }
    fn hit(&self) -> usize {
        self.hits.iter().find(|h| h.1.inside(self.mouse)).map_or(0, |h| h.0)
    }
    unsafe fn event(&mut self, msg: u32, w: usize, l: isize) -> Option<isize> {
        let room = room(self.scale);
        let at = (l as i16 as i32 - room, (l >> 16) as i16 as i32 - room);
        match msg {
            WM_CLOSE => self.closing = true,
            WM_MOUSEMOVE => {
                let old = self.hit();
                self.mouse = at;
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                    dwFlags: TME_LEAVE,
                    hwndTrack: self.hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut track);
                if self.hit() == old {
                    return Some(0);
                }
                self.pressed = 0;
            }
            MOUSE_LEFT => (self.mouse, self.pressed) = ((-1, -1), 0),
            WM_LBUTTONDOWN => {
                self.mouse = at;
                self.pressed = self.hit();
            }
            WM_LBUTTONUP => {
                self.mouse = at;
                self.closing |= std::mem::take(&mut self.pressed) == OK && self.hit() == OK;
            }
            WM_KEYDOWN if matches!(w, 13 | 27 | 32) => self.closing = true,
            _ => return None,
        }
        self.dirty = true;
        Some(0)
    }
}
impl Ui {
    unsafe fn notice(&mut self, lang: usize) {
        let all = R(0, 0, self.w, self.h);
        fill(self.dc, all, PANEL);
        self.glass_at(all, ROUND, Glass::Sheet, 1.);
        let icon = self.r(24, 24, 44, 44);
        DrawIconEx(self.dc, icon.0, icon.1, app_icon(), icon.2, icon.3, 0, null_mut(), DI_NORMAL);
        self.text(84, 24, CARD.0 - 108, 44, WORDS[0][lang], 19, true, FG);
        let body = self.r(24, 84, CARD.0 - 48, 78);
        wrap_label(self.dc, body, WORDS[1][lang], self.u(BODY), false, SOFT);
        let name = WORDS[2][lang];
        let w = (self.width(name, BODY, true) + 44).max(120);
        self.btn(OK, CARD.0 - 24 - w, CARD.1 - 58, w, 40, name, Look::Primary);
    }
}
unsafe extern "system" fn notice_proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    let done = OPEN.with(|n| {
        let mut n = n.try_borrow_mut().ok()?;
        n.as_mut().filter(|n| n.hwnd == hwnd)?.event(msg, w, l)
    });
    done.unwrap_or_else(|| DefWindowProcW(hwnd, msg, w, l))
}
/// Shows the message and returns when it is closed.
pub unsafe fn notice(lang: usize) {
    JAPANESE.store(lang == 4, std::sync::atomic::Ordering::Relaxed);
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as _;
    GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut mi);
    let mut n = Notice::new(lang, GetDpiForSystem() as f64 / 96., rect(mi.rcWork), reduced_motion());
    let class = wide("SuitePrint.Notice");
    let instance = GetModuleHandleW(null());
    let wc = WNDCLASSW {
        lpfnWndProc: Some(notice_proc),
        hInstance: instance,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        lpszClassName: class.as_ptr(),
        hIcon: app_icon(),
        ..zeroed()
    };
    RegisterClassW(&wc);
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_APPWINDOW,
        class.as_ptr(),
        wide("Suite Print").as_ptr(),
        WS_POPUP,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if hwnd.is_null() {
        return;
    }
    n.hwnd = hwnd;
    OPEN.with(|o| *o.borrow_mut() = Some(n));
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
    let mut msg: MSG = zeroed();
    loop {
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            DispatchMessageW(&msg);
        }
        let busy = OPEN.with(|o| {
            let mut o = o.borrow_mut();
            let n = o.as_mut().unwrap();
            if !n.dirty && !n.stage.motion.busy() {
                return Some(false);
            }
            let s = n.frame()?;
            show(n.hwnd, n.at, n.scale, &s);
            Some(true)
        });
        match busy {
            None => break,
            Some(true) => next_frame(),
            Some(false) => {
                WaitMessage();
            }
        }
    }
    // Destroying a window calls its procedure: nothing may be borrowed then.
    OPEN.with(|o| o.borrow_mut().take());
    DestroyWindow(hwnd);
}
/// One finished picture of the message, for the tests.
#[cfg(test)]
pub unsafe fn notice_picture(lang: usize) -> Surface {
    let mut n = Notice::new(lang, 1., R(0, 0, 1000, 800), false);
    n.stage.motion.instant = true;
    let s = n.frame().unwrap();
    assert_eq!(n.hits.len(), 1);
    n.event(WM_KEYDOWN, 27, 0);
    assert!(n.frame().is_none(), "Esc closes it");
    s
}
