//! The living background of the home screen: orange plates of glass that breathe
//! in place, and the fluted sheets over them. The graphics card draws it
//! (`assets\cena.hlsl`) and the picture comes back as a `Surface`, under the
//! interface. It only moves while the window has the focus; hidden, everything
//! is given back.
use super::*;
use capture::{call, Com, DeviceFn, Library, Map, Ptr, Texture};
use std::time::Instant;

const VS: &[u8] = include_bytes!("../assets/tela.cso");
const PLATES: &[u8] = include_bytes!("../assets/cena.cso");
const SHEETS: &[u8] = include_bytes!("../assets/vidro.cso");
/// Plates that can be on screen, one of them coming or going.
const N: usize = 13;
/// How open the fan of plates is: at rest, recording and with the replay on.
const REST: f32 = 0.42;
const FILMING: f32 = 0.66;
/// The breathing, in seconds.
const BREATH: f32 = 4.4;
/// How far the ball goes from the middle of the plate.
const FREE: f32 = 0.135;
/// How much of that the viewfinder around it goes along.
const DRAG: f32 = 0.24;
/// Where the plates look while nothing happens, and their tilt.
const TURN: (f32, f32, f32) = (0.46, 0.06, 0.04);

const CREAM: u32 = 0xfff1e2;
const RED: u32 = 0xff2036;
const GREEN: u32 = 0x35e08f;
const AMBER: u32 = 0xffb52e;

/// A fluted sheet, in device pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sheet {
    pub r: R,
    pub radius: i32,
    /// How much of the tint covers the plates.
    pub tint: f32,
    pub flutes: f32,
    pub blur: f32,
}
/// Where the scene is drawn: the size of the window, the front plate and the sheets.
#[derive(Clone, PartialEq, Debug)]
pub struct Set {
    pub size: P,
    pub scale: f32,
    /// Middle of the front plate.
    pub spot: (f32, f32),
    /// Pixels per unit: the front plate is about one unit wide.
    pub unit: f32,
    pub sheets: Vec<Sheet>,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Frame {
    spot: [f32; 4],
    ball: [f32; 4],
    look: [f32; 4],
    wave: [f32; 4],
    axes: [[f32; 4]; 3],
    view: [f32; 4],
    d: [[f32; 4]; N],
    e: [[f32; 4]; N],
    b: [[f32; 4]; 4],
    c: [[f32; 4]; 4],
    m: [[f32; 4]; 4],
}
/// A value pulled towards a target.
#[derive(Clone, Copy, Default)]
struct Spring {
    at: f32,
    v: f32,
}
impl Spring {
    fn new(at: f32) -> Self {
        Self { at, v: 0. }
    }
    /// Returns whether it is still moving.
    fn go(&mut self, to: f32, pull: f32, brake: f32, h: f32) -> bool {
        self.v += ((to - self.at) * pull - self.v * brake) * h;
        self.at += self.v * h;
        if (to - self.at).abs() + self.v.abs() * 0.05 > 0.0012 {
            return true;
        }
        *self = Self::new(to);
        false
    }
}
struct Light {
    color: [f32; 3],
    /// From the front plate to the last, or back.
    outwards: bool,
    secs: f32,
    force: f32,
    from: f32,
}
/// What happened, to be told by the plates.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Capture,
    Clip,
}
pub struct Scene {
    gpu: Option<Gpu>,
    /// No graphics card would draw it: a still background takes its place.
    failed: bool,
    pub back: Option<Surface>,
    set: Option<Set>,
    last: Option<Instant>,
    /// Seconds of movement so far.
    t: f32,
    open: [Spring; N],
    /// Opening it comes from and goes to, and when it changed.
    from: f32,
    to: f32,
    turned: f32,
    gathered: f32,
    camera: Spring,
    mark: Spring,
    ball: [Spring; 2],
    /// The viewfinder, a little behind the ball.
    sight: [Spring; 2],
    /// Size of each plate: a click makes them swell, from the front to the back.
    swell: [Spring; N],
    /// When the plates were clicked, and how many have already answered.
    tapped: (f32, usize),
    size: Spring,
    /// How red the ball is.
    red: f32,
    /// The flow of the plates while recording, and its speed.
    flow: f32,
    speed: f32,
    breath: f32,
    light: Option<Light>,
    rec: bool,
    replay: bool,
    moving: bool,
}
impl Scene {
    pub fn new() -> Self {
        Self {
            gpu: None,
            failed: false,
            back: None,
            set: None,
            last: None,
            t: 0.,
            open: [Spring::new(REST); N],
            from: REST,
            to: REST,
            turned: -9.,
            gathered: -9.,
            camera: Spring::new(1.),
            mark: Spring::new(1.),
            ball: Default::default(),
            sight: Default::default(),
            swell: [Spring::new(1.); N],
            tapped: (0., N),
            size: Spring::new(1.),
            red: 0.,
            flow: 0.,
            speed: 0.,
            breath: 0.,
            light: None,
            rec: false,
            replay: false,
            moving: false,
        }
    }
    /// Gives back the memory of the card; the next frame asks for it again.
    pub fn rest(&mut self) {
        self.gpu = None;
        self.back = None;
        self.set = None;
        self.last = None;
        self.moving = false;
    }
    /// Something other than the breathing is moving: every refresh counts.
    /// Without a card the picture stands still, so there is never anything to wait for.
    pub fn busy(&self) -> bool {
        self.moving && !self.failed && !self.gpu.as_ref().is_some_and(|g| g.slow)
    }
    /// The card is fast enough to keep the plates breathing.
    pub fn lively(&self) -> bool {
        self.gpu.as_ref().is_some_and(|g| !g.slow)
    }
    fn shine(&mut self, color: u32, outwards: bool, secs: f32, force: f32) {
        self.light = Some(Light { color: linear(color), outwards, secs, force, from: self.t });
        self.moving = true;
    }
    pub fn act(&mut self, act: Act, still: bool) {
        if still {
            return;
        }
        match act {
            Act::Capture => {
                (self.mark.v, self.camera.v, self.size.v) = (-6.5, -0.55, -7.);
                self.shine(CREAM, true, 0.55, 0.8);
            }
            Act::Clip => {
                (self.gathered, self.mark.v) = (self.t, -3.5);
                self.shine(AMBER, false, 0.42, 1.);
            }
        }
    }
    /// The plates were clicked: the front one swells and comes back, and the others
    /// repeat it, each one less.
    pub fn tap(&mut self, still: bool) {
        if !still {
            self.tapped = (self.t, 0);
            self.moving = true;
        }
    }
    fn follow(&mut self, rec: bool, replay: bool, still: bool) {
        if rec != self.rec {
            self.rec = rec;
            if !still {
                if rec {
                    (self.camera.v, self.mark.v) = (1.1, 2.4);
                }
                self.shine(RED, rec, if rec { 0.6 } else { 0.35 }, if rec { 1. } else { 0.5 });
            }
        }
        if replay != self.replay {
            self.replay = replay;
            if !still {
                self.shine(GREEN, replay, if replay { 0.75 } else { 0.35 }, if replay { 0.8 } else { 0.4 });
            }
        }
    }
    /// One step of the movement. `alive` keeps the plates breathing.
    fn step(&mut self, dt: f32, mouse: Option<(f32, f32)>, alive: bool) {
        self.t += dt;
        let mut moving = false;
        let to = if self.replay { 1. } else if self.rec { FILMING } else { REST };
        if to != self.to {
            (self.from, self.to, self.turned) = (self.to, to, self.t);
        }
        let (opens, gather) = (self.to > self.from, self.t - self.gathered);
        let grown = if self.rec { 1.10 } else { 1. };
        let aim = mouse.map_or((0., 0.), |(x, y)| (FREE * x / x.hypot(80.), FREE * y / y.hypot(80.)));
        while self.tapped.1 < N && self.t - self.tapped.0 >= self.tapped.1 as f32 * 0.032 {
            let j = self.tapped.1;
            self.swell[j].v = 2.6 * 0.84f32.powi(j as i32);
            self.tapped.1 += 1;
        }
        moving |= self.tapped.1 < N;
        const STEPS: usize = 4;
        let h = dt / STEPS as f32;
        for _ in 0..STEPS {
            for (j, s) in self.open.iter_mut().enumerate() {
                // One after the other: the fan opens from the front and closes from the back.
                let wait = if opens { j as f32 * 0.026 } else { (N - 1 - j) as f32 * 0.010 };
                let mut to = if self.t - self.turned > wait { self.to } else { self.from };
                if gather < 0.17 + j as f32 * 0.012 {
                    to *= 0.22;
                }
                let (pull, brake) = if gather < 0.5 { (260., 26.) } else { (150., 19.) };
                moving |= s.go(to, pull, brake, h);
            }
            moving |= self.camera.go(grown, 130., 17., h);
            moving |= self.mark.go(grown, 300., 23., h);
            for (i, to) in [aim.0, aim.1].into_iter().enumerate() {
                // Close behind the mouse; what holds the ball is heavier.
                moving |= self.ball[i].go(to, 1600., 76., h);
                moving |= self.sight[i].go(to * DRAG, 420., 38., h);
            }
            for s in &mut self.swell {
                moving |= s.go(1., 230., 18., h);
            }
            moving |= self.size.go(1., 420., 26., h);
        }
        let red = self.rec as u8 as f32;
        self.red += (red - self.red) * (1. - (-dt / 0.055).exp());
        if (red - self.red).abs() < 0.004 {
            self.red = red;
        }
        moving |= self.red != red || gather < 0.5 || self.t - self.turned < 0.4;
        self.light = self.light.take().filter(|l| self.t - l.from <= l.secs * 1.35);
        moving |= self.light.is_some();
        if alive {
            self.breath += dt;
            let on = self.rec || self.replay;
            // Recording makes the plates run; at the end they finish the last one.
            let aim = if self.rec {
                0.62
            } else if self.replay {
                0.34
            } else if self.flow > 0. {
                ((1. - self.flow) * 1.5).max(0.16)
            } else {
                0.
            };
            self.speed += (aim - self.speed) * (1. - (-dt * 5.).exp());
            self.flow += self.speed * dt;
            if self.flow >= 1. {
                self.flow = if on { self.flow - 1. } else { 0. };
            }
            if !on && self.flow == 0. {
                self.speed = 0.;
            }
        }
        self.moving = moving;
    }
    /// Everything at its final place, for pictures and for who turned animations off.
    fn settle(&mut self) {
        let to = if self.replay { 1. } else if self.rec { FILMING } else { REST };
        (self.from, self.to) = (to, to);
        self.open = [Spring::new(to); N];
        let grown = if self.rec { 1.10 } else { 1. };
        (self.camera, self.mark) = (Spring::new(grown), Spring::new(grown));
        (self.ball, self.sight, self.size) = (Default::default(), Default::default(), Spring::new(1.));
        (self.swell, self.tapped) = ([Spring::new(1.); N], (0., N));
        self.red = self.rec as u8 as f32;
        (self.flow, self.speed, self.breath) = (0., 0., 0.);
        (self.light, self.moving) = (None, false);
    }
    fn frame(&self, set: &Set, still: bool) -> Frame {
        let (sa, ca) = TURN.0.sin_cos();
        let (sb, cb) = TURN.1.sin_cos();
        let (x, y) = ([ca, 0., -sa], [-sa * sb, cb, -ca * sb]);
        let (sg, cg) = TURN.2.sin_cos();
        let mix = |p: [f32; 3], a: f32, q: [f32; 3], b: f32| [p[0] * a + q[0] * b, p[1] * a + q[1] * b, p[2] * a + q[2] * b, 0.];
        let axes = [mix(x, cg, y, sg), mix(x, -sg, y, cg), [sa * cb, sb, ca * cb, 0.]];
        let w = self.breath * std::f32::consts::TAU / BREATH;
        let deep = if still { 0. } else { 1. };
        let wave = |d: f32| {
            let Some(l) = &self.light else { return 0. };
            let p = (self.t - l.from) / l.secs;
            let c = if l.outwards { -1. + p * 14. } else { 12. - p * 14. };
            (-((d - c) / 1.5).powi(2)).exp() * l.force * ((1.35 - p) * 4.).clamp(0., 1.)
        };
        let (mut d, mut e) = ([[0.; 4]; N], [[0.; 4]; N]);
        for i in 0..N {
            let age = if i == 0 { 0. } else { (i - 1) as f32 + self.flow };
            let j = (age as usize).min(N - 2);
            let f = (age - j as f32).min(1.);
            let open = self.open[j].at + (self.open[j + 1].at - self.open[j].at) * f;
            let there = match i {
                1 if self.flow == 0. => 0.,
                1 => (self.flow / 0.45).min(1.),
                12 => 1. - self.flow,
                _ => 1.,
            };
            d[i] = [age * open * (1. + 0.055 * deep * (w - age * 0.16).sin()), there, wave(age), age];
            e[i][1] = self.swell[j].at + (self.swell[j + 1].at - self.swell[j].at) * f;
            e[i][0] = 1. + 0.13 * deep * (w - age * 0.42).sin();
        }
        let (idle, live) = (linear(0xfff3ea), linear(RED));
        let ball = |i: usize| idle[i] + (live[i] - idle[i]) * self.red;
        let color = self.light.as_ref().map_or([0.; 3], |l| l.color);
        let mut out = Frame {
            spot: [set.spot.0, set.spot.1, set.unit, self.sight[0].at],
            ball: [ball(0), ball(1), ball(2), self.size.at],
            look: [
                self.ball[0].at,
                self.ball[1].at,
                self.camera.at * (1. + 0.006 * deep * w.sin()),
                self.mark.at,
            ],
            wave: [color[0], color[1], color[2], set.sheets.len().min(4) as f32],
            axes,
            view: [set.size.0 as f32, set.size.1 as f32, set.scale, self.sight[1].at],
            d,
            e,
            b: [[0.; 4]; 4],
            c: [[0.; 4]; 4],
            m: [[0.; 4]; 4],
        };
        let k = set.scale;
        for (i, s) in set.sheets.iter().take(4).enumerate() {
            out.b[i] = [s.r.0 as f32 / k, s.r.1 as f32 / k, s.r.2 as f32 / k, s.r.3 as f32 / k];
            out.c[i] = [26. / 255., 5. / 255., 3. / 255., s.tint];
            out.m[i] = [s.radius as f32 / k, 2., s.flutes, s.blur];
        }
        out
    }
    /// Moves the scene to `now` and draws it. `mouse` is in logical units from
    /// the middle of the front plate, upwards.
    pub unsafe fn draw(&mut self, now: Instant, set: Set, live: (bool, bool), mouse: Option<(f32, f32)>, alive: bool, still: bool) {
        self.follow(live.0, live.1, still);
        let slow = self.gpu.as_ref().is_some_and(|g| g.slow);
        if still || slow || self.failed {
            self.settle();
        } else {
            // After a pause the movement goes on from where it was.
            let dt = self.last.map_or(0., |t| now.saturating_duration_since(t).as_secs_f32().min(0.034));
            self.step(dt, mouse, alive);
        }
        self.last = Some(now);
        let calm = alive && !self.moving;
        let frame = self.frame(&set, still || slow);
        let fits = self.back.as_ref().is_some_and(|b| (b.w, b.h) == set.size);
        if !fits {
            self.back = Surface::new(set.size.0, set.size.1);
        }
        let Some(back) = self.back.as_mut() else { return };
        if !self.failed {
            for _ in 0..2 {
                if self.gpu.is_none() {
                    self.gpu = Gpu::new();
                }
                if self.gpu.as_mut().is_some_and(|g| g.draw(&frame, back, calm)) {
                    self.set = Some(set);
                    return;
                }
                // The driver was updated or the card was taken away: once more.
                self.gpu = None;
            }
            self.failed = true;
        }
        plain(back, &set);
        self.settle();
        self.set = Some(set);
    }
    /// The picture kept is the one wanted, and nothing in it moves.
    pub fn settled(&self, set: &Set, live: (bool, bool), still: bool) -> bool {
        // A processor doing the work of the card draws only what changed.
        let still = still || self.failed || self.gpu.as_ref().is_some_and(|g| g.slow);
        still && self.fits(set) && (self.rec, self.replay) == live
    }
    /// The picture kept is still good for this window.
    pub fn fits(&self, set: &Set) -> bool {
        self.back.is_some() && self.set.as_ref() == Some(set)
    }
    #[cfg(test)]
    pub fn fail(&mut self) {
        self.failed = true;
    }
}
fn linear(c: u32) -> [f32; 3] {
    [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| (v as f32 / 255.).powf(2.2))
}
/// Without a graphics card: the same colours, still, and the sheets.
unsafe fn plain(back: &mut Surface, set: &Set) {
    let (w, h) = (back.w as usize, back.h as f32);
    for (y, row) in back.pixels().chunks_exact_mut(w).enumerate() {
        for (x, p) in row.iter_mut().enumerate() {
            let (dx, dy) = ((x as f32 - set.spot.0) / set.unit, (y as f32 - set.spot.1) / h);
            let k = (-(dx * dx + dy * dy * 4.)).exp();
            let part = |a: f32, b: f32| (a + (b - a) * k) as u32;
            *p = 0xff00_0000 | part(11., 82.) << 16 | part(2., 22.) << 8 | part(3., 12.);
        }
    }
    let (w, h) = (set.unit * 1.02, set.unit * 0.655);
    for i in (0..8).rev() {
        let x = set.spot.0 - w / 2. + i as f32 * set.unit * 0.07;
        let r = (x, set.spot.1 - h / 2., w, h);
        let c = [0xff7e1f, 0xfa6a18, 0xf45412, 0xe8400e, 0xc9300d, 0xa3230c, 0x7a190b, 0x561109][i];
        round_f(back.dc, r, set.unit * 0.085, 0xff00_0000 | c, 0);
    }
    for s in &set.sheets {
        round_argb(back.dc, s.r, s.radius, 0xd81a_0503, 0x50ff_f4ec);
    }
}

/// The two passes and everything they need, on the default graphics card.
struct Gpu {
    /// Kept loaded while the rest exists. Dropped last: fields drop in order.
    parts: Parts,
    size: P,
    targets: Option<Targets>,
    /// Drawn by the processor.
    slow: bool,
    _dll: Library,
}
struct Parts {
    vs: Com,
    plates: Com,
    sheets: Com,
    sampler: Com,
    buffer: Com,
    ctx: Com,
    device: Com,
}
struct Targets {
    /// The plates, with smaller copies for the blur, and the finished picture.
    plates: (Com, Com, Com),
    done: (Com, Com),
    staging: Com,
}
#[repr(C)]
struct Port {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    near: f32,
    far: f32,
}
impl Gpu {
    unsafe fn new() -> Option<Self> {
        // Hardware first, then the drawing by processor that comes with Windows.
        Self::with(1).or_else(|| Self::with(5))
    }
    unsafe fn with(kind: u32) -> Option<Self> {
        let dll = Library::load("d3d11.dll")?;
        let create: DeviceFn = std::mem::transmute(GetProcAddress(dll.0, c"D3D11CreateDevice".as_ptr().cast())?);
        let (mut device, mut ctx, mut level) = (Com::default(), Com::default(), 0u32);
        // One thread, and no helper threads of the driver.
        let flags = 0x1 | 0x8 | 0x20;
        let level_at = (&mut level as *mut u32).cast();
        if create(null_mut(), kind, null_mut(), flags, null_mut(), 0, 7, &mut device.0, level_at, &mut ctx.0) != 0 || level < 0xa000 {
            return None;
        }
        let mut parts = Parts {
            vs: Com::default(),
            plates: Com::default(),
            sheets: Com::default(),
            sampler: Com::default(),
            buffer: Com::default(),
            ctx,
            device,
        };
        type Make = (Ptr, usize, Ptr, *mut Ptr);
        let shader = |slot: usize, code: &[u8], out: &mut Com| {
            let (p, n): (Ptr, usize) = (code.as_ptr() as Ptr, code.len());
            let _: Option<Make> = None;
            call!(parts.device,slot,(Ptr,usize,Ptr,*mut Ptr)->i32,p,n,null_mut(),&mut out.0) == 0
        };
        let (mut vs, mut plates, mut sheets) = (Com::default(), Com::default(), Com::default());
        if !shader(12, VS, &mut vs) || !shader(15, PLATES, &mut plates) || !shader(15, SHEETS, &mut sheets) {
            return None;
        }
        (parts.vs, parts.plates, parts.sheets) = (vs, plates, sheets);
        // Linear in every direction, mirrored past the edges.
        let sampler: [u32; 13] = [0x15, 2, 2, 2, 0, 1, 1, 0, 0, 0, 0, 0, f32::MAX.to_bits()];
        if call!(parts.device,23,(*const u32,*mut Ptr)->i32,sampler.as_ptr(),&mut parts.sampler.0) != 0 {
            return None;
        }
        let buffer: [u32; 6] = [size_of::<Frame>() as u32, 0, 4, 0, 0, 0];
        if call!(parts.device,3,(*const u32,Ptr,*mut Ptr)->i32,buffer.as_ptr(),null_mut(),&mut parts.buffer.0) != 0 {
            return None;
        }
        Some(Self { parts, size: (0, 0), targets: None, slow: kind == 5, _dll: dll })
    }
    unsafe fn texture(&self, mips: bool, cpu: bool) -> Option<Com> {
        let (usage, bind, cpu) = if cpu { (3, 0, 0x20000) } else { (0, 0x28, 0) };
        let desc = Texture {
            width: self.size.0 as u32,
            height: self.size.1 as u32,
            mips: !mips as u32,
            array: 1,
            format: 87,
            samples: 1,
            quality: 0,
            usage,
            bind,
            cpu,
            misc: mips as u32,
        };
        let mut out = Com::default();
        (call!(self.parts.device,5,(*const Texture,Ptr,*mut Ptr)->i32,&desc,null_mut(),&mut out.0) == 0).then_some(out)
    }
    /// A view of `texture`: 7 to be read by a shader, 9 to be drawn on.
    unsafe fn view(&self, slot: usize, texture: &Com) -> Option<Com> {
        let mut out = Com::default();
        (call!(self.parts.device,slot,(Ptr,Ptr,*mut Ptr)->i32,texture.0,null_mut(),&mut out.0) == 0).then_some(out)
    }
    unsafe fn resize(&mut self, size: P) -> Option<()> {
        if self.size == size && self.targets.is_some() {
            return Some(());
        }
        self.targets = None;
        self.size = size;
        let plates = self.texture(true, false)?;
        let done = self.texture(false, false)?;
        self.targets = Some(Targets {
            plates: (self.view(9, &plates)?, self.view(7, &plates)?, plates),
            done: (self.view(9, &done)?, done),
            staging: self.texture(false, true)?,
        });
        Some(())
    }
    /// `calm` gives the processor away while the card works: nobody is waiting.
    unsafe fn draw(&mut self, frame: &Frame, out: &mut Surface, calm: bool) -> bool {
        if self.resize((out.w, out.h)).is_none() {
            return false;
        }
        let (Some(t), p) = (&self.targets, &self.parts) else { return false };
        let ctx = &p.ctx;
        let none: Ptr = null_mut();
        call!(ctx,48,(Ptr,u32,Ptr,*const Frame,u32,u32)->(),p.buffer.0,0,null_mut(),frame,0,0);
        let port = Port { x: 0., y: 0., w: out.w as f32, h: out.h as f32, near: 0., far: 1. };
        call!(ctx,44,(u32,*const Port)->(),1,&port);
        call!(ctx,24,(u32)->(),4);
        call!(ctx,11,(Ptr,Ptr,u32)->(),p.vs.0,null_mut(),0);
        call!(ctx,16,(u32,u32,*const Ptr)->(),0,1,&p.buffer.0);
        call!(ctx,10,(u32,u32,*const Ptr)->(),0,1,&p.sampler.0);
        // What was read in the last frame is drawn on in this one.
        call!(ctx,8,(u32,u32,*const Ptr)->(),0,1,&none);
        call!(ctx,33,(u32,*const Ptr,Ptr)->(),1,&t.plates.0.0,null_mut());
        call!(ctx,9,(Ptr,Ptr,u32)->(),p.plates.0,null_mut(),0);
        call!(ctx,13,(u32,u32)->(),3,0);
        call!(ctx,33,(u32,*const Ptr,Ptr)->(),1,&t.done.0.0,null_mut());
        call!(ctx,54,(Ptr)->(),t.plates.1.0);
        call!(ctx,8,(u32,u32,*const Ptr)->(),0,1,&t.plates.1.0);
        call!(ctx,9,(Ptr,Ptr,u32)->(),p.sheets.0,null_mut(),0);
        call!(ctx,13,(u32,u32)->(),3,0);
        call!(ctx,47,(Ptr,Ptr)->(),t.staging.0,t.done.1.0);
        let mut map: Map = zeroed();
        if calm {
            const DO_NOT_WAIT: u32 = 0x100000;
            const STILL_DRAWING: i32 = 0x887a000au32 as i32;
            call!(ctx,111,()->());
            for _ in 0..20 {
                Sleep(1);
                if call!(ctx,14,(Ptr,u32,u32,u32,*mut Map)->i32,t.staging.0,0,1,DO_NOT_WAIT,&mut map) != STILL_DRAWING {
                    break;
                }
            }
        }
        if map.ptr.is_null() && call!(ctx,14,(Ptr,u32,u32,u32,*mut Map)->i32,t.staging.0,0,1,0,&mut map) != 0 || map.ptr.is_null() {
            return false;
        }
        let w = out.w as usize;
        for (y, row) in out.pixels().chunks_exact_mut(w).enumerate() {
            let from = map.ptr.cast::<u8>().add(y * map.pitch as usize).cast::<u32>();
            row.copy_from_slice(std::slice::from_raw_parts(from, w));
        }
        call!(ctx,15,(Ptr,u32)->(),t.staging.0,0);
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    fn set(size: P) -> Set {
        let sheet = |r, tint, blur| Sheet { r, radius: 36, tint, flutes: 0.65, blur };
        let sheets = vec![sheet(R(28, 560, 608, 272), 0.46, 6.), sheet(R(652, 78, 460, 754), 0.60, 9.)];
        Set { size, scale: 1., spot: (297., 353.), unit: 430., sheets }
    }
    /// The plates in every state, to be looked at, and where the movement ends.
    #[test]
    fn plates_move_and_rest() {
        unsafe {
            let mut token = 0;
            let init = gp::GdiplusStartupInput { GdiplusVersion: 1, ..zeroed() };
            gp::GdiplusStartup(&mut token, &init, null_mut());
            fs::create_dir_all("target/qa").unwrap();
            let mut s = Scene::new();
            let zero = Instant::now();
            s.draw(zero, set((1140, 860)), (false, false), None, true, false);
            assert!(s.back.as_ref().unwrap().save(Path::new("target/qa/cena-parada.png")));
            let mut at = 0;
            let mut run = |s: &mut Scene, live, ms: u64, name: &str| {
                for _ in 0..ms / 16 {
                    at += 16;
                    s.draw(zero + Duration::from_millis(at), set((1140, 860)), live, None, true, false);
                }
                assert!(s.back.as_ref().unwrap().save(Path::new(&format!("target/qa/cena-{name}.png"))));
            };
            run(&mut s, (true, false), 240, "luz");
            if !s.lively() {
                return;
            }
            assert!(s.busy());
            run(&mut s, (true, false), 3000, "gravando");
            assert!(!s.busy(), "the red light never ends");
            run(&mut s, (true, true), 3000, "replay");
            s.tap(false);
            run(&mut s, (true, true), 96, "toque");
            assert!(s.swell[0].at > 1.03 && s.swell[0].at - s.swell[6].at > 0.01);
            run(&mut s, (true, true), 1500, "depois");
            assert!(!s.busy(), "the click never ends");
            // A computer without a card does not redraw for what it cannot show.
            s.tap(false);
            s.failed = true;
            assert!(!s.busy());
            (s.failed, s.moving) = (false, false);
            s.act(Act::Clip, false);
            run(&mut s, (true, true), 200, "clipe");
            run(&mut s, (false, false), 5000, "fim");
            assert!(!s.busy() && s.flow == 0. && s.red == 0.);
            // Without a card there is still something to look at.
            let mut plain = Scene::new();
            plain.fail();
            plain.draw(zero, set((1140, 860)), (false, false), None, true, false);
            assert!(plain.back.as_ref().unwrap().save(Path::new("target/qa/cena-sem-placa.png")));
            gp::GdiplusShutdown(token);
        }
    }
    #[test]
    #[ignore = "benchmark"]
    fn scene_cost() {
        unsafe {
            for size in [(1140, 860), (1920, 1009), (2560, 1440)] {
                for kind in [1, 5] {
                    let Some(gpu) = Gpu::with(kind) else { continue };
                    let mut s = Scene::new();
                    s.gpu = Some(gpu);
                    let frame = s.frame(&set(size), false);
                    let mut out = Surface::new(size.0, size.1).unwrap();
                    s.gpu.as_mut().unwrap().draw(&frame, &mut out, false);
                    let n = if kind == 1 { 120 } else { 5 };
                    let t = Instant::now();
                    for _ in 0..n {
                        assert!(s.gpu.as_mut().unwrap().draw(&frame, &mut out, false));
                    }
                    println!("{size:?} {} {:.2} ms", if kind == 1 { "card" } else { "processor" }, t.elapsed().as_secs_f64() * 1000. / n as f64);
                }
            }
        }
    }
}
