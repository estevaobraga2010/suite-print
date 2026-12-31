//! All interface text. ClearType only smooths sideways, so curves show steps,
//! and hinting at the final size spaces letters unevenly. Each string is drawn
//! once, four times larger, softly averaged into a coverage mask with smoothing in both
//! directions, kept, and blended in any colour.
use super::*;
use std::sync::OnceLock;

/// Supersampling factor.
const K: i32 = 4;
/// Bytes of masks kept before starting over; readouts change all the time.
const BUDGET: usize = 6 << 20;

/// Set by the painter: Japanese and Chinese share characters but not fonts.
pub static JAPANESE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub const FACES: [(&str, i32, &[u8]); 2] = [
    ("Wix Madefor Display SemiBold", 600, include_bytes!("../assets/fonts/WixMadeforDisplay-SemiBold.ttf")),
    ("Wix Madefor Display ExtraBold", 800, include_bytes!("../assets/fonts/WixMadeforDisplay-ExtraBold.ttf")),
];
/// Makes the embedded weights of Wix Madefor Display available to this process only.
pub unsafe fn load_fonts() {
    for (_, _, data) in FACES {
        let count = 0u32;
        AddFontMemResourceEx(data.as_ptr().cast(), data.len() as u32, null(), &count);
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Face(i32, bool, u8);
impl Face {
    fn of(size: i32, bold: bool, s: &str) -> Self {
        // The font has no Chinese or Japanese glyphs and GDI would fall back to an
        // old bitmap font, so name the Windows interface fonts explicitly.
        let script = if s.chars().any(|c| c >= '\u{2e80}') {
            1 + JAPANESE.load(std::sync::atomic::Ordering::Relaxed) as u8
        } else {
            0
        };
        Face(size, bold, script)
    }
    unsafe fn create(self, scale: i32) -> HFONT {
        let (mut name, mut weight, _) = FACES[self.1 as usize];
        if self.2 > 0 {
            name = ["Microsoft YaHei UI", "Yu Gothic UI"][self.2 as usize - 1];
            weight = 700;
        }
        // 4 = grey smoothing.
        CreateFontW(-self.0 * scale, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 4, 0, wide(name).as_ptr())
    }
}
/// The large font, and the line metrics of the font at its real size, which keep
/// every baseline on a whole pixel.
#[derive(Clone, Copy)]
struct Font {
    large: HFONT,
    height: i32,
    ascent: i32,
    descent: i32,
}
/// How much ink each pixel has.
struct Mask {
    w: i32,
    h: i32,
    ink: Vec<u8>,
}
#[derive(PartialEq, Eq, Hash)]
enum Key {
    Line(Face, String),
    /// Text in a font chosen by the user: its description, box, margin and format.
    Block(String, String, [i32; 3], u32),
}
struct Press {
    /// Only for measuring.
    dc: HDC,
    fonts: HashMap<Face, Font>,
    widths: HashMap<(Face, String), i32>,
    masks: HashMap<Key, Rc<Mask>>,
    held: usize,
    /// Where a mask is coloured before being blended.
    ink: Option<Surface>,
}
// The cached fonts live as long as the thread.
thread_local! {static PRESS: RefCell<Press> = RefCell::new(Press {
    dc: unsafe { CreateCompatibleDC(null_mut()) },
    fonts: HashMap::new(),
    widths: HashMap::new(),
    masks: HashMap::new(),
    held: 0,
    ink: None,
});}

/// Space between letters, in pixels of the large font: titles are set tighter
/// the larger they are.
fn tracking(face: Face) -> i32 {
    if face.2 > 0 || !face.1 {
        return 0;
    }
    let k = 0.02 + 0.02 * ((face.0 - 24) as f32 / 18.).clamp(0., 1.);
    -((face.0 * K) as f32 * k).round() as i32
}
impl Press {
    unsafe fn font(&mut self, face: Face) -> Font {
        let dc = self.dc;
        *self.fonts.entry(face).or_insert_with(|| {
            let real = face.create(1);
            let old = SelectObject(dc, real);
            let mut tm: TEXTMETRICW = zeroed();
            GetTextMetricsW(dc, &mut tm);
            SelectObject(dc, old);
            DeleteObject(real);
            Font {
                large: face.create(K),
                height: tm.tmHeight,
                ascent: tm.tmAscent,
                descent: tm.tmDescent,
            }
        })
    }
    /// Width at the real size, rounded up, exactly as it will be drawn.
    unsafe fn measure(&mut self, face: Face, s: &str) -> i32 {
        let large = self.font(face).large;
        let old = SelectObject(self.dc, large);
        let text: Vec<u16> = s.encode_utf16().collect();
        let mut out: SIZE = zeroed();
        SetTextCharacterExtra(self.dc, tracking(face));
        GetTextExtentPoint32W(self.dc, text.as_ptr(), text.len() as i32, &mut out);
        SetTextCharacterExtra(self.dc, 0);
        SelectObject(self.dc, old);
        (out.cx + K - 1) / K
    }
    unsafe fn width(&mut self, face: Face, s: &str) -> i32 {
        let key = (face, s.to_string());
        if let Some(&w) = self.widths.get(&key) {
            return w;
        }
        let w = self.measure(face, s);
        if self.widths.len() > 1000 {
            self.widths.clear();
        }
        self.widths.insert(key, w);
        w
    }
    fn keep(&mut self, key: Key, mask: Mask) -> Rc<Mask> {
        if self.held > BUDGET {
            self.masks.clear();
            self.held = 0;
        }
        self.held += mask.ink.len();
        let mask = Rc::new(mask);
        self.masks.insert(key, mask.clone());
        mask
    }
    /// One line. The mask has `pad` pixels around the text, and its baseline is
    /// at row `pad + ascent`.
    unsafe fn line(&mut self, face: Face, s: &str) -> Option<Rc<Mask>> {
        let key = Key::Line(face, s.to_string());
        if let Some(m) = self.masks.get(&key) {
            return Some(m.clone());
        }
        let font = self.font(face);
        let pad = pad(face);
        let w = self.width(face, s) + pad * 2;
        let h = font.ascent + font.descent + pad * 2;
        let mask = render_soft(w, h, |dc| {
            let old = SelectObject(dc, font.large);
            SetTextAlign(dc, TA_BASELINE);
            SetTextCharacterExtra(dc, tracking(face));
            let text: Vec<u16> = s.encode_utf16().collect();
            let base = (pad + font.ascent) * K;
            TextOutW(dc, pad * K, base, text.as_ptr(), text.len() as i32);
            SelectObject(dc, old);
        })?;
        Some(self.keep(key, mask))
    }
    /// Blends `mask` with its corner at `at`, only inside `clip` and whatever the
    /// destination already clips.
    unsafe fn blend(&mut self, dc: HDC, mask: &Mask, at: P, clip: R, color: u32) {
        let x0 = at.0.max(clip.0);
        let y0 = at.1.max(clip.1);
        let w = (at.0 + mask.w).min(clip.0 + clip.2) - x0;
        let h = (at.1 + mask.h).min(clip.1 + clip.3) - y0;
        if w <= 0 || h <= 0 {
            return;
        }
        if self.ink.as_ref().is_none_or(|s| s.w < w || s.h < h) {
            let (had_w, had_h) = self.ink.as_ref().map_or((256, 64), |s| (s.w, s.h));
            self.ink = Surface::new(had_w.max(w), had_h.max(h));
        }
        let Some(scratch) = self.ink.as_mut() else { return };
        let table = curve(color);
        let (r, g, b) = (color >> 16 & 255, color >> 8 & 255, color & 255);
        // Premultiplied colour of every level of coverage.
        let mut paint = [0u32; 256];
        for (p, &a) in paint.iter_mut().zip(table.iter()) {
            let a = a as u32;
            let mul = |c: u32| (c * a + 127) / 255;
            *p = a << 24 | mul(r) << 16 | mul(g) << 8 | mul(b);
        }
        let stride = scratch.w as usize;
        let source = scratch.dc;
        let pixels = scratch.pixels();
        for j in 0..h {
            let from = ((y0 - at.1 + j) * mask.w + x0 - at.0) as usize;
            let row = &mut pixels[j as usize * stride..][..w as usize];
            for (p, &v) in row.iter_mut().zip(&mask.ink[from..from + w as usize]) {
                *p = paint[v as usize];
            }
        }
        let mix = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        GdiAlphaBlend(dc, x0, y0, w, h, source, 0, 0, w, h, mix);
    }
}
fn pad(face: Face) -> i32 {
    face.0 / 4 + 1
}
/// Draws in white, `k` times larger, and averages down to one byte per pixel.
unsafe fn render(w: i32, h: i32, k: i32, draw: impl FnOnce(HDC)) -> Option<Mask> {
    let mut s = Surface::new(w * k, h * k)?;
    SetTextColor(s.dc, 0xffffff);
    draw(s.dc);
    let mut sum = vec![0u16; (w * h) as usize];
    for (y, line) in s.pixels().chunks_exact((w * k) as usize).enumerate() {
        let row = &mut sum[y / k as usize * w as usize..][..w as usize];
        for (total, dots) in row.iter_mut().zip(line.chunks_exact(k as usize)) {
            *total += dots.iter().map(|p| (p >> 8 & 255) as u16).sum::<u16>();
        }
    }
    let ink = sum.into_iter().map(|v| (v / (k * k) as u16) as u8).collect();
    Some(Mask { w, h, ink })
}
/// Like `render`, but each pixel also looks a quarter of a pixel past its edges, on
/// every side. Slanted and round strokes of small letters lose their steps.
unsafe fn render_soft(w: i32, h: i32, draw: impl FnOnce(HDC)) -> Option<Mask> {
    const SEEN: [u32; 6] = [1, 2, 2, 2, 2, 1];
    let mut s = Surface::new(w * K, h * K)?;
    SetTextColor(s.dc, 0xffffff);
    draw(s.dc);
    let (w, h, k) = (w as usize, h as usize, K as usize);
    let dots = s.pixels();
    // First across, then down.
    let mut wide = vec![0u32; w * h * k];
    for (row, line) in wide.chunks_exact_mut(w).zip(dots.chunks_exact(w * k)) {
        for (x, total) in row.iter_mut().enumerate() {
            for (i, part) in SEEN.iter().enumerate() {
                if let Some(p) = (x * k + i).checked_sub(1).and_then(|at| line.get(at)) {
                    *total += (p >> 8 & 255) * part;
                }
            }
        }
    }
    let mut ink = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let sum: u32 = SEEN.iter().enumerate().filter_map(|(i, part)| {
                let at = (y * k + i).checked_sub(1)?;
                Some(wide.get(at * w + x)? * part)
            }).sum();
            ink[y * w + x] = (sum / 100) as u8;
        }
    }
    Some(Mask { w: w as i32, h: h as i32, ink })
}
/// Coverage to opacity. Screens make light letters on dark look thinner and dark
/// letters on colour look heavier. No contrast on top of it: it turned the soft
/// edge of small letters into steps.
fn curve(color: u32) -> &'static [u8; 256] {
    static TABLES: OnceLock<[[u8; 256]; 9]> = OnceLock::new();
    let tables = TABLES.get_or_init(|| {
        std::array::from_fn(|step| {
            let gamma = 1.12 - 0.3 * step as f32 / 8.;
            std::array::from_fn(|i| {
                let v = i as f32 / 255.;
                (v.powf(gamma) * 255.).round() as u8
            })
        })
    });
    let light = (color >> 16 & 255) * 2 + (color >> 8 & 255) * 7 + (color & 255);
    &tables[((light * 8 + 1275) / 2550).min(8) as usize]
}
pub unsafe fn text_width(_: HDC, s: &str, size: i32, bold: bool) -> i32 {
    PRESS.with(|p| p.borrow_mut().width(Face::of(size, bold, s), s))
}
pub unsafe fn label(dc: HDC, r: R, s: &str, size: i32, bold: bool, c: u32, center: bool) {
    label_at(dc, r, s, size, bold, c, if center { DT_CENTER } else { 0 })
}
/// One line, centred in height, ending in "..." if it does not fit.
pub unsafe fn label_at(dc: HDC, r: R, s: &str, size: i32, bold: bool, c: u32, align: u32) {
    if s.is_empty() || r.2 <= 0 || r.3 <= 0 {
        return;
    }
    let face = Face::of(size, bold, s);
    let flat = s.replace(['\r', '\n', '\t'], " ");
    PRESS.with(|p| {
        let p = &mut *p.borrow_mut();
        let mut s = flat.as_str();
        let mut width = p.width(face, s);
        let cut;
        if width > r.2 {
            // The longest beginning that fits together with the dots.
            let ends: Vec<usize> = s.char_indices().map(|c| c.0).collect();
            let (mut low, mut high) = (0, ends.len() - 1);
            while low < high {
                let mid = (low + high).div_ceil(2);
                if p.measure(face, &format!("{}...", &s[..ends[mid]])) <= r.2 {
                    low = mid;
                } else {
                    high = mid - 1;
                }
            }
            cut = format!("{}...", &s[..ends[low]]);
            s = &cut;
            width = p.width(face, s);
        }
        let x = r.0
            + if align & DT_CENTER != 0 {
                (r.2 - width) / 2
            } else if align & DT_RIGHT != 0 {
                r.2 - width
            } else {
                0
            };
        let font = p.font(face);
        let pad = pad(face);
        let Some(mask) = p.line(face, s) else { return };
        let y = r.1 + (r.3 - font.height) / 2;
        // Smoothing may reach one pixel past the sides.
        let clip = R(r.0 - 1, r.1, r.2 + 2, r.3);
        p.blend(dc, &mask, (x - pad, y - pad), clip, c);
    })
}
/// Draws wrapped text and returns the height it needs.
pub unsafe fn wrap_label(dc: HDC, r: R, s: &str, size: i32, bold: bool, c: u32) -> i32 {
    let face = Face::of(size, bold, s);
    PRESS.with(|p| {
        let p = &mut *p.borrow_mut();
        let font = p.font(face);
        let lines = wrap(s, r.2, |t| p.measure(face, t));
        let pad = pad(face);
        let clip = R(r.0 - 1, r.1, r.2 + 2, r.3);
        for (i, line) in lines.iter().enumerate() {
            let y = r.1 + i as i32 * font.height;
            if line.is_empty() || y >= r.1 + r.3 {
                continue;
            }
            let Some(mask) = p.line(face, line) else { continue };
            p.blend(dc, &mask, (r.0 - pad, y - pad), clip, c);
        }
        lines.len() as i32 * font.height
    })
}
/// Breaks at spaces, and between Chinese or Japanese characters, keeping their
/// punctuation off the start of a line. A word wider than the line stays whole.
fn wrap(s: &str, width: i32, mut measure: impl FnMut(&str) -> i32) -> Vec<String> {
    const CLOSING: &str = "、。，．！？：；）」』】…ー・々ぁぃぅぇぉっゃゅょァィゥェォッャュョ";
    let mut lines = vec![];
    for part in s.lines() {
        // Byte positions where a new line may start.
        let mut stops = vec![];
        let mut before = None;
        for (i, c) in part.char_indices() {
            if let Some(b) = before {
                let spaced = b == ' ' && c != ' ';
                let wide = (b >= '\u{2e80}' || c >= '\u{2e80}') && c != ' ';
                if (spaced || wide) && !CLOSING.contains(c) && !"（「『【".contains(b) {
                    stops.push(i);
                }
            }
            before = Some(c);
        }
        stops.push(part.len());
        let (mut start, mut fits) = (0, 0);
        for stop in stops {
            if fits > start && measure(part[start..stop].trim_end()) > width {
                lines.push(part[start..fits].trim_end().to_string());
                start = fits;
            }
            fits = stop;
        }
        lines.push(part[start..].trim_end().to_string());
    }
    lines
}
impl Press {
    /// `s` in any installed font, laid out in a box of `w` by `h` as `format`
    /// says, with `pad` pixels around it for letters that lean out.
    unsafe fn block(&mut self, font: &LOGFONTW, s: &str, size: [i32; 3], format: u32) -> Option<Rc<Mask>> {
        let [w, h, pad] = size;
        let name = from_buf(&font.lfFaceName);
        let kind = [font.lfItalic, font.lfUnderline, font.lfStrikeOut, font.lfCharSet];
        let about = format!("{name},{},{},{kind:?}", font.lfHeight, font.lfWeight);
        let key = Key::Block(about, s.to_string(), size, format);
        if let Some(m) = self.masks.get(&key) {
            return Some(m.clone());
        }
        let (all_w, all_h) = (w + pad * 2, h + pad * 2);
        // Very large text needs less help and would not fit in memory.
        let area = all_w as i64 * all_h as i64;
        let k = if area <= 1_500_000 { K } else if area <= 6_000_000 { 2 } else { 1 };
        let mut look = *font;
        look.lfHeight *= k;
        look.lfWidth *= k;
        // 4 = grey smoothing.
        look.lfQuality = 4;
        let large = CreateFontIndirectW(&look);
        let mask = render(all_w, all_h, k, |dc| {
            let old = SelectObject(dc, large);
            let mut area = R(pad * k, pad * k, w * k, h * k).win();
            DrawTextW(dc, wide(s).as_ptr(), -1, &mut area, format);
            SelectObject(dc, old);
        });
        DeleteObject(large);
        Some(self.keep(key, mask?))
    }
}
/// Text the user adds to a picture. `line` is the box Windows measures for it
/// at its real size, so it stays where it was.
pub unsafe fn caption(dc: HDC, line: R, s: &str, font: &LOGFONTW, c: u32) {
    if line.2 <= 0 || line.3 <= 0 {
        return;
    }
    let pad = font.lfHeight.abs() / 2 + 4;
    PRESS.with(|p| {
        let p = &mut *p.borrow_mut();
        let Some(mask) = p.block(font, s, [line.2, line.3, pad], DT_NOPREFIX | DT_NOCLIP) else {
            return;
        };
        let at = (line.0 - pad, line.1 - pad);
        p.blend(dc, &mask, at, R(at.0, at.1, mask.w, mask.h), c);
    })
}
/// Text in any installed font, laid out in `r` as `format` says.
pub unsafe fn sample(dc: HDC, r: R, s: &str, font: HFONT, c: u32, format: u32) {
    let mut look: LOGFONTW = zeroed();
    let size = size_of::<LOGFONTW>() as i32;
    if r.2 <= 0 || r.3 <= 0 || GetObjectW(font, size, (&mut look as *mut LOGFONTW).cast()) == 0 {
        return;
    }
    PRESS.with(|p| {
        let p = &mut *p.borrow_mut();
        if let Some(mask) = p.block(&look, s, [r.2, r.3, 0], DT_NOPREFIX | format) {
            p.blend(dc, &mask, (r.0, r.1), r, c);
        }
    })
}
