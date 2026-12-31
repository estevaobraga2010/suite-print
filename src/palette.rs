//! Colour chooser of the editor: a board, a strip of hues, the code of the
//! colour and a few ready ones. What is chosen is used at once.
use super::*;

pub const PAL_CARD: usize = 800;
pub const PAL_BOARD: usize = 801;
pub const PAL_HUE: usize = 802;
pub const PAL_OK: usize = 803;
pub const PAL_READY: usize = 810;
const READY: [u32; 18] = [
    0xff2d46, 0xff6b2c, 0xffc21a, 0xc6e84a, 0x00e676, 0x00c2b2, 0x35b5ff, 0x2b65ff, 0x7a4dff,
    0xff5fa8, 0x8c1d2f, 0x7a4a22, 0x1c5b3a, 0x1c2f6b, 0xffffff, 0xb9b9c2, 0x5e5e68, 0x000000,
];
const PER_ROW: i32 = 9;
const W: i32 = 316;
const PAD: i32 = 14;
const BOARD_H: i32 = 168;
const HUE_Y: i32 = PAD + BOARD_H + 14;
const CODE_Y: i32 = HUE_Y + 18 + 14;
const READY_Y: i32 = CODE_Y + 40 + 14;
const H: i32 = READY_Y + 2 * 32 - 4 + PAD;
/// A picture that takes longer than this to redraw waits for the button to go up.
const LIVE_MS: f64 = 12.;

pub struct Palette {
    anchor: R,
    /// Hue in turns, saturation and value, from 0 to 1. Kept apart from the
    /// colour: black and grey have no hue of their own.
    hsv: [f32; 3],
    /// Code being typed, without "#".
    typed: Option<String>,
    /// The change was already added to the history.
    saved: bool,
    /// Milliseconds the last redraw of the document took.
    cost: f64,
}
pub fn to_rgb([h, s, v]: [f32; 3]) -> u32 {
    let part = |n: f32| {
        let k = (n + h * 6.) % 6.;
        let c = v - v * s * k.min(4. - k).clamp(0., 1.);
        (c * 255.).round() as u32
    };
    part(5.) << 16 | part(3.) << 8 | part(1.)
}
/// `old` gives the hue and saturation that `c` does not have.
pub fn to_hsv(c: u32, old: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = [16, 8, 0].map(|s| (c >> s & 255) as f32 / 255.);
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    let d = high - low;
    let h = if d <= 0. {
        old[0]
    } else if high == r {
        ((g - b) / d / 6.).rem_euclid(1.)
    } else if high == g {
        ((b - r) / d + 2.) / 6.
    } else {
        ((r - g) / d + 4.) / 6.
    };
    [h, if high > 0. { d / high } else { old[1] }, high]
}
impl Palette {
    fn new(anchor: R, ink: u32) -> Self {
        Self { anchor, hsv: to_hsv(ink, [0.6, 0., 0.]), typed: None, saved: false, cost: 0. }
    }
    /// Card in pixels.
    fn place(&self, size: P, scale: f64) -> R {
        let u = |n: i32| (n as f64 * scale).round() as i32;
        let a = self.anchor;
        let (w, h) = (u(W), u(H));
        let above = a.1 - u(12) >= size.1 - a.1 - a.3 - u(12);
        let y = if above { a.1 - u(6) - h } else { a.1 + a.3 + u(6) };
        let fit = |n: i32, room: i32, len: i32| n.min(room - len - u(8)).max(u(8));
        R(fit(a.0, size.0, w), fit(y, size.1, h), w, h)
    }
}
/// The board for one hue: white to the hue across, down to black.
unsafe fn board(hue: f32, w: i32, h: i32) -> Option<Surface> {
    let mut s = Surface::new(w, h)?;
    let pure = to_rgb([hue, 1., 1.]);
    let top: Vec<u32> =
        (0..w).map(|x| blend(0xff_ffff, pure, (x * 256 / (w - 1).max(1)) as u32)).collect();
    for (y, line) in s.pixels().chunks_exact_mut(w as usize).enumerate() {
        let k = (y as i32 * 256 / (h - 1).max(1)) as u32;
        for (p, c) in line.iter_mut().zip(&top) {
            *p = blend(*c, 0, k);
        }
    }
    Some(s)
}
impl Ui {
    /// Rounded picture at `r`.
    unsafe fn inlay(&self, r: R, s: &Surface, radius: i32) {
        if let Some(under) = grab(self.dc, r) {
            let pose = Pose { scale: 1., origin: (0., 0.), shift: (0., 0.), alpha: 1. };
            compose(self.dc, r, s, &under, pose, radius);
        }
    }
    /// Ring around the chosen colour, seen over any other.
    unsafe fn knob(&self, x: f32, y: f32, c: u32, held: f32) {
        let k = self.scale as f32;
        for (r, ink) in [(9.5 + held * 2., 0x9000_0000), (8.5 + held * 2., 0xffff_ffff), (6. + held * 2., 0xff00_0000 | c)] {
            let r = r * k;
            self.blob((x - r, y - r, r * 2., r * 2.), r, ink);
        }
    }
    pub(super) unsafe fn palette(&mut self, p: &Palette, ink: u32) {
        thread_local!(static KEPT: RefCell<Option<((u32, i32, i32), Surface)>> = const { RefCell::new(None) });
        let dc = self.dc;
        let card = p.place((self.w, self.h), self.scale);
        let v = self.layer(MENU, true);
        let all = R(card.0, card.1, card.2, card.3 + self.u(3));
        let under = if v < 1. { grab(dc, all) } else { None };
        let up = card.1 < p.anchor.1;
        let middle = (p.anchor.0 + p.anchor.2 / 2 - card.0) as f32 / card.2 as f32;
        let origin = (middle.clamp(0., 1.), if up { 1. } else { 0. });
        round_argb(dc, R(card.0, card.1 + self.u(3), card.2, card.3), self.u(CARD_RADIUS), 0x5000_0000, 0);
        round_argb(dc, card, self.u(CARD_RADIUS), 0xff00_0000 | PANEL, EDGE);
        self.hits.clear();
        self.hits.push((PAL_CARD, card));
        let at = |ui: &Ui, x: i32, y: i32, w: i32, h: i32| {
            let r = ui.r(x, y, w, h);
            R(card.0 + r.0, card.1 + r.1, r.2, r.3)
        };
        let inner = W - PAD * 2;

        let r = at(self, PAD, PAD, inner, BOARD_H);
        self.hits.push((PAL_BOARD, r));
        KEPT.with(|kept| {
            let mut kept = kept.borrow_mut();
            let key = (p.hsv[0].to_bits(), r.2, r.3);
            if kept.as_ref().is_none_or(|k| k.0 != key) {
                *kept = board(p.hsv[0], r.2, r.3).map(|s| (key, s));
            }
            if let Some((_, s)) = &*kept {
                self.inlay(r, s, self.u(KEY_RADIUS));
            }
        });
        let hold = |ui: &mut Ui, id: usize| {
            let on = (ui.held == id) as u8 as f32;
            ui.stage.motion.to((Part::Grow, id), on, 140., Curve::Out)
        };
        let t = hold(self, PAL_BOARD);
        let (x, y) = (r.0 as f32 + p.hsv[1] * r.2 as f32, r.1 as f32 + (1. - p.hsv[2]) * r.3 as f32);
        self.knob(x, y, ink, t);

        let r = at(self, PAD, HUE_Y, inner, 18);
        self.hits.push((PAL_HUE, r));
        if let Some(mut s) = Surface::new(r.2, r.3) {
            let row: Vec<u32> = (0..r.2).map(|x| to_rgb([x as f32 / r.2 as f32, 1., 1.])).collect();
            for line in s.pixels().chunks_exact_mut(r.2 as usize) {
                line.copy_from_slice(&row);
            }
            self.inlay(r, &s, self.u(KEY_RADIUS));
        }
        let t = hold(self, PAL_HUE);
        let x = r.0 as f32 + p.hsv[0] * r.2 as f32;
        self.knob(x, r.1 as f32 + r.3 as f32 / 2., to_rgb([p.hsv[0], 1., 1.]), t);

        // Typing always goes to the code, so it needs no click.
        round_argb(dc, at(self, PAD, CODE_Y, 40, 40), self.u(KEY_RADIUS), 0xff00_0000 | ink, 0x50ff_ffff);
        let ok = 76;
        let field_w = inner - 48 - ok - 8;
        let field = at(self, PAD + 48, CODE_Y, field_w, 40);
        let edge = if p.typed.is_some() { 0xff00_0000 | ACCENT } else { EDGE };
        let edge = self.stage.motion.color((Part::Face, PAL_CARD), edge, 120.);
        round_argb(dc, field, self.u(KEY_RADIUS), 0xff00_0000 | WELL, edge);
        let code = p.typed.clone().unwrap_or_else(|| format!("{ink:06X}"));
        let hash = self.width("#", BODY, true);
        label(dc, at(self, PAD + 60, CODE_Y, 20, 40), "#", self.u(BODY), true, MUTED, false);
        let from = PAD + 60 + hash + 3;
        label(dc, at(self, from, CODE_Y, field_w - 30, 40), &code, self.u(BODY), true, FG, false);
        if p.typed.is_some() {
            let x = from + if code.is_empty() { 0 } else { self.width(&code, BODY, true) + 2 };
            fill(dc, at(self, x, CODE_Y + 11, 2, 18), ACCENT_HOVER);
        }
        let r = at(self, W - PAD - ok, CODE_Y, ok, 40);
        let tone = self.surface_btn(PAL_OK, r, Look::Primary);
        label(dc, r, "OK", self.u(BODY), true, tone, true);
        self.settle();

        let step = inner as f32 / PER_ROW as f32;
        for (i, c) in READY.iter().enumerate() {
            let (col, row) = (i as i32 % PER_ROW, i as i32 / PER_ROW);
            let cell = at(self, PAD + (col as f32 * step) as i32, READY_Y + row * 32, step as i32, 28);
            let id = PAL_READY + i;
            self.hits.push((id, cell));
            self.lift(id, cell);
            let on = ink == *c;
            let wide = on || cell.inside(self.mouse);
            let t = self.stage.motion.to((Part::Grow, id), wide as u8 as f32, 160., Curve::Out);
            let k = self.scale as f32;
            let (mx, my) = (cell.0 as f32 + cell.2 as f32 / 2., cell.1 as f32 + cell.3 as f32 / 2.);
            let square = |h: f32| (mx - h * k, my - h * k, h * 2. * k, h * 2. * k);
            if t > 0.01 {
                let ring = self.ink(Part::Fill, id, if on { FG } else { FAINT });
                let half = lerp(9., 14., t);
                self.blob(square(half), half * 0.55 * k, ring);
                self.blob(square(half - 2.5), (half * 0.55 - 1.5) * k, 0xff00_0000 | PANEL);
            }
            self.blob(square(9.5), 5.5 * k, 0xff4a_332c);
            self.blob(square(8.8), 5. * k, 0xff00_0000 | *c);
            self.settle();
        }
        self.raise(MENU, all, under, 0, origin, v);
    }
}
impl App {
    pub unsafe fn open_palette(&mut self) {
        let Some(d) = self.doc.as_ref() else { return };
        let anchor = self.hits.iter().rev().find(|h| h.0 == 30);
        let anchor = anchor.map_or(R(self.size.0 / 2, self.size.1 / 2, 1, 1), |h| h.1);
        self.palette = Some(Palette::new(anchor, d.ink));
        self.redraw();
    }
    pub unsafe fn close_palette(&mut self) {
        if self.palette.take().is_some() {
            self.redraw();
        }
    }
    /// The colour of new marks and of the selected one. While `moving`, a heavy
    /// document waits for the end; one visit to the chooser is one step back.
    pub unsafe fn set_ink(&mut self, c: u32, moving: bool) {
        let Some(d) = self.doc.as_mut() else { return };
        d.ink = c;
        let slow = self.palette.as_ref().is_some_and(|p| p.cost > LIVE_MS);
        let Some(i) = d.selected.filter(|_| !(moving && slow)) else { return };
        let m = &d.layers[i];
        if m.ink == c && m.strokes.iter().all(|s| s.ink == c) {
            return;
        }
        if !self.palette.as_mut().is_some_and(|p| std::mem::replace(&mut p.saved, true)) {
            d.checkpoint();
        }
        let m = Rc::make_mut(&mut d.layers[i]);
        m.ink = c;
        m.strokes.iter_mut().for_each(|s| s.ink = c);
        let begun = std::time::Instant::now();
        d.render();
        if let Some(p) = self.palette.as_mut() {
            p.cost = begun.elapsed().as_secs_f64() * 1000.;
        }
    }
    /// Follows the mouse over the board or the hues.
    pub unsafe fn palette_drag(&mut self, id: usize, p: P, moving: bool) {
        let Some(r) = self.hits.iter().find(|h| h.0 == id).map(|h| h.1) else { return };
        let Some(pal) = self.palette.as_mut() else { return };
        let x = ((p.0 - r.0) as f32 / r.2 as f32).clamp(0., 1.);
        if id == PAL_HUE {
            // The end of the strip is the red of its start.
            pal.hsv[0] = x.min(0.9999);
        } else {
            pal.hsv[1] = x;
            pal.hsv[2] = 1. - ((p.1 - r.1) as f32 / r.3 as f32).clamp(0., 1.);
        }
        pal.typed = None;
        let c = to_rgb(pal.hsv);
        self.set_ink(c, moving);
        self.redraw();
    }
    /// Runs a control of the chooser. False if `id` is not one.
    pub unsafe fn palette_action(&mut self, id: usize) -> bool {
        match id {
            PAL_CARD | PAL_BOARD | PAL_HUE => {}
            PAL_OK => self.close_palette(),
            _ if (PAL_READY..PAL_READY + READY.len()).contains(&id) => self.take_ink(READY[id - PAL_READY]),
            _ => return false,
        }
        true
    }
    unsafe fn take_ink(&mut self, c: u32) {
        if let Some(p) = self.palette.as_mut() {
            p.hsv = to_hsv(c, p.hsv);
            p.typed = None;
        }
        self.set_ink(c, false);
        self.redraw();
    }
    pub unsafe fn palette_type(&mut self, code: usize) {
        let Some(p) = self.palette.as_mut() else { return };
        let mut text = p.typed.clone().unwrap_or_default();
        match char::from_u32(code as u32) {
            Some('\u{8}') if p.typed.is_none() => {}
            Some('\u{8}') => {
                text.pop();
            }
            // Ctrl + V, with or without "#".
            Some('\u{16}') => {
                let pasted = pasted(self.hwnd);
                text = pasted.trim().trim_start_matches('#').chars().take(6).collect();
                if text.len() != 6 || !text.chars().all(|c| c.is_ascii_hexdigit()) {
                    return;
                }
            }
            Some(c) if c.is_ascii_hexdigit() && text.len() < 6 => text.push(c),
            _ => return,
        }
        match u32::from_str_radix(&text, 16) {
            Ok(c) if text.len() == 6 => self.take_ink(c),
            _ => p.typed = Some(text.to_uppercase()),
        }
        self.redraw();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colours_survive_the_board() {
        for c in READY.into_iter().chain([0x123456, 0xfedcba, 0x010203, 0x808080]) {
            assert_eq!(to_rgb(to_hsv(c, [0.3, 0.4, 0.])), c, "{c:06x}");
        }
        // Black keeps the hue and saturation that were chosen.
        assert_eq!(to_hsv(0, [0.3, 0.4, 0.9]), [0.3, 0.4, 0.]);
        assert_eq!(to_hsv(0xffffff, [0.3, 0.4, 0.9])[0], 0.3);
    }
}
