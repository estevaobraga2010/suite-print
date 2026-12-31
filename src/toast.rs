//! Short messages at the top of the window, in the middle. Two at most, and
//! only for what matters: recording, replay, saved files and failures.
use super::*;
use std::time::{Duration, Instant};

pub const TOAST_TIMER: usize = 49;
const LIMIT: usize = 2;
const TH: i32 = 52;
/// Between two of them.
const APART: i32 = 8;

/// A message about the same topic replaces the one on screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Topic {
    Rec,
    Replay,
    Clip,
    Shot,
    Fail,
}
pub struct News {
    pub topic: Topic,
    pub title: String,
    pub detail: String,
}
pub struct Toast {
    pub id: usize,
    pub news: News,
    pub until: Instant,
    pub leaving: bool,
}
impl App {
    /// Shows what the recorder reported since the last call.
    pub unsafe fn announce(&mut self) {
        for news in std::mem::take(&mut self.studio.news) {
            self.toast(news);
        }
    }
    pub unsafe fn toast(&mut self, news: News) {
        // Nobody would see it, and later it would be old news.
        let seen = self.hwnd.is_null() || IsWindowVisible(self.hwnd) != 0 && IsIconic(self.hwnd) == 0;
        if !seen || self.mode == Mode::Selection {
            return;
        }
        // A failure needs time to be read.
        let ms = if news.topic == Topic::Fail { 5000 } else { 2400 };
        let until = Instant::now() + Duration::from_millis(ms);
        let same = |t: &&mut Toast| !t.leaving && t.news.topic == news.topic;
        if let Some(t) = self.toasts.iter_mut().find(same) {
            (t.news, t.until) = (news, until);
        } else {
            self.toast_id += 1;
            self.toasts.push(Toast { id: self.toast_id, news, until, leaving: false });
            let live = self.toasts.iter().filter(|t| !t.leaving).count();
            let old = self.toasts.iter_mut().filter(|t| !t.leaving);
            old.take(live.saturating_sub(LIMIT)).for_each(|t| t.leaving = true);
        }
        self.expire();
    }
    /// Sends away what has been shown long enough and waits for the next.
    pub unsafe fn expire(&mut self) {
        let now = Instant::now();
        for t in &mut self.toasts {
            t.leaving |= t.until <= now;
        }
        let next = self.toasts.iter().filter(|t| !t.leaving).map(|t| t.until).min();
        if !self.hwnd.is_null() {
            match next {
                Some(at) => {
                    let ms = (at - now).as_millis() as u32 + 10;
                    SetTimer(self.hwnd, TOAST_TIMER, ms, None);
                }
                None => {
                    KillTimer(self.hwnd, TOAST_TIMER);
                }
            }
            if IsWindowVisible(self.hwnd) == 0 {
                self.toasts.clear();
            }
        }
        self.redraw();
    }
    pub unsafe fn dismiss(&mut self, slot: usize) {
        if let Some(t) = self.toasts.iter_mut().find(|t| hit_id(t.id) == slot) {
            t.leaving = true;
        }
        self.expire();
    }
}
pub fn hit_id(id: usize) -> usize {
    TOAST + id % TOAST_IDS
}
impl Ui {
    /// Returns the ids that have finished leaving.
    pub(super) unsafe fn toasts(&mut self, list: &[Toast]) -> Vec<usize> {
        let mut gone = vec![];
        let w = (self.w as f64 / self.scale) as i32;
        for (i, t) in list.iter().enumerate() {
            // The newest is at the top and pushes the others down.
            let slot = list[i + 1..].iter().filter(|t| !t.leaving).count() as i32;
            let to = (slot * (TH + APART)) as f32;
            // Same curve and time as the entrance, so they never touch.
            let down = self.stage.motion.to((Part::Place, hit_id(t.id)), to, 300., Curve::Out);
            let down = if self.stage.motion.reduced { to } else { down };
            let (on, ms) = if t.leaving { (0., 140.) } else { (1., 220.) };
            let v = self.stage.motion.enter((Part::Toast, t.id), on, ms, Curve::Out);
            if t.leaving && v <= 0. {
                gone.push(t.id);
                continue;
            }
            let (cw, two) = self.toast_size(&t.news, w);
            let mut r = self.r((w - cw) / 2, 14, cw, if two { TH + 12 } else { TH });
            r.1 += (down * self.scale as f32).round() as i32;
            // The outline reaches one pixel out of the card.
            let all = R(r.0 - 1, r.1 - 1, r.2 + 2, r.3 + 2);
            let Some(under) = grab(self.dc, all) else { continue };
            self.card(r, &t.news, two);
            if !t.leaving {
                self.hits.push((hit_id(t.id), r));
            }
            if v < 1. {
                let Some(face) = grab(self.dc, all) else { continue };
                under.draw(self.dc, all);
                let way = if self.stage.motion.reduced { 0 } else { self.u(-12) };
                let pose = Pose {
                    scale: 1.,
                    origin: (0., 0.),
                    shift: (0., (1. - v) * way as f32),
                    alpha: v,
                };
                compose(self.dc, all, &face, &under, pose, self.u(PANEL_RADIUS) + 1);
            }
        }
        self.stage.motion.forget(|k| {
            gone.iter().any(|id| k == (Part::Toast, *id) || k == (Part::Place, hit_id(*id)))
        });
        gone
    }
    /// Width of a message, and whether the detail goes under the title.
    unsafe fn toast_size(&self, news: &News, w: i32) -> (i32, bool) {
        let title = self.width(&news.title, 17, true);
        let detail = if news.detail.is_empty() { 0 } else { self.width(&news.detail, 15, false) };
        // The buttons at both ends of the window stay in reach.
        let most = (w - 320).clamp(320, 640);
        let one = 18 + 28 + 13 + title + if detail > 0 { 12 + detail } else { 0 } + 24;
        if one <= most { (one, false) } else { ((18 + 28 + 13 + title.max(detail) + 24).min(most), detail > 0) }
    }
    unsafe fn card(&self, r: R, news: &News, two: bool) {
        let (color, icon) = match news.topic {
            Topic::Rec => (REC_INK, Icon::Record),
            Topic::Replay => (LIVE_INK, Icon::Replay),
            Topic::Clip => (WARN, Icon::Clip),
            Topic::Shot => (ACCENT, Icon::Capture),
            Topic::Fail => (REC_INK, Icon::Alert),
        };
        self.glass_at(r, PANEL_RADIUS, Glass::Sheet, 1.);
        self.icon(R(r.0 + self.u(18), r.1, self.u(28), r.3), icon, 26, color);
        let (x, w) = (r.0 + self.u(59), r.2 - self.u(59 + 16));
        if two {
            let line = |y, h| R(x, r.1 + self.u(y), w, self.u(h));
            label(self.dc, line(9, 24), &news.title, self.u(17), true, FG, false);
            label(self.dc, line(33, 22), &news.detail, self.u(15), false, SOFT, false);
        } else {
            label(self.dc, R(x, r.1, w, r.3), &news.title, self.u(17), true, FG, false);
            let from = self.u(self.width(&news.title, 17, true) + 12);
            label(self.dc, R(x + from, r.1, w - from, r.3), &news.detail, self.u(15), false, SOFT, false);
        }
    }
}
