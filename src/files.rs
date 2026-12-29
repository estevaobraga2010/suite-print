//! Where to save a capture and which picture to insert, drawn like the rest of
//! the application instead of the white windows of Windows. Folders and pictures
//! are read by other threads: a disk that sleeps must not freeze the window.
use super::*;
use std::os::windows::fs::MetadataExt;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

/// Posted when a folder, the drives or a picture are ready.
pub const ANSWER: u32 = WM_APP + 7;
pub const FILE_CARD: usize = 820;
pub const FILE_OK: usize = 821;
pub const FILE_NO: usize = 822;
pub const FILE_UP: usize = 823;
pub const FILE_BAR: usize = 824;
const FILE_NAME: usize = 825;
pub const FILE_PLACE: usize = 830;
const PLACES: usize = 40;
pub const FILE_ITEM: usize = 100_000;

const ROW_H: i32 = 38;
const TOP: i32 = 66;
const LIST_TOP: i32 = TOP + 50;
const WORDS: [[&str; 5]; 11] = [
    ["Desktop", "Área de trabalho", "Рабочий стол", "桌面", "デスクトップ"],
    ["Pictures", "Imagens", "Изображения", "图片", "ピクチャ"],
    ["Documents", "Documentos", "Документы", "文档", "ドキュメント"],
    ["Downloads", "Downloads", "Загрузки", "下载", "ダウンロード"],
    ["Disk", "Disco", "Диск", "磁盘", "ディスク"],
    ["No folders or pictures here", "Nenhuma pasta ou imagem aqui", "Здесь нет папок и изображений", "此处没有文件夹或图片", "フォルダーも画像もありません"],
    ["This folder cannot be opened", "Não foi possível abrir esta pasta", "Не удалось открыть эту папку", "无法打开此文件夹", "このフォルダーを開けません"],
    [
        "There is already a file with this name. Press again to replace it.",
        "Já existe um arquivo com esse nome. Clique de novo para substituir.",
        "Такой файл уже есть. Нажмите ещё раз для замены.",
        "已有同名文件。再次点击即可替换。",
        "同じ名前のファイルがあります。もう一度押すと置き換えます。",
    ],
    ["Save", "Salvar", "Сохранить", "保存", "保存"],
    ["Replace", "Substituir", "Заменить", "替换", "置き換える"],
    ["Insert", "Inserir", "Вставить", "插入", "挿入"],
];
#[derive(Clone, Debug, PartialEq)]
struct Item {
    name: String,
    path: PathBuf,
    dir: bool,
}
enum Found {
    Folder(usize, Option<Vec<Item>>),
    Drives(Vec<PathBuf>),
    Face(PathBuf, Option<Arc<recent::Shot>>),
}
static FOUND: Mutex<Vec<Found>> = Mutex::new(vec![]);
/// Picture to show next, and whether a thread is already reading one.
static WANTED: Mutex<(Option<PathBuf>, bool)> = Mutex::new((None, false));

fn tell(window: usize, found: Found) {
    FOUND.lock().unwrap().push(found);
    unsafe { PostMessageW(window as HWND, ANSWER, 0, 0) };
}
fn is_picture(path: &Path) -> bool {
    let kind = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    matches!(kind.as_str(), "png" | "jpg" | "jpeg" | "bmp" | "gif")
}
/// Folders by name, then pictures, the newest first. `None` if it cannot be read.
fn list(folder: &Path) -> Option<Vec<Item>> {
    let mut found: Vec<(SystemTime, Item)> = fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(|f| {
            let info = f.metadata().ok()?;
            let (path, bits) = (f.path(), info.file_attributes());
            // Hidden and system files stay out, as in the windows of Windows.
            let dir = bits & 0x10 != 0;
            if bits & 6 != 0 || !dir && !is_picture(&path) {
                return None;
            }
            let name = f.file_name().to_string_lossy().into_owned();
            Some((info.modified().unwrap_or(SystemTime::UNIX_EPOCH), Item { name, path, dir }))
        })
        .collect();
    found.sort_by_cached_key(|(when, i)| {
        let age = if i.dir { None } else { Some(std::cmp::Reverse(*when)) };
        (!i.dir, age, i.name.to_lowercase())
    });
    Some(found.into_iter().map(|f| f.1).collect())
}
/// Characters Windows does not take in the name of a file.
fn fits_name(c: char) -> bool {
    !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
}

pub struct Files {
    pub save: bool,
    folder: PathBuf,
    places: Vec<(String, PathBuf)>,
    /// `None` while it is being read; the inner one, if it could not be.
    items: Option<Option<Vec<Item>>>,
    /// Number of the folder asked for: late answers are ignored.
    turn: usize,
    chosen: Option<usize>,
    clicked: Option<(usize, Instant)>,
    face: Option<(PathBuf, Option<Arc<recent::Shot>>)>,
    scroll: i32,
    /// Without ".png". `fresh`: the first letter typed replaces all of it.
    name: String,
    fresh: bool,
    /// Asked about replacing the file; the next press does it.
    sure: bool,
}
/// Card and its parts, in logical units, for a window of this size.
struct Plan {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    side: i32,
    /// Width of the picture beside the list, or zero.
    view: i32,
    rows: i32,
}
impl Files {
    fn plan(&self, size: P, scale: f64) -> Plan {
        let (lw, lh) = ((size.0 as f64 / scale) as i32, (size.1 as f64 / scale) as i32);
        let (w, most) = ((lw - 24).min(860), (lh - 20).min(590));
        let rows = ((most - LIST_TOP - 104) / ROW_H).max(2);
        let h = LIST_TOP + rows * ROW_H + 104;
        let view = if w >= 760 { 236 } else { 0 };
        Plan { x: (lw - w) / 2, y: (lh - h) / 2, w, h, side: if w >= 640 { 208 } else { 150 }, view, rows }
    }
    fn all(&self) -> &[Item] {
        self.items.as_ref().and_then(|i| i.as_deref()).unwrap_or(&[])
    }
    fn picked(&self) -> Option<&Item> {
        self.all().get(self.chosen?)
    }
    fn limit(&self, rows: i32) -> i32 {
        (self.all().len() as i32 - rows).max(0) * ROW_H
    }
    fn target(&self) -> Option<PathBuf> {
        let name = self.name.trim().trim_end_matches('.').trim_end();
        (!name.is_empty()).then(|| self.folder.join(format!("{name}.png")))
    }
    /// Something can be confirmed now.
    fn ready(&self) -> bool {
        if self.save { self.target().is_some() } else { self.picked().is_some() }
    }
}
impl Ui {
    pub(super) unsafe fn files(&mut self, f: &Files, a: &App) {
        let dc = self.dc;
        let lang = a.cfg.lang;
        let l = |i: usize| WORDS[i][lang];
        let p = f.plan((self.w, self.h), self.scale);
        self.hits.clear();
        let v = self.layer(DIALOG, true);
        self.shade((190. * v) as u8);
        let card = self.r(p.x, p.y, p.w, p.h);
        let under = if v < 1. { grab(dc, card) } else { None };
        round_argb(dc, card, self.u(PANEL_RADIUS), 0xff00_0000 | PANEL, EDGE);
        self.hits.push((FILE_CARD, card));
        let title = a.cfg.s(if f.save { 23 } else { 21 });
        self.text(p.x + 24, p.y + 18, p.w - 48, 32, title, 20, true, FG);

        // Places
        let fits = ((p.h - TOP - 20) / 40).max(1) as usize;
        for (i, (name, path)) in f.places.iter().enumerate().take(fits.min(PLACES)) {
            let id = FILE_PLACE + i;
            let r = self.r(p.x + 14, p.y + TOP + i as i32 * 40, p.side - 14, 36);
            let on = *path == f.folder;
            let hover = r.inside(self.mouse);
            self.hits.push((id, r));
            self.lift(id, r);
            let back = if on { 0xff00_0000 | CONTROL_HOVER } else if hover { 0xff00_0000 | CONTROL } else { CONTROL };
            let back = self.stage.motion.color((Part::Fill, id), back, 100.);
            self.pane(r, KEY_RADIUS, back);
            let ink = self.ink(Part::Ink, id, if on || hover { FG } else { SOFT });
            let icon = if i == 0 { Icon::Capture } else if path.parent().is_none() { Icon::Disk } else { Icon::Folder };
            self.icon(R(r.0 + self.u(10), r.1, self.u(20), r.3), icon, 17, ink);
            label(dc, R(r.0 + self.u(40), r.1, r.2 - self.u(46), r.3), name, self.u(BODY), false, ink, false);
            self.settle();
        }

        // Folder being shown
        let x = p.x + p.side + 16;
        let right = p.x + p.w - 24;
        let up = f.folder.parent().is_some();
        let r = self.r(x, p.y + TOP, 40, 40);
        if up {
            let ink = self.surface_btn(FILE_UP, r, Look::Normal);
            self.icon(r, Icon::Up, 18, ink);
            self.settle();
        } else {
            round_argb(dc, r, self.u(RADIUS), 0xff00_0000 | CONTROL, 0);
            self.icon(r, Icon::Up, 18, FAINT);
        }
        let bar = self.r(x + 48, p.y + TOP, right - x - 48, 40);
        round_argb(dc, bar, self.u(RADIUS), 0xff00_0000 | WELL, EDGE);
        // Of a long path, the end says more.
        let mut path = f.folder.to_string_lossy().into_owned();
        let room = right - x - 48 - 28;
        if self.width(&path, BODY, false) > room {
            let mut from = 0;
            while from < path.len() && self.width(&format!("…{}", &path[from..]), BODY, false) > room {
                from += path[from..].chars().next().map_or(1, char::len_utf8);
            }
            path = format!("…{}", &path[from..]);
        }
        let inside = R(bar.0 + self.u(14), bar.1, bar.2 - self.u(20), bar.3);
        label(dc, inside, &path, self.u(BODY), false, SOFT, false);

        // List
        let list_w = right - x - if p.view > 0 { p.view + 16 } else { 0 };
        let area = self.r(x, p.y + LIST_TOP, list_w, p.rows * ROW_H);
        let fresh = self.stage.motion.enter((Part::Show, FILE_CARD), f.items.is_some() as u8 as f32, 150., Curve::Out);
        let before = if fresh < 1. { grab(dc, area) } else { None };
        self.file_rows(f, area, list_w, p.rows);
        let empty = match &f.items {
            Some(None) => l(6),
            Some(Some(i)) if i.is_empty() => l(5),
            _ => "",
        };
        label(dc, area, empty, self.u(BODY), false, MUTED, true);
        if let (Some(before), Some(face)) = (before, grab(dc, area)) {
            let pose = Pose { scale: 1., origin: (0., 0.), shift: (0., 0.), alpha: fresh };
            compose(dc, area, &face, &before, pose, 0);
        }

        // The chosen picture
        if p.view > 0 {
            let r = self.r(right - p.view, p.y + LIST_TOP, p.view, p.view * 9 / 16);
            round_argb(dc, r, self.u(TILE_RADIUS), 0xff00_0000 | WELL, 0);
            let shot = f.face.as_ref().and_then(|s| s.1.as_ref()).filter(|_| f.picked().is_some_and(|i| !i.dir));
            let t = self.stage.motion.to((Part::Show, FILE_NAME), shot.is_some() as u8 as f32, 160., Curve::Out);
            match shot {
                Some(shot) => {
                    let back = grab(dc, r);
                    recent::draw(dc, shot, r, self.u(TILE_RADIUS));
                    if let (Some(back), true, Some(face)) = (back, t < 1., grab(dc, r)) {
                        let pose = Pose { scale: 1., origin: (0., 0.), shift: (0., 0.), alpha: t };
                        compose(dc, r, &face, &back, pose, 0);
                    }
                    let below = p.view * 9 / 16 + 10;
                    let name = self.r(right - p.view, p.y + LIST_TOP + below, p.view, 60);
                    // The window may be too low for it.
                    let fits = p.rows * ROW_H >= below + 40;
                    let picked = f.picked().filter(|_| fits).map_or("", |i| i.name.as_str());
                    wrap_label(dc, name, picked, self.u(SMALL), false, MUTED);
                }
                None => self.icon(r, Icon::Image, 30, FAINT),
            }
        }

        // Name and buttons
        let y = p.y + p.h - 62;
        let ask = if f.sure { l(7) } else { "" };
        self.text(x, y - 32, right - x, 26, ask, SMALL, false, WARN);
        let act = l(if !f.save { 10 } else if f.sure { 9 } else { 8 });
        let act_w = (self.width(act, BODY, true) + 44).max(112);
        let no = a.cfg.s(39);
        let no_w = (self.width(no, BODY, false) + 32).max(100);
        let look = if f.sure { Look::Danger } else if f.ready() { Look::Primary } else { Look::Normal };
        self.btn(FILE_OK, right - act_w, y, act_w, 42, act, look);
        self.btn(FILE_NO, right - act_w - 8 - no_w, y, no_w, 42, no, Look::Normal);
        if f.save {
            let w = right - act_w - 16 - no_w - x;
            let field = self.r(x, y, w, 42);
            self.hits.push((FILE_NAME, field));
            round_argb(dc, field, self.u(RADIUS), 0xff00_0000 | WELL, 0xff00_0000 | ACCENT);
            let kind = self.width(".png", BODY, false);
            let room = w - 28 - kind - 4;
            let full = self.width(&f.name, BODY, false);
            let shown = full.min(room);
            let text = self.r(x + 14, y, room.max(1), 42);
            if f.fresh && !f.name.is_empty() {
                round_argb(dc, self.r(x + 12, y + 9, shown + 4, 24), self.u(4), 0xff00_0000 | ACCENT, 0);
            }
            let saved = SaveDC(dc);
            IntersectClipRect(dc, text.0, text.1, text.0 + text.2, text.1 + text.3);
            let line = if full > room { R(text.0 - self.u(4000), text.1, text.2 + self.u(4000), text.3) } else { text };
            label_at(dc, line, &f.name, self.u(BODY), false, FG, if full > room { DT_RIGHT } else { 0 });
            RestoreDC(dc, saved);
            let end = x + 14 + shown;
            if !f.fresh || f.name.is_empty() {
                fill(dc, self.r(end + 1, y + 12, 2, 18), ACCENT_HOVER);
            }
            self.text(end + 4, y, kind + 6, 42, ".png", BODY, false, MUTED);
        }
        self.raise(DIALOG, card, under, self.u(PANEL_RADIUS - 1), (0.5, 0.5), v);
    }
    unsafe fn file_rows(&mut self, f: &Files, area: R, list_w: i32, rows: i32) {
        let dc = self.dc;
        let all = f.all();
        let bar = all.len() as i32 > rows;
        let row_w = list_w - if bar { 12 } else { 0 };
        let offset = self.stage.motion.to((Part::Place, FILE_CARD), f.scroll as f32, 180., Curve::Out);
        let saved = SaveDC(dc);
        IntersectClipRect(dc, area.0, area.1, area.0 + area.2, area.1 + area.3);
        let first = (offset / ROW_H as f32) as usize;
        for (i, item) in all.iter().enumerate().skip(first).take(rows as usize + 1) {
            let y = (i as i32 * ROW_H) as f32 - offset;
            let r = R(area.0, area.1 + (y * self.scale as f32).round() as i32, self.u(row_w), self.u(ROW_H));
            let (t, b) = (r.1.max(area.1), (r.1 + r.3).min(area.1 + area.3));
            if b <= t {
                continue;
            }
            let id = FILE_ITEM + i;
            let seen = R(r.0, t, r.2, b - t);
            self.hits.push((id, seen));
            let hover = seen.inside(self.mouse);
            let on = f.chosen == Some(i);
            let whole = seen == r;
            if whole {
                self.lift(id, r);
            }
            let back = if on { 0xff00_0000 | ACCENT } else if hover { 0xff00_0000 | CONTROL } else { CONTROL };
            let back = self.stage.motion.color((Part::Fill, id), back, 90.);
            round_argb(dc, r, self.u(KEY_RADIUS), back, 0);
            let ink = self.ink(Part::Ink, id, if on || hover { FG } else { SOFT });
            let tone = if on { FG } else if item.dir { ACCENT_HOVER } else { MUTED };
            let icon = if item.dir { Icon::Folder } else { Icon::Image };
            self.icon(R(r.0 + self.u(12), r.1, self.u(20), r.3), icon, 17, tone);
            label(dc, R(r.0 + self.u(42), r.1, r.2 - self.u(52), r.3), &item.name, self.u(BODY), false, ink, false);
            if whole {
                self.settle();
            }
        }
        RestoreDC(dc, saved);
        if bar {
            let grip = R(area.0 + area.2 - self.u(12), area.1, self.u(14), area.3);
            self.hits.push((FILE_BAR, grip));
            let span = (rows * ROW_H) as f32;
            let size = (span * rows as f32 / all.len() as f32).max(28.);
            let y = (span - size) * offset / f.limit(rows).max(1) as f32;
            let on = grip.inside(self.mouse) || self.held == FILE_BAR;
            let ink = self.ink(Part::Fill, FILE_BAR, if on { MUTED } else { FAINT });
            let k = self.scale as f32;
            let x = (area.0 + area.2) as f32 - 5. * k;
            self.blob((x, area.1 as f32 + y * k, 5. * k, size * k), 2.5 * k, ink);
        }
    }
}

impl App {
    /// Asks where to save (`save`) or which picture to insert.
    pub unsafe fn open_files(&mut self, save: bool) {
        let lang = self.cfg.lang;
        // It is only made when something is saved to it.
        let _ = fs::create_dir_all(&self.cfg.shots);
        let mut places = vec![(self.cfg.s(49).to_string(), self.cfg.shots.clone())];
        let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
        for (i, path) in [
            known_folder(CSIDL_DESKTOPDIRECTORY),
            known_folder(CSIDL_MYPICTURES),
            known_folder(CSIDL_PERSONAL),
            Some(home.join("Downloads")),
        ]
        .into_iter()
        .enumerate()
        {
            if let Some(path) = path.filter(|p| p.is_dir()) {
                places.push((WORDS[i][lang].into(), path));
            }
        }
        let name = self.cfg.name();
        self.close_popup();
        self.close_picker();
        self.close_palette();
        self.files = Some(Files {
            save,
            folder: PathBuf::new(),
            places,
            items: None,
            turn: 0,
            chosen: None,
            clicked: None,
            face: None,
            scroll: 0,
            name: name.trim_end_matches(".png").into(),
            fresh: true,
            sure: false,
        });
        let window = self.hwnd as usize;
        std::thread::spawn(move || {
            let drives = (b'C'..=b'Z').map(|d| PathBuf::from(format!("{}:\\", d as char)));
            tell(window, Found::Drives(drives.filter(|d| d.exists()).collect()));
        });
        // Each question starts where the last one of its kind ended.
        let last = self.files_at[save as usize].clone().filter(|p| p.is_dir());
        self.enter_folder(last.unwrap_or_else(|| self.cfg.shots.clone()));
    }
    unsafe fn enter_folder(&mut self, folder: PathBuf) {
        static TURN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
        let Some(f) = self.files.as_mut() else { return };
        f.turn = TURN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        (f.items, f.chosen, f.clicked, f.scroll, f.sure) = (None, None, None, 0, false);
        f.folder = folder.clone();
        self.stage.motion.forget(|k| k.1 == FILE_CARD && k.0 != Part::Layer || k.1 >= FILE_ITEM);
        let (window, turn) = (self.hwnd as usize, f.turn);
        std::thread::spawn(move || tell(window, Found::Folder(turn, list(&folder))));
        self.redraw();
    }
    /// Takes what the threads found.
    pub unsafe fn files_answer(&mut self) {
        let found = std::mem::take(&mut *FOUND.lock().unwrap());
        let Some(f) = self.files.as_mut() else { return };
        for one in found {
            match one {
                Found::Folder(turn, items) if turn == f.turn => f.items = Some(items),
                Found::Folder(..) => {}
                Found::Drives(drives) => {
                    f.places.retain(|p| p.1.parent().is_some());
                    for d in drives {
                        let letter = d.to_string_lossy().trim_end_matches('\\').to_string();
                        f.places.push((format!("{} {letter}", WORDS[4][self.cfg.lang]), d));
                    }
                }
                Found::Face(path, shot) => {
                    if f.picked().is_some_and(|i| i.path == path) {
                        f.face = Some((path, shot));
                    }
                }
            }
        }
        self.redraw();
    }
    pub unsafe fn close_files(&mut self) {
        if self.files.take().is_some() {
            self.redraw();
        }
    }
    unsafe fn choose_file(&mut self, i: usize) {
        let Some(f) = self.files.as_mut() else { return };
        let Some(item) = f.all().get(i).cloned() else { return };
        (f.chosen, f.sure) = (Some(i), false);
        if item.dir {
            return;
        }
        if f.save {
            let stem = item.path.file_stem().unwrap_or_default();
            (f.name, f.fresh) = (stem.to_string_lossy().into(), false);
        }
        if f.face.as_ref().is_some_and(|p| p.0 == item.path) {
            return;
        }
        let window = self.hwnd as usize;
        let mut wanted = WANTED.lock().unwrap();
        wanted.0 = Some(item.path);
        // One thread at a time; running through the list only reads the last.
        if !std::mem::replace(&mut wanted.1, true) {
            std::thread::spawn(move || loop {
                let next = {
                    let mut wanted = WANTED.lock().unwrap();
                    let next = wanted.0.take();
                    wanted.1 = next.is_some();
                    next
                };
                let Some(path) = next else { break };
                let shot = unsafe { recent::one(&path) };
                tell(window, Found::Face(path, shot));
            });
        }
    }
    unsafe fn confirm_files(&mut self) {
        let Some(f) = self.files.as_mut() else { return };
        // Enter over a folder opens it.
        if let Some(dir) = f.picked().filter(|i| i.dir).map(|i| i.path.clone()) {
            self.enter_folder(dir);
            return;
        }
        let path = if f.save { f.target() } else { f.picked().map(|i| i.path.clone()) };
        let Some(path) = path else {
            self.shake(FILE_OK);
            self.redraw();
            return;
        };
        if f.save && !f.sure && path.exists() {
            f.sure = true;
            self.shake(FILE_OK);
            self.redraw();
            return;
        }
        let save = f.save;
        self.files_at[save as usize] = path.parent().map(Path::to_path_buf);
        self.close_files();
        if save {
            self.save_to(&path);
        } else {
            self.insert_from(&path);
        }
    }
    /// Runs a control of the card. False if `id` is not one.
    pub unsafe fn files_action(&mut self, id: usize) -> bool {
        let Some(f) = self.files.as_mut() else { return false };
        match id {
            FILE_CARD | FILE_BAR => {}
            FILE_NAME => f.fresh = false,
            FILE_NO => self.close_files(),
            FILE_OK => self.confirm_files(),
            FILE_UP => {
                if let Some(up) = f.folder.parent().map(Path::to_path_buf) {
                    self.enter_folder(up);
                }
            }
            _ if (FILE_PLACE..FILE_PLACE + PLACES).contains(&id) => {
                if let Some(path) = f.places.get(id - FILE_PLACE).map(|p| p.1.clone()) {
                    self.enter_folder(path);
                }
            }
            _ if id >= FILE_ITEM => {
                let i = id - FILE_ITEM;
                let now = Instant::now();
                let twice = f.clicked.is_some_and(|(old, at)| {
                    old == i && now - at < Duration::from_millis(unsafe { GetDoubleClickTime() } as u64)
                });
                f.clicked = Some((i, now));
                if let Some(dir) = f.all().get(i).filter(|i| i.dir).map(|i| i.path.clone()) {
                    self.enter_folder(dir);
                } else {
                    self.choose_file(i);
                    if twice {
                        self.confirm_files();
                    }
                }
            }
            _ => return false,
        }
        self.redraw();
        true
    }
    pub unsafe fn files_key(&mut self, key: usize) {
        let (size, scale) = (self.size, self.scale);
        let Some(f) = self.files.as_mut() else { return };
        let rows = f.plan(size, scale).rows;
        let step = match key {
            27 => return self.close_files(),
            13 => return self.confirm_files(),
            33 => -rows,
            34 => rows,
            38 => -1,
            40 => 1,
            35 | 37 | 39 => {
                f.fresh = false;
                return self.redraw();
            }
            _ => return,
        };
        if f.all().is_empty() {
            return;
        }
        let last = f.all().len() as i32 - 1;
        let to = f.chosen.map_or(0, |i| (i as i32 + step).clamp(0, last));
        let top = to * ROW_H;
        f.scroll = f.scroll.clamp((top - (rows - 1) * ROW_H).max(0), top);
        self.choose_file(to as usize);
        self.redraw();
    }
    pub unsafe fn files_type(&mut self, code: usize) {
        let hwnd = self.hwnd;
        let Some(f) = self.files.as_mut() else { return };
        let c = char::from_u32(code as u32).unwrap_or('\0');
        if !f.save {
            if c == '\u{8}' {
                self.files_action(FILE_UP);
            }
            return;
        }
        let new: String = match c {
            '\u{8}' => String::new(),
            '\u{16}' => pasted(hwnd).chars().filter(|c| fits_name(*c)).collect(),
            c if fits_name(c) => c.into(),
            _ => return,
        };
        if std::mem::take(&mut f.fresh) {
            f.name.clear();
        } else if c == '\u{8}' {
            f.name.pop();
        }
        f.name.extend(new.chars());
        f.name = f.name.chars().take(180).collect();
        // The name is what counts now, not the row.
        (f.chosen, f.sure) = (None, false);
        self.redraw();
    }
    pub unsafe fn files_wheel(&mut self, up: bool) {
        let (size, scale) = (self.size, self.scale);
        if let Some(f) = self.files.as_mut() {
            let rows = f.plan(size, scale).rows;
            f.scroll = (f.scroll + if up { -2 } else { 2 } * ROW_H).clamp(0, f.limit(rows));
        }
        self.redraw();
    }
    pub unsafe fn files_drag(&mut self, y: i32) {
        let (size, scale) = (self.size, self.scale);
        if let Some(f) = self.files.as_mut() {
            let p = f.plan(size, scale);
            let span = (p.rows * ROW_H) as f64;
            let thumb = (span * p.rows as f64 / f.all().len().max(1) as f64).max(28.);
            let at = y as f64 / scale - (p.y + LIST_TOP) as f64 - thumb / 2.;
            let k = (at / (span - thumb).max(1.)).clamp(0., 1.);
            f.scroll = (k * f.limit(p.rows) as f64).round() as i32;
        }
        self.redraw();
    }
    /// Waits for the threads, without a message loop.
    #[cfg(test)]
    pub unsafe fn files_settle(&mut self) {
        for _ in 0..300 {
            Sleep(10);
            self.files_answer();
            let f = self.files.as_ref().unwrap();
            let face = f.picked().is_none_or(|i| i.dir || f.face.as_ref().is_some_and(|p| p.0 == i.path));
            if f.items.is_some() && face {
                return;
            }
        }
        panic!("the folder was never read");
    }
    #[cfg(test)]
    pub fn files_state(&self) -> (PathBuf, Vec<String>, String, bool) {
        let f = self.files.as_ref().unwrap();
        (f.folder.clone(), f.all().iter().map(|i| i.name.clone()).collect(), f.name.clone(), f.sure)
    }
    /// Shows made-up places instead of the ones of whoever runs the tests.
    #[cfg(test)]
    pub fn files_pretend(&mut self, folder: &str) {
        let f = self.files.as_mut().unwrap();
        f.folder = folder.into();
        f.places.truncate(5);
    }
}
