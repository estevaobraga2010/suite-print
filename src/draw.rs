//! Freehand drawings, arrows and rectangles as objects: how they are smoothed,
//! painted, touched, reshaped and erased. Everything is kept as geometry, so
//! any of them can be changed at any time without losing quality.
use super::*;

pub type F = (f32, f32);
/// One movement of the brush.
#[derive(Clone, PartialEq, Debug)]
pub struct Stroke {
    pub points: Vec<F>,
    pub ink: u32,
    pub width: i32,
    pub style: usize,
}
/// Where the document is on the surface being painted.
#[derive(Clone, Copy)]
pub struct View {
    pub k: f32,
    pub x: f32,
    pub y: f32,
}
impl View {
    pub const ONE: Self = Self { k: 1., x: 0., y: 0. };
    /// A point names a pixel, so it stands for the middle of it.
    pub fn at(self, p: F) -> F {
        ((p.0 + 0.5) * self.k + self.x, (p.1 + 0.5) * self.k + self.y)
    }
}
/// Reach of the smoothing for each level, in screen pixels.
const SMOOTH: [f32; 4] = [0., 4.5, 9., 20.];
/// Distance between the samples of a stroke, in screen pixels.
const STEP: f32 = 2.;
/// Strokes this close, in screen pixels, and this soon after each other belong
/// to the same drawing. Overlapping ones always do.
const NEAR: f32 = 40.;
const SOON: f32 = 4.;

pub fn float(p: P) -> F {
    (p.0 as f32, p.1 as f32)
}
fn dist(a: F, b: F) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}
fn turn(p: F, c: F, degrees: f32) -> F {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (x, y) = (p.0 - c.0, p.1 - c.1);
    (c.0 + x * cos - y * sin, c.1 + x * sin + y * cos)
}
/// Distance from `p` to the segment from `a` to `b`.
fn to_segment(p: F, a: F, b: F) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    let t = if len > 0. { ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len } else { 0. };
    let t = t.clamp(0., 1.);
    dist(p, (a.0 + dx * t, a.1 + dy * t))
}
/// Distance between two segments; zero when they cross.
fn between(a: F, b: F, c: F, d: F) -> f32 {
    let side = |p: F, q: F, r: F| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    if side(a, b, c) * side(a, b, d) < 0. && side(c, d, a) * side(c, d, b) < 0. {
        return 0.;
    }
    let ends = [to_segment(a, c, d), to_segment(b, c, d), to_segment(c, a, b), to_segment(d, a, b)];
    ends.into_iter().fold(f32::MAX, f32::min)
}
/// Smooths evenly spaced points. The window is the same on both sides, so the
/// line is not late and does not lean, and it closes at the ends, so they stay
/// exactly where the hand put them. The second pass gives back most of what
/// the first one takes from real curves, but not the tremor.
pub fn smooth(points: &[F], reach: f32) -> Vec<F> {
    if reach < 0.5 || points.len() < 3 {
        return points.to_vec();
    }
    let pass = |points: &[F]| -> Vec<F> {
        let last = points.len() - 1;
        (0..=last)
            .map(|i| {
                let sigma = reach.min(i.min(last - i) as f32 / 2.5);
                if sigma < 0.3 {
                    return points[i];
                }
                let far = (sigma * 2.5) as usize;
                let (mut x, mut y, mut sum) = (0., 0., 0.);
                for j in i - far..=i + far {
                    let d = (j as f32 - i as f32) / sigma;
                    let w = (-d * d / 2.).exp();
                    (x, y, sum) = (x + points[j].0 * w, y + points[j].1 * w, sum + w);
                }
                (x / sum, y / sum)
            })
            .collect()
    };
    let once = pass(points);
    let twice = pass(&once);
    once.iter().zip(&twice).map(|(a, b)| (a.0 * 2. - b.0, a.1 * 2. - b.1)).collect()
}
/// The same line with no two neighbours further apart than `step`.
fn dense(points: &[F], step: f32) -> Vec<F> {
    let mut out = vec![points[0]];
    for w in points.windows(2) {
        let n = (dist(w[0], w[1]) / step).ceil().max(1.) as usize;
        for i in 1..=n {
            let t = i as f32 / n as f32;
            out.push((w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t));
        }
    }
    out
}
/// `p` seen from `from`, on the nearest multiple of 45 degrees.
pub fn straight(from: P, p: P) -> P {
    let (x, y) = ((p.0 - from.0) as f32, (p.1 - from.1) as f32);
    let quarter = std::f32::consts::FRAC_PI_4;
    let angle = (y.atan2(x) / quarter).round() * quarter;
    let len = x * angle.cos() + y * angle.sin();
    (from.0 + (len * angle.cos()).round() as i32, from.1 + (len * angle.sin()).round() as i32)
}
fn square(from: P, p: P) -> P {
    let (x, y) = (p.0 - from.0, p.1 - from.1);
    let side = x.abs().max(y.abs());
    (from.0 + if x < 0 { -side } else { side }, from.1 + if y < 0 { -side } else { side })
}
impl Stroke {
    fn near(&self, a: F, b: F, reach: f32) -> bool {
        let reach = reach + self.width as f32 / 2.;
        match self.points[..] {
            [p] => to_segment(p, a, b) <= reach,
            _ => self.points.windows(2).any(|w| between(w[0], w[1], a, b) <= reach),
        }
    }
    /// How far `p` is from the ink. Zero on it.
    fn gap(&self, p: F) -> f32 {
        let far = match self.points[..] {
            [q] => dist(p, q),
            _ => self.points.windows(2).map(|w| to_segment(p, w[0], w[1])).fold(f32::MAX, f32::min),
        };
        (far - self.width as f32 / 2.).max(0.)
    }
    /// What is left after the eraser goes from `a` to `b`.
    fn cut(&self, a: F, b: F, radius: f32) -> Vec<Stroke> {
        if self.points.len() == 1 {
            return vec![];
        }
        let reach = radius + self.width as f32 / 2.;
        let line = dense(&self.points, (radius / 4.).clamp(0.5, 3.));
        line.split(|p| to_segment(*p, a, b) <= reach)
            .filter(|part| part.len() > 1)
            .map(|part| Stroke { points: part.to_vec(), ..self.clone() })
            .collect()
    }
}
impl Tool {
    /// Things drawn by hand, which share the same way of being edited.
    pub fn draws(self) -> bool {
        matches!(self, Tool::Pen | Tool::Arrow | Tool::Box)
    }
}
impl Mark {
    fn middle(&self) -> F {
        self.center()
    }
    /// Recalculates the box around the drawing.
    pub fn fit(&mut self) {
        let mut wide = self.width;
        let own: Vec<F> = self.points.iter().map(|p| float(*p)).collect();
        let mut all: Vec<&F> = own.iter().collect();
        if self.tool == Tool::Pen {
            wide = self.strokes.iter().map(|s| s.width).max().unwrap_or(1);
            all = self.strokes.iter().flat_map(|s| &s.points).collect();
        }
        let Some(first) = all.first() else { return };
        let (mut a, mut b) = (**first, **first);
        for p in &all {
            (a, b) = ((a.0.min(p.0), a.1.min(p.1)), (b.0.max(p.0), b.1.max(p.1)));
        }
        let pad = (wide as f32 / 2. + 6.).ceil();
        let (x, y) = ((a.0 - pad).floor() as i32, (a.1 - pad).floor() as i32);
        self.bounds = R(x, y, (b.0 + pad).ceil() as i32 - x, (b.1 + pad).ceil() as i32 - y);
    }
    fn each(&mut self, f: impl Fn(F) -> F) {
        for p in &mut self.points {
            let q = f(float(*p));
            *p = (q.0.round() as i32, q.1.round() as i32);
        }
        for s in &mut self.strokes {
            s.points.iter_mut().for_each(|p| *p = f(*p));
        }
    }
    /// Moves everything so that the box starts at `to`.
    pub fn move_to(&mut self, to: P) {
        let (dx, dy) = ((to.0 - self.bounds.0) as f32, (to.1 - self.bounds.1) as f32);
        self.each(|p| (p.0 + dx, p.1 + dy));
        (self.bounds.0, self.bounds.1) = to;
    }
    /// Scales a drawing around its middle. The lines keep their width.
    pub fn grow(&mut self, ratio: f32) {
        let c = self.middle();
        self.each(|p| (c.0 + (p.0 - c.0) * ratio, c.1 + (p.1 - c.1) * ratio));
        self.fit();
    }
    /// Takes the corner of a rectangle closest to `from` to `p`; the opposite
    /// one stays still, whatever the angle.
    pub fn stretch(&mut self, from: P, p: P, even: bool) {
        let c = self.middle();
        let (a, b) = (float(self.points[0]), float(*self.points.last().unwrap()));
        let corners = [a, (b.0, a.1), b, (a.0, b.1)].map(|q| turn(q, c, self.angle));
        let near = |i: &usize| dist(corners[*i], float(from));
        let i = (0..4).min_by(|x, y| near(x).total_cmp(&near(y))).unwrap();
        let fixed = corners[(i + 2) % 4];
        let grab = (corners[i].0 - from.0 as f32, corners[i].1 - from.1 as f32);
        let mut tip = (p.0 as f32 + grab.0, p.1 as f32 + grab.1);
        if even {
            let q = turn(tip, fixed, -self.angle);
            let at = square((0, 0), ((q.0 - fixed.0) as i32, (q.1 - fixed.1) as i32));
            tip = turn((fixed.0 + at.0 as f32, fixed.1 + at.1 as f32), fixed, self.angle);
        }
        let mid = ((fixed.0 + tip.0) / 2., (fixed.1 + tip.1) / 2.);
        let whole = |q: F| (q.0.round() as i32, q.1.round() as i32);
        self.points = vec![whole(turn(fixed, mid, -self.angle)), whole(turn(tip, mid, -self.angle))];
        self.fit();
    }
    /// Gives every line of the drawing the same look.
    pub fn dress(&mut self, ink: u32, width: i32, style: usize) {
        (self.ink, self.width, self.style) = (ink, width, style);
        for s in &mut self.strokes {
            (s.ink, s.width, s.style) = (ink, width, style);
        }
        if self.tool.draws() {
            self.fit();
        }
    }
    /// The outline as lines of the brush, already turned.
    fn lines(&self) -> Vec<Stroke> {
        let c = self.middle();
        let line = |points: Vec<F>, width: i32| Stroke { points, ink: self.ink, width, style: 0 };
        match self.tool {
            Tool::Pen => {
                let mut out = self.strokes.clone();
                if self.angle != 0. {
                    let all = out.iter_mut().flat_map(|s| &mut s.points);
                    all.for_each(|p| *p = turn(*p, c, self.angle));
                }
                out
            }
            Tool::Arrow => {
                let (shaft, heads) = self.arrow();
                let mut out = vec![line(shaft.to_vec(), self.width)];
                // The same head, now as the two lines of a V.
                out.extend(heads.iter().map(|h| line(vec![h[1], h[0], h[3]], self.width)));
                out
            }
            _ => {
                let mut q = self.corners().to_vec();
                q.push(q[0]);
                vec![line(q, self.width)]
            }
        }
    }
    fn corners(&self) -> [F; 4] {
        let (a, b) = (float(self.points[0]), float(*self.points.last().unwrap()));
        let c = self.middle();
        [a, (b.0, a.1), b, (a.0, b.1)].map(|q| if self.angle == 0. { q } else { turn(q, c, self.angle) })
    }
    /// The line and the heads: tip, one side, notch, other side.
    fn arrow(&self) -> ([F; 2], Vec<[F; 4]>) {
        let (a, b) = (float(self.points[0]), float(*self.points.last().unwrap()));
        let (len, w) = (dist(a, b), self.width as f32);
        if self.style == 2 || len < 3. {
            return ([a, b], vec![]);
        }
        let both = self.style == 1;
        let size = (w * 3. + 12.).min(len * if both { 0.45 } else { 0.8 });
        let head = |tip: F, tail: F| {
            let (x, y) = ((tail.0 - tip.0) / len, (tail.1 - tip.1) / len);
            let at = |along: f32, side: f32| {
                (tip.0 + x * along - y * side, tip.1 + y * along + x * side)
            };
            [tip, at(size, size * 0.52), at(size * 0.76, 0.), at(size, -size * 0.52)]
        };
        let end = head(b, a);
        let start = head(a, b);
        if both {
            ([start[2], end[2]], vec![end, start])
        } else {
            ([a, end[2]], vec![end])
        }
    }
    /// Paints a drawing, an arrow or a rectangle.
    pub unsafe fn draw(&self, dc: HDC, v: View) {
        let place = |q: &[F]| -> Vec<F> { q.iter().map(|p| v.at(*p)).collect() };
        // Icons are drawn on a grid of 24: that size leaves the points as they are.
        let shape = |s: &[Shape], ink: u32, w: f32| glyph(dc, 0., 0., 24., s, ink, w * v.k);
        let wide = self.width as f32;
        match self.tool {
            Tool::Pen => {
                let c = self.middle();
                for s in &self.strokes {
                    let points: Vec<F> = s
                        .points
                        .iter()
                        .map(|p| v.at(if self.angle == 0. { *p } else { turn(*p, c, self.angle) }))
                        .collect();
                    brush(dc, &points, s.ink, s.width as f32 * v.k, s.style);
                }
            }
            Tool::Arrow => {
                let (shaft, heads) = self.arrow();
                shape(&[Shape::Line(&place(&shaft))], self.ink, wide);
                for h in heads {
                    let mut q = place(&h);
                    q.push(q[0]);
                    // The outline only softens the corners.
                    shape(&[Shape::Fill(&q), Shape::Line(&q)], self.ink, wide * 0.4);
                }
            }
            Tool::Box => {
                let mut q = place(&self.corners());
                q.push(q[0]);
                match self.style {
                    1 => shape(&[Shape::Fill(&q), Shape::Line(&q)], self.ink, wide),
                    2 => shape(&[Shape::Fill(&q)], 0x6600_0000 | self.ink, wide),
                    _ => shape(&[Shape::Line(&q)], self.ink, wide),
                }
            }
            Tool::Mask => shape(&[Shape::Fill(&place(&self.corners()))], 0x10171d, wide),
            _ => {}
        }
    }
    /// A light along the lines, `extra` pixels of the screen wider than them.
    pub unsafe fn glow(&self, dc: HDC, v: View, ink: u32, extra: f32) {
        for s in self.lines() {
            let points: Vec<F> = s.points.iter().map(|p| v.at(*p)).collect();
            let wide = s.width as f32 * v.k + extra;
            let shape = match points[..] {
                [p] => Shape::Dot(p.0, p.1, wide / 2.),
                _ => Shape::Line(&points),
            };
            glyph(dc, 0., 0., 24., &[shape], ink, wide);
        }
    }
    /// Whether the line from `a` to `b`, as thick as `reach`, touches the ink.
    pub fn touched(&self, a: F, b: F, reach: f32) -> bool {
        match self.tool {
            Tool::Pen | Tool::Arrow | Tool::Box => {
                let inside = self.tool == Tool::Box && self.style > 0 && {
                    let c = self.middle();
                    let r = R::between(self.points[0], *self.points.last().unwrap());
                    [a, b].iter().any(|p| {
                        let q = turn(*p, c, -self.angle);
                        r.inside((q.0.round() as i32, q.1.round() as i32))
                    })
                };
                inside || self.lines().iter().any(|s| s.near(a, b, reach))
            }
            Tool::Text => {
                let r = self.bounds;
                let q = [(r.0, r.1), (r.0 + r.2, r.1), (r.0 + r.2, r.1 + r.3), (r.0, r.1 + r.3)].map(float);
                r.inside((a.0 as i32, a.1 as i32))
                    || (0..4).any(|i| between(q[i], q[(i + 1) % 4], a, b) <= reach)
            }
            _ => false,
        }
    }
    /// Whether `p` is on the outline, ignoring what fills it.
    pub fn edge(&self, p: F, reach: f32) -> bool {
        self.lines().iter().any(|s| s.near(p, p, reach))
    }
    /// Erases along a line. `None` when it does not touch the mark; otherwise
    /// what is left, if anything.
    fn rub(&self, a: F, b: F, radius: f32, whole: bool) -> Option<Option<Mark>> {
        if self.tool == Tool::Text && !whole || !self.touched(a, b, radius) {
            return None;
        }
        // Lines leave a drawing one by one; anything else is a single piece.
        if whole && self.tool != Tool::Pen {
            return Some(None);
        }
        // A filled rectangle has no lines to cut.
        if self.tool == Tool::Box && self.style > 0 {
            return Some(None);
        }
        let mut left = vec![];
        for s in self.lines() {
            if !s.near(a, b, radius) {
                left.push(s);
            } else if !whole {
                left.extend(s.cut(a, b, radius));
            }
        }
        Some((!left.is_empty()).then(|| self.redrawn(left)))
    }
    /// The same mark as a freehand drawing made of these lines.
    fn redrawn(&self, strokes: Vec<Stroke>) -> Mark {
        let mut m = Mark { tool: Tool::Pen, angle: 0., strokes, ..self.clone() };
        m.fit();
        m
    }
}
/// One line of a drawing taken alone. Meanwhile the drawing is up to three
/// layers: the lines below it, the line itself and the lines above.
pub struct Focus {
    /// Which line it is.
    pub line: usize,
    /// The drawing as it was.
    whole: Rc<Mark>,
    /// The line as it was, to know whether anything was done to it.
    one: Rc<Mark>,
    /// The layers that stand for the drawing.
    at: usize,
    count: usize,
}
impl Doc {
    /// Selects only the line at `p`, out of the drawing it belongs to. Needs a
    /// selection, which the first click of the two makes: quick lines that
    /// start from the same place are not a double click.
    pub unsafe fn isolate(&mut self, p: P) -> bool {
        let handle = matches!(self.grip(p), Some((_, k)) if k != DragKind::Move);
        let pen = |d: &Self| d.top(p).filter(|i| d.layers[*i].tool == Tool::Pen);
        if self.selected.is_none() || handle || pen(self).is_none() {
            return false;
        }
        self.fold();
        self.deselect();
        let Some(i) = pen(self) else { return false };
        let whole = self.layers[i].clone();
        let lines = whole.lines();
        if lines.len() < 2 {
            return self.pick(p);
        }
        // The closest one; between equals, the one on top.
        let gaps: Vec<f32> = lines.iter().map(|s| s.gap(float(p))).collect();
        let n = (0..lines.len()).rev().min_by(|a, b| gaps[*a].total_cmp(&gaps[*b])).unwrap();
        let one = Rc::new(whole.redrawn(vec![lines[n].clone()]));
        let rest = |s: &[Stroke]| (!s.is_empty()).then(|| Rc::new(whole.redrawn(s.to_vec())));
        let parts = [rest(&lines[..n]), Some(one.clone()), rest(&lines[n + 1..])];
        let parts: Vec<_> = parts.into_iter().flatten().collect();
        let count = parts.len();
        self.layers.splice(i..=i, parts);
        self.focus = Some(Focus { line: n, whole, one, at: i, count });
        let i = i + (n > 0) as usize;
        self.selected = Some(i);
        // Other layers stay still now, so the picture of them is made again.
        self.float = None;
        self.load(i);
        self.hold(p, i, DragKind::Move);
        true
    }
    /// The layers with the line taken alone back in its drawing.
    pub fn whole_layers(&self) -> Vec<Rc<Mark>> {
        let mut out = self.layers.clone();
        if let Some(f) = &self.focus {
            let parts = &self.layers[f.at..f.at + f.count];
            let whole = if parts.iter().any(|m| Rc::ptr_eq(m, &f.one)) {
                f.whole.clone()
            } else {
                Rc::new(f.whole.redrawn(parts.iter().flat_map(|m| m.lines()).collect()))
            };
            out.splice(f.at..f.at + f.count, [whole]);
        }
        out
    }
    /// Puts the line taken alone back in its drawing, and lets go of it.
    pub fn fold(&mut self) {
        if self.focus.is_some() {
            self.layers = self.whole_layers();
            self.focus = None;
            self.selected = None;
            self.float = None;
        }
    }
    /// Deletes what is selected: a whole drawing, or one line of it.
    pub unsafe fn remove(&mut self) {
        let Some(i) = self.selected.take() else { return };
        self.checkpoint();
        self.joining = None;
        self.layers.remove(i);
        if let Some(f) = &mut self.focus {
            f.count -= 1;
        }
        self.fold();
        self.render();
    }
    /// Copies the look of layer `i` to the tools, so the bar shows it.
    fn load(&mut self, i: usize) {
        let m = &self.layers[i];
        (self.ink, self.width, self.style) = match m.strokes.last() {
            Some(s) => (s.ink, s.width, s.style),
            None => (m.ink, m.width, m.style),
        };
    }
    /// Gives the selected drawing the look shown in the bar.
    pub unsafe fn restyle(&mut self) {
        let Some(i) = self.selected.filter(|i| self.layers[*i].tool.draws()) else { return };
        self.checkpoint();
        let look = (self.ink, self.width, self.style);
        Rc::make_mut(&mut self.layers[i]).dress(look.0, look.1, look.2);
        self.render();
    }
    /// Selects what is at `p`, whatever the tool, and starts to move it.
    pub unsafe fn pick(&mut self, p: P) -> bool {
        self.fold();
        let Some(i) = self.top(p) else { return false };
        let tool = self.layers[i].tool;
        if self.tool != tool {
            self.set(tool);
        }
        if !tool.draws() {
            self.start(p);
            return true;
        }
        self.joining = None;
        self.selected = Some(i);
        self.load(i);
        self.hold(p, i, DragKind::Move);
        true
    }
    pub fn hold(&mut self, p: P, i: usize, kind: DragKind) {
        self.pull = Some(Pull::new(kind, self.layers[i].angle));
        self.drag = Some((p, (*self.layers[i]).clone(), kind));
        self.float.get_or_insert_with(next_rev);
    }
    pub fn deselect(&mut self) {
        self.fold();
        self.selected = None;
        self.joining = None;
    }
    /// Follows the hand with the brush.
    pub fn trace(&mut self, p: F) {
        let Some(from) = self.raw.last().copied() else { return };
        let step = STEP * self.grain;
        let points = if self.strict {
            let whole = |q: F| (q.0.round() as i32, q.1.round() as i32);
            vec![self.raw[0], float(straight(whole(self.raw[0]), whole(p)))]
        } else {
            let n = (dist(from, p) / step) as usize;
            for i in 1..=n {
                let t = i as f32 * step / dist(from, p);
                self.raw.push((from.0 + (p.0 - from.0) * t, from.1 + (p.1 - from.1) * t));
            }
            let mut all = self.raw.clone();
            if all.last() != Some(&p) {
                all.push(p);
            }
            smooth(&all, SMOOTH[self.smoothing] / STEP)
        };
        if let Some(last) = self.layers.last_mut() {
            let mark = Rc::make_mut(last);
            mark.strokes[0].points = points;
            mark.fit();
        }
    }
    /// Adds the stroke just finished to the drawing it belongs to.
    pub fn join(&mut self) {
        let before = self.joining.replace(std::time::Instant::now());
        let n = self.layers.len();
        let Some(before) = before.filter(|_| n > 1) else { return };
        let (a, b) = (&self.layers[n - 2], &self.layers[n - 1]);
        if a.tool != Tool::Pen || a.angle != 0. {
            return;
        }
        let (r, q) = (a.bounds, b.bounds);
        let x = (r.0.max(q.0) - (r.0 + r.2).min(q.0 + q.2)).max(0);
        let y = (r.1.max(q.1) - (r.1 + r.3).min(q.1 + q.3)).max(0);
        let apart = (x as f32).hypot(y as f32);
        let began = self.began.saturating_duration_since(before).as_secs_f32();
        if apart > 0. && (apart > NEAR * self.grain || began > SOON) {
            return;
        }
        let new = self.layers.pop().unwrap();
        let mark = Rc::make_mut(self.layers.last_mut().unwrap());
        mark.strokes.extend(new.strokes.iter().cloned());
        mark.fit();
    }
    /// Whether the selected drawing has more than one line.
    pub fn joined(&self) -> bool {
        self.selected.is_some_and(|i| self.layers[i].strokes.len() > 1)
    }
    /// Turns each line of the selected drawing into a drawing of its own.
    pub unsafe fn split_up(&mut self) {
        let Some(i) = self.selected.filter(|_| self.joined()) else { return };
        self.checkpoint();
        let m = self.layers[i].clone();
        let parts = m.lines().into_iter().map(|s| Rc::new(m.redrawn(vec![s])));
        self.layers.splice(i..=i, parts.collect::<Vec<_>>());
        self.deselect();
        self.render();
    }
    /// Erases along the way the mouse made, not only where it stopped: a fast
    /// movement leaves no gaps. The whole gesture is one step to undo.
    pub unsafe fn erase(&mut self, a: P, b: P) {
        let radius = self.rubber as f32 / 2.;
        let mut changed = false;
        let mut next = Vec::with_capacity(self.layers.len());
        for l in &self.layers {
            match l.rub(float(a), float(b), radius, self.whole) {
                None => next.push(l.clone()),
                Some(left) => {
                    changed = true;
                    next.extend(left.map(Rc::new));
                }
            }
        }
        if changed {
            if !self.text_moved {
                self.checkpoint();
                self.text_moved = true;
            }
            self.layers = next;
            self.render();
        }
    }
    /// Width of the brush or of the eraser, whichever is in use.
    pub fn tool_size(&self) -> i32 {
        if self.tool == Tool::Eraser { self.rubber } else { self.width }
    }
    pub unsafe fn resize_tool(&mut self, n: i32) {
        if self.tool == Tool::Eraser {
            self.rubber = n.clamp(4, 100);
            return;
        }
        self.width = n.clamp(1, 100);
        let Some(i) = self.selected.filter(|i| self.layers[*i].tool.draws()) else { return };
        // Notches on the same drawing within 700 ms are one undo step.
        let now = std::time::Instant::now();
        let same = self.wheel.is_some_and(|(j, at)| j == i && now.duration_since(at).as_millis() < 700);
        if !same {
            self.checkpoint();
        }
        self.wheel = Some((i, now));
        // Only the width changes; ink and style of each line stay as they are.
        let mark = Rc::make_mut(&mut self.layers[i]);
        mark.width = self.width;
        mark.strokes.iter_mut().for_each(|s| s.width = self.width);
        mark.fit();
        self.render();
    }
    /// Smallest size of the tool in use.
    pub fn least(&self) -> i32 {
        if self.tool == Tool::Eraser { 4 } else { 1 }
    }
    /// One more step of the size slider. What is selected follows it on the
    /// screen; the document follows on release, as one step to undo.
    pub fn size_to(&mut self, n: i32) {
        let n = n.clamp(self.least(), 100);
        if n == self.tool_size() {
            return;
        }
        if self.tool == Tool::Eraser {
            self.rubber = n;
            return;
        }
        self.width = n;
        let Some(i) = self.selected.filter(|i| self.layers[*i].tool.draws()) else { return };
        if self.sizing != Some(true) {
            self.checkpoint();
            self.sizing = Some(true);
        }
        let mark = Rc::make_mut(&mut self.layers[i]);
        mark.width = n;
        mark.strokes.iter_mut().for_each(|s| s.width = n);
        mark.fit();
        self.float.get_or_insert_with(next_rev);
    }
    pub unsafe fn size_end(&mut self) {
        if self.sizing.take() == Some(true) {
            let float = self.float;
            self.render();
            self.float = float;
        }
    }
    /// Continues a drag with the mouse at `p` on the screen.
    pub unsafe fn drag_to(&mut self, p: P, v: R) {
        let drawing = matches!(self.drag, Some((_, _, DragKind::Draw)));
        if drawing && self.tool == Tool::Pen {
            // Between pixels when the capture is reduced: whole ones would shake.
            let at = |n: i32, size: i32, view: i32| (n as f32 + 0.5) * size as f32 / view as f32 - 0.5;
            self.trace((at(p.0 - v.0, self.base.w, v.2), at(p.1 - v.1, self.base.h, v.3)));
        } else if drawing || self.tool == Tool::Text {
            self.motion(self.pixel(p, v));
        } else {
            self.motion(self.free(p, v));
        }
    }
    pub fn brush_prefs(&self) -> String {
        format!("{} {}", self.smoothing, self.whole as u8)
    }
    pub fn load_brush(&mut self, text: &str) {
        let mut n = text.split_whitespace().map(|x| x.parse().unwrap_or(0usize));
        self.smoothing = n.next().filter(|n| *n < SMOOTH.len()).unwrap_or(2);
        self.whole = n.next() == Some(1);
    }
    /// End of the constrained arrow or rectangle, with Shift held.
    pub fn exact(&self, tool: Tool, from: P, p: P) -> P {
        match (self.strict, tool) {
            (true, Tool::Arrow) => straight(from, p),
            (true, Tool::Box) => square(from, p),
            _ => p,
        }
    }
}
