use super::*;
use sprite::Image;
use std::rc::Rc;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Pen,
    Arrow,
    Box,
    Mask,
    Text,
    Image,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DragKind {
    Draw,
    Move,
    Resize,
    Rotate,
}
#[derive(Clone)]
pub struct Mark {
    pub tool: Tool,
    pub points: Vec<P>,
    pub ink: u32,
    pub width: i32,
    pub style: usize,
    pub caption: String,
    pub font: LOGFONTW,
    pub image: Option<Rc<Image>>,
    pub bounds: R,
    pub angle: f32,
}
impl Mark {
    pub fn center(&self) -> (f32, f32) {
        (
            self.bounds.0 as f32 + self.bounds.2 as f32 / 2.0,
            self.bounds.1 as f32 + self.bounds.3 as f32 / 2.0,
        )
    }
    pub fn local(&self, p: P) -> (f32, f32) {
        let (cx, cy) = self.center();
        let dx = p.0 as f32 - cx;
        let dy = p.1 as f32 - cy;
        let rad = (-self.angle).to_radians();
        (
            dx * rad.cos() - dy * rad.sin(),
            dx * rad.sin() + dy * rad.cos(),
        )
    }
    pub fn world_pt(&self, lx: f32, ly: f32) -> (f32, f32) {
        let (cx, cy) = self.center();
        let rad = self.angle.to_radians();
        (
            cx + lx * rad.cos() - ly * rad.sin(),
            cy + lx * rad.sin() + ly * rad.cos(),
        )
    }
    pub unsafe fn paint(&mut self, dc: HDC) {
        let a = self.points[0];
        let b = *self.points.last().unwrap();
        let r = R::between(a, b);
        match self.tool {
            Tool::Pen => path(dc, &self.points, self.ink, self.width, self.style),
            Tool::Arrow => {
                let angle = ((b.1 - a.1) as f64).atan2((b.0 - a.0) as f64);
                let length = (self.width * 3 + 12) as f64;
                let wing = |ang: f64| {
                    (
                        b.0 - (ang.cos() * length) as i32,
                        b.1 - (ang.sin() * length) as i32,
                    )
                };
                path(dc, &[a, b], self.ink, self.width, 0);
                path(
                    dc,
                    &[wing(angle - 0.48), b, wing(angle + 0.48)],
                    self.ink,
                    self.width,
                    0,
                );
            }
            Tool::Box => path(
                dc,
                &[a, (a.0, b.1), b, (b.0, a.1), a],
                self.ink,
                self.width,
                0,
            ),
            Tool::Mask => fill(dc, r, 0x10171d),
            Tool::Image => {
                if let Some(im) = &self.image {
                    let (cx, cy) = self.center();
                    im.draw_rotated(
                        dc,
                        cx,
                        cy,
                        self.bounds.2 as f32,
                        self.bounds.3 as f32,
                        self.angle,
                    );
                }
            }
            Tool::Text => {
                let f = CreateFontIndirectW(&self.font);
                let old = SelectObject(dc, f);
                SetTextColor(dc, bgr(self.ink));
                SetBkMode(dc, TRANSPARENT as _);
                let text = wide(&self.caption);
                let mut rc = R(a.0, a.1, 0, 0).win();
                DrawTextW(dc, text.as_ptr(), -1, &mut rc, DT_CALCRECT | DT_NOPREFIX);
                self.bounds = text_box(&self.caption, &self.font, a, rect(rc));
                DrawTextW(dc, text.as_ptr(), -1, &mut rc, DT_NOPREFIX | DT_NOCLIP);
                SelectObject(dc, old);
                DeleteObject(f);
            }
        }
    }
}
/// How close to upright, in degrees, a turning picture rests at zero.
const UPRIGHT: f32 = 2.5;
/// What the magnets did to the picture or text being dragged.
pub struct Pull {
    /// Identifies the drag. Never repeats.
    pub token: usize,
    /// Resting on the vertical centre line, the horizontal one, and zero degrees.
    pub on: [bool; 3],
    /// How close each centre line is, from 0 to 1.
    pub near: [f32; 2],
    pub angle: f32,
    pub kind: DragKind,
}
impl Pull {
    fn new(kind: DragKind, angle: f32) -> Self {
        Self { token: next_rev(), on: [false; 3], near: [0.0; 2], angle, kind }
    }
}
/// A magnet without a jump. Up to `hold` from the target the value rests on it;
/// from there to three times that it catches up with the mouse little by little.
fn attract(d: f32, hold: f32) -> f32 {
    let (a, free) = (d.abs(), hold * 3.0);
    if a >= free {
        d
    } else {
        d.signum() * free * (a - hold).max(0.0) / (free - hold)
    }
}
/// From -180 (excluded) to 180.
fn half_turn(angle: f32) -> f32 {
    let a = angle.rem_euclid(360.0);
    if a > 180.0 { a - 360.0 } else { a }
}
/// Box around what is really drawn. The font reserves room above and below the
/// letters, which would leave the frame loose and the middle in the wrong place.
unsafe fn text_box(caption: &str, font: &LOGFONTW, at: P, line: R) -> R {
    type Seen = HashMap<(String, i32, [u8; 8], [u16; 32]), R>;
    thread_local! {static SEEN: RefCell<Seen> = RefCell::default();}
    let look = [
        (font.lfWeight / 100) as u8,
        font.lfItalic,
        font.lfUnderline,
        font.lfStrikeOut,
        font.lfCharSet,
        font.lfQuality,
        font.lfOutPrecision,
        font.lfPitchAndFamily,
    ];
    let key = (caption.to_string(), font.lfHeight, look, font.lfFaceName);
    // Relative to `at`, so moving the text costs nothing.
    let known = SEEN.with(|s| s.borrow().get(&key).copied());
    let r = known.unwrap_or_else(|| {
        let r = ink_box(caption, font, line.2, line.3).unwrap_or(R(0, 0, line.2, line.3));
        SEEN.with(|s| {
            let mut s = s.borrow_mut();
            if s.len() > 300 {
                s.clear();
            }
            s.insert(key, r);
        });
        r
    });
    R(at.0 + r.0, at.1 + r.1, r.2, r.3)
}
/// Draws the text apart and finds its outermost pixels, plus an even margin.
unsafe fn ink_box(caption: &str, font: &LOGFONTW, w: i32, h: i32) -> Option<R> {
    // Slanted letters may leave the box that Windows measures.
    let room = font.lfHeight.abs() / 2 + 4;
    let mut s = Surface::new(w + room * 2, h + room * 2)?;
    let f = CreateFontIndirectW(font);
    sample(s.dc, R(room, room, w, h), caption, f, 0xffffff, DT_NOCLIP);
    DeleteObject(f);
    let width = s.w as usize;
    let (mut left, mut right, mut top, mut low) = (i32::MAX, -1, i32::MAX, -1);
    for (y, line) in s.pixels().chunks_exact(width).enumerate() {
        // Ignores the faint edge of smoothed letters.
        let ink = |p: &u32| *p & 0xc0c0c0 != 0;
        if let (Some(a), Some(b)) = (line.iter().position(ink), line.iter().rposition(ink)) {
            (left, right) = (left.min(a as i32), right.max(b as i32));
            (top, low) = (top.min(y as i32), y as i32);
        }
    }
    let pad = (font.lfHeight.abs() / 7).clamp(4, 24);
    (low >= 0).then(|| {
        R(left - room - pad, top - room - pad, right - left + 1 + pad * 2, low - top + 1 + pad * 2)
    })
}
type Layer = Rc<Mark>;
pub struct Doc {
    pub base: Surface,
    pub composed: Surface,
    pub layers: Vec<Layer>,
    undo: Vec<Vec<Layer>>,
    redo: Vec<Vec<Layer>>,
    pub selected: Option<usize>,
    pub tool: Tool,
    pub ink: u32,
    pub width: i32,
    pub style: usize,
    pub font: LOGFONTW,
    pub image: Option<Rc<Image>>,
    pub dirty: bool,
    pub drag: Option<(P, Mark, DragKind)>,
    text_moved: bool,
    pub zoom: f64,
    pub pan: P,
    /// Changes whenever `composed` does. Never repeats, not even across documents.
    pub rev: usize,
    /// Set while everything except the selected picture stays the same, so the
    /// screen can move it alone. Never repeats either.
    pub float: Option<usize>,
    /// Distance, in document pixels, at which a picture rests on the centre.
    /// Zero turns every magnet off.
    pub reach: f32,
    pub pull: Option<Pull>,
}
fn next_rev() -> usize {
    use std::sync::atomic::*;
    static REV: AtomicUsize = AtomicUsize::new(1);
    REV.fetch_add(1, Ordering::Relaxed)
}
impl Doc {
    pub unsafe fn new(s: Surface) -> Option<Self> {
        let mut font: LOGFONTW = zeroed();
        font.lfHeight = -28;
        font.lfWeight = 600;
        let face = wide("Segoe UI");
        font.lfFaceName[..face.len()].copy_from_slice(&face);
        let composed = s.crop(R(0, 0, s.w, s.h))?;
        Some(Self {
            base: s,
            composed,
            layers: vec![],
            undo: vec![],
            redo: vec![],
            selected: None,
            tool: Tool::Pen,
            ink: SWATCHES[0],
            width: 4,
            style: 0,
            font,
            image: None,
            dirty: true,
            drag: None,
            text_moved: false,
            zoom: 1.,
            pan: (0, 0),
            rev: next_rev(),
            float: None,
            reach: 5.0,
            pull: None,
        })
    }
    pub fn view(&self, area: R) -> R {
        self.place(area, self.zoom, self.pan)
    }
    fn place(&self, area: R, zoom: f64, pan: P) -> R {
        let scale = (area.2 as f64 / self.base.w as f64)
            .min(area.3 as f64 / self.base.h as f64)
            .min(1.)
            * zoom;
        let (w, h) = (
            ((self.base.w as f64 * scale).round() as i32).max(1),
            ((self.base.h as f64 * scale).round() as i32).max(1),
        );
        // It may go anywhere, as long as a piece stays in sight.
        let limit = |size: i32, room: i32| ((size + room) / 2 - 80.min(size).min(room)).max(0);
        let (mx, my) = (limit(w, area.2), limit(h, area.3));
        R(
            area.0 + (area.2 - w) / 2 + pan.0.clamp(-mx, mx),
            area.1 + (area.3 - h) / 2 + pan.1.clamp(-my, my),
            w,
            h,
        )
    }
    /// Moves the view, forgetting what goes beyond its limits.
    pub fn pan_to(&mut self, area: R, pan: P) {
        let (v, mid) = (self.place(area, self.zoom, pan), self.place(area, self.zoom, (0, 0)));
        self.pan = (v.0 - mid.0, v.1 - mid.1);
    }
    /// One zoom step that keeps whatever is under `p` where it is.
    pub fn zoom_at(&mut self, p: P, area: R, closer: bool) {
        let mut zoom = if closer { self.zoom * 1.25 } else { self.zoom / 1.25 };
        if !(0.25..=8.).contains(&zoom) {
            return;
        }
        if (zoom - 1.).abs() < 1e-6 {
            zoom = 1.;
        }
        let (old, mid) = (self.view(area), self.place(area, zoom, (0, 0)));
        let to = |p: i32, from: i32, size: i32, next: i32| {
            (p as f64 - (p - from) as f64 * next as f64 / size as f64).round() as i32
        };
        let mut pan = (
            to(p.0, old.0, old.2, mid.2) - mid.0,
            to(p.1, old.1, old.3, mid.3) - mid.1,
        );
        // Whole pixels add up to a small drift; the full view is exactly centred.
        if zoom == 1. && pan.0.abs() <= 3 && pan.1.abs() <= 3 {
            pan = (0, 0);
        }
        self.zoom = zoom;
        self.pan_to(area, pan);
    }
    pub fn pixel(&self, p: P, v: R) -> P {
        let x = ((p.0 - v.0) as i64 * self.base.w as i64 / v.2 as i64) as i32;
        let y = ((p.1 - v.1) as i64 * self.base.h as i64 / v.3 as i64) as i32;
        (x.clamp(0, self.base.w - 1), y.clamp(0, self.base.h - 1))
    }
    /// Same as `pixel`, also outside the image, so a drag never stops short.
    pub fn free(&self, p: P, v: R) -> P {
        let at = |n: i32, size: i32, view: i32| (n as f64 * size as f64 / view as f64).round() as i32;
        (at(p.0 - v.0, self.base.w, v.2), at(p.1 - v.1, self.base.h, v.3))
    }
    pub fn mark(&self, p: P) -> Mark {
        Mark {
            tool: self.tool,
            points: vec![p],
            ink: self.ink,
            width: self.width,
            style: self.style,
            caption: String::new(),
            font: self.font,
            image: self.image.clone(),
            bounds: R::default(),
            angle: 0.0,
        }
    }
    pub unsafe fn insert_image_centered(&mut self, im: Rc<Image>) {
        let max_w = (self.base.w as f64 * 0.72).max(24.0);
        let max_h = (self.base.h as f64 * 0.72).max(24.0);
        let scale = 1.0f64
            .min(max_w / im.w as f64)
            .min(max_h / im.h as f64);
        let w = ((im.w as f64 * scale).round() as i32).max(24).min(self.base.w);
        let h = ((im.h as f64 * scale).round() as i32).max(24).min(self.base.h);
        let x = (self.base.w - w) / 2;
        let y = (self.base.h - h) / 2;
        let mut mark = self.mark((x, y));
        mark.tool = Tool::Image;
        mark.image = Some(im);
        mark.bounds = R(x, y, w, h);
        mark.angle = 0.0;
        self.checkpoint();
        self.tool = Tool::Image;
        self.image = None;
        self.layers.push(Rc::new(mark));
        self.selected = Some(self.layers.len() - 1);
        self.drag = None;
        self.pull = None;
        self.text_moved = false;
        self.render();
        self.float = Some(next_rev());
    }
    pub fn can(&self, redo: bool) -> bool {
        !if redo { &self.redo } else { &self.undo }.is_empty()
    }
    pub fn checkpoint(&mut self) {
        if self.undo.len() >= 60 {
            self.undo.remove(0);
        }
        self.undo.push(self.layers.clone());
        self.redo.clear();
        self.dirty = true;
    }
    pub unsafe fn history(&mut self, redo: bool) {
        let (src, dst) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(items) = src.pop() {
            dst.push(std::mem::replace(&mut self.layers, items));
            self.selected = None;
            self.drag = None;
            self.dirty = true;
            self.render();
        }
    }
    pub unsafe fn render(&mut self) {
        self.rev = next_rev();
        self.float = None;
        let dc = self.composed.dc;
        self.base.draw(dc, R(0, 0, self.base.w, self.base.h));
        Self::stack(dc, &mut self.layers);
    }
    /// What is below layer `i`, and what is above it over black and over white.
    pub unsafe fn split(&self, i: usize) -> Option<(Surface, Option<(Surface, Surface)>)> {
        let all = R(0, 0, self.base.w, self.base.h);
        let below = self.base.crop(all)?;
        Self::stack(below.dc, &mut self.layers[..i].to_vec());
        let mut rest = self.layers[i + 1..].to_vec();
        if rest.is_empty() {
            return Some((below, None));
        }
        let mut over = |c| {
            let s = Surface::new(all.2, all.3)?;
            fill(s.dc, all, c);
            Self::stack(s.dc, &mut rest);
            Some(s)
        };
        Some((below, Some((over(0)?, over(0xffffff)?))))
    }
    unsafe fn stack(dc: HDC, layers: &mut [Layer]) {
        for l in layers {
            if l.tool == Tool::Pen {
                path(dc, &l.points, l.ink, l.width, l.style);
                continue;
            }
            // Labels need fresh metrics only when created or edited.
            if let Some(mark) = Rc::get_mut(l) {
                mark.paint(dc)
            } else {
                let mut mark = (**l).clone();
                mark.paint(dc);
            }
        }
    }
    pub unsafe fn remove(&mut self) {
        if let Some(i) = self.selected.take() {
            self.checkpoint();
            self.layers.remove(i);
            self.render();
        }
    }
    pub fn set(&mut self, t: Tool) {
        self.text_moved = false;
        self.tool = t;
        self.selected = None;
        self.drag = None;
        if t != Tool::Image {
            self.image = None;
        }
    }
    /// Left and top that put a box of this size in the middle of the capture.
    pub fn middle(&self, b: R) -> P {
        ((self.base.w - b.2) / 2, (self.base.h - b.3) / 2)
    }
    /// Brings a box to the centre lines it is close to, and says so in `pull`.
    fn center(&mut self, mut b: R) -> R {
        let (mut on, mut near) = ([false; 3], [0.0; 2]);
        if self.reach > 0.0 {
            let mid = self.middle(b);
            let axes = [(&mut b.0, mid.0), (&mut b.1, mid.1)];
            for (i, (at, mid)) in axes.into_iter().enumerate() {
                let d = (*at - mid) as f32;
                let left = attract(d, self.reach).round() as i32;
                *at = mid + left;
                on[i] = left == 0;
                near[i] = (1.0 - (d.abs() / self.reach - 1.0) / 9.0).clamp(0.0, 1.0);
            }
        }
        if let Some(pull) = &mut self.pull {
            (pull.on, pull.near) = (on, near);
        }
        b
    }
    /// What is being done to a picture or text, once the mouse has really moved.
    pub fn moving(&self) -> Option<DragKind> {
        let (_, _, kind) = self.drag.as_ref()?;
        (matches!(self.tool, Tool::Image | Tool::Text) && self.text_moved).then_some(*kind)
    }
    /// Tool that owns what is at `p`, if it is a text or a picture.
    pub fn owner(&self, p: P) -> Option<Tool> {
        // The handles of the selected one stick out and come first.
        if let Some(m) = self.selected.and_then(|i| self.layers.get(i)) {
            if m.tool == Tool::Text && Self::text_grip(m).inside(p) {
                return Some(Tool::Text);
            }
            if matches!(self.grip(p), Some((_, DragKind::Resize | DragKind::Rotate))) {
                return Some(Tool::Image);
            }
        }
        let top = self.layers.iter().rev().find(|m| match m.tool {
            Tool::Text => m.bounds.inside(p),
            Tool::Image => {
                let (lx, ly) = m.local(p);
                lx.abs() <= m.bounds.2 as f32 / 2.0 && ly.abs() <= m.bounds.3 as f32 / 2.0
            }
            _ => false,
        });
        top.map(|m| m.tool)
    }
    fn text_grip(m: &Mark) -> R {
        let r = m.bounds;
        R(r.0 + r.2 - 9, r.1 + r.3 - 9, 20, 20)
    }
    /// The picture at `p` and what dragging from there does to it.
    pub fn grip(&self, p: P) -> Option<(usize, DragKind)> {
        let image = |i: &usize| self.layers.get(*i).is_some_and(|m| m.tool == Tool::Image);
        if let Some(i) = self.selected.filter(image) {
            let m = &self.layers[i];
            let (lx, ly) = m.local(p);
            let (hw, hh) = (m.bounds.2 as f32 / 2.0, m.bounds.3 as f32 / 2.0);
            let handle_r = 16.0_f32;
            let rot_dist = (m.bounds.2.max(m.bounds.3) as f32 * 0.08).clamp(24.0, 48.0);
            // Rotation handle above top-center
            if (lx).hypot(ly + hh + rot_dist) <= handle_r + 6.0 {
                return Some((i, DragKind::Rotate));
            }
            // 4 corner resize handles
            for (cx, cy) in [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)] {
                if (lx - cx).hypot(ly - cy) <= handle_r {
                    return Some((i, DragKind::Resize));
                }
            }
            if lx.abs() <= hw && ly.abs() <= hh {
                return Some((i, DragKind::Move));
            }
        }
        // Another picture
        let i = self.layers.iter().rposition(|m| {
            let (lx, ly) = m.local(p);
            m.tool == Tool::Image
                && lx.abs() <= m.bounds.2 as f32 / 2.0
                && ly.abs() <= m.bounds.3 as f32 / 2.0
        })?;
        Some((i, DragKind::Move))
    }
    pub unsafe fn start(&mut self, p: P) -> bool {
        if self.tool == Tool::Text {
            if let Some(i) = self.selected {
                if self.layers[i].tool == Tool::Text {
                    if Self::text_grip(&self.layers[i]).inside(p) {
                        self.pull = None;
                        self.drag = Some((p, (*self.layers[i]).clone(), DragKind::Resize));
                        return false;
                    }
                }
            }
            self.selected = self
                .layers
                .iter()
                .rposition(|m| m.tool == Tool::Text && m.bounds.inside(p));
            if let Some(i) = self.selected {
                self.font = self.layers[i].font;
                self.ink = self.layers[i].ink;
                self.pull = Some(Pull::new(DragKind::Move, 0.0));
                self.drag = Some((p, (*self.layers[i]).clone(), DragKind::Move));
                return false;
            }
            return true;
        }
        if self.tool == Tool::Image {
            let grip = self.grip(p);
            self.selected = grip.map(|g| g.0);
            if let Some((i, kind)) = grip {
                let m = &self.layers[i];
                self.pull = Some(Pull::new(kind, m.angle));
                self.drag = Some((p, (**m).clone(), kind));
                self.float.get_or_insert_with(next_rev);
            }
            return false;
        }
        let mark = self.mark(p);
        self.checkpoint();
        self.drag = Some((p, mark.clone(), DragKind::Draw));
        self.layers.push(Rc::new(mark));
        self.render();
        false
    }
    pub unsafe fn motion(&mut self, p: P) {
        let Some((start, orig, kind)) = self.drag.clone() else {
            return;
        };
        if self.tool == Tool::Text {
            let Some(i) = self.selected else { return };
            let (dx, dy) = (p.0 - start.0, p.1 - start.1);
            if dx == 0 && dy == 0 && !self.text_moved {
                return;
            }
            let mut mark = orig.clone();
            if kind == DragKind::Resize {
                mark.font.lfHeight = -(orig.font.lfHeight.abs() + dy).clamp(6, 600);
                self.font = mark.font;
            } else {
                mark.points[0] = (
                    (orig.points[0].0 + dx).clamp(0, self.base.w - 1),
                    (orig.points[0].1 + dy).clamp(0, self.base.h - 1),
                );
                // The magnet works on the visible box; the text follows it.
                let (at, b) = (mark.points[0], orig.bounds);
                let off = (b.0 - orig.points[0].0, b.1 - orig.points[0].1);
                let b = self.center(R(at.0 + off.0, at.1 + off.1, b.2, b.3));
                mark.points[0] = (b.0 - off.0, b.1 - off.1);
            }
            if !self.text_moved {
                self.checkpoint();
                self.text_moved = true;
            }
            self.layers[i] = Rc::new(mark);
        } else if self.tool == Tool::Image {
            let Some(i) = self.selected else { return };
            let mut mark = orig.clone();
            let (cx, cy) = orig.center();
            match kind {
                DragKind::Move => {
                    let (dx, dy) = (p.0 - start.0, p.1 - start.1);
                    if dx == 0 && dy == 0 && !self.text_moved {
                        return;
                    }
                    mark.bounds.0 = (orig.bounds.0 + dx).clamp(-orig.bounds.2 + 12, self.base.w - 12);
                    mark.bounds.1 = (orig.bounds.1 + dy).clamp(-orig.bounds.3 + 12, self.base.h - 12);
                    mark.bounds = self.center(mark.bounds);
                    mark.points[0] = (mark.bounds.0, mark.bounds.1);
                }
                DragKind::Resize => {
                    let orig_dist = ((start.0 as f32 - cx).hypot(start.1 as f32 - cy)).max(8.0);
                    let cur_dist = ((p.0 as f32 - cx).hypot(p.1 as f32 - cy)).max(8.0);
                    let ratio = (cur_dist / orig_dist).clamp(0.1, 8.0);
                    let nw = ((orig.bounds.2 as f32 * ratio).round() as i32)
                        .clamp(16, self.base.w * 4);
                    let nh = ((orig.bounds.3 as f32 * ratio).round() as i32)
                        .clamp(16, self.base.h * 4);
                    mark.bounds = R(
                        (cx - nw as f32 / 2.0).round() as i32,
                        (cy - nh as f32 / 2.0).round() as i32,
                        nw,
                        nh,
                    );
                    mark.points[0] = (mark.bounds.0, mark.bounds.1);
                }
                DragKind::Rotate => {
                    if p == start && !self.text_moved {
                        return;
                    }
                    let ang = (p.1 as f32 - cy).atan2(p.0 as f32 - cx).to_degrees() + 90.0;
                    mark.angle = half_turn(ang);
                    if self.reach > 0.0 {
                        mark.angle = attract(mark.angle, UPRIGHT);
                    }
                    if let Some(pull) = &mut self.pull {
                        pull.angle = mark.angle;
                        pull.on[2] = self.reach > 0.0 && mark.angle == 0.0;
                    }
                }
                DragKind::Draw => return,
            }
            if !self.text_moved {
                self.checkpoint();
                self.text_moved = true;
            }
            self.layers[i] = Rc::new(mark);
            // The screen moves the picture alone; the document follows on release.
            return;
        } else if let Some(last) = self.layers.last_mut() {
            let mark = Rc::make_mut(last);
            if mark.points.last() == Some(&p) {
                return;
            }
            if mark.tool != Tool::Pen {
                mark.points.truncate(1)
            }
            mark.points.push(p);
        }
        self.render();
    }

    pub unsafe fn finish(&mut self) {
        let picture = self.tool == Tool::Image && self.text_moved;
        self.drag = None;
        self.text_moved = false;
        if picture {
            let float = self.float;
            self.render();
            self.float = float;
        }
    }
}
