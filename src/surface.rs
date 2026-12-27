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
pub unsafe fn round_argb(dc: HDC, r: R, radius: i32, fill_argb: u32, edge_argb: u32) {
    if r.2 <= 0 || r.3 <= 0 {
        return;
    }
    let mut g = null_mut();
    if gp::GdipCreateFromHDC(dc, &mut g) != 0 {
        fill(dc, r, fill_argb & 0x00ff_ffff);
        return;
    }
    gp::GdipSetSmoothingMode(g, 4);
    gp::GdipSetPixelOffsetMode(g, 4);
    let mut p = null_mut();
    if gp::GdipCreatePath(0, &mut p) == 0 {
        let has_edge = edge_argb >> 24 != 0;
        let x = r.0;
        let y = r.1;
        let w = if has_edge { (r.2 - 1).max(1) } else { r.2 };
        let h = if has_edge { (r.3 - 1).max(1) } else { r.3 };
        let d = (radius * 2).clamp(0, w.min(h));
        if d >= 2 {
            gp::GdipAddPathArcI(p, x, y, d, d, 180.0, 90.0);
            gp::GdipAddPathArcI(p, x + w - d, y, d, d, 270.0, 90.0);
            gp::GdipAddPathArcI(p, x + w - d, y + h - d, d, d, 0.0, 90.0);
            gp::GdipAddPathArcI(p, x, y + h - d, d, d, 90.0, 90.0);
        } else {
            gp::GdipAddPathLineI(p, x, y, x + w, y);
            gp::GdipAddPathLineI(p, x + w, y, x + w, y + h);
            gp::GdipAddPathLineI(p, x + w, y + h, x, y + h);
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
pub unsafe fn replay_icon(dc: HDC, cx: f32, cy: f32, radius: f32, ink: u32, stroke: f32) {
    let mut g = null_mut();
    if gp::GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    gp::GdipSetSmoothingMode(g, 4);
    gp::GdipSetPixelOffsetMode(g, 4);
    // Exact Lucide "history" (replay) geometry normalized to a 24x24 grid centered at (12,12).
    let s = radius / 9.0;
    let ox = cx - 12.0 * s;
    let oy = cy - 12.0 * s;
    let mut pen = null_mut();
    if gp::GdipCreatePen1(0xff00_0000 | ink, stroke, 2, &mut pen) == 0 {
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
/// Interface font for `s`. The caller deletes it.
pub unsafe fn ui_font(size: i32, bold: bool, s: &str) -> HFONT {
    let (mut name, mut weight, _) = INTER[bold as usize];
    // Inter has no Chinese or Japanese glyphs and GDI would fall back to an
    // old bitmap font, so name the Windows interface fonts explicitly.
    if s.chars().any(|c| c >= '\u{2e80}') {
        let japanese = JAPANESE.load(std::sync::atomic::Ordering::Relaxed);
        name = if japanese { "Yu Gothic UI" } else { "Microsoft YaHei UI" };
        weight = 700;
    }
    CreateFontW(
        -size, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wide(name).as_ptr(),
    )
}
/// Draws wrapped text and returns the height it needs.
pub unsafe fn wrap_label(dc: HDC, r: R, s: &str, size: i32, bold: bool, c: u32) -> i32 {
    let font = ui_font(size, bold, s);
    let old = SelectObject(dc, font);
    SetTextColor(dc, bgr(c));
    SetBkMode(dc, TRANSPARENT as _);
    let format = DT_LEFT | DT_TOP | DT_WORDBREAK | DT_NOPREFIX;
    let text = wide(s);
    let mut need = r.win();
    DrawTextW(dc, text.as_ptr(), -1, &mut need, format | DT_CALCRECT);
    DrawTextW(dc, text.as_ptr(), -1, &mut r.win(), format);
    SelectObject(dc, old);
    DeleteObject(font);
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
    let argb = 0xff00_0000 | ink;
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
    let font = ui_font(size, bold, s);
    let old = SelectObject(dc, font);
    let text = wide(s);
    let mut out: SIZE = zeroed();
    GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32 - 1, &mut out);
    SelectObject(dc, old);
    DeleteObject(font);
    out.cx
}
pub unsafe fn label(dc: HDC, r: R, s: &str, size: i32, bold: bool, c: u32, center: bool) {
    label_at(dc, r, s, size, bold, c, if center { DT_CENTER } else { 0 })
}
pub unsafe fn label_at(dc: HDC, r: R, s: &str, size: i32, bold: bool, c: u32, align: u32) {
    let font = ui_font(size, bold, s);
    let old = SelectObject(dc, font);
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
    DeleteObject(font);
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
