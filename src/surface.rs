use super::*;
use windows_sys::Win32::{
    Graphics::GdiPlus as gp,
    System::{DataExchange::*, Memory::*},
};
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
    bits: *mut u32,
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
pub struct Image(pub *mut gp::GpImage, pub i32, pub i32);
impl Drop for Image {
    fn drop(&mut self) {
        unsafe {
            gp::GdipDisposeImage(self.0);
        }
    }
}
impl Image {
    pub unsafe fn open(path: &Path) -> Option<Self> {
        let mut im = null_mut();
        if gp::GdipLoadImageFromFile(wide(&path.to_string_lossy()).as_ptr(), &mut im) != 0 {
            return None;
        }
        let (mut w, mut h) = (0, 0);
        gp::GdipGetImageWidth(im, &mut w);
        gp::GdipGetImageHeight(im, &mut h);
        let mut clone = null_mut();
        // Materialize the image in memory so the source file can be moved or deleted.
        let ok = w > 0
            && h > 0
            && w as u64 * h as u64 <= 100_000_000
            && gp::GdipCloneBitmapAreaI(0, 0, w as i32, h as i32, 0x26200a, im.cast(), &mut clone)
                == 0;
        gp::GdipDisposeImage(im);
        ok.then(|| Image(clone.cast(), w as i32, h as i32))
    }
    pub unsafe fn draw(&self, dc: HDC, r: R) {
        self.draw_rotated(
            dc,
            r.0 as f32 + r.2 as f32 / 2.0,
            r.1 as f32 + r.3 as f32 / 2.0,
            r.2 as f32,
            r.3 as f32,
            0.0,
        );
    }
    pub unsafe fn draw_rotated(&self, dc: HDC, cx: f32, cy: f32, w: f32, h: f32, angle_deg: f32) {
        let mut g = null_mut();
        if gp::GdipCreateFromHDC(dc, &mut g) == 0 {
            gp::GdipSetInterpolationMode(g, 7);
            gp::GdipSetSmoothingMode(g, 4);
            let mut state = 0u32;
            if angle_deg.abs() > 0.01 && gp::GdipSaveGraphics(g, &mut state) == 0 {
                gp::GdipTranslateWorldTransform(g, cx, cy, 0);
                gp::GdipRotateWorldTransform(g, angle_deg, 0);
                gp::GdipDrawImageRectI(
                    g,
                    self.0,
                    (-w / 2.0).round() as i32,
                    (-h / 2.0).round() as i32,
                    w.round().max(1.0) as i32,
                    h.round().max(1.0) as i32,
                );
                gp::GdipRestoreGraphics(g, state);
            } else {
                gp::GdipDrawImageRectI(
                    g,
                    self.0,
                    (cx - w / 2.0).round() as i32,
                    (cy - h / 2.0).round() as i32,
                    w.round().max(1.0) as i32,
                    h.round().max(1.0) as i32,
                );
            }
            gp::GdipDeleteGraphics(g);
        }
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
fn blend(a: u32, b: u32, t: u32) -> u32 {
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
const INTER: [(&str, i32, &[u8]); 2] = [
    ("Inter SemiBold", 600, include_bytes!("../assets/fonts/Inter-SemiBold.ttf")),
    ("Inter ExtraBold", 800, include_bytes!("../assets/fonts/Inter-ExtraBold.ttf")),
];
/// Makes the embedded Inter weights available to this process only.
pub unsafe fn load_fonts() {
    for (_, _, data) in INTER {
        let count = 0u32;
        AddFontMemResourceEx(data.as_ptr().cast(), data.len() as u32, null(), &count);
    }
}
/// Set by the painter: Japanese and Chinese share characters but not fonts.
pub static JAPANESE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Face(i32, bool, u8);
impl Face {
    fn of(size: i32, bold: bool, s: &str) -> Self {
        // Inter has no Chinese or Japanese glyphs and GDI would fall back to an
        // old bitmap font, so name the Windows interface fonts explicitly.
        let script = if s.chars().any(|c| c >= '\u{2e80}') {
            1 + JAPANESE.load(std::sync::atomic::Ordering::Relaxed) as u8
        } else {
            0
        };
        Face(size, bold, script)
    }
    unsafe fn create(self) -> HFONT {
        let (mut name, mut weight, _) = INTER[self.1 as usize];
        if self.2 > 0 {
            name = ["Microsoft YaHei UI", "Yu Gothic UI"][self.2 as usize - 1];
            weight = 700;
        }
        CreateFontW(
            -self.0, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wide(name).as_ptr(),
        )
    }
}
#[derive(Default)]
struct Fonts {
    faces: HashMap<Face, HFONT>,
    widths: HashMap<(Face, String), i32>,
}
// Creating a font per label was the largest cost of a frame. The cached fonts
// live as long as the process.
thread_local! {static FONTS: RefCell<Fonts> = RefCell::default();}
unsafe fn cached(face: Face) -> HFONT {
    FONTS.with(|f| *f.borrow_mut().faces.entry(face).or_insert_with(|| face.create()))
}
/// Interface font for `s`. The caller deletes it.
pub unsafe fn ui_font(size: i32, bold: bool, s: &str) -> HFONT {
    Face::of(size, bold, s).create()
}
/// Draws wrapped text and returns the height it needs.
pub unsafe fn wrap_label(dc: HDC, r: R, s: &str, size: i32, bold: bool, c: u32) -> i32 {
    let old = SelectObject(dc, cached(Face::of(size, bold, s)));
    SetTextColor(dc, bgr(c));
    SetBkMode(dc, TRANSPARENT as _);
    let format = DT_LEFT | DT_TOP | DT_WORDBREAK | DT_NOPREFIX;
    let text = wide(s);
    let mut need = r.win();
    DrawTextW(dc, text.as_ptr(), -1, &mut need, format | DT_CALCRECT);
    DrawTextW(dc, text.as_ptr(), -1, &mut r.win(), format);
    SelectObject(dc, old);
    need.bottom - need.top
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
    if gp::GdipCreatePen1(0xff00_0000 | ink, stroke, 2, &mut pen) == 0 {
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
    if gp::GdipCreatePen1(0xff00_0000 | ink, stroke, 2, &mut pen) == 0 {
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
pub unsafe fn text_width(dc: HDC, s: &str, size: i32, bold: bool) -> i32 {
    let face = Face::of(size, bold, s);
    let key = (face, s.to_string());
    if let Some(w) = FONTS.with(|f| f.borrow().widths.get(&key).copied()) {
        return w;
    }
    let old = SelectObject(dc, cached(face));
    let text = wide(s);
    let mut out: SIZE = zeroed();
    GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32 - 1, &mut out);
    SelectObject(dc, old);
    FONTS.with(|f| {
        let widths = &mut f.borrow_mut().widths;
        // Readouts change all the time; do not collect them forever.
        if widths.len() > 1000 {
            widths.clear();
        }
        widths.insert(key, out.cx);
    });
    out.cx
}
pub unsafe fn label(dc: HDC, r: R, s: &str, size: i32, bold: bool, c: u32, center: bool) {
    label_at(dc, r, s, size, bold, c, if center { DT_CENTER } else { 0 })
}
pub unsafe fn label_at(dc: HDC, r: R, s: &str, size: i32, bold: bool, c: u32, align: u32) {
    let old = SelectObject(dc, cached(Face::of(size, bold, s)));
    SetTextColor(dc, bgr(c));
    SetBkMode(dc, TRANSPARENT as _);
    DrawTextW(
        dc,
        wide(s).as_ptr(),
        -1,
        &mut r.win(),
        DT_SINGLELINE
            | DT_VCENTER
            | DT_NOPREFIX
            | DT_END_ELLIPSIS
            | align,
    );
    SelectObject(dc, old);
}
pub unsafe fn path(dc: HDC, pts: &[P], ink: u32, width: i32, style: usize) {
    if pts.is_empty() {
        return;
    }
    let mut g = null_mut();
    let mut pen = null_mut();
    if gp::GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    gp::GdipSetSmoothingMode(g, 4);
    let argb = ink | if style == 2 { 0x66000000 } else { 0xff000000 };
    if gp::GdipCreatePen1(argb, width as f32, 2, &mut pen) == 0 {
        let cap = if style == 1 { 1 } else { 2 };
        gp::GdipSetPenStartCap(pen, cap);
        gp::GdipSetPenEndCap(pen, cap);
        gp::GdipSetPenLineJoin(pen, 2);
        if style == 3 {
            gp::GdipSetPenDashStyle(pen, 1);
        }
        let mut points: Vec<_> = pts.iter().map(|&(x, y)| gp::Point { X: x, Y: y }).collect();
        if points.len() == 1 {
            points.push(gp::Point {
                X: pts[0].0 + 1,
                Y: pts[0].1,
            });
        }
        gp::GdipDrawLinesI(g, pen, points.as_ptr(), points.len() as i32);
        gp::GdipDeletePen(pen);
    }
    gp::GdipDeleteGraphics(g);
}
