//! Short messages in the lower right corner of the window. Two at most, and
//! only for what matters: recording, replay, saved files and failures.
use super::*;
use std::time::{Duration, Instant};

pub const TOAST_TIMER: usize = 49;
const LIMIT: usize = 2;
const TW: i32 = 330;
const TH: i32 = 64;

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
    pub(super) unsafe fn toasts(&mut self, list: &[Toast], editing: bool) -> Vec<usize> {
        let mut gone = vec![];
        let (w, h) = (self.w as f64 / self.scale, self.h as f64 / self.scale);
        // In the editor, above the bar and the line of guidance.
        let base = h as i32 - 16 - TH - if editing { 74 } else { 0 };
        for (i, t) in list.iter().enumerate() {
            // The newest is at the bottom and pushes the others up.
            let slot = list[i + 1..].iter().filter(|t| !t.leaving).count() as i32;
            let to = (slot * (TH + 10)) as f32;
            // Same curve and time as the entrance, so they never touch.
            let up = self.stage.motion.to((Part::Place, hit_id(t.id)), to, 300., Curve::Out);
            let up = if self.stage.motion.reduced { to } else { up };
            let (on, ms) = if t.leaving { (0., 180.) } else { (1., 300.) };
            let v = self.stage.motion.enter((Part::Toast, t.id), on, ms, Curve::Out);
            if t.leaving && v <= 0. {
                gone.push(t.id);
                continue;
            }
            let mut r = self.r(w as i32 - 16 - TW, base, TW, TH);
            r.1 -= (up * self.scale as f32).round() as i32;
            // The outline reaches one pixel out of the card.
            let all = R(r.0 - 1, r.1 - 1, r.2 + 2, r.3 + 2);
            let Some(under) = grab(self.dc, all) else { continue };
            self.card(r, &t.news);
            if !t.leaving {
                self.hits.push((hit_id(t.id), r));
            }
            if v < 1. {
                let Some(face) = grab(self.dc, all) else { continue };
                under.draw(self.dc, all);
                // Rises from below the edge; leaves with a small step down.
                let way = if t.leaving { 14 } else { TH + 16 };
                let way = if self.stage.motion.reduced { 0 } else { self.u(way) };
                let pose = Pose {
                    scale: 1.,
                    origin: (0., 0.),
                    shift: (0., (1. - v) * way as f32),
                    alpha: v,
                };
                compose(self.dc, all, &face, &under, pose, self.u(TILE_RADIUS) + 1);
            }
        }
        self.stage.motion.forget(|k| {
            gone.iter().any(|id| k == (Part::Toast, *id) || k == (Part::Place, hit_id(*id)))
        });
        gone
    }
    unsafe fn card(&self, r: R, news: &News) {
        let (color, icon) = match news.topic {
            Topic::Rec => (REC_INK, Icon::Record),
            Topic::Replay => (LIVE_INK, Icon::Replay),
            Topic::Clip => (WARN, Icon::Clip),
            Topic::Shot => (ACCENT, Icon::Capture),
            Topic::Fail => (REC_INK, Icon::Alert),
        };
        if self.vidro {
            self.glass_at(r, TILE_RADIUS, Glass::Sheet, 1.);
        } else {
            round_argb(self.dc, r, self.u(TILE_RADIUS), 0xff00_0000 | TILE, EDGE);
        }
        let block = R(r.0 + self.u(12), r.1 + self.u(12), self.u(40), self.u(40));
        self.pane(block, KEY_RADIUS, 0xff00_0000 | color);
        self.icon(block, icon, 22, if color == ACCENT { FG } else { INK });
        let (x, w) = (r.0 + self.u(64), r.2 - self.u(64 + 14));
        if news.detail.is_empty() {
            let line = R(x, r.1, w, r.3);
            label(self.dc, line, &news.title, self.u(16), true, FG, false);
        } else {
            let line = |y, h| R(x, r.1 + self.u(y), w, self.u(h));
            label(self.dc, line(10, 24), &news.title, self.u(16), true, FG, false);
            label(self.dc, line(33, 22), &news.detail, self.u(SMALL), false, MUTED, false);
        }
    }
}
