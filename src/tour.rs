//! The tutorial: a card over the home screen with five short steps. It opens by
//! itself the first time and again with F1 or from the Shortcuts tab. The
//! pictures are drawn here, so they follow the language, the size of the window
//! and the shortcuts in use.
use super::*;

pub const TOUR_NEXT: usize = 910;
pub const TOUR_BACK: usize = 911;
pub const TOUR_SKIP: usize = 912;
pub const TOUR_OPEN: usize = 913;
pub const PAGES: usize = 5;
/// Its presence says that the tutorial was already seen.
const SEEN: &str = "tutorial.txt";
/// The card, its margin and the picture, in logical units.
const CARD: P = (680, 524);
const PAD: i32 = 16;
const ART: P = (CARD.0 - PAD * 2, 262);
/// Where the pictures tell their story, in milliseconds.
const STORY: f32 = 950.;
/// Title and text of each page, then the buttons and the rest, in the order EN, PT, RU, ZH, JA.
pub const TOUR_WORDS: &[[&str; 5]] = &[
    ["Capture any part of the screen", "Capture qualquer parte da tela", "Снимите любую часть экрана", "截取屏幕的任意部分", "画面の好きな部分を撮影"],
    [
        "Press the shortcut, drag over what you want and let go. The space bar takes the whole screen.",
        "Aperte o atalho, arraste sobre o que você quer e solte. A barra de espaço pega a tela inteira.",
        "Нажмите сочетание, выделите нужное мышью и отпустите. Пробел снимает весь экран.",
        "按下快捷键，拖动选择想要的区域，然后松开。按空格键可截取整个屏幕。",
        "ショートカットを押し、撮りたい部分をドラッグして離します。スペースキーで画面全体を撮影します。",
    ],
    ["Point out what matters", "Destaque o que importa", "Выделите главное", "标出重点", "大事な所を目立たせる"],
    [
        "The editor opens after each capture. Draw, add arrows and write, then copy or save the picture.",
        "Depois da captura, o editor abre. Desenhe, coloque setas e escreva. Então copie ou salve a imagem.",
        "После снимка откроется редактор. Рисуйте, ставьте стрелки, пишите, а затем скопируйте или сохраните.",
        "截图后会打开编辑器。可以绘画、添加箭头和文字，然后复制或保存图片。",
        "撮影するとエディターが開きます。描く、矢印や文字を入れる、そしてコピーか保存をします。",
    ],
    ["Record the screen", "Grave a tela em vídeo", "Записывайте экран", "录制屏幕", "画面を録画"],
    [
        "Press once to start and again to stop, even inside a game. The file goes to the Videos folder.",
        "Aperte uma vez para começar e outra para parar, mesmo dentro do jogo. O arquivo vai para a pasta Vídeos.",
        "Нажмите, чтобы начать, и ещё раз, чтобы остановить, даже в игре. Файл появится в папке «Видео».",
        "按一次开始，再按一次停止，在游戏中也可以。文件保存在视频文件夹。",
        "一度押すと開始、もう一度押すと停止。ゲーム中でも使えます。ファイルは動画フォルダーに入ります。",
    ],
    ["Save what just happened", "Salve o que acabou de acontecer", "Сохраните то, что только что было", "保存刚刚发生的精彩瞬间", "たった今の場面を保存"],
    [
        "Turn the replay on before you play. When something good happens, save the clip: it keeps the last {} seconds.",
        "Ligue o replay antes de jogar. Fez uma jogada boa? Salve o clipe: ele guarda os últimos {} segundos.",
        "Включите повтор перед игрой. Удачный момент? Сохраните клип: в нём останутся последние {} с.",
        "游戏前开启回放。出现精彩瞬间时保存片段，即可留下最近 {} 秒。",
        "遊ぶ前にリプレイをオンにします。良い場面が出たらクリップを保存。直近 {} 秒が残ります。",
    ],
    ["Always there, next to the clock", "Sempre por perto, ao lado do relógio", "Всегда рядом с часами", "始终在时钟旁待命", "いつでも時計の横に"],
    [
        "Closing the window does not close the app. Right-click its icon to open this menu.",
        "Fechar a janela não encerra o aplicativo. Clique com o botão direito no ícone para abrir este menu.",
        "Закрытие окна не завершает программу. Щёлкните значок правой кнопкой, чтобы открыть это меню.",
        "关闭窗口不会退出程序。右键点击图标即可打开此菜单。",
        "ウィンドウを閉じてもアプリは終了しません。アイコンを右クリックするとこのメニューが開きます。",
    ],
    ["Skip", "Pular", "Пропустить", "跳过", "スキップ"],
    ["Back", "Voltar", "Назад", "上一步", "戻る"],
    ["Next", "Próximo", "Далее", "下一步", "次へ"],
    ["Start using", "Começar a usar", "Начать", "开始使用", "使い始める"],
    ["See this tutorial again", "Ver este tutorial de novo", "Открыть это руководство снова", "再次查看本教程", "このガイドをもう一度見る"],
    ["Look here!", "Olha aqui!", "Смотри!", "看这里！", "ここを見て！"],
    ["How to use the app", "Como usar o aplicativo", "Как пользоваться программой", "使用教程", "アプリの使い方"],
    ["Open tutorial", "Abrir tutorial", "Открыть", "打开教程", "ガイドを開く"],
];
pub fn tour_word(i: usize, lang: usize) -> &'static str {
    TOUR_WORDS[i][lang]
}

#[derive(Default)]
pub struct Tour {
    pub page: usize,
    /// The last turn went backwards.
    back: bool,
}
/// The example landscape at the size of the picture, bright and dimmed, and
/// what the card showed in the last frame.
#[derive(Default)]
pub(super) struct Album {
    scene: Option<(P, Surface, Surface)>,
    shown: Option<(usize, R)>,
    old: Option<Surface>,
    /// The dimmed home screen, kept only while the card is moving: drawing it
    /// again would take half of each frame.
    home: Option<Surface>,
    /// This frame started from that picture.
    kept: bool,
}
impl Album {
    /// Before a frame: keeps the page being left, still in the back buffer.
    pub unsafe fn turn(&mut self, tour: Option<&Tour>, dc: HDC, repeat: bool) {
        match (tour, self.shown) {
            (None, _) => *self = Self::default(),
            (Some(t), Some((page, r))) if t.page != page => {
                self.old = if repeat { grab(dc, r) } else { None };
            }
            _ => {}
        }
    }
}
impl App {
    /// Shows the tutorial to who opens the app for the first time.
    pub unsafe fn welcome(&mut self) {
        if !self.cfg.dir.join(SEEN).exists() {
            self.open_tour();
        }
    }
    pub unsafe fn open_tour(&mut self) {
        if self.mode != Mode::Settings || self.studio.hot.draft.is_some() || self.dialog.is_some() {
            return;
        }
        self.close_popup();
        self.tour = Some(Tour::default());
        self.stage.motion.kick((Part::Tour, 0), STORY);
        self.redraw();
    }
    pub unsafe fn close_tour(&mut self) {
        if self.tour.take().is_some() {
            self.persist(SEEN, "1");
            self.redraw();
        }
    }
    /// A question of the recorder is under the card: the tutorial gives way.
    pub unsafe fn answer_first(&mut self) {
        if self.studio.ask.is_some() {
            self.close_tour();
        }
    }
    pub unsafe fn tour_step(&mut self, back: bool) {
        let Some(t) = self.tour.as_mut() else { return };
        if back && t.page == 0 {
            return;
        }
        if !back && t.page + 1 == PAGES {
            self.close_tour();
            return;
        }
        t.page = if back { t.page - 1 } else { t.page + 1 };
        t.back = back;
        self.stage.motion.kick((Part::Tour, 0), STORY);
        self.stage.motion.kick((Part::Tour, 1), 240.);
        self.redraw();
    }
    pub unsafe fn tour_action(&mut self, id: usize) {
        match id {
            TOUR_NEXT | TOUR_BACK => self.tour_step(id == TOUR_BACK),
            TOUR_SKIP => self.close_tour(),
            _ => {}
        }
    }
    pub unsafe fn tour_key(&mut self, key: usize) {
        const LEFT: usize = VK_LEFT as usize;
        const RIGHT: usize = VK_RIGHT as usize;
        match key {
            27 => self.close_tour(),
            LEFT => self.tour_step(true),
            13 => self.tour_step(false),
            // Unlike Enter, the arrow only turns pages.
            RIGHT if self.tour.as_ref().is_some_and(|t| t.page + 1 < PAGES) => self.tour_step(false),
            _ => {}
        }
    }
}
/// Progress of a part of the story that goes from `a` to `b`.
fn part(t: f32, a: f32, b: f32) -> f32 {
    Curve::InOut.at((t - a) / (b - a))
}
impl Ui {
    /// Puts back the home screen behind a tutorial in movement. False when it has
    /// to be drawn.
    pub(super) unsafe fn still_home(&mut self) -> bool {
        let m = &self.stage.motion;
        let moving = m.pulse((Part::Tour, 0)).is_some();
        let album = &mut self.stage.album;
        album.home = album.home.take().filter(|s| moving && (s.w, s.h) == (self.w, self.h));
        album.kept = album.home.is_some();
        if let Some(s) = &album.home {
            s.draw(self.dc, R(0, 0, self.w, self.h));
        }
        album.kept
    }
    pub(super) unsafe fn tour(&mut self, t: &Tour, a: &App) {
        self.hits.clear();
        let lang = a.cfg.lang;
        let v = self.layer(DIALOG, true);
        if !self.stage.album.kept {
            self.shade((190. * v) as u8);
            if v >= 1. && self.stage.motion.pulse((Part::Tour, 0)).is_some() {
                self.stage.album.home = grab(self.dc, R(0, 0, self.w, self.h));
            }
        }
        let (w, h) = ((self.w as f64 / self.scale) as i32, (self.h as f64 / self.scale) as i32);
        let (x, y) = ((w - CARD.0) / 2, (h - CARD.1) / 2);
        let all = self.r(x, y, CARD.0, CARD.1);
        let under = if v < 1. { grab(self.dc, all) } else { None };
        self.glass_at(all, PANEL_RADIUS, Glass::Sheet, 1.);

        // Everything over the buttons turns like a page.
        let body = self.r(x + PAD, y + PAD, ART.0, CARD.1 - PAD * 2 - 58);
        self.tour_page(t, a, x + PAD, y + PAD);
        let turn = self.stage.motion.pulse((Part::Tour, 1)).map(|t| Curve::Out.at(t));
        if let (Some(k), Some(old)) = (turn, self.stage.album.old.take()) {
            if let Some(new) = grab(self.dc, body) {
                let side = if t.back { -1. } else { 1. };
                let far = if self.stage.motion.reduced { 0. } else { 14. * self.scale as f32 };
                // Cut at the edges of the picture, or it would leave the card.
                let saved = SaveDC(self.dc);
                IntersectClipRect(self.dc, body.0, body.1, body.0 + body.2, body.1 + body.3);
                let pose = Pose { scale: 1., origin: (0., 0.), shift: (side * far * (1. - k), 0.), alpha: k };
                compose(self.dc, body, &new, &old, pose, 0);
                RestoreDC(self.dc, saved);
            }
            self.stage.album.old = Some(old);
        }
        self.stage.album.shown = Some((t.page, body));

        let foot = y + CARD.1 - PAD - 44;
        let last = t.page + 1 == PAGES;
        let word = |i| tour_word(i, lang);
        // The same width on every page: the button stays under the mouse.
        let wide = self.width(word(12), BODY, true).max(self.width(word(13), BODY, true)) + 44;
        let right = x + CARD.0 - PAD;
        self.btn(TOUR_NEXT, right - wide, foot, wide, 44, word(if last { 13 } else { 12 }), Look::Primary);
        if t.page > 0 {
            let w = self.width(word(11), BODY, false) + 40;
            self.btn(TOUR_BACK, right - wide - 8 - w, foot, w, 44, word(11), Look::Normal);
        }
        if !last {
            let w = self.width(word(10), BODY, false) + 32;
            self.btn(TOUR_SKIP, x + PAD, foot, w, 44, word(10), Look::Quiet);
        }
        // Where we are: the mark of the current page is longer.
        let k = self.scale as f32;
        let mut at = self.u(x + (CARD.0 - (PAGES as i32 * 16 + 14)) / 2) as f32;
        let mid = self.u(foot + 22) as f32;
        for i in 0..PAGES {
            let on = self.slide(TOUR_OPEN + 1 + i, (i == t.page) as u8 as f32);
            let ink = mix(0xff00_0000 | CONTROL_HOVER, 0xff00_0000 | ACCENT, on);
            let w = lerp(8., 22., on) * k;
            self.blob((at, mid - 4. * k, w, 8. * k), 4. * k, ink);
            at += w + 8. * k;
        }
        self.raise(DIALOG, all, under, self.u(PANEL_RADIUS - 1), (0.5, 0.5), v);
    }
    /// Picture, title, text and shortcuts of a page.
    unsafe fn tour_page(&mut self, t: &Tour, a: &App, x: i32, y: i32) {
        let (lang, video) = (a.cfg.lang, &a.studio);
        let r = self.r(x, y, ART.0, ART.1);
        let story = match self.stage.motion.pulse((Part::Tour, 0)) {
            Some(t) if !self.stage.motion.reduced => t,
            _ => 1.,
        };
        if let Some(glass) = grab(self.dc, r) {
            if self.stage.album.scene.as_ref().is_none_or(|s| s.0 != (r.2, r.3)) {
                self.stage.album.scene = scene(r.2, r.3).map(|(light, dark)| ((r.2, r.3), light, dark));
            }
            // Out of the stage while the drawing needs the rest of it.
            if let Some(s) = self.stage.album.scene.take() {
                let saved = SaveDC(self.dc);
                IntersectClipRect(self.dc, r.0, r.1, r.0 + r.2, r.1 + r.3);
                match t.page {
                    0 => self.art_capture(r, &s.1, &s.2, story),
                    1 => self.art_edit(r, &s.1, story, a),
                    2 => self.art_record(r, &s.1, story, video),
                    3 => self.art_replay(r, &s.1, story, video),
                    _ => self.art_tray(r, &s.1, story, a),
                }
                RestoreDC(self.dc, saved);
                self.stage.album.scene = Some(s);
            }
            if let Some(art) = grab(self.dc, r) {
                let still = Pose { scale: 1., origin: (0., 0.), shift: (0., 0.), alpha: 1. };
                compose(self.dc, r, &art, &glass, still, self.u(ROW_RADIUS));
            }
        }
        let at = y + ART.1 + 16;
        let title = tour_word(t.page * 2, lang);
        self.stage.overflow |= self.width(title, 24, true) > ART.0 - 8;
        self.text(x + 4, at, ART.0 - 8, 32, title, 24, true, FG);
        let text = tour_word(t.page * 2 + 1, lang).replace("{}", &video.cfg.seconds.to_string());
        let tall = wrap_label(self.dc, self.r(x + 4, at + 38, ART.0 - 8, 50), &text, self.u(BODY), false, SOFT);
        self.stage.overflow |= tall > self.u(50);

        let key = |i: usize| video.hot.values[i].text();
        let on = |i: usize| video.hot.active(i);
        let line = match t.page {
            0 => vec![(combo(a.cfg.mods, a.cfg.key), a.cfg.s(4), a.hot != 0)],
            1 => vec![("Ctrl + C".into(), a.cfg.s(53), true), ("Ctrl + S".into(), a.cfg.s(23), true)],
            2 => vec![(key(0), video.s(0), on(0))],
            3 => vec![(key(1), video.s(2), on(1)), (key(2), video.s(4), on(2))],
            _ => vec![("F1".into(), tour_word(14, lang), true)],
        };
        let (mut left, end) = (x + 4, x + ART.0 - 4);
        for (keys, name, live) in line {
            for key in keys.split(" + ") {
                let w = (self.width(key, SMALL, false) + 16).max(30);
                let cap = self.r(left, at + 102, w, 28);
                self.panel(cap, KEY_RADIUS, 0x08080a);
                // Amber, as everywhere, when another program has the shortcut.
                label(self.dc, cap, key, self.u(SMALL), false, if live { FG } else { WARN }, true);
                left += w + 5;
            }
            let w = self.width(name, BODY, false);
            self.text(left + 5, at + 102, w.min(end - left - 5), 28, name, BODY, false, SOFT);
            left += w + 33;
        }
    }
    /// Pointer of the mouse with its tip at (x, y), in pixels.
    unsafe fn pointer(&self, x: f32, y: f32) {
        let k = 1.15 * self.scale as f32;
        let shape = [(0., 0.), (0., 17.), (4., 13.3), (6.8, 19.6), (9.6, 18.4), (6.9, 12.3), (12.4, 12.), (0., 0.)];
        glyph(self.dc, x, y, 24. * k, &[Shape::Line(&shape)], 0xff00_0000, 2.6 * k);
        glyph(self.dc, x, y, 24. * k, &[Shape::Fill(&shape)], FG, 1.);
    }
    /// The selection being dragged, as on the real screen.
    unsafe fn art_capture(&mut self, r: R, light: &Surface, dark: &Surface, t: f32) {
        dark.draw(self.dc, r);
        let e = part(t, 0.12, 0.9);
        let (w, h) = (r.2 as f32, r.3 as f32);
        let (x, y) = ((w * 0.36) as i32, (h * 0.24) as i32);
        let (sw, sh) = ((w * lerp(0.04, 0.45, e)) as i32, (h * lerp(0.05, 0.6, e)) as i32);
        BitBlt(self.dc, r.0 + x, r.1 + y, sw, sh, light.dc, x, y, SRCCOPY);
        let s = R(r.0 + x, r.1 + y, sw, sh);
        border(self.dc, s, FG);
        let thick = self.u(4).max(3);
        let edge = R(s.0 - thick, s.1 - thick, s.2 + thick * 2, s.3 + thick * 2);
        self.corners(edge, self.u(22).min(sw / 2).min(sh / 2).max(thick), thick, 0xff00_0000 | FG);
        let real = 1920. / w;
        let size = format!("{} × {}", (sw as f32 * real) as i32, (sh as f32 * real) as i32);
        let tag = R(s.0, s.1 - self.u(42), self.u(self.width(&size, SMALL, true) + 22), self.u(28));
        self.panel(tag, KEY_RADIUS, ACCENT);
        label(self.dc, tag, &size, self.u(SMALL), true, FG, true);
        self.pointer((s.0 + sw) as f32, (s.1 + sh) as f32);
    }
    /// A rectangle, an arrow and a note appear one after the other.
    unsafe fn art_edit(&mut self, r: R, light: &Surface, t: f32, a: &App) {
        light.draw(self.dc, r);
        let k = self.scale as f32;
        let at = |x: f32, y: f32| (r.0 as f32 + x * k, r.1 as f32 + y * k);
        let px = |s: &[Shape], ink, width: f32| glyph(self.dc, 0., 0., 24., s, ink, width * k);
        // Around the sun of the example.
        let (e, (x, y)) = (part(t, 0.05, 0.4), at(382., 88.));
        if e > 0. {
            let (w, h) = (112. * k * e, 100. * k * e);
            let line = [(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)];
            px(&[Shape::Line(&line)], WARN, 4.);
        }
        let e = part(t, 0.35, 0.7);
        if e > 0. {
            let (from, to) = (at(306., 38.), at(376., 88.));
            let tip = (lerp(from.0, to.0, e), lerp(from.1, to.1, e));
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let len = dx.hypot(dy);
            let (dx, dy, head) = (dx / len, dy / len, 19. * k * e);
            let base = (tip.0 - dx * head, tip.1 - dy * head);
            let half = head * 0.55;
            let wing = [tip, (base.0 - dy * half, base.1 + dx * half), (base.0 + dy * half, base.1 - dx * half)];
            px(&[Shape::Line(&[from, base]), Shape::Fill(&wing)], REC_INK, 6.);
        }
        let e = part(t, 0.6, 1.);
        let note = tour_word(15, a.cfg.lang);
        let w = self.width(note, 26, true);
        let p = at(296. - w as f32, 14.);
        let saved = SaveDC(self.dc);
        IntersectClipRect(self.dc, 0, 0, p.0 as i32 + (self.u(w + 4) as f32 * e) as i32, self.h);
        label(self.dc, R(p.0 as i32, p.1 as i32, self.u(w + 4), self.u(36)), note, self.u(26), true, FG, false);
        RestoreDC(self.dc, saved);
        // The tools, at the foot.
        let bar = R(r.0 + (r.2 - self.u(276)) / 2, r.1 + r.3 - self.u(58), self.u(276), self.u(46));
        self.glass_at(bar, ROW_RADIUS, Glass::Sheet, 1.);
        self.tools_strip(bar);
    }
    /// Red corners close in on the screen and the button of the app lights up.
    unsafe fn art_record(&mut self, r: R, light: &Surface, t: f32, v: &Studio) {
        light.draw(self.dc, r);
        let e = part(t, 0., 0.55);
        let gap = self.u(lerp(-8., 16., e).round() as i32);
        let all = R(r.0 + gap, r.1 + gap, r.2 - gap * 2, r.3 - gap * 2);
        self.corners(all, self.u(34), self.u(5), 0xff00_0000 | REC_INK);
        let name = v.s(1);
        let w = self.width(name, 17, true) + 160;
        let tile = R(r.0 + (r.2 - self.u(w)) / 2, r.1 + r.3 - self.u(92), self.u(w), self.u(60));
        self.glass_at(tile, ROW_RADIUS, Glass::Sheet, 1.);
        let lit = part(t, 0.35, 0.8);
        self.glass_at(tile, ROW_RADIUS, Glass::Fill(REC_INK), lit);
        let ink = mix(0xffff_ffff, 0xff00_0000 | INK, lit) & 0xff_ffff;
        let icon = R(tile.0 + self.u(14), tile.1, self.u(28), tile.3);
        self.icon_at(icon, Icon::Stop, 26., 0xff00_0000 | ink, 0.);
        let words = R(tile.0 + self.u(54), tile.1, tile.2 - self.u(54), tile.3);
        label(self.dc, words, name, self.u(17), true, ink, false);
        let time = R(tile.0, tile.1, tile.2 - self.u(20), tile.3);
        label_at(self.dc, time, "00:12", self.u(17), true, ink, DT_RIGHT);
    }
    /// Frames of a video; the latest ones are framed in amber.
    unsafe fn art_replay(&mut self, r: R, light: &Surface, t: f32, v: &Studio) {
        fill(self.dc, r, 0x08080a);
        let (fw, fh, gap) = (self.u(148), self.u(112), self.u(8));
        let left = r.0 + (r.2 - fw * 4 - gap * 3) / 2;
        let top = r.1 + self.u(106);
        for i in 0..4 {
            // The view moves a little from frame to frame.
            let (fx, fy) = (self.u(315 + i * 20), self.u(66));
            let x = left + i * (fw + gap);
            BitBlt(self.dc, x, top, fw, fh, light.dc, fx, fy, SRCCOPY);
        }
        let e = part(t, 0.1, 0.65);
        let old = R(left, top, fw, fh);
        round_argb(self.dc, old, 0, ((e * 190.) as u32) << 24, 0);
        let out = self.u(lerp(26., 10., e).round() as i32);
        let from = left + fw + gap;
        let all = R(from - out, top - out, fw * 3 + gap * 2 + out * 2, fh + out * 2);
        self.corners(all, self.u(30), self.u(4), 0xff00_0000 | WARN);
        let name = word(23, v.lang).replace("{}", &v.cfg.seconds.to_string());
        let w = self.width(&name, 17, true) + 62;
        let tag = R(from + (fw * 3 + gap * 2 - self.u(w)) / 2, r.1 + self.u(38), self.u(w), self.u(40));
        self.glass_at(tag, ROW_RADIUS, Glass::Fill(WARN), 1.);
        self.icon_at(R(tag.0 + self.u(14), tag.1, self.u(22), tag.3), Icon::Clip, 22., 0xff00_0000 | INK, 0.);
        let words = R(tag.0 + self.u(46), tag.1, tag.2 - self.u(46), tag.3);
        label(self.dc, words, &name, self.u(17), true, INK, false);
    }
    /// The corner of the desktop, with the real menu of the icon.
    unsafe fn art_tray(&mut self, r: R, light: &Surface, t: f32, a: &App) {
        light.draw(self.dc, r);
        let bar = self.u(44);
        let top = r.1 + r.3 - bar;
        fill(self.dc, R(r.0, top, r.2, bar), 0x101014);
        let right = r.0 + r.2;
        label(self.dc, R(right - self.u(78), top, self.u(66), bar), "20:45", self.u(BODY), false, FG, true);
        let icon = R(right - self.u(122), top + self.u(6), self.u(32), self.u(32));
        self.panel(icon, KEY_RADIUS, CONTROL_HOVER);
        let side = self.u(22);
        let (ix, iy) = (icon.0 + (icon.2 - side) / 2, icon.1 + (icon.3 - side) / 2);
        DrawIconEx(self.dc, ix, iy, app_icon(), side, side, 0, null_mut(), DI_NORMAL);
        let v = part(t, 0.2, 0.55);
        if v > 0. {
            if let Some(menu) = tray_picture(a, self.scale, lerp(0.9, 1., v), v) {
                let x = icon.0 + self.u(12) - menu.w + tray::room(self.scale);
                let y = top - self.u(4) - menu.h + tray::room(self.scale);
                let over = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
                GdiAlphaBlend(self.dc, x, y, menu.w, menu.h, menu.dc, 0, 0, menu.w, menu.h, over);
            }
        }
        self.pointer(icon.0 as f32 + icon.2 as f32 * 0.78, icon.1 as f32 + icon.3 as f32 * 0.68);
    }
}
/// The example landscape filling `w` by `h`, and the same dimmed.
unsafe fn scene(w: i32, h: i32) -> Option<(Surface, Surface)> {
    let image = sprite::Image::read(include_bytes!("../assets/scene.png"))?;
    let mut light = Surface::new(w, h)?;
    let k = (w as f32 / image.w as f32).max(h as f32 / image.h as f32);
    // Two pixels more hide the soft edge of the scaling.
    let (iw, ih) = (image.w as f32 * k + 4., image.h as f32 * k + 4.);
    image.draw_rotated(light.dc, w as f32 / 2., h as f32 / 2., iw, ih, 0.);
    light.pixels().iter_mut().for_each(|p| *p |= 0xff00_0000);
    let mut dark = light.crop(R(0, 0, w, h))?;
    dark.dim(130);
    Some((light, dark))
}
