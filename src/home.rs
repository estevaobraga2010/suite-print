//! The home screen: actions in the left column, settings in four tabs on the
//! right. Laid out from the window size: compact when small, a centred block of
//! limited size when large.
use super::*;

pub const TAB: usize = 120;
pub const TABS: usize = 5;
/// Capture delay, one id per choice.
pub const DELAY: usize = 170;
pub const DELAYS: [u32; 4] = [0, 3, 5, 10];
/// Largest block of the home screen; beyond it the margins grow.
const MAX_W: i32 = 1480;
const MAX_H: i32 = 920;
/// Height the full layout needs; a larger window enlarges it instead.
const FULL_H: i32 = 780;
/// Scale of the home screen: in a window larger than the usual one everything
/// grows with it, text included. In steps, so that a resize reuses its fonts.
pub fn zoom(size: (i32, i32), base: f64) -> f64 {
    let fit = (size.0 as f64 / W as f64).min(size.1 as f64 / FULL_H as f64) / base;
    base * ((fit * 24.).floor() / 24.).clamp(1., 3.)
}
/// Height of the tab strip inside the panel.
fn strip(compact: bool) -> i32 {
    if compact { 64 } else { 76 }
}

/// Name and texts of the tabs, in the order EN, PT, RU, ZH, JA.
pub const WORDS: &[[&str; 5]] = &[
    ["Capture", "Captura", "Снимок", "截图", "撮影"],
    ["Latest captures", "Últimas capturas", "Последние снимки", "最近截图", "最近の撮影"],
    ["Gives you time to open a menu", "Dá tempo de abrir um menu", "Даёт время открыть меню", "留出打开菜单的时间", "メニューを開く時間を作ります"],
    ["Off saves the whole screen", "Desligado, salva a tela inteira", "Выкл.: сохраняется весь экран", "关闭时保存整个屏幕", "オフなら全画面を保存します"],
    ["Your captures will show up here", "Suas capturas vão aparecer aqui", "Здесь появятся ваши снимки", "你的截图会显示在这里", "撮影した画像がここに並びます"],
    ["2K and 4K take more from the PC", "2K e 4K pesam mais no PC", "2K и 4K сильнее нагружают ПК", "2K 和 4K 对电脑要求更高", "2K と 4K は PC の負荷が増えます"],
    ["Takes about {} MB of the PC's memory", "Ocupa cerca de {} MB da memória do PC", "Занимает около {} МБ памяти ПК", "约占用 {} MB 电脑内存", "PC のメモリを約 {} MB 使います"],
    ["Higher is sharper, with bigger files", "Maior: mais nitidez e arquivo maior", "Выше: чётче, но файл больше", "越高越清晰，文件也越大", "高いほど鮮明で、ファイルも大きくなります"],
    ["When in doubt, use VBR", "Na dúvida, use VBR", "Если не уверены, выберите VBR", "不确定时请用 VBR", "迷ったら VBR を選んでください"],
    ["When off, the microphone stays closed", "Desligado, o microfone fica fechado", "Выкл.: микрофон закрыт", "关闭时，麦克风不会启用", "オフの間、マイクは閉じています"],
    ["Change", "Alterar", "Изменить", "更改", "変更"],
    ["Recording shortcut", "Atalho de gravação", "Клавиши для записи", "录制快捷键", "録画用ショートカット"],
    ["Replay shortcut", "Atalho do replay", "Клавиши для повтора", "回放快捷键", "リプレイ用ショートカット"],
    ["Clip shortcut", "Atalho do clipe", "Клавиши для клипа", "片段快捷键", "クリップ用ショートカット"],
    ["Press the shortcut you want", "Pressione o comando que você quer", "Нажмите нужное сочетание", "请按下想要的快捷键", "使いたいキーを押してください"],
    ["Using the processor, which takes speed from the game", "Usando o processador, o que pesa mais no jogo", "Используется процессор, это замедляет игру", "正在使用处理器，会影响游戏流畅度", "プロセッサを使用中のため、ゲームが重くなります"],
    ["Shortcuts", "Atalhos", "Клавиши", "快捷键", "ショートカット"],
    ["Each minute of video takes about {} MB", "Cada minuto de vídeo ocupa cerca de {} MB", "Минута видео занимает около {} МБ", "每分钟视频约占 {} MB", "動画 1 分あたり約 {} MB です"],
    ["Which game's sound?", "O som é de qual jogo?", "Звук какой игры?", "录制哪个游戏的声音？", "どのゲームの音？"],
    ["The replay turns on as soon as you pick it", "O replay liga assim que você escolher", "Повтор включится сразу после выбора", "选好后回放立即开启", "選ぶとすぐにリプレイが始まります"],
    ["Recording starts as soon as you pick it", "A gravação começa assim que você escolher", "Запись начнётся сразу после выбора", "选好后立即开始录制", "選ぶとすぐに録画が始まります"],
    ["Choose game", "Escolher jogo", "Выбрать игру", "选择游戏", "ゲームを選ぶ"],
    ["Use all PC sound", "Usar todo o som", "Весь звук ПК", "使用全部声音", "PC の音すべて"],
    ["Last {} s", "Últimos {} s", "Последние {} с", "最近 {} 秒", "直近 {} 秒"],
];
pub fn word(i: usize, lang: usize) -> &'static str {
    WORDS[i][lang]
}

/// Where the parts of the home screen are, in logical units.
#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub compact: bool,
    pub gap: i32,
    /// Left column: left, top, width and bottom.
    pub rx: i32,
    pub ry: i32,
    pub rw: i32,
    pub bottom: i32,
    /// The settings panel.
    pub px: i32,
    pub py: i32,
    pub pw: i32,
    pub ph: i32,
    /// Left and right ends of its content.
    pub lx: i32,
    pub lr: i32,
}
impl Frame {
    pub fn new(w: i32, h: i32) -> Self {
        let compact = w < 1040 || h < FULL_H - 10;
        let gap = if compact { 12 } else { 20 };
        let (bw, bh) = (w.min(MAX_W), h.min(MAX_H));
        let (ox, oy) = ((w - bw) / 2, (h - bh) / 2);
        let rw = if compact { 240 } else { 352 + (bw - W).max(0) / 4 };
        let px = ox + gap + rw + gap;
        let pw = bw - rw - gap * 3;
        let pad = if compact { 22 } else { 28 };
        Self {
            compact,
            gap,
            rx: ox + gap,
            ry: oy,
            rw,
            bottom: oy + bh,
            px,
            py: oy + gap,
            pw,
            ph: bh - gap * 2,
            lx: px + pad,
            lr: px + pw - pad,
        }
    }
}

/// A setting: name, a remark when it helps to choose, and the room its control
/// needs.
struct Item<'a> {
    name: &'a str,
    text: &'a str,
    tone: u32,
    w: i32,
    h: i32,
    help: Option<About>,
}
fn item<'a>(name: &'a str, text: &'a str, w: i32) -> Item<'a> {
    Item { name, text, tone: MUTED, w, h: 0, help: None }
}
impl Item<'_> {
    /// Puts a "?" after the name, which opens the explanation.
    fn about(mut self, help: About) -> Self {
        self.help = Some(help);
        self
    }
}

/// The status line speaks of the capture shortcut, not of a capture.
fn about_keys(a: &App) -> bool {
    a.hot == 0 || a.status.starts_with(a.cfg.s(11)) || a.status.starts_with(a.cfg.s(10))
}

impl Ui {
    /// Height in logical units of `s` wrapped at `w`.
    pub(super) unsafe fn measured(&self, s: &str, w: i32) -> i32 {
        let probe = R(0, self.h * 2, self.u(w), self.h);
        (wrap_label(self.dc, probe, s, self.u(SMALL), false, FG) as f64 / self.scale).ceil() as i32
    }
    /// Names and descriptions, one row each, with the remarks of the tab below.
    /// Returns where each control goes, and where the rows end. Rows keep a
    /// comfortable height and only draw closer together when the window is short.
    unsafe fn rows(&mut self, f: &Frame, list: &[Item], notes: &[(String, u32)]) -> (Vec<i32>, i32) {
        let top = f.py + strip(f.compact);
        let notes: Vec<_> = notes.iter().filter(|n| !n.0.is_empty()).collect();
        let note_h: Vec<i32> = notes.iter().map(|n| self.measured(&n.0, f.lr - f.lx - 36)).collect();
        // Remarks sit in a recess at the foot.
        let inset = if f.compact { 8 } else { 16 };
        let well = note_h.iter().map(|h| h + 4).sum::<i32>() - 4 + inset * 2;
        let foot = if notes.is_empty() { 0 } else { well + 4 };
        let margin = if f.compact { 8 } else { 20 };
        let room = f.py + f.ph - top - foot - margin;
        let text_w = |i: &Item| f.lr - f.lx - i.w - 24;
        let text_h: Vec<i32> = list.iter().map(|i| if i.text.is_empty() { 22 } else { 24 + self.measured(i.text, text_w(i)) }).collect();
        let tall = |i: &Item| if i.h == 0 { self.ctl } else { i.h };
        let mut heights = vec![];
        for (pad, least) in [(16, if f.compact { 64 } else { 84 }), (14, 0), (10, 0), (7, 0), (4, 0)] {
            heights = list
                .iter()
                .zip(&text_h)
                .map(|(i, t)| ((*t).max(tall(i)) + pad * 2).max(least))
                .collect();
            if heights.iter().sum::<i32>() <= room {
                break;
            }
        }
        let mut y = top;
        let mut spots = vec![];
        for ((i, rh), th) in list.iter().zip(heights).zip(text_h) {
            self.etched(f.lx, y, f.lr - f.lx);
            let at = y + (rh - th) / 2;
            let w = text_w(i);
            let name_w = self.width(i.name, 16, true);
            self.stage.overflow |= name_w + if i.help.is_some() { 30 } else { 0 } > w;
            self.text(f.lx, at, w, 22, i.name, 16, true, FG);
            if let Some(help) = i.help {
                self.question(HELP + help as usize, f.lx, at, name_w);
            }
            if !i.text.is_empty() {
                let below = self.r(f.lx, at + 24, w, th - 24);
                wrap_label(self.dc, below, i.text, self.u(SMALL), false, i.tone);
            }
            spots.push(y + (rh - if i.h == 0 { self.ctl } else { i.h }) / 2);
            y += rh;
        }
        if !notes.is_empty() {
            y += 4;
            let r = self.r(f.lx, y, f.lr - f.lx, well);
            self.glass_at(r, ROW_RADIUS, Glass::Well, 1.);
            let mut at = y + inset;
            for (n, h) in notes.into_iter().zip(note_h) {
                let r = self.r(f.lx + 18, at, f.lr - f.lx - 36, h + 2);
                wrap_label(self.dc, r, &n.0, self.u(SMALL), false, n.1);
                at += h + 4;
            }
            y += well;
        }
        self.stage.overflow |= y > f.py + f.ph - 4;
        (spots, y)
    }
    /// The "?" after the name of a setting. The name answers the click too.
    unsafe fn question(&mut self, id: usize, x: i32, y: i32, name_w: i32) {
        let area = self.r(x, y - 3, name_w + 34, 28);
        self.hits.push((id, area));
        let hover = area.inside(self.mouse);
        let dot = self.r(x + name_w + 9, y + 1, 21, 21);
        self.lift(id, dot);
        let face = self.ink(Part::Fill, id, if hover { ACCENT } else { CONTROL_HOVER });
        self.blob((dot.0 as f32, dot.1 as f32, dot.2 as f32, dot.3 as f32), dot.3 as f32 / 2., face);
        let ink = self.ink(Part::Extra, id, if hover { FG } else { SOFT });
        // A shape instead of a letter: a font centres its line, not the mark.
        let size = 16. * self.scale as f32;
        let hook: Vec<_> = (0..=14)
            .map(|i| (190. + i as f32 * 15.).to_radians())
            .map(|a: f32| (12. + 3.9 * a.cos(), 8.9 + 3.9 * a.sin()))
            .chain([(12.3, 12.9), (12., 14.)])
            .collect();
        let (x, y) = (dot.0 as f32 + (dot.2 as f32 - size) / 2., dot.1 as f32 + (dot.3 as f32 - size) / 2.);
        glyph(self.dc, x, y, size, &[Shape::Line(&hook), Shape::Dot(12., 18.9, 1.6)], ink, 1.9 * self.scale as f32);
        self.settle();
    }
    /// The four corners of a viewfinder, the mark of the app.
    pub(super) unsafe fn corners(&self, r: R, arm: i32, thick: i32, argb: u32) {
        let (x2, y2) = (r.0 + r.2, r.1 + r.3);
        for (x, y, dx, dy) in [(r.0, r.1, 0, 0), (x2, r.1, 1, 0), (r.0, y2, 0, 1), (x2, y2, 1, 1)] {
            round_argb(self.dc, R(x - arm * dx, y - thick * dy, arm, thick), 0, argb, 0);
            // The second arm leaves out the corner, or it would be painted twice.
            let from = if dy == 0 { y + thick } else { y - arm };
            round_argb(self.dc, R(x - thick * dx, from, thick, arm - thick), 0, argb, 0);
        }
    }
    /// What will be saved, framed as in the display of a camera. Takes the room
    /// left under the rows, and only if there is enough of it.
    unsafe fn finder(&mut self, f: &Frame, top: i32, big: &str, lines: &[String], tone: u32) {
        let gap = if f.compact { 14 } else { 24 };
        let (top, bottom) = (top + gap, f.py + f.ph - if f.compact { 20 } else { 28 });
        let h = (bottom - top).min(230);
        let size = if f.compact { 26 } else { 34 };
        let inner = f.lr - f.lx - 72;
        let heights: Vec<i32> = lines.iter().map(|l| self.measured(l, inner)).collect();
        let text_h = size + 14 + heights.iter().sum::<i32>() + 4 * (lines.len() as i32 - 1);
        if h < text_h + 24 {
            return;
        }
        let tone = self.ink(Part::Extra, 620, tone);
        self.corners(self.r(f.lx, top, f.lr - f.lx, h), self.u(26), self.u(3).max(2), 0xff00_0000 | tone);
        let mut y = top + (h - text_h) / 2;
        label(self.dc, self.r(f.lx, y, f.lr - f.lx, size + 6), big, self.u(size), true, FG, true);
        y += size + 14;
        for (l, h) in lines.iter().zip(heights) {
            // Centred by hand: the wrapped text itself starts at the left.
            let w = self.width(l, SMALL, false).min(inner);
            let r = self.r(f.lx + (f.lr - f.lx - w) / 2, y, w + 4, h + 2);
            wrap_label(self.dc, r, l, self.u(SMALL), false, SOFT);
            y += h + 4;
        }
    }
    /// The latest captures, each one a click away from the editor.
    unsafe fn gallery(&mut self, f: &Frame, a: &App, top: i32) {
        let Some(shots) = &a.recent else { return };
        let (gap, wide) = (if f.compact { 8 } else { 12 }, f.lr - f.lx);
        let bottom = f.py + f.ph - if f.compact { 14 } else { 24 };
        let w = (wide - gap * 2) / 3;
        let h = w * 9 / 16;
        let first = top + if f.compact { 44 } else { 56 };
        let rows = ((bottom - first + gap) / (h + gap)).min(2);
        if rows < 1 {
            return;
        }
        self.etched(f.lx, top, wide);
        let lang = a.studio.lang;
        if shots.is_empty() {
            let r = self.r(f.lx, top + gap * 2, wide, h);
            self.corners(r, self.u(26), self.u(3).max(2), 0xff00_0000 | FAINT);
            label(self.dc, r, word(4, lang), self.u(BODY), false, MUTED, true);
            return;
        }
        self.text(f.lx, top + if f.compact { 12 } else { 20 }, wide, 24, word(1, lang), 16, true, FG);
        for (i, shot) in shots.iter().take(rows as usize * 3).enumerate() {
            let (col, row) = (i as i32 % 3, i as i32 / 3);
            let id = recent::SHOT + i;
            let r = self.r(f.lx + col * (w + gap), first + row * (h + gap), w, h);
            self.hits.push((id, r));
            self.lift(id, r);
            recent::draw(self.dc, shot, r, self.u(ROW_RADIUS));
            // The viewfinder closes on the one under the mouse.
            let over = r.inside(self.mouse) as u8 as f32;
            let t = self.stage.motion.to((Part::Grow, id), over, 160., Curve::Out);
            if t > 0. {
                round_argb(self.dc, r, self.u(ROW_RADIUS), ((60. * t) as u32) << 24, 0);
                let still = self.stage.motion.reduced;
                let inset = (self.u(12) as f32 * if still { 1. } else { t }) as i32;
                let frame = R(r.0 + inset, r.1 + inset, r.2 - inset * 2, r.3 - inset * 2);
                self.corners(frame, self.u(16), self.u(2).max(2), ((255. * t) as u32) << 24 | 0xff_ffff);
            }
            self.settle();
        }
    }
    /// Shows what was drawn in `r` `down` pixels lower and only `alpha` of the
    /// way from what was `under` it. In place: a whole panel has to fit a frame.
    unsafe fn rise(&mut self, r: R, under: &Surface, down: usize, alpha: f32) {
        GdiFlush();
        let (all, x, y) = (self.w as usize, r.0 as usize, r.1 as usize);
        let (w, h) = (r.2 as usize, r.3 as usize);
        if r.0 < 0 || r.1 < 0 || x + w > all || y + h > self.h as usize {
            return;
        }
        let t = (alpha.clamp(0., 1.) * 256.) as u32;
        // Red and blue together, green on its own.
        let mix = |a: u32, b: u32| {
            let rb = ((a & 0xff00ff) * (256 - t) + (b & 0xff00ff) * t) >> 8;
            let g = ((a & 0xff00) * (256 - t) + (b & 0xff00) * t) >> 8;
            rb & 0xff00ff | g & 0xff00
        };
        let below = under.view();
        let pixels = self.buf.pixels();
        // From the bottom, so that each row is read before it is written.
        for row in (0..h).rev() {
            let to = (y + row) * all + x;
            for i in 0..w {
                let back = below[row * w + i];
                let face = if row >= down { pixels[to - down * all + i] } else { back };
                pixels[to + i] = mix(back, face);
            }
        }
    }
    /// Names of the tabs. The chosen one is raised, and slides to the next. An amber dot marks a tab with
    /// something to look at.
    unsafe fn tab_strip(&mut self, f: &Frame, names: [&str; TABS], sel: usize, warn: [bool; TABS]) {
        let gap = if f.compact { 4 } else { 6 };
        // Long names in a narrow window give up some of the space around them.
        let words: i32 = names.iter().map(|n| self.width(n, BODY, true)).sum();
        let n = TABS as i32;
        let pad = ((f.lr - f.lx - words - gap * (n - 1)) / (n * 2)).clamp(8, if f.compact { 16 } else { 20 });
        let y = f.py + (strip(f.compact) - 44) / 2;
        // Where each pill goes, from the left end of the content.
        let mut spots = [(0, 0); TABS];
        let mut x = 0;
        for (spot, name) in spots.iter_mut().zip(names) {
            let w = self.width(name, BODY, true) + pad * 2;
            *spot = (x, w);
            x += w + gap;
        }
        self.stage.overflow |= f.lx + x - gap > f.lr;
        let mut to = |id: usize, v: i32| self.stage.motion.to((Part::Slide, id), v as f32, 180., Curve::InOut);
        let (at, w) = (to(600, spots[sel].0), to(601, spots[sel].1));
        let k = self.scale as f32;
        let pill = R(
            self.u(f.lx) + (at * k).round() as i32,
            self.u(y),
            (w * k).round() as i32,
            self.u(44),
        );
        self.glass_at(pill, ROW_RADIUS, Glass::Raised, 1.);
        for (i, name) in names.into_iter().enumerate() {
            let id = TAB + i;
            let (x, w) = (f.lx + spots[i].0, spots[i].1);
            let area = self.r(x, y, w, 44);
            self.hits.push((id, area));
            let chosen = i == sel;
            let c = if chosen || area.inside(self.mouse) { FG } else { QUIET };
            let c = self.ink(Part::Ink, id, c);
            self.lift(id, area);
            label(self.dc, area, name, self.u(BODY), chosen, c, true);
            if warn[i] {
                let dot = ((x + w - 11) as f32 * k, (y + 8) as f32 * k, 7. * k, 7. * k);
                self.blob(dot, 3.5 * k, 0xff00_0000 | WARN);
            }
            self.settle();
        }
    }
    /// Width of a shortcut button: its key caps and the word after them.
    unsafe fn keys_width(&self, keys: &str, word: &str) -> i32 {
        let caps: i32 = keys.split(" + ").map(|k| self.cap_width(k) + 5).sum();
        7 + caps + self.width(word, BODY, false) + 26
    }
    unsafe fn cap_width(&self, key: &str) -> i32 {
        (self.width(key, SMALL, false) + 16).max(30)
    }
    /// A shortcut as key caps; the whole control opens its editor.
    unsafe fn keys_btn(&mut self, id: usize, right: i32, y: i32, keys: &str, active: bool, word: &str) {
        let w = self.keys_width(keys, word);
        let h = self.ctl;
        let r = self.r(right - w, y, w, h);
        let ink = self.surface_btn(id, r, Look::Normal);
        let mut x = right - w + 7;
        for key in keys.split(" + ") {
            let cw = self.cap_width(key);
            let cap = self.r(x, y + 7, cw, h - 14);
            self.panel(cap, KEY_RADIUS, 0x08080a);
            let c = if active { FG } else { WARN };
            label(self.dc, cap, key, self.u(SMALL), false, c, true);
            x += cw + 5;
        }
        let rest = self.r(x, y, right - x, h);
        self.caption(id, rest, word, false, ink);
        self.settle();
    }
    /// On or off, as a switch.
    unsafe fn switch(&mut self, id: usize, right: i32, y: i32, on: bool) {
        let y = y + (self.ctl - CTL) / 2;
        let area = self.r(right - 56, y, 60, CTL);
        self.hits.push((id, area));
        let track = match (on, area.inside(self.mouse)) {
            (true, false) => ACCENT,
            (true, true) => ACCENT_HOVER,
            (false, true) => FAINT,
            _ => CONTROL_HOVER,
        };
        let box_ = self.r(right - 50, y + 4, 50, 28);
        self.lift(id, box_);
        let track = self.ink(Part::Fill, id, track);
        round_argb(self.dc, box_, self.u(14), 0xff00_0000 | track, 0);
        let (at, k) = (self.slide(id, on as u8 as f32), self.scale as f32);
        // From the box, so that resizing the window does not move the knob.
        let knob = (box_.0 as f32 + lerp(3., 25., at) * k, box_.1 as f32 + 3. * k, 22. * k, 22. * k);
        self.blob(knob, 9. * k, 0xff00_0000 | FG);
        self.settle();
    }
    /// Level, switch and choice of the microphone. All of it works during a
    /// recording, unlike the other settings.
    unsafe fn mic_control(&mut self, right: i32, y: i32, w: i32, v: &Studio) {
        let (on, fault) = (v.mic.on, v.mic.on && v.mic.fault());
let h = self.ctl;
        let r = self.r(right - w - h - 8, y, h, h);
        self.hits.push((MIC, r));
        self.lift(MIC, r);
        let glass = if on { Glass::Fill(LIVE_INK) } else { Glass::Raised };
        self.glass_at(r, ROW_RADIUS, glass, 1.);
        let over = r.inside(self.mouse) as u8 as f32;
        let warm = self.stage.motion.to((Part::Face, MIC), over, 130., Curve::Ease);
        self.brighten(r, ROW_RADIUS, warm);
        let fill = if on { LIVE_INK } else { 0x222228 };
        let ink = self.ink(Part::Ink, MIC, if on { INK } else { FG });
        let cut = self.slide(MIC, !on as u8 as f32);
        self.mic(r, 24., ink, cut, fill);
        self.settle();

        let name = v.mic.device.as_ref().map_or(v.s(42), |d| d.1.as_str());
        let ink = match (fault, on) {
            (true, _) => WARN,
            (_, true) => FG,
            _ => MUTED,
        };
        self.select(MICS, right, y, w, name, ink);

        // The meter is not animated here: it changes only when the voice does.
        let lit = if on { v.mic.lights() } else { 0 };
        let (left, all, n) = (right - w - h - 8, w + h + 8, mic::LIGHTS as i32);
        for i in 0..mic::LIGHTS {
            let c = match (i < lit, i + 2 >= mic::LIGHTS) {
                (false, _) => CONTROL,
                (_, true) => WARN,
                _ => LIVE_INK,
            };
            let (from, to) = (left + i as i32 * (all + 4) / n, left + (i as i32 + 1) * (all + 4) / n - 4);
            self.panel(self.r(from, y + h + 8, to - from, 12), 3, c);
        }
    }
    pub(super) unsafe fn settings(&mut self, a: &App) {
        let v = &a.studio;
        let f = Frame::new(
            (self.w as f64 / self.scale).round() as i32,
            (self.h as f64 / self.scale).round() as i32,
        );
        fill(self.dc, R(0, 0, self.w, self.h), BG);
        self.stage.overflow = false;
        self.rail(a, &f);
        self.ctl = if f.compact { 38 } else { 46 };
        self.glass_at(self.r(f.px, f.py, f.pw, f.ph), PANEL_RADIUS, Glass::Sheet, 1.);

        let names = [word(0, v.lang), TEXT[7][v.lang], TEXT[6][v.lang], bindings::names(1, v.lang), word(16, v.lang)];
        let warn = [
            a.error && a.hot != 0,
            gpu::found() == Some(gpu::Kind::Cpu),
            v.mic.on && v.mic.fault(),
            false,
            a.hot == 0 || (0..3).any(|i| !v.hot.active(i)),
        ];
        self.tab_strip(&f, names, a.tab, warn);

        // A tab that has just been chosen fades in from a little below.
        let fresh = self.stage.motion.pulse((Part::Tab, 0)).map(|t| Curve::Out.at(t));
        let top = strip(f.compact);
        let body = self.r(f.px + 2, f.py + top, f.pw - 4, f.ph - top - PANEL_RADIUS);
        let under = fresh.and_then(|_| grab(self.dc, body));
        match a.tab {
            0 => self.tab_capture(&f, a),
            1 => self.tab_video(&f, a),
            2 => self.tab_audio(&f, a),
            3 => self.tab_replay(&f, a),
            _ => self.tab_keys(&f, a),
        }
        if let (Some(t), Some(under)) = (fresh, under) {
            let rise = if self.stage.motion.reduced { 0. } else { self.u(8) as f32 };
            self.rise(body, &under, ((1. - t) * rise).round() as usize, t);
        }

        if v.hot.draft.is_some() {
            self.shortcut_editor(a);
        }
    }
    unsafe fn tab_capture(&mut self, f: &Frame, a: &App) {
        let s = |i| a.cfg.s(i);
        let lang = a.studio.lang;
        let delays = DELAYS.map(|n| match n {
            0 => s(61).to_string(),
            n => format!("{n} s"),
        });
        let widths = delays.each_ref().map(|t| (self.width(t, BODY, false) + 28).max(54));
        let list = [
            item(s(60), word(2, lang), widths.iter().sum()).about(About::Delay),
            item(s(48), word(3, lang), 56).about(About::Area),
        ];
        // How the last capture went; the shortcut has its own tab.
        let status = if about_keys(a) { String::new() } else { a.status.clone() };
        let (y, end) = self.rows(f, &list, &[(status, if a.error { WARN } else { SOFT })]);
        let sel = DELAYS.iter().position(|d| *d == a.cfg.delay).unwrap_or(0);
        let ids = std::array::from_fn::<_, 4, _>(|i| DELAY + i);
        let names = delays.each_ref().map(String::as_str);
        self.segments(DELAY, &ids, f.lr, y[0], &widths, &names, sel, FG);
        self.switch(11, f.lr, y[1], !a.cfg.quick);
        self.gallery(f, a, end);
    }
    unsafe fn tab_video(&mut self, f: &Frame, a: &App) {
        let v = &a.studio;
        let c = &v.cfg;
        let lang = v.lang;
        let l = |i: usize| TEXT[i][lang];
        // Values dim while a session runs because they are locked.
        let locked = v.running.is_some() || v.rec || v.replay;
        let ink = if locked { MUTED } else { FG };
        let wide = if f.compact { 180 } else { 220 };
        // The processor works, but it takes speed from the game.
        let cpu = gpu::found() == Some(gpu::Kind::Cpu);
        let format = gpu::found().map_or("H.264".into(), |k| format!("H.264 · {}", k.name()));
        let format_w = self.width(&format, BODY, false) + 4;
        let mut codec = item(l(3), if cpu { word(15, lang) } else { "" }, format_w).about(About::Format);
        if cpu {
            codec.tone = WARN;
        }
        let list = [
            item(l(0), word(5, lang), wide).about(About::Size),
            item(l(1), "", 140).about(About::Fps),
            item(l(2), word(7, lang), 140).about(About::Rate),
            item(l(4), word(8, lang), 140).about(About::RateType),
            codec,
        ];
        let note = if locked { v.s(20).to_string() } else { String::new() };
        let (y, end) = self.rows(f, &list, &[(note, WARN)]);
        let size = word(17, lang).replace("{}", &c.estimate_mb().1.to_string());
        let big = format!("{}  {} FPS", c.res_label(), c.fps);
        self.finder(f, end, &big, &[v.s(24).to_string(), size], if v.rec { REC_INK } else { FG });
        self.select(SIZE, f.lr, y[0], wide, &c.res_label(), ink);
        self.segments(FPS, &[FPS; 2], f.lr, y[1], &[72; 2], &["30", "60"], (c.fps != 30) as usize, ink);
        self.select(RATE, f.lr, y[2], 140, &format!("{} Mb/s", c.rate), ink);
        self.segments(RC, &[RC; 2], f.lr, y[3], &[72; 2], &["CBR", "VBR"], c.vbr as usize, ink);
        let tone = if cpu { WARN } else { ink };
        self.text_right(f.lr - format_w - 8, y[4], format_w + 8, self.ctl, &format, BODY, tone);
    }
    unsafe fn tab_audio(&mut self, f: &Frame, a: &App) {
        let v = &a.studio;
        let c = &v.cfg;
        let lang = v.lang;
        let locked = v.running.is_some() || v.rec || v.replay;
        let ink = if locked { MUTED } else { FG };
        let sources = [v.s(9), v.s(10)];
        let half = sources.iter().map(|s| self.width(s, BODY, false) + 32).max().unwrap_or(0);
        let half = half.max(if f.compact { 112 } else { 150 });
        let wide = if f.compact { 200 } else { 300 };
        let device = if f.compact { 190 } else { 268 };
        let fault = v.mic.on && v.mic.fault();
        let mut mic = item(v.s(41), if fault { v.s(44) } else { word(9, lang) }, device + self.ctl + 8).about(About::Mic);
        mic.h = self.ctl + 22;
        if fault {
            mic.tone = WARN;
        }
        let list = [
            item(v.s(8), "", half * 2).about(About::Source),
            item(TEXT[5][lang], "", wide).about(About::Game),
            mic,
        ];
        let note = if locked { v.s(20).to_string() } else { String::new() };
        let y = self.rows(f, &list, &[(note, WARN)]).0;
        self.segments(AUDIO, &[AUDIO; 2], f.lr, y[0], &[half; 2], &sources, c.game as usize, ink);
        let who = match (&v.target, c.game) {
            (_, false) => v.s(25),
            (Some((_, n)), _) => n.as_str(),
            _ => v.s(11),
        };
        self.select(GAME, f.lr, y[1], wide, who, if c.game { ink } else { MUTED });
        self.mic_control(f.lr, y[2], device, v);
    }
    unsafe fn tab_replay(&mut self, f: &Frame, a: &App) {
        let v = &a.studio;
        let c = &v.cfg;
        let lang = v.lang;
        let locked = v.running.is_some() || v.rec || v.replay;
        let ink = if locked { MUTED } else { FG };
        let note = if locked { v.s(20).to_string() } else { String::new() };
        let (y, end) = self.rows(f, &[item(v.s(12), "", 170).about(About::Length)], &[(note, WARN)]);
        let len = format!("{} s", c.seconds);
        let keeps = word(23, lang).replace("{}", &c.seconds.to_string());
        let ram = word(6, lang).replace("{}", &c.estimate_mb().0.to_string());
        self.finder(f, end, &keeps, &[ram], if v.replay { LIVE_INK } else { FG });
        self.stepper([LESS, LENGTH, MORE], f.lr - 170, y[0], 170, &len, true, ink);
    }
    /// The four global shortcuts together, in the order of the left column.
    unsafe fn tab_keys(&mut self, f: &Frame, a: &App) {
        let v = &a.studio;
        let lang = v.lang;
        let change = word(10, lang);
        let video = |i: usize, name| (ROW_KEY + i, name, v.hot.values[i].text(), v.hot.active(i));
        let all = [
            (ROW_KEY + CAPTURE, a.cfg.s(1), combo(a.cfg.mods, a.cfg.key), a.hot != 0),
            video(0, word(11, lang)),
            video(1, word(12, lang)),
            video(2, word(13, lang)),
        ];
        let help = [About::CaptureKey, About::RecordKey, About::ReplayKey, About::ClipKey];
        let mut list: Vec<_> =
            all.iter().zip(help).map(|(k, h)| item(k.1, "", self.keys_width(&k.2, change)).about(h)).collect();
        let open = tour_word(17, lang);
        let open_w = self.width(open, BODY, false) + 36;
        list.push(item(tour_word(16, lang), "", open_w));
        // The caps already show the shortcut; only news about it is worth a line.
        let news = about_keys(a) && (a.error || !a.status.starts_with(a.cfg.s(11)));
        let status = if news { a.status.clone() } else { String::new() };
        let y = self.rows(f, &list, &[(status, if a.error { WARN } else { SOFT })]).0;
        // A shortcut that could not be registered shows in amber.
        for ((id, _, keys, active), y) in all.iter().zip(&y) {
            self.keys_btn(*id, f.lr, *y, keys, *active, change);
        }
        self.btn(TOUR_OPEN, f.lr - open_w, y[4], open_w, self.ctl, open, Look::Normal);
    }
}
