//! Time-based transitions for the immediate-mode interface.
//!
//! Works like a CSS transition: the painter states the value it wants and gets
//! the value for this frame. A new target continues from wherever the old
//! transition was, so quick repeated clicks never jump or restart.
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

/// What is animated, and the control it belongs to.
pub type Key = (Part, usize);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Fill,
    Ink,
    Extra,
    Press,
    Slide,
    Grow,
    Spin,
    Live,
    Chevron,
    Show,
    Place,
    Layer,
    Lift,
    Toast,
    /// The content of a tab that has just been chosen.
    Tab,
    Face,
    Guide,
    Badge,
    Trash,
    /// The size slider and the circle over it.
    Size,
    // One-shot effects started with `kick`.
    Shake,
    Flash,
    Done,
    Cap,
    Pop,
    /// The tutorial: the story of its picture (0) and the turn of a page (1).
    Tour,
    /// Something was selected (0) or let go (1).
    Pick,
    /// A new capture on its way to the home screen.
    Fly,
    /// The editor opening from a small picture.
    Open,
    /// The corners that close when a picture is saved.
    Shot,
    /// One screen giving way to another.
    Fade,
    /// A font name taking the place of the interface font.
    Sample,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    /// Colour changes.
    Ease,
    /// Things that enter, leave or answer a click.
    Out,
    /// Things that travel across the screen. Skipped with reduced motion.
    InOut,
    /// Answers the mouse by moving: off at once, then slows into place. Skipped
    /// with reduced motion.
    Glide,
    /// Goes slightly past the target and returns. Only for rare, playful moments.
    Back,
}
impl Curve {
    pub fn at(self, t: f32) -> f32 {
        let (x1, y1, x2, y2) = match self {
            Curve::Ease => (0.25, 0.1, 0.25, 1.0),
            Curve::Out | Curve::Glide => (0.23, 1.0, 0.32, 1.0),
            Curve::InOut => (0.77, 0.0, 0.175, 1.0),
            Curve::Back => (0.34, 1.56, 0.64, 1.0),
        };
        if t <= 0.0 || t >= 1.0 {
            return t.clamp(0.0, 1.0);
        }
        let axis = |a: f32, b: f32, s: f32| {
            let n = 1.0 - s;
            3.0 * n * n * s * a + 3.0 * n * s * s * b + s * s * s
        };
        // x(s) only grows, so bisection always converges.
        let (mut low, mut high) = (0.0f32, 1.0f32);
        for _ in 0..18 {
            let mid = (low + high) / 2.0;
            if axis(x1, x2, mid) < t {
                low = mid
            } else {
                high = mid
            }
        }
        axis(y1, y2, (low + high) / 2.0)
    }
}
#[derive(Clone, Copy)]
struct Track {
    from: [f32; 4],
    to: [f32; 4],
    start: Instant,
    ms: f32,
    curve: Curve,
}
impl Track {
    fn time(&self, now: Instant) -> f32 {
        if self.ms <= 0.0 {
            return 1.0;
        }
        now.saturating_duration_since(self.start).as_secs_f32() * 1000.0 / self.ms
    }
    fn value(&self, now: Instant) -> [f32; 4] {
        let k = self.curve.at(self.time(now));
        std::array::from_fn(|i| self.from[i] + (self.to[i] - self.from[i]) * k)
    }
}
pub struct Motion {
    tracks: HashMap<Key, Track>,
    now: Instant,
    hold: Option<Instant>,
    tip: Option<(usize, Instant)>,
    /// No animation at all: every value is final. Used by the image tests.
    pub instant: bool,
    /// Windows setting "show animations" is off: keep fades, drop movement.
    pub reduced: bool,
}
impl Motion {
    pub fn new(instant: bool) -> Self {
        Self {
            tracks: HashMap::new(),
            now: Instant::now(),
            hold: None,
            tip: None,
            instant,
            reduced: false,
        }
    }
    /// Fixes the clock for one frame, so everything in it agrees.
    pub fn begin(&mut self, now: Instant) {
        self.now = now;
        self.hold = self.hold.filter(|t| *t > now);
    }
    /// True while the last painted frame was not the final one.
    pub fn busy(&self) -> bool {
        !self.instant
            && (self.hold.is_some() || self.tracks.values().any(|t| t.time(self.now) < 1.0))
    }
    #[cfg(test)]
    pub fn waiting(&self) -> String {
        let left: Vec<_> = self.tracks.iter().filter(|(_, t)| t.time(self.now) < 1.0).map(|(k, t)| (k, t.to)).collect();
        format!("{left:?} {:?}", self.hold)
    }
    /// Keeps frames coming until `until`.
    pub fn keep(&mut self, until: Instant) {
        self.hold = Some(self.hold.map_or(until, |t| t.max(until)));
    }
    fn drive(&mut self, key: Key, first: [f32; 4], to: [f32; 4], ms: f32, curve: Curve) -> [f32; 4] {
        if self.instant || self.reduced && matches!(curve, Curve::InOut | Curve::Glide) {
            return to;
        }
        let now = self.now;
        let track = self.tracks.entry(key).or_insert(Track {
            from: first,
            to: first,
            start: now,
            ms: 0.0,
            curve,
        });
        if track.to != to {
            *track = Track {
                from: track.value(now),
                to,
                start: now,
                ms,
                curve,
            };
        }
        track.value(now)
    }
    /// Value of `key` on its way to `target`. The first call does not animate.
    pub fn to(&mut self, key: Key, target: f32, ms: f32, curve: Curve) -> f32 {
        self.drive(key, [target; 4], [target; 4], ms, curve)[0]
    }
    /// Like `to`, but something never seen before starts from zero.
    pub fn enter(&mut self, key: Key, target: f32, ms: f32, curve: Curve) -> f32 {
        self.drive(key, [0.0; 4], [target; 4], ms, curve)[0]
    }
    /// Same as `to` for an ARGB colour.
    pub fn color(&mut self, key: Key, argb: u32, ms: f32) -> u32 {
        let to = argb.to_be_bytes().map(f32::from);
        let v = self.drive(key, to, to, ms, Curve::Ease);
        u32::from_be_bytes(v.map(|c| c.round().clamp(0.0, 255.0) as u8))
    }
    pub fn forget(&mut self, drop: impl Fn(Key) -> bool) {
        self.tracks.retain(|k, _| !drop(*k));
    }
    /// Starts a one-shot effect.
    pub fn kick(&mut self, key: Key, ms: f32) {
        if !self.instant {
            self.tracks.insert(
                key,
                Track {
                    from: [0.0; 4],
                    to: [1.0; 4],
                    start: Instant::now(),
                    ms,
                    curve: Curve::Out,
                },
            );
        }
    }
    /// Linear progress of a one-shot effect, or `None` when it is over.
    pub fn pulse(&self, key: Key) -> Option<f32> {
        let t = self.tracks.get(&key)?.time(self.now);
        (t < 1.0).then_some(t)
    }
    /// Tooltip visibility: waits before the first, then follows the mouse at once.
    pub fn tooltip(&mut self, id: Option<usize>) -> f32 {
        const WAIT: Duration = Duration::from_millis(350);
        const FADE: Duration = Duration::from_millis(125);
        let Some(id) = id else {
            self.tip = None;
            return 0.0;
        };
        if self.instant {
            return 1.0;
        }
        let now = self.now;
        let since = match self.tip {
            Some((old, at)) if old == id => at,
            Some((_, at)) if now.saturating_duration_since(at) >= WAIT => {
                now.checked_sub(WAIT + FADE).unwrap_or(at)
            }
            _ => now,
        };
        self.tip = Some((id, since));
        self.keep(since + WAIT + FADE);
        self.hold = self.hold.filter(|t| *t > now);
        let shown = now.saturating_duration_since(since).saturating_sub(WAIT);
        Curve::Out.at(shown.as_secs_f32() / FADE.as_secs_f32())
    }
}
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let (a, b) = (a.to_be_bytes(), b.to_be_bytes());
    u32::from_be_bytes(std::array::from_fn(|i| {
        lerp(a[i] as f32, b[i] as f32, t.clamp(0.0, 1.0)).round() as u8
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    const K: Key = (Part::Slide, 1);
    fn at(m: &mut Motion, zero: Instant, ms: u64) {
        m.begin(zero + Duration::from_millis(ms));
    }
    #[test]
    fn curves_are_monotonic_and_bounded() {
        for c in [Curve::Ease, Curve::Out, Curve::InOut] {
            assert_eq!((c.at(0.0), c.at(1.0)), (0.0, 1.0));
            let mut last = 0.0;
            for i in 1..=100 {
                let v = c.at(i as f32 / 100.0);
                assert!(v >= last - 1e-3 && v <= 1.001);
                last = v;
            }
        }
        assert!(Curve::Out.at(0.3) > 0.7);
    }
    #[test]
    fn first_value_is_final_then_transitions() {
        let (mut m, zero) = (Motion::new(false), Instant::now());
        at(&mut m, zero, 0);
        assert_eq!(m.to(K, 5.0, 100.0, Curve::Out), 5.0);
        assert!(!m.busy());
        assert_eq!(m.to(K, 9.0, 100.0, Curve::Out), 5.0);
        assert!(m.busy());
        at(&mut m, zero, 50);
        let half = m.to(K, 9.0, 100.0, Curve::Out);
        assert!(half > 5.0 && half < 9.0);
        // Reversed midway: continues from the current value.
        assert_eq!(m.to(K, 5.0, 100.0, Curve::Out), half);
        at(&mut m, zero, 150);
        assert_eq!(m.to(K, 5.0, 100.0, Curve::Out), 5.0);
        assert!(!m.busy());
    }
    #[test]
    fn effects_end_and_tests_stay_still() {
        let mut m = Motion::new(false);
        m.kick(K, 100.0);
        assert!(m.busy());
        let zero = Instant::now();
        at(&mut m, zero, 0);
        assert!(m.pulse(K).is_some());
        at(&mut m, zero, 200);
        assert!(m.pulse(K).is_none() && !m.busy());
        let mut still = Motion::new(true);
        still.kick(K, 100.0);
        assert_eq!(still.enter(K, 1.0, 100.0, Curve::Out), 1.0);
        assert!(still.pulse(K).is_none() && !still.busy());
    }
    #[test]
    fn tooltip_waits_once() {
        let (mut m, zero) = (Motion::new(false), Instant::now());
        at(&mut m, zero, 0);
        assert_eq!(m.tooltip(Some(1)), 0.0);
        assert!(m.busy());
        at(&mut m, zero, 600);
        assert_eq!(m.tooltip(Some(1)), 1.0);
        assert!(!m.busy());
        assert_eq!(m.tooltip(Some(2)), 1.0);
        m.tooltip(None);
        assert_eq!(m.tooltip(Some(2)), 0.0);
    }
    #[test]
    fn colours_blend() {
        assert_eq!(mix(0xff000000, 0xffffffff, 0.0), 0xff000000);
        assert_eq!(mix(0xff000000, 0xffffffff, 1.0), 0xffffffff);
    }
}
