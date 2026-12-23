use super::*;
const BG: u32 = 0x101a21;
const PANEL: u32 = 0x1c3039;
const LINE: u32 = 0x304952;
const FG: u32 = 0xeff8f9;
const SOFT: u32 = 0xa8c2c9;
const MINT: u32 = 0x77ebc9;
const DARK: u32 = 0x0c302d;

pub struct Ui {
    pub dc: HDC,
    pub scale: f64,
    pub mouse: P,
    pub hits: Vec<(usize, R)>,
    pub w: i32,
    pub h: i32,
}
impl Ui {
    fn u(&self, n: i32) -> i32 {
        (n as f64 * self.scale).round() as i32
    }
    fn r(&self, x: i32, y: i32, w: i32, h: i32) -> R {
        R(self.u(x), self.u(y), self.u(w), self.u(h))
    }
    unsafe fn text(&self, x: i32, y: i32, w: i32, h: i32, s: &str, size: i32, bold: bool, c: u32) {
        label(self.dc, self.r(x, y, w, h), s, self.u(size), bold, c, false);
    }
    unsafe fn card(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        round(self.dc, self.r(x, y, w, h), self.u(23), c, LINE)
    }
    unsafe fn btn(&mut self, id: usize, x: i32, y: i32, w: i32, h: i32, s: &str, mode: u8) {
        let r = self.r(x, y, w, h);
        self.hits.push((id, r));
        let hover = r.inside(self.mouse);
        let (bg, edge, fg) = match mode {
            1 => (if hover { 0x28635c } else { 0x1c4948 }, 0x408d80, MINT),
            2 => (if hover { 0x9cffe0 } else { MINT }, MINT, DARK),
            3 => (
                if hover { 0x314953 } else { PANEL },
                if hover { MINT } else { PANEL },
                FG,
            ),
            _ => (
                if hover { 0x37545e } else { 0x253d47 },
                if hover { 0x638791 } else { 0x3b5660 },
                FG,
            ),
        };
        round(self.dc, r, self.u(16), bg, edge);
        label(
            self.dc,
            r,
            s,
            self.u(if h > 39 { 16 } else { 14 }),
            true,
            fg,
            true,
        );
    }
    unsafe fn settings(&mut self, a: &App) {
        let dc = self.dc;
        let s = |i| a.cfg.s(i);
        let v = &a.studio;
        let t = |i| v.s(i);
        fill(dc, R(0, 0, self.w, self.h), BG);
        let corners = [
            TRIVERTEX {
                x: 0,
                y: 0,
                Red: 0x2100,
                Green: 0x4200,
                Blue: 0x4800,
                Alpha: 0,
            },
            TRIVERTEX {
                x: self.w,
                y: self.u(140),
                Red: 0x1000,
                Green: 0x1a00,
                Blue: 0x2100,
                Alpha: 0,
            },
        ];
        let span = GRADIENT_RECT {
            UpperLeft: 0,
            LowerRight: 1,
        };
        GradientFill(
            dc,
            corners.as_ptr(),
            2,
            (&span as *const GRADIENT_RECT).cast(),
            1,
            GRADIENT_FILL_RECT_V,
        );
        let icon = LoadImageW(
            GetModuleHandleW(null()),
            1usize as _,
            IMAGE_ICON,
            self.u(48),
            self.u(48),
            LR_SHARED,
        );
        DrawIconEx(
            dc,
            self.u(28),
            self.u(25),
            if icon.is_null() { app_icon() } else { icon },
            self.u(48),
            self.u(48),
            0,
            null_mut(),
            DI_NORMAL,
        );
        self.text(91, 19, 200, 35, "Suite Print", 26, true, FG);
        self.text(
            92,
            53,
            270,
            21,
            &format!("{}   /   2.1.2", t(6)),
            14,
            false,
            SOFT,
        );
        let live = if v.rec {
            0xff797f
        } else if v.replay {
            MINT
        } else {
            SOFT
        };
        round(dc, self.r(320, 44, 10, 10), self.u(10), live, live);
        self.text(339, 30, 312, 38, &v.state(), 15, true, live);
        self.btn(49, 666, 30, 145, 39, s(49), 0);
        self.btn(FOLDER, 823, 30, 145, 39, t(5), 0);
        // Dedicated shortcuts stay visible even when the settings below are locked.
        for (i, x) in [26, 345, 664].into_iter().enumerate() {
            let id = [REC, REPLAY, CLIP][i];
            let active = (i == 0 && v.rec) || (i == 1 && v.replay);
            let accent = [0xff858a, MINT, 0x97c8ff][i];
            self.card(x, 101, 304, 146, if active { 0x203d42 } else { PANEL });
            round(dc, self.r(x + 19, 118, 44, 44), self.u(16), 0x112630, LINE);
            let stroke = |pts: &[P]| {
                let pts: Vec<_> = pts
                    .iter()
                    .map(|p| (self.u(x + 41 + p.0), self.u(140 + p.1)))
                    .collect();
                path(dc, &pts, accent, self.u(2), 0);
            };
            match i {
                0 => round(
                    dc,
                    self.r(x + 32, 131, 18, 18),
                    if active { 5 } else { self.u(18) },
                    accent,
                    accent,
                ),
                1 => {
                    let circle: Vec<_> = (0..27)
                        .map(|k| {
                            let theta = 3.65 + k as f64 * 0.197;
                            ((theta.cos() * 10.) as i32, (theta.sin() * 10.) as i32)
                        })
                        .collect();
                    stroke(&circle);
                    stroke(&[(-10, -11), (-9, -4), (-2, -5)]);
                    stroke(&[(0, -5), (0, 0), (4, 3)]);
                }
                _ => {
                    stroke(&[(-9, -10), (10, -10), (10, 10), (-9, 10), (-9, -10)]);
                    stroke(&[(-2, -4), (4, 0), (-2, 4), (-2, -4)]);
                }
            }
            self.text(x + 77, 113, 217, 29, names(i, v.lang), 18, true, FG);
            let area = self.r(x + 73, 143, 214, 30);
            self.hits.push((EDIT_KEY + i, area));
            let hover = area.inside(self.mouse);
            let ink = if !v.hot.active(i) {
                0xffbc83
            } else if hover {
                FG
            } else {
                MINT
            };
            round(
                dc,
                area,
                self.u(13),
                if hover { 0x285551 } else { 0x12282f },
                if hover { MINT } else { LINE },
            );
            self.text(x + 83, 143, 173, 30, &v.shortcut(i), 14, true, ink);
            let pencil = |pts: &[P]| {
                let pixels: Vec<_> = pts
                    .iter()
                    .map(|(dx, dy)| (self.u(x + 264 + dx), self.u(151 + dy)))
                    .collect();
                path(dc, &pixels, ink, self.u(1).max(1), 0)
            };
            pencil(&[(1, 13), (2, 9), (10, 1), (13, 4), (5, 12), (1, 13)]);
            pencil(&[(8, 3), (11, 6)]);
            let action = if i == 2 {
                format!("{}   ·   {} s", v.title(id), v.cfg.seconds)
            } else {
                v.title(id).into()
            };
            self.btn(
                id,
                x + 17,
                184,
                270,
                43,
                &action,
                if active {
                    1
                } else if i == 0 {
                    2
                } else {
                    0
                },
            );
        }
        self.card(26, 265, 463, 314, PANEL);
        self.card(505, 265, 463, 314, PANEL);
        self.text(47, 280, 401, 32, t(7), 19, true, FG);
        self.text(351, 282, 122, 30, "H.264  /  NVENC", 13, true, MINT);
        self.text(47, 315, 418, 24, t(24), 14, false, SOFT);
        self.btn(
            SIZE,
            47,
            347,
            130,
            36,
            if v.cfg.hd { "720p  ↔" } else { "1080p  ↔" },
            0,
        );
        self.btn(FPS, 185, 347, 128, 36, &format!("{} FPS  ↔", v.cfg.fps), 0);
        self.btn(
            RATE,
            321,
            347,
            144,
            36,
            &format!("{} Mb/s  ↔", v.cfg.rate),
            0,
        );
        self.text(47, 398, 409, 24, t(8), 15, true, FG);
        self.btn(
            AUDIO,
            47,
            428,
            183,
            36,
            t(if v.cfg.game { 10 } else { 9 }),
            if v.cfg.game { 1 } else { 0 },
        );
        let who = if v.cfg.game {
            v.target
                .as_ref()
                .map(|(_, n)| n.as_str())
                .unwrap_or_else(|| t(11))
        } else {
            t(25)
        };
        self.btn(GAME, 238, 428, 227, 36, &format!("{who}   ▾"), 0);
        self.text(
            47,
            469,
            417,
            22,
            t(if v.cfg.game { 29 } else { 28 }),
            13,
            false,
            SOFT,
        );
        fill(dc, self.r(47, 501, 418, 1), LINE);
        self.text(47, 511, 197, 39, t(12), 15, true, FG);
        self.btn(LESS, 264, 513, 38, 35, "−", 0);
        self.btn(
            LENGTH,
            309,
            513,
            111,
            35,
            &format!("{} s  ▾", v.cfg.seconds),
            1,
        );
        self.btn(MORE, 427, 513, 38, 35, "+", 0);
        let fraction = v.buffered as f64 / v.cfg.seconds as f64;
        fill(dc, self.r(47, 562, 418, 4), LINE);
        if fraction > 0. {
            fill(dc, self.r(47, 562, (418. * fraction) as i32, 4), MINT);
            if v.replay && v.buffered >= v.cfg.seconds {
                let offset = ((v.elapsed % v.cfg.seconds) * 402 / v.cfg.seconds) as i32;
                fill(dc, self.r(47 + offset, 560, 16, 8), FG);
            }
        }
        self.text(526, 280, 410, 32, t(26), 19, true, FG);
        self.text(526, 315, 420, 24, s(1), 14, false, SOFT);
        for (i, (name, flag)) in [("Ctrl", 2), ("Alt", 1), ("Shift", 4)].iter().enumerate() {
            self.btn(
                *flag as usize,
                526 + i as i32 * 60,
                347,
                54,
                36,
                name,
                (a.mods & flag != 0) as u8,
            );
        }
        self.btn(8, 706, 347, 95, 36, &format!("{}   ▾", key_name(a.key)), 0);
        self.btn(9, 807, 347, 140, 36, s(3), 1);
        self.text(
            526,
            387,
            420,
            28,
            &a.status,
            14,
            false,
            if a.error { 0xffbd8c } else { MINT },
        );
        self.text(526, 427, 228, 36, s(60), 15, true, FG);
        self.btn(
            10,
            798,
            427,
            149,
            36,
            &format!(
                "{}   ▾",
                if a.cfg.delay == 0 {
                    s(61).to_string()
                } else {
                    format!("{} s", a.cfg.delay)
                }
            ),
            0,
        );
        self.text(526, 468, 367, 38, s(48), 14, false, SOFT);
        let toggle = self.r(520, 465, 430, 40);
        self.hits.push((11, toggle));
        let on = a.cfg.quick;
        let c = if on {
            MINT
        } else if toggle.inside(self.mouse) {
            0x54727c
        } else {
            0x3a535f
        };
        round(dc, self.r(902, 476, 45, 23), self.u(23), c, c);
        let knob = if on { DARK } else { FG };
        round(
            dc,
            self.r(if on { 926 } else { 905 }, 479, 17, 17),
            self.u(17),
            knob,
            knob,
        );
        self.btn(13, 526, 517, 421, 43, s(4), 2);
        let note = if v.note.is_empty() {
            if v.replay {
                t(24)
            } else {
                t(18)
            }
        } else {
            &v.note
        };
        self.text(
            29,
            595,
            693,
            43,
            note,
            15,
            false,
            if v.bad { 0xffb598 } else { SOFT },
        );
        self.btn(12, 727, 596, 240, 41, s(5), 0);
        if let Some(d) = &v.hot.draft {
            self.hits.clear();
            if let Some(shade) = Surface::new(1, 1) {
                fill(shade.dc, R(0, 0, 1, 1), 0x050d14);
                AlphaBlend(
                    dc,
                    0,
                    0,
                    self.w,
                    self.h,
                    shade.dc,
                    0,
                    0,
                    1,
                    1,
                    BLENDFUNCTION {
                        BlendOp: 0,
                        BlendFlags: 0,
                        SourceConstantAlpha: 185,
                        AlphaFormat: 0,
                    },
                );
            }
            let b = d.binding;
            self.card(224, 176, 546, 308, PANEL);
            self.text(
                251,
                198,
                488,
                35,
                &format!("{}   ·   {}", s(6), names(d.index, v.lang)),
                21,
                true,
                FG,
            );
            self.text(251, 240, 492, 24, names(3, v.lang), 15, false, SOFT);
            for (i, (id, name, flag)) in [
                (KEY_CTRL, "Ctrl", MOD_CONTROL),
                (KEY_ALT, "Alt", MOD_ALT),
                (KEY_SHIFT, "Shift", MOD_SHIFT),
            ]
            .iter()
            .enumerate()
            {
                self.btn(
                    *id,
                    251 + 103 * i as i32,
                    285,
                    94,
                    44,
                    name,
                    (b.mods & flag != 0) as u8,
                );
            }
            self.btn(
                KEY_MENU,
                560,
                285,
                183,
                44,
                &format!("{}     ▾", key_name(b.key)),
                0,
            );
            if d.error.is_empty() {
                self.text(251, 343, 492, 33, &b.text(), 17, true, MINT);
            } else {
                self.text(251, 343, 492, 33, &d.error, 15, true, 0xffbc83);
            }
            fill(dc, self.r(251, 390, 492, 1), LINE);
            self.btn(KEY_DEFAULT, 251, 412, 143, 45, names(4, v.lang), 0);
            self.btn(KEY_CANCEL, 416, 412, 133, 45, s(39), 0);
            self.btn(KEY_SAVE, 559, 412, 184, 45, s(3), 2);
        }
    }
    unsafe fn selection(&self, a: &App) {
        let Some(shot) = &a.shot else { return };
        let dc = self.dc;
        let view = R(0, 0, self.w, self.h);
        shot.draw(dc, view);
        let r = a.selection();
        let saved = SaveDC(dc);
        if r.2 > 0 && r.3 > 0 {
            ExcludeClipRect(dc, r.0, r.1, r.0 + r.2, r.1 + r.3);
        }
        if let Some(shade) = Surface::new(1, 1) {
            fill(shade.dc, R(0, 0, 1, 1), 0x031017);
            AlphaBlend(
                dc,
                0,
                0,
                self.w,
                self.h,
                shade.dc,
                0,
                0,
                1,
                1,
                BLENDFUNCTION {
                    BlendOp: 0,
                    BlendFlags: 0,
                    SourceConstantAlpha: 138,
                    AlphaFormat: 0,
                },
            );
        }
        RestoreDC(dc, saved);
        if r.2 > 0 && r.3 > 0 {
            border(dc, r, MINT);
            let crop = r.source(view, shot.w, shot.h);
            let tag = R(r.0.min(self.w - 148), (r.1 - 37).max(4), 144, 30);
            round(dc, tag, 11, MINT, MINT);
            label(
                dc,
                tag,
                &format!("{} × {} px", crop.2, crop.3),
                15,
                true,
                DARK,
                true,
            );
        } else {
            let ww = self.u(580).min(self.w - 16);
            let hint = R((self.w - ww) / 2, self.u(26), ww, self.u(44));
            round(dc, hint, 18, BG, LINE);
            label(
                dc,
                hint,
                &format!("{}    ·    {}", a.cfg.s(15), a.cfg.s(59)),
                self.u(15),
                true,
                FG,
                true,
            );
        }
    }
    unsafe fn editor(&mut self, a: &App, d: &Doc) {
        let dc = self.dc;
        let s = |i| a.cfg.s(i);
        let w = (self.w as f64 / self.scale) as i32;
        let h = (self.h as f64 / self.scale) as i32;
        fill(dc, R(0, 0, self.w, self.h), 0x0c141a);
        fill(dc, self.r(0, 0, w + 2, 118), BG);
        let tools = [
            (20, 19, Tool::Pen, 100),
            (21, 50, Tool::Arrow, 72),
            (22, 51, Tool::Box, 103),
            (23, 52, Tool::Mask, 87),
            (24, 20, Tool::Text, 76),
            (25, 21, Tool::Image, 128),
        ];
        let mut x = 16;
        for (id, n, t, bw) in tools {
            self.btn(id, x, 13, bw, 38, s(n), (t == d.tool) as u8);
            x += bw + 6;
        }
        self.btn(26, w - 256, 13, 108, 38, s(53), 0);
        self.btn(27, w - 139, 13, 123, 38, s(23), 2);
        self.btn(28, 16, 65, 95, 36, s(55), 0);
        self.btn(29, 117, 65, 90, 36, s(56), 0);
        self.btn(30, 221, 65, 91, 36, &format!("    {}", s(22)), 0);
        round(dc, self.r(232, 76, 15, 15), self.u(15), d.ink, FG);
        if d.tool == Tool::Pen {
            self.btn(31, 323, 65, 140, 36, &format!("{}  ▾", s(24 + d.style)), 0);
        }
        if matches!(d.tool, Tool::Pen | Tool::Arrow | Tool::Box) {
            self.btn(32, 471, 65, 34, 36, "−", 0);
            self.btn(33, 509, 65, 76, 36, &format!("{} px", d.width), 3);
            self.btn(34, 589, 65, 34, 36, "+", 0);
        } else if d.tool == Tool::Text {
            self.btn(35, 324, 65, 198, 36, s(40), 0);
        }
        if w >= 1040 && d.tool != Tool::Image && d.tool != Tool::Mask {
            for (i, c) in SWATCHES.iter().enumerate() {
                let x = 643 + (i as i32) * 31;
                let r = self.r(x, 73, 20, 20);
                self.hits.push((70 + i, self.r(x - 4, 69, 28, 28)));
                if r.inside(self.mouse) || d.ink == *c {
                    round(dc, self.r(x - 3, 70, 26, 26), self.u(26), BG, MINT);
                }
                round(dc, r, self.u(20), *c, *c);
            }
        }
        self.btn(36, w - 210, 65, 36, 36, "−", 0);
        self.btn(37, w - 168, 65, 110, 36, s(57), 0);
        self.btn(38, w - 52, 65, 36, 36, "+", 0);
        let area = a.area();
        let v = d.view(area);
        let saved = SaveDC(dc);
        IntersectClipRect(dc, 0, area.1 - 6, self.w, area.1 + area.3 + 6);
        d.composed.draw(dc, v);
        if let Some(i) = d.selected {
            let b = d.layers[i].bounds;
            let r = R(
                v.0 + b.0 * v.2 / d.base.w,
                v.1 + b.1 * v.3 / d.base.h,
                b.2 * v.2 / d.base.w,
                b.3 * v.3 / d.base.h,
            );
            border(dc, r, MINT);
            fill(dc, R(r.0 + r.2 - 5, r.1 + r.3 - 5, 11, 11), MINT);
        }
        RestoreDC(dc, saved);
        fill(dc, self.r(0, h - 37, w + 1, 40), PANEL);
        let hint = if !a.notice.is_empty() {
            &a.notice
        } else {
            match d.tool {
                Tool::Text => s(if d.selected.is_some() { 32 } else { 29 }),
                Tool::Mask => s(62),
                Tool::Image => s(33),
                _ => s(64),
            }
        };
        self.text(15, h - 37, w - 270, 37, hint, 14, false, SOFT);
        self.text(
            w - 236,
            h - 37,
            230,
            37,
            &format!(
                "{} × {} px     ·     {}%",
                d.base.w,
                d.base.h,
                (v.2 as f64 * 100. / d.base.w as f64).round()
            ),
            14,
            true,
            MINT,
        );
        if !a.input.is_null() {
            let (x, y) = (w / 2 - 241, h / 2 - 132);
            self.card(x, y, 482, 264, PANEL);
            self.text(
                x + 20,
                y + 9,
                420,
                38,
                s(if d.selected.is_some() { 37 } else { 36 }),
                18,
                true,
                FG,
            );
            self.btn(35, x + 18, y + 206, 182, 39, s(40), 0);
            self.btn(39, x + 215, y + 206, 114, 39, s(39), 0);
            self.btn(40, x + 338, y + 206, 126, 39, s(38), 2);
        }
    }
}
pub unsafe fn paint(a: &mut App, dc: HDC) {
    let (w, h) = a.size;
    let Some(buf) = a
        .back
        .take()
        .filter(|b| (b.w, b.h) == (w, h))
        .or_else(|| Surface::new(w, h))
    else {
        return;
    };
    let mut ui = Ui {
        dc: buf.dc,
        scale: a.scale,
        mouse: a.mouse,
        hits: vec![],
        w,
        h,
    };
    match a.mode {
        Mode::Settings => ui.settings(a),
        Mode::Selection => ui.selection(a),
        Mode::Editor => {
            if let Some(doc) = &a.doc {
                ui.editor(a, doc)
            }
        }
    }
    a.hits = ui.hits;
    buf.draw(dc, R(0, 0, w, h));
    if a.mode != Mode::Settings {
        a.back = Some(buf);
    }
}
