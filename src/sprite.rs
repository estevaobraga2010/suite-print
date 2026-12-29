//! Inserted pictures. The document gets the best quality GDI+ can give, kept in
//! memory at the size in use; while a picture moves it is drawn here instead,
//! straight from smaller copies, fast enough for every screen refresh.
use super::*;
use surface::blend;

const PARGB: i32 = 0xe200b; // PixelFormat32bppPARGB
/// Bits of width, height, angle and of the fraction of the centre.
type Fit = ([u32; 5], Surface, P);
pub struct Image {
    raw: *mut gp::GpImage,
    pub w: i32,
    pub h: i32,
    /// Copies with premultiplied alpha, each half the size of the one before.
    levels: Vec<Surface>,
    /// No transparent pixel: the shadow can follow the rectangle.
    pub solid: bool,
    fit: RefCell<Option<Fit>>,
}
impl Drop for Image {
    fn drop(&mut self) {
        unsafe {
            gp::GdipDisposeImage(self.raw);
        }
    }
}
impl Image {
    pub unsafe fn open(path: &Path) -> Option<Self> {
        // From a copy in memory: GDI+ keeps a file it opened locked for as long as
        // the picture lives, clones included.
        Self::read(&fs::read(path).ok()?)
    }
    pub unsafe fn read(data: &[u8]) -> Option<Self> {
        let stream = SHCreateMemStream(data.as_ptr(), data.len() as u32);
        if stream.is_null() {
            return None;
        }
        let mut im = null_mut();
        let failed = gp::GdipLoadImageFromStream(stream.cast(), &mut im) != 0;
        // IUnknown::Release, the third function of any COM object.
        type Release = unsafe extern "system" fn(*mut std::ffi::c_void) -> u32;
        let release: Release = std::mem::transmute(*(*stream.cast::<*const *const std::ffi::c_void>()).add(2));
        release(stream.cast());
        if failed {
            return None;
        }
        // Turn it upright first: width and height must be the shown ones.
        let turn = Self::orientation(im);
        if turn != 0 {
            gp::GdipImageRotateFlip(im, turn);
        }
        let (mut w, mut h) = (0, 0);
        gp::GdipGetImageWidth(im, &mut w);
        gp::GdipGetImageHeight(im, &mut h);
        let mut clone = null_mut();
        let ok = w > 0
            && h > 0
            && w as u64 * h as u64 <= 100_000_000
            && gp::GdipCloneBitmapAreaI(0, 0, w as i32, h as i32, 0x26200a, im.cast(), &mut clone)
                == 0;
        gp::GdipDisposeImage(im);
        if !ok {
            return None;
        }
        let mut image = Image {
            raw: clone.cast(),
            w: w as i32,
            h: h as i32,
            levels: vec![],
            solid: true,
            fit: RefCell::new(None),
        };
        image.shrink().then_some(image)
    }
    /// The flip or turn that undoes the EXIF orientation tag; 0 when there is none.
    pub(crate) unsafe fn orientation(im: *mut gp::GpImage) -> i32 {
        let mut size = 0;
        if gp::GdipGetPropertyItemSize(im, gp::PropertyTagOrientation, &mut size) != 0 || size < 8 {
            return 0;
        }
        // u64 keeps the buffer aligned for the header that starts it.
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let item = buf.as_mut_ptr().cast::<gp::PropertyItem>();
        if gp::GdipGetPropertyItem(im, gp::PropertyTagOrientation, size, item) != 0 {
            return 0;
        }
        let item = &*item;
        // Type 3 is SHORT.
        if item.r#type != 3 || item.length < 2 || item.value.is_null() {
            return 0;
        }
        match (item.value as *const u16).read_unaligned() {
            2 => 4,
            3 => 2,
            4 => 6,
            5 => 5,
            6 => 1,
            7 => 7,
            8 => 3,
            _ => 0,
        }
    }
    unsafe fn shrink(&mut self) -> bool {
        const MAX: i32 = 2048;
        let all = gp::Rect { X: 0, Y: 0, Width: self.w, Height: self.h };
        let mut data: gp::BitmapData = zeroed();
        if gp::GdipBitmapLockBits(self.raw.cast(), &all, 1, PARGB, &mut data) != 0 {
            return false;
        }
        let stride = data.Stride as usize / 4;
        let src = std::slice::from_raw_parts(data.Scan0 as *const u32, stride * self.h as usize);
        self.solid = src
            .chunks_exact(stride)
            .all(|row| row[..self.w as usize].iter().all(|p| p >> 24 == 255));
        let first = if self.w.max(self.h) > MAX {
            half(src, stride, self.w, self.h)
        } else {
            Surface::new(self.w, self.h).map(|mut s| {
                let w = self.w as usize;
                for (to, from) in s.pixels().chunks_exact_mut(w).zip(src.chunks_exact(stride)) {
                    to.copy_from_slice(&from[..w]);
                }
                s
            })
        };
        gp::GdipBitmapUnlockBits(self.raw.cast(), &mut data);
        let Some(mut last) = first else { return false };
        while last.w.min(last.h) > 32 {
            let Some(next) = half(last.view(), last.w as usize, last.w, last.h) else {
                return false;
            };
            // Above the limit a level only serves to make the next one.
            let old = std::mem::replace(&mut last, next);
            if old.w.max(old.h) <= MAX {
                self.levels.push(old);
            }
        }
        self.levels.push(last);
        true
    }
    /// Smallest copy with at least `w` pixels across.
    fn level(&self, w: f32) -> &Surface {
        let fits = self.levels.iter().rev().find(|s| s.w as f32 >= w);
        fits.unwrap_or(&self.levels[0])
    }
    /// Draws into the document. Drawing again at the same size only copies pixels.
    pub unsafe fn draw_rotated(&self, dc: HDC, cx: f32, cy: f32, w: f32, h: f32, angle: f32) {
        let key = [w, h, angle, cx - cx.floor(), cy - cy.floor()].map(f32::to_bits);
        let mut fit = self.fit.borrow_mut();
        if fit.as_ref().is_none_or(|f| f.0 != key) {
            let (s, c) = angle.to_radians().sin_cos();
            let hx = (((w * c).abs() + (h * s).abs()) / 2.) as i32 + 3;
            let hy = (((w * s).abs() + (h * c).abs()) / 2.) as i32 + 3;
            *fit = None;
            if hx as i64 * (hy as i64) < 6_000_000 {
                if let Some(s) = Surface::new(hx * 2 + 1, hy * 2 + 1) {
                    let mut bmp = null_mut();
                    let mut g = null_mut();
                    let row = s.w * 4;
                    if gp::GdipCreateBitmapFromScan0(s.w, s.h, row, PARGB, s.bits.cast(), &mut bmp) == 0 {
                        if gp::GdipGetImageGraphicsContext(bmp.cast(), &mut g) == 0 {
                            let (x, y) = (hx as f32 + cx - cx.floor(), hy as f32 + cy - cy.floor());
                            self.place(g, x, y, w, h, angle);
                        }
                        gp::GdipDisposeImage(bmp.cast());
                        *fit = Some((key, s, (hx, hy)));
                    }
                }
            }
        }
        if let Some((_, s, (hx, hy))) = fit.as_ref() {
            let mode = BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: 1,
            };
            let (x, y) = (cx.floor() as i32 - hx, cy.floor() as i32 - hy);
            GdiAlphaBlend(dc, x, y, s.w, s.h, s.dc, 0, 0, s.w, s.h, mode);
        } else {
            let mut g = null_mut();
            if gp::GdipCreateFromHDC(dc, &mut g) == 0 {
                self.place(g, cx, cy, w, h, angle);
            }
        }
    }
    /// Best quality scaling. Deletes `g`.
    unsafe fn place(&self, g: *mut gp::GpGraphics, cx: f32, cy: f32, w: f32, h: f32, angle: f32) {
        gp::GdipSetInterpolationMode(g, 7);
        gp::GdipSetSmoothingMode(g, 4);
        // Twice the final size loses nothing and is much quicker than a whole photo.
        let small = self.levels.iter().rev();
        let small = small.clone().find(|s| s.w as f32 >= w * 2. && s.h as f32 >= h * 2.);
        let mut copy = null_mut();
        if let Some(s) = small.filter(|s| s.w < self.w) {
            gp::GdipCreateBitmapFromScan0(s.w, s.h, s.w * 4, PARGB, s.bits.cast(), &mut copy);
        }
        let source = if copy.is_null() { self.raw } else { copy.cast() };
        let (mut x, mut y) = (cx - w / 2., cy - h / 2.);
        if angle.abs() > 0.01 {
            gp::GdipTranslateWorldTransform(g, cx, cy, 0);
            gp::GdipRotateWorldTransform(g, angle, 0);
            (x, y) = (-w / 2., -h / 2.);
        }
        let (w, h) = (w.round().max(1.) as i32, h.round().max(1.) as i32);
        gp::GdipDrawImageRectI(g, source, x.round() as i32, y.round() as i32, w, h);
        if !copy.is_null() {
            gp::GdipDisposeImage(copy.cast());
        }
        gp::GdipDeleteGraphics(g);
    }
}
unsafe fn half(src: &[u32], stride: usize, w: i32, h: i32) -> Option<Surface> {
    let mut out = Surface::new((w / 2).max(1), (h / 2).max(1))?;
    let width = out.w as usize;
    for (y, line) in out.pixels().chunks_exact_mut(width).enumerate() {
        let a = &src[(y * 2).min(h as usize - 1) * stride..][..w as usize];
        let b = &src[(y * 2 + 1).min(h as usize - 1) * stride..][..w as usize];
        for (x, p) in line.iter_mut().enumerate() {
            let (l, r) = (x * 2, (x * 2 + 1).min(w as usize - 1));
            const M: u32 = 0x00ff_00ff;
            let sum = |s: u32| {
                (a[l] >> s & M) + (a[r] >> s & M) + (b[l] >> s & M) + (b[r] >> s & M) + 0x0002_0002
            };
            *p = sum(0) >> 2 & M | (sum(8) >> 2 & M) << 8;
        }
    }
    Some(out)
}
/// Where a picture is on the screen, in pixels and degrees.
#[derive(Clone, Copy)]
pub struct Spot {
    pub cx: f32,
    pub cy: f32,
    pub w: f32,
    pub h: f32,
    pub angle: f32,
}
impl Spot {
    /// Pixels that can change, `extra` around the picture, inside `clip`.
    fn reach(&self, extra: f32, clip: R) -> R {
        let (s, c) = self.angle.to_radians().sin_cos();
        let x = ((self.w * c).abs() + (self.h * s).abs()) / 2. + extra + 1.;
        let y = ((self.w * s).abs() + (self.h * c).abs()) / 2. + extra + 1.;
        let (l, t) = (((self.cx - x) as i32).max(clip.0), ((self.cy - y) as i32).max(clip.1));
        let r = ((self.cx + x) as i32 + 1).min(clip.0 + clip.2);
        let b = ((self.cy + y) as i32 + 1).min(clip.1 + clip.3);
        R(l, t, (r - l).max(0), (b - t).max(0))
    }
}
fn inside(out: &Surface, clip: R) -> R {
    let (l, t) = (clip.0.max(0), clip.1.max(0));
    let (r, b) = ((clip.0 + clip.2).min(out.w), (clip.1 + clip.3).min(out.h));
    R(l, t, (r - l).max(0), (b - t).max(0))
}
/// Runs `row(y, pixels)` for the rows of `area`, on a few threads when it is large.
fn rows(out: &mut Surface, area: R, row: impl Fn(i32, &mut [u32]) + Sync) {
    if area.2 <= 0 || area.3 <= 0 {
        return;
    }
    let width = out.w as usize;
    let all = unsafe { out.pixels() };
    let lines = &mut all[area.1 as usize * width..][..area.3 as usize * width];
    let span = area.0 as usize..(area.0 + area.2) as usize;
    let work = |top: i32, part: &mut [u32]| {
        for (i, line) in part.chunks_exact_mut(width).enumerate() {
            row(top + i as i32, &mut line[span.clone()]);
        }
    };
    let parts = if area.2 * area.3 > 60_000 { 4 } else { 1 };
    let each = (area.3 as usize).div_ceil(parts);
    std::thread::scope(|s| {
        let mut chunks = lines.chunks_mut(each * width).enumerate();
        let first = chunks.next();
        for (i, part) in chunks {
            let work = &work;
            s.spawn(move || work(area.1 + (i * each) as i32, part));
        }
        if let Some((_, part)) = first {
            work(area.1, part);
        }
    });
}
/// Soft shadow around the picture, `spread` pixels wide.
pub unsafe fn shadow(out: &mut Surface, clip: R, at: Spot, spread: f32, alpha: f32) {
    let below = Spot { cy: at.cy + spread * 0.3, ..at };
    let area = below.reach(spread, inside(out, clip));
    let (s, c) = at.angle.to_radians().sin_cos();
    let (hw, hh, drop) = (at.w / 2., at.h / 2., spread * 0.3);
    rows(out, area, |y, line| {
        let dy = y as f32 + 0.5 - at.cy;
        for (i, p) in line.iter_mut().enumerate() {
            let dx = (area.0 + i as i32) as f32 + 0.5 - at.cx;
            let (lx, ly) = (dx * c + dy * s, dy * c - dx * s);
            if lx.abs() < hw - 1. && ly.abs() < hh - 1. {
                continue; // covered by the picture
            }
            let lower = dy - drop;
            let (lx, ly) = (dx * c + lower * s, lower * c - dx * s);
            let far = (lx.abs() - hw).max(0.).hypot((ly.abs() - hh).max(0.));
            let k = (1. - far / spread).max(0.);
            *p = blend(*p, 0, (k * k * alpha * 256.) as u32);
        }
    });
}
/// Draws the picture at any position, size and angle, with smooth edges.
pub unsafe fn stamp(out: &mut Surface, clip: R, image: &Image, at: Spot, alpha: f32) {
    let src = image.level(at.w);
    let area = at.reach(0., inside(out, clip));
    let (s, c) = at.angle.to_radians().sin_cos();
    let (kx, ky) = (src.w as f32 / at.w, src.h as f32 / at.h);
    let (hw, hh) = (at.w / 2., at.h / 2.);
    let (mx, my) = ((src.w - 1) as f32, (src.h - 1) as f32);
    let (sw, sh) = (src.w as usize, src.h as usize);
    let data = src.view();
    let alpha = alpha.clamp(0., 1.) * 256.;
    rows(out, area, |y, line| {
        let dy = y as f32 + 0.5 - at.cy;
        for (i, p) in line.iter_mut().enumerate() {
            let dx = (area.0 + i as i32) as f32 + 0.5 - at.cx;
            let (lx, ly) = (dx * c + dy * s, dy * c - dx * s);
            let (ex, ey) = (hw - lx.abs() + 0.5, hh - ly.abs() + 0.5);
            if ex <= 0. || ey <= 0. {
                continue;
            }
            let u = ((lx + hw) * kx - 0.5).clamp(0., mx);
            let v = ((ly + hh) * ky - 0.5).clamp(0., my);
            let (x0, y0) = (u as usize, v as usize);
            let (x1, y1) = ((x0 + 1).min(sw - 1), (y0 + 1).min(sh - 1));
            let (fx, fy) = (((u - x0 as f32) * 256.) as u32, ((v - y0 as f32) * 256.) as u32);
            let top = blend(data[y0 * sw + x0], data[y0 * sw + x1], fx);
            let low = blend(data[y1 * sw + x0], data[y1 * sw + x1], fx);
            let mut q = blend(top, low, fy);
            let k = (ex.min(1.) * ey.min(1.) * alpha) as u32;
            if k < 256 {
                q = blend(0, q, k);
            }
            let a = q >> 24;
            *p = if a == 255 { q } else { q + blend(*p, 0, a + (a >> 7)) };
        }
    });
}
/// Copies of `src` for `zoomed`, each half the size of the one before, down to the
/// first below `least` pixels across.
pub unsafe fn halves(src: &Surface, least: f32) -> Vec<Surface> {
    let mut out: Vec<Surface> = vec![];
    loop {
        let last = out.last().unwrap_or(src);
        if (last.w as f32) < least || last.w.min(last.h) < 32 {
            return out;
        }
        let Some(next) = half(last.view(), last.w as usize, last.w, last.h) else { return out };
        out.push(next);
    }
}
/// The opaque `src` at a fractional place and size, for a view in movement.
pub unsafe fn zoomed(out: &mut Surface, clip: R, src: &Surface, at: Spot) {
    let area = at.reach(0., inside(out, clip));
    let (left, top) = (at.cx - at.w / 2., at.cy - at.h / 2.);
    let (kx, ky) = (src.w as f32 / at.w, src.h as f32 / at.h);
    let (sw, sh) = (src.w as usize, src.h as usize);
    let data = src.view();
    // The same columns serve every row: where to read, how much of the next
    // pixel, and how much of the picture there is at the edge.
    let cols: Vec<(u32, u32, u32)> = (0..area.2)
        .map(|i| {
            let x = (area.0 + i) as f32 + 0.5;
            let u = ((x - left) * kx - 0.5).clamp(0., (sw - 1) as f32);
            let edge = ((x - left).min(left + at.w - x) + 0.5).clamp(0., 1.);
            (u as u32, (u.fract() * 256.) as u32, (edge * 256.) as u32)
        })
        .collect();
    rows(out, area, |y, line| {
        let y = y as f32 + 0.5;
        let v = ((y - top) * ky - 0.5).clamp(0., (sh - 1) as f32);
        let edge = (((y - top).min(top + at.h - y) + 0.5).clamp(0., 1.) * 256.) as u32;
        let (y0, fy) = (v as usize, (v.fract() * 256.) as u32);
        let (a, b) = (&data[y0 * sw..][..sw], &data[(y0 + 1).min(sh - 1) * sw..][..sw]);
        for (p, &(x0, fx, cover)) in line.iter_mut().zip(&cols) {
            let (x0, x1) = (x0 as usize, (x0 as usize + 1).min(sw - 1));
            let q = blend(blend(a[x0], a[x1], fx), blend(b[x0], b[x1], fx), fy);
            let k = cover * edge >> 8;
            *p = if k >= 256 { q } else { blend(*p, q, k) };
        }
    });
}
/// Puts back what is above the picture. `pair` is the same drawing made over
/// black and over white: the difference tells how much shows through.
pub unsafe fn cover(out: &mut Surface, clip: R, pair: &(Surface, Surface), top: i32) {
    let area = inside(out, clip);
    let width = pair.0.w as usize;
    let (black, white) = (pair.0.view(), pair.1.view());
    rows(out, area, |y, line| {
        let from = (y - top) as usize * width + area.0 as usize;
        let n = line.len();
        for ((p, b), w) in line.iter_mut().zip(&black[from..][..n]).zip(&white[from..][..n]) {
            let (b, w) = (b & 0xff_ffff, w & 0xff_ffff);
            if b == 0 && w == 0xff_ffff {
                continue;
            }
            let mut q = 0;
            for s in [0, 8, 16] {
                let (d, b, w) = (*p >> s & 255, b >> s & 255, w >> s & 255);
                q |= (b + d * w.saturating_sub(b) / 255).min(255) << s;
            }
            *p = q;
        }
    });
}
