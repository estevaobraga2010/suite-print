//! Menu of the notification area icon, drawn like the rest of the application
//! instead of the white menu of Windows. It is a small window of its own, with
//! soft edges, that grows out of the mouse and closes when it loses the focus.
use super::*;

/// Sent to the main window with the chosen item.
pub const PICK: u32 = WM_APP + 5;
/// Room around the card for its shadow, and the radius of its corners.
const ROOM: i32 = 18;
const ROUND: i32 = 14;
/// Only a little larger than the menus of Windows, as the user asked.
const LINE_H: i32 = 28;
const GAP_H: i32 = 7;
const PAD: i32 = 5;
const FONT: i32 = 13;

struct Row {
    id: usize,
    text: String,
    icon: Icon,
    ink: u32,
    /// Running now: the whole row takes the colour of the function.
    on: bool,
    /// Can be chosen now.
    live: bool,
    /// Starts a new group.
    gap: bool,
}
pub struct Tray {
    hwnd: HWND,
    owner: HWND,
    rows: Vec<Row>,
    stage: Stage,
    scale: f64,
    /// Top left corner of the card on the screen, and its size.
    at: P,
    size: P,
    /// Where it grows from, as a fraction of the card.
    origin: (f32, f32),
    mouse: P,
    pressed: usize,
    hits: Vec<(usize, R)>,
    closing: bool,
    dirty: bool,
}
thread_local! {static OPEN: RefCell<Option<Tray>> = const { RefCell::new(None) };}

impl Tray {
    /// The menu for the current state of the application, to be placed at `p`.
    pub unsafe fn new(a: &App, p: P, work: R, scale: f64) -> Self {
        let v = &a.studio;
        let row = |id: usize, icon, ink| Row {
            id,
            text: if id >= REC { v.title(id) } else { a.cfg.s(id) }.into(),
            icon,
            ink,
            on: false,
            live: true,
            gap: false,
        };
        let free = !v.stopping;
        let rec = if v.rec { Icon::Stop } else { Icon::Record };
        let (mic, mic_ink) = if v.mic.on { (Icon::Mic, LIVE_INK) } else { (Icon::Muted, SOFT) };
        let mut rows = vec![
            row(4, Icon::Capture, ACCENT_HOVER),
            Row { on: v.rec, live: free, gap: true, ..row(REC, rec, REC_INK) },
            Row { on: v.replay, live: free, ..row(REPLAY, Icon::Replay, LIVE_INK) },
            Row { live: free && v.replay, ..row(CLIP, Icon::Clip, WARN) },
            row(MIC, mic, mic_ink),
            Row { gap: true, ..row(49, Icon::Image, SOFT) },
            row(FOLDER, Icon::Folder, SOFT),
            Row { gap: true, ..row(6, Icon::Window, SOFT) },
            row(7, Icon::Exit, SOFT),
        ];
        if v.rec && v.ready {
            let icon = if v.paused.is_some() { Icon::Play } else { Icon::Pause };
            rows.insert(2, Row { live: free, ..row(PAUSE, icon, REC_INK) });
        }
        let mut t = Self {
            hwnd: null_mut(),
            owner: a.hwnd,
            rows,
            stage: Stage::new(Motion::new(false)),
            scale,
            at: p,
            size: (1, 1),
            origin: (0., 0.),
            mouse: (-1, -1),
            pressed: 0,
            hits: vec![],
            closing: false,
            dirty: true,
        };
        t.stage.motion.reduced = a.stage.motion.reduced;
        if let Some(ui) = t.canvas(8, 8) {
            let w = t.rows.iter().map(|r| ui.width(&r.text, FONT, false)).max().unwrap_or(0) + 58;
            let gaps = t.rows.iter().filter(|r| r.gap).count() as i32;
            let h = PAD * 2 + t.rows.len() as i32 * LINE_H + gaps * GAP_H;
            t.size = (ui.u(w.max(168)), ui.u(h));
        }
        // Opens away from the edges, like any menu, and stays off the taskbar.
        let (w, h) = t.size;
        let x = if p.0 + w > work.0 + work.2 { p.0 - w } else { p.0 };
        let y = if p.1 > work.1 + work.3 / 2 { p.1 - h } else { p.1 };
        let edge = (8. * scale) as i32;
        let fit = |n: i32, from: i32, room: i32, size: i32| {
            n.min(from + room - size - edge).max(from + edge)
        };
        t.at = (fit(x, work.0, work.2, w), fit(y, work.1, work.3, h));
        t.origin = (
            ((p.0 - t.at.0) as f32 / w as f32).clamp(0., 1.),
            ((p.1 - t.at.1) as f32 / h as f32).clamp(0., 1.),
        );
        t
    }
    fn room(&self) -> i32 {
        room(self.scale)
    }
    unsafe fn canvas(&mut self, w: i32, h: i32) -> Option<Ui> {
        let buf = Surface::new(w, h)?;
        Some(Ui {
            dc: buf.dc,
            buf,
            scale: self.scale,
            mouse: self.mouse,
            hits: vec![],
            w,
            h,
            stage: std::mem::replace(&mut self.stage, Stage::new(Motion::new(true))),
            lifted: vec![],
            held: 0,
            menu: 0,
            hwnd: null_mut(),
            face: 0,
            ctl: CTL,
        })
        .map(|mut ui| {
            // Measuring needs no animation: give the stage back at once.
            if (w, h) == (8, 8) {
                std::mem::swap(&mut self.stage, &mut ui.stage);
            }
            ui
        })
    }
    /// Draws this frame. `None` when the menu has finished closing.
    pub unsafe fn frame(&mut self) -> Option<Surface> {
        self.dirty = false;
        self.stage.motion.begin(std::time::Instant::now());
        let (to, ms) = if self.closing { (0., 110.) } else { (1., 200.) };
        let v = self.stage.motion.enter((Part::Layer, MENU), to, ms, Curve::Out);
        if self.closing && v <= 0. {
            return None;
        }
        let mut ui = self.canvas(self.size.0, self.size.1)?;
        ui.held = self.pressed;
        ui.tray(&self.rows);
        self.hits = std::mem::take(&mut ui.hits);
        std::mem::swap(&mut self.stage, &mut ui.stage);
        let zoom = if self.stage.motion.reduced { 1. } else { lerp(0.84, 1., v) };
        lay(&ui.buf, self.scale, ROUND, self.origin, zoom, v)
    }
    fn hit(&self) -> usize {
        self.hits.iter().find(|h| h.1.inside(self.mouse)).map_or(0, |h| h.0)
    }
    /// Moves the highlight with the keyboard, over what can be chosen.
    fn step(&mut self, down: bool) {
        let n = self.hits.len();
        if n == 0 {
            return;
        }
        let now = self.hits.iter().position(|h| h.1.inside(self.mouse));
        let next = match (now, down) {
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
            (None, true) => 0,
            (None, false) => n - 1,
        };
        let r = self.hits[next].1;
        self.mouse = (r.0 + r.2 / 2, r.1 + r.3 / 2);
    }
    /// Reports the choice and closes.
    unsafe fn choose(&mut self) {
        let id = self.hit();
        if id != 0 && !self.closing {
            self.closing = true;
            // The menu must not appear in the picture about to be taken.
            if id == 4 {
                ShowWindow(self.hwnd, SW_HIDE);
            }
            PostMessageW(self.owner, PICK, id, 0);
        }
    }
    /// Answers a window message; `None` leaves it to Windows.
    unsafe fn event(&mut self, msg: u32, w: usize, l: isize) -> Option<isize> {
        let room = self.room();
        let at = (l as i16 as i32 - room, (l >> 16) as i16 as i32 - room);
        match msg {
            WM_ACTIVATE if w & 0xffff == 0 => self.closing = true,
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
            WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                self.mouse = at;
                self.pressed = self.hit();
                // The shadow is already outside.
                if !R(0, 0, self.size.0, self.size.1).inside(at) {
                    self.closing = true;
                }
            }
            WM_LBUTTONUP | WM_RBUTTONUP => {
                self.mouse = at;
                self.pressed = 0;
                self.choose();
            }
            WM_KEYDOWN => match w {
                27 => self.closing = true,
                38 | 40 => self.step(w == 40),
                13 | 32 => self.choose(),
                _ => {}
            },
            _ => return None,
        }
        self.dirty = true;
        Some(0)
    }
}
/// Pixels around a floating card, for its shadow.
pub(super) fn room(scale: f64) -> i32 {
    (ROOM as f64 * scale).round() as i32
}
/// The card with round corners and shadow, scaled around `origin`, in
/// premultiplied colours with transparency.
pub(super) unsafe fn lay(card: &Surface, scale: f64, round: i32, origin: (f32, f32), zoom: f32, alpha: f32) -> Option<Surface> {
    let room = room(scale);
    let (cw, ch) = (card.w as f32, card.h as f32);
    let mut out = Surface::new(card.w + room * 2, card.h + room * 2)?;
    let k = scale as f32;
    let (rad, fall) = (round as f32 * k, 3. * k);
    let reach = room as f32 - fall - 1.;
    let left = room as f32 + cw * (1. - zoom) * origin.0;
    let top = room as f32 + ch * (1. - zoom) * origin.1;
    // Distance to the outline: negative inside.
    let edge = |x: f32, y: f32| {
        let qx = (x - cw / 2.).abs() - (cw / 2. - rad);
        let qy = (y - ch / 2.).abs() - (ch / 2. - rad);
        let out = if qx > 0. && qy > 0. { qx.hypot(qy) } else { qx.max(qy) };
        (out - rad) * zoom
    };
    let src = card.view();
    let (w, stride) = (out.w as usize, card.w as usize);
    for (j, line) in out.pixels().chunks_exact_mut(w).enumerate() {
        let y = (j as f32 + 0.5 - top) / zoom;
        for (i, p) in line.iter_mut().enumerate() {
            let x = (i as f32 + 0.5 - left) / zoom;
            let cover = (0.5 - edge(x, y)).clamp(0., 1.);
            let mut color = 0;
            let mut shade = 0.;
            if cover > 0. {
                let u = (x - 0.5).clamp(0., cw - 1.);
                let v = (y - 0.5).clamp(0., ch - 1.);
                let (c, r) = (u as usize, v as usize);
                let (c2, r2) = ((c + 1).min(stride - 1), (r + 1).min(card.h as usize - 1));
                let (fu, fv) = ((u.fract() * 256.) as u32, (v.fract() * 256.) as u32);
                let a = blend(src[r * stride + c], src[r * stride + c2], fu);
                let b = blend(src[r2 * stride + c], src[r2 * stride + c2], fu);
                color = blend(a, b, fv);
            }
            if cover < 1. {
                let d = edge(x, y - fall / zoom).max(0.);
                let near = (1. - d / reach).clamp(0., 1.);
                shade = near * near * 0.5;
            }
            let solid = ((cover + (1. - cover) * shade) * alpha * 255.).round() as u32;
            let t = (cover * alpha * 256.) as u32;
            *p = solid << 24 | blend(0, color & 0xff_ffff, t) & 0xff_ffff;
        }
    }
    Some(out)
}
/// Puts a frame made by `lay` on the screen, the card at `at`.
pub(super) unsafe fn show(hwnd: HWND, at: P, scale: f64, s: &Surface) {
    let room = room(scale);
    let at = POINT { x: at.0 - room, y: at.1 - room };
    let size = SIZE { cx: s.w, cy: s.h };
    let zero = POINT { x: 0, y: 0 };
    let mix = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    GdiFlush();
    UpdateLayeredWindow(hwnd, null_mut(), &at, &size, s.dc, &zero, 0, &mix, ULW_ALPHA);
}
/// The colour a function fills with while it runs.
fn full(ink: u32) -> u32 {
    if ink == REC_INK { REC_FILL } else { LIVE_FILL }
}
impl Ui {
    unsafe fn tray(&mut self, rows: &[Row]) {
        let dc = self.dc;
        let all = R(0, 0, self.w, self.h);
        fill(dc, all, PANEL);
        let w = (self.w as f64 / self.scale).round() as i32;
        let mut y = PAD;
        for row in rows {
            if row.gap {
                self.hline(12, y + GAP_H / 2, w - 24);
                y += GAP_H;
            }
            // Lit neighbours keep a thin gap between them.
            let r = self.r(PAD, y + 1, w - PAD * 2, LINE_H - 2);
            let hover = row.live && r.inside(self.mouse);
            if row.live {
                self.hits.push((row.id, r));
            }
            self.lift(row.id, r);
            let face = match (row.on, hover) {
                (true, false) => 0xff00_0000 | full(row.ink),
                (true, true) => mix(0xff00_0000 | full(row.ink), 0xffff_ffff, 0.18),
                (_, true) => 0xff00_0000 | CONTROL,
                _ => CONTROL,
            };
            let face = self.stage.motion.color((Part::Fill, row.id), face, 90.);
            self.pane(r, KEY_RADIUS - 1, face);
            let (ink, text) = match (row.on, row.live) {
                (_, false) => (FAINT, FAINT),
                (true, _) => (INK, INK),
                _ => (row.ink, FG),
            };
            self.icon(self.r(12, y, 18, LINE_H), row.icon, 16, ink);
            self.text(38, y, w - 48, LINE_H, &row.text, FONT, false, text);
            self.settle();
            y += LINE_H;
        }
        round_argb(dc, all, self.u(ROUND), 0, EDGE);
    }
}
unsafe extern "system" fn tray_proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    let done = OPEN.with(|t| {
        let mut t = t.try_borrow_mut().ok()?;
        t.as_mut().filter(|t| t.hwnd == hwnd)?.event(msg, w, l)
    });
    done.unwrap_or_else(|| DefWindowProcW(hwnd, msg, w, l))
}
/// The menu at rest with its main entries, for the tutorial.
pub(super) unsafe fn tray_picture(a: &App, scale: f64, zoom: f32, alpha: f32) -> Option<Surface> {
    let mut t = Tray::new(a, (0, 0), R(0, 0, 4000, 4000), scale);
    t.rows.retain(|r| matches!(r.id, 4 | REC | REPLAY | CLIP | 6 | 7));
    t.stage.motion.instant = true;
    let gaps = t.rows.iter().filter(|r| r.gap).count() as i32;
    let tall = PAD * 2 + t.rows.len() as i32 * LINE_H + gaps * GAP_H;
    let mut ui = t.canvas(t.size.0, (tall as f64 * scale).round() as i32)?;
    ui.tray(&t.rows);
    lay(&ui.buf, scale, ROUND, (1., 1.), zoom, alpha)
}
/// Whether `hwnd` is the menu, which handles its own keys.
pub fn is_tray(hwnd: HWND) -> bool {
    OPEN.with(|t| t.try_borrow().is_ok_and(|t| t.as_ref().is_some_and(|t| t.hwnd == hwnd)))
}
/// Opens the menu at the mouse, replacing one that is still closing.
pub unsafe fn open_tray(a: &App, p: P) {
    drop_tray();
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as _;
    let pt = POINT { x: p.0, y: p.1 };
    GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut mi);
    let mut t = Tray::new(a, p, rect(mi.rcWork), GetDpiForSystem() as f64 / 96.);
    let class = wide("SuitePrint.Tray");
    let instance = GetModuleHandleW(null());
    let wc = WNDCLASSW {
        lpfnWndProc: Some(tray_proc),
        hInstance: instance,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        lpszClassName: class.as_ptr(),
        ..zeroed()
    };
    // Fails from the second time on, when it is already there.
    RegisterClassW(&wc);
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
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
    t.hwnd = hwnd;
    OPEN.with(|o| *o.borrow_mut() = Some(t));
    ShowWindow(hwnd, SW_SHOW);
    // Without the focus it would not notice a click elsewhere.
    SetForegroundWindow(hwnd);
    SetFocus(hwnd);
}
unsafe fn drop_tray() {
    // Destroying a window calls its procedure: nothing may be borrowed then.
    if let Some(t) = OPEN.with(|o| o.borrow_mut().take()) {
        DestroyWindow(t.hwnd);
    }
}
/// Draws the next frame of the menu, if there is one to draw.
pub unsafe fn tray_frame() -> bool {
    let state = OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let t = o.as_mut()?;
        if !t.dirty && !t.stage.motion.busy() {
            return None;
        }
        let frame = t.frame();
        if let Some(s) = &frame {
            show(t.hwnd, t.at, t.scale, s);
        }
        Some(frame.is_some())
    });
    if state == Some(false) {
        drop_tray();
    }
    state.is_some()
}
