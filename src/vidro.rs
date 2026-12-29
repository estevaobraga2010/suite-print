//! The "Vidro" style of the home screen: dark glass sheets with a hairline on
//! the bottom edge, raised glass controls, recessed wells and etched lines.
//! Nothing shines outwards. The editor keeps its own faces.
use super::*;

/// What a surface is made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Glass {
    /// Large surfaces: the columns, menus and dialogs.
    Sheet,
    /// Controls that stand on a sheet.
    Raised,
    /// A recess with a light lower lip.
    Well,
    /// A filled button of one colour.
    Fill(u32),
    /// A small sheet: folders, status and questions.
    Plate,
}
impl Glass {
    /// Gradient at 32 degrees: position and colour. Only the large sheets have
    /// one; on every control it looked like a template.
    fn stops(self) -> [(f32, u32); 4] {
        match self {
            Glass::Sheet => [(0., 0x201e1d), (0.32, 0x141316), (0.66, 0x141418), (1., 0x212229)],
            Glass::Raised => [(0., 0x26262b); 4],
            Glass::Well => [(0., 0x08080a); 4],
            Glass::Fill(c) => [(0., c); 4],
            Glass::Plate => [(0., 0x131317); 4],
        }
    }
    /// White on the top edge, all around, and on the bottom edge (its peak),
    /// out of 255.
    fn light(self) -> (u32, u32, u32) {
        match self {
            Glass::Sheet => (0x12, 0x0b, 0x58),
            Glass::Raised => (0x0c, 0x0b, 0),
            Glass::Well => (0, 0, 0x1a),
            Glass::Fill(_) => (0, 0, 0),
            Glass::Plate => (0, 0x0d, 0),
        }
    }
}
type Key = (Glass, i32, i32, i32, i32);
/// Pixels kept. A maximized home screen takes about one million; the rest is
/// room for the sizes a resize leaves behind.
const ROOM: usize = 4_000_000;

/// Premultiplied picture of a surface, computed row by row: a whole panel must
/// fit in a frame while the window is being resized.
unsafe fn picture((glass, w, h, radius, px): Key) -> Option<Surface> {
    let mut s = Surface::new(w, h)?;
    let rgb = |c: u32| [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| v as f32);
    let stops = glass.stops();
    // 8.8 fixed point, so that the dither can round it.
    let ramp: Vec<[u32; 3]> = (0..1024)
        .map(|i| {
            let t = i as f32 / 1023.;
            let n = stops.iter().position(|s| s.0 >= t).unwrap_or(3).max(1);
            let ((a, from), (b, to)) = (stops[n - 1], stops[n]);
            let k = if b > a { ((t - a) / (b - a)).clamp(0., 1.) } else { 0. };
            let (from, to) = (rgb(from), rgb(to));
            [0, 1, 2].map(|c| ((from[c] + (to[c] - from[c]) * k) * 256.) as u32)
        })
        .collect();
    let (top, rim, under) = glass.light();
    let (sin, cos) = 32f32.to_radians().sin_cos();
    let len = w as f32 * sin + h as f32 * cos;
    let (half_w, half_h, r) = (w as f32 / 2., h as f32 / 2., (radius as f32).min(w.min(h) as f32 / 2.));
    // How far a point is inside the rounded shape: negative is inside.
    let distance = |x: f32, y: f32| {
        let (qx, qy) = ((x - half_w).abs() - half_w + r, (y - half_h).abs() - half_h + r);
        qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - r
    };
    // Rows and columns where the shape or an edge needs a look at each pixel.
    let edge = r.ceil() as i32 + px + 1;
    let line = |i: i32| {
        // From 8% to 92% of the width, brightest in the middle.
        let u = ((i as f32 + 0.5) / w as f32 - 0.08) / 0.84;
        (1. - (u * 2. - 1.).abs()).max(0.)
    };
    let dt = sin / len;
    for (j, row) in s.pixels().chunks_exact_mut(w as usize).enumerate() {
        let j = j as i32;
        let y = j as f32 + 0.5;
        let mut t = ((0.5 - half_w) * sin - (y - half_h) * cos) / len + 0.5;
        let low = j >= h - px;
        // Away from the edges a row is only the gradient: the bulk of a sheet.
        let mut skip = 0..0;
        if j >= edge && j < h - edge && w > edge * 2 {
            skip = edge as usize..(w - edge) as usize;
            let mut at = t + dt * edge as f32;
            let noise = &DITHER[(4 * (j & 3)) as usize..][..4];
            for (i, out) in row[skip.clone()].iter_mut().enumerate() {
                let v = ramp[((at * 1023.) as usize).min(1023)];
                at += dt;
                let n = noise[(i + skip.start) & 3];
                let [red, green, blue] = v.map(|c| (c + n) >> 8);
                *out = 0xff00_0000 | red << 16 | green << 8 | blue;
            }
        }
        for (i, out) in row.iter_mut().enumerate() {
            if skip.contains(&i) {
                t += dt;
                continue;
            }
            let i = i as i32;
            let v = ramp[(t.clamp(0., 1.) * 1023.) as usize];
            t += dt;
            let noise = DITHER[((i & 3) + 4 * (j & 3)) as usize];
            let mut c = v.map(|c| ((c + noise) >> 8).min(255));
            let mut cover = 1.;
            let near_x = i < edge || i >= w - edge;
            let near_y = j < edge || j >= h - edge;
            let mut white = 0;
            if near_x || near_y {
                let x = i as f32 + 0.5;
                let d = distance(x, y);
                cover = (0.5 - d).clamp(0., 1.);
                // Both lights fade by how much of the pixel they cover: all or
                // nothing would leave steps around the corners.
                let part = |d: f32| (d + 0.5).clamp(0., 1.);
                let mut lit = rim as f32 * part(d + px as f32);
                // Inset light under the top edge, following the corners.
                if top > 0 {
                    lit += top as f32 * part(distance(x, y - px as f32));
                }
                white = lit.round() as u32;
            }
            if low && under > 0 {
                white += (under as f32 * line(i)) as u32;
            }
            if white > 0 {
                c = c.map(|v| v + (255 - v) * white.min(255) / 255);
            }
            let a = (cover * 255. + 0.5) as u32;
            let [red, green, blue] = c.map(|v| (v * a + 127) / 255);
            *out = a << 24 | red << 16 | green << 8 | blue;
        }
    }
    Some(s)
}
/// Draws a surface, keeping its picture for the frames to come. The least
/// recently used ones go first when there is no room.
unsafe fn draw(dc: HDC, r: R, key: Key, alpha: f32) {
    type Kept = Vec<(Key, Surface)>;
    thread_local!(static KEPT: std::cell::RefCell<Kept> = Default::default());
    let alpha = (alpha.clamp(0., 1.) * 255.) as u8;
    if r.2 <= 0 || r.3 <= 0 || r.2 > 4096 || r.3 > 4096 || alpha == 0 {
        return;
    }
    KEPT.with(|kept| {
        let kept = &mut *kept.borrow_mut();
        let found = kept.iter().position(|k| k.0 == key);
        let entry = match found {
            Some(i) => kept.remove(i),
            None => {
                let Some(new) = picture(key) else { return };
                (key, new)
            }
        };
        kept.push(entry);
        let mut used: usize = kept.iter().map(|k| (k.1.w * k.1.h) as usize).sum();
        while kept.len() > 1 && (used > ROOM || kept.len() > 160) {
            let gone = kept.remove(0);
            used -= (gone.1.w * gone.1.h) as usize;
        }
        let over = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        if let Some((_, s)) = kept.last() {
            GdiAlphaBlend(dc, r.0, r.1, r.2, r.3, s.dc, 0, 0, r.2, r.3, over);
        }
    });
}
impl Ui {
    /// A surface at `r` (device pixels) with logical corner `radius`.
    pub(super) unsafe fn glass_at(&self, r: R, radius: i32, glass: Glass, alpha: f32) {
        let px = (self.scale.round() as i32).max(1);
        draw(self.dc, r, (glass, r.2, r.3, self.u(radius), px), alpha);
    }
    /// White over a face, for the mouse; `strength` from 0 to 1.
    pub(super) unsafe fn brighten(&self, r: R, radius: i32, strength: f32) {
        let a = (strength.clamp(0., 1.) * 22.) as u32;
        if a > 0 {
            round_argb(self.dc, r, self.u(radius), a << 24 | 0xff_ffff, 0);
        }
    }
    /// A line cut into the glass: dark above, light below.
    pub(super) unsafe fn etched(&self, x: i32, y: i32, w: i32) {
        let px = (self.scale.round() as i32).max(1);
        let (x, y, w) = (self.u(x), self.u(y), self.u(w));
        round_argb(self.dc, R(x, y, w, px), 0, 0x6600_0000, 0);
        round_argb(self.dc, R(x, y + px, w, px), 0, 0x12ff_ffff, 0);
    }
}
