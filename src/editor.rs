use super::*;
use draw::*;
use sprite::{Image, Spot};
use std::rc::Rc;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Pen,
    Arrow,
    Box,
    Mask,
    Text,
    Image,
    Eraser,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DragKind {
    Draw,
    Move,
    Resize,
    Rotate,
    /// One end of an arrow: 0 is the start, 1 the head.
    Tip(usize),
}
#[derive(Clone)]
pub struct Mark {
    pub tool: Tool,
    pub points: Vec<P>,
    /// Lines of a freehand drawing.
    pub strokes: Vec<Stroke>,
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
            Tool::Pen | Tool::Arrow | Tool::Box => self.draw(dc, View::ONE),
            Tool::Eraser => {}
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
                let text = wide(&self.caption);
                let mut rc = R(a.0, a.1, 0, 0).win();
                DrawTextW(dc, text.as_ptr(), -1, &mut rc, DT_CALCRECT | DT_NOPREFIX);
                self.bounds = text_box(&self.caption, &self.font, a, rect(rc));
                SelectObject(dc, old);
                DeleteObject(f);
                caption(dc, rect(rc), &self.caption, &self.font, self.ink);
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
    pub fn new(kind: DragKind, angle: f32) -> Self {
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
    crate::text::caption(s.dc, R(room, room, w, h), caption, font, 0xffffff);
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
    pub undo: Vec<Vec<Layer>>,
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
    /// The current drag has already changed something.
    pub text_moved: bool,
    /// Zoom asked for, and the one on screen on its way there.
    pub zoom: f64,
    pub shown: f64,
    speed: f64,
    /// Last step of a zoom that is still moving.
    tick: Option<std::time::Instant>,
    /// From the centre, in pixels of the full view.
    pub pan: (f64, f64),
    /// Changes whenever `composed` does. Never repeats, not even across documents.
    pub rev: usize,
    /// Set while everything except the selected picture stays the same, so the
    /// screen can move it alone. Never repeats either.
    pub float: Option<usize>,
    /// Distance, in document pixels, at which a picture rests on the centre.
    /// Zero turns every magnet off.
    pub reach: f32,
    pub pull: Option<Pull>,
    /// Document pixels in one pixel of the screen.
    pub grain: f32,
    /// Shift is down: straight lines, fixed angles and squares.
    pub strict: bool,
    /// Level of the brush smoothing, from 0 to 3.
    pub smoothing: usize,
    /// Width of the eraser, and whether it takes whole lines.
    pub rubber: i32,
    pub whole: bool,
    /// Where the hand went in the current stroke, evenly spaced.
    pub raw: Vec<F>,
    pub began: std::time::Instant,
    /// When the last stroke ended, while the next may still join it.
    pub joining: Option<std::time::Instant>,
    /// The line taken alone out of a drawing, with two clicks.
    pub focus: Option<draw::Focus>,
    /// The size slider is held, and whether it has changed what is selected.
    pub sizing: Option<bool>,
    /// The drawing last resized with the wheel, and when: notches close together are one step.
    pub wheel: Option<(usize, std::time::Instant)>,
    /// `dirty` before the last stroke, so a click that leaves nothing can undo it.
    was_dirty: bool,
    /// Last style used by each tool that has one.
    styles: [usize; 3],
}
pub fn next_rev() -> usize {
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
            shown: 1.,
            speed: 0.,
            tick: None,
            pan: (0., 0.),
            rev: next_rev(),
            float: None,
            reach: 5.0,
            pull: None,
            grain: 1.0,
            strict: false,
            smoothing: 2,
            rubber: 24,
            whole: false,
            raw: vec![],
            began: std::time::Instant::now(),
            joining: None,
            focus: None,
            sizing: None,
            wheel: None,
            was_dirty: false,
            styles: [0; 3],
        })
    }
    /// Where the picture is on the screen now, also halfway through a zoom.
    pub fn view(&self, area: R) -> R {
        let s = self.spot(area);
        let (w, h) = ((s.w.round() as i32).max(1), (s.h.round() as i32).max(1));
        let off = self.offset(area);
        R(area.0 + (area.2 - w) / 2 + off.0, area.1 + (area.3 - h) / 2 + off.1, w, h)
    }
    /// The same without rounding, for a zoom that glides between pixels.
    pub fn spot(&self, area: R) -> Spot {
        let scale = (area.2 as f64 / self.base.w as f64)
            .min(area.3 as f64 / self.base.h as f64)
            .min(1.)
            * self.shown;
        let (x, y) = self.limited(area, scale);
        Spot {
            cx: (area.0 as f64 + area.2 as f64 / 2. + x) as f32,
            cy: (area.1 as f64 + area.3 as f64 / 2. + y) as f32,
            w: (self.base.w as f64 * scale) as f32,
            h: (self.base.h as f64 * scale) as f32,
            angle: 0.,
        }
    }
    /// How far from the centre it is, in screen pixels. A picture that fits never
    /// leaves the centre; a larger one moves only as far as its own edges.
    fn limited(&self, area: R, scale: f64) -> (f64, f64) {
        let most = |size: i32, room: i32| ((size as f64 * scale - room as f64) / 2.).max(0.);
        let (mx, my) = (most(self.base.w, area.2), most(self.base.h, area.3));
        ((self.pan.0 * self.shown).clamp(-mx, mx), (self.pan.1 * self.shown).clamp(-my, my))
    }
    pub fn offset(&self, area: R) -> P {
        let fit = (area.2 as f64 / self.base.w as f64).min(area.3 as f64 / self.base.h as f64).min(1.);
        let (x, y) = self.limited(area, fit * self.shown);
        (x.round() as i32, y.round() as i32)
    }
    /// Moves the view to `off` pixels from the centre, forgetting what goes
    /// beyond the limits.
    pub fn pan_to(&mut self, area: R, off: P) {
        self.pan = (off.0 as f64 / self.shown, off.1 as f64 / self.shown);
        let off = self.offset(area);
        self.pan = (off.0 as f64 / self.shown, off.1 as f64 / self.shown);
    }
    /// Asks for a zoom of so many notches of the wheel, always from the centre.
    pub fn zoom_by(&mut self, notches: f64) {
        let old = self.zoom;
        let mut zoom = (old * 1.25f64.powf(notches)).clamp(0.25, 8.);
        // The full view is a stop on the way, in both directions.
        if (zoom - 1.).abs() < 1e-6 || (old - 1.) * (zoom - 1.) < 0. && (old - 1.).abs() > 1e-6 {
            zoom = 1.;
        }
        self.zoom_to(zoom);
    }
    pub fn zoom_to(&mut self, zoom: f64) {
        self.zoom = zoom;
        if self.tick.is_none() && self.shown != zoom {
            self.tick = Some(std::time::Instant::now());
        }
    }
    pub fn gliding(&self) -> bool {
        self.tick.is_some()
    }
    /// Takes the zoom on screen closer to the one asked for: a spring without
    /// bounce, on the logarithm, so that growing and shrinking feel the same. It
    /// keeps its speed when another notch arrives. True while it moves.
    pub fn glide(&mut self, area: R, now: std::time::Instant, still: bool) -> bool {
        const PULL: f64 = 20.;
        let Some(last) = self.tick else { return false };
        // A late frame slows the zoom down instead of making it jump.
        let dt = now.saturating_duration_since(last).as_secs_f64().min(0.034);
        let d = (self.shown / self.zoom).ln();
        let push = self.speed + PULL * d;
        let decay = (-PULL * dt).exp();
        let left = (d + push * dt) * decay;
        self.speed = (self.speed - PULL * push * dt) * decay;
        if still || left.abs() < 5e-4 && self.speed.abs() < 0.02 {
            (self.shown, self.speed, self.tick) = (self.zoom, 0., None);
        } else {
            (self.shown, self.tick) = (self.zoom * left.exp(), Some(now));
        }
        // What the smaller size took from the view does not come back later.
        let scale = self.spot(area).w as f64 / self.base.w as f64;
        let off = self.limited(area, scale);
        self.pan = (off.0 / self.shown, off.1 / self.shown);
        self.gliding()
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
            strokes: vec![],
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
        self.fold();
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
    #[cfg(test)]
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }
    pub fn can(&self, redo: bool) -> bool {
        !if redo { &self.redo } else { &self.undo }.is_empty()
    }
    pub fn checkpoint(&mut self) {
        // Anything else in between ends the run of wheel notches.
        self.wheel = None;
        if self.undo.len() >= 60 {
            self.undo.remove(0);
        }
        self.undo.push(self.whole_layers());
        self.redo.clear();
        self.dirty = true;
    }
    pub unsafe fn history(&mut self, redo: bool) {
        self.size_end();
        self.fold();
        let (src, dst) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(items) = src.pop() {
            dst.push(std::mem::replace(&mut self.layers, items));
            self.deselect();
            self.drag = None;
            self.text_moved = false;
            self.wheel = None;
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
            if l.tool.draws() {
                l.draw(dc, View::ONE);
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
    pub fn set(&mut self, t: Tool) {
        self.text_moved = false;
        let slot = |t| [Tool::Pen, Tool::Arrow, Tool::Box].iter().position(|x| *x == t);
        if let Some(i) = slot(self.tool) {
            self.styles[i] = self.style;
        }
        if let Some(i) = slot(t) {
            self.style = self.styles[i];
        }
        self.tool = t;
        self.deselect();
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
        (*kind != DragKind::Draw && self.text_moved).then_some(*kind)
    }
    /// Whether `p` is on the selected mark or on one of its handles.
    pub fn on_selected(&self, p: P) -> bool {
        let Some(m) = self.selected.and_then(|i| self.layers.get(i)) else { return false };
        if m.tool == Tool::Text {
            return Self::text_grip(m).inside(p) || m.bounds.inside(p);
        }
        self.grip(p).is_some_and(|g| Some(g.0) == self.selected)
    }
    /// The mark that answers to the mouse at `p`.
    pub fn top(&self, p: P) -> Option<usize> {
        // The handles of the selected one stick out and come first.
        if let Some(i) = self.selected.and_then(|i| self.layers.get(i).map(|_| i)) {
            let m = &self.layers[i];
            let handle = matches!(self.grip(p), Some((_, k)) if k != DragKind::Move);
            if handle || m.tool == Tool::Text && Self::text_grip(m).inside(p) {
                return Some(i);
            }
        }
        self.layers.iter().rposition(|m| match m.tool {
            Tool::Text => m.bounds.inside(p),
            Tool::Image => {
                let (lx, ly) = m.local(p);
                lx.abs() <= m.bounds.2 as f32 / 2.0 && ly.abs() <= m.bounds.3 as f32 / 2.0
            }
            // A filled rectangle is also a place to write on.
            Tool::Box if self.tool == Tool::Text => m.edge(float(p), 6.0 * self.grain),
            // Only the ink counts: inside a circle or a frame there is room to draw.
            t if t.draws() => m.touched(float(p), float(p), 6.0 * self.grain),
            _ => false,
        })
    }
    fn text_grip(m: &Mark) -> R {
        let r = m.bounds;
        R(r.0 + r.2 - 9, r.1 + r.3 - 9, 20, 20)
    }
    /// The picture at `p` and what dragging from there does to it.
    pub fn grip(&self, p: P) -> Option<(usize, DragKind)> {
        let solid = |i: &usize| {
            self.layers.get(*i).is_some_and(|m| m.tool == Tool::Image || m.tool.draws())
        };
        if let Some(i) = self.selected.filter(solid) {
            let m = &self.layers[i];
            if m.tool == Tool::Arrow {
                let far = |q: P| ((p.0 - q.0) as f32).hypot((p.1 - q.1) as f32);
                let ends = [m.points[0], *m.points.last().unwrap()].map(far);
                let nearest = (ends[1] <= ends[0]) as usize;
                // Short arrows keep room in the middle to be moved.
                let len = far(m.points[0]).max(far(*m.points.last().unwrap()));
                if ends[nearest] <= (12.0 * self.grain).min(len.max(12.0)) {
                    return Some((i, DragKind::Tip(nearest)));
                }
                return m.touched(float(p), float(p), 8.0 * self.grain).then_some((i, DragKind::Move));
            }
            let (lx, ly) = m.local(p);
            let (hw, hh) = (m.bounds.2 as f32 / 2.0, m.bounds.3 as f32 / 2.0);
            // Small drawings keep room in the middle to be moved.
            let handle_r = if m.tool == Tool::Image {
                16.0_f32
            } else {
                (12.0 * self.grain).min(hw.min(hh) * 0.7)
            };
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
        if self.tool != Tool::Image {
            return None;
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
        let mut mark = self.mark(p);
        if self.tool == Tool::Eraser {
            self.deselect();
            self.drag = Some((p, mark, DragKind::Draw));
            self.erase(p, p);
            return false;
        }
        if let Some((i, kind)) = self.grip(p) {
            self.hold(p, i, kind);
            return false;
        }
        self.fold();
        self.selected = None;
        if self.tool == Tool::Pen {
            self.raw = vec![float(p)];
            self.began = std::time::Instant::now();
            let (ink, width, style) = (self.ink, self.width, self.style);
            mark.strokes = vec![Stroke { points: self.raw.clone(), ink, width, style }];
        }
        mark.fit();
        self.was_dirty = self.dirty;
        self.checkpoint();
        self.pull = None;
        self.drag = Some((p, mark.clone(), DragKind::Draw));
        self.layers.push(Rc::new(mark));
        // The screen draws the new mark alone; the document follows on release.
        self.float = Some(next_rev());
        false
    }
    pub unsafe fn motion(&mut self, p: P) {
        let Some((start, orig, kind)) = self.drag.clone() else {
            return;
        };
        let end = self.exact(self.tool, start, p);
        if self.tool == Tool::Eraser {
            self.drag = Some((p, orig, kind));
            self.erase(start, p);
            return;
        }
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
        } else if kind != DragKind::Draw {
            let Some(i) = self.selected else { return };
            if p == start && !self.text_moved {
                return;
            }
            let mut mark = orig.clone();
            let (cx, cy) = orig.center();
            match kind {
                DragKind::Move => {
                    let (dx, dy) = (p.0 - start.0, p.1 - start.1);
                    if dx == 0 && dy == 0 && !self.text_moved {
                        return;
                    }
                    // `max` keeps a tiny capture from making clamp's bounds cross.
                    let (lo, hi) = (-orig.bounds.2 + 12, self.base.w - 12);
                    mark.bounds.0 = (orig.bounds.0 + dx).clamp(lo, hi.max(lo));
                    let (lo, hi) = (-orig.bounds.3 + 12, self.base.h - 12);
                    mark.bounds.1 = (orig.bounds.1 + dy).clamp(lo, hi.max(lo));
                    let to = self.center(mark.bounds);
                    if mark.tool == Tool::Image {
                        mark.bounds = to;
                        mark.points[0] = (to.0, to.1);
                    } else {
                        mark.bounds = orig.bounds;
                        mark.move_to((to.0, to.1));
                    }
                }
                DragKind::Tip(n) => {
                    let n = if n == 0 { 0 } else { mark.points.len() - 1 };
                    if mark.points.len() < 2 {
                        mark.points.push(mark.points[0]);
                    }
                    let other = mark.points[if n == 0 { mark.points.len() - 1 } else { 0 }];
                    mark.points[n] = self.exact(Tool::Arrow, other, p);
                    mark.fit();
                }
                DragKind::Resize if mark.tool == Tool::Box => mark.stretch(start, p, self.strict),
                DragKind::Resize => {
                    let orig_dist = ((start.0 as f32 - cx).hypot(start.1 as f32 - cy)).max(8.0);
                    let cur_dist = ((p.0 as f32 - cx).hypot(p.1 as f32 - cy)).max(8.0);
                    let ratio = (cur_dist / orig_dist).clamp(0.1, 8.0);
                    if mark.tool == Tool::Pen {
                        mark.grow(ratio);
                        self.changed(i, mark);
                        return;
                    }
                    let nw = ((orig.bounds.2 as f32 * ratio).round() as i32)
                        .clamp(16, (self.base.w * 4).max(16));
                    let nh = ((orig.bounds.3 as f32 * ratio).round() as i32)
                        .clamp(16, (self.base.h * 4).max(16));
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
            self.changed(i, mark);
            return;
        } else if self.tool == Tool::Pen {
            self.trace(float(p));
            return;
        } else if let Some(last) = self.layers.last_mut() {
            let mark = Rc::make_mut(last);
            mark.points.truncate(1);
            mark.points.push(end);
            mark.fit();
            return;
        }
        self.render();
    }
    /// One more step of a drag. The screen moves the mark alone; the document
    /// follows on release.
    fn changed(&mut self, i: usize, mark: Mark) {
        if !self.text_moved {
            self.checkpoint();
            self.text_moved = true;
        }
        self.layers[i] = Rc::new(mark);
    }

    pub unsafe fn finish(&mut self) {
        let kind = self.drag.take().map(|d| d.2);
        let moved = std::mem::take(&mut self.text_moved);
        if matches!(self.tool, Tool::Text | Tool::Eraser) {
            return;
        }
        if kind == Some(DragKind::Draw) {
            // A click that did not move leaves an invisible arrow or box: take it back.
            let empty = matches!(self.tool, Tool::Arrow | Tool::Box)
                && self.layers.last().is_some_and(|m| {
                    let (a, b) = (m.points[0], *m.points.last().unwrap());
                    ((a.0 - b.0) as f32).hypot((a.1 - b.1) as f32) < 3.
                });
            if empty {
                self.layers.pop();
                self.undo.pop();
                self.dirty = self.was_dirty;
            }
            if self.tool == Tool::Pen {
                self.join();
            }
            self.render();
        } else if moved {
            let float = self.float;
            self.render();
            self.float = float;
        }
    }
}
