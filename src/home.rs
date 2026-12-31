//! The home screen: the living plates, the actions on one fluted sheet under
//! them and the settings in five tabs on another. Laid out from the window size:
//! closer together when small, larger when there is room.
use super::*;
use scene::{Set, Sheet};

pub const TAB: usize = 120;
pub const TABS: usize = 5;
/// Capture delay, one id per choice.
pub const DELAY: usize = 170;
pub const DELAYS: [u32; 4] = [0, 3, 5, 10];
/// On the capture button: the latest picture, and area or whole screen.
pub const LATEST: usize = 944;
pub const AREA: usize = 945;
/// The front plate, which answers a click just for the fun of it.
pub const PLATES: usize = 946;
/// Buttons of the window itself, and the way back from the editor.
pub const WIN_MIN: usize = 940;
pub const WIN_MAX: usize = 941;
pub const WIN_CLOSE: usize = 942;
pub const BACK: usize = 943;
/// The strip at the top that moves the window.
pub const HEADER: i32 = 72;
/// Scale of the home screen: in a window larger than the usual one everything
/// grows with it, text included. In steps, so that a resize reuses its fonts.
pub fn zoom(size: (i32, i32), base: f64) -> f64 {
    let fit = (size.0 as f64 / W as f64).min(size.1 as f64 / H as f64) / base;
    base * ((fit * 24.).floor() / 24.).clamp(1., 3.)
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
    ["Ready to record", "Pronto para gravar", "Готово к записи", "准备录制", "録画の準備完了"],
    ["Replay on", "Replay ligado", "Повтор включён", "回放已开启", "リプレイ オン"],
    ["Area", "Área", "Область", "区域", "範囲"],
    ["Full screen", "Tela inteira", "Весь экран", "整个屏幕", "全画面"],
    ["Record", "Gravar", "Записать", "录制", "録画"],
    ["Stop", "Parar", "Остановить", "停止", "停止"],
    ["Start replay", "Ligar replay", "Вкл. повтор", "开启回放", "リプレイ開始"],
    ["Turn off", "Desligar", "Выключить", "关闭回放", "リプレイ停止"],
    ["Keeps {} s", "Guarda {} s", "Хранит {} с", "保留 {} 秒", "直近 {} 秒"],
    ["Off", "Desligado", "Выкл.", "关闭", "オフ"],
    ["On", "Ligado", "Вкл.", "开启", "オン"],
    ["60 makes movement smoother", "60 deixa o movimento mais suave", "60: движения плавнее", "60 让动作更流畅", "60 は動きがなめらかです"],
    ["The sound that goes into the video", "O som que entra no vídeo", "Звук, который попадёт в видео", "录入视频的声音", "動画に入る音です"],
    ["Open the game first", "Abra o jogo antes", "Сначала откройте игру", "请先打开游戏", "先にゲームを起動します"],
    ["Device", "Aparelho", "Устройство", "设备", "デバイス"],
    ["PC memory", "Memória do PC", "Память ПК", "电脑内存", "PC のメモリ"],
    ["About {} MB", "Cerca de {} MB", "Около {} МБ", "约 {} MB", "約 {} MB"],
    ["{} MB a minute", "{} MB por minuto", "{} МБ в минуту", "每分钟 {} MB", "毎分 {} MB"],
    ["Off, it stays closed", "Desligado, ele fica fechado", "Выкл.: он закрыт", "关闭时不会启用", "オフの間は閉じています"],
    ["Open folder", "Abrir pasta", "Открыть папку", "打开文件夹", "フォルダを開く"],
    ["Videos folder", "Pasta dos vídeos", "Папка с видео", "视频文件夹", "動画フォルダ"],
    ["Pause", "Pausar", "Пауза", "暂停", "一時停止"],
    ["Continue", "Continuar", "Продолжить", "继续", "再開"],
];
pub fn word(i: usize, lang: usize) -> &'static str {
    WORDS[i][lang]
}

/// Where the parts of the home screen are, in logical units.
#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub compact: bool,
    /// Margin of the window and space between the parts.
    pad: i32,
    gap: i32,
    /// Top of the window buttons and of the status.
    head: i32,
    top: i32,
    /// The room of the plates: width from the left margin, and bottom.
    stage: (i32, i32),
    /// The sheet of actions and the one of settings.
    acts: R,
    set: R,
    /// Space inside the sheet of actions, and height of the capture button.
    inset: i32,
    card: i32,
    /// Left and right ends of the settings, and height of their controls.
    lx: i32,
    lr: i32,
    ctl: i32,
}
impl Frame {
    pub fn new(w: i32, h: i32) -> Self {
        let compact = w < 1100 || h < 800;
        // A low window still has room to the sides.
        let narrow = w < 1100;
        let (pad, gap) = if compact { (20, 12) } else { (28, 16) };
        let head = if compact { 12 } else { 18 };
        let top = head + if compact { 54 } else { 60 };
        let right = if narrow { 384 } else { (460 + (w - W) / 4).min(580) };
        let left = w - pad * 2 - gap - right;
        let (inset, card, row) = if narrow { (10, 108, 92) } else if compact { (12, 116, 84) } else { (12, 132, 104) };
        let tall = inset * 3 + card + row;
        let side = if compact { 18 } else { 22 };
        let set = R(w - pad - right, top, right, h - top - pad);
        Self {
            compact,
            pad,
            gap,
            head,
            top,
            stage: (left, h - pad - tall),
            // Very wide, the plates show at its side.
            acts: R(pad, h - pad - tall, left.min(760), tall),
            set,
            inset,
            card,
            lx: set.0 + side,
            lr: set.0 + set.2 - side,
            ctl: if h < 700 { 44 } else if compact { 46 } else { 56 },
        }
    }
    /// Middle of the front plate and its size.
    fn plate(&self) -> (f32, f32, f32) {
        // As in the usual window: beside the middle, for the ones behind it.
        let from = self.top as f32 - 6.;
        let room = (self.stage.0 as f32, self.stage.1 as f32 - from);
        let unit = (room.0 / 608.).min(room.1 / 488.) * 430.;
        let wide = unit / 430. * 608.;
        let left = self.pad as f32 + (room.0 - wide) * 0.4;
        (left + 0.4424 * wide, from + room.1 * 0.576, unit)
    }
}

/// A setting: its name, the "?" that explains it and a phrase that helps to choose.
struct Item<'a> {
    name: &'a str,
    help: Option<About>,
    text: &'a str,
    tone: u32,
}
fn item<'a>(name: &'a str, help: Option<About>, text: &'a str) -> Item<'a> {
    Item { name, help, text, tone: SOFT }
}
/// A choice on the capture button, which is light, or on a sheet.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum On {
    Card,
    Sheet,
    /// In the dock of the editor, each with the room of its word.
    Dock,
    /// Cannot change while a session runs: only the outline is left.
    Locked,
}

/// The status line speaks of the capture shortcut, not of a capture.
fn about_keys(a: &App) -> bool {
    a.hot == 0 || a.status.starts_with(a.cfg.s(11)) || a.status.starts_with(a.cfg.s(10))
}

impl Ui {
    /// Height in logical units of `s` wrapped at `w`.
    pub(super) unsafe fn measured(&self, s: &str, w: i32, size: i32) -> i32 {
        let probe = R(0, self.h * 2, self.u(w), self.h);
        (wrap_label(self.dc, probe, s, self.u(size), false, FG) as f64 / self.scale).ceil() as i32
    }
    /// The largest size from `most` down to `least` at which `s` fits in `w`.
    unsafe fn sized(&mut self, s: &str, w: i32, most: i32, least: i32, bold: bool) -> i32 {
        let size = (least..=most).rev().find(|n| self.width(s, *n, bold) <= w);
        self.stage.overflow |= size.is_none();
        size.unwrap_or(least)
    }
    /// The name, the phrase and the place of the control of each setting, in rows
    /// of the same height. Returns the controls, and the top and height of a row.
    unsafe fn items(&mut self, f: &Frame, area: (i32, i32), rows: i32, list: &[Item]) -> (Vec<R>, i32) {
        let (top, tall) = (area.0, area.1 / rows);
        let w = f.lr - f.lx;
        let gap = if f.ctl < 50 { 7 } else { 10 };
        let mut out = vec![];
        for (i, it) in list.iter().enumerate() {
            let phrase = if it.text.is_empty() { 0 } else { 22 };
            let all = 26 + phrase + gap + f.ctl;
            self.stage.overflow |= all > tall;
            let mut y = top + i as i32 * tall + (tall - all) / 2;
            let room = w - if it.help.is_some() { 32 } else { 0 };
            let size = self.sized(it.name, room, if f.compact { 18 } else { 20 }, 14, true);
            self.text(f.lx, y, room, 26, it.name, size, true, FG);
            if let Some(help) = it.help {
                let name_w = self.width(it.name, size, true);
                self.question(HELP + help as usize, f.lx, y + 2, name_w);
            }
            y += 26;
            if phrase > 0 {
                let size = self.sized(it.text, w, if f.compact { 15 } else { 16 }, 12, false);
                self.text(f.lx, y, w, 22, it.text, size, false, it.tone);
                y += 22;
            }
            out.push(R(f.lx, y + gap, w, f.ctl));
        }
        (out, tall)
    }
    /// The "?" after the name of a setting. The name answers the click too.
    unsafe fn question(&mut self, id: usize, x: i32, y: i32, name_w: i32) {
        let area = self.r(x, y - 2, name_w + 34, 26);
        self.hits.push((id, area));
        let hover = area.inside(self.mouse);
        let dot = self.r(x + name_w + 9, y, 22, 22);
        self.lift(id, dot);
        let warm = self.stage.motion.to((Part::Face, id), hover as u8 as f32, 90., Curve::Ease);
        let face = ((lerp(43., 87., warm)) as u32) << 24 | 0xff_ffff;
        self.blob((dot.0 as f32, dot.1 as f32, dot.2 as f32, dot.3 as f32), dot.3 as f32 / 2., face);
        // A shape instead of a letter: a font centres its line, not the mark.
        let size = 16. * self.scale as f32;
        let hook: Vec<_> = (0..=14)
            .map(|i| (190. + i as f32 * 15.).to_radians())
            .map(|a: f32| (12. + 3.9 * a.cos(), 8.9 + 3.9 * a.sin()))
            .chain([(12.3, 12.9), (12., 14.)])
            .collect();
        let (x, y) = (dot.0 as f32 + (dot.2 as f32 - size) / 2., dot.1 as f32 + (dot.3 as f32 - size) / 2.);
        glyph(self.dc, x, y, size, &[Shape::Line(&hook), Shape::Dot(12., 18.9, 1.6)], FG, 1.9 * self.scale as f32);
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
    /// Choices side by side; the pill travels to the chosen one, which does not
    /// react. `ids` repeats one id when the action just toggles.
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn choice(&mut self, anim: usize, ids: &[usize], r: R, names: &[&str], sel: usize, on: On) {
        let all = self.r(r.0, r.1, r.2, r.3);
        self.lift(anim, all);
        let (ink, rest) = match on {
            On::Card => (FG, 0x5a2413),
            On::Sheet | On::Dock => (INK, SOFT),
            On::Locked => (FG, SOFT),
        };
        match on {
            On::Card => round_argb(self.dc, all, self.u(RADIUS), 0x1c21_0703, 0),
            On::Sheet | On::Dock => self.glass_at(all, RADIUS, Glass::Well, 1.),
            On::Locked => self.outline(all, RADIUS, 0x66ff_f4ec, self.u(1).max(1)),
        }
        // On the button each has the room of its word; on a sheet they are equal.
        let inner = r.2 - 8;
        let words: Vec<i32> = names.iter().map(|n| self.width(n, if on == On::Dock { 15 } else { 18 }, true)).collect();
        let spare = (inner - words.iter().sum::<i32>()) / names.len() as i32;
        let widths: Vec<i32> = words.iter().map(|w| if matches!(on, On::Card | On::Dock) { w + spare } else { inner / names.len() as i32 }).collect();
        let before: i32 = widths[..sel].iter().sum();
        let mut to = |id: usize, v: i32| self.stage.motion.to((Part::Slide, id), v as f32, 150., Curve::Glide);
        let (at, w) = (to(anim, before), to(anim + 500, widths[sel]));
        let (k, edge) = (self.scale as f32, self.u(4));
        let pill = R(all.0 + edge + (at * k).round() as i32, all.1 + edge, (w * k).round() as i32, all.3 - edge * 2);
        let most = match on {
            On::Dock => 15,
            On::Card => 16,
            _ if r.3 < 50 => 16,
            _ => 18,
        };
        let fits = |n: &str, w: i32| (11..=most).rev().find(|s| self.width(n, *s, true) <= w - if on == On::Sheet { 20 } else { 10 }).unwrap_or(11);
        let size = names.iter().zip(&widths).map(|(n, w)| fits(n, *w)).min().unwrap_or(most);
        let mut cells = vec![];
        let mut from = r.0 + 4;
        for (i, name) in names.iter().enumerate() {
            // Edge to edge at any scale.
            let cell = R(self.u(from), all.1, self.u(from + widths[i]) - self.u(from), all.3);
            from += widths[i];
            self.stage.overflow |= self.width(name, size, true) > widths[i] - 4;
            if on != On::Locked {
                // The chosen one takes the click and does nothing with it: a double
                // click must not reach the button under it.
                self.hits.push((if i == sel { 0 } else { ids[i] }, cell));
            }
            let hot = i != sel && matches!(on, On::Sheet | On::Dock) && cell.inside(self.mouse);
            let c = if hot || on == On::Locked && i == sel { FG } else { rest };
            let c = self.ink([Part::Ink, Part::Extra][i % 2], anim + 500 + i / 2, c);
            label(self.dc, cell, name, self.u(size), true, c, true);
            cells.push((cell, *name));
        }
        // Over the names, with its own letters: each one changes colour exactly
        // where the pill passes, instead of fading on its own.
        match on {
            On::Card => self.panel(pill, KEY_RADIUS, INK),
            On::Sheet | On::Dock => self.panel(pill, KEY_RADIUS, ACCENT),
            On::Locked => self.outline(pill, KEY_RADIUS, 0xff00_0000 | FG, self.u(2)),
        }
        if on != On::Locked {
            self.under_pill(pill, &cells, size, ink);
        }
        self.settle();
    }
    /// The names again, only where the pill is.
    unsafe fn under_pill(&self, pill: R, cells: &[(R, &str)], size: i32, ink: u32) {
        let saved = SaveDC(self.dc);
        IntersectClipRect(self.dc, pill.0, pill.1, pill.0 + pill.2, pill.1 + pill.3);
        for (cell, name) in cells {
            label(self.dc, *cell, name, self.u(size), true, ink, true);
        }
        RestoreDC(self.dc, saved);
    }
    /// A field that opens something: value on the left, `tail` on the right.
    unsafe fn field(&mut self, id: usize, r: R, s: &str, tail: &str, ink: u32, on: On) {
        let all = self.r(r.0, r.1, r.2, r.3);
        self.lift(id, all);
        let open = self.menu == id;
        if on == On::Locked {
            self.outline(all, RADIUS, 0x66ff_f4ec, self.u(1).max(1));
        } else {
            self.hits.push((id, all));
            let hot = open || all.inside(self.mouse);
            let c = self.stage.motion.color((Part::Fill, id), if hot { 0xff4a_160a } else { 0xa60b_0203 }, 130.);
            round_argb(self.dc, all, self.u(RADIUS), c, 0);
        }
        let size = if r.3 < 50 { 16 } else { 18 };
        let keys = id >= ROW_KEY && id <= ROW_LAST;
        let end = if on == On::Locked { 18 } else if keys { 18 } else { 46 };
        let tail_w = if tail.is_empty() { 0 } else { self.width(tail, size - 2, false) + 12 };
        let inner = R(all.0, all.1, all.2 - self.u(18), all.3);
        if let Some(ink) = self.done_ink(id, inner, 0xff00_0000 | ink) {
            self.text(r.0 + 20, r.1, r.2 - 20 - end - tail_w, r.3, s, size, false, ink);
            if tail_w > 0 {
                self.text_right(r.0 + r.2 - end - tail_w, r.1, tail_w, r.3, tail, size - 2, SOFT);
            }
        }
        if on != On::Locked && !keys {
            self.chevron(id, self.r(r.0 + r.2 - 40, r.1, 22, r.3), 18);
        }
        self.settle();
    }
    /// Less, the value with its menu, and more.
    unsafe fn steps(&mut self, r: R, s: &str, on: On) {
        let all = self.r(r.0, r.1, r.2, r.3);
        let size = if r.3 < 50 { 16 } else { 18 };
        if on == On::Locked {
            self.outline(all, RADIUS, 0x66ff_f4ec, self.u(1).max(1));
            label(self.dc, all, s, self.u(size), false, FG, true);
            return;
        }
        self.glass_at(all, RADIUS, Glass::Well, 1.);
        let side = r.3 - 8;
        for (id, x, w) in [(LESS, r.0 + 4, side), (LENGTH, r.0 + 8 + side, r.2 - 16 - side * 2), (MORE, r.0 + r.2 - 4 - side, side)] {
            let b = self.r(x, r.1 + 4, w, side);
            self.hits.push((id, b));
            self.lift(id, b);
            let warm = self.stage.motion.to((Part::Face, id), b.inside(self.mouse) as u8 as f32, 90., Curve::Ease);
            self.brighten(b, KEY_RADIUS, warm);
            match id {
                LESS => self.icon(b, Icon::Minus, 22, FG),
                MORE => self.icon(b, Icon::Plus, 22, FG),
                _ => label(self.dc, b, s, self.u(size), false, FG, true),
            }
            self.settle();
        }
    }
    /// The latest captures, each one a click away from the editor, and the way
    /// to their folder.
    unsafe fn gallery(&mut self, f: &Frame, a: &App, top: i32, tall: i32) {
        let (lang, w) = (a.studio.lang, f.lr - f.lx);
        let top = top + if f.compact { 6 } else { 18 };
        let tall = tall - if f.compact { 6 } else { 18 };
        let link = self.link(49, f.lr, top - 5, word(43, lang));
        let title = word(1, lang);
        let size = self.sized(title, w - link - 8, if f.compact { 18 } else { 20 }, 14, true);
        self.text(f.lx, top, w - link - 8, 26, title, size, true, FG);
        let Some(shots) = &a.recent else { return };
        let (first, gap) = (top + if f.compact { 36 } else { 38 }, if f.compact { 8 } else { 10 });
        let room = (top + tall - first).min(232 * w / 416);
        if room < 60 {
            return;
        }
        if shots.is_empty() {
            let r = self.r(f.lx, first, w, room);
            self.glass_at(r, RADIUS, Glass::Well, 1.);
            label(self.dc, r, word(4, lang), self.u(BODY), false, SOFT, true);
            return;
        }
        let half = (w - gap) / 2;
        let one = (room - gap) * 118 / 222;
        for (i, shot) in shots.iter().take(3).enumerate() {
            let r = match i {
                0 => R(f.lx, first, w, if shots.len() == 1 { room } else { one }),
                _ => R(f.lx + (i as i32 - 1) * (half + gap), first + one + gap, half, room - one - gap),
            };
            self.shot(recent::SHOT + i, shot, r);
        }
    }
    /// One of the latest captures, brighter under the mouse.
    unsafe fn shot(&mut self, id: usize, shot: &Arc<recent::Shot>, r: R) {
        let r = self.r(r.0, r.1, r.2, r.3);
        self.hits.push((id, r));
        self.lift(id, r);
        recent::draw(self.dc, shot, r, self.u(RADIUS));
        let warm = self.warmth(id, r);
        self.brighten(r, RADIUS, warm * 1.6);
        self.settle();
    }
    /// Shows what was drawn in `r` `down` pixels lower and only `alpha` of the
    /// way from what was `under` it. In place: a whole panel has to fit a frame.
    pub(super) unsafe fn rise(&mut self, r: R, under: &Surface, down: usize, alpha: f32) {
        GdiFlush();
        let (all, x, y) = (self.w as usize, r.0 as usize, r.1 as usize);
        let (w, h) = (r.2 as usize, r.3 as usize);
        if r.0 < 0 || r.1 < 0 || x + w > all || y + h > self.h as usize {
            return;
        }
        let t = (alpha.clamp(0., 1.) * 256.) as u32;
        let below = under.view();
        let pixels = self.buf.pixels();
        // From the bottom, so that each row is read before it is written.
        for row in (0..h).rev() {
            let to = (y + row) * all + x;
            for i in 0..w {
                let back = below[row * w + i];
                let face = if row >= down { pixels[to - down * all + i] } else { back };
                pixels[to + i] = blend(back, face, t);
            }
        }
    }
    /// Keeps of `r` only what is inside a circle; around it, what was `rest`.
    unsafe fn iris(&mut self, r: R, rest: &Surface, (cx, cy): (f32, f32), radius: f32) {
        GdiFlush();
        let (all, w) = (self.w as usize, r.2 as usize);
        if r.0 < 0 || r.1 < 0 || r.0 + r.2 > self.w || r.1 + r.3 > self.h {
            return;
        }
        let was = rest.view();
        let pixels = self.buf.pixels();
        for j in 0..r.3 as usize {
            let row = &mut pixels[(r.1 as usize + j) * all + r.0 as usize..][..w];
            let dy = r.1 as f32 + j as f32 + 0.5 - cy;
            for (i, (p, old)) in row.iter_mut().zip(&was[j * w..]).enumerate() {
                let d = (r.0 as f32 + i as f32 + 0.5 - cx).hypot(dy);
                let t = ((radius - d + 0.5).clamp(0., 1.) * 256.) as u32;
                *p = blend(*old, *p, t);
            }
        }
    }
    /// Names of the tabs, and the pill that slides to the chosen one. An amber dot
    /// marks a tab with something to look at.
    unsafe fn tab_strip(&mut self, f: &Frame, names: [&str; TABS], sel: usize, warn: [bool; TABS]) -> i32 {
        let (y, h) = (f.set.1 + if f.compact { 14 } else { 22 }, if f.compact { 42 } else { 46 });
        let room = f.lr - f.lx;
        // Long names in a narrow window give up some of the space around them.
        let (mut size, mut pad) = (16, 12);
        let total = |ui: &Ui, size: i32, pad: i32| names.iter().map(|n| ui.width(n, size, true) + pad * 2).sum::<i32>();
        while total(self, size, pad) > room && size > 13 {
            if pad > 8 { pad -= 1 } else { size -= 1 }
        }
        let all = total(self, size, pad);
        self.stage.overflow |= all > room;
        let gap = (room - all) as f32 / (TABS as f32 - 1.);
        // Where each pill goes, from the left end of the content.
        let mut spots = [(0, 0); TABS];
        let mut x = 0.;
        for (spot, name) in spots.iter_mut().zip(names) {
            let w = self.width(name, size, true) + pad * 2;
            *spot = (x as i32, w);
            x += w as f32 + gap;
        }
        let mut to = |id: usize, v: i32| self.stage.motion.to((Part::Slide, id), v as f32, 150., Curve::Glide);
        let (at, w) = (to(600, spots[sel].0), to(601, spots[sel].1));
        let k = self.scale as f32;
        let pill = R(self.u(f.lx) + (at * k).round() as i32, self.u(y), (w * k).round() as i32, self.u(h));
        let mut cells = vec![];
        for (i, name) in names.into_iter().enumerate() {
            let id = TAB + i;
            let (x, w) = (f.lx + spots[i].0, spots[i].1);
            let area = self.r(x, y, w, h);
            self.hits.push((id, area));
            let chosen = i == sel;
            let hover = !chosen && area.inside(self.mouse);
            self.lift(id, area);
            let warm = self.stage.motion.to((Part::Face, id), hover as u8 as f32, 90., Curve::Ease);
            self.brighten(area, RADIUS, warm * 1.4);
            let c = self.ink(Part::Ink, id, if hover { FG } else { SOFT });
            label(self.dc, area, name, self.u(size), false, c, true);
            self.settle();
            cells.push((area, name));
        }
        self.panel(pill, RADIUS, ACCENT);
        self.under_pill(pill, &cells, size, INK);
        for (i, spot) in spots.into_iter().enumerate().filter(|s| warn[s.0]) {
            let dot = ((f.lx + spot.0 + spot.1 - 11) as f32 * k, (y + 7) as f32 * k, 8. * k, 8. * k);
            self.blob(dot, 4. * k, 0xff00_0000 | if i == sel { 0xc97a00 } else { WARN });
        }
        y + h
    }
    /// A quiet button that ends at `right`, for what opens elsewhere. Returns its width.
    unsafe fn link(&mut self, id: usize, right: i32, y: i32, s: &str) -> i32 {
        let w = self.width(s, BODY, false) + 28;
        self.btn(id, right - w, y, w, 36, s, Look::Normal);
        w
    }
    /// The line under the settings: `note` in `tone` and a button at the end.
    unsafe fn footer(&mut self, f: &Frame, note: &str, tone: u32, help: Option<About>, link: Option<(usize, &str)>) {
        let bottom = f.set.1 + f.set.3 - if f.compact { 14 } else { 20 };
        let link_w = link.map_or(0, |(id, s)| self.link(id, f.lr, bottom - 36, s) + 14);
        if note.is_empty() {
            return;
        }
        let room = f.lr - f.lx - link_w - if help.is_some() { 32 } else { 0 };
        let size = (12..=16).rev().find(|n| self.width(note, *n, false) <= room);
        match size {
            Some(size) => {
                self.text(f.lx, bottom - 36, room, 36, note, size, false, tone);
                if let Some(help) = help {
                    let w = self.width(note, size, false);
                    self.question(HELP + help as usize, f.lx, bottom - 29, w);
                }
            }
            None => {
                let size = [14, 13, 12].into_iter().find(|n| self.measured(note, room, *n) <= 40);
                self.stage.overflow |= size.is_none();
                let size = size.unwrap_or(12);
                let h = self.measured(note, room, size);
                wrap_label(self.dc, self.r(f.lx, bottom - 18 - h / 2, room, h + 2), note, self.u(size), false, tone);
            }
        }
    }
    /// The buttons of the window, and `title` at `x`. The editor has them too.
    pub(super) unsafe fn window_buttons(&mut self, w: i32, y: i32, pad: i32, zoomed: bool) {
        let k = self.scale as f32;
        self.stage.frame.clear();
        for (i, id) in [WIN_MIN, WIN_MAX, WIN_CLOSE].into_iter().enumerate() {
            let r = self.r(w - pad + 9 - 134 + i as i32 * 46, y + 2, 42, 42);
            self.hits.push((id, r));
            self.stage.frame.push((id, r));
            self.lift(id, r);
            let hover = r.inside(self.mouse) as u8 as f32;
            let warm = self.stage.motion.to((Part::Face, id), hover, 90., Curve::Ease);
            if id == WIN_CLOSE {
                round_argb(self.dc, r, self.u(KEY_RADIUS), vidro::faded(0xff00_0000 | DANGER, warm), 0);
            } else {
                self.brighten(r, KEY_RADIUS, warm * 1.6);
            }
            let px = 20. * k;
            let (x, y) = (r.0 as f32 + (r.2 as f32 - px) / 2., r.1 as f32 + (r.3 as f32 - px) / 2.);
            let draw = |s: &[Shape]| glyph(self.dc, x, y, px, s, FG, 2.1 * k);
            match id {
                WIN_MIN => draw(&[Shape::Line(&[(6., 12.), (18., 12.)])]),
                WIN_CLOSE => draw(&[Shape::Line(&[(6., 6.), (18., 18.)]), Shape::Line(&[(18., 6.), (6., 18.)])]),
                _ if zoomed => draw(&[
                    Shape::Line(&[(5., 9.), (15., 9.), (15., 19.), (5., 19.), (5., 9.)]),
                    Shape::Line(&[(9., 5.), (19., 5.), (19., 15.)]),
                ]),
                _ => draw(&[Shape::Line(&[(6., 6.), (18., 6.), (18., 18.), (6., 18.), (6., 6.)])]),
            }
            self.settle();
        }
    }
    /// The plates behind everything, moved to this frame.
    unsafe fn plates(&mut self, a: &App, f: &Frame, covered: bool) {
        let (x, y, unit) = f.plate();
        let k = self.scale as f32;
        let sheet = |r: R, tint: f32, blur: f32| Sheet { r: self.r(r.0, r.1, r.2, r.3), radius: self.u(PLATE_RADIUS), tint, flutes: 0.65, blur };
        let set = Set {
            size: (self.w, self.h),
            scale: k,
            spot: (x * k, y * k),
            unit: unit * k,
            sheets: vec![sheet(f.acts, 0.46, 6.), sheet(f.set, 0.60, 9.)],
        };
        // Paused, nothing goes to the file: the plates rest too.
        let live = (a.studio.rec && a.studio.paused.is_none(), a.studio.replay);
        let still = self.stage.motion.instant || self.stage.motion.reduced;
        let mouse = (!covered && self.mouse.0 >= 0).then(|| (self.mouse.0 as f32 / k - x, y - self.mouse.1 as f32 / k));
        let alive = !covered && !a.hwnd.is_null() && GetForegroundWindow() == a.hwnd;
        let scene = &mut self.stage.scene;
        if !scene.settled(&set, live, still) {
            scene.draw(std::time::Instant::now(), set, live, mouse, alive, still);
        }
        match &scene.back {
            Some(s) => s.draw(self.dc, R(0, 0, self.w, self.h)),
            None => fill(self.dc, R(0, 0, self.w, self.h), BG),
        }
        let (w, h) = (unit * 0.94, unit * 0.6);
        let front = R(((x - w / 2.) * k) as i32, ((y - h / 2.) * k) as i32, (w * k) as i32, (h * k) as i32);
        self.hits.push((PLATES, front));
    }
    pub(super) unsafe fn settings(&mut self, a: &App) {
        let v = &a.studio;
        let (w, h) = ((self.w as f64 / self.scale).round() as i32, (self.h as f64 / self.scale).round() as i32);
        let f = Frame::new(w, h);
        self.stage.overflow = false;
        self.ctl = f.ctl;
        let covered = v.hot.draft.is_some() || a.dialog.is_some() || a.tour.is_some() || a.popup.is_some();
        self.plates(a, &f, covered);

        self.text(f.pad, f.head, 300, 46, "Suite Print", 21, true, FG);
        self.window_buttons(w, f.head, f.pad, a.full.is_some() || IsZoomed(a.hwnd) != 0);
        self.status(a, &f);
        self.actions(a, &f);

        let names = [word(0, v.lang), TEXT[7][v.lang], TEXT[6][v.lang], bindings::names(1, v.lang), word(16, v.lang)];
        let warn = [
            a.error && a.hot != 0,
            gpu::found() == Some(gpu::Kind::Cpu),
            v.mic.on && v.mic.fault(),
            false,
            a.hot == 0 || (0..CAPTURE).any(|i| !v.hot.active(i)),
        ];
        let top = self.tab_strip(&f, names, a.tab, warn) + if f.compact { 6 } else { 12 };

        // A tab that has just been chosen fades in from a little below.
        let fresh = self.stage.motion.pulse((Part::Tab, 0)).map(|t| Curve::Out.at(t));
        let body = self.r(f.set.0 + 2, top, f.set.2 - 4, f.set.1 + f.set.3 - top - 12);
        let under = fresh.and_then(|_| grab(self.dc, body));
        // The rows leave room for one line under them.
        let area = (top, f.set.1 + f.set.3 - top - if f.compact { 52 } else { 60 });
        match a.tab {
            0 => self.tab_capture(&f, a, (area.0, f.set.1 + f.set.3 - top - if f.compact { 16 } else { 24 })),
            1 => self.tab_video(&f, a, area),
            2 => self.tab_audio(&f, a, area),
            3 => self.tab_replay(&f, a, area),
            _ => self.tab_keys(&f, a, area),
        }
        if let (Some(t), Some(under)) = (fresh, under) {
            let rise = if self.stage.motion.reduced { 0. } else { self.u(8) as f32 };
            self.rise(body, &under, ((1. - t) * rise).round() as usize, t);
        }
        if let Some(id) = v.ask {
            self.ask_card(id, &f, v.lang);
        } else {
            self.stage.motion.forget(|k| k == (Part::Show, 3));
        }
        self.flight(a, &f);
        if v.hot.draft.is_some() {
            self.shortcut_editor(a);
        }
    }
    /// What the app is doing, in large letters over the plates, and what the
    /// person needs to know about it.
    unsafe fn status(&mut self, a: &App, f: &Frame) {
        let v = &a.studio;
        let busy = v.stopping || v.running.is_some() && !v.ready;
        let clock = v.rec && !busy;
        let kind = if busy { 1 } else if clock { 2 } else if v.replay { 3 } else { 4 };
        if self.stage.said != kind {
            if self.stage.said != 0 {
                self.stage.motion.kick((Part::Show, 0), 160.);
            }
            self.stage.said = kind;
        }
        let (x, w) = (f.pad, f.stage.0);
        let big = if f.compact { 36 } else { 46 };
        let tall = if clock { if f.compact { 64 } else { 84 } } else { big };
        let y = f.top + if f.compact { 0 } else { -2 };
        let r = self.r(x, y, w, tall + 14);
        let t = self.stage.motion.pulse((Part::Show, 0)).map(|t| Curve::Out.at(t));
        let under = t.and_then(|_| grab(self.dc, r));
        if clock {
            let secs = v.clock().as_secs();
            let time = if secs >= 3600 {
                format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
            } else {
                format!("{:02}:{:02}", secs / 60, secs % 60)
            };
            let paused = v.paused.is_some();
            let wide = self.clock(x, y, tall, &time, if paused { SOFT } else { FG });
            self.pause(x + wide + 22, y + (tall + 14) / 2 + 5, x + w, paused, v.lang);
        } else {
            let s = match kind {
                1 => v.state(),
                3 => word(25, v.lang).into(),
                _ => word(24, v.lang).into(),
            };
            let size = self.sized(&s, w, tall, 20, true);
            self.text(x, y, w, tall + 10, &s, size, true, FG);
        }
        if let (Some(t), Some(under)) = (t, under) {
            let rise = if self.stage.motion.reduced { 0. } else { self.u(7) as f32 };
            self.rise(r, &under, ((1. - t) * rise).round() as usize, t);
        }
        // Why something did not work, or how the last capture went wrong.
        let (note, ink) = if v.ask.is_some() || busy {
            ("", SOFT)
        } else if !v.note.is_empty() && v.note != v.state() {
            (v.note.as_str(), if v.bad { REC_INK } else { SOFT })
        } else if a.error && !about_keys(a) {
            (a.status.as_str(), REC_INK)
        } else {
            ("", SOFT)
        };
        if !note.is_empty() {
            // On a sheet of its own: red on the orange plates could not be read.
            let room = w - 40;
            let h = self.measured(note, room, 16).min(66);
            let wide = self.width(note, 16, false).min(room);
            let at = y + tall + if clock { 14 } else { 18 };
            self.glass_at(self.r(x, at, wide + 32, h + 20), RADIUS, Glass::Sheet, 1.);
            wrap_label(self.dc, self.r(x + 16, at + 10, wide + 4, h + 2), note, self.u(16), false, ink);
        }
    }
    /// Beside the clock, which is what it stops. Without room, only the icon.
    unsafe fn pause(&mut self, x: i32, middle: i32, end: i32, paused: bool, lang: usize) {
        let name = word(if paused { 46 } else { 45 }, lang);
        let words = self.width(name, 16, true);
        let named = x + words + 66 <= end;
        let r = self.r(x, middle - 23, if named { words + 66 } else { 46 }, 46);
        let ink = self.surface_btn(PAUSE, r, if paused { Look::Primary } else { Look::Normal });
        let icon = if paused { Icon::Play } else { Icon::Pause };
        self.icon(self.r(x + if named { 14 } else { 0 }, middle - 23, if named { 26 } else { 46 }, 46), icon, 22, ink);
        if named {
            let row = self.r(x + 48, middle - 23, words + 10, 46);
            label(self.dc, row, name, self.u(16), true, ink, false);
        }
        self.settle();
    }
    unsafe fn actions(&mut self, a: &App, f: &Frame) {
        let R(x, y, w, h) = f.acts;
        let (x, y, w) = (x + f.inset, y + f.inset, w - f.inset * 2);
        self.capture_card(a, f, R(x, y, w, f.card));
        let (top, tall) = (y + f.card + f.inset, h - f.card - f.inset * 3);
        let one = (w - f.inset * 2) as f32 / 3.;
        for i in 0..3 {
            let from = (i as f32 * (one + f.inset as f32)).round() as i32;
            self.act(i, R(x + from, top, one as i32, tall), a);
        }
    }
    /// The main button: captures, says how, and shows the latest one.
    unsafe fn capture_card(&mut self, a: &App, f: &Frame, r: R) {
        let lang = a.studio.lang;
        let all = self.r(r.0, r.1, r.2, r.3);
        self.hits.push((13, all));
        self.lift(13, all);
        let warm = self.warmth(13, all);
        let face = mix(0xff00_0000 | ACCENT, 0xff00_0000 | ACCENT_HOVER, warm);
        self.panel(all, CARD_RADIUS, face & 0xff_ffff);
        let latest = a.recent.as_ref().and_then(|s| {
            // While the newest is on its way, the place keeps the one before it.
            let flying = self.stage.motion.pulse((Part::Fly, 0)).is_some_and(|t| t * FLY_MS < FLIGHT) && !self.stage.motion.reduced;
            s.get(flying as usize).or(if flying { None } else { s.first() })
        });
        let tall = r.3 - 20;
        let wide = if a.recent.as_ref().is_some_and(|s| !s.is_empty()) { tall * 186 / 112 } else { 0 };
        let room = r.2 - wide - 24 - if wide > 0 { 26 } else { 24 };
        let title = a.cfg.s(4);
        let size = self.sized(title, room, if f.compact { 36 } else { 42 }, 17, true);
        let seg = if f.compact { 42 } else { 48 };
        self.text(r.0 + 24, r.1 + 8, room, r.3 - seg - 18, title, size, true, INK);
        let names = [word(26, lang), word(27, lang)];
        let sw = (names.iter().map(|n| self.width(n, 16, true) + 40).sum::<i32>() + 8).max(if f.compact { 200 } else { 246 }).min(room + 14);
        let at = R(r.0 + 10, r.1 + r.3 - 10 - seg, sw, seg);
        self.choice(AREA, &[AREA; 2], at, &names, a.cfg.quick as usize, On::Card);
        // The shortcut, where there is room for it.
        let keys = combo(a.cfg.mods, a.cfg.key).replace(" + ", "+");
        let left = at.0 + sw + 16;
        let right = r.0 + r.2 - wide - if wide > 0 { 24 } else { 14 };
        if let Some(size) = (14..=16).rev().find(|n| self.width(&keys, *n, false) <= right - left) {
            let ink = if a.hot == 0 { 0xb3261e } else { 0x7a3521 };
            self.text(left, at.1, right - left, seg, &keys, size, false, ink);
        }
        if let Some(shot) = latest {
            let place = self.latest(f);
            // It gives a little when the picture lands on it.
            let landed = self.stage.motion.pulse((Part::Fly, 0)).map(|t| (t * FLY_MS - FLIGHT) / (FLY_MS - FLIGHT));
            let landed = landed.filter(|t| *t >= 0. && !self.stage.motion.reduced);
            let grow = landed.map_or(0, |t| (self.u(place.2) as f32 * 0.025 * (1. - Curve::Out.at(t))) as i32);
            let id = LATEST;
            let r = self.r(place.0, place.1, place.2, place.3);
            self.hits.push((id, r));
            self.lift(id, r);
            recent::draw(self.dc, shot, R(r.0 - grow, r.1 - grow, r.2 + grow * 2, r.3 + grow * 2), self.u(RADIUS));
            let warm = self.warmth(id, r);
            self.brighten(r, RADIUS, warm * 1.5);
            self.settle();
        }
        self.settle();
    }
    /// Place of the latest capture on the main button.
    fn latest(&self, f: &Frame) -> R {
        let tall = f.card - 20;
        let wide = tall * 186 / 112;
        R(f.acts.0 + f.acts.2 - f.inset - 10 - wide, f.acts.1 + f.inset + 10, wide, tall)
    }
    /// A new capture leaves the front plate and lands on the main button.
    unsafe fn flight(&mut self, a: &App, f: &Frame) {
        let Some(t) = self.stage.motion.pulse((Part::Fly, 0)) else { return };
        let Some(shot) = a.recent.as_ref().and_then(|s| s.first()) else { return };
        let t = t * FLY_MS / FLIGHT;
        if self.stage.motion.reduced || t >= 1. {
            return;
        }
        let (place, (px, py, unit)) = (self.latest(f), f.plate());
        let k = self.scale as f32;
        let e = Curve::InOut.at((t - 0.24) / 0.76);
        let from = unit * 0.86 * lerp(1.08, 1., (t / 0.24).min(1.));
        let w = lerp(from, place.2 as f32, e) * k;
        let h = w * place.3 as f32 / place.2 as f32;
        let x = lerp(px, place.0 as f32 + place.2 as f32 / 2., e) * k;
        let y = lerp(py, place.1 as f32 + place.3 as f32 / 2., e) * k;
        let edge = self.u(2).max(1);
        let r = R((x - w / 2.) as i32, (y - h / 2.) as i32, w as i32, h as i32);
        let all = R(r.0 - edge, r.1 - edge, r.2 + edge * 2, r.3 + edge * 2);
        let alpha = (t / 0.16).min(1.);
        let radius = self.u(RADIUS);
        round_argb(self.dc, all, radius + edge, vidro::faded(0xff00_0000 | FG, alpha), 0);
        recent::fly(self.dc, shot, r, radius, alpha);
    }
    /// Recording, replay and clip. The colour of the function floods the button
    /// from its icon and drains back into it.
    unsafe fn act(&mut self, i: usize, b: R, a: &App) {
        let v = &a.studio;
        let id = [REC, REPLAY, CLIP][i];
        let r = self.r(b.0, b.1, b.2, b.3);
        self.hits.push((id, r));
        self.lift(id, r);
        let (color, fill, dark, live) = match i {
            0 => (REC_INK, REC_FILL, 0x210202, v.rec),
            1 => (LIVE_INK, LIVE_FILL, 0x02180d, v.replay),
            _ => (WARN, CLIP_FILL, 0x231700, false),
        };
        let flash = self.stage.motion.pulse((Part::Flash, id)).map(|t| t * CLIP_MS);
        let on = self.stage.motion.to((Part::Live, id), live as u8 as f32, if live { 260. } else { 140. }, Curve::Out);
        let still = self.stage.motion.reduced;
        let flood = match flash {
            Some(_) if still => 1.,
            Some(ms) if ms > CLIP_MS - 200. => 1. - Curve::Out.at((ms - CLIP_MS + 200.) / 200.),
            Some(ms) => Curve::Out.at(ms / 260.),
            None if still => live as u8 as f32,
            None => on,
        };
        // A clip needs the replay, so it stays dim until that is on.
        let off = i == 2 && !v.replay;
        let name = match (i, live) {
            (0, false) => word(28, v.lang),
            (0, true) => word(29, v.lang),
            (1, false) => word(30, v.lang),
            (1, true) => word(31, v.lang),
            _ => v.s(4),
        };
        let small = if i == 1 && live {
            word(32, v.lang).replace("{}", &v.cfg.seconds.to_string())
        } else {
            v.hot.values[i].text().replace(" + ", "+")
        };
        // Narrow, the icon goes over the name.
        let tight = b.2 < 172;
        let (icon, words, center) = if tight {
            (R(b.0, b.1 + 8, b.2, 32), R(b.0 + 6, b.1 + 41, b.2 - 12, b.3 - 46), true)
        } else {
            (R(b.0 + 16, b.1, 34, b.3), R(b.0 + 62, b.1 + (b.3 - 42) / 2, b.2 - 70, 42), false)
        };
        let size = self.sized(name, words.2, 18, 12, true);
        let small_size = (11..=14).rev().find(|n| self.width(&small, *n, false) <= words.2);
        let warm = self.warmth(id, r);
        let block = self.r(icon.0, icon.1, icon.2, icon.3);
        let middle = (block.0 as f32 + block.2 as f32 / 2., block.1 as f32 + block.3 as f32 / 2.);
        let turn = self.stage.motion.to((Part::Spin, id), live as u8 as f32, 340., Curve::Out);
        let turn = if still { 0. } else { -360. * turn };
        // The same button twice: at rest, and full of its colour.
        let face = |ui: &Self, full: bool| {
            let ink = if full { dark } else if off { MUTED } else { FG };
            if full {
                ui.panel(r, CARD_RADIUS, fill);
                ui.brighten(r, CARD_RADIUS, warm * 2.);
            } else {
                round_argb(ui.dc, r, ui.u(CARD_RADIUS), 0x14ff_ffff, 0);
                ui.brighten(r, CARD_RADIUS, warm);
            }
            let row = ui.r(words.0, words.1, words.2, 23);
            label(ui.dc, row, name, ui.u(size), true, ink, center);
            if let Some(size) = small_size {
                let row = ui.r(words.0, words.1 + 24, words.2, 18);
                let keys = i != 1 || !live;
                let ink = if full { dark } else if keys && !v.hot.active(i) { WARN } else if off { MUTED } else { SOFT };
                label(ui.dc, row, &small, ui.u(size), false, ink, center);
            }
            let ink = 0xff00_0000 | if full { dark } else if off { mix(color, MUTED, 0.45) & 0xff_ffff } else { color };
            match i {
                0 => {
                    // The dot becomes the square that stops.
                    let k = ui.scale as f32;
                    let half = lerp(10., 9., on) * k;
                    let corner = lerp(10., 4.5, on) * k;
                    ui.blob((middle.0 - half, middle.1 - half, half * 2., half * 2.), corner, ink);
                }
                1 => ui.icon_at(block, Icon::Replay, 32., ink, turn),
                _ => {
                    // For a moment after it worked, a check mark takes its place.
                    let t = match flash {
                        Some(ms) if ms < CLIP_MS - 200. => if still { 1. } else { Curve::Out.at(ms / 220.) },
                        Some(ms) => 1. - Curve::Out.at((ms - CLIP_MS + 200.) / 200.),
                        None => 0.,
                    };
                    let fade = |t: f32| ink & 0xff_ffff | ((t * 255.).clamp(1., 255.) as u32) << 24;
                    if t < 1. {
                        ui.icon_at(block, Icon::Clip, 32. * lerp(1., 0.8, t), fade(1. - t), 0.);
                    }
                    if t > 0. {
                        ui.icon_at(block, Icon::Check, 32. * lerp(0.8, 1., t), fade(t), 0.);
                    }
                }
            }
        };
        if flood <= 0. {
            face(self, false);
        } else if flood >= 1. {
            face(self, true);
        } else {
            let clean = grab(self.dc, r);
            face(self, false);
            let rest = grab(self.dc, r);
            if let (Some(clean), Some(rest)) = (clean, rest) {
                clean.draw(self.dc, r);
                face(self, true);
                let far = |x: i32, y: i32| (x as f32 - middle.0).hypot(y as f32 - middle.1);
                let all = far(r.0, r.1).max(far(r.0 + r.2, r.1)).max(far(r.0, r.1 + r.3)).max(far(r.0 + r.2, r.1 + r.3));
                self.iris(r, &rest, middle, flood * all * 1.05);
            }
        }
        self.settle();
    }
    unsafe fn tab_capture(&mut self, f: &Frame, a: &App, area: (i32, i32)) {
        let s = |i| a.cfg.s(i);
        let lang = a.studio.lang;
        let delays = DELAYS.map(|n| match n {
            0 => s(61).to_string(),
            n => format!("{n} s"),
        });
        let list = [
            item(s(60), Some(About::Delay), word(2, lang)),
            item(s(48), Some(About::Area), word(3, lang)),
        ];
        let (at, tall) = self.items(f, area, 4, &list);
        let sel = DELAYS.iter().position(|d| *d == a.cfg.delay).unwrap_or(0);
        let ids = std::array::from_fn::<_, 4, _>(|i| DELAY + i);
        let names = delays.each_ref().map(String::as_str);
        self.choice(DELAY, &ids, at[0], &names, sel, On::Sheet);
        self.choice(11, &[11; 2], at[1], &[word(33, lang), word(34, lang)], !a.cfg.quick as usize, On::Sheet);
        self.gallery(f, a, area.0 + tall * 2, area.1 - tall * 2);
    }
    unsafe fn tab_video(&mut self, f: &Frame, a: &App, area: (i32, i32)) {
        let v = &a.studio;
        let c = &v.cfg;
        let lang = v.lang;
        let l = |i: usize| TEXT[i][lang];
        let on = held_by(v);
        let list = [
            item(l(0), Some(About::Size), word(5, lang)),
            item(l(1), Some(About::Fps), word(35, lang)),
            item(l(2), Some(About::Rate), word(7, lang)),
            item(l(4), Some(About::RateType), word(8, lang)),
        ];
        let at = self.items(f, area, 4, &list).0;
        self.field(SIZE, at[0], &c.res_label(), "", FG, on);
        self.choice(FPS, &[FPS; 2], at[1], &["30", "60"], (c.fps != 30) as usize, on);
        let weight = word(41, lang).replace("{}", &c.estimate_mb().1.to_string());
        self.field(RATE, at[2], &format!("{} Mb/s", c.rate), &weight, FG, on);
        self.choice(RC, &[RC; 2], at[3], &["CBR", "VBR"], c.vbr as usize, on);
        // The processor works, but it takes speed from the game.
        let cpu = gpu::found() == Some(gpu::Kind::Cpu);
        let format = gpu::found().map_or("H.264".into(), |k| format!("H.264 · {}", k.name()));
        let (note, tone, help) = match (on == On::Locked, cpu) {
            (true, _) => (v.s(20), SOFT, None),
            (_, true) => (word(15, lang), WARN, Some(About::Format)),
            _ => (format.as_str(), SOFT, Some(About::Format)),
        };
        self.footer(f, note, tone, help, Some((FOLDER, word(44, lang))));
    }
    unsafe fn tab_audio(&mut self, f: &Frame, a: &App, area: (i32, i32)) {
        let v = &a.studio;
        let c = &v.cfg;
        let lang = v.lang;
        let on = held_by(v);
        let fault = v.mic.on && v.mic.fault();
        let mut mic = item(v.s(41), Some(About::Mic), if fault { v.s(44) } else { word(42, lang) });
        if fault {
            mic.tone = WARN;
        }
        let list = [
            item(v.s(8), Some(About::Source), word(36, lang)),
            item(TEXT[5][lang], Some(About::Game), word(37, lang)),
            mic,
            item(word(38, lang), None, ""),
        ];
        let (at, _) = self.items(f, area, 4, &list);
        self.choice(AUDIO, &[AUDIO; 2], at[0], &[v.s(9), v.s(10)], c.game as usize, on);
        let who = match (&v.target, c.game) {
            (_, false) => v.s(25),
            (Some((_, n)), _) => n.as_str(),
            _ => v.s(11),
        };
        self.field(GAME, at[1], who, "", if c.game { FG } else { MUTED }, on);
        // The microphone also changes during a recording, unlike the rest.
        self.choice(MIC, &[MIC; 2], at[2], &[word(33, lang), word(34, lang)], v.mic.on as usize, On::Sheet);
        self.meter(f, at[2], v);
        let name = v.mic.device.as_ref().map_or(v.s(42), |d| d.1.as_str());
        let ink = if fault { WARN } else if v.mic.on { FG } else { MUTED };
        self.field(MICS, at[3], name, "", ink, On::Sheet);
        let note = if on == On::Locked { v.s(20) } else { "" };
        self.footer(f, note, SOFT, None, None);
    }
    /// The voice arriving, beside the name of the microphone. Not animated here:
    /// it changes only when the voice does.
    unsafe fn meter(&mut self, f: &Frame, at: R, v: &Studio) {
        if !v.mic.on {
            return;
        }
        let y = at.1 - if f.ctl < 50 { 7 } else { 10 } - 22 - 26;
        let n = mic::LIGHTS as i32;
        let name = self.width(v.s(41), 20, true) + 48;
        let step = ((f.lr - f.lx - name) / n).min(9);
        let left = f.lr - step * n + 3;
        for i in 0..mic::LIGHTS {
            let c = match (i < v.mic.lights(), i + 2 >= mic::LIGHTS) {
                (false, _) => 0x30ff_ffff,
                (_, true) => 0xff00_0000 | WARN,
                _ => 0xff00_0000 | LIVE_INK,
            };
            round_argb(self.dc, self.r(left + i as i32 * step, y + 6, (step - 3).max(2), 14), self.u(2), c, 0);
        }
    }
    unsafe fn tab_replay(&mut self, f: &Frame, a: &App, area: (i32, i32)) {
        let v = &a.studio;
        let c = &v.cfg;
        let lang = v.lang;
        let on = held_by(v);
        let list = [item(v.s(12), Some(About::Length), ""), item(word(39, lang), None, "")];
        let at = self.items(f, area, 4, &list).0;
        self.steps(at[0], &format!("{} s", c.seconds), on);
        let ram = word(40, lang).replace("{}", &c.estimate_mb().0.to_string());
        let r = at[1];
        self.glass_at(self.r(r.0, r.1, r.2, r.3), RADIUS, Glass::Well, 1.);
        self.text(r.0 + 20, r.1, r.2 - 40, r.3, &ram, if r.3 < 50 { 16 } else { 18 }, false, FG);
        let note = if on == On::Locked { v.s(20) } else { "" };
        self.footer(f, note, SOFT, None, Some((FOLDER, word(44, lang))));
    }
    /// The global shortcuts together.
    unsafe fn tab_keys(&mut self, f: &Frame, a: &App, area: (i32, i32)) {
        let v = &a.studio;
        let lang = v.lang;
        let list = [
            item(word(0, lang), Some(About::CaptureKey), ""),
            item(bindings::names(0, lang), Some(About::RecordKey), ""),
            item(key_title(HOLD_KEY, lang), Some(About::PauseKey), ""),
            item(bindings::names(1, lang), Some(About::ReplayKey), ""),
            item(bindings::names(2, lang), Some(About::ClipKey), ""),
        ];
        let at = self.items(f, area, 5, &list).0;
        for (r, i) in at.into_iter().zip([CAPTURE, 0, HOLD_KEY, 1, 2]) {
            let (id, keys, active) = match i {
                CAPTURE => (ROW_KEY + CAPTURE, combo(a.cfg.mods, a.cfg.key), a.hot != 0),
                _ => (ROW_KEY + i, v.hot.values[i].text(), v.hot.active(i)),
            };
            // A shortcut that could not be registered shows in amber.
            let ink = if active { FG } else { WARN };
            self.field(id, r, &keys.replace(" + ", "+"), word(10, lang), ink, On::Sheet);
        }
        let news = about_keys(a) && (a.error || !a.status.starts_with(a.cfg.s(11))) && !a.status.is_empty();
        let (note, tone) = if news { (a.status.as_str(), if a.error { WARN } else { SOFT }) } else { ("Suite Print 3.0.1", SOFT) };
        self.footer(f, note, tone, None, Some((TOUR_OPEN, tour_word(17, lang))));
    }
    /// Fades in over the plates when an action needs to know which game to
    /// listen to, with the answers at hand.
    unsafe fn ask_card(&mut self, id: usize, f: &Frame, lang: usize) {
        let w = f.acts.2;
        let pad = if f.compact { 18 } else { 22 };
        let (x, inner) = (f.pad, w - pad * 2);
        let body = word(if id == REC { 20 } else { 19 }, lang);
        let body_h = self.measured(body, inner, 16);
        let (ctl, half) = (if f.compact { 44 } else { 52 }, (inner - 10) / 2);
        let tall = pad * 2 + 30 + 4 + body_h + 16 + ctl;
        let y = f.stage.1 - f.gap - tall;
        self.stage.overflow |= y < f.top + 46;
        let sheet = self.r(x, y, w, tall);
        let block = self.appear(3, sheet);
        self.glass_at(sheet, PLATE_RADIUS, Glass::Sheet, 1.);

        // The cross that sends it away.
        let cross = self.r(x + w - pad - 34, y + pad - 4, 36, 36);
        let ink = self.surface_btn(ASK_NO, cross, Look::Quiet);
        let px = 20. * self.scale as f32;
        let (cx, cy) = (cross.0 as f32 + (cross.2 as f32 - px) / 2., cross.1 as f32 + (cross.3 as f32 - px) / 2.);
        let lines = [Shape::Line(&[(6., 6.), (18., 18.)]), Shape::Line(&[(18., 6.), (6., 18.)])];
        glyph(self.dc, cx, cy, px, &lines, ink, (2.1 * self.scale) as f32);
        self.settle();

        let title = word(18, lang);
        let size = self.sized(title, inner - 44, 22, 14, true);
        self.text(x + pad, y + pad, inner - 44, 30, title, size, true, FG);
        let mut at = y + pad + 34;
        wrap_label(self.dc, self.r(x + pad, at, inner, body_h + 2), body, self.u(16), false, SOFT);
        at += body_h + 16;
        for (i, (id, name, look)) in [(ASK_GAME, word(21, lang), Look::Primary), (ASK_ALL, word(22, lang), Look::Normal)].into_iter().enumerate() {
            let r = self.r(x + pad + i as i32 * (half + 10), at, half, ctl);
            let ink = self.surface_btn(id, r, look);
            let size = self.sized(name, half - 28, 17, 12, true);
            label(self.dc, r, name, self.u(size), true, ink, true);
            self.settle();
        }
        self.appeared(block);
    }
}
/// How long the button celebrates a saved clip.
pub const CLIP_MS: f32 = 1500.;
/// A new capture travels to the button and lands on it.
pub const FLY_MS: f32 = 620.;
const FLIGHT: f32 = 470.;
/// Video settings wait for the end of a session.
fn held_by(v: &Studio) -> On {
    if v.running.is_some() || v.rec || v.replay { On::Locked } else { On::Sheet }
}
