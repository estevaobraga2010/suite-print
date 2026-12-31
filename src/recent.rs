//! The latest captures as small pictures on the home screen. A separate thread
//! reads the folder and the files: a large screenshot takes longer than a frame.
use super::*;
use std::sync::{atomic::*, Mutex};
use std::time::SystemTime;

/// Posted to the window when the list is ready to be taken.
pub const READY: u32 = WM_APP + 6;
/// First control id, one per picture.
pub const SHOT: usize = 190;
pub const MOST: usize = 6;
pub const SHOT_END: usize = SHOT + MOST;
/// Size kept in memory, enough for the largest scale of the home screen.
const W: i32 = 640;
const H: i32 = 360;

pub struct Shot {
    pub path: PathBuf,
    stamp: SystemTime,
    face: Vec<u32>,
}
impl Shot {
    pub fn newer(&self, other: &Shot) -> bool {
        self.stamp > other.stamp
    }
}
static DONE: Mutex<Option<Vec<Arc<Shot>>>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);
static AGAIN: AtomicBool = AtomicBool::new(false);

/// Looks at the folder again. Pictures already `known` are not decoded twice.
pub fn refresh(hwnd: HWND, folder: PathBuf, known: Vec<Arc<Shot>>) {
    AGAIN.store(true, Ordering::SeqCst);
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let window = hwnd as usize;
    std::thread::spawn(move || {
        let mut known = known;
        loop {
            while AGAIN.swap(false, Ordering::SeqCst) {
                known = latest(&folder, &known);
                *DONE.lock().unwrap() = Some(known.clone());
                unsafe { PostMessageW(window as HWND, READY, 0, 0) };
            }
            BUSY.store(false, Ordering::SeqCst);
            // Asked for between the last look and the line above.
            if !AGAIN.load(Ordering::SeqCst) || BUSY.swap(true, Ordering::SeqCst) {
                break;
            }
        }
    });
}
pub fn taken() -> Option<Vec<Arc<Shot>>> {
    DONE.lock().unwrap().take()
}
fn latest(folder: &Path, known: &[Arc<Shot>]) -> Vec<Arc<Shot>> {
    let mut files: Vec<(SystemTime, PathBuf)> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| {
            let path = f.path();
            let kind = path.extension()?.to_str()?.to_ascii_lowercase();
            let info = f.metadata().ok()?;
            let picture = matches!(kind.as_str(), "png" | "jpg" | "jpeg" | "bmp");
            (picture && info.is_file()).then(|| Some((info.modified().ok()?, path)))?
        })
        .collect();
    files.sort_by(|a, b| b.cmp(a));
    let mut out = vec![];
    for (stamp, path) in files {
        let old = known.iter().find(|s| s.stamp == stamp && s.path == path).cloned();
        // A file that cannot be read gives its place to the next one.
        let new = old.or_else(|| unsafe { small(&path) }.map(|face| Arc::new(Shot { path, stamp, face })));
        out.extend(new);
        if out.len() == MOST {
            break;
        }
    }
    out
}
/// Runs `f` with the image of a file and its size.
unsafe fn with_file<T>(path: &Path, f: impl FnOnce(*mut gp::GpImage, i32, i32) -> Option<T>) -> Option<T> {
    let mut im = null_mut();
    if gp::GdipLoadImageFromFile(wide(&path.to_string_lossy()).as_ptr(), &mut im) != 0 {
        return None;
    }
    let turn = Image::orientation(im);
    if turn != 0 {
        gp::GdipImageRotateFlip(im, turn);
    }
    let (mut w, mut h) = (0, 0);
    gp::GdipGetImageWidth(im, &mut w);
    gp::GdipGetImageHeight(im, &mut h);
    let sane = w > 0 && h > 0 && w as u64 * h as u64 <= 100_000_000;
    let out = if sane { f(im, w as i32, h as i32) } else { None };
    gp::GdipDisposeImage(im);
    out
}
/// Paints the image over all of a new surface, `r` being where it falls.
unsafe fn painted(im: *mut gp::GpImage, size: (i32, i32), r: R) -> Option<Surface> {
    let s = Surface::new(size.0, size.1)?;
    let mut g = null_mut();
    if gp::GdipCreateFromHDC(s.dc, &mut g) != 0 {
        return None;
    }
    gp::GdipSetInterpolationMode(g, 7);
    gp::GdipSetPixelOffsetMode(g, 4);
    let ok = gp::GdipDrawImageRectI(g, im, r.0, r.1, r.2, r.3) == 0;
    gp::GdipDeleteGraphics(g);
    ok.then_some(s)
}
/// The middle of the picture, filling 16:9.
unsafe fn small(path: &Path) -> Option<Vec<u32>> {
    with_file(path, |im, w, h| {
        let k = (W as f64 / w as f64).max(H as f64 / h as f64);
        let (fw, fh) = ((w as f64 * k).ceil() as i32, (h as f64 * k).ceil() as i32);
        // A strip a few pixels tall would need a huge enlargement.
        if fw > 32768 || fh > 32768 {
            return None;
        }
        let s = painted(im, (W, H), R((W - fw) / 2, (H - fh) / 2, fw, fh))?;
        Some(s.view().to_vec())
    })
}
/// The whole picture, to be edited.
pub unsafe fn whole(path: &Path) -> Option<Surface> {
    with_file(path, |im, w, h| painted(im, (w, h), R(0, 0, w, h)))
}
/// The picture at `w` x `h` with rounded corners, premultiplied.
unsafe fn rounded(shot: &Shot, w: i32, h: i32, radius: i32) -> Option<Surface> {
    let mut s = Surface::new(w, h)?;
    let (half_w, half_h, r) = (w as f32 / 2., h as f32 / 2., radius as f32);
    // The middle of the picture with the shape of the place.
    let (cw, ch) = if W * h > H * w { (H * w / h, H) } else { (W, W * h / w) };
    let (cx, cy) = ((W - cw) / 2, (H - ch) / 2);
    for (j, row) in s.pixels().chunks_exact_mut(w as usize).enumerate() {
        let j = j as i32;
        let (y0, y1) = (cy + j * ch / h, cy + ((j + 1) * ch / h).max(j * ch / h + 1));
        for (i, out) in row.iter_mut().enumerate() {
            let i = i as i32;
            let (x0, x1) = (cx + i * cw / w, cx + ((i + 1) * cw / w).max(i * cw / w + 1));
            let mut sum = [0u32; 3];
            for y in y0..y1 {
                for p in &shot.face[(y * W + x0) as usize..(y * W + x1) as usize] {
                    sum = [sum[0] + (p >> 16 & 255), sum[1] + (p >> 8 & 255), sum[2] + (p & 255)];
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            let qx = (i as f32 + 0.5 - half_w).abs() - half_w + r;
            let qy = (j as f32 + 0.5 - half_h).abs() - half_h + r;
            let d = qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - r;
            let a = ((0.5 - d).clamp(0., 1.) * 255. + 0.5) as u32;
            let [red, green, blue] = sum.map(|v| v / n * a / 255);
            *out = a << 24 | red << 16 | green << 8 | blue;
        }
    }
    Some(s)
}
pub unsafe fn draw(dc: HDC, shot: &Arc<Shot>, r: R, radius: i32) {
    type Kept = Vec<((usize, i32, i32, i32), Arc<Shot>, Surface)>;
    thread_local!(static KEPT: RefCell<Kept> = const { RefCell::new(vec![]) });
    if r.2 <= 0 || r.3 <= 0 {
        return;
    }
    KEPT.with(|kept| {
        let kept = &mut *kept.borrow_mut();
        // The kept reference makes sure the address is not used again.
        let key = (Arc::as_ptr(shot) as usize, r.2, r.3, radius);
        let entry = match kept.iter().position(|k| k.0 == key) {
            Some(i) => kept.remove(i),
            None => {
                let Some(s) = rounded(shot, r.2, r.3, radius) else { return };
                (key, shot.clone(), s)
            }
        };
        kept.push(entry);
        if kept.len() > MOST * 2 {
            kept.remove(0);
        }
        let over = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        if let Some((_, _, s)) = kept.last() {
            GdiAlphaBlend(dc, r.0, r.1, r.2, r.3, s.dc, 0, 0, r.2, r.3, over);
        }
    });
}
/// The picture at a size that changes every frame: quick instead of smooth.
pub unsafe fn fly(dc: HDC, shot: &Shot, r: R, radius: i32, alpha: f32) {
    if r.2 < 2 || r.3 < 2 {
        return;
    }
    let Some(mut s) = Surface::new(r.2, r.3) else { return };
    let (hw, hh, k) = (r.2 as f32 / 2., r.3 as f32 / 2., radius as f32);
    // Fills the shape without stretching the picture.
    let step = (W as f32 / r.2 as f32).min(H as f32 / r.3 as f32);
    let (ox, oy) = ((W as f32 - step * r.2 as f32) / 2., (H as f32 - step * r.3 as f32) / 2.);
    for (j, row) in s.pixels().chunks_exact_mut(r.2 as usize).enumerate() {
        let y = ((oy + (j as f32 + 0.5) * step) as i32).clamp(0, H - 1);
        let qy = (j as f32 + 0.5 - hh).abs() - hh + k;
        for (i, p) in row.iter_mut().enumerate() {
            let x = ((ox + (i as f32 + 0.5) * step) as i32).clamp(0, W - 1);
            let mut a = 255;
            if qy > 0. {
                let qx = (i as f32 + 0.5 - hw).abs() - hw + k;
                if qx > 0. {
                    a = ((k + 0.5 - qx.hypot(qy)).clamp(0., 1.) * 255.) as u32;
                }
            }
            *p = a << 24 | blend(0, shot.face[(y * W + x) as usize], a + (a >> 7)) & 0xff_ffff;
        }
    }
    let over = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: (alpha.clamp(0., 1.) * 255.) as u8,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    GdiAlphaBlend(dc, r.0, r.1, r.2, r.3, s.dc, 0, 0, r.2, r.3, over);
}
/// Drawn pictures for the tests: never the ones of whoever runs them.
#[cfg(test)]
pub fn pretend(n: usize) -> Vec<Arc<Shot>> {
    let shot = |k: usize| {
        let hill = |x: f32, a: f32, b: f32| 200. + 40. * (x / a + k as f32).sin() + 18. * (x / b).sin();
        let tone = [[0x24, 0x3c, 0x5e], [0x5a, 0x34, 0x2c], [0x22, 0x4a, 0x3e]][k % 3];
        let face = (0..W * H).map(|i| {
            let (x, y) = ((i % W) as f32, (i / W) as f32);
            let k = if y > hill(x, 90., 23.) + 60. { 0.25 } else if y > hill(x, 60., 31.) { 0.55 } else { 1. + y / 300. };
            let [r, g, b] = tone.map(|c| ((c as f32 * k) as u32).min(255));
            0xff00_0000 | r << 16 | g << 8 | b
        });
        Arc::new(Shot { path: format!("{k}.png").into(), stamp: SystemTime::UNIX_EPOCH, face: face.collect() })
    };
    (0..n).map(shot).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn newest_first_and_only_pictures() {
        unsafe {
            let mut token = 0;
            let init = gp::GdiplusStartupInput { GdiplusVersion: 1, ..zeroed() };
            gp::GdiplusStartup(&mut token, &init, null_mut());
            let dir = std::env::temp_dir().join(format!("suite-print-recent-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            assert!(latest(&dir.join("missing"), &[]).is_empty());
            for i in 0..8 {
                let s = Surface::new(50 + i, 30).unwrap();
                fill(s.dc, R(0, 0, 99, 99), 0x2040_60);
                let path = dir.join(format!("{i}.png"));
                assert!(s.save(&path));
                let when = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1000 + i as u64);
                fs::File::options().write(true).open(&path).unwrap().set_modified(when).unwrap();
            }
            fs::write(dir.join("broken.png"), b"not a picture").unwrap();
            fs::write(dir.join("notes.txt"), b"x").unwrap();
            let all = latest(&dir, &[]);
            let names: Vec<_> = all.iter().map(|s| s.path.file_stem().unwrap().to_str().unwrap().to_string()).collect();
            assert_eq!(names, ["7", "6", "5", "4", "3", "2"]);
            assert_eq!(all[0].face[(W * H / 2 + W / 2) as usize] & 0xff_ffff, 0x204060);
            // Nothing is read twice.
            assert!(latest(&dir, &all).iter().zip(&all).all(|(a, b)| Arc::ptr_eq(a, b)));
            let open = whole(&dir.join("7.png")).unwrap();
            assert_eq!((open.w, open.h), (57, 30));
            fs::remove_dir_all(&dir).unwrap();
            gp::GdiplusShutdown(token);
        }
    }
}
