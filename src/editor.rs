use super::*;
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
}
impl Mark {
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
                    im.draw(dc, self.bounds)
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
                self.bounds = rect(rc);
                DrawTextW(dc, text.as_ptr(), -1, &mut rc, DT_NOPREFIX | DT_NOCLIP);
                SelectObject(dc, old);
                DeleteObject(f);
            }
        }
    }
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
    pub drag: Option<(P, Mark, bool)>,
    text_moved: bool,
    pub zoom: f64,
    pub pan: P,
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
            ink: 0xff515f,
            width: 4,
            style: 0,
            font,
            image: None,
            dirty: true,
            drag: None,
            text_moved: false,
            zoom: 1.,
            pan: (0, 0),
        })
    }
    pub fn view(&self, area: R) -> R {
        let scale = (area.2 as f64 / self.base.w as f64)
            .min(area.3 as f64 / self.base.h as f64)
            .min(1.)
            * self.zoom;
        let (w, h) = (
            ((self.base.w as f64 * scale) as i32).max(1),
            ((self.base.h as f64 * scale) as i32).max(1),
        );
        let (mx, my) = (((w - area.2) / 2).max(0), ((h - area.3) / 2).max(0));
        R(
            area.0 + (area.2 - w) / 2 + self.pan.0.clamp(-mx, mx),
            area.1 + (area.3 - h) / 2 + self.pan.1.clamp(-my, my),
            w,
            h,
        )
    }
    pub fn pixel(&self, p: P, v: R) -> P {
        let x = ((p.0 - v.0) as i64 * self.base.w as i64 / v.2 as i64) as i32;
        let y = ((p.1 - v.1) as i64 * self.base.h as i64 / v.3 as i64) as i32;
        (x.clamp(0, self.base.w - 1), y.clamp(0, self.base.h - 1))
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
        }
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
        let dc = self.composed.dc;
        self.base.draw(dc, R(0, 0, self.base.w, self.base.h));
        for l in &mut self.layers {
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
    pub unsafe fn start(&mut self, p: P) -> bool {
        if self.tool == Tool::Text {
            if let Some(i) = self.selected {
                let r = self.layers[i].bounds;
                if R(r.0 + r.2 - 9, r.1 + r.3 - 9, 20, 20).inside(p) {
                    self.drag = Some((p, (*self.layers[i]).clone(), true));
                    return false;
                }
            }
            self.selected = self
                .layers
                .iter()
                .rposition(|m| m.tool == Tool::Text && m.bounds.inside(p));
            if let Some(i) = self.selected {
                self.font = self.layers[i].font;
                self.ink = self.layers[i].ink;
                self.drag = Some((p, (*self.layers[i]).clone(), false));
                return false;
            }
            return true;
        }
        let mut mark = self.mark(p);
        if self.tool == Tool::Image {
            if let Some(im) = &mark.image {
                let scale = 1.0f64
                    .min((self.base.w - p.0) as f64 / im.1 as f64)
                    .min((self.base.h - p.1) as f64 / im.2 as f64);
                mark.bounds = R(
                    p.0,
                    p.1,
                    ((im.1 as f64 * scale) as i32).max(1),
                    ((im.2 as f64 * scale) as i32).max(1),
                );
                self.checkpoint();
                self.layers.push(Rc::new(mark));
                self.set(Tool::Pen);
                self.render();
            }
            return false;
        }
        self.checkpoint();
        self.drag = Some((p, mark.clone(), false));
        self.layers.push(Rc::new(mark));
        self.render();
        false
    }
    pub unsafe fn motion(&mut self, p: P) {
        let Some((start, orig, resize)) = &self.drag else {
            return;
        };
        if self.tool == Tool::Text {
            let Some(i) = self.selected else { return };
            let (dx, dy) = (p.0 - start.0, p.1 - start.1);
            if dx == 0 && dy == 0 && !self.text_moved {
                return;
            }
            let mut mark = orig.clone();
            if *resize {
                mark.font.lfHeight = -(orig.font.lfHeight.abs() + dy).clamp(6, 600);
                self.font = mark.font;
            } else {
                mark.points[0] = (
                    (orig.points[0].0 + dx).clamp(0, self.base.w - 1),
                    (orig.points[0].1 + dy).clamp(0, self.base.h - 1),
                );
            }
            if !self.text_moved {
                self.checkpoint();
                self.text_moved = true;
            }
            self.layers[i] = Rc::new(mark);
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
        self.drag = None;
        self.text_moved = false;
    }
}
