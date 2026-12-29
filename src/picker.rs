//! Font chooser: a searchable list with every font drawn in itself.
use super::*;
use specimen::{specimen, Specimen};

const WIDTH: i32 = 360;
const ROW_H: i32 = 40;
/// Everything in the card but the list: search field above, styles below.
const CHROME: i32 = 125;
const LIST_TOP: i32 = 60;

pub struct Picker {
    pub anchor: R,
    pub query: String,
    pub all: Rc<Vec<String>>,
    /// Indices into `all` that match the search.
    pub view: Vec<usize>,
    /// First visible point of the list, in logical units.
    pub scroll: i32,
    /// The change was already added to the history.
    pub saved: bool,
    /// Text being typed, shown here while its field is hidden.
    pub text: Option<String>,
}
impl Picker {
    /// Card in pixels and number of visible rows.
    pub fn place(&self, size: P, scale: f64) -> (R, i32) {
        let u = |n: i32| (n as f64 * scale).round() as i32;
        let a = self.anchor;
        let above = a.1 - u(12);
        let below = size.1 - a.1 - a.3 - u(12);
        let room = (above.max(below) as f64 / scale) as i32;
        // On a short window the card may cover the button that opened it.
        let room = if room < CHROME + ROW_H * 4 { (size.1 as f64 / scale) as i32 - 16 } else { room };
        let rows = ((room - CHROME) / ROW_H).clamp(2, 7);
        let (w, h) = (u(WIDTH), u(CHROME + rows * ROW_H));
        let y = if above >= below { a.1 - u(6) - h } else { a.1 + a.3 + u(6) };
        let x = a.0.min(size.0 - w - u(8)).max(u(8));
        (R(x, y.min(size.1 - h - u(8)).max(u(8)), w, h), rows)
    }
    pub fn limit(&self, rows: i32) -> i32 {
        (self.view.len() as i32 - rows).max(0) * ROW_H
    }
    pub fn roll(&mut self, by: i32, rows: i32) {
        self.scroll = (self.scroll + by * ROW_H).clamp(0, self.limit(rows));
    }
    pub fn filter(&mut self) {
        let words = self.query.to_lowercase();
        let hit = |name: &str| words.split_whitespace().all(|w| name.to_lowercase().contains(w));
        self.view = (0..self.all.len()).filter(|i| hit(&self.all[*i])).collect();
        self.scroll = 0;
    }
    pub fn position(&self, family: &str) -> Option<usize> {
        self.view.iter().position(|i| self.all[*i] == family)
    }
    /// Brings row `at` into view, moving as little as possible.
    pub fn reveal(&mut self, at: usize, rows: i32) {
        let top = at as i32 * ROW_H;
        self.scroll = self.scroll.clamp((top - (rows - 1) * ROW_H).max(0), top);
    }
    pub fn center(&mut self, at: usize, rows: i32) {
        self.scroll = (at as i32 * ROW_H - rows / 2 * ROW_H).clamp(0, self.limit(rows));
    }
    /// Scrolls so that the bar is under the mouse.
    pub fn drag(&mut self, y: i32, size: P, scale: f64) {
        let (card, rows) = self.place(size, scale);
        let span = (rows * ROW_H) as f64;
        let thumb = (span * rows as f64 / self.view.len().max(1) as f64).max(28.);
        let at = (y - card.1) as f64 / scale - LIST_TOP as f64 - thumb / 2.;
        let k = (at / (span - thumb).max(1.)).clamp(0., 1.);
        self.scroll = (k * self.limit(rows) as f64).round() as i32;
    }
}
impl Ui {
    /// Button with the name of the current font, drawn in it.
    pub(super) unsafe fn font_select(&mut self, x: i32, y: i32, w: i32, h: i32, name: &str) {
        self.surface_btn(35, self.r(x, y, w, h), Look::Normal);
        let r = self.r(x + 14, y, w - 46, h);
        self.specimen(35, r, r, name, FG, self.face);
        self.chevron(35, self.r(x + w - 32, y, 20, h), 14);
        self.settle();
    }
    /// Name of a font drawn in it. Until it is loaded, and if it has only
    /// symbols, the interface font takes its place.
    unsafe fn specimen(&mut self, id: usize, r: R, clip: R, name: &str, ink: u32, back: u32) {
        let size = self.u(17);
        let face = specimen(self.hwnd, name, size);
        let ready = matches!(face, Specimen::Ready(_)) as u8 as f32;
        let t = self.stage.motion.to((Part::Face, id), ready, 160., Curve::Ease);
        let t = if ready > 0. { t } else { 0. };
        if t < 1. {
            label(self.dc, r, name, self.u(BODY), false, mix(ink, back, t), false);
        }
        if let Specimen::Ready(mask) = face {
            mask.paint(&mut self.buf, r, clip, size, ink, t);
        }
    }
    pub(super) unsafe fn picker(&mut self, p: &Picker, font: &LOGFONTW, lang: usize) {
        let dc = self.dc;
        let (card, rows) = p.place((self.w, self.h), self.scale);
        let v = self.layer(MENU, true);
        let all = R(card.0, card.1, card.2, card.3 + self.u(3));
        let under = if v < 1. { grab(dc, all) } else { None };
        let up = card.1 < p.anchor.1;
        let middle = (p.anchor.0 + p.anchor.2 / 2 - card.0) as f32 / card.2 as f32;
        let origin = (middle.clamp(0., 1.), if up { 1. } else { 0. });
        round_argb(dc, R(card.0, card.1 + self.u(3), card.2, card.3), self.u(PANEL_RADIUS), 0x5000_0000, 0);
        round_argb(dc, card, self.u(PANEL_RADIUS), 0xff00_0000 | PANEL, EDGE);
        self.hits.clear();
        self.hits.push((FONT_CARD, card));
        let at = |ui: &Ui, x: i32, y: i32, w: i32, h: i32| {
            let r = ui.r(x, y, w, h);
            R(card.0 + r.0, card.1 + r.1, r.2, r.3)
        };

        // Search. Typing always goes here, so it needs no click.
        let field = at(self, 12, 12, WIDTH - 24, 40);
        round_argb(dc, field, self.u(RADIUS), 0xff00_0000 | WELL, EDGE);
        self.icon(at(self, 22, 12, 22, 40), Icon::Search, 17, MUTED);
        let count = p.view.len().to_string();
        let count_w = self.width(&count, SMALL, false) + 4;
        let count_r = at(self, WIDTH - 24 - count_w, 12, count_w, 40);
        label_at(dc, count_r, &count, self.u(SMALL), false, FAINT, DT_RIGHT);
        let room = WIDTH - 24 - count_w - 52 - 10;
        let typed_w = self.width(&p.query, BODY, false);
        let text = at(self, 52, 12, room, 40);
        let caret = 52 + if p.query.is_empty() { 0 } else { typed_w.min(room) + 1 };
        fill(dc, at(self, caret, 23, 2, 18), ACCENT_HOVER);
        if p.query.is_empty() {
            let hint = R(text.0 + self.u(6), text.1, text.2, text.3);
            label(dc, hint, TEXT[12][lang], self.u(BODY), false, MUTED, false);
        } else {
            // The end of a long search is the part being typed.
            let align = if typed_w > room { DT_RIGHT } else { 0 };
            let saved = SaveDC(dc);
            IntersectClipRect(dc, text.0, text.1, text.0 + text.2, text.1 + text.3);
            let wide = R(text.0 - self.u(2000), text.1, text.2 + self.u(2000), text.3);
            let r = if align == 0 { text } else { wide };
            label_at(dc, r, &p.query, self.u(BODY), false, FG, align);
            RestoreDC(dc, saved);
        }

        // List
        let list = at(self, 12, LIST_TOP, WIDTH - 24, rows * ROW_H);
        let bar = p.view.len() as i32 > rows;
        let row_w = WIDTH - 24 - if bar { 12 } else { 0 };
        let key = (Part::Place, FONT_CARD);
        let offset = self.stage.motion.to(key, p.scroll as f32, 200., Curve::Out);
        let family = from_buf(&font.lfFaceName);
        let chosen = p.position(&family);
        let saved = SaveDC(dc);
        IntersectClipRect(dc, list.0, list.1, list.0 + list.2, list.1 + list.3);
        if let Some(i) = chosen {
            // The pill travels to the chosen font.
            let key = (Part::Slide, FONT_CARD);
            let y = self.stage.motion.to(key, (i as i32 * ROW_H) as f32, 240., Curve::InOut);
            let k = self.scale as f32;
            let top = list.1 as f32 + (y - offset) * k;
            let pill = (list.0 as f32, top, row_w as f32 * k, ROW_H as f32 * k);
            glass(dc, pill, self.u(KEY_RADIUS) as f32, 0xff00_0000 | ACCENT);
        }
        let first = (offset / ROW_H as f32) as usize;
        for (i, &n) in p.view.iter().enumerate().skip(first).take(rows as usize + 1) {
            let y = LIST_TOP as f32 + (i as i32 * ROW_H) as f32 - offset;
            let top = card.1 + (y * self.scale as f32).round() as i32;
            let r = R(list.0, top, self.u(row_w), self.u(ROW_H));
            let id = FONT_ITEM + n;
            let (t, b) = (r.1.max(list.1), (r.1 + r.3).min(list.1 + list.3));
            if b <= t {
                continue;
            }
            let area = R(r.0, t, r.2, b - t);
            self.hits.push((id, area));
            let hover = area.inside(self.mouse);
            let on = chosen == Some(i);
            // A row cut by the edge of the list stays still when pressed.
            let whole = area == r;
            if whole {
                self.lift(id, r);
            }
            let alpha = if hover && !on { 0xff00_0000 } else { 0 };
            let back = self.stage.motion.color((Part::Fill, id), alpha | CONTROL, 80.);
            round_argb(dc, r, self.u(KEY_RADIUS), back, 0);
            let ink = self.ink(Part::Ink, id, if on || hover { FG } else { SOFT });
            let name = R(r.0 + self.u(12), r.1, r.2 - self.u(48), r.3);
            let back = if on { ACCENT } else if hover { CONTROL } else { PANEL };
            self.specimen(id, name, area, &p.all[n], ink, 0xff00_0000 | back);
            let shown = self.stage.motion.to((Part::Extra, id), on as u8 as f32, 200., Curve::Out);
            if shown > 0.02 {
                let mark = R(r.0 + r.2 - self.u(33), r.1, self.u(22), r.3);
                let c = (shown * 255.) as u32;
                self.check(mark, shown, c << 24 | FG);
            }
            if whole {
                self.settle();
            }
        }
        RestoreDC(dc, saved);
        if p.view.is_empty() {
            label(dc, list, TEXT[13][lang], self.u(BODY), false, MUTED, true);
        }
        if bar {
            let grip = at(self, WIDTH - 26, LIST_TOP, 24, rows * ROW_H);
            self.hits.push((FONT_BAR, grip));
            let span = (rows * ROW_H) as f32;
            let size = (span * rows as f32 / p.view.len() as f32).max(28.);
            let y = (span - size) * offset / p.limit(rows).max(1) as f32;
            let on = grip.inside(self.mouse) || self.held == FONT_BAR;
            let ink = self.ink(Part::Fill, FONT_BAR, if on { MUTED } else { FAINT });
            let k = self.scale as f32;
            let x = card.0 as f32 + (WIDTH - 17) as f32 * k;
            let r = (x, list.1 as f32 + y * k, 5. * k, size * k);
            self.blob(r, 2.5 * k, ink);
        }

        // Styles and size
        let y = LIST_TOP + rows * ROW_H + 8;
        fill(dc, R(card.0 + self.u(12), card.1 + self.u(y), card.2 - self.u(24), 1), LINE);
        let on = [
            font.lfWeight >= 600,
            font.lfItalic != 0,
            font.lfUnderline != 0,
            font.lfStrikeOut != 0,
        ];
        for (i, name) in ["B", "I", "U", "S"].into_iter().enumerate() {
            let r = at(self, 12 + i as i32 * 44, y + 9, 40, CTL);
            let id = FONT_STYLE + i;
            let ink = self.surface_btn(id, r, if on[i] { Look::On } else { Look::Normal });
            let (weight, k) = (if i == 0 { 800 } else { 600 }, |n| (i == n) as u32);
            let face = ["Montserrat SemiBold", "Montserrat ExtraBold"][(i == 0) as usize];
            let f = CreateFontW(
                -self.u(17), 0, 0, 0, weight, k(1), k(2), k(3), 1, 0, 0, 5, 0, wide(face).as_ptr(),
            );
            sample(dc, r, name, f, ink, DT_SINGLELINE | DT_VCENTER | DT_CENTER);
            DeleteObject(f);
            self.settle();
        }
        let px = format!("{} px", font.lfHeight.abs());
        let r = at(self, WIDTH - 12 - 140, y + 9, 140, CTL);
        let k = self.scale;
        let (x, y) = ((r.0 as f64 / k).round() as i32, (r.1 as f64 / k).round() as i32);
        self.stepper([FONT_LESS, FONT_PX, FONT_MORE], x, y, 140, &px, false, FG);
        self.raise(MENU, all, under, 0, origin, v);
    }
}

impl App {
    fn picker_rows(&self) -> i32 {
        self.picker.as_ref().map_or(1, |p| p.place(self.size, self.scale).1)
    }
    pub unsafe fn open_picker(&mut self) {
        let Some(d) = self.doc.as_ref() else { return };
        if self.fonts.is_empty() {
            self.fonts = Rc::new(families());
        }
        let family = from_buf(&d.font.lfFaceName);
        let anchor = self.hits.iter().rev().find(|h| h.0 == 35);
        let anchor = anchor.map_or(R(self.size.0 / 2, self.size.1 / 2, 1, 1), |h| h.1);
        let text = (!self.input.is_null()).then(|| {
            // Its window would stay above the card.
            let mut text = vec![0; GetWindowTextLengthW(self.input) as usize + 1];
            GetWindowTextW(self.input, text.as_mut_ptr(), text.len() as i32);
            from_buf(&text)
        });
        let mut p = Picker {
            anchor,
            query: String::new(),
            all: self.fonts.clone(),
            view: vec![],
            scroll: 0,
            saved: false,
            text,
        };
        p.filter();
        let rows = p.place(self.size, self.scale).1;
        if let Some(i) = p.position(&family) {
            p.center(i, rows);
        }
        self.popup = None;
        self.picker = Some(p);
        // It opens already at the current font.
        self.stage.motion.forget(|k| k.1 == FONT_CARD || k.1 >= FONT_ITEM);
        if !self.input.is_null() {
            ShowWindow(self.input, SW_HIDE);
            SetFocus(self.hwnd);
        }
        self.redraw();
    }
    pub unsafe fn close_picker(&mut self) {
        if self.picker.take().is_none() {
            return;
        }
        if !self.input.is_null() {
            ShowWindow(self.input, SW_SHOW);
            SetFocus(self.input);
        }
        self.redraw();
    }
    /// Changes the font of new text, and of the selected one if there is any.
    unsafe fn restyle(&mut self, change: impl FnOnce(&mut LOGFONTW)) {
        let Some(d) = self.doc.as_mut() else { return };
        change(&mut d.font);
        if !self.input.is_null() {
            self.dress_input();
        } else if let Some(i) = d.selected.filter(|i| d.layers[*i].tool == Tool::Text) {
            // One visit to the chooser is one step back.
            if !self.picker.as_mut().is_some_and(|p| std::mem::replace(&mut p.saved, true)) {
                d.checkpoint();
            }
            Rc::make_mut(&mut d.layers[i]).font = d.font;
            d.render();
        }
        self.redraw();
    }
    unsafe fn pick(&mut self, n: usize) {
        let Some(name) = self.picker.as_ref().and_then(|p| p.all.get(n)).cloned() else {
            return;
        };
        self.restyle(|f| {
            let name = wide(&name);
            let n = name.len().min(31);
            f.lfFaceName = [0; 32];
            f.lfFaceName[..n].copy_from_slice(&name[..n]);
            f.lfCharSet = 1; // whatever the font has
        });
    }
    pub unsafe fn resize_font(&mut self, px: i32) {
        self.restyle(|f| f.lfHeight = -px.clamp(6, 600));
    }
    pub unsafe fn step_font(&mut self, up: bool) {
        let Some(d) = self.doc.as_ref() else { return };
        let now = d.font.lfHeight.abs();
        let next = if up {
            FONT_SIZES.into_iter().find(|n| *n > now)
        } else {
            FONT_SIZES.into_iter().rev().find(|n| *n < now)
        };
        if let Some(px) = next {
            self.resize_font(px);
        }
    }
    /// Runs a control of the chooser. False if `id` is not one.
    pub unsafe fn picker_action(&mut self, id: usize) -> bool {
        match id {
            FONT_LESS | FONT_MORE => self.step_font(id == FONT_MORE),
            FONT_CARD | FONT_BAR => {}
            _ if (FONT_STYLE..FONT_STYLE + 4).contains(&id) => self.restyle(|f| match id - FONT_STYLE {
                0 => f.lfWeight = if f.lfWeight >= 600 { 400 } else { 700 },
                1 => f.lfItalic ^= 1,
                2 => f.lfUnderline ^= 1,
                _ => f.lfStrikeOut ^= 1,
            }),
            _ if id >= FONT_ITEM => self.pick(id - FONT_ITEM),
            _ => return false,
        }
        true
    }
    pub unsafe fn picker_key(&mut self, key: usize) {
        let rows = self.picker_rows();
        let family = self.doc.as_ref().map(|d| from_buf(&d.font.lfFaceName)).unwrap_or_default();
        let Some(p) = self.picker.as_mut() else { return };
        let step = match key {
            13 | 27 => return self.close_picker(),
            33 => -rows,
            34 => rows,
            38 => -1,
            40 => 1,
            _ => return,
        };
        if p.view.is_empty() {
            return;
        }
        let last = p.view.len() as i32 - 1;
        // From outside the results, any arrow lands on the first one.
        let to = p.position(&family).map_or(0, |i| (i as i32 + step).clamp(0, last)) as usize;
        p.reveal(to, rows);
        let n = p.view[to];
        self.pick(n);
    }
    pub unsafe fn picker_type(&mut self, code: usize) {
        let Some(p) = self.picker.as_mut() else { return };
        match char::from_u32(code as u32) {
            Some('\u{8}') => {
                p.query.pop();
            }
            Some(c) if !c.is_control() && p.query.chars().count() < 60 => p.query.push(c),
            _ => return,
        }
        p.filter();
        self.stage.motion.forget(|k| k.1 == FONT_CARD);
        self.redraw();
    }
    pub unsafe fn picker_wheel(&mut self, up: bool) {
        let rows = self.picker_rows();
        if let Some(p) = self.picker.as_mut() {
            p.roll(if up { -2 } else { 2 }, rows);
        }
        self.redraw();
    }
    pub unsafe fn picker_drag(&mut self, y: i32) {
        let (size, scale) = (self.size, self.scale);
        if let Some(p) = self.picker.as_mut() {
            p.drag(y, size, scale);
        }
        self.redraw();
    }
    /// Writes in the text field with the chosen font.
    pub unsafe fn dress_input(&mut self) {
        let Some(d) = self.doc.as_ref() else { return };
        let mut f = d.font;
        f.lfHeight = -self.unit(20);
        // Grey smoothing, like the rest of the interface.
        f.lfQuality = 4;
        let old = std::mem::replace(&mut self.input_font, CreateFontIndirectW(&f));
        SendMessageW(self.input, WM_SETFONT, self.input_font as usize, 1);
        if !old.is_null() {
            DeleteObject(old);
        }
    }
}
/// Names of the installed fonts, in order.
unsafe fn families() -> Vec<String> {
    unsafe extern "system" fn add(f: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, l: isize) -> i32 {
        let name = from_buf(&(*f).lfFaceName);
        // "@" marks fonts for vertical writing.
        if !name.is_empty() && !name.starts_with('@') {
            (*(l as *mut Vec<String>)).push(name);
        }
        1
    }
    let mut out: Vec<String> = vec![];
    let dc = CreateCompatibleDC(null_mut());
    let mut any: LOGFONTW = zeroed();
    any.lfCharSet = 1; // every character set
    EnumFontFamiliesExW(dc, &any, Some(add), &mut out as *mut _ as isize, 0);
    DeleteDC(dc);
    out.sort_by_cached_key(|s| s.to_lowercase());
    out.dedup();
    out
}
