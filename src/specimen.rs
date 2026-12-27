//! Font names drawn in their own font. Windows can take a third of a second to
//! load a font for the first time, so a separate thread does it and the window
//! uses the interface font until the picture arrives.
use super::*;
use std::sync::{atomic::*, Arc, Condvar, Mutex};

/// Posted to the window when a picture is ready.
pub const DRAWN: u32 = WM_APP + 4;
/// How much ink each pixel has, from 0 to 255.
pub struct Mask {
    pub w: i32,
    pub h: i32,
    ink: Vec<u8>,
}
/// Font name and size in pixels.
type Key = (String, i32);
#[derive(Default)]
struct Shelf {
    /// `None` while waiting; `Some(None)` if the font cannot write its name.
    done: HashMap<Key, Option<Option<Arc<Mask>>>>,
    queue: Vec<Key>,
}
static SHELF: Mutex<Option<Shelf>> = Mutex::new(None);
static MORE: Condvar = Condvar::new();
static WINDOW: AtomicUsize = AtomicUsize::new(0);
/// The image tests need every picture at once.
#[cfg(test)]
pub static WAIT: AtomicBool = AtomicBool::new(true);

pub enum Specimen {
    Waiting,
    Unreadable,
    Ready(Arc<Mask>),
}
pub fn specimen(hwnd: HWND, name: &str, size: i32) -> Specimen {
    WINDOW.store(hwnd as usize, Ordering::Relaxed);
    let key = (name.to_string(), size);
    let mut guard = SHELF.lock().unwrap();
    if guard.is_none() {
        std::thread::spawn(work);
    }
    let shelf = guard.get_or_insert_with(Shelf::default);
    #[cfg(test)]
    if WAIT.load(Ordering::Relaxed) && !matches!(shelf.done.get(&key), Some(Some(_))) {
        let mask = unsafe { draw(&key) };
        shelf.done.insert(key.clone(), Some(mask));
    }
    match shelf.done.get(&key) {
        Some(Some(Some(mask))) => return Specimen::Ready(mask.clone()),
        Some(Some(None)) => return Specimen::Unreadable,
        Some(None) => {}
        None => {
            shelf.done.insert(key.clone(), None);
            shelf.queue.push(key);
            MORE.notify_one();
        }
    }
    Specimen::Waiting
}
fn work() {
    let mut guard = SHELF.lock().unwrap();
    loop {
        // The last one asked for is the one on screen now.
        let Some(key) = guard.as_mut().and_then(|s| s.queue.pop()) else {
            guard = MORE.wait(guard).unwrap();
            continue;
        };
        drop(guard);
        let mask = unsafe { draw(&key) };
        guard = SHELF.lock().unwrap();
        if let Some(shelf) = guard.as_mut() {
            shelf.done.insert(key, Some(mask));
        }
        let hwnd = WINDOW.load(Ordering::Relaxed);
        if hwnd != 0 {
            unsafe { PostMessageW(hwnd as HWND, DRAWN, 0, 0) };
        }
    }
}
unsafe fn draw((name, size): &Key) -> Option<Arc<Mask>> {
    let text: Vec<u16> = name.encode_utf16().collect();
    // Drawn four times larger and averaged: smoother than Windows at this size.
    // 4 = grey smoothing, which gives one value per pixel
    const K: i32 = 4;
    let font = CreateFontW(-size * K, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 4, 0, wide(name).as_ptr());
    let probe = CreateCompatibleDC(null_mut());
    let old = SelectObject(probe, font);
    let mut glyphs = vec![0u16; text.len()];
    // 1 = mark missing glyphs with 0xffff
    GetGlyphIndicesW(probe, text.as_ptr(), text.len() as i32, glyphs.as_mut_ptr(), 1);
    let mut extent: SIZE = zeroed();
    GetTextExtentPoint32W(probe, text.as_ptr(), text.len() as i32, &mut extent);
    SelectObject(probe, old);
    DeleteDC(probe);
    // Room for letters that lean out of their box.
    let pad = size / 2;
    let w = (extent.cx / K + 1 + pad * 2).min(size * 40);
    let h = (extent.cy / K + 1).clamp(1, size * 4);
    let mut mask = None;
    if !glyphs.contains(&0xffff) {
        if let Some(mut s) = Surface::new(w * K, h * K) {
            let old = SelectObject(s.dc, font);
            SetTextColor(s.dc, 0xffffff);
            let format = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_NOCLIP;
            DrawTextW(s.dc, wide(name).as_ptr(), -1, &mut R(pad * K, 0, w * K, h * K).win(), format);
            SelectObject(s.dc, old);
            let row = (w * K) as usize;
            let mut sum = vec![0u32; (w * h) as usize];
            for (y, line) in s.pixels().chunks_exact(row).enumerate() {
                for (x, p) in line.iter().enumerate() {
                    sum[y / K as usize * w as usize + x / K as usize] += p >> 8 & 255;
                }
            }
            let ink = sum.into_iter().map(|v| (v / (K * K) as u32) as u8).collect();
            mask = Some(Arc::new(Mask { w, h, ink }));
        }
    }
    DeleteObject(font);
    mask
}
impl Mask {
    /// Draws at the left of `r`, centred in height, only inside `clip`. A name
    /// that does not fit fades out at the end.
    pub unsafe fn paint(&self, out: &mut Surface, r: R, clip: R, size: i32, ink: u32, alpha: f32) {
        let (left, top) = (r.0 - size / 2, r.1 + (r.3 - self.h) / 2);
        let (x0, x1) = (left.max(clip.0).max(0), (left + self.w).min(r.0 + r.2).min(out.w));
        let y0 = top.max(clip.1).max(r.1).max(0);
        let y1 = (top + self.h).min(clip.1 + clip.3).min(r.1 + r.3).min(out.h);
        let (end, tail) = (r.0 + r.2, if left + self.w - size / 2 > r.0 + r.2 { size * 2 } else { 0 });
        let width = out.w;
        let pixels = out.pixels();
        let k = (alpha.clamp(0., 1.) * 256.) as u32;
        for y in y0..y1 {
            for x in x0..x1 {
                let v = self.ink[((y - top) * self.w + x - left) as usize] as u32;
                if v > 0 {
                    let fade = if end - x < tail { (end - x) * 256 / tail } else { 256 } as u32;
                    let p = &mut pixels[(y * width + x) as usize];
                    *p = surface::blend(*p, ink, (v + (v >> 7)) * k / 256 * fade / 256);
                }
            }
        }
    }
}
