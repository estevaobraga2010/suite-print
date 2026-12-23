use super::*;

// Neutral obsidian-graphite palette with restrained emerald accent.
const BG: u32 = 0x0c0f14;
const CARD: u32 = 0x141922;
const CARD_LIVE: u32 = 0x1d1519;
const CARD_REPLAY: u32 = 0x13201e;
const SURFACE: u32 = 0x1c2330;
const SURFACE_HOVER: u32 = 0x252e3f;
const WELL: u32 = 0x0e1218;
const EDGE: u32 = 0x18ffffff;
const EDGE_HOVER: u32 = 0x30ffffff;
const DIVIDER: u32 = 0x1e2532;
const FG: u32 = 0xf2f5f9;
const SOFT: u32 = 0x8e99ab;
const MUTED: u32 = 0x626e82;
const ACCENT: u32 = 0x34d399;
const ACCENT_HOVER: u32 = 0x5eead4;
const ACCENT_SOFT: u32 = 0x142b26;
const ACCENT_EDGE: u32 = 0x5934d399;
const DARK: u32 = 0x062119;
const REC_INK: u32 = 0xf87171;
const REC_SOFT: u32 = 0x2e181b;
const REC_EDGE: u32 = 0x66f87171;
const CLIP_INK: u32 = 0x60a5fa;
const WARN: u32 = 0xfbbf24;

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
    unsafe fn text_right(
        &self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        size: i32,
        bold: bool,
        c: u32,
    ) {
        let rc = self.r(x, y, w, h);
        let name = if bold {
            "Segoe UI Semibold"
        } else {
            "Segoe UI"
        };
        let font = CreateFontW(
            -self.u(size),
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
        let old = SelectObject(self.dc, font);
        SetTextColor(self.dc, bgr(c));
        SetBkMode(self.dc, TRANSPARENT as _);
        DrawTextW(
            self.dc,
            wide(s).as_ptr(),
            -1,
            &mut rc.win(),
            DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_RIGHT | DT_END_ELLIPSIS,
        );
        SelectObject(self.dc, old);
        DeleteObject(font);
    }
    unsafe fn card(&self, x: i32, y: i32, w: i32, h: i32, c: u32, edge: u32) {
        round_argb(
            self.dc,
            self.r(x, y, w, h),
            self.u(14),
            0xff00_0000 | c,
            edge,
        );
    }
    unsafe fn pill_btn(
        &mut self,
        id: usize,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        mode: u8,
        radius: i32,
    ) {
        let r = self.r(x, y, w, h);
        self.hits.push((id, r));
        let hover = r.inside(self.mouse);
        // 0: neutral surface, 1: active emerald tint, 2: primary emerald solid,
        // 3: subtle well/value, 4: active recording red tint, 5: ghost button
        let (bg, edge, fg) = match mode {
            1 => (
                0xff00_0000 | if hover { 0x1b3b33 } else { ACCENT_SOFT },
                ACCENT_EDGE,
                ACCENT,
            ),
            2 => (
                0xff00_0000 | if hover { ACCENT_HOVER } else { ACCENT },
                0,
                DARK,
            ),
            3 => (
                0xff00_0000 | if hover { SURFACE_HOVER } else { WELL },
                if hover { ACCENT_EDGE } else { EDGE },
                FG,
            ),
            4 => (
                0xff00_0000 | if hover { 0x3f1e23 } else { REC_SOFT },
                REC_EDGE,
                REC_INK,
            ),
            5 => (
                if hover {
                    0xff00_0000 | SURFACE
                } else {
                    0x0000_0000
                },
                if hover { EDGE_HOVER } else { EDGE },
                if hover { FG } else { SOFT },
            ),
            _ => (
                0xff00_0000 | if hover { SURFACE_HOVER } else { SURFACE },
                if hover { EDGE_HOVER } else { EDGE },
                FG,
            ),
        };
        round_argb(self.dc, r, self.u(radius), bg, edge);
        label(
            self.dc,
            r,
            s,
            self.u(if h > 40 { 14 } else { 13 }),
            true,
            fg,
            true,
        );
    }
    unsafe fn btn(&mut self, id: usize, x: i32, y: i32, w: i32, h: i32, s: &str, mode: u8) {
        self.pill_btn(id, x, y, w, h, s, mode, 9);
    }
    unsafe fn settings(&mut self, a: &App) {
        let dc = self.dc;
        let s = |i| a.cfg.s(i);
        let v = &a.studio;
        let t = |i| v.s(i);

        // Deep obsidian canvas with a very subtle top ambient glow.
        fill(dc, R(0, 0, self.w, self.h), BG);
        let corners = [
            TRIVERTEX {
                x: 0,
                y: 0,
                Red: 0x1500,
                Green: 0x1c00,
                Blue: 0x2600,
                Alpha: 0,
            },
            TRIVERTEX {
                x: self.w,
                y: self.u(150),
                Red: 0x0c00,
                Green: 0x0f00,
                Blue: 0x1400,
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

        // Subtle futuristic top hairline accent.
        round_argb(
            dc,
            R(0, 0, self.w, self.u(2).max(1)),
            0,
            if v.rec {
                0xcc00_0000 | REC_INK
            } else if v.replay {
                0xaa00_0000 | ACCENT
            } else {
                0x4434_d399
            },
            0,
        );

        // Header
        let icon = LoadImageW(
            GetModuleHandleW(null()),
            1usize as _,
            IMAGE_ICON,
            self.u(42),
            self.u(42),
            LR_SHARED,
        );
        DrawIconEx(
            dc,
            self.u(28),
            self.u(26),
            if icon.is_null() { app_icon() } else { icon },
            self.u(42),
            self.u(42),
            0,
            null_mut(),
            DI_NORMAL,
        );
        self.text(84, 21, 185, 30, "Suite Print", 22, true, FG);
        round_argb(dc, self.r(235, 29, 52, 18), self.u(9), 0x18_ffffff, EDGE);
        label(dc, self.r(235, 29, 52, 18), "2.1.2", self.u(10), true, SOFT, true);
        self.text(85, 51, 215, 20, t(6), 12, false, MUTED);

        // Live status capsule
        let (live_ink, live_bg, live_edge) = if v.rec {
            (REC_INK, 0xff00_0000 | REC_SOFT, REC_EDGE)
        } else if v.replay {
            (ACCENT, 0xff00_0000 | ACCENT_SOFT, ACCENT_EDGE)
        } else {
            (SOFT, 0xff00_0000 | CARD, EDGE)
        };
        round_argb(dc, self.r(314, 31, 326, 34), self.u(17), live_bg, live_edge);
        round_argb(dc, self.r(330, 44, 8, 8), self.u(4), 0xff00_0000 | live_ink, 0);
        self.text(348, 31, 280, 34, &v.state(), 13, true, live_ink);

        self.pill_btn(49, 682, 31, 136, 34, s(49), 5, 10);
        self.pill_btn(FOLDER, 830, 31, 136, 34, t(5), 5, 10);

        // Top action cards: Recording, Replay, Clip
        for (i, x) in [26, 345, 664].into_iter().enumerate() {
            let id = [REC, REPLAY, CLIP][i];
            let active = (i == 0 && v.rec) || (i == 1 && v.replay);
            let accent = [REC_INK, ACCENT, CLIP_INK][i];
            let (card_bg, card_edge) = if i == 0 && active {
                (CARD_LIVE, REC_EDGE)
            } else if i == 1 && active {
                (CARD_REPLAY, ACCENT_EDGE)
            } else {
                (CARD, EDGE)
            };
            self.card(x, 96, 304, 152, card_bg, card_edge);

            // Clean active indicator bar at top of card
            if active {
                round_argb(
                    dc,
                    self.r(x + 22, 96, 260, 2),
                    self.u(1),
                    0xff00_0000 | accent,
                    0,
                );
            }

            // Borderless tinted icon badge
            round_argb(
                dc,
                self.r(x + 18, 114, 42, 42),
                self.u(11),
                0x1a00_0000 | accent,
                0,
            );
            let stroke = |pts: &[P]| {
                let pts: Vec<_> = pts
                    .iter()
                    .map(|p| (self.u(x + 39 + p.0), self.u(135 + p.1)))
                    .collect();
                path(dc, &pts, accent, self.u(2).max(1), 0);
            };
            match i {
                0 => {
                    if active {
                        round_argb(
                            dc,
                            self.r(x + 31, 127, 16, 16),
                            self.u(4),
                            0xff00_0000 | accent,
                            0,
                        );
                    } else {
                        round_argb(
                            dc,
                            self.r(x + 30, 126, 18, 18),
                            self.u(9),
                            0xff00_0000 | accent,
                            0,
                        );
                    }
                }
                1 => {
                    replay_icon(
                        dc,
                        self.u(x + 39) as f32,
                        self.u(135) as f32,
                        self.u(9) as f32,
                        accent,
                        (self.scale * 1.9).max(1.4) as f32,
                    );
                }
                _ => {
                    stroke(&[(-8, -9), (9, -9), (9, 9), (-8, 9), (-8, -9)]);
                    stroke(&[(-2, -4), (4, 0), (-2, 4), (-2, -4)]);
                }
            }

            self.text(x + 74, 110, 212, 26, names(i, v.lang), 16, true, FG);

            // Clickable shortcut pill (keeps bounds covering test coordinates)
            let area = self.r(x + 73, 143, 214, 30);
            self.hits.push((EDIT_KEY + i, area));
            let hover = area.inside(self.mouse);
            let ink = if !v.hot.active(i) {
                WARN
            } else if hover {
                FG
            } else {
                SOFT
            };
            round_argb(
                dc,
                area,
                self.u(8),
                0xff00_0000 | if hover { SURFACE_HOVER } else { WELL },
                if hover { EDGE_HOVER } else { EDGE },
            );
            self.text(x + 84, 143, 172, 30, &v.shortcut(i), 12, true, ink);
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
            let btn_mode = if i == 0 && active {
                4
            } else if i == 1 && active {
                1
            } else if i == 0 {
                2
            } else {
                0
            };
            self.pill_btn(id, x + 17, 188, 270, 42, &action, btn_mode, 10);
        }

        // Bottom two configuration cards
        self.card(26, 266, 463, 314, CARD, EDGE);
        self.card(505, 266, 463, 314, CARD, EDGE);

        // --- Left Card: Video & Replay ---
        self.text(47, 282, 240, 28, t(7), 16, true, FG);
        self.pill_btn(
            CODEC,
            306,
            283,
            88,
            26,
            if v.cfg.hevc { "HEVC" } else { "H.264" },
            if v.cfg.hevc { 1 } else { 3 },
            13,
        );
        self.pill_btn(
            RC,
            400,
            283,
            66,
            26,
            if v.cfg.vbr { "VBR" } else { "CBR" },
            if v.cfg.vbr { 1 } else { 3 },
            13,
        );
        self.text(47, 314, 418, 22, t(24), 12, false, MUTED);

        // Resolution, FPS, Bitrate row
        self.btn(
            SIZE,
            47,
            345,
            136,
            38,
            &format!("{}  ▾", v.cfg.res_label()),
            0,
        );
        self.btn(FPS, 191, 345, 128, 38, &format!("{} FPS", v.cfg.fps), 0);
        self.btn(
            RATE,
            327,
            345,
            139,
            38,
            &format!("{} Mb/s  ▾", v.cfg.rate),
            0,
        );

        // Audio source
        self.text(47, 399, 409, 22, t(8), 13, true, FG);
        self.btn(
            AUDIO,
            47,
            427,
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
        self.btn(GAME, 238, 427, 228, 36, &format!("{who}  ▾"), 0);
        self.text(
            47,
            468,
            417,
            20,
            t(if v.cfg.game { 29 } else { 28 }),
            12,
            false,
            MUTED,
        );

        fill(dc, self.r(47, 498, 419, 1), DIVIDER);

        // Replay duration & memory estimate (progress bar removed)
        let (ram_mb, disk_mb) = v.cfg.estimate_mb();
        self.text(47, 509, 180, 32, t(12), 13, true, FG);
        self.btn(LESS, 265, 510, 38, 34, "−", 0);
        self.btn(
            LENGTH,
            310,
            510,
            111,
            34,
            &format!("{} s  ▾", v.cfg.seconds),
            3,
        );
        self.btn(MORE, 428, 510, 38, 34, "+", 0);
        self.text(
            47,
            544,
            419,
            22,
            &format!("Estimativa:  ~{ram_mb} MB RAM  ·  ~{disk_mb} MB/min em disco"),
            11,
            false,
            MUTED,
        );

        // --- Right Card: Screen Capture ---
        self.text(526, 282, 410, 28, t(26), 16, true, FG);
        self.text(526, 314, 420, 22, s(1), 12, false, MUTED);
        for (i, (name, flag)) in [("Ctrl", 2), ("Alt", 1), ("Shift", 4)].iter().enumerate() {
            self.btn(
                *flag as usize,
                526 + i as i32 * 60,
                345,
                54,
                38,
                name,
                (a.mods & flag != 0) as u8,
            );
        }
        self.btn(8, 706, 345, 95, 38, &format!("{}  ▾", key_name(a.key)), 0);
        self.btn(9, 807, 345, 140, 38, s(3), 1);
        self.text(
            526,
            389,
            420,
            24,
            &a.status,
            12,
            false,
            if a.error { WARN } else { ACCENT },
        );

        fill(dc, self.r(526, 418, 421, 1), DIVIDER);

        self.text(526, 429, 228, 36, s(60), 13, true, FG);
        self.btn(
            10,
            798,
            429,
            149,
            36,
            &format!(
                "{}  ▾",
                if a.cfg.delay == 0 {
                    s(61).to_string()
                } else {
                    format!("{} s", a.cfg.delay)
                }
            ),
            0,
        );

        self.text(526, 471, 366, 34, s(48), 12, false, SOFT);
        let toggle = self.r(520, 469, 430, 38);
        self.hits.push((11, toggle));
        let on = a.cfg.quick;
        let track = if on {
            ACCENT
        } else if toggle.inside(self.mouse) {
            0x364154
        } else {
            0x262f3e
        };
        round_argb(dc, self.r(902, 477, 44, 22), self.u(11), 0xff00_0000 | track, 0);
        let knob = if on { DARK } else { FG };
        round_argb(
            dc,
            self.r(if on { 927 } else { 905 }, 480, 16, 16),
            self.u(8),
            0xff00_0000 | knob,
            0,
        );
        self.pill_btn(13, 526, 517, 421, 44, s(4), 2, 10);

        // Footer bar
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
            28,
            596,
            690,
            38,
            note,
            12,
            false,
            if v.bad { REC_INK } else { SOFT },
        );
        self.pill_btn(12, 728, 597, 238, 36, s(5), 5, 10);

        // Shortcut editor modal
        if let Some(d) = &v.hot.draft {
            self.hits.clear();
            if let Some(shade) = Surface::new(1, 1) {
                fill(shade.dc, R(0, 0, 1, 1), 0x05070b);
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
                        SourceConstantAlpha: 195,
                        AlphaFormat: 0,
                    },
                );
            }
            let b = d.binding;
            self.card(224, 176, 546, 308, CARD, EDGE_HOVER);
        self.text(
            251,
            198,
            488,
            34,
            &format!("{}   ·   {}", s(6), names(d.index, v.lang)),
            18,
            true,
            FG,
        );
            self.text(251, 238, 492, 22, names(3, v.lang), 13, false, SOFT);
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
                    282,
                    94,
                    44,
                    name,
                    (b.mods & flag != 0) as u8,
                );
            }
            self.btn(
                KEY_MENU,
                560,
                282,
                183,
                44,
                &format!("{}   ▾", key_name(b.key)),
                0,
            );
            if d.error.is_empty() {
                round_argb(
                    dc,
                    self.r(251, 340, 492, 36),
                    self.u(9),
                    0xff00_0000 | WELL,
                    EDGE,
                );
                label(
                    dc,
                    self.r(251, 340, 492, 36),
                    &b.text(),
                    self.u(15),
                    true,
                    ACCENT,
                    true,
                );
            } else {
                self.text(251, 343, 492, 33, &d.error, 13, true, WARN);
            }
            fill(dc, self.r(251, 392, 492, 1), DIVIDER);
            self.btn(KEY_DEFAULT, 251, 412, 143, 45, names(4, v.lang), 0);
            self.btn(KEY_CANCEL, 416, 412, 133, 45, s(39), 5);
            self.pill_btn(KEY_SAVE, 559, 412, 184, 45, s(3), 2, 10);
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
            fill(shade.dc, R(0, 0, 1, 1), 0x05070b);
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
                    SourceConstantAlpha: 145,
                    AlphaFormat: 0,
                },
            );
        }
        RestoreDC(dc, saved);
        if r.2 > 0 && r.3 > 0 {
            border(dc, r, ACCENT);
            let crop = r.source(view, shot.w, shot.h);
            let tw = self.u(136);
            let th = self.u(28);
            let tag = R(
                r.0.min(self.w - tw - self.u(6)).max(self.u(4)),
                (r.1 - th - self.u(8)).max(self.u(6)),
                tw,
                th,
            );
            round_argb(dc, tag, self.u(14), 0xea0c_0f14, ACCENT_EDGE);
            label(
                dc,
                tag,
                &format!("{} × {} px", crop.2, crop.3),
                self.u(13),
                true,
                ACCENT,
                true,
            );
        } else {
            let ww = self.u(560).min(self.w - 16);
            let hint = R((self.w - ww) / 2, self.u(24), ww, self.u(42));
            round_argb(dc, hint, self.u(21), 0xe614_1922, EDGE_HOVER);
            label(
                dc,
                hint,
                &format!("{}    ·    {}", a.cfg.s(15), a.cfg.s(59)),
                self.u(13),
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

        fill(dc, R(0, 0, self.w, self.h), 0x090b0f);
        fill(dc, self.r(0, 0, w + 2, 118), CARD);
        fill(dc, self.r(0, 117, w + 2, 1), DIVIDER);

        let tools = [
            (20, 19, Tool::Pen, 106),
            (21, 50, Tool::Arrow, 82),
            (22, 51, Tool::Box, 110),
            (24, 20, Tool::Text, 84),
            (25, 21, Tool::Image, 140),
        ];
        let mut x = 16;
        for (id, n, t, bw) in tools {
            self.btn(id, x, 13, bw, 38, s(n), (t == d.tool) as u8);
            x += bw + 8;
        }
        self.btn(26, w - 256, 13, 108, 38, s(53), 0);
        self.pill_btn(27, w - 139, 13, 123, 38, s(23), 2, 9);

        fill(dc, self.r(16, 57, w - 32, 1), DIVIDER);

        self.btn(28, 16, 67, 94, 36, s(55), 5);
        self.btn(29, 116, 67, 90, 36, s(56), 5);
        self.btn(30, 220, 67, 92, 36, &format!("    {}", s(22)), 0);
        round_argb(
            dc,
            self.r(231, 78, 14, 14),
            self.u(7),
            0xff00_0000 | d.ink,
            0x66ff_ffff,
        );
        if d.tool == Tool::Pen {
            self.btn(31, 322, 67, 138, 36, &format!("{}  ▾", s(24 + d.style)), 0);
        }
        if matches!(d.tool, Tool::Pen | Tool::Arrow | Tool::Box) {
            self.btn(32, 468, 67, 34, 36, "−", 0);
            self.btn(33, 506, 67, 76, 36, &format!("{} px", d.width), 3);
            self.btn(34, 586, 67, 34, 36, "+", 0);
        } else if d.tool == Tool::Text {
            self.btn(35, 322, 67, 198, 36, s(40), 0);
        }
        if w >= 1040 && d.tool != Tool::Image && d.tool != Tool::Mask {
            for (i, c) in SWATCHES.iter().enumerate() {
                let sx = 640 + (i as i32) * 30;
                let r = self.r(sx, 75, 20, 20);
                self.hits.push((70 + i, self.r(sx - 4, 71, 28, 28)));
                if r.inside(self.mouse) || d.ink == *c {
                    round_argb(
                        dc,
                        self.r(sx - 3, 72, 26, 26),
                        self.u(13),
                        0,
                        0xff00_0000 | ACCENT,
                    );
                }
                round_argb(dc, r, self.u(10), 0xff00_0000 | *c, 0x33ff_ffff);
            }
        }
        self.btn(36, w - 210, 67, 36, 36, "−", 0);
        self.btn(37, w - 168, 67, 110, 36, s(57), 5);
        self.btn(38, w - 52, 67, 36, 36, "+", 0);

        let area = a.area();
        let v = d.view(area);
        let saved = SaveDC(dc);
        IntersectClipRect(dc, 0, area.1 - 6, self.w, area.1 + area.3 + 6);
        d.composed.draw(dc, v);
        if let Some(i) = d.selected {
            let m = &d.layers[i];
            if m.tool == Tool::Image {
                let b = m.bounds;
                let (cx_img, cy_img) = m.center();
                let sx = v.2 as f32 / d.base.w as f32;
                let sy = v.3 as f32 / d.base.h as f32;
                let vcx = v.0 as f32 + cx_img * sx;
                let vcy = v.1 as f32 + cy_img * sy;
                let vw = b.2 as f32 * sx;
                let vh = b.3 as f32 * sy;
                dashed_box(dc, vcx, vcy, vw, vh, m.angle, ACCENT, 1.6);
                let (hw, hh) = (b.2 as f32 / 2.0, b.3 as f32 / 2.0);
                let rot_dist = (b.2.max(b.3) as f32 * 0.08).clamp(24.0, 48.0);
                // Top rotation handle + stem line
                let top_mid = m.world_pt(0.0, -hh);
                let rot_pt = m.world_pt(0.0, -hh - rot_dist);
                let tmx = v.0 as f32 + top_mid.0 * sx;
                let tmy = v.1 as f32 + top_mid.1 * sy;
                let rx = v.0 as f32 + rot_pt.0 * sx;
                let ry = v.1 as f32 + rot_pt.1 * sy;
                line_f(dc, tmx, tmy, rx, ry, ACCENT, 1.5);
                round_argb(
                    dc,
                    R(rx.round() as i32 - 7, ry.round() as i32 - 7, 14, 14),
                    7,
                    0xff00_0000 | ACCENT,
                    0xff0c_0f14,
                );
                // 4 corner resize handles
                for (lx, ly) in [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)] {
                    let wp = m.world_pt(lx, ly);
                    let hx = (v.0 as f32 + wp.0 * sx).round() as i32;
                    let hy = (v.1 as f32 + wp.1 * sy).round() as i32;
                    round_argb(
                        dc,
                        R(hx - 6, hy - 6, 12, 12),
                        6,
                        0xff00_0000 | FG,
                        0xff00_0000 | ACCENT,
                    );
                }
            } else {
                let b = m.bounds;
                let r = R(
                    v.0 + b.0 * v.2 / d.base.w,
                    v.1 + b.1 * v.3 / d.base.h,
                    b.2 * v.2 / d.base.w,
                    b.3 * v.3 / d.base.h,
                );
                border(dc, r, ACCENT);
                round_argb(
                    dc,
                    R(r.0 + r.2 - 6, r.1 + r.3 - 6, 12, 12),
                    6,
                    0xff00_0000 | ACCENT,
                    0xff0c_0f14,
                );
            }
        }
        RestoreDC(dc, saved);

        fill(dc, self.r(0, h - 37, w + 1, 40), CARD);
        fill(dc, self.r(0, h - 37, w + 1, 1), DIVIDER);
        let img_hint = d
            .selected
            .and_then(|i| d.layers.get(i))
            .filter(|m| m.tool == Tool::Image)
            .map(|m| {
                if m.angle.abs() > 0.5 {
                    format!(
                        "Arraste para mover  ·  Cantos para redimensionar  ·  Alça superior para girar ({:.0}°)  ·  Delete remove",
                        m.angle
                    )
                } else {
                    "Arraste para mover  ·  Cantos para redimensionar  ·  Alça superior para girar  ·  Delete remove"
                        .to_string()
                }
            });
        let hint = if !a.notice.is_empty() {
            a.notice.as_str()
        } else if let Some(h) = img_hint.as_deref() {
            h
        } else {
            match d.tool {
                Tool::Text => s(if d.selected.is_some() { 32 } else { 29 }),
                Tool::Image => "Clique em Inserir imagem para adicionar uma foto centralizada.",
                _ => s(64),
            }
        };
        self.text(16, h - 37, w - 270, 37, hint, 12, false, SOFT);
        self.text_right(
            w - 246,
            h - 37,
            230,
            37,
            &format!(
                "{} × {} px   ·   {}%",
                d.base.w,
                d.base.h,
                (v.2 as f64 * 100. / d.base.w as f64).round()
            ),
            12,
            true,
            ACCENT,
        );

        if !a.input.is_null() {
            let (x, y) = (w / 2 - 241, h / 2 - 132);
            self.card(x, y, 482, 264, CARD, EDGE_HOVER);
            self.text(
                x + 20,
                y + 10,
                420,
                36,
                s(if d.selected.is_some() { 37 } else { 36 }),
                16,
                true,
                FG,
            );
            self.btn(35, x + 18, y + 206, 182, 39, s(40), 0);
            self.btn(39, x + 215, y + 206, 114, 39, s(39), 5);
            self.pill_btn(40, x + 338, y + 206, 126, 39, s(38), 2, 9);
        }
    }
    unsafe fn popup(&mut self, p: &Popup) {
        let dc = self.dc;
        let row_h = self.u(32).max(24);
        let pad = self.u(6);
        let max_vis = 8usize;
        let vis = p.items.len().min(max_vis);
        if vis == 0 {
            return;
        }
        let full_h = vis as i32 * row_h + pad * 2;
        let menu_w = p.anchor.2.max(self.u(168)).min(self.w - self.u(20));
        let x = p.anchor.0.clamp(self.u(8), (self.w - menu_w - self.u(8)).max(self.u(8)));
        let space_below = self.h - (p.anchor.1 + p.anchor.3) - self.u(8);
        let y = if space_below >= full_h || space_below >= p.anchor.1 - self.u(8) {
            (p.anchor.1 + p.anchor.3 + self.u(4)).min(self.h - full_h - self.u(8)).max(self.u(8))
        } else {
            (p.anchor.1 - full_h - self.u(4)).max(self.u(8))
        };

        // Cubic ease-out slide-down animation
        let t = p.progress.clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - t).powi(3);
        let cur_h = ((full_h as f32 * ease).round() as i32).max(self.u(10));
        let cur_y = y - ((1.0 - ease) * self.u(6) as f32).round() as i32;

        // Subtle outer drop shadow ring
        round_argb(
            dc,
            R(x - 1, cur_y + 2, menu_w + 2, cur_h + 2),
            self.u(12),
            0x6600_0000,
            0,
        );
        // Menu card
        round_argb(
            dc,
            R(x, cur_y, menu_w, cur_h),
            self.u(10),
            0xf615_1a24,
            EDGE_HOVER,
        );

        let saved = SaveDC(dc);
        IntersectClipRect(dc, x, cur_y + pad, x + menu_w, cur_y + cur_h - pad);
        self.hits.clear();
        let has_scroll = p.items.len() > max_vis;
        let item_w = menu_w - pad * 2 - if has_scroll { self.u(8) } else { 0 };
        let start = (p.scroll as usize).min(p.items.len().saturating_sub(vis));
        for (slot, (idx, (id, text))) in p
            .items
            .iter()
            .enumerate()
            .skip(start)
            .take(vis)
            .enumerate()
        {
            let iy = cur_y + pad + slot as i32 * row_h;
            let ir = R(x + pad, iy, item_w, row_h);
            let hover = t > 0.5 && ir.inside(self.mouse);
            let active = *id == p.active;
            if t > 0.35 {
                self.hits.push((MENU_ITEM + idx, ir));
            }
            if active || hover {
                round_argb(
                    dc,
                    ir,
                    self.u(7),
                    if active {
                        0xff00_0000 | ACCENT_SOFT
                    } else {
                        0xff00_0000 | SURFACE_HOVER
                    },
                    if active { ACCENT_EDGE } else { 0 },
                );
            }
            if active {
                round_argb(
                    dc,
                    R(ir.0 + self.u(8), ir.1 + (row_h - self.u(6)) / 2, self.u(6), self.u(6)),
                    self.u(3),
                    0xff00_0000 | ACCENT,
                    0,
                );
            }
            let text_rc = R(
                ir.0 + self.u(if active { 20 } else { 12 }),
                ir.1,
                ir.2 - self.u(if active { 26 } else { 18 }),
                ir.3,
            );
            label(
                dc,
                text_rc,
                text,
                self.u(12),
                active || hover,
                if active { ACCENT } else { FG },
                false,
            );
        }
        // Thin scrollbar pill if list overflows
        if has_scroll && p.items.len() > 0 {
            let track_x = x + menu_w - pad - self.u(4);
            let track_y = cur_y + pad + self.u(2);
            let track_h = (vis as i32 * row_h - self.u(4)).max(12);
            let thumb_h = ((track_h as f32 * vis as f32 / p.items.len() as f32).round() as i32)
                .max(self.u(18));
            let max_s = (p.items.len() - vis).max(1) as f32;
            let thumb_y =
                track_y + ((track_h - thumb_h) as f32 * start as f32 / max_s).round() as i32;
            round_argb(
                dc,
                R(track_x, track_y, self.u(3), track_h),
                self.u(2),
                0x22ff_ffff,
                0,
            );
            round_argb(
                dc,
                R(track_x, thumb_y, self.u(3), thumb_h),
                self.u(2),
                0x7734_d399,
                0,
            );
        }
        RestoreDC(dc, saved);
    }
    unsafe fn dialog(&mut self, dlg: &Dialog) {
        let dc = self.dc;
        self.hits.clear();
        if let Some(shade) = Surface::new(1, 1) {
            fill(shade.dc, R(0, 0, 1, 1), 0x05070b);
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
                    SourceConstantAlpha: 190,
                    AlphaFormat: 0,
                },
            );
        }
        let cw = self.u(420).min(self.w - self.u(32));
        let ch = self.u(188);
        let cx = (self.w - cw) / 2;
        let cy = (self.h - ch) / 2;
        let cr = R(cx, cy, cw, ch);
        round_argb(dc, R(cx - 2, cy + 4, cw + 4, ch + 4), self.u(16), 0x6600_0000, 0);
        round_argb(dc, cr, self.u(14), 0xff00_0000 | CARD, EDGE_HOVER);

        let accent = if dlg.kind == DialogKind::CloseDiscard {
            REC_INK
        } else {
            ACCENT
        };
        round_argb(
            dc,
            R(cx + self.u(24), cy, cw - self.u(48), self.u(2).max(1)),
            self.u(1),
            0xcc00_0000 | accent,
            0,
        );
        label(
            dc,
            R(cx + self.u(26), cy + self.u(22), cw - self.u(52), self.u(28)),
            &dlg.title,
            self.u(17),
            true,
            FG,
            false,
        );
        label(
            dc,
            R(cx + self.u(26), cy + self.u(58), cw - self.u(52), self.u(48)),
            &dlg.body,
            self.u(13),
            false,
            SOFT,
            false,
        );
        fill(
            dc,
            R(cx + self.u(26), cy + ch - self.u(70), cw - self.u(52), 1),
            DIVIDER,
        );

        let bh = self.u(38);
        let by = cy + ch - self.u(54);
        if let Some(cancel) = &dlg.cancel {
            let bw_ok = self.u(166);
            let bw_cancel = self.u(116);
            let r_ok = R(cx + cw - self.u(24) - bw_ok, by, bw_ok, bh);
            let r_cancel = R(r_ok.0 - self.u(10) - bw_cancel, by, bw_cancel, bh);
            self.hits.push((DIALOG_CANCEL, r_cancel));
            self.hits.push((DIALOG_OK, r_ok));
            let h_cancel = r_cancel.inside(self.mouse);
            let h_ok = r_ok.inside(self.mouse);
            round_argb(
                dc,
                r_cancel,
                self.u(9),
                0xff00_0000 | if h_cancel { SURFACE_HOVER } else { SURFACE },
                if h_cancel { EDGE_HOVER } else { EDGE },
            );
            label(dc, r_cancel, cancel, self.u(13), true, FG, true);
            round_argb(
                dc,
                r_ok,
                self.u(9),
                0xff00_0000 | if h_ok { 0x471f24 } else { REC_SOFT },
                REC_EDGE,
            );
            label(dc, r_ok, &dlg.confirm, self.u(13), true, REC_INK, true);
        } else {
            let bw = self.u(120);
            let r_ok = R(cx + cw - self.u(24) - bw, by, bw, bh);
            self.hits.push((DIALOG_OK, r_ok));
            let h_ok = r_ok.inside(self.mouse);
            round_argb(
                dc,
                r_ok,
                self.u(9),
                0xff00_0000 | if h_ok { ACCENT_HOVER } else { ACCENT },
                0,
            );
            label(dc, r_ok, &dlg.confirm, self.u(13), true, DARK, true);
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
    if let Some(p) = &a.popup {
        ui.popup(p);
    }
    if let Some(dlg) = &a.dialog {
        ui.dialog(dlg);
    }
    a.hits = ui.hits;
    buf.draw(dc, R(0, 0, w, h));
    if a.mode != Mode::Settings {
        a.back = Some(buf);
    }
}
