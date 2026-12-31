#![windows_subsystem = "windows"]
use std::{
    cell::RefCell,
    collections::HashMap,
    fs,
    mem::{size_of, zeroed},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    rc::Rc,
    sync::Arc,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*, GdiPlus as gp},
    System::{LibraryLoader::*, SystemInformation::*, Threading::*},
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
mod bindings;
use bindings::*;
mod capture;
mod chime;
mod draw;
mod editor;
mod gpu;
mod mic;
mod motion;
mod recent;
mod record;
mod scene;
mod specimen;
mod sprite;
mod strings;
mod surface;
mod text;
use editor::*;
use sprite::Image;
use motion::{Motion, Part};
use surface::*;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
mod platform;
use platform::*;
mod studio;
mod ui;
use studio::*;
use ui::{News, Palette, Picker, Toast, Tour, Topic, TOAST_TIMER};
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;

#[derive(PartialEq, Eq, Copy, Clone)]
enum Mode {
    Settings,
    Selection,
    Editor,
}
/// A click shorter than this still shows the button going down and up.
const PRESS_MS: u64 = 90;
const MOUSE_LEFT: u32 = 0x02a3; // WM_MOUSELEAVE
const DIALOG_OK: usize = 900;
const DIALOG_CANCEL: usize = 901;
/// Messages in the corner; a click sends them away.
const TOAST: usize = 960;
const TOAST_IDS: usize = 40;
const MENU_ITEM: usize = 1000;
const FONT_ITEM: usize = 5000;
// Text size in the editor bar.
const TEXT_LESS: usize = 80;
const TEXT_SIZE: usize = 81;
const TEXT_MORE: usize = 82;
// Font chooser.
const FONT_LESS: usize = 83;
const FONT_MORE: usize = 84;
const FONT_CARD: usize = 85;
const FONT_BAR: usize = 86;
const FONT_PX: usize = 87; // a readout, not a control
const FONT_STYLE: usize = 90;
const REMOVE: usize = 98;
// Drawing tools.
const ERASER: usize = 60;
const SMOOTHING: usize = 61;
const RUBBER: usize = 62;
const SPLIT: usize = 63;
/// Full screen of the editor, also F11.
const FULL: usize = 64;
/// Size of the brush or eraser: the slider, and one step less or more.
const SIZE_BAR: usize = 33;
const SIZE_LESS: usize = 32;
const SIZE_MORE: usize = 34;
const FONT_SIZES: [i32; 20] = [
    8, 10, 12, 14, 16, 18, 20, 24, 28, 32, 40, 48, 56, 64, 80, 96, 120, 160, 200, 300,
];
pub struct Popup {
    pub target: usize,
    pub items: Vec<(usize, String)>,
    pub active: usize,
    pub anchor: R,
    pub scroll: i32,
}
#[derive(Copy, Clone, PartialEq, Eq)]
pub enum DialogKind {
    Info,
    CloseDiscard,
}
pub struct Dialog {
    pub title: String,
    pub body: String,
    pub confirm: String,
    pub cancel: Option<String>,
    pub kind: DialogKind,
}
const SWATCHES: [u32; 6] = [0xff3b47, 0xffc21a, 0x22d47b, 0x3d7bff, 0x120605, 0xffffff];
struct App {
    studio: Studio,
    back: Option<Surface>,
    hwnd: HWND,
    cfg: Prefs,
    mode: Mode,
    scale: f64,
    /// Scale of a home window of the usual size.
    base: f64,
    size: P,
    mouse: P,
    hits: Vec<(usize, R)>,
    status: String,
    error: bool,
    notice: String,
    mods: u32,
    key: u32,
    hot: i32,
    restore: bool,
    single: bool,
    delayed_shortcut: bool,
    waiting: bool,
    shot: Option<Surface>,
    anchor: Option<P>,
    doc: Option<Doc>,
    pan: Option<(P, P)>,
    /// The window as it was before the editor took the whole monitor.
    full: Option<Restore>,
    /// Drawing tool pressed over something, or beside the selected one: a click
    /// selects or lets go, a drag draws.
    press: Option<P>,
    input: HWND,
    input_font: HFONT,
    text_at: P,
    taskbar: u32,
    popup: Option<Popup>,
    dialog: Option<Dialog>,
    picker: Option<Picker>,
    palette: Option<Palette>,
    /// A window of Windows is asking about a file; this one waits.
    asking: bool,
    /// The tutorial over the home screen. A capture can happen meanwhile.
    tour: Option<Tour>,
    /// Folder last used to insert and to save.
    files_at: [Option<PathBuf>; 2],
    fonts: Rc<Vec<String>>,
    toasts: Vec<Toast>,
    toast_id: usize,
    /// Control held down by the left button, and the last one pressed.
    pressed: usize,
    /// Where the ball of the size slider was taken, from its middle.
    grip: f32,
    tapped: Option<(usize, std::time::Instant)>,
    stage: ui::Stage,
    /// The level of the microphone is being refreshed.
    meter: bool,
    /// Chosen tab of the home screen, kept while the app runs.
    tab: usize,
    /// The window carries the home screen: its size and place are worth keeping.
    home_window: bool,
    home: Option<Home>,
    /// The latest captures; `None` until the folder has been read once.
    recent: Option<Vec<Arc<recent::Shot>>>,
}
/// Size and place of the home screen, to come back to after a capture.
struct Home {
    placement: WINDOWPLACEMENT,
    maximized: bool,
}
/// Smallest client area of the home screen, in logical units.
const HOME_MIN: (i32, i32) = (900, 640);
/// What full screen replaces.
struct Restore {
    style: isize,
    placement: WINDOWPLACEMENT,
    /// A window snapped to a side is not where its placement says.
    bounds: RECT,
}
/// Controls that react on press: the ones that open a menu, and the choices that
/// another click undoes. Everything else reacts on release.
fn on_press(id: usize) -> bool {
    let tab = (ui::TAB..ui::TAB + ui::TABS).contains(&id);
    let delay = (ui::DELAY..ui::DELAY + ui::DELAYS.len()).contains(&id);
    tab || delay || matches!(id, 11 | ui::AREA | ui::PLATES | AUDIO | FPS | RC | MIC) || matches!(id, ASK_GAME | SIZE | RATE | GAME | LENGTH | MICS | KEY_MENU | TEXT_SIZE | SMOOTHING | RUBBER | 31 | 35)
}
/// Windows setting "animate controls and elements inside windows".
unsafe fn reduced_motion() -> bool {
    let mut on = 1i32;
    SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut on as *mut i32).cast(), 0);
    on == 0
}
impl App {
    unsafe fn new(hwnd: HWND) -> Self {
        let cfg = Prefs::load();
        let mut a = Self {
            studio: Studio::new(&cfg),
            hwnd,
            back: None,
            mods: cfg.mods,
            key: cfg.key,
            cfg,
            mode: Mode::Settings,
            scale: 1.,
            base: 1.,
            size: (0, 0),
            mouse: (-1, -1),
            hits: vec![],
            status: String::new(),
            notice: String::new(),
            error: false,
            hot: 0,
            restore: false,
            single: false,
            delayed_shortcut: false,
            waiting: false,
            shot: None,
            anchor: None,
            doc: None,
            pan: None,
            full: None,
            press: None,
            grip: 0.,
            input: null_mut(),
            input_font: null_mut(),
            text_at: (0, 0),
            taskbar: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            popup: None,
            dialog: None,
            picker: None,
            palette: None,
            tour: None,
            asking: false,
            files_at: [None, None],
            fonts: Rc::default(),
            toasts: vec![],
            toast_id: 0,
            pressed: 0,
            tapped: None,
            stage: ui::Stage::new(Motion::new(hwnd.is_null())),
            meter: false,
            tab: 0,
            home_window: false,
            home: None,
            recent: None,
        };
        a.stage.motion.reduced = reduced_motion();
        if !hwnd.is_null() {
            a.apply(false);
            a.studio.hot.register(hwnd);
        }
        a
    }
    unsafe fn apply(&mut self, save: bool) {
        self.error = true;
        if !key_ok(self.key) {
            self.status = names(5, self.cfg.lang).into();
            return;
        }
        if save
            && self
                .studio
                .hot
                .values
                .iter()
                .any(|b| (b.mods, b.key) == (self.mods, self.key))
        {
            self.status = self.cfg.s(9).into();
            return;
        }
        if self.hot == 0 || self.mods != self.cfg.mods || self.key != self.cfg.key {
            let next = if self.hot == 1 { 2 } else { 1 };
            if RegisterHotKey(self.hwnd, next, self.mods | MOD_NOREPEAT, self.key) == 0 {
                self.status = self.cfg.s(9).into();
                if self.hot != 0 {
                    self.status +=
                        &format!(" {}{}", self.cfg.s(11), combo(self.cfg.mods, self.cfg.key))
                }
                return;
            }
            if self.hot != 0 {
                UnregisterHotKey(self.hwnd, self.hot);
            }
            self.hot = next;
            self.cfg.mods = self.mods;
            self.cfg.key = self.key;
        }
        self.status = format!(
            "{}{}",
            self.cfg.s(if save { 10 } else { 11 }),
            combo(self.mods, self.key)
        );
        self.error = false;
        if save {
            self.persist("atalho.txt", &format!("{},{}", self.mods, self.key));
        }
    }
    fn persist(&mut self, name: &str, v: &str) {
        if let Err(e) = self.cfg.write(name, v) {
            self.status = format!("{}{e}", self.cfg.s(13));
            self.error = true;
        }
    }
    fn unit(&self, x: i32) -> i32 {
        (self.scale * x as f64).round() as i32
    }
    fn area(&self) -> R {
        let logical = |n: i32| (n as f64 / self.scale) as i32;
        let r = ui::bench(logical(self.size.0), logical(self.size.1)).area;
        R(self.unit(r.0), self.unit(r.1), self.unit(r.2).max(1), self.unit(r.3).max(1))
    }
    fn selection(&self) -> R {
        self.anchor
            .map(|a| {
                R::between(
                    a,
                    (
                        self.mouse.0.clamp(0, self.size.0),
                        self.mouse.1.clamp(0, self.size.1),
                    ),
                )
            })
            .unwrap_or_default()
    }
    fn hit(&self, p: P) -> usize {
        self.hits
            .iter()
            .rev()
            .find(|(_, r)| r.inside(p))
            .map_or(0, |item| item.0)
    }
    unsafe fn redraw(&self) {
        InvalidateRect(self.hwnd, null(), 0);
    }
    /// What the picture must fly from: a new capture reached the folder.
    unsafe fn landed(&mut self) {
        self.stage.motion.kick((Part::Fly, 0), ui::FLY_MS);
        let still = self.stage.motion.reduced || self.stage.motion.instant;
        self.stage.scene.act(scene::Act::Capture, still);
    }
    /// A clip was asked for: the button and the plates tell it.
    unsafe fn clipped(&mut self) {
        self.stage.motion.kick((Part::Flash, CLIP), ui::CLIP_MS);
        let still = self.stage.motion.reduced || self.stage.motion.instant;
        self.stage.scene.act(scene::Act::Clip, still);
    }
    unsafe fn layout(&mut self, b: R) {
        let hwnd = self.hwnd;
        self.keep_home();
        // Every screen starts from a normal window: style and bounds are set below.
        self.full = None;
        let selecting = self.mode == Mode::Selection;
        let editing = self.mode == Mode::Editor;
        let home = self.mode == Mode::Settings;
        let style = if selecting {
            WS_POPUP
        } else {
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN | WS_MAXIMIZEBOX | WS_THICKFRAME
        };
        if IsZoomed(hwnd) != 0 || IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        SetWindowLongPtrW(
            hwnd,
            GWL_STYLE,
            (style
                | if IsWindowVisible(hwnd) != 0 {
                    WS_VISIBLE
                } else {
                    0
                }) as _,
        );
        let mut bounds = b;
        let dpi = GetDpiForSystem() as f64 / 96.;
        // The home screen has a compact layout, so its text stays at full size on
        // smaller screens.
        let (least_w, least_h) = if editing { (900, 500) } else { HOME_MIN };
        self.scale = dpi
            .min((b.2 - 36) as f64 / least_w as f64)
            .min((b.3 - 88) as f64 / least_h as f64)
            .max(0.5);
        self.base = self.scale;
        if !selecting {
            let mut mi: MONITORINFO = zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as _;
            GetMonitorInfoW(MonitorFromRect(&b.win(), MONITOR_DEFAULTTONEAREST), &mut mi);
            let work = rect(mi.rcWork);
            let (cw, ch) = if editing {
                (
                    self.unit(ui::W).min(work.2 - 32),
                    self.unit(ui::H).min(work.3 - 32),
                )
            } else {
                (self.unit(ui::W).min(work.2 - 16), self.unit(ui::H).min(work.3 - 48))
            };
            let r = outer((cw, ch), style);
            bounds = R(
                work.0 + (work.2 - r.2) / 2,
                work.1 + (work.3 - r.3) / 2,
                r.2,
                r.3,
            );
        }
        SetWindowTextW(
            hwnd,
            wide(&if editing {
                format!("{} - Suite Print", self.cfg.s(18))
            } else {
                "Suite Print".into()
            })
            .as_ptr(),
        );
        let corner = if selecting { 1i32 } else { 2 };
        DwmSetWindowAttribute(hwnd, 33, (&corner as *const i32).cast(), 4);
        // Back from a capture, the home screen is where and how it was left.
        // A capture opened from it is edited in the same place.
        let same = |h: &&Home| {
            let near = MonitorFromRect(&h.placement.rcNormalPosition, MONITOR_DEFAULTTONEAREST);
            home || editing && near == MonitorFromRect(&b.win(), MONITOR_DEFAULTTONEAREST)
        };
        let kept = self.home.as_ref().filter(same).map(|h| {
            let mut p = h.placement;
            p.showCmd = if h.maximized { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL } as _;
            p
        });
        self.home_window = home;
        if let Some(p) = kept {
            let flags = SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
            SetWindowPlacement(hwnd, &p);
        } else {
            SetWindowPos(
            hwnd,
            if selecting {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            },
            bounds.0,
            bounds.1,
            bounds.2,
            bounds.3,
            SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
        }
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
        self.measure();
        self.redraw();
        if selecting {
            PostMessageW(hwnd, WM_APP + 3, 0, 0);
        }
    }
    /// Remembers the home window before another screen takes it.
    unsafe fn keep_home(&mut self) {
        if !self.home_window {
            return;
        }
        let hwnd = self.hwnd;
        // In full screen, what counts is the window it will go back to.
        let (placement, maximized) = if let Some(was) = &self.full {
            (was.placement, was.style & WS_MAXIMIZE as isize != 0)
        } else {
            let mut p: WINDOWPLACEMENT = zeroed();
            p.length = size_of::<WINDOWPLACEMENT>() as _;
            if GetWindowPlacement(hwnd, &mut p) == 0 {
                return;
            }
            let hidden_max = IsIconic(hwnd) != 0 && p.flags & WPF_RESTORETOMAXIMIZED != 0;
            (p, IsZoomed(hwnd) != 0 || hidden_max)
        };
        self.home = Some(Home { placement, maximized });
    }
    unsafe fn measure(&mut self) {
        let mut rc = zeroed();
        GetClientRect(self.hwnd, &mut rc);
        self.size = (rc.right, rc.bottom);
        if self.mode == Mode::Settings && self.size.0 > 0 {
            self.scale = ui::zoom(self.size, self.base);
        }
        if self.mode == Mode::Editor {
            self.scale = (GetDpiForSystem() as f64 / 96.)
                // Both bars fit themselves down to 680, so the text of the smallest
                // window stays at its real size.
                .min(self.size.0 as f64 / 680.)
                .min(self.size.1 as f64 / 390.)
                .max(0.45);
            if !self.input.is_null() {
                MoveWindow(
                    self.input,
                    self.size.0 / 2 - self.unit(222),
                    self.size.1 / 2 - self.unit(78),
                    self.unit(444),
                    self.unit(132),
                    1,
                );
            }
        }
    }
    /// Covers the whole monitor without a title bar, or goes back.
    unsafe fn toggle_full(&mut self) {
        if self.full.is_some() {
            self.leave_full();
            return;
        }
        let hwnd = self.hwnd;
        if self.mode == Mode::Selection || IsIconic(hwnd) != 0 {
            return;
        }
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as _;
        let mut was: Restore = zeroed();
        was.placement.length = size_of::<WINDOWPLACEMENT>() as _;
        was.style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        if GetWindowPlacement(hwnd, &mut was.placement) == 0
            || GetWindowRect(hwnd, &mut was.bounds) == 0
            || GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi) == 0
        {
            return;
        }
        let strip = WS_CAPTION | WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MAXIMIZE;
        SetWindowLongPtrW(hwnd, GWL_STYLE, was.style & !(strip as isize) | WS_POPUP as isize);
        self.full = Some(was);
        let m = rect(mi.rcMonitor);
        SetWindowPos(hwnd, HWND_TOP, m.0, m.1, m.2, m.3, SWP_FRAMECHANGED | SWP_NOACTIVATE);
        self.resized();
    }
    /// Back to the window as it was, maximized or not.
    unsafe fn leave_full(&mut self) {
        let Some(mut was) = self.full.take() else { return };
        let hwnd = self.hwnd;
        let shown = IsWindowVisible(hwnd) != 0;
        let maximized = was.style & WS_MAXIMIZE as isize != 0;
        // The placement maximizes by itself, and only if the style does not claim it.
        let visible = if shown { WS_VISIBLE as isize } else { 0 };
        let style = was.style & !((WS_MAXIMIZE | WS_VISIBLE) as isize) | visible;
        SetWindowLongPtrW(hwnd, GWL_STYLE, style);
        // Minimized: stay minimized and do not resize over the game.
        let iconic = IsIconic(hwnd) != 0;
        if iconic {
            was.placement.showCmd = SW_SHOWMINNOACTIVE as _;
        } else if !shown {
            was.placement.showCmd = SW_HIDE as _;
        }
        SetWindowPlacement(hwnd, &was.placement);
        let flags = SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOZORDER;
        if iconic {
            // Keep the minimized size.
        } else if maximized {
            SetWindowPos(hwnd, null_mut(), 0, 0, 0, 0, flags | SWP_NOMOVE | SWP_NOSIZE);
        } else {
            let b = rect(was.bounds);
            SetWindowPos(hwnd, null_mut(), b.0, b.1, b.2, b.3, flags);
        }
        self.resized();
    }
    /// The window changed size from inside an event, where WM_SIZE cannot reach us.
    unsafe fn resized(&mut self) {
        // The button moved away from under the mouse.
        self.mouse = (-1, -1);
        self.stage.motion.tooltip(None);
        self.measure();
        self.redraw();
    }
    unsafe fn settings(&mut self) {
        // Already on screen: asking again only brings it forward.
        let shown = IsWindowVisible(self.hwnd) != 0 && IsIconic(self.hwnd) == 0;
        if self.mode == Mode::Settings && self.home_window && shown {
            SetForegroundWindow(self.hwnd);
            self.redraw();
            return;
        }
        self.mode = Mode::Settings;
        self.layout(capture::monitor(self.hwnd));
        self.look_again();
    }
    /// The folder may have changed: brings the pictures of the home up to date.
    fn look_again(&self) {
        recent::refresh(self.hwnd, self.cfg.shots.clone(), self.recent.clone().unwrap_or_default());
    }
    /// Opens one of the latest captures in the editor.
    unsafe fn open_recent(&mut self, i: usize, id: usize) {
        let Some(path) = self.recent.as_ref().and_then(|r| r.get(i)).map(|s| s.path.clone()) else { return };
        let Some(mut doc) = recent::whole(&path).and_then(|s| Doc::new(s)) else {
            // Moved or deleted meanwhile.
            self.shake(id);
            self.look_again();
            return;
        };
        // The file is already on disk.
        doc.dirty = false;
        self.restore = true;
        let from = self.hits.iter().rev().find(|h| h.0 == id).map(|h| h.1);
        self.edit(doc, capture::monitor(self.hwnd));
        self.stage.from = from;
        self.stage.motion.kick((Part::Open, 0), 260.);
    }
    unsafe fn request(&mut self, manual: bool) {
        if self.mode != Mode::Settings || self.waiting {
            return;
        }
        self.restore = IsWindowVisible(self.hwnd) != 0;
        if manual || self.cfg.delay != 0 {
            // Windows takes a moment to clear it from the screen.
            if manual || !self.cfg.quick || GetForegroundWindow() == self.hwnd {
                ShowWindow(self.hwnd, SW_HIDE);
            }
            self.waiting = true;
            self.delayed_shortcut = !manual;
            SetTimer(self.hwnd, 11, (self.cfg.delay * 1000).max(190), None);
        } else {
            self.grab(true)
        }
    }
    unsafe fn grab(&mut self, shortcut: bool) {
        if shortcut && self.cfg.delay != 0 && GetForegroundWindow() == self.hwnd {
            ShowWindow(self.hwnd, SW_HIDE);
        }
        let fg = GetForegroundWindow();
        let m = capture::monitor(fg);
        self.single = capture::game(fg, m);
        // The button captures the screen where the app is.
        let m = if shortcut || self.single { m } else { capture::monitor(self.hwnd) };
        let b = if self.single || self.cfg.quick { m } else { capture::desktop() };
        // Never change visibility/focus until the game frame is in our own bitmap.
        let Some(shot) = capture::grab(fg, b, self.single) else {
            self.status = format!(
                "{}{}",
                self.cfg.s(14),
                if self.single {
                    self.cfg.s(47).to_string()
                } else {
                    std::io::Error::last_os_error().to_string()
                }
            );
            self.error = true;
            if self.restore && IsWindowVisible(self.hwnd) == 0 {
                self.settings()
            }
            let title = self.cfg.s(14).trim_end_matches([':', '：', ' ']).to_string();
            let detail = self.status[self.cfg.s(14).len()..].to_string();
            self.toast(News { topic: Topic::Fail, title, detail });
            return;
        };
        if self.cfg.quick {
            let path = self.cfg.shots.join(self.cfg.name());
            let ok =
                fs::create_dir_all(&self.cfg.shots).is_ok() && !path.exists() && shot.save(&path);
            self.status = format!("{}{}", self.cfg.s(if ok { 44 } else { 45 }), path.display());
            self.error = !ok;
            // Not written: it opens in the editor, to be saved elsewhere. A game keeps the screen.
            let kept = if ok || self.single { None } else { Doc::new(shot) };
            if let Some(doc) = kept {
                self.edit(doc, m);
                self.toast(News { topic: Topic::Fail, title: self.studio.s(35).into(), detail: self.cfg.shots.display().to_string() });
                self.redraw();
                return;
            }
            // Back to where the button was pressed.
            if self.restore && IsWindowVisible(self.hwnd) == 0 {
                self.settings()
            } else {
                self.look_again();
            }
            self.toast(News {
                topic: if ok { Topic::Shot } else { Topic::Fail },
                title: self.studio.s(if ok { 34 } else { 35 }).into(),
                detail: path.file_name().unwrap_or_default().to_string_lossy().into(),
            });
            self.redraw();
            return;
        }
        self.stage.clear();
        self.shot = Some(shot);
        self.mode = Mode::Selection;
        self.anchor = None;
        self.mouse = (b.2 / 2, b.3 / 2);
        self.layout(b);
    }
    unsafe fn fit(&mut self) {
        if self.mode != Mode::Selection {
            return;
        }
        let b = if self.single {
            capture::monitor(self.hwnd)
        } else {
            capture::desktop()
        };
        let mut rc = zeroed();
        GetWindowRect(self.hwnd, &mut rc);
        if b != rect(rc) && b.2 > 0 && b.3 > 0 {
            self.anchor = None;
            ReleaseCapture();
            SetWindowPos(self.hwnd, HWND_TOPMOST, b.0, b.1, b.2, b.3, SWP_SHOWWINDOW);
            self.measure();
            self.redraw();
        }
    }
    unsafe fn crop(&mut self, area: R) {
        if area.2 < 2 || area.3 < 2 {
            return;
        }
        let Some(shot) = self.shot.as_ref() else {
            return;
        };
        let r = area.source(R(0, 0, self.size.0, self.size.1), shot.w, shot.h);
        let Some(doc) = shot.crop(r).and_then(|s| Doc::new(s)) else {
            self.warn(self.cfg.s(14));
            return;
        };
        let loc = POINT {
            x: area.0 + area.2 / 2,
            y: area.1 + area.3 / 2,
        };
        let mut pt = loc;
        ClientToScreen(self.hwnd, &mut pt);
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as _;
        GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut mi);
        self.shot = None;
        self.edit(doc, rect(mi.rcMonitor));
    }
    unsafe fn edit(&mut self, doc: Doc, monitor: R) {
        self.stage.clear();
        self.doc = Some(doc);
        if let Some(d) = self.doc.as_mut() {
            d.load_brush(&fs::read_to_string(self.cfg.dir.join("pincel.txt")).unwrap_or_default());
        }
        self.mode = Mode::Editor;
        self.notice.clear();
        self.layout(monitor);
    }
    unsafe fn open_popup(&mut self, target: usize, items: Vec<(usize, String)>, active: usize) {
        let anchor = self
            .hits
            .iter()
            .rev()
            .find(|(id, _)| *id == target)
            .map(|(_, r)| *r)
            .unwrap_or(R(self.size.0 / 2 - 80, self.size.1 / 2 - 20, 160, 36));
        let active_idx = items.iter().position(|(id, _)| *id == active).unwrap_or(0) as i32;
        let max_vis = 8i32;
        let max_scroll = (items.len() as i32 - max_vis).max(0);
        let scroll = (active_idx - max_vis / 2).clamp(0, max_scroll);
        self.popup = Some(Popup {
            target,
            items,
            active,
            anchor,
            scroll,
        });
        self.redraw();
    }
    unsafe fn close_popup(&mut self) {
        if self.popup.take().is_some() {
            self.redraw();
        }
    }
    unsafe fn apply_popup(&mut self, index: usize) {
        let Some(p) = self.popup.take() else {
            return;
        };
        let Some(&(chosen, _)) = p.items.get(index) else {
            return;
        };
        match p.target {
            SIZE | RATE | GAME | LENGTH => {
                let waiting = self.studio.ask;
                self.studio.apply_menu(p.target, chosen, self.hwnd, &self.cfg);
                // A game was picked for a request that was waiting for one.
                if p.target == GAME && chosen != 1 {
                    self.resume(waiting);
                }
            }
            ASK_GAME => {
                let waiting = self.studio.ask;
                self.studio.apply_menu(GAME, chosen, self.hwnd, &self.cfg);
                self.resume(waiting);
            }
            MICS => {
                self.studio.mic.choose(chosen);
                self.persist("mic.txt", &self.studio.mic.prefs());
            }
            KEY_MENU => {
                if let Some(d) = self.studio.hot.draft.as_mut() {
                    d.binding.key = chosen as u32;
                    d.waiting = false;
                    d.error.clear();
                }
            }
            31 => {
                if let Some(d) = self.doc.as_mut() {
                    d.style = chosen;
                    d.restyle();
                }
            }
            SMOOTHING | RUBBER => {
                if let Some(d) = self.doc.as_mut() {
                    if p.target == RUBBER {
                        d.whole = chosen == 1;
                    } else {
                        d.smoothing = chosen;
                    }
                    let prefs = d.brush_prefs();
                    self.persist("pincel.txt", &prefs);
                }
            }
            TEXT_SIZE => self.resize_font(chosen as i32),
            _ => {}
        }
        self.redraw();
    }
    unsafe fn finish_close(&mut self) {
        let show = self.mode != Mode::Settings && self.restore;
        if self.anchor.is_some() || self.pan.is_some() {
            ReleaseCapture();
        }
        self.close_popup();
        self.close_picker();
        self.palette = None;
        self.dialog = None;
        self.shot = None;
        // The editor gives way to the home screen in the same window.
        let stays = show && self.mode == Mode::Editor && IsWindowVisible(self.hwnd) != 0;
        if !stays {
            self.back = None;
        }
        self.stage.clear();
        self.doc = None;
        self.anchor = None;
        self.pan = None;
        self.mode = Mode::Settings;
        if !stays {
            ShowWindow(self.hwnd, SW_HIDE);
        }
        self.full = None;
        if show {
            self.settings()
        }
    }
    /// A card is open over the editor and takes the mouse and the keys.
    fn carded(&self) -> bool {
        self.picker.is_some() || self.palette.is_some() || self.asking
    }
    unsafe fn save_to(&mut self, path: &Path) {
        let Some(d) = self.doc.as_mut() else { return };
        d.finish();
        let ok = d.composed.save(path);
        if ok {
            d.dirty = false
        }
        self.notice = format!("{}{}", self.cfg.s(if ok { 44 } else { 45 }), path.display());
        if ok {
            self.done(27);
            self.stage.motion.kick((Part::Shot, 0), 720.);
        } else {
            let msg = self.notice.clone();
            self.warn(&msg);
        }
        self.redraw();
    }
    unsafe fn insert_from(&mut self, path: &Path) {
        let Some(d) = self.doc.as_mut() else { return };
        if let Some(im) = Image::open(path) {
            d.insert_image_centered(Rc::new(im));
            self.stage.motion.kick((Part::Pop, 0), 380.);
        } else {
            self.notice = format!("{}{}", self.cfg.s(35), path.display());
        }
        self.redraw();
    }
    unsafe fn confirm_dialog(&mut self) {
        let Some(dlg) = self.dialog.take() else {
            return;
        };
        if dlg.kind == DialogKind::CloseDiscard {
            self.finish_close();
        }
        self.redraw();
    }
    unsafe fn warn(&mut self, msg: &str) {
        self.close_popup();
        self.close_picker();
        self.close_palette();
        self.dialog = Some(Dialog {
            title: "Suite Print".into(),
            body: msg.into(),
            confirm: "OK".into(),
            cancel: None,
            kind: DialogKind::Info,
        });
        self.redraw();
    }
    unsafe fn close(&mut self) {
        if self.popup.is_some() {
            self.close_popup();
            return;
        }
        if self.picker.is_some() {
            self.close_picker();
            return;
        }
        if self.palette.is_some() {
            self.close_palette();
            return;
        }
        if self.dialog.is_some() {
            self.dialog = None;
            self.redraw();
            return;
        }
        if self.tour.is_some() && self.mode == Mode::Settings {
            self.close_tour();
            return;
        }
        if !self.input.is_null() {
            self.end_text(false);
            return;
        }
        self.leave_full();
        if self.doc.as_ref().is_some_and(|d| d.dirty) {
            let discard = match self.cfg.lang {
                0 => "Close without saving",
                2 => "Закрыть без сохранения",
                3 => "不保存并关闭",
                4 => "保存せずに閉じる",
                _ => "Fechar sem salvar",
            };
            self.dialog = Some(Dialog {
                title: "Suite Print".into(),
                body: self.cfg.s(46).into(),
                confirm: discard.into(),
                cancel: Some(self.cfg.s(39).into()),
                kind: DialogKind::CloseDiscard,
            });
            self.redraw();
            return;
        }
        self.finish_close();
    }
    unsafe fn begin_text(&mut self, p: P) {
        let Some(d) = self.doc.as_ref() else { return };
        let value = d.selected.map_or("", |i| d.layers[i].caption.as_str());
        self.text_at = p;
        self.input = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            wide(value).as_ptr(),
            WS_CHILD
                | WS_VISIBLE
                | ES_MULTILINE as u32
                // One line that scrolls, as it is saved; Enter still breaks lines.
                | ES_AUTOHSCROLL as u32
                | ES_AUTOVSCROLL as u32
                | ES_WANTRETURN as u32,
            0,
            0,
            10,
            10,
            self.hwnd,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        self.dress_input();
        self.measure();
        SetFocus(self.input);
    }
    unsafe fn end_text(&mut self, apply: bool) {
        if self.input.is_null() {
            return;
        }
        let mut text = vec![0; GetWindowTextLengthW(self.input) as usize + 1];
        GetWindowTextW(self.input, text.as_mut_ptr(), text.len() as i32);
        DestroyWindow(self.input);
        self.input = null_mut();
        DeleteObject(self.input_font);
        self.input_font = null_mut();
        SetFocus(self.hwnd);
        let value = from_buf(&text);
        if apply && !value.trim().is_empty() {
            let d = self.doc.as_mut().unwrap();
            d.checkpoint();
            let mut m = d.mark(self.text_at);
            m.caption = value;
            if let Some(i) = d.selected {
                m.points = d.layers[i].points.clone();
                d.layers[i] = Rc::new(m);
            } else {
                d.selected = Some(d.layers.len());
                d.layers.push(Rc::new(m));
            }
            d.render();
        }
        self.redraw();
    }

    /// Opens or closes the microphone to match what the event changed.
    unsafe fn listen(&mut self) {
        let hwnd = self.hwnd;
        let seen =
            self.mode == Mode::Settings && IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0;
        let meter = self.studio.hear(seen) && seen;
        if meter && !self.meter {
            SetTimer(hwnd, METER, 33, None);
        } else if self.meter && !meter {
            KillTimer(hwnd, METER);
        }
        self.meter = meter;
        // Nothing is kept on the graphics card while a game has the screen.
        if !seen {
            self.stage.scene.rest();
        }
        self.studio.tick(hwnd, seen);
    }
    /// "Done" check mark over the button.
    fn done(&mut self, id: usize) {
        self.stage.motion.kick((Part::Done, id), 1300.);
    }
    /// "Not possible now" shake.
    fn shake(&mut self, id: usize) {
        self.stage.motion.kick((Part::Shake, id), 380.);
    }
    /// Control to be drawn pressed in this frame, and until when at least.
    fn held(&self, now: std::time::Instant) -> (usize, Option<std::time::Instant>) {
        if self.pressed != 0 {
            return (if self.hit(self.mouse) == self.pressed { self.pressed } else { 0 }, None);
        }
        match self.tapped {
            Some((id, at)) if at + std::time::Duration::from_millis(PRESS_MS) > now => {
                (id, Some(at + std::time::Duration::from_millis(PRESS_MS)))
            }
            _ => (0, None),
        }
    }
    unsafe fn action(&mut self, id: usize) {
        if self.asking {
            return;
        }
        let hwnd = self.hwnd;
        let mut pt = zeroed();
        GetCursorPos(&mut pt);
        let p = (pt.x, pt.y);
        if id == FULL && self.input.is_null() {
            self.toggle_full();
            return;
        }
        if matches!(id, ui::WIN_MIN | ui::WIN_MAX | ui::WIN_CLOSE | ui::BACK) {
            // Posted: these change the window, which calls back into the app.
            let zoomed = IsZoomed(hwnd) != 0;
            match id {
                ui::WIN_MAX if self.full.is_some() => self.leave_full(),
                ui::WIN_MIN => _ = PostMessageW(hwnd, WM_SYSCOMMAND, SC_MINIMIZE as _, 0),
                ui::WIN_MAX => _ = PostMessageW(hwnd, WM_SYSCOMMAND, if zoomed { SC_RESTORE } else { SC_MAXIMIZE } as _, 0),
                _ => _ = PostMessageW(hwnd, WM_CLOSE, 0, 0),
            }
            return;
        }
        if id == DIALOG_OK {
            self.confirm_dialog();
            return;
        }
        if id == DIALOG_CANCEL {
            self.dialog = None;
            self.redraw();
            return;
        }
        if (TOAST..TOAST + TOAST_IDS).contains(&id) {
            self.dismiss(id);
            return;
        }
        if self.picker.is_some() && self.picker_action(id)
            || self.palette.is_some() && self.palette_action(id)
        {
            return;
        }
        if id >= MENU_ITEM {
            self.apply_popup(id - MENU_ITEM);
            return;
        }
        if self.mode == Mode::Settings {
            match id {
                EDIT_KEY..=EDIT_LAST => self.begin_key(id - EDIT_KEY),
                ROW_KEY..=ROW_LAST => self.begin_key(id - ROW_KEY),
                _ if (ui::TAB..ui::TAB + ui::TABS).contains(&id) => self.choose_tab(id - ui::TAB),
                _ if (ui::DELAY..ui::DELAY + ui::DELAYS.len()).contains(&id) => {
                    self.cfg.delay = ui::DELAYS[id - ui::DELAY];
                    self.persist("delay.txt", &self.cfg.delay.to_string());
                }
                KEY_CTRL..=KEY_RECORD => {
                    self.edit_key(id, p);
                    return;
                }
                SIZE | RATE | GAME | LENGTH => {
                    if self.studio.running.is_some() {
                        self.studio.invoke(id, hwnd, p, &self.cfg, false);
                        self.shake(id);
                    } else if let Some((items, active)) = self.studio.menu_data(id) {
                        self.open_popup(id, items, active);
                        return;
                    }
                }
                MIC => {
                    self.studio.mic.on ^= true;
                    self.persist("mic.txt", &self.studio.mic.prefs());
                }
                ASK_GAME => {
                    // The game in focus is no answer here: this window has it.
                    let items: Vec<_> = self.studio.menu_data(GAME).map_or(vec![], |m| m.0).into_iter().skip(1).collect();
                    if items.is_empty() {
                        self.shake(ASK_GAME);
                    } else {
                        self.open_popup(ASK_GAME, items, 0);
                        return;
                    }
                }
                ASK_ALL => {
                    let waiting = self.studio.ask;
                    if self.studio.cfg.game {
                        self.studio.invoke(AUDIO, hwnd, p, &self.cfg, false);
                    }
                    self.resume(waiting);
                }
                ASK_NO => {
                    self.studio.ask = None;
                    self.studio.note.clear();
                    self.studio.bad = false;
                }
                MICS => {
                    let first = self.studio.s(42);
                    let (items, active) = self.studio.mic.menu(first);
                    self.open_popup(MICS, items, active);
                    return;
                }
                REC..=RC => {
                    let ignored = self.studio.stopping || id == FOLDER;
                    self.studio.invoke(id, hwnd, p, &self.cfg, false);
                    if ignored {
                    } else if id == CLIP && self.studio.replay {
                        self.clipped();
                    } else if self.studio.bad {
                        self.shake(id);
                    }
                }
                11 | ui::AREA => {
                    self.cfg.quick = !self.cfg.quick;
                    self.persist("quick-save.txt", if self.cfg.quick { "1" } else { "" });
                }
                ui::PLATES => {
                    let still = self.stage.motion.reduced || self.stage.motion.instant;
                    self.stage.scene.tap(still);
                }
                13 => self.request(true),
                ui::TOUR_OPEN => self.open_tour(),
                ui::HELP..=ui::HELP_LAST => {
                    self.explain(id - ui::HELP);
                    return;
                }
                ui::TOUR_NEXT..=ui::TOUR_SKIP => self.tour_action(id),
                recent::SHOT..recent::SHOT_END => {
                    self.open_recent(id - recent::SHOT, id);
                    return;
                }
                ui::LATEST => {
                    self.open_recent(0, id);
                    return;
                }
                49 => {
                    if let Err(e) = fs::create_dir_all(&self.cfg.shots) {
                        self.warn(&e.to_string());
                    } else {
                        ShellExecuteW(
                            hwnd,
                            wide("open").as_ptr(),
                            wide(&self.cfg.shots.to_string_lossy()).as_ptr(),
                            null(),
                            null(),
                            SW_SHOWNORMAL,
                        );
                    }
                }
                _ => {}
            }
            self.redraw();
            return;
        }
        if !self.input.is_null() {
            match id {
                39 | 40 => self.end_text(id == 40),
                35 => self.open_picker(),
                _ => {}
            }
            return;
        }
        let Some(d) = self.doc.as_mut() else { return };
        self.notice.clear();
        match id {
            ERASER => d.set(Tool::Eraser),
            SPLIT => d.split_up(),
            20..=24 => d.set([Tool::Pen, Tool::Arrow, Tool::Box, Tool::Mask, Tool::Text][id - 20]),
            25 => {
                self.open_files(false);
                return;
            }
            26 => {
                d.finish();
                let ok = d.composed.copy(hwnd);
                self.notice = self.cfg.s(if ok { 54 } else { 63 }).into();
                if ok {
                    self.done(26);
                } else {
                    self.shake(26);
                }
            }
            27 => {
                d.finish();
                self.open_files(true);
                return;
            }
            28 | 29 => d.history(id == 29),
            30 => {
                self.open_palette();
                return;
            }
            _ if (ui::STYLES..ui::STYLES + 4).contains(&id) => {
                d.style = id - ui::STYLES;
                d.restyle();
            }
            _ if (ui::MODES..ui::MODES + 2).contains(&id) => {
                d.whole = id == ui::MODES + 1;
                let prefs = d.brush_prefs();
                self.persist("pincel.txt", &prefs);
            }
            70..=75 => self.set_ink(SWATCHES[id - 70], false),
            31 => {
                let lang = self.cfg.lang;
                let items = match d.tool {
                    Tool::Pen => (24..28).map(|n| self.cfg.s(n).to_string()).enumerate().collect(),
                    Tool::Arrow => ui::words(29, 3, lang),
                    _ => ui::words(32, 3, lang),
                };
                let active = d.style;
                self.open_popup(31, items, active);
                return;
            }
            SMOOTHING => {
                let (items, active) = (ui::words(23, 4, self.cfg.lang), d.smoothing);
                self.open_popup(SMOOTHING, items, active);
                return;
            }
            RUBBER => {
                let (items, active) = (ui::words(27, 2, self.cfg.lang), d.whole as usize);
                self.open_popup(RUBBER, items, active);
                return;
            }
            SIZE_LESS | SIZE_MORE => {
                d.resize_tool(d.tool_size() + if id == SIZE_MORE { 1 } else { -1 });
                // The circle shows up for a moment.
                self.stage.motion.kick((Part::Size, 0), 900.);
            }
            35 => {
                self.open_picker();
                return;
            }
            TEXT_LESS | TEXT_MORE => self.step_font(id == TEXT_MORE),
            TEXT_SIZE => {
                let items: Vec<_> =
                    FONT_SIZES.into_iter().map(|n| (n as usize, format!("{n} px"))).collect();
                let active = d.font.lfHeight.unsigned_abs() as usize;
                self.open_popup(TEXT_SIZE, items, active);
                return;
            }
            REMOVE => d.remove(),
            36 | 38 => d.zoom_by(if id == 38 { 1. } else { -1. }),
            37 => d.zoom_to(1.),
            _ => {}
        }
        self.redraw();
    }
    /// Follows the mouse with the size slider. Taken by the ball, it does not
    /// jump; pressed elsewhere, the ball goes there.
    unsafe fn size_drag(&mut self, x: i32, first: bool) {
        let Some(r) = self.hits.iter().find(|h| h.0 == SIZE_BAR).map(|h| h.1) else { return };
        let (from, len) = ui::track(r, self.scale);
        let Some(d) = self.doc.as_mut() else { return };
        if first {
            let off = x as f32 - (from + len * ui::size_place(d.tool_size(), d.least()));
            self.grip = if off.abs() <= 11. * self.scale as f32 { off } else { 0. };
            d.sizing = Some(false);
        }
        d.size_to(ui::size_at((x as f32 - self.grip - from) / len, d.least()));
        self.redraw();
    }
    unsafe fn mouse_event(&mut self, msg: u32, p: P) {
        if self.asking {
            return;
        }
        let prev = self.hit(self.mouse);
        self.mouse = p;
        if self.mode == Mode::Selection {
            match msg {
                WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                    self.anchor = Some(p);
                    SetCapture(self.hwnd);
                }
                WM_LBUTTONUP => {
                    let r = self.selection();
                    self.anchor = None;
                    ReleaseCapture();
                    self.crop(r);
                }
                WM_RBUTTONDOWN => self.close(),
                WM_MOUSEMOVE if self.anchor.is_none() => return,
                _ => {}
            }
            self.redraw();
            return;
        }
        let hit = self.hit(p);
        let area = self.area();
        if msg == WM_MOUSEMOVE {
            if prev != hit {
                self.redraw();
            }
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut track);
        }
        // Buttons run on release, so the press is visible and can be cancelled
        // by dragging away.
        if self.pressed != 0 {
            if self.pressed == FONT_BAR && msg == WM_MOUSEMOVE {
                self.picker_drag(p.1);
            }
            if matches!(self.pressed, ui::PAL_BOARD | ui::PAL_HUE) && matches!(msg, WM_MOUSEMOVE | WM_LBUTTONUP) {
                self.palette_drag(self.pressed, p, msg == WM_MOUSEMOVE);
            }
            if self.pressed == SIZE_BAR && msg == WM_MOUSEMOVE {
                self.size_drag(p.0, false);
            }
            if msg == WM_LBUTTONUP {
                let id = std::mem::take(&mut self.pressed);
                if let Some(d) = self.doc.as_mut() {
                    d.size_end();
                }
                ReleaseCapture();
                self.redraw();
                if id == hit {
                    self.action(id);
                }
            }
            return;
        }
        if msg == WM_LBUTTONDOWN || msg == WM_LBUTTONDBLCLK {
            if self.popup.is_some() && hit < MENU_ITEM {
                self.close_popup();
                return;
            }
            if self.picker.is_some() && hit == 0 {
                self.close_picker();
                return;
            }
            if self.palette.is_some() && hit == 0 {
                self.close_palette();
                return;
            }
            if hit == FONT_BAR {
                self.picker_drag(p.1);
            }
            if matches!(hit, ui::PAL_BOARD | ui::PAL_HUE) {
                self.palette_drag(hit, p, true);
            }
            if hit == SIZE_BAR && self.input.is_null() {
                self.size_drag(p.0, true);
            }
            if hit != 0 {
                self.tapped = Some((hit, std::time::Instant::now()));
                if on_press(hit) {
                    self.action(hit);
                } else {
                    self.pressed = hit;
                    SetCapture(self.hwnd);
                }
                self.redraw();
                return;
            }
            if !self.input.is_null() || self.dialog.is_some() {
                return;
            }
        }
        if self.mode != Mode::Editor || !self.input.is_null() || self.dialog.is_some() || self.popup.is_some() || self.carded() {
            return;
        }
        let d = self.doc.as_mut().unwrap();
        let v = d.view(area);
        let pixel = d.pixel(p, v);
        // The magnets feel the same at any zoom. Shift lets go of them.
        d.reach = if GetKeyState(VK_SHIFT as i32) < 0 {
            0.
        } else {
            (5. * self.scale * d.base.w as f64 / v.2 as f64).max(1.) as f32
        };
        d.strict = GetKeyState(VK_SHIFT as i32) < 0;
        d.grain = d.base.w as f32 / v.2 as f32;
        match msg {
            WM_RBUTTONDOWN if area.inside(p) => {
                self.pan = Some((p, d.offset(area)));
                SetCapture(self.hwnd);
            }
            WM_RBUTTONUP => {
                self.pan = None;
                ReleaseCapture();
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if v.inside(p) && area.inside(p) => {
                self.notice.clear();
                let at = d.free(p, v);
                let mine = d.on_selected(at);
                let busy = d.selected.is_some() || d.top(at).is_some();
                if msg == WM_LBUTTONDBLCLK && d.tool == Tool::Pen && d.isolate(at) {
                    SetCapture(self.hwnd);
                } else if d.tool.draws() && !mine && busy {
                    self.press = Some(p);
                    SetCapture(self.hwnd);
                } else if d.top(at).is_some_and(|i| d.layers[i].tool != d.tool)
                    && !mine
                    && d.tool != Tool::Eraser
                {
                    // Between tools, the one that made what is under the mouse
                    // takes over.
                    d.pick(at);
                    SetCapture(self.hwnd);
                } else if msg == WM_LBUTTONDBLCLK && d.tool == Tool::Text && d.selected.is_some() {
                    self.begin_text(pixel);
                } else if d.start(pixel) {
                    self.begin_text(pixel);
                } else if d.drag.is_some() {
                    SetCapture(self.hwnd);
                }
            }
            WM_MOUSEMOVE => {
                let rubbing = d.tool == Tool::Eraser;
                if let Some((a, old)) = self.pan {
                    d.pan_to(area, (old.0 + p.0 - a.0, old.1 + p.1 - a.1));
                } else if let Some(from) = self.press {
                    if (p.0 - from.0).abs().max((p.1 - from.1).abs()) < 4 {
                        return;
                    }
                    self.press = None;
                    d.start(d.pixel(from, v));
                    d.drag_to(p, v);
                } else if d.drag.is_some() {
                    d.drag_to(p, v);
                } else if !rubbing {
                    // The eraser shows its size around the pointer.
                    return;
                }
            }
            WM_LBUTTONUP => {
                if let Some(from) = self.press.take() {
                    ReleaseCapture();
                    if d.pick(d.free(from, v)) {
                        d.finish();
                    } else {
                        d.deselect();
                    }
                } else if d.drag.is_some() {
                    d.drag_to(p, v);
                    d.finish();
                    ReleaseCapture();
                }
            }
            _ => return,
        }
        self.redraw();
    }
    /// The normal pointer, and a hand on the handles of a picture.
    fn canvas_cursor(&self) -> windows_sys::core::PCWSTR {
        let Some(d) = self.doc.as_ref().filter(|d| d.tool == Tool::Image || d.tool.draws()) else {
            return IDC_ARROW;
        };
        let v = d.view(self.area());
        let kind = match &d.drag {
            Some((_, _, kind)) => Some(*kind),
            None => d.grip(d.free(self.mouse, v)).map(|g| g.1),
        };
        match kind {
            Some(DragKind::Resize | DragKind::Rotate | DragKind::Tip(_)) => IDC_HAND,
            _ => IDC_ARROW,
        }
    }
    /// Turns on what was waiting for the sound to be chosen.
    unsafe fn resume(&mut self, waiting: Option<usize>) {
        if let Some(id) = waiting {
            self.studio.invoke(id, self.hwnd, (0, 0), &self.cfg, false);
        }
    }
    unsafe fn choose_tab(&mut self, tab: usize) {
        if tab != self.tab {
            self.tab = tab;
            self.stage.motion.kick((Part::Tab, 0), 110.);
            self.redraw();
        }
    }
    unsafe fn keyboard(&mut self, key: usize) {
        if self.asking {
            return;
        }
        let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
        if self.popup.is_some() {
            if key == 27 {
                self.close_popup();
            }
            return;
        }
        if self.picker.is_some() {
            self.picker_key(key);
            return;
        }
        if self.palette.is_some() {
            if key == 13 || key == 27 {
                self.close_palette();
            }
            return;
        }
        if self.dialog.is_some() {
            if key == 27 {
                self.dialog = None;
                self.redraw();
            } else if key == 13 {
                self.confirm_dialog();
            }
            return;
        }
        if self.tour.is_some() && self.mode == Mode::Settings && key != VK_F11 as usize {
            self.tour_key(key);
            return;
        }
        if key == VK_F1 as usize && self.mode == Mode::Settings && self.pressed == 0 {
            self.open_tour();
            return;
        }
        if !self.input.is_null() {
            if key == 27 || ctrl && key == 13 {
                self.end_text(key != 27)
            }
            return;
        }
        // A drag or a held slider owns the keys until it ends.
        let dragging = self.pressed != 0
            || self.doc.as_ref().is_some_and(|d| d.drag.is_some() || d.sizing.is_some());
        const F11: usize = VK_F11 as usize;
        // Only with the window focused: it is never a global shortcut.
        if key == F11 && self.mode != Mode::Selection {
            let busy = self.pressed != 0
                || self.pan.is_some()
                || self.press.is_some()
                || self.doc.as_ref().is_some_and(|d| d.drag.is_some());
            if !busy {
                self.toggle_full();
            }
        } else if key == 27 && self.full.is_some() {
            self.leave_full();
        } else if self.mode == Mode::Settings && (key == VK_TAB as usize && ctrl || key == VK_LEFT as usize || key == VK_RIGHT as usize) {
            let back = key == VK_LEFT as usize || key == VK_TAB as usize && GetKeyState(VK_SHIFT as i32) < 0;
            self.choose_tab((self.tab + if back { ui::TABS - 1 } else { 1 }) % ui::TABS);
        } else if key == 27 {
            if self.doc.as_ref().is_some_and(|d| d.tool == Tool::Image) {
                self.doc.as_mut().unwrap().set(Tool::Pen);
                self.redraw();
            } else if let Some(d) = self.doc.as_mut().filter(|d| d.selected.is_some()) {
                d.finish();
                d.deselect();
                self.redraw();
            } else {
                self.close()
            }
        } else if self.mode == Mode::Selection && key == 32 {
            self.crop(R(0, 0, self.size.0, self.size.1));
        } else if self.mode == Mode::Editor && !dragging {
            if ctrl {
                match key {
                    83 => self.action(27),
                    67 => self.action(26),
                    90 if GetKeyState(VK_SHIFT as i32) < 0 => self.action(29),
                    90 => self.action(28),
                    89 => self.action(29),
                    48 => self.action(37),
                    _ => {}
                }
            } else if key == 46 {
                self.doc.as_mut().unwrap().remove();
                self.redraw();
            } else if let Some(i) = b"PART".iter().position(|k| *k as usize == key) {
                self.action([20, 21, 22, 24][i]);
            } else if key == b'E' as usize {
                self.action(ERASER);
            }
        }
    }
    unsafe fn event(&mut self, msg: u32, w: usize, l: isize) -> Option<isize> {
        let hwnd = self.hwnd;
        match msg {
            WM_PAINT => {
                let mut ps = zeroed();
                let dc = BeginPaint(hwnd, &mut ps);
                ui::paint(self, dc);
                EndPaint(hwnd, &ps);
            }
            // The window has no title bar of its own: the header takes its place.
            WM_NCHITTEST if self.mode != Mode::Selection && self.full.is_none() => {
                let on = DefWindowProcW(hwnd, msg, w, l);
                if on != HTCLIENT as isize {
                    return Some(on);
                }
                let mut p = POINT { x: l as i16 as i32, y: (l >> 16) as i16 as i32 };
                ScreenToClient(hwnd, &mut p);
                let edge = GetSystemMetrics(SM_CYFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER);
                if p.y < edge.min(self.unit(10)) && IsZoomed(hwnd) == 0 {
                    return Some(match p.x {
                        x if x < edge * 2 => HTTOPLEFT,
                        x if x >= self.size.0 - edge * 2 => HTTOPRIGHT,
                        _ => HTTOP,
                    } as isize);
                }
                let head = p.y < self.unit(ui::HEADER) && self.hit((p.x, p.y)) == 0;
                return Some(if head { HTCAPTION } else { HTCLIENT } as isize);
            }
            // A menu would stay behind while the window moves.
            WM_NCLBUTTONDOWN if self.popup.is_some() || self.picker.is_some() || self.palette.is_some() => {
                self.close_popup();
                self.close_picker();
                self.close_palette();
            }
            // No menu of Windows over the header.
            WM_NCRBUTTONUP if w == HTCAPTION as usize => {}
            WM_CLOSE if self.studio.hot.draft.is_some() => self.edit_key(KEY_CANCEL, (0, 0)),
            WM_CLOSE if self.asking => _ = SetForegroundWindow(GetLastActivePopup(hwnd)),
            WM_CLOSE => self.close(),
            WM_QUERYENDSESSION => return Some(1),
            WM_ENDSESSION if w != 0 => self.studio.end(hwnd),
            WM_SIZE => {
                if w == SIZE_MINIMIZED as usize && self.mode == Mode::Settings {
                    self.studio.hot.draft = None;
                    ShowWindow(hwnd, SW_HIDE);
                } else if w != SIZE_MINIMIZED as usize {
                    self.palette = None;
                    // A menu would be left where its button was.
                    if self.mode == Mode::Settings {
                        self.popup = None;
                    }
                    self.measure();
                    self.redraw();
                }
            }
            WM_GETMINMAXINFO if self.mode == Mode::Settings && self.full.is_none() => {
                // From the base: the scale grows with the window.
                let least = |x: i32| (self.base * x as f64).round() as i32;
                let least = outer((least(HOME_MIN.0), least(HOME_MIN.1)), GetWindowLongPtrW(hwnd, GWL_STYLE) as u32);
                let mut mi: MONITORINFO = zeroed();
                mi.cbSize = size_of::<MONITORINFO>() as _;
                GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi);
                let work = rect(mi.rcWork);
                let limits = &mut *(l as *mut MINMAXINFO);
                limits.ptMinTrackSize = POINT { x: least.2.min(work.2), y: least.3.min(work.3) };
            }
            WM_GETMINMAXINFO if self.mode == Mode::Editor => {
                let limits = &mut *(l as *mut MINMAXINFO);
                limits.ptMinTrackSize = POINT { x: 700, y: 450 };
            }
            WM_DISPLAYCHANGE => {
                PostMessageW(hwnd, WM_APP + 3, 0, 0);
            }
            n if n == WM_APP + 3 => {
                // Also posted after a display change: the monitor may be gone.
                self.leave_full();
                self.fit();
            }
            specimen::DRAWN if self.mode == Mode::Editor => self.redraw(),
            recent::READY => {
                if let Some(list) = recent::taken() {
                    // Something newer than all that was here.
                    let fresh = self.recent.as_ref().is_some_and(|old| {
                        list.first().is_some_and(|n| old.iter().all(|o| o.path != n.path) && old.first().is_none_or(|o| n.newer(o)))
                    });
                    self.recent = Some(list);
                    if fresh && self.mode == Mode::Settings && IsWindowVisible(hwnd) != 0 {
                        self.landed();
                    }
                    if self.mode == Mode::Settings {
                        self.redraw();
                    }
                }
            }
            // Back from another program, which may have deleted a capture.
            WM_ACTIVATE if w & 0xffff != 0 && self.mode == Mode::Settings && !self.waiting => {
                self.look_again();
                return None;
            }
            n if n == self.taskbar => {
                tray(hwnd, NIM_ADD);
                self.studio.icon(hwnd);
            }
            WM_KEYDOWN | WM_SYSKEYDOWN
                if self.studio.hot.draft.is_some()
                    && self.popup.is_none()
                    && !(msg == WM_SYSKEYDOWN && w == VK_F4 as usize) =>
            {
                if l & (1 << 30) == 0 {
                    self.capture_key(msg, w, l);
                }
            }
            WM_KEYUP | WM_SYSKEYUP if self.studio.hot.draft.is_some() && self.popup.is_none() => self.key_up(w),
            WM_KILLFOCUS if self.studio.hot.draft.is_some() => {
                self.hold_keys(0);
                return None;
            }
            WM_HOTKEY if self.studio.hot.draft.is_some() && GetForegroundWindow() == hwnd => {
                self.capture_key(msg, w, l)
            }
            WM_HOTKEY if self.studio.hot.action(w).is_some() => {
                let action = self.studio.hot.action(w).unwrap();
                self.studio.invoke(action, hwnd, (0, 0), &self.cfg, true);
                self.answer_first();
                if action == CLIP && self.studio.replay {
                    self.clipped();
                }
                if self.mode == Mode::Settings {
                    self.redraw();
                }
            }
            MOUSE_LEFT => {
                if self.mode != Mode::Selection && self.pressed == 0 {
                    self.mouse = (-1, -1);
                    self.redraw();
                }
                return None;
            }
            WM_SETTINGCHANGE => {
                self.stage.motion.reduced = reduced_motion();
                return None;
            }
            WM_TIMER if w == POLL => {
                let was = self.studio.shown();
                self.studio.poll(hwnd);
                if self.mode == Mode::Settings && was != self.studio.shown() {
                    self.redraw();
                }
            }
            WM_TIMER if w == CLOCK => {
                self.studio.turned();
                self.redraw();
            }
            WM_HOTKEY if self.hot != 0 && w == self.hot as usize => {
                self.studio.hot.draft = None;
                self.request(false)
            }
            // Paints only when a light goes on or off.
            WM_TIMER if w == METER => {
                if self.studio.mic.moved() {
                    self.redraw();
                }
            }
            WM_TIMER if w == TOAST_TIMER => self.expire(),
            WM_TIMER if w == 11 => {
                KillTimer(hwnd, 11);
                self.waiting = false;
                self.grab(self.delayed_shortcut);
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN
            | WM_RBUTTONUP => self.mouse_event(msg, (l as i16 as i32, (l >> 16) as i16 as i32)),
            WM_CAPTURECHANGED => {
                self.pan = None;
                self.press = None;
                self.pressed = 0;
                if let Some(d) = self.doc.as_mut() {
                    d.finish();
                    d.size_end();
                }
                self.redraw();
            }
            WM_MOUSEWHEEL if self.popup.is_some() => {
                if let Some(p) = self.popup.as_mut() {
                    let delta = if (w >> 16) as i16 > 0 { -1 } else { 1 };
                    let max_scroll = (p.items.len() as i32 - 8).max(0);
                    p.scroll = (p.scroll + delta).clamp(0, max_scroll);
                    self.redraw();
                }
            }
            WM_MOUSEWHEEL if self.picker.is_some() => self.picker_wheel((w >> 16) as i16 > 0),
            WM_MOUSEWHEEL if self.palette.is_some() => {}
            WM_MOUSEWHEEL if self.asking => {}
            WM_MOUSEWHEEL if self.mode == Mode::Editor => {
                let (area, p, turn) = (self.area(), self.mouse, (w >> 16) as i16);
                let closer = turn > 0;
                if self.hit(p) == SIZE_BAR {
                    self.action(if closer { SIZE_MORE } else { SIZE_LESS });
                } else if !area.inside(p) {
                    self.action(if closer { 38 } else { 36 });
                } else if self.input.is_null() && self.dialog.is_none() {
                    if let Some(d) = self.doc.as_mut() {
                        // Touchpads send fractions of a notch.
                        d.zoom_by(turn as f64 / 120.);
                    }
                    self.redraw();
                }
            }
            // Holding F11 must not flicker in and out.
            WM_KEYDOWN if w == VK_F11 as usize && l & (1 << 30) != 0 => {}
            // Nor may holding Enter run through the tutorial.
            WM_KEYDOWN if self.tour.is_some() && self.mode == Mode::Settings && l & (1 << 30) != 0 => {}
            WM_KEYDOWN => self.keyboard(w),
            WM_CHAR if self.picker.is_some() => self.picker_type(w),
            WM_CHAR if self.palette.is_some() => self.palette_type(w),
            ui::ANSWER => self.files_answer(),
            WM_SETCURSOR if (l & 0xffff) == HTCLIENT as isize => {
                let cursor = if self.mode == Mode::Selection {
                    IDC_CROSS
                } else if matches!(self.hit(self.mouse), FONT_CARD | ui::PAL_CARD) {
                    IDC_ARROW
                } else if self.hit(self.mouse) > 0 {
                    IDC_HAND
                } else if self.carded() {
                    IDC_ARROW
                } else if self.mode == Mode::Editor && self.input.is_null() {
                    self.canvas_cursor()
                } else {
                    IDC_ARROW
                };
                SetCursor(LoadCursorW(null_mut(), cursor));
                return Some(1);
            }
            WAKE => {
                if self.mode == Mode::Settings && !self.waiting {
                    self.settings()
                } else {
                    if IsIconic(hwnd) != 0 {
                        ShowWindow(hwnd, SW_RESTORE);
                    }
                    SetForegroundWindow(hwnd);
                }
            }
            TRAY if self.mode == Mode::Settings && !self.waiting => match l as u32 {
                WM_LBUTTONDBLCLK => self.settings(),
                WM_RBUTTONUP => {
                    self.studio.hot.draft = None;
                    self.redraw();
                    let mut pt = zeroed();
                    GetCursorPos(&mut pt);
                    ui::open_tray(self, (pt.x, pt.y));
                }
                _ => {}
            },
            ui::PICK if self.mode == Mode::Settings && !self.waiting => match w {
                REC..=FOLDER | PAUSE | MIC | 49 => {
                    self.action(w);
                    // "Game only" with no game asks the question here.
                    if self.studio.ask.is_some() {
                        self.answer_first();
                        self.settings();
                    }
                }
                4 => self.request(true),
                6 => self.settings(),
                7 => self.studio.quit(),
                _ => {}
            },
            _ => return None,
        }
        Some(0)
    }
}
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_ERASEBKGND {
        return 1;
    }
    if msg == WM_NCCALCSIZE && w != 0 && GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION {
        // The whole window but its side borders is ours. The styles stay, so
        // Windows still snaps, animates and shades it.
        let area = &mut (*(l as *mut NCCALCSIZE_PARAMS)).rgrc[0];
        let top = area.top;
        let done = DefWindowProcW(hwnd, msg, w, l);
        let over = GetSystemMetrics(SM_CYFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER);
        area.top = top + if IsZoomed(hwnd) != 0 { over } else { 0 };
        if IsZoomed(hwnd) != 0 {
            spare_taskbar(area);
        }
        return done;
    }
    if msg == WM_CTLCOLOREDIT {
        let dc = w as HDC;
        SetTextColor(dc, bgr(ui::FG));
        SetBkColor(dc, bgr(ui::WELL));
        SetDCBrushColor(dc, bgr(ui::WELL));
        return GetStockObject(DC_BRUSH) as isize;
    }
    let result = APP.with(|cell| match cell.try_borrow_mut() {
        Ok(mut a) => {
            let app = a.as_mut()?;
            let result = app.event(msg, w, l);
            app.listen();
            app.announce();
            result
        }
        // A dialog holds the app: the hotkey must not be lost.
        Err(_) => {
            if msg == WM_HOTKEY {
                busy_hotkey(w);
            }
            None
        }
    });
    if let Some(r) = result {
        return r;
    }
    // Native modal dialogs dispatch nested messages; never reborrow the editor.
    if msg == WM_CLOSE {
        return 0;
    }
    DefWindowProcW(hwnd, msg, w, l)
}
/// A window over the whole screen would keep a hidden taskbar from coming up:
/// it gets two pixels of its edge.
unsafe fn spare_taskbar(area: &mut RECT) {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as _;
    GetMonitorInfoW(MonitorFromRect(area, MONITOR_DEFAULTTONEAREST), &mut mi);
    for edge in [ABE_LEFT, ABE_TOP, ABE_RIGHT, ABE_BOTTOM] {
        let mut bar: APPBARDATA = zeroed();
        bar.cbSize = size_of::<APPBARDATA>() as _;
        (bar.uEdge, bar.rc) = (edge, mi.rcMonitor);
        if SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut bar) != 0 {
            match edge {
                ABE_LEFT => area.left += 2,
                ABE_TOP => area.top += 2,
                ABE_RIGHT => area.right -= 2,
                _ => area.bottom -= 2,
            }
        }
    }
}
/// The size of a window with `inner` left for the app. It has no title bar.
unsafe fn outer(inner: P, style: u32) -> R {
    let mut rc = R(0, 0, inner.0, inner.1).win();
    AdjustWindowRectEx(&mut rc, style, 0, 0);
    rc.top = 0;
    rect(rc)
}
/// Whether the plates of the home screen are breathing: only while the window
/// has the focus and nothing is over it.
unsafe fn breathing(hwnd: HWND) -> bool {
    let on = APP.with(|a| {
        let app = a.try_borrow();
        app.is_ok_and(|a| {
            a.as_ref().is_some_and(|a| {
                let open = a.popup.is_none() && a.dialog.is_none() && a.tour.is_none() && a.studio.hot.draft.is_none();
                a.mode == Mode::Settings && open && !a.stage.motion.reduced && a.stage.scene.lively()
            })
        })
    });
    on && GetForegroundWindow() == hwnd && IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0
}
/// Whether the next frame would differ. A hidden window never animates.
unsafe fn animating(hwnd: HWND) -> bool {
    let busy = APP.with(|a| {
        let app = a.try_borrow();
        app.is_ok_and(|a| a.as_ref().is_some_and(|a| a.stage.motion.busy() || a.mode == Mode::Settings && a.stage.scene.busy()))
    });
    busy && IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0
}
/// Whether something on the canvas is following the mouse.
fn dragging() -> bool {
    APP.with(|a| {
        let app = a.try_borrow();
        app.is_ok_and(|a| {
            let app = a.as_ref();
            app.is_some_and(|a| a.pan.is_some() || a.doc.as_ref().is_some_and(|d| d.drag.is_some() || d.sizing.is_some()))
        })
    })
}
/// Waits for the screen to refresh, instead of a timer that drifts from it.
unsafe fn next_frame() {
    #[cfg(test)]
    FRAMES.with(|f| f.borrow_mut().push(std::time::Instant::now()));
    if DwmFlush() != 0 {
        Sleep(10);
    }
}
#[cfg(test)]
thread_local! {static FRAMES: RefCell<Vec<std::time::Instant>> = RefCell::default();}
/// Runs until the application quits.
unsafe fn message_loop(hwnd: HWND) {
    let mut msg: MSG = zeroed();
    // When the plates take their next breath.
    let mut breath = std::time::Instant::now();
    loop {
        if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 {
            // With no visible part there is nothing to update: just wait.
            let show = animating(hwnd) && {
                InvalidateRect(hwnd, null(), 0);
                GetUpdateRect(hwnd, null_mut(), 0) != 0
            };
            let menu = ui::tray_frame();
            if show {
                UpdateWindow(hwnd);
            }
            if show || menu {
                next_frame();
            } else if breathing(hwnd) {
                // Slow movement: half the frames look the same.
                let left = breath.saturating_duration_since(std::time::Instant::now()).as_millis() as u32;
                if left == 0 || MsgWaitForMultipleObjects(0, null(), 0, left, QS_ALLINPUT) == WAIT_TIMEOUT {
                    breath = std::time::Instant::now() + std::time::Duration::from_millis(33);
                    InvalidateRect(hwnd, null(), 0);
                    UpdateWindow(hwnd);
                }
            } else {
                WaitMessage();
            }
            continue;
        }
        if msg.message == WM_QUIT {
            break;
        }
        if msg.hwnd != hwnd
            && msg.message == WM_KEYDOWN
            && !ui::is_tray(msg.hwnd)
            && (msg.wParam == 27 || msg.wParam == 13 && GetKeyState(VK_CONTROL as _) < 0)
        {
            PostMessageW(hwnd, WM_KEYDOWN, msg.wParam, 0);
            continue;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
        // Moving the mouse also paints: one frame per screen refresh is enough.
        if msg.message == WM_PAINT && msg.hwnd == hwnd && (animating(hwnd) || dragging()) {
            next_frame();
        }
    }
}
fn main() {
    unsafe {
        SetProcessDPIAware();
        let mut token = 0;
        let init = gp::GdiplusStartupInput {
            GdiplusVersion: 1,
            ..zeroed()
        };
        if gp::GdiplusStartup(&mut token, &init, null_mut()) != 0 {
            return;
        }
        load_fonts();
        let class = wide("SuitePrint.Native.2");
        let event = CreateEventW(
            null(),
            0,
            0,
            wide("Local\\ScreenShotGlass.Open.6FD09C43").as_ptr(),
        );
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // The other one may still be opening its window.
            for _ in 0..15 {
                let prev = FindWindowW(class.as_ptr(), null());
                if !prev.is_null() {
                    // Only who has the focus can give it away.
                    AllowSetForegroundWindow(u32::MAX);
                    PostMessageW(prev, WAKE, 0, 0);
                    return;
                }
                Sleep(100);
            }
            SetEvent(event);
            ui::notice(Prefs::load().lang);
            return;
        }
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW,
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            hIcon: app_icon(),
            ..zeroed()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Suite Print").as_ptr(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            ui::W,
            ui::H,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        DwmSetWindowAttribute(hwnd, 20, (&1i32 as *const i32).cast(), 4);
        // Black title bar. Windows 10 ignores this attribute.
        DwmSetWindowAttribute(hwnd, 35, (&0i32 as *const i32).cast(), 4);
        let mut app = App::new(hwnd);
        // Single instance is already checked above, so no file is in progress.
        record::recover(app.studio.cfg.ff.clone(), app.studio.cfg.folder.clone());
        tray(hwnd, NIM_ADD);
        app.settings();
        app.welcome();
        APP.with(|a| *a.borrow_mut() = Some(app));
        InvalidateRect(hwnd, null(), 0);
        APP.with(|a| {
            if let Some(app) = &*a.borrow() {
                gpu::prepare(app.studio.cfg.clone(), app.cfg.dir.clone(), hwnd);
            }
        });
        message_loop(hwnd);
        APP.with(|a| {
            if let Some(mut app) = a.borrow_mut().take() {
                if let Some(job) = app.studio.running.take() {
                    let _ = job.tx.send(record::Action::Exit);
                    let _ = job.handle.join();
                }
                app.studio.hot.release(hwnd);
                UnregisterHotKey(hwnd, app.hot);
            }
        });
        tray(hwnd, NIM_DELETE);
        DestroyWindow(hwnd);
        CloseHandle(event);
        gp::GdiplusShutdown(token);
    }
}

#[cfg(test)]
mod tests;
