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
        let mut g = null_mut();
        if gp::GdipCreateFromHDC(dc, &mut g) == 0 {
            gp::GdipSetInterpolationMode(g, 7);
            gp::GdipDrawImageRectI(g, self.0, r.0, r.1, r.2, r.3);
            gp::GdipDeleteGraphics(g);
        }
    }
}
pub unsafe fn fill(dc: HDC, r: R, c: u32) {
    let b = CreateSolidBrush(bgr(c));
    FillRect(dc, &r.win(), b);
    DeleteObject(b);
}
pub unsafe fn round(dc: HDC, r: R, rad: i32, c: u32, edge: u32) {
    let b = CreateSolidBrush(bgr(c));
    let p = CreatePen(PS_SOLID, 1, bgr(edge));
    let ob = SelectObject(dc, b);
    let op = SelectObject(dc, p);
    RoundRect(dc, r.0, r.1, r.0 + r.2, r.1 + r.3, rad, rad);
    SelectObject(dc, ob);
    SelectObject(dc, op);
    DeleteObject(b);
    DeleteObject(p);
}
pub unsafe fn border(dc: HDC, r: R, c: u32) {
    let b = CreateSolidBrush(bgr(c));
    FrameRect(dc, &r.win(), b);
    DeleteObject(b);
}
pub unsafe fn label(dc: HDC, r: R, s: &str, size: i32, bold: bool, c: u32, center: bool) {
    let name = if bold {
        "Segoe UI Semibold"
    } else {
        "Segoe UI"
    };
    let font = CreateFontW(
        -size,
        0,
        0,
        0,
        if bold { 600 } else { 400 },
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide(name).as_ptr(),
    );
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
            | if center { DT_CENTER } else { 0 },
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
