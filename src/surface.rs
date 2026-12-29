use super::*;
use windows_sys::Win32::{
    Graphics::GdiPlus as gp,
    System::{DataExchange::*, Memory::*},
};
pub use crate::text::*;
pub type P = (i32, i32);
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct R(pub i32, pub i32, pub i32, pub i32);
impl R {
    pub fn win(self) -> RECT {
        RECT {
            left: self.0,
            top: self.1,
            right: self.0 + self.2,
            bottom: self.1 + self.3,
        }
    }
    pub fn inside(self, p: P) -> bool {
        p.0 >= self.0 && p.1 >= self.1 && p.0 < self.0 + self.2 && p.1 < self.1 + self.3
    }
    pub fn between(a: P, b: P) -> Self {
        R(
            a.0.min(b.0),
            a.1.min(b.1),
            (a.0 - b.0).abs(),
            (a.1 - b.1).abs(),
        )
    }
    pub fn source(self, view: R, w: i32, h: i32) -> Self {
        let x = ((self.0 - view.0) * w / view.2).clamp(0, w);
        let y = ((self.1 - view.1) * h / view.3).clamp(0, h);
        let right = (((self.0 + self.2 - view.0) * w + view.2 - 1) / view.2).clamp(x, w);
        let bottom = (((self.1 + self.3 - view.1) * h + view.3 - 1) / view.3).clamp(y, h);
        R(x, y, right - x, bottom - y)
    }
}
pub fn rect(r: RECT) -> R {
    R(r.left, r.top, r.right - r.left, r.bottom - r.top)
}
pub fn bgr(c: u32) -> u32 {
    c.swap_bytes() >> 8
}
pub struct Surface {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    pub bits: *mut u32,
    pub w: i32,
    pub h: i32,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
impl Surface {
    pub unsafe fn new(w: i32, h: i32) -> Option<Self> {
        if w <= 0 || h <= 0 || w > 32768 || h > 32768 || w as i64 * h as i64 > 100_000_000 {
            return None;
        }
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as _;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() {
            DeleteDC(dc);
            return None;
        }
        let old = SelectObject(dc, bmp);
        SetBkMode(dc, TRANSPARENT as _);
        Some(Self {
            dc,
            bmp,
            old,
            bits: bits.cast(),
            w,
            h,
        })
    }
    pub unsafe fn pixels(&mut self) -> &mut [u32] {
        GdiFlush();
        std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize)
    }
    /// The pixels, to be read from any thread.
    pub fn view(&self) -> &[u32] {
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts(self.bits, (self.w * self.h) as usize)
        }
    }
    /// Mixes black over everything; `alpha` from 0 to 255.
    pub unsafe fn dim(&mut self, alpha: u8) {
        let keep = 256 - (alpha as u32 * 256 + 127) / 255;
        for p in self.pixels() {
            let rb = (*p & 0x00ff_00ff) * keep >> 8 & 0x00ff_00ff;
            let g = (*p & 0x0000_ff00) * keep >> 8 & 0x0000_ff00;
            *p = rb | g;
        }
    }
    pub unsafe fn black(&mut self) -> bool {
        let m = ((self.w * self.h / 10000) as usize).max(1);
        self.pixels()
            .iter()
            .filter(|p| **p & 0xfcfcfc != 0)
            .take(m)
            .count()
            < m
    }
    pub unsafe fn crop(&self, r: R) -> Option<Self> {
        let s = Self::new(r.2, r.3)?;
        (BitBlt(s.dc, 0, 0, r.2, r.3, self.dc, r.0, r.1, SRCCOPY) != 0).then_some(s)
    }
    pub unsafe fn draw(&self, dc: HDC, r: R) {
        if (r.2, r.3) == (self.w, self.h) {
            BitBlt(dc, r.0, r.1, r.2, r.3, self.dc, 0, 0, SRCCOPY);
        } else {
            SetStretchBltMode(dc, HALFTONE);
            SetBrushOrgEx(dc, 0, 0, null_mut());
            StretchBlt(
                dc, r.0, r.1, r.2, r.3, self.dc, 0, 0, self.w, self.h, SRCCOPY,
            );
        }
    }
    pub unsafe fn save(&self, path: &Path) -> bool {
        GdiFlush();
        let mut bmp = null_mut();
        if gp::GdipCreateBitmapFromScan0(
            self.w,
            self.h,
            self.w * 4,
            0x22009,
            self.bits.cast(),
            &mut bmp,
        ) != 0
        {
            return false;
        }
        let png = windows_sys::core::GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
        let result = gp::GdipSaveImageToFile(
            bmp.cast(),
            wide(&path.to_string_lossy()).as_ptr(),
            &png,
            null(),
        ) == 0;
        gp::GdipDisposeImage(bmp.cast());
        result
    }
    pub unsafe fn copy(&mut self, hwnd: HWND) -> bool {
        let size = size_of::<BITMAPINFOHEADER>();
        let mem = GlobalAlloc(GMEM_MOVEABLE, size + (self.w * self.h * 4) as usize);
        if mem.is_null() {
            return false;
        }
        let dest = GlobalLock(mem).cast::<u8>();
        if dest.is_null() {
            GlobalFree(mem);
            return false;
        }
        let mut hdr: BITMAPINFOHEADER = zeroed();
        hdr.biSize = size as u32;
        hdr.biWidth = self.w;
        hdr.biHeight = self.h;
        hdr.biBitCount = 32;
        hdr.biPlanes = 1;
        dest.cast::<BITMAPINFOHEADER>().write(hdr);
        let width = self.w as usize;
        for (i, row) in self.pixels().chunks_exact(width).rev().enumerate() {
            let target =
                std::slice::from_raw_parts_mut(dest.add(size).cast::<u32>().add(i * width), width);
            for (d, s) in target.iter_mut().zip(row) {
                *d = *s | 0xff000000;
            }
        }
        GlobalUnlock(mem);
        if OpenClipboard(hwnd) != 0 {
            let ok = EmptyClipboard() != 0 && !SetClipboardData(8, mem).is_null();
            CloseClipboard();
            if ok {
                return true;
            }
        }
        GlobalFree(mem);
        false
    }
}
pub unsafe fn fill(dc: HDC, r: R, c: u32) {
    let b = CreateSolidBrush(bgr(c));
    FillRect(dc, &r.win(), b);
    DeleteObject(b);
}
/// Copies `r` from `dc`, to be used later as a layer or as what is under it.
pub unsafe fn grab(dc: HDC, r: R) -> Option<Surface> {
    let s = Surface::new(r.2, r.3)?;
    BitBlt(s.dc, 0, 0, r.2, r.3, dc, r.0, r.1, SRCCOPY);
    Some(s)
}
/// How a layer is placed for one frame. `origin` is the fixed point of the
/// scale, as a fraction of the layer.
#[derive(Clone, Copy)]
pub struct Pose {
    pub scale: f32,
    pub origin: (f32, f32),
    pub shift: (f32, f32),
    pub alpha: f32,
}
/// Moves each colour of `a` towards `b`; `t` goes from 0 to 256.
#[inline(always)]
pub fn blend(a: u32, b: u32, t: u32) -> u32 {
    const M: u32 = 0x00ff_00ff;
    let n = 256 - t;
    let rb = ((a & M) * n + (b & M) * t) >> 8 & M;
    let ag = ((a >> 8 & M) * n + (b >> 8 & M) * t) & !M;
    rb | ag
}
/// Draws `layer` over `under`, scaled, moved and faded like a CSS transform.
/// Working on finished pixels keeps text steady instead of re-hinting it, and
/// doing it here is several times faster than GDI+.
/// A `radius` above zero cuts the corners.
pub unsafe fn compose(dc: HDC, r: R, layer: &Surface, under: &Surface, pose: Pose, radius: i32) {
    let mx = pose.shift.0.abs().ceil() as i32;
    let my = pose.shift.1.abs().ceil() as i32;
    let all = R(r.0 - mx, r.1 - my, r.2 + mx * 2, r.3 + my * 2);
    let Some(mut out) = grab(dc, all) else { return };
    under.draw(out.dc, R(mx, my, r.2, r.3));
    GdiFlush();
    let src = std::slice::from_raw_parts(layer.bits, (layer.w * layer.h) as usize);
    let (w, h) = (r.2 as f32 * pose.scale, r.3 as f32 * pose.scale);
    let x = mx as f32 + (r.2 as f32 - w) * pose.origin.0 + pose.shift.0;
    let y = my as f32 + (r.3 as f32 - h) * pose.origin.1 + pose.shift.1;
    // Source pixels, weight (0..256) and coverage of each output row or column.
    let axis = |len: i32, from: f32, size: f32, src: i32| -> Vec<(usize, usize, u32, f32)> {
        (0..len)
            .map(|i| {
                let at = i as f32;
                let cover = ((at + 1.).min(from + size) - at.max(from)).clamp(0., 1.);
                let v = ((at + 0.5 - from) / pose.scale - 0.5).clamp(0., (src - 1) as f32);
                let low = v as i32;
                (low as usize, (low + 1).min(src - 1) as usize, ((v - low as f32) * 256.) as u32, cover)
            })
            .collect()
    };
    let columns = axis(all.2, x, w, layer.w);
    let rows = axis(all.3, y, h, layer.h);
    let alpha = pose.alpha.clamp(0., 1.) * 256.;
    let (rad, stride) = (radius as f32, layer.w as usize);
    let width = all.2 as usize;
    for (j, (line, row)) in out.pixels().chunks_exact_mut(width).zip(&rows).enumerate() {
        if row.3 <= 0. {
            continue;
        }
        let top = &src[row.0 * stride..][..stride];
        let low = &src[row.1 * stride..][..stride];
        let cy = j as f32 + 0.5 - y;
        let dy = (rad - cy).max(cy - (h - rad)).max(0.);
        for (i, (p, col)) in line.iter_mut().zip(&columns).enumerate() {
            let mut cover = row.3 * col.3;
            if dy > 0. {
                let cx = i as f32 + 0.5 - x;
                let dx = (rad - cx).max(cx - (w - rad));
                if dx > 0. {
                    cover *= (rad - dx.hypot(dy) + 0.5).clamp(0., 1.);
                }
            }
            let t = (cover * alpha) as u32;
            if t > 0 {
                let a = blend(top[col.0], top[col.1], col.2);
                let b = blend(low[col.0], low[col.1], col.2);
                *p = blend(*p, blend(a, b, row.2), t);
            }
        }
    }
    out.draw(dc, all);
}
pub unsafe fn round_argb(dc: HDC, r: R, radius: i32, fill_argb: u32, edge_argb: u32) {
    let f = (r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32);
    round_f(dc, f, radius as f32, fill_argb, edge_argb)
}
/// Rounded rectangle at fractional coordinates, so moving parts glide.
pub unsafe fn round_f(
    dc: HDC,
    r: (f32, f32, f32, f32),
    radius: f32,
    fill_argb: u32,
    edge_argb: u32,
) {
    if r.2 <= 0.0 || r.3 <= 0.0 || (fill_argb | edge_argb) >> 24 == 0 {
        return;
    }
    let mut g = null_mut();
    if gp::GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    gp::GdipSetSmoothingMode(g, 4);
    gp::GdipSetPixelOffsetMode(g, 4);
    let mut p = null_mut();
    if gp::GdipCreatePath(0, &mut p) == 0 {
        let has_edge = edge_argb >> 24 != 0;
        let x = r.0;
        let y = r.1;
        let w = if has_edge { (r.2 - 1.0).max(1.0) } else { r.2 };
        let h = if has_edge { (r.3 - 1.0).max(1.0) } else { r.3 };
        let d = (radius * 2.0).max(0.0).min(w.min(h));
        if d >= 2.0 {
            gp::GdipAddPathArc(p, x, y, d, d, 180.0, 90.0);
            gp::GdipAddPathArc(p, x + w - d, y, d, d, 270.0, 90.0);
            gp::GdipAddPathArc(p, x + w - d, y + h - d, d, d, 0.0, 90.0);
            gp::GdipAddPathArc(p, x, y + h - d, d, d, 90.0, 90.0);
        } else {
            gp::GdipAddPathLine(p, x, y, x + w, y);
            gp::GdipAddPathLine(p, x + w, y, x + w, y + h);
            gp::GdipAddPathLine(p, x + w, y + h, x, y + h);
        }
        gp::GdipClosePathFigure(p);
        if fill_argb >> 24 != 0 {
            let mut brush = null_mut();
            if gp::GdipCreateSolidFill(fill_argb, &mut brush) == 0 {
                gp::GdipFillPath(g, brush.cast(), p);
                gp::GdipDeleteBrush(brush.cast());
            }
        }
        if has_edge {
            let mut pen = null_mut();
            if gp::GdipCreatePen1(edge_argb, 1.0, 2, &mut pen) == 0 {
                gp::GdipDrawPath(g, pen, p);
                gp::GdipDeletePen(pen);
            }
        }
        gp::GdipDeletePath(p);
    }
    gp::GdipDeleteGraphics(g);
}
/// Rounded shape with continuous ("squircle") corners, as a distance field.
/// Pills and circles keep round arcs.
struct Soft {
    centre: (f32, f32),
    half: (f32, f32),
    corner: f32,
    power: f32,
}
impl Soft {
    fn new((x, y, w, h): (f32, f32, f32, f32), radius: f32) -> Self {
        let half = (w / 2., h / 2.);
        let short = half.0.min(half.1);
        let (corner, power) = if radius * 1.25 <= short { (radius * 1.25, 2.6) } else { (radius.min(short), 2.) };
        Self { centre: (x + half.0, y + half.1), half, corner: corner.max(0.), power }
    }
    /// Distance to the outline in pixels, negative inside.
    #[inline]
    fn distance(&self, px: f32, py: f32) -> f32 {
        let x = (px - self.centre.0).abs() - (self.half.0 - self.corner);
        let y = (py - self.centre.1).abs() - (self.half.1 - self.corner);
        let out = if x > 0. && y > 0. {
            (x.powf(self.power) + y.powf(self.power)).powf(1. / self.power)
        } else {
            x.max(y)
        };
        out - self.corner
    }
}
/// Ordered dither, so soft gradients on near-black do not band.
pub const DITHER: [u32; 16] = [8, 136, 40, 168, 200, 72, 232, 104, 56, 184, 24, 152, 248, 120, 216, 88];
/// Everything that changes the pixels of a face or a halo, position aside.
type Look = [u32; 7];
/// Blends the premultiplied picture `fill` describes onto `dc` at (x, y). The
/// picture is kept: most controls look the same from one frame to the next, and
/// computing them again would not fit the frame.
unsafe fn stamp(dc: HDC, x: i32, y: i32, w: i32, h: i32, look: Look, fill: impl Fn(i32, i32) -> u32) {
    /// Pixels in each of the two generations. Transitions leave one-off pictures
    /// behind: they go away with the old generation, and what is still in use
    /// moves to the new one instead of being computed again.
    const ROOM: usize = 3_000_000;
    type Pictures = std::collections::HashMap<Look, Surface>;
    type Kept = (Pictures, Pictures, usize);
    thread_local!(static KEPT: std::cell::RefCell<Kept> = Default::default());
    if w <= 0 || h <= 0 || w > 4096 || h > 4096 {
        return;
    }
    KEPT.with(|kept| {
        let (pictures, old, used) = &mut *kept.borrow_mut();
        if !pictures.contains_key(&look) {
            let size = (w * h) as usize;
            if *used + size > ROOM || pictures.len() >= 200 {
                *old = std::mem::take(pictures);
                *used = 0;
            }
            let picture = match old.remove(&look) {
                Some(s) => s,
                None => {
                    let Some(mut new) = Surface::new(w, h) else { return };
                    for (j, line) in new.pixels().chunks_exact_mut(w as usize).enumerate() {
                        for (i, p) in line.iter_mut().enumerate() {
                            *p = fill(i as i32, j as i32);
                        }
                    }
                    new
                }
            };
            *used += size;
            pictures.insert(look, picture);
        }
        let over = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        GdiAlphaBlend(dc, x, y, w, h, pictures[&look].dc, 0, 0, w, h, over);
    });
}
/// Liquid-glass face of a control: `argb` is its colour, lit by one light (cool
/// from the top right, a faint warm bounce at the bottom left), with a hairline
/// on the bottom edge that is brightest in the middle. Works for near-black and
/// for vivid colours; the alpha of `argb` fades the whole thing.
/// `glass(dc, (x, y, w, h), radius, 0xff00_0000 | TILE)`, all in device pixels.
pub unsafe fn glass(dc: HDC, r: (f32, f32, f32, f32), radius: f32, argb: u32) {
    let opacity = (argb >> 24) as f32 / 255.;
    if r.2 <= 0. || r.3 <= 0. || opacity <= 0. {
        return;
    }
    let base = [argb >> 16 & 255, argb >> 8 & 255, argb & 255].map(|c| c as f32);
    let top = base[0].max(base[1]).max(base[2]);
    let low = base[0].min(base[1]).min(base[2]);
    // 0 for greys, 1 for vivid colours, which take white light to stay pure.
    let vivid = ((top - low) / 150.).min(1.);
    let toward = |c: [f32; 3], light: [f32; 3], k: f32| [0, 1, 2].map(|i| c[i] + (light[i] - c[i]) * k);
    let lamp = |hue: [f32; 3]| toward(hue, [255.; 3], vivid);
    let stops = [
        (0., toward(base, lamp([255., 205., 165.]), 0.11 - 0.03 * vivid)),
        (0.40, base),
        (0.62, toward(base, [0.; 3], 0.13 - 0.04 * vivid)),
        (1., toward(base, lamp([165., 180., 235.]), 0.18 - 0.09 * vivid)),
    ];
    // The gradient in 8.8 fixed point.
    let ramp: [[u32; 3]; 128] = std::array::from_fn(|i| {
        let t = i as f32 / 127.;
        let n = stops.iter().position(|s| s.0 >= t).unwrap_or(3).max(1);
        let ((a, from), (b, to)) = (stops[n - 1], stops[n]);
        let k = (t - a) / (b - a);
        toward(from, to, k * k * (3. - 2. * k)).map(|c| (c * 256.) as u32)
    });
    let shape = Soft::new(r, radius);
    let (x, y) = (r.0.floor() as i32, r.1.floor() as i32);
    let (w, h) = ((r.0 + r.2).ceil() as i32 - x, (r.1 + r.3).ceil() as i32 - y);
    let shine = 0.34 + 0.16 * vivid;
    // Position within the first pixel, so a part that glides stays smooth.
    let look = [0, (r.0 - x as f32).to_bits(), (r.1 - y as f32).to_bits(), r.2.to_bits(), r.3.to_bits(), radius.to_bits(), argb];
    stamp(dc, x, y, w, h, look, |i, j| {
        let (px, py) = ((x + i) as f32 + 0.5, (y + j) as f32 + 0.5);
        let d = shape.distance(px, py);
        let cover = (0.5 - d).clamp(0., 1.);
        if cover <= 0. {
            return 0;
        }
        let t = (((px - r.0) / r.2 + 1. - (py - r.1) / r.3) * 0.5).clamp(0., 1.);
        let noise = DITHER[((i & 3) + 4 * (j & 3)) as usize];
        let mut c = ramp[(t * 127.) as usize].map(|v| ((v + noise) >> 8).min(255));
        if d > -1.5 {
            let line = (1. - (d + 0.5).abs()).max(0.);
            // A thin rim, stronger where the light comes from.
            let rim = line * (0.035 + 0.09 * t * t);
            // The reflection under the bottom edge.
            let down = ((py - (r.1 + r.3 - shape.corner - 1.)) / (shape.corner + 1.)).clamp(0., 1.);
            let off = (px - shape.centre.0) / shape.half.0;
            let across = (1. - off * off).max(0.);
            let glint = line * down * down * across * across * shine;
            let k = ((rim + glint) * 256.) as u32;
            c = c.map(|v| v + (((255 - v) * k) >> 8));
        }
        let a = (cover * opacity * 255. + 0.5) as u32;
        let [red, green, blue] = c.map(|v| (v * a + 127) / 255);
        a << 24 | red << 16 | green << 8 | blue
    });
}
/// Soft coloured light around a control, drawn before it. The alpha of `argb`
/// is the strength at the edge and `spread` how far it reaches, in pixels.
/// `halo(dc, (x, y, w, h), radius, 0x6000_0000 | ACCENT, 18.)`
pub unsafe fn halo(dc: HDC, r: (f32, f32, f32, f32), radius: f32, argb: u32, spread: f32) {
    let peak = (argb >> 24) as f32;
    if r.2 <= 0. || r.3 <= 0. || peak <= 0. || spread <= 0. {
        return;
    }
    let shape = Soft::new(r, radius);
    let (x, y) = ((r.0 - spread).floor() as i32, (r.1 - spread).floor() as i32);
    let w = (r.0 + r.2 + spread).ceil() as i32 - x;
    let h = (r.1 + r.3 + spread).ceil() as i32 - y;
    let (red, green, blue) = (argb >> 16 & 255, argb >> 8 & 255, argb & 255);
    // A halo is only drawn around whole pixels, and its reach is fixed by the scale.
    let look = [1, spread.to_bits(), 0, r.2.to_bits(), r.3.to_bits(), radius.to_bits(), argb];
    stamp(dc, x, y, w, h, look, |i, j| {
        let d = shape.distance((x + i) as f32 + 0.5, (y + j) as f32 + 0.5);
        // Deep inside is always covered by the control. Near its edge the light
        // stays, so nothing opens up when the control sinks.
        if d < -8. || d >= spread {
            return 0;
        }
        let k = 1. - d.max(0.) / spread;
        let a = ((peak * k * k * 256.) as u32 + DITHER[((i & 3) + 4 * (j & 3)) as usize]) >> 8;
        a << 24 | (red * a / 255) << 16 | (green * a / 255) << 8 | blue * a / 255
    });
}
/// An ink without alpha is opaque.
fn opaque(ink: u32) -> u32 {
    if ink >> 24 == 0 {
        0xff00_0000 | ink
    } else {
        ink
    }
}
pub unsafe fn replay_icon(dc: HDC, cx: f32, cy: f32, radius: f32, ink: u32, stroke: f32, turn: f32) {
    let mut g = null_mut();
    if gp::GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    gp::GdipSetSmoothingMode(g, 4);
    gp::GdipSetPixelOffsetMode(g, 4);
    if turn != 0.0 {
        gp::GdipTranslateWorldTransform(g, cx, cy, 0);
        gp::GdipRotateWorldTransform(g, turn, 0);
        gp::GdipTranslateWorldTransform(g, -cx, -cy, 0);
    }
    // Exact Lucide "history" (replay) geometry normalized to a 24x24 grid centered at (12,12).
    let s = radius / 9.0;
    let ox = cx - 12.0 * s;
    let oy = cy - 12.0 * s;
    let mut pen = null_mut();
    if gp::GdipCreatePen1(opaque(ink), stroke, 2, &mut pen) == 0 {
        gp::GdipSetPenStartCap(pen, 2); // round cap
        gp::GdipSetPenEndCap(pen, 2);
        gp::GdipSetPenLineJoin(pen, 2); // round join
        // Main circular arc: start at (3, 12) = 180°, sweep counter-clockwise to (3, 8) ≈ 206°.
        // In GDI+ (+y down), negative sweep goes counter-clockwise: 180 -> 90 -> 0 -> 270 -> 206.
        gp::GdipDrawArc(
            g,
            pen,
            cx - radius,
            cy - radius,
            radius * 2.0,
            radius * 2.0,
            180.0,
            -334.0,
        );
        // L-shaped arrow corner at (3, 8): M3 3 v5 h5
        let arrow = [
            gp::PointF { X: ox + 3.0 * s, Y: oy + 3.0 * s },
            gp::PointF { X: ox + 3.0 * s, Y: oy + 8.0 * s },
            gp::PointF { X: ox + 8.0 * s, Y: oy + 8.0 * s },
        ];
        gp::GdipDrawLines(g, pen, arrow.as_ptr(), 3);
        // Clock hands: M12 7 v5 l4 2
        let hands = [
            gp::PointF { X: ox + 12.0 * s, Y: oy + 7.0 * s },
            gp::PointF { X: ox + 12.0 * s, Y: oy + 12.0 * s },
            gp::PointF { X: ox + 16.0 * s, Y: oy + 14.0 * s },
        ];
        gp::GdipDrawLines(g, pen, hands.as_ptr(), 3);
        gp::GdipDeletePen(pen);
    }
    gp::GdipDeleteGraphics(g);
}
/// Outline of a rectangle rotated around its centre.
pub unsafe fn frame(
    dc: HDC,
    cx: f32,
    cy: f32,
    w: f32,
    h: f32,
    angle_deg: f32,
    ink: u32,
    stroke: f32,
) {
    let mut g = null_mut();
    if gp::GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    gp::GdipSetSmoothingMode(g, 4);
    let mut pen = null_mut();
    if gp::GdipCreatePen1(opaque(ink), stroke, 2, &mut pen) == 0 {
        let mut state = 0u32;
        if angle_deg.abs() > 0.01 && gp::GdipSaveGraphics(g, &mut state) == 0 {
            gp::GdipTranslateWorldTransform(g, cx, cy, 0);
            gp::GdipRotateWorldTransform(g, angle_deg, 0);
            gp::GdipDrawRectangle(g, pen, -w / 2.0, -h / 2.0, w, h);
            gp::GdipRestoreGraphics(g, state);
        } else {
            gp::GdipDrawRectangle(g, pen, cx - w / 2.0, cy - h / 2.0, w, h);
        }
        gp::GdipDeletePen(pen);
    }
    gp::GdipDeleteGraphics(g);
}
pub unsafe fn line_f(dc: HDC, x1: f32, y1: f32, x2: f32, y2: f32, ink: u32, stroke: f32) {
    let mut g = null_mut();
    if gp::GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    gp::GdipSetSmoothingMode(g, 4);
    let mut pen = null_mut();
    if gp::GdipCreatePen1(opaque(ink), stroke, 2, &mut pen) == 0 {
        let pts = [
            gp::PointF { X: x1, Y: y1 },
            gp::PointF { X: x2, Y: y2 },
        ];
        gp::GdipDrawLines(g, pen, pts.as_ptr(), 2);
        gp::GdipDeletePen(pen);
    }
    gp::GdipDeleteGraphics(g);
}
pub unsafe fn round(dc: HDC, r: R, rad: i32, c: u32, edge: u32) {
    let f = 0xff00_0000 | c;
    let e = if edge == c { 0 } else { 0xff00_0000 | edge };
    round_argb(dc, r, (rad + 1) / 2, f, e);
}
pub unsafe fn border(dc: HDC, r: R, c: u32) {
    let b = CreateSolidBrush(bgr(c));
    FrameRect(dc, &r.win(), b);
    DeleteObject(b);
}
/// Vector icon primitives on a 24x24 grid.
pub enum Shape<'a> {
    Line(&'a [(f32, f32)]),
    Fill(&'a [(f32, f32)]),
    Ring(f32, f32, f32),
    Dot(f32, f32, f32),
}
pub unsafe fn glyph(dc: HDC, x: f32, y: f32, size: f32, shapes: &[Shape], ink: u32, stroke: f32) {
    let mut g = null_mut();
    if gp::GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    gp::GdipSetSmoothingMode(g, 4);
    gp::GdipSetPixelOffsetMode(g, 4);
    let k = size / 24.0;
    let argb = opaque(ink);
    let map = |pts: &[(f32, f32)]| -> Vec<gp::PointF> {
        pts.iter()
            .map(|p| gp::PointF { X: x + p.0 * k, Y: y + p.1 * k })
            .collect()
    };
    let mut pen = null_mut();
    let mut brush = null_mut();
    if gp::GdipCreatePen1(argb, stroke, 2, &mut pen) == 0 {
        gp::GdipSetPenStartCap(pen, 2);
        gp::GdipSetPenEndCap(pen, 2);
        gp::GdipSetPenLineJoin(pen, 2);
        if gp::GdipCreateSolidFill(argb, &mut brush) == 0 {
            for shape in shapes {
                match *shape {
                    Shape::Line(pts) => {
                        let p = map(pts);
                        gp::GdipDrawLines(g, pen, p.as_ptr(), p.len() as i32);
                    }
                    Shape::Fill(pts) => {
                        let p = map(pts);
                        gp::GdipFillPolygon(g, brush.cast(), p.as_ptr(), p.len() as i32, 0);
                    }
                    Shape::Ring(cx, cy, r) => {
                        let d = r * 2.0 * k;
                        gp::GdipDrawEllipse(g, pen, x + (cx - r) * k, y + (cy - r) * k, d, d);
                    }
                    Shape::Dot(cx, cy, r) => {
                        let d = r * 2.0 * k;
                        gp::GdipFillEllipse(
                            g,
                            brush.cast(),
                            x + (cx - r) * k,
                            y + (cy - r) * k,
                            d,
                            d,
                        );
                    }
                }
            }
            gp::GdipDeleteBrush(brush.cast());
        }
        gp::GdipDeletePen(pen);
    }
    gp::GdipDeleteGraphics(g);
}
/// Line of the brush, as a curve through the points.
pub unsafe fn brush(dc: HDC, points: &[(f32, f32)], ink: u32, width: f32, style: usize) {
    let Some(first) = points.first() else { return };
    let mut g = null_mut();
    let mut pen = null_mut();
    if gp::GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    gp::GdipSetSmoothingMode(g, 4);
    gp::GdipSetPixelOffsetMode(g, 4);
    let argb = ink | if style == 2 { 0x66000000 } else { 0xff000000 };
    if gp::GdipCreatePen1(argb, width, 2, &mut pen) == 0 {
        let cap = if style == 1 { 1 } else { 2 };
        gp::GdipSetPenStartCap(pen, cap);
        gp::GdipSetPenEndCap(pen, cap);
        gp::GdipSetPenLineJoin(pen, 2);
        if style == 3 {
            gp::GdipSetPenDashStyle(pen, 1);
        }
        let mut line: Vec<_> = points.iter().map(|p| gp::PointF { X: p.0, Y: p.1 }).collect();
        // A line without length would not appear: leave a dot.
        if points.iter().all(|p| (p.0 - first.0).abs() + (p.1 - first.1).abs() < 0.1) {
            line = [-0.2, 0.2].map(|d| gp::PointF { X: first.0 + d, Y: first.1 }).to_vec();
        }
        gp::GdipDrawCurve(g, pen, line.as_ptr(), line.len() as i32);
        gp::GdipDeletePen(pen);
    }
    gp::GdipDeleteGraphics(g);
}
