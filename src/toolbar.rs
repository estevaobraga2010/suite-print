//! The header and the dock of the editor. Both are laid out from the measured
//! width of their words, so nothing is cut in any language or window size.
use super::*;

/// Styles of the brush, arrow and rectangle, one id each; and the eraser modes.
pub const STYLES: usize = 950;
pub const MODES: usize = 954;
/// Height of the row of options and of the one of tools, and the space between.
const FOOT_H: i32 = 40;
const TALL: i32 = 52;
const ROWS: i32 = 8;
const ART: i32 = 23;
const NAME: i32 = 14;
/// Width of an output button around its name: paddings, icon and gap.
const OUT_PAD: i32 = 68;
const OUT: i32 = 17;

/// Where the parts of the editor are, in logical units.
#[derive(Clone, Copy, Debug)]
pub struct Bench {
    pub pad: i32,
    /// Top of the header, which is 46 high.
    pub head: i32,
    pub area: R,
    pub dock: R,
    inset: i32,
}
pub fn bench(w: i32, h: i32) -> Bench {
    let small = w < 1000 || h < 640;
    let (pad, head, inset) = if small { (12, 10, 12) } else { (28, 18, 22) };
    let (top, tall) = (head + 56, inset * 2 + FOOT_H + ROWS + TALL);
    let dock = R(pad, h - pad - tall, w - pad * 2, tall);
    Bench { pad, head, area: R(pad, top, w - pad * 2, dock.1 - 10 - top), dock, inset }
}

/// Drawings of the editor, apart from the icons shared with the other screens.
#[derive(Clone, Copy)]
enum Art {
    Pen,
    Arrow,
    Rect,
    Eraser,
    Text,
    Image,
    Undo,
    Redo,
    Copy,
    Save,
    Expand,
    Shrink,
}
/// A line through `corners`, each rounded by its own radius.
fn round_path(corners: &[(f32, f32, f32)], closed: bool) -> Vec<(f32, f32)> {
    let n = corners.len();
    let mut out = vec![];
    for i in 0..n {
        let (x, y, r) = corners[i];
        if !closed && (i == 0 || i == n - 1) {
            out.push((x, y));
            continue;
        }
        // Points on both edges at the radius, never past their middle.
        let toward = |(px, py, _): (f32, f32, f32)| {
            let len = (px - x).hypot(py - y);
            let d = r.min(len / 2.) / len.max(0.001);
            (x + (px - x) * d, y + (py - y) * d)
        };
        let (a, b) = (toward(corners[(i + n - 1) % n]), toward(corners[(i + 1) % n]));
        for step in 0..=6 {
            let t = step as f32 / 6.;
            let (u, v, w) = ((1. - t) * (1. - t), 2. * t * (1. - t), t * t);
            out.push((a.0 * u + x * v + b.0 * w, a.1 * u + y * v + b.1 * w));
        }
    }
    if closed {
        out.push(out[0]);
    }
    out
}
/// Draws `art` in the middle of `r`, `size` device pixels wide.
unsafe fn draw_art(dc: HDC, r: R, art: Art, size: f32, ink: u32, stroke: f32) {
    use Shape::*;
    let x = r.0 as f32 + (r.2 as f32 - size) / 2.;
    let y = r.1 as f32 + (r.3 as f32 - size) / 2.;
    let draw = |s: &[Shape]| glyph(dc, x, y, size, s, ink, stroke);
    let square = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        round_path(&[(x0, y0, r), (x1, y0, r), (x1, y1, r), (x0, y1, r)], true)
    };
    match art {
        Art::Pen => {
            let body = round_path(
                &[(4.8, 15., 0.4), (16.95, 2.85, 2.6), (21.15, 7.05, 2.6), (9., 19.2, 0.6), (3.7, 20.3, 1.)],
                true,
            );
            draw(&[
                Line(&body),
                Line(&[(13.2, 6.6), (17.4, 10.8)]),
                Fill(&[(3.9, 20.1), (4.5, 17.2), (6.8, 19.5)]),
            ]);
        }
        Art::Arrow => draw(&[
            Line(&[(5., 19.), (18.2, 5.8)]),
            Line(&[(9., 4.8), (19.2, 4.8), (19.2, 15.)]),
        ]),
        Art::Rect => draw(&[Line(&square(3., 5., 21., 19., 3.))]),
        Art::Eraser => {
            // A soft fill on the half that rubs.
            let soft = [(9., 9.5), (15., 15.5), (10.7, 19.8), (8.9, 19.8), (3.8, 14.7)];
            glyph(dc, x, y, size, &[Fill(&soft)], 0x3c00_0000 | ink & 0xff_ffff, stroke);
            let body = round_path(
                &[(14.7, 3.8, 2.4), (21.7, 10.8, 2.4), (12.5, 20., 0.6), (8.9, 20., 0.8), (2.4, 13.5, 2.4)],
                true,
            );
            draw(&[
                Line(&body),
                Line(&[(8.8, 9.7), (14.8, 15.7)]),
                Line(&[(12.5, 20.), (21., 20.)]),
            ]);
        }
        Art::Text => {
            let top = round_path(&[(4.5, 8., 0.), (4.5, 4.6, 1.4), (19.5, 4.6, 1.4), (19.5, 8., 0.)], false);
            draw(&[
                Line(&top),
                Line(&[(12., 4.8), (12., 19.4)]),
                Line(&[(8.8, 19.5), (15.2, 19.5)]),
            ]);
        }
        Art::Image => draw(&[
            Line(&square(3., 4., 21., 20., 3.4)),
            Dot(8.7, 9.2, 2.),
            Line(&[(4.2, 17.8), (9.3, 13.4), (12.7, 16.2), (16.8, 11.8), (20.8, 16.)]),
        ]),
        Art::Undo | Art::Redo => {
            let m = |v: f32| if matches!(art, Art::Redo) { 24. - v } else { v };
            let head = [(m(8.5), 4.5), (m(4.), 9.), (m(8.5), 13.5)];
            let mut tail = vec![(m(4.5), 9.), (m(15.), 9.)];
            for i in 1..=12 {
                let a = (-90.0 + i as f32 * 15.0).to_radians();
                tail.push((m(15. + 4.75 * a.cos()), 13.75 + 4.75 * a.sin()));
            }
            tail.push((m(9.5), 18.5));
            draw(&[Line(&head), Line(&tail)]);
        }
        Art::Copy => {
            let back = round_path(
                &[(15.5, 5.8, 0.), (15.5, 3.5, 2.), (3.5, 3.5, 2.), (3.5, 15.5, 2.), (5.8, 15.5, 0.)],
                false,
            );
            draw(&[Line(&square(8.5, 8.5, 20.5, 20.5, 2.6)), Line(&back)]);
        }
        Art::Save => {
            let tray = round_path(&[(4., 16., 0.), (4., 20.5, 2.2), (20., 20.5, 2.2), (20., 16., 0.)], false);
            draw(&[
                Line(&[(12., 3.5), (12., 14.5)]),
                Line(&[(7.5, 10.5), (12., 15.), (16.5, 10.5)]),
                Line(&tray),
            ]);
        }
        Art::Expand => draw(&[
            Line(&[(14.5, 4.), (20., 4.), (20., 9.5)]),
            Line(&[(20., 4.), (14., 10.)]),
            Line(&[(4., 14.5), (4., 20.), (9.5, 20.)]),
            Line(&[(4., 20.), (10., 14.)]),
        ]),
        Art::Shrink => draw(&[
            Line(&[(14., 4.5), (14., 10.), (19.5, 10.)]),
            Line(&[(14., 10.), (20., 4.)]),
            Line(&[(4.5, 14.), (10., 14.), (10., 19.5)]),
            Line(&[(10., 14.), (4., 20.)]),
        ]),
    }
}

/// Measured words of the row of tools.
pub struct Words {
    pub tools: [i32; 6],
    pub history: [i32; 2],
    pub copy: i32,
    pub save: i32,
}
/// Place of a button of that row: left, width and whether it shows its name.
#[derive(Clone, Copy, Default, Debug)]
pub struct Slot {
    pub x: i32,
    pub w: i32,
    pub named: bool,
}
pub struct Plan {
    /// 0 has every name. Each level above gives up a little more.
    pub level: u8,
    pub tools: [Slot; 6],
    pub history: [Slot; 2],
    pub copy: Slot,
    pub save: Slot,
}
/// The row of tools, `width` wide, with tool `active`. While every tool can be
/// named, choosing one never changes what the others show; only the name of
/// the active tool depends on whether that very name fits.
pub fn plan(width: i32, words: &Words, active: Option<usize>) -> Plan {
    let longest = (0..6).max_by_key(|&i| words.tools[i]);
    for level in 0..6 {
        let tool = if level < 4 { longest } else { active };
        if arrange(level, width, words, tool).1 <= width {
            return arrange(level, width, words, active).0;
        }
    }
    arrange(6, width, words, active).0
}
/// The row at a level, and the width it needs.
fn arrange(level: u8, width: i32, words: &Words, active: Option<usize>) -> (Plan, i32) {
    // 1: history loses its names. 2: Copy becomes an icon. 3: closer together.
    // 4: only the active tool is named. 5: icons only. 6: Save becomes an icon.
    let tight = level >= 3;
    let (gap, around) = if tight { (2, 6) } else { (4, 10) };
    let named = |w: i32| (w + if tight { 12 } else { 18 }).max(if tight { 56 } else { 70 });
    let wide = |i: usize| {
        if level < 4 || level == 4 && active == Some(i) { named(words.tools[i]) } else if tight { 46 } else { 56 }
    };
    let old = |i: usize| if level < 1 { named(words.history[i]) } else if tight { 40 } else { 44 };
    let out = |name: bool, w: i32| Slot { x: 0, w: if name { w + OUT_PAD } else { TALL }, named: name };
    let (mut copy, mut save) = (out(level < 2, words.copy), out(level < 6, words.save));
    // At least this much between the history and the output.
    let need = (0..6).map(wide).sum::<i32>() + (0..2).map(old).sum::<i32>() + gap * 6 + around + 12 + copy.w + 10 + save.w;
    // The tools share some of the room that is left.
    let more = if level < 4 { ((width - need) / 8).clamp(0, 24) } else { 0 };
    let mut x = 0;
    let tools = std::array::from_fn(|i| {
        let t = Slot { x, w: wide(i) + more, named: level < 4 || level == 4 && active == Some(i) };
        x += t.w + gap;
        t
    });
    x += around;
    let history = std::array::from_fn(|i| {
        let h = Slot { x, w: old(i) + more, named: level < 1 };
        x += h.w + gap;
        h
    });
    save.x = width - save.w;
    copy.x = save.x - 10 - copy.w;
    (Plan { level, tools, history, copy, save }, need)
}

/// Widths of the controls of the row of options.
#[derive(Clone, Copy)]
struct Foot {
    /// Every style in sight, instead of a menu.
    open: bool,
    /// Swatches in two rows of three.
    stacked: bool,
    smoothing_named: bool,
    slider: i32,
    font: i32,
    button: i32,
    zoom: i32,
}
impl Foot {
    /// `step` 0 is the roomy row; each step above saves some width.
    fn at(step: u8) -> Self {
        Self {
            open: step < 2,
            slider: match step {
                0 => 220,
                1 => 180,
                2..=5 => 140,
                _ => 120,
            },
            smoothing_named: matches!(step, 0 | 2),
            font: match step {
                0 | 1 => 196,
                2 | 3 => 176,
                4 | 5 => 142,
                _ => 134,
            },
            zoom: match step {
                0..=3 => 128,
                4 | 5 => 120,
                _ => 112,
            },
            stacked: step >= 4,
            button: if step < 6 { 40 } else { 36 },
        }
    }
    fn colors(&self) -> i32 {
        if self.stacked { 66 } else { 228 }
    }
}

impl Ui {
    /// The way back, what this is, a word of help and the buttons of the window.
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn head(&mut self, a: &App, d: &Doc, b: &Bench, w: i32, hint: &str, ink: u32, tips: &mut Vec<(usize, String)>) {
        self.window_buttons(w, b.head, b.pad, a.full.is_some() || IsZoomed(a.hwnd) != 0);
        let back = self.r(b.pad, b.head, 46, 46);
        let tone = self.surface_btn(BACK, back, Look::Normal);
        let arrow = [Shape::Line(&[(19., 12.), (5., 12.)]), Shape::Line(&[(11., 6.), (5., 12.), (11., 18.)])];
        let px = 23. * self.scale as f32;
        let at = |from: i32, room: i32| from as f32 + (room as f32 - px) / 2.;
        glyph(self.dc, at(back.0, back.2), at(back.1, back.3), px, &arrow, tone, 2.2 * self.scale as f32);
        self.settle();
        tips.push((BACK, "Esc".into()));
        let (left, end) = (b.pad + 60, w - b.pad - 134);
        let title = a.cfg.s(18);
        let size = format!("{} × {}", d.base.w, d.base.h);
        let (title_w, size_w) = (self.width(title, 21, true), self.width(&size, 16, false));
        // The help matters more than the title when both do not fit.
        let whole = title_w + 14 + size_w + 24;
        let taken = [whole, title_w + 24, 0].into_iter().find(|n| hint.is_empty() || self.lines(hint, end - left - n).is_some());
        let taken = taken.unwrap_or(0).min(if whole > end - left { title_w + 24 } else { whole });
        if taken > 0 {
            self.text(left, b.head, title_w + 4, 46, title, 21, true, FG);
        }
        if taken == whole {
            self.text(left + title_w + 14, b.head + 1, size_w + 4, 46, &size, 16, false, SOFT);
        }
        let (from, room) = (left + taken, end - left - taken);
        let (size, parts) = self.lines(hint, room).unwrap_or((12, vec![hint]));
        let tall = size + 5;
        let top = b.head + 23 - tall * parts.len() as i32 / 2;
        for (i, part) in parts.into_iter().enumerate() {
            let r = self.r(from, top + i as i32 * tall, room, tall);
            label_at(self.dc, r, part, self.u(size), false, ink, DT_RIGHT);
        }
    }
    /// How `s` fits in `room`: its size and one or two lines.
    unsafe fn lines<'a>(&self, s: &'a str, room: i32) -> Option<(i32, Vec<&'a str>)> {
        if let Some(size) = [15, 14].into_iter().find(|n| self.width(s, *n, false) <= room) {
            return Some((size, vec![s]));
        }
        // Where to break: the point that leaves the longer half shortest.
        let cut = s
            .char_indices()
            .filter(|(i, c)| *i > 0 && (*c == ' ' || *c >= '\u{2e80}' && !"、。，．".contains(*c)))
            .map(|(i, _)| i)
            .min_by_key(|&i| self.width(s[..i].trim(), 13, false).max(self.width(s[i..].trim(), 13, false)))?;
        let parts = vec![s[..cut].trim(), s[cut..].trim()];
        let size = [14, 13, 12].into_iter().find(|n| parts.iter().all(|p| self.width(p, *n, false) <= room))?;
        Some((size, parts))
    }
    /// The tools and what to do with the picture, in `bar`.
    unsafe fn tools(&mut self, a: &App, d: &Doc, bar: R, tips: &mut Vec<(usize, String)>) {
        let s = |i| a.cfg.s(i);
        let l = |i: usize| TEXT[i][a.cfg.lang];
        let tools = [
            (20, l(43), Tool::Pen, Art::Pen, "  P"),
            (21, s(50), Tool::Arrow, Art::Arrow, "  A"),
            (22, s(51), Tool::Box, Art::Rect, "  R"),
            (ERASER, l(19), Tool::Eraser, Art::Eraser, "  E"),
            (24, s(20), Tool::Text, Art::Text, "  T"),
            (25, l(40), Tool::Image, Art::Image, ""),
        ];
        let history = [(28, s(55), Art::Undo, false, "Ctrl+Z"), (29, s(56), Art::Redo, true, "Ctrl+Y")];
        let words = Words {
            tools: std::array::from_fn(|i| self.width(tools[i].1, NAME, false)),
            history: std::array::from_fn(|i| self.width(history[i].1, NAME, false)),
            copy: self.width(s(53), OUT, true),
            save: self.width(s(23), OUT, true),
        };
        let active = tools.iter().position(|t| t.2 == d.tool);
        let plan = plan(bar.2, &words, active);
        // A new window size or language moves everything at once; only a change
        // of tool glides.
        // Naming the active tool or not still glides.
        let shape = (self.w, a.cfg.lang, plan.level.min(4));
        if self.stage.bar != shape {
            self.stage.bar = shape;
            self.stage.motion.forget(|k| k.0 == Part::Slide && (BAR..BAR + 32).contains(&k.1));
        }
        // Everything travels with the same curve, so nothing ever overlaps.
        let glide = |ui: &mut Ui, key: usize, x: i32, w: i32| {
            let m = &mut ui.stage.motion;
            let x = ui.scale as f32 * (bar.0 + x) as f32;
            let w = ui.scale as f32 * w as f32;
            let x = m.to((Part::Slide, BAR + key * 2), x.round(), 150., Curve::Glide);
            let w = m.to((Part::Slide, BAR + key * 2 + 1), w.round(), 150., Curve::Glide);
            (x, w)
        };
        let (top, tall) = (self.u(bar.1), self.u(TALL));
        if let Some(i) = active {
            // One pill slides from tool to tool, taking the width of each.
            let (x, w) = glide(self, 12, plan.tools[i].x, plan.tools[i].w);
            let pill = (x, top as f32, w, tall as f32);
            let radius = self.u(RADIUS) as f32;
            self.blob(pill, radius, 0xff00_0000 | ACCENT);
        }
        for (i, (id, name, tool, art, key)) in tools.into_iter().enumerate() {
            let slot = plan.tools[i];
            let (x, width) = glide(self, i, slot.x, slot.w);
            let r = R(x.round() as i32, top, width.round() as i32, tall);
            let on = tool == d.tool;
            self.bar_tool(id, r, art, name, slot.named, on, true);
            tips.push((id, format!("{name}{key}")));
        }
        for (i, (id, name, art, redo, key)) in history.into_iter().enumerate() {
            let slot = plan.history[i];
            let (x, width) = glide(self, 7 + i, slot.x, slot.w);
            let r = R(x.round() as i32, top, width.round() as i32, tall);
            self.bar_tool(id, r, art, name, slot.named, false, d.can(redo));
            tips.push((id, format!("{name}  {key}")));
        }
        for (id, name, art, slot, look, key) in [
            (27, s(23), Art::Save, plan.save, Look::Primary, "Ctrl+S"),
            (26, s(53), Art::Copy, plan.copy, Look::Normal, "Ctrl+C"),
        ] {
            let r = self.r(bar.0 + slot.x, bar.1, slot.w, TALL);
            let ink = self.surface_btn(id, r, look);
            if let Some(ink) = self.done_ink(id, r, ink) {
                let size = 22. * self.scale as f32;
                let stroke = (2.1 * self.scale).max(1.4) as f32;
                if slot.named {
                    let icon = R(r.0 + self.u(18), r.1, self.u(22), r.3);
                    draw_art(self.dc, icon, art, size, ink, stroke);
                    let from = self.u(50);
                    let words = R(r.0 + from, r.1, r.2 - from, r.3);
                    label(self.dc, words, name, self.u(OUT), true, ink, false);
                } else {
                    draw_art(self.dc, r, art, size, ink, stroke);
                }
            }
            self.settle();
            tips.push((id, format!("{name}  {key}")));
        }
    }
    /// A tool or history button: the icon, and its name under it if there is room.
    #[allow(clippy::too_many_arguments)]
    unsafe fn bar_tool(&mut self, id: usize, r: R, art: Art, name: &str, named: bool, on: bool, live: bool) {
        let ink = self.surface_btn(id, r, if on { Look::Bare } else { Look::Quiet });
        let ink = self.ink(Part::Extra, id, if live { ink } else { FAINT });
        let size = ART as f32 * self.scale as f32;
        let stroke = (2.1 * self.scale).max(1.5) as f32;
        if named {
            let icon = R(r.0, r.1 + self.u(5), r.2, self.u(ART));
            draw_art(self.dc, icon, art, size, ink, stroke);
            let words = R(r.0, r.1 + self.u(29), r.2, self.u(18));
            label(self.dc, words, name, self.u(NAME), false, ink, true);
        } else {
            draw_art(self.dc, r, art, size, ink, stroke);
        }
        self.settle();
    }
    /// The tools side by side, for the picture of the tutorial.
    pub(super) unsafe fn tools_strip(&self, r: R) {
        let arts = [Art::Pen, Art::Arrow, Art::Rect, Art::Eraser, Art::Text, Art::Image];
        let step = r.2 / arts.len() as i32;
        for (i, art) in arts.into_iter().enumerate() {
            let slot = R(r.0 + i as i32 * step, r.1, step, r.3);
            draw_art(self.dc, slot, art, 24. * self.scale as f32, FG, (2.2 * self.scale) as f32);
        }
    }
    /// The sheet with the options of the current tool over the tools. Returns
    /// the middle of the ball of the size slider, if it is there.
    pub(super) unsafe fn dock(&mut self, a: &App, d: &Doc, v: R, b: &Bench, image: bool, tips: &mut Vec<(usize, String)>) -> Option<f32> {
        let all = self.r(b.dock.0, b.dock.1, b.dock.2, b.dock.3);
        // It comes up when the editor opens.
        let t = self.stage.motion.pulse((Part::Open, 0)).map(|t| Curve::Out.at(((t - 0.15) / 0.85).max(0.)));
        let under = t.and_then(|_| grab(self.dc, all));
        self.glass_at(all, if b.inset > 12 { PLATE_RADIUS } else { CARD_RADIUS }, Glass::Sheet, 1.);
        let (x, y, w) = (b.dock.0 + b.inset, b.dock.1 + b.inset, b.dock.2 - b.inset * 2);
        self.tools(a, d, R(x, y + FOOT_H + ROWS, w, TALL), tips);
        let ball = self.options(a, d, v, (x, y, w), image, tips);
        if let (Some(t), Some(under)) = (t, under) {
            let rise = if self.stage.motion.reduced { 0. } else { self.u(36) as f32 };
            self.rise(all, &under, ((1. - t) * rise).round() as usize, t);
        }
        ball
    }
    /// Properties of the current tool, then zoom and full screen.
    unsafe fn options(&mut self, a: &App, d: &Doc, v: R, (start, y, w): (i32, i32, i32), image: bool, tips: &mut Vec<(usize, String)>) -> Option<f32> {
        let dc = self.dc;
        let s = |i| a.cfg.s(i);
        let l = |i: usize| TEXT[i][a.cfg.lang];
        let colored = !matches!(d.tool, Tool::Image | Tool::Eraser);
        let sized = d.tool.draws() || d.tool == Tool::Eraser;
        // Wide enough for the longest choice, so choosing moves nothing.
        let choices: Vec<&str> = match d.tool {
            Tool::Pen => (24..28).map(s).collect(),
            Tool::Arrow => (29..32).map(l).collect(),
            Tool::Box => (32..35).map(l).collect(),
            Tool::Eraser => vec![l(27), l(28)],
            _ => vec![],
        };
        let select_w = choices.iter().map(|t| self.width(t, BODY, false)).max().unwrap_or(0) + 50;
        let smoothing_w = (23..27).map(|i| self.width(l(i), BODY, false)).max().unwrap_or(0) + 62;
        let delete_w = self.width(l(18), BODY, true) + 62;
        let words: i32 = choices.iter().map(|t| self.width(t, 15, true) + 32).sum::<i32>() + 8;
        // Room taken by everything this tool may show, selected or not.
        let need = |f: &Foot| {
            let mut left = 0;
            if colored {
                left += f.colors() + 4 + 40 + 10;
            }
            if sized {
                left += if f.open { words } else { select_w } + 8 + f.slider + 8;
            }
            let one = f.button + 8;
            let two = f.button * 2 + 12;
            left += match d.tool {
                Tool::Pen => two.max(if f.smoothing_named { smoothing_w } else { 62 } + 8),
                Tool::Arrow | Tool::Box => two,
                Tool::Text => f.font + 8 + 156 + 8 + one,
                Tool::Image => delete_w + 8,
                _ => 0,
            };
            left + f.button + 6 + f.zoom
        };
        let step = (0..6).find(|&n| need(&Foot::at(n)) <= w).unwrap_or(6);
        let f = Foot::at(step);
        let spare = (w - need(&f)).max(0);
        let mut x = start;
        self.remove_btn((x, y), l(18), d.tool == Tool::Image, image && d.tool == Tool::Image, tips);
        if f.open && !choices.is_empty() {
            let (key, sel) = if d.tool == Tool::Eraser { (MODES, d.whole as usize) } else { (STYLES, d.style) };
            let ids: Vec<usize> = (0..choices.len()).map(|i| key + i).collect();
            // Another tool brings other words: they do not slide.
            let shape = (d.tool as u8, a.cfg.lang);
            if self.stage.styles != shape {
                self.stage.styles = shape;
                self.stage.motion.forget(|k| k.1 == key || k.1 / 10 == (key + 500) / 10 && k.0 != Part::Toast);
            }
            self.choice(key, &ids, R(x, y, words, FOOT_H), &choices, sel.min(choices.len() - 1), On::Dock);
            x += words + 8;
        } else if d.tool.draws() {
            let name = match d.tool {
                Tool::Pen => s(24 + d.style),
                Tool::Arrow => l(29 + d.style.min(2)),
                _ => l(32 + d.style.min(2)),
            };
            self.select_h(31, x + select_w, y, select_w, FOOT_H, name, FG);
            tips.push((31, l(38).into()));
            x += select_w + 8;
        } else if d.tool == Tool::Eraser {
            self.select_h(RUBBER, x + select_w, y, select_w, FOOT_H, l(27 + d.whole as usize), FG);
            x += select_w + 8;
        }
        let mut ball = None;
        if sized {
            // Longer where there is room.
            let wide = f.slider + spare.min(if step == 0 { 40 } else { (260 - f.slider).max(0) });
            ball = Some(self.size_bar(d, self.r(x, y, wide, FOOT_H)));
            tips.push((SIZE_BAR, s(17).into()));
            x += wide + 8;
            if d.tool == Tool::Pen && d.selected.is_none() {
                // Without room, the wave stands for the name, which the tooltip gives.
                let sw = if f.smoothing_named { smoothing_w } else { 62 };
                self.surface_btn(SMOOTHING, self.r(x, y, sw, FOOT_H), Look::Normal);
                self.icon(self.r(x + 9, y, 20, FOOT_H), Icon::Wave, 18, FG);
                if f.smoothing_named {
                    self.text(x + 35, y, sw - 58, FOOT_H, l(23 + d.smoothing), BODY, false, FG);
                }
                self.chevron(SMOOTHING, self.r(x + sw - 24, y + 11, 18, 18), 13);
                self.settle();
                tips.push((SMOOTHING, l(22).into()));
                x += sw + 8;
            }
        } else if d.tool == Tool::Text {
            let font_w = f.font + spare.min(28);
            self.font_select(x, y, font_w, FOOT_H, &from_buf(&d.font.lfFaceName));
            tips.push((35, s(40).into()));
            x += font_w + 8;
            let px = format!("{} px", d.font.lfHeight.abs());
            self.stepper_h([TEXT_LESS, TEXT_SIZE, TEXT_MORE], x, y, 156, FOOT_H, &px, true, FG);
            tips.push((TEXT_SIZE, l(14).into()));
            x += 164;
        }
        if colored {
            for (i, c) in SWATCHES.iter().enumerate() {
                // Cell, ring and swatch, in one row or two.
                let (cx, cy, cw, ch) = if f.stacked {
                    (x + (i as i32 % 3) * 22, y + (i as i32 / 3) * 20, 22, 20)
                } else {
                    (x + i as i32 * 38, y, 38, FOOT_H)
                };
                let (dot, out, band) = if f.stacked { (14., 10., 1.6) } else { (26., 18., 2.5) };
                let cell = self.r(cx, cy, cw, ch);
                self.hits.push((70 + i, cell));
                let on = d.ink == *c;
                self.lift(70 + i, cell);
                // The ring grows out of the colour it selects.
                let wide = on || cell.inside(self.mouse);
                let t = self.stage.motion.to((Part::Grow, 70 + i), wide as u8 as f32, 180., Curve::Out);
                let ring = self.ink(Part::Fill, 70 + i, if on { FG } else { FAINT });
                let k = self.scale as f32;
                let (mx, my) = ((cx as f32 + cw as f32 / 2.) * k, (cy as f32 + ch as f32 / 2.) * k);
                let disc = |ui: &Ui, r: f32, ink: u32| ui.blob((mx - r * k, my - r * k, r * 2. * k, r * 2. * k), r * k, ink);
                if t > 0.01 {
                    let r = lerp(out * 0.6, out, t);
                    disc(self, r, ring);
                    disc(self, r - band, 0xff00_0000 | PANEL);
                }
                let r = dot / 2. * lerp(1., 0.88, t);
                // A thin edge, or black would not be seen.
                disc(self, r, mix(0xff00_0000 | *c, 0xffff_ffff, 0.3));
                disc(self, r - 1.5, 0xff00_0000 | *c);
                self.settle();
            }
            x += f.colors() + 4;
            // Any other colour, shown here while it is the one in use.
            let r = self.r(x, y, 40, FOOT_H);
            self.surface_btn(30, r, Look::Normal);
            if SWATCHES.contains(&d.ink) {
                self.icon(r, Icon::Plus, 18, FG);
            } else {
                let k = self.scale as f32;
                let (mx, my) = (r.0 as f32 + r.2 as f32 / 2., r.1 as f32 + r.3 as f32 / 2.);
                for (n, ink) in [(13., FG), (10.5, CONTROL), (9., d.ink)] {
                    self.blob((mx - n * k, my - n * k, n * 2. * k, n * 2. * k), n * k, 0xff00_0000 | ink);
                }
            }
            self.settle();
            tips.push((30, l(11).into()));
            x += 50;
        }
        if d.selected.is_some() && d.tool != Tool::Image {
            self.icon_btn(REMOVE, x, y, f.button, FOOT_H, Icon::Trash, false, true);
            tips.push((REMOVE, format!("{}  Delete", l(20))));
            x += f.button + 8;
            if d.joined() {
                self.icon_btn(SPLIT, x - 4, y, f.button, FOOT_H, Icon::Split, false, true);
                tips.push((SPLIT, l(21).into()));
            }
        }
        let full_x = start + w - f.button;
        let zoom_x = full_x - 6 - f.zoom;
        let zoom = (v.2 as f64 * 100. / d.base.w as f64).round();
        self.stepper_h([36, 37, 38], zoom_x, y, f.zoom, FOOT_H, &format!("{zoom}%"), false, FG);
        tips.push((36, l(8).into()));
        tips.push((37, format!("{}  Ctrl+0", s(57))));
        tips.push((38, l(9).into()));
        let r = self.r(full_x, y, f.button, FOOT_H);
        let ink = self.surface_btn(FULL, r, Look::Normal);
        let art = if a.full.is_some() { Art::Shrink } else { Art::Expand };
        let stroke = (2.2 * self.scale).max(1.4) as f32;
        draw_art(dc, r, art, 20. * self.scale as f32, ink, stroke);
        self.settle();
        tips.push((FULL, format!("{}  F11", l(if a.full.is_some() { 42 } else { 41 }))));
        ball
    }
}
/// First motion key of the row of tools.
const BAR: usize = 200;

#[cfg(test)]
mod tests {
    use super::*;
    /// Every width keeps the buttons apart, inside the window and as wide as
    /// their names, giving names up in the agreed order.
    #[test]
    fn tools_fit() {
        // Short and long words.
        for words in [
            Words { tools: [30, 26, 58, 52, 34, 46], history: [52, 46], copy: 46, save: 80 },
            Words { tools: [60, 52, 100, 46, 38, 90], history: [64, 70], copy: 46, save: 106 },
        ] {
            let mut last = 0;
            for width in (620..=1920).rev() {
                for active in [None, Some(0), Some(2), Some(5)] {
                    let p = plan(width, &words, active);
                    let mut all: Vec<_> = p.tools.iter().chain(&p.history).map(|s| (s.x, s.w)).collect();
                    all.extend([(p.copy.x, p.copy.w), (p.save.x, p.save.w)]);
                    assert!(all.windows(2).all(|a| a[0].0 + a[0].1 < a[1].0), "{width} {}", p.level);
                    assert!(p.save.x + p.save.w <= width);
                    for (i, t) in p.tools.iter().enumerate() {
                        assert!(!t.named || t.w >= words.tools[i] + 12);
                    }
                    if active.is_none() {
                        assert!(p.level >= last);
                    }
                    // The labels never push anything out of the window.
                    assert!(p.tools[0].x >= 0 && p.copy.x > p.history[1].x);
                }
                last = plan(width, &words, None).level;
            }
            assert_eq!(plan(1920, &words, None).level, 0);
        }
    }
}
