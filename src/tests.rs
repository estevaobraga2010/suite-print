use super::*;
#[test]
fn stretched_coordinates() {
    let view = R(0, 0, 1920, 1080);
    assert_eq!(
        R(480, 270, 960, 540).source(view, 1280, 960),
        R(320, 240, 640, 480)
    );
    assert_eq!(
        R(1919, 1079, 1, 1).source(view, 1280, 960),
        R(1279, 959, 1, 1)
    );
    assert_eq!(
        R::between((1440, 810), (480, 270)).source(view, 1280, 960),
        R(320, 240, 640, 480)
    );
}
#[test]
fn translations() {
    assert_eq!(strings::WORDS.len(), 49);
    assert_eq!(strings::EXTRA.len(), 20);
    for row in strings::WORDS.iter().chain(strings::EXTRA) {
        assert!(row.iter().all(|s| !s.is_empty()));
    }
}
unsafe fn graphics() -> usize {
    let mut token = 0;
    let init = gp::GdiplusStartupInput {
        GdiplusVersion: 1,
        ..zeroed()
    };
    assert_eq!(gp::GdiplusStartup(&mut token, &init, null_mut()), 0);
    load_fonts();
    token
}
#[test]
fn editor_roundtrip() {
    unsafe {
        let token = graphics();
        {
            let mut s = Surface::new(1280, 960).unwrap();
            s.pixels().fill(0);
            s.pixels()[0] = 0xffffff;
            assert!(s.black());
            fill(s.dc, R(0, 0, 1280, 960), 0x235666);
            assert!(!s.black());
            let mut d = Doc::new(s.crop(R(320, 240, 640, 480)).unwrap()).unwrap();
            d.set(Tool::Mask);
            d.start((10, 15));
            d.motion((75, 90));
            d.finish();
            assert_eq!(GetPixel(d.composed.dc, 20, 20), bgr(0x10171d));
            d.history(false);
            assert_eq!(GetPixel(d.composed.dc, 20, 20), bgr(0x235666));
            d.history(true);
            assert_eq!(GetPixel(d.composed.dc, 20, 20), bgr(0x10171d));
            for (i, tool) in [
                Tool::Box,
                Tool::Arrow,
                Tool::Pen,
                Tool::Pen,
                Tool::Pen,
                Tool::Pen,
            ]
            .into_iter()
            .enumerate()
            {
                d.set(tool);
                d.style = i % 4;
                d.start((130, 100 + i as i32 * 30));
                d.motion((380, 130 + i as i32 * 30));
                d.finish();
            }
            d.set(Tool::Text);
            let mut note = d.mark((100, 310));
            note.caption = "Suite Print   2.0".into();
            d.layers.push(Rc::new(note));
            d.render();
            assert!(d.layers.last().unwrap().bounds.2 > 40);
            d.start((115, 320));
            d.motion((130, 340));
            d.finish();
            assert_eq!(d.layers.last().unwrap().points[0], (115, 330));
            d.history(false);
            assert_eq!(d.layers.last().unwrap().points[0], (100, 310));
            fs::create_dir_all("target/qa").unwrap();
            let p = Path::new("target/qa/roundtrip.png");
            assert!(d.composed.save(p));
            let image = Image::open(p).unwrap();
            assert_eq!((image.w, image.h), (640, 480));
            d.insert_image_centered(Rc::new(image));
            assert!(d.selected.is_some());
            let idx = d.selected.unwrap();
            let orig_bounds = d.layers[idx].bounds;
            let orig_center = d.layers[idx].center();
            assert!((orig_center.0 - 320.0).abs() <= 2.0);
            assert!((orig_center.1 - 240.0).abs() <= 2.0);
            // Move image
            d.start((320, 240));
            d.motion((350, 260));
            d.finish();
            assert_eq!(d.layers[idx].bounds.0, orig_bounds.0 + 30);
            // Rotate image using top handle
            let rot_dist = (d.layers[idx].bounds.2.max(d.layers[idx].bounds.3) as f32 * 0.08)
                .clamp(24.0, 48.0);
            let (cx, cy) = d.layers[idx].center();
            let top_y = (cy - d.layers[idx].bounds.3 as f32 / 2.0 - rot_dist).round() as i32;
            d.start((cx.round() as i32, top_y));
            d.motion((cx.round() as i32 + 120, cy.round() as i32));
            d.finish();
            assert!((d.layers[idx].angle - 90.0).abs() < 5.0);
            d.history(false);
            assert_eq!(d.layers[idx].angle, 0.0);
            // Magnets: zero degrees, then each centre line on its own.
            d.selected = Some(idx);
            let turn = |d: &mut Doc, deg: f32| {
                let (cx, cy) = d.layers[idx].center();
                let (sin, cos) = deg.to_radians().sin_cos();
                let at = |r: f32| ((cx + r * sin).round() as i32, (cy - r * cos).round() as i32);
                d.motion(at(1000.0));
                d.layers[idx].angle
            };
            d.start((cx.round() as i32, top_y));
            d.motion((cx.round() as i32, top_y));
            assert!(d.moving().is_none(), "a click is not a turn");
            assert!((turn(&mut d, 12.0) - 12.0).abs() < 0.5);
            assert_eq!(turn(&mut d, 2.0), 0.0);
            assert_eq!(turn(&mut d, -2.0), 0.0);
            // No jump on the way: every small step of the mouse is a small turn.
            let mut last = turn(&mut d, 12.0);
            for i in 1..=48 {
                let now = turn(&mut d, 12.0 - i as f32 * 0.25);
                assert!(now <= last + 0.1 && last - now < 0.6, "{last} to {now}");
                last = now;
            }
            assert!((turn(&mut d, -12.0) + 12.0).abs() < 0.5);
            assert!((turn(&mut d, -170.0) + 170.0).abs() < 0.5);
            d.reach = 0.0;
            assert!((turn(&mut d, 3.0) - 3.0).abs() < 0.5);
            d.reach = 5.0;
            turn(&mut d, 0.0);
            d.finish();
            let from = d.layers[idx].bounds;
            let mid = d.middle(from);
            assert_eq!((from.0 - mid.0, from.1 - mid.1), (30, 20));
            d.start((350, 260));
            d.motion((350 - 25, 260));
            assert_eq!((d.layers[idx].bounds.0, d.layers[idx].bounds.1), (mid.0, from.1));
            assert_eq!(d.pull.as_ref().unwrap().on, [true, false, false]);
            d.motion((350 - 34, 260 - 22));
            assert_eq!((d.layers[idx].bounds.0, d.layers[idx].bounds.1), mid);
            d.motion((350 - 45, 260 - 22));
            assert_eq!(d.layers[idx].bounds.0, mid.0 - 15);
            d.reach = 0.0;
            d.motion((350 - 27, 260 - 27));
            assert_eq!(d.layers[idx].bounds.0, mid.0 + 3);
            d.finish();
        }
        gp::GdiplusShutdown(token);
    }
}
/// The menu of the tray icon, over a light background to show its edges.
#[test]
fn tray_menu() {
    unsafe {
        let token = graphics();
        {
            let mut a = App::new(null_mut());
            if a.hot != 0 {
                UnregisterHotKey(null_mut(), a.hot);
            }
            fs::create_dir_all("target/qa").unwrap();
            let work = R(0, 0, 1920, 1040);
            let save = |s: &mut Surface, name: &str| {
                for p in s.pixels() {
                    let a = *p >> 24;
                    let mut out = 0;
                    for shift in [0, 8, 16] {
                        let c = *p >> shift & 255;
                        assert!(c <= a, "colour above its transparency");
                        out |= (c + 200 * (255 - a) / 255).min(255) << shift;
                    }
                    *p = out;
                }
                assert!(s.save(Path::new(&format!("target/qa/tray-{name}.png"))));
            };
            for lang in 0..5 {
                (a.studio.lang, a.cfg.lang) = (lang, lang);
                (a.studio.rec, a.studio.replay) = (lang == 2, lang > 0);
                a.studio.mic.on = lang % 2 == 1;
                let mut t = ui::Tray::new(&a, (1700, 1060), work, 1.);
                for i in 0..40 {
                    let mut s = t.frame().expect("open");
                    if lang == 1 && (i == 1 || i == 4) {
                        save(&mut s, &format!("open-{i}"));
                    }
                    if i == 39 {
                        save(&mut s, &lang.to_string());
                    }
                    std::thread::sleep(std::time::Duration::from_millis(12));
                }
            }
        }
        gp::GdiplusShutdown(token);
    }
}
/// Opens the real menu in a corner of the screen, chooses an item with the
/// keyboard and expects the choice to arrive and the window to be gone.
#[test]
#[ignore = "opens the tray menu on the desktop for a moment"]
fn tray_live() {
    unsafe {
        let token = graphics();
        {
            let owner = CreateWindowExW(
                0, wide("STATIC").as_ptr(), null(), WS_POPUP, 0, 0, 1, 1,
                null_mut(), null_mut(), GetModuleHandleW(null()), null(),
            );
            let mut a = App::new(null_mut());
            if a.hot != 0 {
                UnregisterHotKey(null_mut(), a.hot);
            }
            a.hwnd = owner;
            ui::open_tray(&a, (GetSystemMetrics(SM_CXSCREEN) - 60, GetSystemMetrics(SM_CYSCREEN) - 10));
            let menu = FindWindowW(wide("SuitePrint.Tray").as_ptr(), null());
            assert!(!menu.is_null() && ui::is_tray(menu));
            let start = std::time::Instant::now();
            let (mut frames, mut picked, mut sent, mut slow) = (0, 0, false, 0.);
            while IsWindow(menu) != 0 {
                assert!(start.elapsed().as_secs() < 5, "the menu never closed");
                let mut msg: MSG = zeroed();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == ui::PICK {
                        picked = msg.wParam;
                    }
                    DispatchMessageW(&msg);
                }
                let at = std::time::Instant::now();
                frames += ui::tray_frame() as i32;
                slow = f64::max(slow, at.elapsed().as_secs_f64() * 1000.);
                if !sent && start.elapsed().as_millis() > 500 {
                    sent = true;
                    PostMessageW(menu, WM_KEYDOWN, 40, 0);
                    PostMessageW(menu, WM_KEYDOWN, 40, 0);
                    PostMessageW(menu, WM_KEYDOWN, 13, 0);
                }
                DwmFlush();
            }
            println!("{frames} frames, slowest {slow:.1} ms");
            assert_eq!(picked, REC);
            assert!(frames > 8);
            a.hwnd = null_mut();
            DestroyWindow(owner);
        }
        gp::GdiplusShutdown(token);
    }
}
/// Whatever is under the mouse stays there while zooming.
#[test]
fn zoom_follows_mouse() {
    unsafe {
        let mut d = Doc::new(Surface::new(1920, 1080).unwrap()).unwrap();
        let area = R(12, 76, 1026, 454);
        let home = d.view(area);
        for p in [(300, 200), (525, 303), (760, 480), (160, 90)] {
            let at = |d: &Doc| {
                let v = d.view(area);
                ((p.0 - v.0) as f64 / v.2 as f64, (p.1 - v.1) as f64 / v.3 as f64, v.2 as f64)
            };
            let from = at(&d);
            for closer in [true, true, true, false, false, false, false, false, true, true] {
                d.zoom_at(p, area, closer);
                let now = at(&d);
                let off = (now.0 - from.0).abs().max((now.1 - from.1).abs()) * now.2;
                assert!(off < 6., "{p:?} moved {off} px at {}", d.zoom);
            }
            assert_eq!(d.view(area), home);
        }
        d.pan_to(area, (9000, -9000));
        let v = d.view(area);
        assert!(v.0 < area.0 + area.2 && v.1 + v.3 > area.1);
    }
}
/// The frame of a text hugs the letters, and the text rests on the centre.
#[test]
fn text_box_and_center() {
    unsafe {
        let token = graphics();
        {
            let mut a = App::new(null_mut());
            if a.hot != 0 {
                UnregisterHotKey(null_mut(), a.hot);
            }
            a.mode = Mode::Editor;
            a.size = (1050, 630);
            let mut d = Doc::new(Surface::new(800, 400).unwrap()).unwrap();
            d.set(Tool::Text);
            d.font.lfHeight = -56;
            let mut note = d.mark((60, 40));
            note.caption = "Texto grande".into();
            d.layers.push(Rc::new(note));
            d.render();
            let b = d.layers[0].bounds;
            // Room between the frame and the ink, on the four sides.
            let ink: Vec<P> = (0..800 * 400)
                .filter(|i| d.composed.view()[*i as usize] & 0xc0c0c0 != 0)
                .map(|i| (i % 800, i / 800))
                .collect();
            let (l, r) = (ink.iter().map(|p| p.0).min().unwrap(), ink.iter().map(|p| p.0).max().unwrap());
            let (t, w) = (ink.iter().map(|p| p.1).min().unwrap(), ink.iter().map(|p| p.1).max().unwrap());
            let gaps = [l - b.0, t - b.1, b.0 + b.2 - 1 - r, b.1 + b.3 - 1 - w];
            assert!(gaps.iter().all(|g| (7..=9).contains(g)), "{gaps:?}");
            // Dragged close to the middle, it rests exactly there.
            let mid = d.middle(b);
            let from = (b.0 + 20, b.1 + 20);
            d.start(from);
            d.motion((from.0 + mid.0 - b.0 + 4, from.1 + mid.1 - b.1 - 3));
            let now = d.layers[0].bounds;
            assert_eq!((now.0, now.1), mid);
            assert_eq!(d.pull.as_ref().unwrap().on, [true, true, false]);
            a.doc = Some(d);
            let screen = Surface::new(1050, 630).unwrap();
            ui::paint(&mut a, screen.dc);
            fs::create_dir_all("target/qa").unwrap();
            assert!(screen.save(Path::new("target/qa/text-center.png")));
            let d = a.doc.as_mut().unwrap();
            d.reach = 0.;
            d.motion((from.0 + mid.0 - b.0 + 4, from.1 + mid.1 - b.1 - 3));
            assert_eq!(d.layers[0].bounds.0, mid.0 + 4);
        }
        gp::GdiplusShutdown(token);
    }
}
/// Texts and pictures answer to the mouse whatever the current tool is.
#[test]
fn click_picks_any_tool() {
    unsafe {
        let token = graphics();
        {
            let mut a = App::new(null_mut());
            if a.hot != 0 {
                UnregisterHotKey(null_mut(), a.hot);
            }
            a.mode = Mode::Editor;
            a.size = (1050, 630);
            let mut d = Doc::new(Surface::new(800, 400).unwrap()).unwrap();
            let s = Surface::new(200, 100).unwrap();
            fs::create_dir_all("target/qa").unwrap();
            assert!(s.save(Path::new("target/qa/pick.png")));
            d.insert_image_centered(Rc::new(Image::open(Path::new("target/qa/pick.png")).unwrap()));
            d.set(Tool::Text);
            let mut note = d.mark((40, 40));
            note.caption = "Texto".into();
            d.layers.push(Rc::new(note));
            d.render();
            a.doc = Some(d);
            let v = a.doc.as_ref().unwrap().view(a.area());
            let on = |x: i32, y: i32| (v.0 + x * v.2 / 800, v.1 + y * v.3 / 400);
            let (text, photo) = (on(55, 55), on(400, 200));
            let click = |a: &mut App, p: P| {
                a.mouse_event(WM_LBUTTONDOWN, p);
                a.mouse_event(WM_LBUTTONUP, p);
            };
            let state = |a: &App| {
                let d = a.doc.as_ref().unwrap();
                (d.tool, d.selected, d.layers.len())
            };
            // From the picture tool the text can be dragged at once.
            a.doc.as_mut().unwrap().set(Tool::Image);
            a.mouse_event(WM_LBUTTONDOWN, text);
            a.mouse_event(WM_MOUSEMOVE, (text.0 + 30, text.1 + 20));
            a.mouse_event(WM_LBUTTONUP, (text.0 + 30, text.1 + 20));
            assert!(state(&a) == (Tool::Text, Some(1), 2));
            assert_eq!(a.doc.as_ref().unwrap().layers[1].points[0], (70, 60));
            // From the text tool the picture can be dragged.
            a.mouse_event(WM_LBUTTONDOWN, photo);
            a.mouse_event(WM_MOUSEMOVE, (photo.0 + 90, photo.1));
            a.mouse_event(WM_LBUTTONUP, (photo.0 + 90, photo.1));
            assert!(state(&a) == (Tool::Image, Some(0), 2));
            assert_eq!(a.doc.as_ref().unwrap().layers[0].bounds.0, 390);
            // A plain click is enough, and never opens the box to write.
            a.doc.as_mut().unwrap().set(Tool::Text);
            click(&mut a, (photo.0 + 60, photo.1));
            assert!(state(&a) == (Tool::Image, Some(0), 2) && a.input.is_null());
            a.mouse_event(WM_LBUTTONDBLCLK, (photo.0 + 60, photo.1));
            a.mouse_event(WM_LBUTTONUP, (photo.0 + 60, photo.1));
            assert!(state(&a) == (Tool::Image, Some(0), 2) && a.input.is_null());
            click(&mut a, (text.0 + 30, text.1 + 20));
            assert!(state(&a) == (Tool::Text, Some(1), 2) && a.input.is_null());
            // With a drawing tool a click selects, a drag draws.
            a.doc.as_mut().unwrap().set(Tool::Pen);
            click(&mut a, (photo.0 + 60, photo.1));
            assert!(state(&a) == (Tool::Image, Some(0), 2));
            a.doc.as_mut().unwrap().set(Tool::Arrow);
            a.mouse_event(WM_LBUTTONDOWN, photo);
            a.mouse_event(WM_MOUSEMOVE, (photo.0 + 60, photo.1 + 40));
            a.mouse_event(WM_LBUTTONUP, (photo.0 + 60, photo.1 + 40));
            assert!(state(&a) == (Tool::Arrow, None, 3));
            // The button removes the selected picture, and undo brings it back.
            a.doc.as_mut().unwrap().set(Tool::Pen);
            click(&mut a, (photo.0 + 90, photo.1 - 30));
            let screen = Surface::new(1050, 630).unwrap();
            ui::paint(&mut a, screen.dc);
            assert!(screen.save(Path::new("target/qa/remove.png")));
            let r = a.hits.iter().find(|h| h.0 == REMOVE).expect("delete button").1;
            click(&mut a, (r.0 + r.2 / 2, r.1 + r.3 / 2));
            assert!(state(&a) == (Tool::Image, None, 2));
            ui::paint(&mut a, screen.dc);
            assert!(a.hits.iter().all(|h| h.0 != REMOVE));
            a.doc.as_mut().unwrap().history(false);
            assert_eq!(state(&a).2, 3);
        }
        gp::GdiplusShutdown(token);
    }
}
/// The switch works from the window and during a session, and is remembered.
#[test]
fn microphone_switch() {
    unsafe {
        let token = graphics();
        {
            let mut a = App::new(null_mut());
            if a.hot != 0 {
                UnregisterHotKey(null_mut(), a.hot);
            }
            let dir = std::env::current_dir().unwrap().join(format!("target/qa/mic-{}", std::process::id()));
            a.cfg.dir = dir.clone();
            (a.size, a.studio.mic.on, a.studio.mic.device) = ((ui::W, ui::H), false, None);
            let screen = Surface::new(ui::W, ui::H).unwrap();
            ui::paint(&mut a, screen.dc);
            let r = a.hits.iter().find(|h| h.0 == MIC).unwrap().1;
            for on in [true, false, true] {
                a.mouse_event(WM_LBUTTONDOWN, (r.0 + 5, r.1 + 5));
                a.mouse_event(WM_LBUTTONUP, (r.0 + 5, r.1 + 5));
                assert_eq!(a.studio.mic.on, on);
                let saved = fs::read_to_string(dir.join("mic.txt")).unwrap();
                assert!(saved.starts_with(if on { "1" } else { "0" }));
            }
            // From the tray, as the message the menu sends.
            a.event(ui::PICK, MIC, 0);
            assert!(!a.studio.mic.on && !a.studio.bad);
            a.action(MICS);
            assert_eq!(a.popup.as_ref().unwrap().items[0].1, a.studio.s(42));
            a.apply_popup(0);
            assert!(a.studio.mic.device.is_none() && a.popup.is_none());
            fs::remove_file(dir.join("mic.txt")).unwrap();
            fs::remove_dir(dir).unwrap();
        }
        gp::GdiplusShutdown(token);
    }
}
/// A trembling circle comes out round, the same size and with its ends in place.
#[test]
fn brush_smoothing() {
    let circle = |shake: f32| -> Vec<(f32, f32)> {
        (0..=314)
            .map(|i| {
                let a = i as f32 / 50.;
                // Tremor of 14 pixels per wave, on a circle of radius 100.
                let r = 100. + shake * (i as f32 * 0.9).sin();
                (r * a.cos(), r * a.sin())
            })
            .collect()
    };
    let spread = |points: &[(f32, f32)]| {
        let r: Vec<f32> = points[30..points.len() - 30].iter().map(|p| p.0.hypot(p.1)).collect();
        let mean = r.iter().sum::<f32>() / r.len() as f32;
        (mean, r.iter().map(|v| (v - mean).abs()).fold(0., f32::max))
    };
    let raw = circle(3.);
    assert!(spread(&raw).1 > 2.9);
    for (level, reach) in [2.25, 4.5, 10.].into_iter().enumerate() {
        let out = draw::smooth(&raw, reach);
        let (mean, off) = spread(&out);
        println!("level {}: radius {mean:.2}, tremor {off:.2}", level + 1);
        // Near the ends the window is short, so a little is left there.
        assert!((mean - 100.).abs() < 1. && off < 0.8);
        assert_eq!((out[0], out[out.len() - 1]), (raw[0], raw[raw.len() - 1]));
    }

    assert_eq!(draw::smooth(&raw, 0.), raw);
}
/// Drawings, arrows and rectangles through the mouse, as a person uses them.
#[test]
fn drawings_are_objects() {
    unsafe {
        let token = graphics();
        {
            let mut a = App::new(null_mut());
            if a.hot != 0 {
                UnregisterHotKey(null_mut(), a.hot);
            }
            (a.studio.lang, a.cfg.lang) = (1, 1);
            a.mode = Mode::Editor;
            a.size = (1050, 630);
            let image = Surface::new(980, 454).unwrap();
            fill(image.dc, R(0, 0, 980, 454), 0x284453);
            a.doc = Doc::new(image);
            let v = a.doc.as_ref().unwrap().view(a.area());
            assert_eq!((v.2, v.3), (980, 454), "one pixel for each one");
            let at = |p: P| (v.0 + p.0, v.1 + p.1);
            let drag = |a: &mut App, points: &[P]| {
                a.mouse_event(WM_LBUTTONDOWN, at(points[0]));
                for p in &points[1..] {
                    a.mouse_event(WM_MOUSEMOVE, at(*p));
                }
                a.mouse_event(WM_LBUTTONUP, at(*points.last().unwrap()));
            };
            let screen = Surface::new(1050, 630).unwrap();
            fs::create_dir_all("target/qa").unwrap();
            let shot = |a: &mut App, name: &str| {
                ui::paint(a, screen.dc);
                assert!(screen.save(Path::new(&format!("target/qa/draw-{name}.png"))));
            };
            macro_rules! d { () => { a.doc.as_mut().unwrap() }; }
            let arc = |cx: f32, cy: f32, r: f32, from: f32, to: f32| -> Vec<P> {
                (0..=60)
                    .map(|i| {
                        let t = (from + (to - from) * i as f32 / 60.).to_radians();
                        let r = r + if i % 2 == 0 { 2. } else { -2. };
                        ((cx + r * t.cos()) as i32, (cy + r * t.sin()) as i32)
                    })
                    .collect()
            };
            // The same shaky face without and with smoothing.
            for (x, level) in [(170., 0), (420., 2)] {
                d!().smoothing = level;
                drag(&mut a, &arc(x, 200., 100., 0., 360.));
                drag(&mut a, &arc(x - 35., 170., 12., 0., 360.));
                drag(&mut a, &arc(x + 35., 170., 12., 0., 360.));
                drag(&mut a, &arc(x, 200., 60., 20., 160.));
                // Another tool in between, so that the next face is on its own.
                a.action(21);
                a.action(20);
            }
            assert_eq!(d!().layers.len(), 2, "each face is one drawing");
            assert_eq!(d!().layers[1].strokes.len(), 4);
            // Undo still goes one line at a time.
            d!().history(false);
            assert_eq!(d!().layers[1].strokes.len(), 3);
            d!().history(true);
            assert_eq!(d!().layers[1].strokes.len(), 4);
            a.action(21);
            drag(&mut a, &[(600, 300), (760, 200)]);
            d!().style = 1;
            drag(&mut a, &[(600, 400), (760, 400)]);
            a.action(22);
            drag(&mut a, &[(800, 100), (950, 200)]);
            d!().style = 2;
            drag(&mut a, &[(800, 240), (950, 300)]);
            d!().style = 1;
            drag(&mut a, &[(800, 340), (950, 400)]);
            assert_eq!(d!().layers.len(), 7);
            shot(&mut a, "all");

            // From the text tool, a click on the arrow edits the arrow.
            a.action(24);
            drag(&mut a, &[(680, 250)]);
            assert!(d!().tool == Tool::Arrow && d!().selected == Some(2) && a.input.is_null());
            shot(&mut a, "arrow");
            // Text can be written over a filled rectangle; its edge still selects it.
            d!().set(Tool::Text);
            assert!(d!().top((875, 370)).is_none() && d!().top((800, 370)).is_some());
            drag(&mut a, &[(680, 250)]);
            // Its head can be taken elsewhere, and then the whole arrow.
            drag(&mut a, &[(760, 200), (740, 120)]);
            assert_eq!(d!().layers[2].points, vec![(600, 300), (740, 120)]);
            drag(&mut a, &[(670, 210), (690, 180)]);
            assert_eq!(d!().layers[2].points, vec![(620, 270), (760, 90)]);
            assert_eq!(d!().layers.len(), 7, "nothing was drawn meanwhile");
            // From the text tool, a drawing can be dragged at once, as one.
            a.action(24);
            let before = d!().layers[1].bounds;
            drag(&mut a, &[(520, 200), (530, 170), (540, 140)]);
            assert!(d!().tool == Tool::Pen && d!().selected == Some(1));
            let now = d!().layers[1].bounds;
            assert_eq!((now.0 - before.0, now.1 - before.1, now.2), (20, -60, before.2));
            shot(&mut a, "face");
            // The corner makes it larger; the bar changes its colour and width.
            let b = now;
            drag(&mut a, &[(b.0 + b.2, b.1 + b.3), (b.0 + b.2 + 25, b.1 + b.3 + 25)]);
            assert!(d!().layers[1].bounds.2 > b.2 + 30);
            a.action(71);
            a.action(34);
            let look: Vec<_> = d!().layers[1].strokes.iter().map(|s| (s.ink, s.width)).collect();
            assert_eq!(look, vec![(SWATCHES[1], 5); 4]);
            // A click outside lets go without leaving a dot.
            drag(&mut a, &[(700, 440)]);
            assert!(d!().selected.is_none() && d!().layers.len() == 7);
            // With the brush, a line that starts over a drawing is still a line.
            drag(&mut a, &[(170, 100), (170, 130), (175, 160)]);
            assert!(d!().selected.is_none());

            // The eraser cuts only where it goes, in one step to undo, even if
            // the mouse jumps over the line.
            let layers = d!().layers.len();
            let lines = d!().layers[0].strokes.len();
            a.action(ERASER);
            drag(&mut a, &[(30, 200), (110, 200)]);
            assert_eq!(d!().layers.len(), layers);
            assert_eq!(d!().layers[0].strokes.len(), lines + 1, "the outline was cut in two");
            // A frame keeps its other sides.
            drag(&mut a, &[(870, 70), (870, 130)]);
            assert!(d!().layers.iter().any(|m| m.tool == Tool::Pen && m.bounds.0 > 780 && m.strokes.len() == 2));
            a.mouse = at((870, 150));
            shot(&mut a, "erased");
            d!().history(false);
            d!().history(false);
            assert_eq!(d!().layers[0].strokes.len(), lines);
            // Taking whole lines: one eye goes, the face stays.
            d!().whole = true;
            drag(&mut a, &[(135, 150), (135, 165)]);
            assert_eq!(d!().layers[0].strokes.len(), lines - 1);
            drag(&mut a, &[(610, 380), (700, 420)]);
            assert_eq!(d!().layers.len(), layers - 1, "the double arrow went whole");
            // Empty places cost no step.
            let rev = d!().rev;
            drag(&mut a, &[(500, 440), (520, 450)]);
            assert_eq!(d!().rev, rev);
            // Separating and deleting.
            d!().set(Tool::Pen);
            drag(&mut a, &[(170, 300)]);
            assert_eq!(d!().selected, Some(0));
            ui::paint(&mut a, screen.dc);
            assert!(a.hits.iter().any(|h| h.0 == SPLIT) && a.hits.iter().any(|h| h.0 == REMOVE));
            let n = d!().layers.len();
            let parts = d!().layers[0].strokes.len();
            a.action(SPLIT);
            assert_eq!(d!().layers.len(), n + parts - 1);
            // A frame stretches from one corner while the opposite one rests.
            d!().set(Tool::Box);
            let i = d!().layers.iter().position(|m| m.points[0] == (800, 100)).unwrap();
            drag(&mut a, &[(800, 150)]);
            assert_eq!(d!().selected, Some(i));
            shot(&mut a, "box");
            let b = d!().layers[i].bounds;
            drag(&mut a, &[(b.0 + b.2 - 1, b.1 + b.3 - 1), (b.0 + b.2 - 31, b.1 + b.3 + 19)]);
            let m = &d!().layers[i];
            let near = |p: P, q: P| (p.0 - q.0).abs() <= 1 && (p.1 - q.1).abs() <= 1;
            assert!(near(m.points[0], (800, 100)) && near(m.points[1], (920, 220)), "{:?}", m.points);
            a.event(WM_KEYDOWN, 46, 0);
            assert!(d!().layers.iter().all(|m| m.points[0] != (800, 100)));
            // Shift: fixed angles.
            assert_eq!(draw::straight((10, 10), (110, 18)), (110, 10));
            assert_eq!(draw::straight((0, 0), (90, 110)), (100, 100));
        }
        gp::GdiplusShutdown(token);
    }
}
/// The slider sets the size with the mouse, shows it, and is one step to undo.
#[test]
fn size_slider() {
    unsafe {
        let token = graphics();
        {
            let mut a = App::new(null_mut());
            if a.hot != 0 {
                UnregisterHotKey(null_mut(), a.hot);
            }
            (a.studio.lang, a.cfg.lang) = (1, 1);
            a.mode = Mode::Editor;
            a.size = (1050, 630);
            let image = Surface::new(980, 454).unwrap();
            fill(image.dc, R(0, 0, 980, 454), 0x284453);
            a.doc = Doc::new(image);
            let screen = Surface::new(1050, 630).unwrap();
            fs::create_dir_all("target/qa").unwrap();
            let shot = |a: &mut App, name: &str| {
                ui::paint(a, screen.dc);
                assert!(screen.save(Path::new(&format!("target/qa/size-{name}.png"))));
            };
            macro_rules! d { () => { a.doc.as_mut().unwrap() }; }
            // Every size can be reached and stays where it is.
            for least in [1, 4] {
                assert!((least..=100).all(|n| ui::size_at(ui::size_place(n, least), least) == n));
            }
            ui::paint(&mut a, screen.dc);
            let r = a.hits.iter().find(|h| h.0 == SIZE_BAR).unwrap().1;
            let (from, len) = ui::track(r, a.scale);
            let y = r.1 + r.3 / 2;
            let ball = |d: &Doc| (from + len * ui::size_place(d.tool_size(), d.least())) as i32;
            // Taking the ball by its side does not move it.
            let x = ball(d!());
            a.mouse_event(WM_LBUTTONDOWN, (x + 6, y));
            assert_eq!(d!().width, 4);
            let mut last = 4;
            for step in [20, 50, 90] {
                a.mouse_event(WM_MOUSEMOVE, (x + 6 + step, y - 40));
                assert!(d!().width > last);
                last = d!().width;
            }
            shot(&mut a, "pen");
            // The circle has the colour and the size of the brush.
            let bottom = 630 - 58 - 36;
            let ink = |p: P| screen.view()[(p.1 * 1050 + p.0) as usize] & 0xffffff;
            let middle = ball(d!());
            assert_eq!(ink((middle, bottom - last / 2)), SWATCHES[0]);
            assert_eq!(ink((middle, bottom - last + 3)), SWATCHES[0]);
            assert_ne!(ink((middle, bottom - last - 8)), SWATCHES[0]);
            a.mouse_event(WM_MOUSEMOVE, (2000, y));
            assert_eq!(d!().width, 100);
            a.mouse_event(WM_MOUSEMOVE, (-500, y));
            assert_eq!(d!().width, 1);
            a.mouse_event(WM_LBUTTONUP, (-500, y));
            assert!(d!().sizing.is_none() && d!().undo_len() == 0);
            // A press on the line takes the ball there; the wheel goes one by one.
            a.mouse_event(WM_LBUTTONDOWN, ((from + len / 2.) as i32, y));
            a.mouse_event(WM_LBUTTONUP, ((from + len / 2.) as i32, y));
            let n = d!().width;
            assert!((24..=28).contains(&n), "{n}");
            a.event(WM_MOUSEWHEEL, 120 << 16, 0);
            assert_eq!(d!().width, n + 1);
            assert_eq!(d!().zoom, 1.);
            // With a drawing selected, it changes along, as one step.
            d!().start((200, 200));
            d!().motion((400, 200));
            d!().finish();
            d!().pick((300, 200));
            d!().finish();
            ui::paint(&mut a, screen.dc);
            let (steps, rev) = (d!().undo_len(), d!().rev);
            let x = ball(d!());
            a.mouse_event(WM_LBUTTONDOWN, (x, y));
            for step in [10, 20, 30] {
                a.mouse_event(WM_MOUSEMOVE, (x + step, y));
            }
            assert_eq!(d!().rev, rev, "the document waits for the release");
            shot(&mut a, "selected");
            a.mouse_event(WM_LBUTTONUP, (x + 30, y));
            assert!(d!().rev != rev && d!().undo_len() == steps + 1);
            assert!(d!().width > n + 1 && d!().layers[0].strokes[0].width == d!().width);
            d!().history(false);
            assert_eq!(d!().layers[0].strokes[0].width, n + 1);
            // The eraser has its own size and minimum.
            a.action(ERASER);
            ui::paint(&mut a, screen.dc);
            let r = a.hits.iter().find(|h| h.0 == SIZE_BAR).unwrap().1;
            a.mouse_event(WM_LBUTTONDOWN, (r.0 + r.2 / 2, y));
            shot(&mut a, "eraser");
            a.mouse_event(WM_MOUSEMOVE, (0, y));
            a.mouse_event(WM_LBUTTONUP, (0, y));
            assert_eq!(d!().rubber, 4);
        }
        gp::GdiplusShutdown(token);
    }
}
/// One click takes the whole drawing; two take only the line under the mouse.
#[test]
fn double_click_takes_one_line() {
    unsafe {
        let token = graphics();
        {
            let mut a = App::new(null_mut());
            if a.hot != 0 {
                UnregisterHotKey(null_mut(), a.hot);
            }
            (a.studio.lang, a.cfg.lang) = (1, 1);
            a.mode = Mode::Editor;
            a.size = (1050, 630);
            let image = Surface::new(980, 454).unwrap();
            fill(image.dc, R(0, 0, 980, 454), 0x284453);
            a.doc = Doc::new(image);
            let v = a.doc.as_ref().unwrap().view(a.area());
            let at = |p: P| (v.0 + p.0, v.1 + p.1);
            let drag = |a: &mut App, points: &[P]| {
                a.mouse_event(WM_LBUTTONDOWN, at(points[0]));
                for p in &points[1..] {
                    a.mouse_event(WM_MOUSEMOVE, at(*p));
                }
                a.mouse_event(WM_LBUTTONUP, at(*points.last().unwrap()));
            };
            let double = |a: &mut App, p: P| {
                drag(a, &[p]);
                a.mouse_event(WM_LBUTTONDBLCLK, at(p));
                a.mouse_event(WM_LBUTTONUP, at(p));
            };
            let screen = Surface::new(1050, 630).unwrap();
            fs::create_dir_all("target/qa").unwrap();
            let shot = |a: &mut App, name: &str| {
                ui::paint(a, screen.dc);
                assert!(screen.save(Path::new(&format!("target/qa/draw-{name}.png"))));
            };
            macro_rules! d { () => { a.doc.as_mut().unwrap() }; }
            macro_rules! held { () => {{ let d = d!(); d.layers[d.selected.unwrap()].clone() }}; }
            // Three lines of one drawing. The middle one is short.
            drag(&mut a, &[(200, 100), (300, 100), (400, 100)]);
            drag(&mut a, &[(280, 120), (300, 120), (320, 120)]);
            drag(&mut a, &[(200, 140), (300, 140), (400, 140)]);
            assert!(d!().layers.len() == 1 && d!().layers[0].strokes.len() == 3);
            let whole = d!().layers[0].clone();

            drag(&mut a, &[(300, 100)]);
            assert_eq!(held!().strokes.len(), 3, "one click takes everything");
            shot(&mut a, "one-click");
            for (y, n) in [(100, 0), (120, 1), (140, 2)] {
                double(&mut a, (300, y));
                assert_eq!(held!().strokes, vec![whole.strokes[n].clone()]);
            }
            shot(&mut a, "two-clicks");
            // Only looking changes nothing and costs no step to undo.
            drag(&mut a, &[(700, 400)]);
            assert!(d!().selected.is_none() && d!().layers.len() == 1);
            assert!(Rc::ptr_eq(&d!().layers[0], &whole));

            // Deleting takes that line alone, and undo brings back one drawing.
            double(&mut a, (300, 120));
            a.event(WM_KEYDOWN, 46, 0);
            assert_eq!(d!().layers.len(), 1);
            assert_eq!(d!().layers[0].strokes, vec![whole.strokes[0].clone(), whole.strokes[2].clone()]);
            d!().history(false);
            assert!(d!().layers.len() == 1 && d!().layers[0].strokes == whole.strokes);

            // Moving and painting it leave the others alone. Let go, it is
            // still part of the drawing.
            double(&mut a, (300, 120));
            drag(&mut a, &[(300, 120), (310, 200), (320, 260)]);
            a.action(71);
            ui::paint(&mut a, screen.dc);
            assert!(!a.hits.iter().any(|h| h.0 == SPLIT) && a.hits.iter().any(|h| h.0 == REMOVE));
            drag(&mut a, &[(700, 400)]);
            assert_eq!(d!().layers.len(), 1);
            let now = d!().layers[0].clone();
            assert!(now.strokes[0] == whole.strokes[0] && now.strokes[2] == whole.strokes[2]);
            assert_eq!(now.strokes[1].ink, SWATCHES[1]);
            assert!(now.strokes[1].points[0].1 > 250.);
            // Colour, then movement: one step each, always as one drawing.
            d!().history(false);
            assert!(d!().layers.len() == 1 && d!().layers[0].strokes[1].ink == whole.strokes[1].ink);
            assert!(d!().layers[0].strokes[1].points[0].1 > 250.);
            d!().history(false);
            assert_eq!(d!().layers[0].strokes, whole.strokes);
            d!().history(true);
            d!().history(true);
            assert_eq!(d!().layers[0].strokes, now.strokes);
            // Undo while the line is still selected.
            double(&mut a, (300, 100));
            a.action(72);
            d!().history(false);
            assert!(d!().layers.len() == 1 && d!().layers[0].strokes == now.strokes);

            // One click on another line goes back to the whole drawing.
            double(&mut a, (300, 100));
            drag(&mut a, &[(300, 140)]);
            assert_eq!(held!().strokes.len(), 3);
            // It also works coming from another tool, and on a turned drawing.
            d!().deselect();
            let c = d!().layers[0].center();
            Rc::make_mut(&mut d!().layers[0]).angle = 90.;
            d!().render();
            let turned = |p: P| ((c.0 - (p.1 as f32 - c.1)) as i32, (c.1 + (p.0 as f32 - c.0)) as i32);
            a.action(24);
            double(&mut a, turned((300, 100)));
            assert!(d!().tool == Tool::Pen && a.input.is_null());
            assert_eq!(held!().strokes.len(), 1);
            let b = held!().bounds;
            assert!(b.3 > 180 && b.2 < 40, "a line that now stands: {b:?}");
            d!().deselect();
            assert!(d!().layers.len() == 1 && d!().layers[0].angle == 90.);

            // Fast lines from the same place are still lines, not a selection.
            a.action(20);
            drag(&mut a, &[(700, 300), (760, 300)]);
            a.mouse_event(WM_LBUTTONDBLCLK, at((700, 300)));
            a.mouse_event(WM_MOUSEMOVE, at((760, 340)));
            a.mouse_event(WM_LBUTTONUP, at((760, 340)));
            assert!(d!().selected.is_none());
            assert_eq!(d!().layers.last().unwrap().strokes.len(), 2);
        }
        gp::GdiplusShutdown(token);
    }
}
#[test]
fn render_ui() {
    unsafe {
        let token = graphics();
        {
            let mut a = App::new(null_mut());
            if a.hot != 0 {
                UnregisterHotKey(null_mut(), a.hot);
            }
            a.size = (ui::W, ui::H);
            a.studio.lang = 1;
            let test_hwnd = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                1140,
                760,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!test_hwnd.is_null());
            a.studio.hot.register(test_hwnd);
            a.cfg.lang = 1;
            a.cfg.quick = false;
            a.key = 83;
            a.mods = 6;
            a.status = "Atalho ativo: Ctrl + Shift + S".into();
            a.error = false;
            let panel = Surface::new(ui::W, ui::H).unwrap();
            ui::paint(&mut a, panel.dc);
            fs::create_dir_all("target/qa").unwrap();
            assert!(panel.save(Path::new("target/qa/settings.png")));
            for (name, kind) in [("intel", gpu::Kind::Qsv), ("cpu", gpu::Kind::Cpu)] {
                gpu::pretend(Some(kind));
                ui::paint(&mut a, panel.dc);
                assert!(panel.save(Path::new(&format!("target/qa/settings-{name}.png"))));
            }
            gpu::pretend(None);
            ui::paint(&mut a, panel.dc);
            for (i, y) in [204, 278, 352].into_iter().enumerate() {
                assert_eq!(a.hit((330, y)), EDIT_KEY + i);
                assert_eq!(a.hit((80, y)), REC + i);
            }
            // Every control that existed before the redesign must stay reachable.
            for id in [
                1, 2, 4, 8, 9, 10, 11, 12, 13, 49, FOLDER, GAME, AUDIO, SIZE, FPS, RATE, LENGTH,
                LESS, MORE, RC, MIC, MICS,
            ]
            .into_iter()
            .chain(HELP_BASE..=HELP_LAST)
            {
                let r = a.hits.iter().find(|(n, _)| *n == id).expect("control").1;
                assert!(r.0 >= 0 && r.1 >= 0 && r.0 + r.2 <= ui::W && r.1 + r.3 <= ui::H);
                assert_eq!(a.hit((r.0 + r.2 / 2, r.1 + r.3 / 2)), id);
            }
            // Longest labels, live readouts and an error, in every language.
            (a.studio.rec, a.studio.replay, a.studio.buffered) = (true, true, 12);
            a.studio.mic.on = true;
            a.studio.mic.pretend(0.7, false);
            a.studio.mic.device = Some(("x".into(), "Microfone (HyperX QuadCast S USB Audio)".into()));
            for lang in [1, 0, 2, 3, 4] {
                (a.studio.lang, a.cfg.lang) = (lang, lang);
                ui::paint(&mut a, panel.dc);
                assert!(panel.save(Path::new(&format!("target/qa/live-{lang}.png"))));
            }
            a.studio.mic.pretend(0., true);
            (a.studio.rec, a.studio.replay, a.studio.buffered) = (false, false, 0);
            (a.studio.lang, a.cfg.lang) = (1, 1);
            ui::paint(&mut a, panel.dc);
            assert!(panel.save(Path::new("target/qa/mic-fault.png")));
            a.studio.mic.on = false;
            a.studio.mic.pretend(0., false);
            // Custom animated dropdown preview
            if let Some((items, active)) = a.studio.menu_data(SIZE) {
                a.open_popup(SIZE, items, active);
                ui::paint(&mut a, panel.dc);
                assert!(panel.save(Path::new("target/qa/popup.png")));
                a.popup = None;
            }
            // Custom dark dialog preview
            a.dialog = Some(Dialog {
                title: "Bitrate (qualidade)".into(),
                body: "É a quantidade de dados gravada a cada segundo.\nQuanto maior o valor, mais nítido fica o vídeo em cenas rápidas.".into(),
                confirm: "Entendi".into(),
                cancel: None,
                kind: DialogKind::Info,
            });
            ui::paint(&mut a, panel.dc);
            assert!(panel.save(Path::new("target/qa/dialog.png")));
            a.dialog = None;
            a.studio.hot.begin(1);
            ui::paint(&mut a, panel.dc);
            assert_eq!(a.hit((80, 204)), 0);
            assert_eq!(a.hit((720, 560)), KEY_SAVE);
            assert!(panel.save(Path::new("target/qa/shortcut.png")));
            a.studio.hot.draft = None;
            a.studio.hot.release(test_hwnd);
            DestroyWindow(test_hwnd);
            a.size = (560, 482);
            a.mode = Mode::Selection;
            a.shot = Surface::new(560, 482);
            a.mouse = (12, 14);
            let mut preview = Surface::new(560, 482).unwrap();
            ui::paint(&mut a, preview.dc);
            let before = preview.pixels().to_vec();
            a.mouse = (530, 449);
            ui::paint(&mut a, preview.dc);
            assert_eq!(
                before
                    .iter()
                    .zip(preview.pixels())
                    .filter(|(l, r)| **l != **r)
                    .count(),
                0
            );
            a.size = (960, 600);
            let mut shot = Surface::new(960, 600).unwrap();
            shot.pixels().fill(0xd8dde2);
            a.shot = Some(shot);
            let select = Surface::new(960, 600).unwrap();
            a.mouse = (0, 0);
            ui::paint(&mut a, select.dc);
            assert!(select.save(Path::new("target/qa/select-hint.png")));
            a.anchor = Some((220, 140));
            a.mouse = (720, 430);
            ui::paint(&mut a, select.dc);
            assert!(select.save(Path::new("target/qa/select-drag.png")));
            a.anchor = None;
            a.shot = None;
            a.size = (1050, 630);
            a.mode = Mode::Editor;
            let image = Surface::new(720, 390).unwrap();
            fill(image.dc, R(0, 0, 720, 390), 0x284453);
            let mut doc = Doc::new(image).unwrap();
            doc.set(Tool::Arrow);
            doc.start((95, 200));
            doc.motion((220, 129));
            doc.finish();
            a.doc = Some(doc);
            let editor = Surface::new(1050, 630).unwrap();
            a.mouse = (84, 32);
            ui::paint(&mut a, editor.dc);
            assert!(editor.save(Path::new("target/qa/editor.png")));
            // Narrowest logical width: both bars must fit without overlapping.
            a.size = (890, 500);
            for (shot, (tool, chosen)) in [
                (Tool::Pen, false), (Tool::Pen, true), (Tool::Arrow, true), (Tool::Box, false),
                (Tool::Eraser, false), (Tool::Text, false),
            ]
            .into_iter()
            .enumerate()
            {
                // The longest words come in Russian.
                (a.studio.lang, a.cfg.lang) = if shot == 0 { (2, 2) } else { (1, 1) };
                let d = a.doc.as_mut().unwrap();
                d.set(tool);
                // Any mark will do: the bar only needs something selected.
                d.selected = chosen.then_some(0);
                let narrow = Surface::new(890, 500).unwrap();
                ui::paint(&mut a, narrow.dc);
                for (i, (m, p)) in a.hits.iter().enumerate() {
                    for (n, q) in &a.hits[i + 1..] {
                        let apart = p.0 + p.2 <= q.0
                            || q.0 + q.2 <= p.0
                            || p.1 + p.3 <= q.1
                            || q.1 + q.3 <= p.1;
                        assert!(apart, "{m} overlaps {n}");
                    }
                }
                assert!(narrow.save(Path::new(&format!("target/qa/editor-narrow-{shot}.png"))));
            }
            a.doc.as_mut().unwrap().deselect();
            a.size = (1050, 630);
            a.dialog = Some(Dialog {
                title: "Suite Print".into(),
                body: a.cfg.s(46).into(),
                confirm: "Fechar sem salvar".into(),
                cancel: Some(a.cfg.s(39).into()),
                kind: DialogKind::CloseDiscard,
            });
            ui::paint(&mut a, editor.dc);
            assert!(editor.save(Path::new("target/qa/discard.png")));
            a.dialog = None;
            // Font chooser: search, live change of the selected text, one undo step.
            {
                let d = a.doc.as_mut().unwrap();
                d.set(Tool::Text);
                let mut note = d.mark((60, 60));
                note.caption = "Boa jogada!".into();
                d.layers.push(Rc::new(note));
                d.selected = Some(d.layers.len() - 1);
                d.render();
                ui::paint(&mut a, editor.dc);
                a.open_picker();
                ui::paint(&mut a, editor.dc);
                assert!(editor.save(Path::new("target/qa/fonts.png")));
                for c in "arial".chars() {
                    a.picker_type(c as usize);
                }
                assert!(!a.picker.as_ref().unwrap().view.is_empty());
                a.picker_key(40);
                a.action(FONT_STYLE + 1);
                a.action(FONT_MORE);
                ui::paint(&mut a, editor.dc);
                assert!(editor.save(Path::new("target/qa/fonts-search.png")));
                let d = a.doc.as_ref().unwrap();
                let f = d.layers.last().unwrap().font;
                assert!(from_buf(&f.lfFaceName).starts_with("Arial"));
                assert_eq!((f.lfItalic, f.lfHeight), (1, -32));
                for c in "zzzz".chars() {
                    a.picker_type(c as usize);
                }
                a.picker_key(40);
                ui::paint(&mut a, editor.dc);
                assert!(editor.save(Path::new("target/qa/fonts-none.png")));
                a.picker_key(27);
                assert!(a.picker.is_none());
                let d = a.doc.as_mut().unwrap();
                d.history(false);
                let f = d.layers.last().unwrap().font;
                assert_eq!(from_buf(&f.lfFaceName), "Segoe UI");
                d.history(false);
                a.size = (890, 390);
                let low = Surface::new(890, 390).unwrap();
                a.open_picker();
                ui::paint(&mut a, low.dc);
                assert!(low.save(Path::new("target/qa/fonts-low.png")));
                for (id, r) in &a.hits {
                    assert!(r.1 >= 0 && r.1 + r.3 <= 390, "{id} outside the window");
                }
                a.close_picker();
                a.size = (1050, 630);
            }
            // Preview inserted rotated image with dotted border + handles
            if let Some(im) = Image::open(Path::new("target/qa/roundtrip.png")) {
                if let Some(doc) = a.doc.as_mut() {
                    doc.insert_image_centered(Rc::new(im));
                    if let Some(i) = doc.selected {
                        Rc::make_mut(&mut doc.layers[i]).angle = 16.0;
                        doc.render();
                    }
                }
                ui::paint(&mut a, editor.dc);
                assert!(editor.save(Path::new("target/qa/editor_img.png")));
            }
        }
        gp::GdiplusShutdown(token);
    }
}

#[test]
#[ignore = "uses a visible synthetic fullscreen window on an interactive desktop"]
fn live_game_window() {
    unsafe {
        SetProcessDPIAware();
        let token = graphics();
        let instance = GetModuleHandleW(null());
        let class = wide("SuitePrint.Test.Fullscreen");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW,
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Suite Print QA").as_ptr(),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            560,
            482,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!hwnd.is_null());
        let mut a = App::new(hwnd);
        a.cfg.quick = false;
        a.cfg.delay = 0;
        a.settings();
        APP.with(|s| *s.borrow_mut() = Some(a));
        UpdateWindow(hwnd);
        let b = capture::monitor(hwnd);
        let dummy = CreateWindowExW(
            WS_EX_TOPMOST,
            wide("STATIC").as_ptr(),
            null(),
            WS_POPUP | WS_VISIBLE,
            b.0,
            b.1,
            b.2,
            b.3,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!dummy.is_null());
        SetForegroundWindow(dummy);
        UpdateWindow(dummy);
        let dc = GetDC(dummy);
        fill(dc, R(0, 0, b.2, b.3), 0x186363);
        GdiFlush();
        ReleaseDC(dummy, dc);
        DwmFlush();
        std::thread::sleep(std::time::Duration::from_millis(260));
        assert!(capture::game(dummy, b));
        assert_eq!(GetForegroundWindow(), dummy);
        record::live_frame_test();
        let shot = capture::dxgi(dummy).expect("DXGI");
        assert_eq!(GetPixel(shot.dc, shot.w / 2, shot.h / 2), bgr(0x186363));
        let hot = APP.with(|s| s.borrow().as_ref().unwrap().hot);
        SendMessageW(hwnd, WM_HOTKEY, hot as usize, 0);
        UpdateWindow(hwnd);
        APP.with(|s| assert!(s.borrow().as_ref().unwrap().mode == Mode::Selection));
        let at = |x: i32, y: i32| (x | (y << 16)) as isize;
        SendMessageW(hwnd, WM_LBUTTONDOWN, 1, at(b.2 / 4, b.3 / 4));
        SendMessageW(hwnd, WM_MOUSEMOVE, 1, at(b.2 * 3 / 4, b.3 * 3 / 4));
        SendMessageW(hwnd, WM_LBUTTONUP, 0, at(b.2 * 3 / 4, b.3 * 3 / 4));
        UpdateWindow(hwnd);
        APP.with(|s| {
            let mut state = s.borrow_mut();
            let a = state.as_mut().unwrap();
            assert!(a.mode == Mode::Editor);
            let doc = a.doc.as_mut().unwrap();
            let im = &doc.base;
            assert_eq!(GetPixel(im.dc, im.w / 2, im.h / 2), bgr(0x186363));
            assert!((im.w - b.2 / 2).abs() <= 1 && (im.h - b.3 / 2).abs() <= 1);
            println!(
                "DXGI {}x{} -> {}x{}; focus and color OK",
                b.2, b.3, im.w, im.h
            );
            doc.set(Tool::Text);
            doc.dirty = false;
            a.begin_text((40, 40));
            SetWindowTextW(a.input, wide("Texto de exemplo").as_ptr());
            a.redraw();
        });
        UpdateWindow(hwnd);
        APP.with(|s| {
            let mut state = s.borrow_mut();
            let a = state.as_mut().unwrap();
            RedrawWindow(a.input, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_UPDATENOW);
            let view = Surface::new(a.size.0, a.size.1).unwrap();
            let dc = GetDC(hwnd);
            BitBlt(view.dc, 0, 0, view.w, view.h, dc, 0, 0, SRCCOPY);
            ReleaseDC(hwnd, dc);
            fs::create_dir_all("target/qa").unwrap();
            assert!(view.save(Path::new("target/qa/text-input.png")));
            a.end_text(false);
            assert!(!a.doc.as_ref().unwrap().dirty);
        });
        DestroyWindow(dummy);
        SendMessageW(hwnd, WM_CLOSE, 0, 0);
        UpdateWindow(hwnd);
        APP.with(|s| {
            let a = s.borrow_mut().take().unwrap();
            assert!(a.mode == Mode::Settings);
            UnregisterHotKey(hwnd, a.hot);
        });
        DestroyWindow(hwnd);
        gp::GdiplusShutdown(token);
    }
}

#[test]
#[ignore = "NVENC + WASAPI + Win32 shortcut integration"]
fn studio_hotkeys() {
    unsafe {
        use std::{
            os::windows::process::CommandExt,
            thread::sleep,
            time::{Duration, Instant},
        };
        let mut silent = std::process::Command::new("powershell.exe")
            .creation_flags(0x08000000)
            .args(["-NoProfile", "-Command", "Start-Sleep -Seconds 30"])
            .spawn()
            .unwrap();
        let token = graphics();
        let hwnd = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            994,
            660,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!hwnd.is_null());
        let mut app = App::new(hwnd);
        assert!((0..3).all(|i| app.studio.hot.active(i)));
        let dir = std::env::current_dir()
            .unwrap()
            .join("target/qa")
            .join(format!(
                "bindings-{}-{}",
                std::process::id(),
                GetTickCount64()
            ));
        app.cfg.dir = dir.clone();
        app.studio.hot.release(hwnd);
        app.studio.hot = VideoKeys::load(&dir);
        app.studio.hot.register(hwnd);
        let original = app.studio.hot.values;
        for i in 0..3 {
            app.action(EDIT_KEY + i);
            app.capture_key(WM_HOTKEY, 0, (((VK_F19 as usize + i) << 16) | 3) as isize);
            app.action(KEY_SAVE);
            assert!(app.studio.hot.draft.is_none());
            assert!(app.studio.hot.active(i));
            assert_eq!(app.studio.hot.action(app.studio.hot.id(i)), Some(REC + i));
            assert_eq!(app.studio.hot.action(REC + i), None);
        }
        let custom = app.studio.hot.values;
        assert_eq!(custom, VideoKeys::load(&dir).values);
        app.action(EDIT_KEY);
        for conflict in [
            custom[1],
            Binding {
                mods: app.cfg.mods,
                key: app.cfg.key,
            },
            Binding { mods: 0, key: 65 },
        ] {
            app.studio.hot.draft.as_mut().unwrap().binding = conflict;
            app.action(KEY_SAVE);
            assert!(!app.studio.hot.draft.as_ref().unwrap().error.is_empty());
            assert_eq!(app.studio.hot.values, custom);
        }
        let busy = Binding {
            mods: 3,
            key: VK_F22 as u32,
        };
        assert_ne!(RegisterHotKey(null_mut(), 901, busy.mods, busy.key), 0);
        app.studio.hot.draft.as_mut().unwrap().binding = busy;
        app.action(KEY_SAVE);
        assert!(app.studio.hot.draft.is_some());
        assert_eq!(VideoKeys::load(&dir).values, custom);
        UnregisterHotKey(null_mut(), 901);
        app.action(KEY_DEFAULT);
        assert_eq!(app.studio.hot.draft.as_ref().unwrap().binding, original[0]);
        app.capture_key(WM_KEYDOWN, VK_ESCAPE as usize, 0);
        assert_eq!(app.studio.hot.values, custom);
        // Make the preferences directory an ordinary file to simulate a failed save.
        app.cfg.dir = dir.join("atalho-gravacao.txt");
        app.action(EDIT_KEY);
        app.studio.hot.draft.as_mut().unwrap().binding = busy;
        app.action(KEY_SAVE);
        assert!(app.studio.hot.draft.is_some());
        assert_eq!(app.studio.hot.values, custom);
        assert_ne!(RegisterHotKey(null_mut(), 901, busy.mods, busy.key), 0);
        UnregisterHotKey(null_mut(), 901);
        app.action(KEY_CANCEL);
        app.cfg.dir = dir.clone();
        let ids = std::array::from_fn::<_, 3, _>(|i| app.studio.hot.id(i));
        println!("Test bindings: {:?}, ids {:?}", custom, ids);
        let cfg = &mut app.studio.cfg;
        let videos = std::env::current_dir()
            .unwrap()
            .join("target/qa/shortcuts")
            .join(format!("run-{}", GetTickCount64()));
        cfg.ff = std::env::current_dir().unwrap().join("Media/ffmpeg.exe");
        cfg.folder = videos.clone();
        cfg.pattern = true;
        cfg.seconds = 5;
        cfg.fps = 30;
        cfg.rate = 6;
        cfg.res = 720;
        cfg.game = true;
        app.studio.target = Some((silent.id(), studio::process(silent.id()).unwrap()));
        app.event(WM_HOTKEY, ids[2], 0);
        assert!(app.studio.running.is_none());
        app.event(WM_HOTKEY, ids[1], 0);
        let start = Instant::now();
        let mut step = 0;
        loop {
            assert!(
                start.elapsed().as_secs() < 19,
                "timeout {}",
                app.studio.note
            );
            sleep(Duration::from_millis(80));
            app.event(WM_TIMER, POLL, 0);
            assert!(!app.studio.bad, "{}", app.studio.note);
            match step {
                0 if app.studio.buffered >= 1 => {
                    app.event(WM_HOTKEY, ids[0], 0);
                    step += 1;
                }
                1 if app.studio.buffered >= 5 => {
                    app.event(WM_HOTKEY, ids[0], 0);
                    assert!(app.studio.replay && !app.studio.rec);
                    step += 1;
                }
                2 if start.elapsed().as_millis() > 6800 => {
                    app.event(WM_HOTKEY, ids[2], 0);
                    step += 1;
                }
                // Not the note: the video may finish just after and replace it.
                3 if app.studio.news.iter().any(|n| n.topic == Topic::Clip) => {
                    app.event(WM_HOTKEY, ids[1], 0);
                    step += 1;
                }
                4 if app.studio.running.is_none() => break,
                _ => {}
            }
        }
        // Everything that matters was announced once, in this order.
        let told: Vec<_> = app.studio.news.iter().map(|n| (n.topic, n.title.as_str())).collect();
        println!("Announced: {told:?}");
        let s = |i| app.studio.s(i);
        for wanted in [
            (Topic::Replay, s(33)),
            (Topic::Rec, s(30)),
            (Topic::Rec, s(31)),
            (Topic::Rec, s(32)),
            (Topic::Clip, s(36)),
            (Topic::Replay, s(27)),
        ] {
            assert_eq!(told.iter().filter(|t| **t == wanted).count(), 1, "{wanted:?}");
        }
        use chime::Cue::*;
        // The first press asked for a clip with the replay still off.
        assert_eq!(app.studio.heard[..2], [Fail, ReplayOn]);
        let mut rest = app.studio.heard[2..].to_vec();
        assert_eq!(rest.pop(), Some(ReplayOff));
        assert_eq!(rest, [RecOn, RecOff, Clip]);
        let files: Vec<_> = fs::read_dir(videos)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.path().extension().is_some_and(|s| s == "mp4"))
            .collect();
        assert!(files.len() >= 2);
        let _ = silent.kill();
        let _ = silent.wait();
        app.studio.hot.release(hwnd);
        app.studio.hot = VideoKeys::load(&dir);
        app.studio.hot.register(hwnd);
        assert_eq!(app.studio.hot.values, custom);
        assert!((0..3).all(|i| app.studio.hot.active(i)));
        for i in 0..3 {
            app.action(EDIT_KEY + i);
            app.action(KEY_DEFAULT);
            app.capture_key(WM_KEYDOWN, VK_RETURN as usize, 0);
        }
        assert_eq!(app.studio.hot.values, original);
        assert_eq!(VideoKeys::load(&dir).values, original);
        app.studio.hot.release(hwnd);
        for file in [
            "atalho-gravacao.txt",
            "atalho-replay.txt",
            "atalho-clipe.txt",
        ] {
            fs::remove_file(dir.join(file)).unwrap();
        }
        fs::remove_dir(dir).unwrap();
        UnregisterHotKey(hwnd, app.hot);
        DestroyWindow(hwnd);
        gp::GdiplusShutdown(token);
    }
}

/// Frame cost. Run in release: `cargo test --release paint_cost -- --ignored --nocapture`.
#[test]
#[ignore = "benchmark"]
fn paint_cost() {
    unsafe {
        let token = graphics();
        {
            let mut a = App::new(null_mut());
            if a.hot != 0 {
                UnregisterHotKey(null_mut(), a.hot);
            }
            let time = |a: &mut App, name: &str| {
                let out = Surface::new(a.size.0, a.size.1).unwrap();
                ui::paint(a, out.dc);
                let t = std::time::Instant::now();
                for i in 0..60 {
                    a.mouse = (60 + i * 5, 210);
                    ui::paint(a, out.dc);
                }
                GdiFlush();
                println!("{name}: {:.2} ms", t.elapsed().as_secs_f64() * 1000. / 60.);
            };
            a.size = (ui::W, ui::H);
            time(&mut a, "settings");
            a.stage = ui::Stage::new(Motion::new(false));
            let out = Surface::new(ui::W, ui::H).unwrap();
            for (name, open) in [("dialog opening", true), ("dialog closing", false)] {
                if open {
                    a.warn("Teste")
                } else {
                    a.dialog = None
                }
                let (mut n, t) = (0, std::time::Instant::now());
                ui::paint(&mut a, out.dc);
                while a.stage.motion.busy() {
                    ui::paint(&mut a, out.dc);
                    n += 1;
                }
                println!("{name}: {:.2} ms", t.elapsed().as_secs_f64() * 1000. / n as f64);
            }
            let ms = |name: &str, f: &mut dyn FnMut()| {
                let t = std::time::Instant::now();
                for _ in 0..50 {
                    f();
                    GdiFlush();
                }
                println!("  {name}: {:.2} ms", t.elapsed().as_secs_f64() * 20.);
            };
            let r = R(330, 300, 480, 200);
            let (x, y) = (grab(out.dc, r).unwrap(), grab(out.dc, r).unwrap());
            let pose = Pose { scale: 0.97, origin: (0.5, 0.5), shift: (0., 0.), alpha: 0.5 };
            ms("compose", &mut || compose(out.dc, r, &x, &y, pose, 17));
            ms("grab", &mut || drop(grab(out.dc, r)));
            ms("round", &mut || round_argb(out.dc, R(10, 10, 170, 36), 10, 0xff2a2a30, 0));
            ms("large round", &mut || round_argb(out.dc, R(392, 10, 728, 290), 16, 0xff2a2a30, 0));
            ms("label", &mut || label(out.dc, R(10, 10, 170, 36), "Resolução", 15, false, 0xffffff, false));
            let screen = GetDC(null_mut());
            println!("  refresh: {} Hz", GetDeviceCaps(screen, VREFRESH as i32));
            ReleaseDC(null_mut(), screen);
            a.stage = ui::Stage::new(Motion::new(true));
            a.mode = Mode::Selection;
            a.size = (1920, 1080);
            a.shot = Surface::new(1920, 1080);
            a.anchor = Some((40, 40));
            let screen = Surface::new(1920, 1080).unwrap();
            ui::paint(&mut a, screen.dc);
            a.mouse = (1500, 900);
            ms("selection drag 1080p", &mut || ui::paint(&mut a, screen.dc));
            (a.shot, a.anchor) = (None, None);
            a.mode = Mode::Editor;
            a.size = (1160, 790);
            let image = Surface::new(1920, 1080).unwrap();
            fill(image.dc, R(0, 0, 1920, 1080), 0x284453);
            a.doc = Doc::new(image);
            time(&mut a, "editor");
            // Dragging a large photo over the capture.
            {
                let mut photo = Surface::new(4000, 3000).unwrap();
                for (i, p) in photo.pixels().iter_mut().enumerate() {
                    *p = 0xff00_0000 | (i as u32).wrapping_mul(2_654_435);
                }
                fs::create_dir_all("target/qa").unwrap();
                let file = Path::new("target/qa/photo.png");
                assert!(photo.save(file));
                let t = std::time::Instant::now();
                let im = Rc::new(Image::open(file).unwrap());
                println!("photo open: {:.2} ms", t.elapsed().as_secs_f64() * 1000.);
                let t = std::time::Instant::now();
                let doc = a.doc.as_mut().unwrap();
                doc.insert_image_centered(im);
                println!("photo insert: {:.2} ms", t.elapsed().as_secs_f64() * 1000.);
                doc.start((960, 540));
                let out = Surface::new(1160, 790).unwrap();
                let t = std::time::Instant::now();
                ui::paint(&mut a, out.dc);
                println!("photo grab: {:.2} ms", t.elapsed().as_secs_f64() * 1000.);
                let mut worst = 0f64;
                let all = std::time::Instant::now();
                for i in 0..30 {
                    let t = std::time::Instant::now();
                    a.doc.as_mut().unwrap().motion((960 + i * 7, 540 + i * 3));
                    ui::paint(&mut a, out.dc);
                    GdiFlush();
                    worst = worst.max(t.elapsed().as_secs_f64() * 1000.);
                }
                println!("image drag: {:.2} ms, worst {worst:.2} ms", all.elapsed().as_secs_f64() * 1000. / 30.);
                let t = std::time::Instant::now();
                a.doc.as_mut().unwrap().finish();
                ui::paint(&mut a, out.dc);
                println!("image drop: {:.2} ms", t.elapsed().as_secs_f64() * 1000.);
                let d = a.doc.as_mut().unwrap();
                d.set(Tool::Pen);
                d.start((200, 200));
                let mut i = 0;
                ms("brush", &mut || {
                    i += 1;
                    let t = i as f32 / 9.;
                    a.doc.as_mut().unwrap().trace((900. + 600. * t.cos(), 500. + 300. * (t * 1.3).sin()));
                    ui::paint(&mut a, out.dc);
                });
                let t = std::time::Instant::now();
                a.doc.as_mut().unwrap().finish();
                ui::paint(&mut a, out.dc);
                println!("brush release: {:.2} ms", t.elapsed().as_secs_f64() * 1000.);
                let d = a.doc.as_mut().unwrap();
                d.set(Tool::Eraser);
                d.start((200, 200));
                let mut x = 200;
                ms("eraser", &mut || {
                    x += 25;
                    a.doc.as_mut().unwrap().motion((x, 500));
                    ui::paint(&mut a, out.dc);
                });
                let d = a.doc.as_mut().unwrap();
                d.finish();
                d.set(Tool::Text);
                let mut note = d.mark((400, 400));
                note.caption = "Texto".into();
                d.layers.push(Rc::new(note));
                d.render();
                d.start((410, 410));
                let mut x = 410;
                ms("text drag", &mut || {
                    x += 5;
                    a.doc.as_mut().unwrap().motion((x, 420));
                    ui::paint(&mut a, out.dc);
                });
                a.doc.as_mut().unwrap().finish();
                a.open_picker();
                let t = std::time::Instant::now();
                ui::paint(&mut a, out.dc);
                println!("  fonts, first frame: {:.2} ms", t.elapsed().as_secs_f64() * 1000.);
                ms("fonts wheel", &mut || {
                    a.picker_wheel(false);
                    ui::paint(&mut a, out.dc);
                });
            }
        }
        gp::GdiplusShutdown(token);
    }
}

/// The font list opened from the text window: its field must give way and return.
#[test]
fn fonts_over_text_field() {
    unsafe {
        let token = graphics();
        {
            let hwnd = CreateWindowExW(
                0, wide("STATIC").as_ptr(), null(), WS_POPUP, 0, 0, 1050, 790,
                null_mut(), null_mut(), GetModuleHandleW(null()), null(),
            );
            let mut a = App::new(null_mut());
            if a.hot != 0 {
                UnregisterHotKey(null_mut(), a.hot);
            }
            (a.studio.lang, a.cfg.lang) = (1, 1);
            a.hwnd = hwnd;
            a.mode = Mode::Editor;
            let image = Surface::new(1280, 720).unwrap();
            fill(image.dc, R(0, 0, 1280, 720), 0x284453);
            a.doc = Doc::new(image);
            a.doc.as_mut().unwrap().set(Tool::Text);
            a.begin_text((100, 100));
            SetWindowTextW(a.input, wide("Boa jogada!").as_ptr());
            let out = Surface::new(a.size.0, a.size.1).unwrap();
            ui::paint(&mut a, out.dc);
            let shown = |a: &App| GetWindowLongPtrW(a.input, GWL_STYLE) as u32 & WS_VISIBLE != 0;
            assert!(shown(&a));
            a.action(35);
            assert!(!shown(&a) && a.picker.is_some());
            for c in "georgia".chars() {
                a.event(WM_CHAR, c as usize, 0);
            }
            a.event(WM_KEYDOWN, 40, 0);
            ui::paint(&mut a, out.dc);
            fs::create_dir_all("target/qa").unwrap();
            assert!(out.save(Path::new("target/qa/fonts-text.png")));
            a.event(WM_KEYDOWN, 27, 0);
            assert!(shown(&a) && a.picker.is_none() && !a.input.is_null());
            a.end_text(true);
            let d = a.doc.as_ref().unwrap();
            assert_eq!(d.layers[0].caption, "Boa jogada!");
            assert_eq!(from_buf(&d.layers[0].font.lfFaceName), "Georgia");
            drop(a);
            DestroyWindow(hwnd);
        }
        gp::GdiplusShutdown(token);
    }
}

/// Real message loop, window almost outside the screen: drags a large photo with
/// far more mouse messages than the screen can show.
#[test]
#[ignore = "opens a window at the edge of the desktop"]
fn drag_pace() {
    unsafe {
        let token = graphics();
        let instance = GetModuleHandleW(null());
        let class = wide("SuitePrint.Test.Drag");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            null(),
            WS_POPUP,
            GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN) - 2,
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            1160,
            790,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!hwnd.is_null());
        let mut app = App::new(null_mut());
        if app.hot != 0 {
            UnregisterHotKey(null_mut(), app.hot);
        }
        app.hwnd = hwnd;
        app.stage = ui::Stage::new(Motion::new(false));
        app.mode = Mode::Editor;
        let mut photo = Surface::new(4000, 3000).unwrap();
        photo.pixels().fill(0xff30_60a0);
        fs::create_dir_all("target/qa").unwrap();
        let file = Path::new("target/qa/photo-flat.png");
        assert!(photo.save(file));
        let mut doc = Doc::new(Surface::new(1920, 1080).unwrap()).unwrap();
        doc.insert_image_centered(Rc::new(Image::open(file).unwrap()));
        let from = doc.layers[0].bounds;
        app.doc = Some(doc);
        app.measure();
        APP.with(|a| *a.borrow_mut() = Some(app));
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        UpdateWindow(hwnd);
        FRAMES.with(|f| f.borrow_mut().clear());
        let window = hwnd as usize;
        let script = std::thread::spawn(move || {
            let hwnd = window as HWND;
            let at = |x: isize| 380 << 16 | x;
            PostMessageW(hwnd, WM_LBUTTONDOWN, 1, at(500));
            for i in 0..500 {
                PostMessageW(hwnd, WM_MOUSEMOVE, 1, at(500 + i / 5));
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            PostMessageW(hwnd, WM_LBUTTONUP, 0, at(600));
            std::thread::sleep(std::time::Duration::from_millis(500));
            PostMessageW(hwnd, WM_QUIT, 0, 0);
        });
        message_loop(hwnd);
        script.join().unwrap();
        let app = APP.with(|a| a.borrow_mut().take()).unwrap();
        let doc = app.doc.as_ref().unwrap();
        assert!(doc.layers[0].bounds.0 > from.0 + 100 && doc.drag.is_none());
        assert!(!app.stage.motion.busy());
        let frames = FRAMES.with(|f| f.borrow().clone());
        let mut gaps: Vec<f64> =
            frames.windows(2).map(|w| (w[1] - w[0]).as_secs_f64() * 1000.).collect();
        gaps.sort_by(f64::total_cmp);
        let n = gaps.len();
        println!("{n} frames, median {:.1} ms, p95 {:.1} ms, max {:.1} ms", gaps[n / 2], gaps[n * 95 / 100], gaps[n - 1]);
        assert!(gaps[n / 2] < 20.);
        drop(app);
        DestroyWindow(hwnd);
        gp::GdiplusShutdown(token);
    }
}

/// Opens the font chooser and runs through the list with nothing loaded yet:
/// the window must keep its pace while the other thread loads.
#[test]
#[ignore = "benchmark"]
fn font_pace() {
    unsafe {
        let token = graphics();
        {
            specimen::WAIT.store(false, std::sync::atomic::Ordering::Relaxed);
            let mut a = App::new(null_mut());
            if a.hot != 0 {
                UnregisterHotKey(null_mut(), a.hot);
            }
            a.stage = ui::Stage::new(Motion::new(false));
            (a.mode, a.size) = (Mode::Editor, (1160, 790));
            let image = Surface::new(1920, 1080).unwrap();
            a.doc = Doc::new(image);
            a.doc.as_mut().unwrap().set(Tool::Text);
            let out = Surface::new(1160, 790).unwrap();
            ui::paint(&mut a, out.dc);
            let t = std::time::Instant::now();
            a.open_picker();
            println!("open: {:.2} ms", t.elapsed().as_secs_f64() * 1000.);
            let mut costs = vec![];
            for i in 0..240 {
                if i % 12 == 0 {
                    a.picker_wheel(i % 48 == 0);
                }
                let t = std::time::Instant::now();
                ui::paint(&mut a, out.dc);
                GdiFlush();
                costs.push(t.elapsed().as_secs_f64() * 1000.);
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            costs.sort_by(f64::total_cmp);
            println!("frames: median {:.2}, p95 {:.2}, max {:.2} ms", costs[120], costs[228], costs[239]);
            let t = std::time::Instant::now();
            let p = a.picker.as_ref().unwrap();
            let id = FONT_ITEM + p.view[p.scroll as usize / 40 + 2];
            a.action(id);
            ui::paint(&mut a, out.dc);
            println!("pick: {:.2} ms", t.elapsed().as_secs_f64() * 1000.);
        }
        gp::GdiplusShutdown(token);
    }
}

/// Runs one transition to its end, keeps pictures of it, and requires the last
/// frame to be equal to the still screen.
unsafe fn run(a: &mut App, name: &str, area: R, change: &mut dyn FnMut(&mut App)) {
        let mut out = Surface::new(a.size.0, a.size.1).unwrap();
        a.stage.motion.instant = false;
        for _ in 0..200 {
            ui::paint(a, out.dc);
            if !a.stage.motion.busy() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let first = out.pixels().to_vec();
        change(a);
        let strip = Surface::new(area.2 * 3, area.3 * 2).unwrap();
        let mut between = 0;
        let start = std::time::Instant::now();
        let marks = [20, 60, 110, 170, 260];
        for (i, ms) in marks.into_iter().enumerate() {
            let at = std::time::Duration::from_millis(ms);
            std::thread::sleep(at.saturating_sub(start.elapsed()));
            ui::paint(a, out.dc);
            between += (out.pixels() != first.as_slice()) as i32;
            let (x, y) = (i as i32 % 3 * area.2, i as i32 / 3 * area.3);
            BitBlt(strip.dc, x, y, area.2, area.3, out.dc, area.0, area.1, SRCCOPY);
        }
        while a.stage.motion.busy() {
            assert!(start.elapsed().as_secs() < 4, "{name} never ends");
            std::thread::sleep(std::time::Duration::from_millis(15));
            ui::paint(a, out.dc);
        }
        BitBlt(strip.dc, area.2 * 2, area.3, area.2, area.3, out.dc, area.0, area.1, SRCCOPY);
        assert!(strip.save(Path::new(&format!("target/qa/motion-{name}.png"))));
        assert!(between > 0, "{name} did not move");
        let settled = out.pixels().to_vec();
        a.stage = ui::Stage::new(Motion::new(true));
        ui::paint(a, out.dc);
        let off = settled.iter().zip(out.pixels()).filter(|(l, r)| **l != **r).count();
        assert_eq!(off, 0, "{name} rests on a different picture");
}
/// Every transition must pass through intermediate frames and rest exactly on
/// the picture drawn without animation. Strips go to `target/qa/motion-*.png`.
#[test]
fn transitions_settle() {
    unsafe {
        let token = graphics();
        {
            let mut a = App::new(null_mut());
            if a.hot != 0 {
                UnregisterHotKey(null_mut(), a.hot);
            }
            (a.studio.lang, a.cfg.lang) = (1, 1);
            (a.status, a.error) = (String::new(), false);
            a.stage.motion.reduced = false;
            // The recording clock stays at zero, or it could tick mid-comparison.
            a.studio.start += std::time::Duration::from_secs(3600);
            fs::create_dir_all("target/qa").unwrap();
            a.size = (ui::W, ui::H);
            let rail = R(10, 74, 380, 330);
            run(&mut a, "record", rail, &mut |a| a.studio.rec = true);
            run(&mut a, "replay", R(10, 240, 380, 330), &mut |a| {
                (a.studio.replay, a.studio.buffered) = (true, 12)
            });
            run(&mut a, "clip", rail, &mut |a| a.stage.motion.kick((Part::Flash, CLIP), 700.));
            run(&mut a, "stop", rail, &mut |a| {
                (a.studio.rec, a.studio.replay) = (false, false)
            });
            run(&mut a, "hover", rail, &mut |a| a.mouse = (80, 120));
            run(&mut a, "press", rail, &mut |a| {
                a.pressed = 13;
            });
            a.pressed = 0;
            a.mouse = (-1, -1);
            run(&mut a, "toggle", R(720, 60, 410, 360), &mut |a| {
                a.studio.cfg.fps = 90 - a.studio.cfg.fps;
                a.studio.cfg.vbr = !a.studio.cfg.vbr;
                a.cfg.quick = !a.cfg.quick;
                a.mods ^= 1;
            });
            run(&mut a, "saved", R(720, 20, 410, 100), &mut |a| a.done(9));
            run(&mut a, "menu", R(720, 220, 410, 330), &mut |a| {
                let (items, active) = a.studio.menu_data(SIZE).unwrap();
                a.open_popup(SIZE, items, active);
            });
            run(&mut a, "menu-close", R(720, 220, 410, 330), &mut |a| a.close_popup());
            run(&mut a, "sheet", R(300, 220, 540, 370), &mut |a| a.studio.hot.begin(1));
            run(&mut a, "sheet-close", R(300, 220, 540, 370), &mut |a| a.studio.hot.draft = None);
            run(&mut a, "dialog", R(300, 220, 540, 370), &mut |a| a.warn("Teste"));
        }
        gp::GdiplusShutdown(token);
    }
}
#[test]
fn transitions_settle_editor() {
    unsafe {
        let token = graphics();
        {
            let mut a = App::new(null_mut());
            if a.hot != 0 {
                UnregisterHotKey(null_mut(), a.hot);
            }
            (a.studio.lang, a.cfg.lang) = (1, 1);
            (a.status, a.error) = (String::new(), false);
            a.stage.motion.reduced = false;
            // The recording clock stays at zero, or it could tick mid-comparison.
            a.studio.start += std::time::Duration::from_secs(3600);
            fs::create_dir_all("target/qa").unwrap();
            a.dialog = None;
            a.mode = Mode::Editor;
            a.size = (1050, 630);
            let image = Surface::new(1920, 1080).unwrap();
            fill(image.dc, R(0, 0, 1920, 1080), 0x284453);
            a.doc = Doc::new(image);
            // A picture under an arrow, so both sides of the stack are there.
            run(&mut a, "photo", R(250, 60, 560, 440), &mut |a| {
                let mut s = Surface::new(900, 600).unwrap();
                for (i, p) in s.pixels().iter_mut().enumerate() {
                    *p = 0xff00_0000 | (i as u32 % 900 / 4) << 16 | (i as u32 / 900 / 3) << 8 | 0x60;
                }
                assert!(s.save(Path::new("target/qa/gradient.png")));
                let im = Image::open(Path::new("target/qa/gradient.png")).unwrap();
                a.doc.as_mut().unwrap().insert_image_centered(Rc::new(im));
                a.stage.motion.kick((Part::Pop, 0), 380.);
            });
            let d = a.doc.as_mut().unwrap();
            d.set(Tool::Arrow);
            d.start((700, 300));
            d.motion((1200, 800));
            d.finish();
            d.set(Tool::Image);
            run(&mut a, "photo-drag", R(250, 60, 560, 440), &mut |a| {
                let d = a.doc.as_mut().unwrap();
                d.start((960, 600));
                d.motion((760, 480));
            });
            let before = a.doc.as_ref().unwrap().rev;
            a.doc.as_mut().unwrap().motion((700, 450));
            assert_eq!(a.doc.as_ref().unwrap().rev, before, "the drag redrew the document");
            run(&mut a, "photo-drop", R(250, 60, 560, 440), &mut |a| a.doc.as_mut().unwrap().finish());
            let all = R(0, 60, 1050, 500);
            let drag = |a: &mut App, from: P, to: P| {
                let d = a.doc.as_mut().unwrap();
                d.reach = 16.;
                d.start(from);
                d.motion(to);
            };
            run(&mut a, "guide-far", all, &mut |a| drag(a, (700, 450), (600, 380)));
            run(&mut a, "guide-one", all, &mut |a| a.doc.as_mut().unwrap().motion((970, 380)));
            run(&mut a, "guide-both", all, &mut |a| a.doc.as_mut().unwrap().motion((970, 592)));
            assert_eq!(a.doc.as_ref().unwrap().pull.as_ref().unwrap().on, [true, true, false]);
            run(&mut a, "guide-drop", all, &mut |a| a.doc.as_mut().unwrap().finish());
            let m = &a.doc.as_ref().unwrap().layers[0];
            let knob = (960, (m.bounds.1 as f32 - (m.bounds.2 as f32 * 0.08).clamp(24., 48.)) as i32);
            run(&mut a, "turn", all, &mut |a| drag(a, knob, (1160, 240)));
            run(&mut a, "turn-zero", all, &mut |a| a.doc.as_mut().unwrap().motion((975, 140)));
            assert_eq!(a.doc.as_ref().unwrap().layers[0].angle, 0.);
            run(&mut a, "turn-drop", all, &mut |a| a.doc.as_mut().unwrap().finish());
            // Selecting, taking one line, letting go; the size slider.
            let d = a.doc.as_mut().unwrap();
            d.set(Tool::Pen);
            for y in [300, 340] {
                d.start((400, y));
                d.motion((800, y));
                d.finish();
            }
            assert_eq!(d.layers.last().unwrap().strokes.len(), 2);
            let on = |a: &mut App, f: &dyn Fn(&mut Doc)| f(a.doc.as_mut().unwrap());
            run(&mut a, "pick", all, &mut |a| on(a, &|d| { d.pick((600, 300)); d.finish() }));
            run(&mut a, "pick-line", all, &mut |a| on(a, &|d| { d.isolate((600, 340)); d.finish() }));
            run(&mut a, "size", all, &mut |a| on(a, &|d| { d.sizing = Some(false); d.size_to(60) }));
            run(&mut a, "size-end", all, &mut |a| on(a, &|d| d.size_end()));
            run(&mut a, "let-go", all, &mut |a| on(a, &|d| d.deselect()));
            run(&mut a, "tool", R(0, 0, 420, 130), &mut |a| {
                a.doc.as_mut().unwrap().set(Tool::Text)
            });
            run(&mut a, "ink", R(0, 560, 420, 70), &mut |a| a.doc.as_mut().unwrap().ink = SWATCHES[3]);
            let area = R(200, 60, 480, 560);
            run(&mut a, "fonts", area, &mut |a| a.open_picker());
            run(&mut a, "fonts-pick", area, &mut |a| {
                let p = a.picker.as_ref().unwrap();
                let at = p.position("Segoe UI").unwrap();
                let id = FONT_ITEM + p.view[at - 2];
                a.action(id);
            });
            run(&mut a, "fonts-wheel", area, &mut |a| a.picker_wheel(false));
            run(&mut a, "fonts-close", area, &mut |a| a.close_picker());
            let corner = R(690, 330, 360, 230);
            let news = |topic, title: &str, detail: &str| News {
                topic,
                title: title.into(),
                detail: detail.into(),
            };
            run(&mut a, "toast", corner, &mut |a| a.toast(news(Topic::Rec, "Gravação iniciada", "")));
            run(&mut a, "toast-second", corner, &mut |a| {
                a.toast(news(Topic::Clip, "Clipe salvo", "Clip-2026-12-27_10-00-00.mp4"))
            });
            // The same topic replaces its message; a third one sends the oldest away.
            a.toast(news(Topic::Clip, "Clipe salvo", "outro.mp4"));
            assert_eq!(a.toasts.len(), 2);
            run(&mut a, "toast-third", corner, &mut |a| {
                a.toast(news(Topic::Replay, "Replay ligado", "Duração do clipe: 30 s"))
            });
            assert_eq!(a.toasts.len(), 2);
            assert!(a.toasts.iter().all(|t| t.news.topic != Topic::Rec));
            run(&mut a, "toast-leave", corner, &mut |a| {
                a.toasts.iter_mut().for_each(|t| t.until = std::time::Instant::now());
                a.expire();
            });
            assert!(a.toasts.is_empty());
        }
        gp::GdiplusShutdown(token);
    }
}

/// Real message loop, window almost outside the screen: clicks a help button and
/// checks that the animation follows the screen refresh, then goes idle.
#[test]
#[ignore = "opens a window at the edge of the desktop"]
fn frame_pace() {
    unsafe {
        let token = graphics();
        let instance = GetModuleHandleW(null());
        let class = wide("SuitePrint.Test.Pace");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            null(),
            WS_POPUP,
            GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN) - 2,
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            ui::W,
            ui::H,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!hwnd.is_null());
        let mut app = App::new(null_mut());
        if app.hot != 0 {
            UnregisterHotKey(null_mut(), app.hot);
        }
        app.hwnd = hwnd;
        app.stage = ui::Stage::new(Motion::new(false));
        app.measure();
        APP.with(|a| *a.borrow_mut() = Some(app));
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        UpdateWindow(hwnd);
        let target = HELP_BASE;
        let r = APP.with(|a| {
            let a = a.borrow();
            let hits = &a.as_ref().unwrap().hits;
            hits.iter().find(|h| h.0 == target).unwrap().1
        });
        let at = ((r.1 + r.3 / 2) << 16 | (r.0 + r.2 / 2)) as isize;
        let window = hwnd as usize;
        let script = std::thread::spawn(move || {
            let hwnd = window as HWND;
            let pause = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
            for msg in [WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP] {
                PostMessageW(hwnd, msg, 0, at);
                pause(80);
            }
            pause(1500);
            PostMessageW(hwnd, WM_APP + 99, 0, 0);
            PostMessageW(hwnd, WM_QUIT, 0, 0);
        });
        message_loop(hwnd);
        script.join().unwrap();
        let app = APP.with(|a| a.borrow_mut().take()).unwrap();
        assert!(app.dialog.is_some(), "the click did not run on release");
        assert!(!app.stage.motion.busy());
        let frames = FRAMES.with(|f| f.borrow().clone());
        let mut gaps: Vec<f64> = frames
            .windows(2)
            .map(|w| (w[1] - w[0]).as_secs_f64() * 1000.)
            .collect();
        gaps.sort_by(f64::total_cmp);
        println!(
            "{} frames, median {:.1} ms, p90 {:.1} ms, max {:.1} ms",
            frames.len(),
            gaps[gaps.len() / 2],
            gaps[gaps.len() * 9 / 10],
            gaps[gaps.len() - 1]
        );
        // About 400 ms of motion in 1.7 s: more would mean it never rests.
        assert!(frames.len() >= 12 && (*frames.last().unwrap() - frames[0]).as_millis() < 900);
        drop(app);
        DestroyWindow(hwnd);
        gp::GdiplusShutdown(token);
    }
}
/// Draws the pictures of the README with an example scene. Uses no screen, sound or GPU,
/// only the three video shortcuts for a moment.
#[test]
#[ignore]
fn readme_images() {
    unsafe {
        let token = graphics();
        {
            let mut a = App::new(null_mut());
            if a.hot != 0 {
                UnregisterHotKey(null_mut(), a.hot);
            }
            // Factory settings, so that nothing personal shows up.
            let cfg = &mut a.studio.cfg;
            (cfg.seconds, cfg.fps, cfg.rate, cfg.game, cfg.res, cfg.vbr) = record::Config::parse_prefs("");
            a.studio.hot.values = std::array::from_fn(bindings::Binding::default_for);
            a.studio.hot.register(null_mut());
            assert!((0..3).all(|i| a.studio.hot.active(i)), "close Suite Print first");
            (a.studio.lang, a.cfg.lang, a.cfg.quick) = (1, 1, false);
            (a.key, a.mods, a.error) = (83, 6, false);
            a.status = "Atalho ativo: Ctrl + Shift + S".into();
            a.studio.mic.device = Some(("x".into(), "Microfone USB".into()));
            let icon = LoadImageW(
                null_mut(),
                wide("assets/SuitePrint.ico").as_ptr(),
                IMAGE_ICON,
                44,
                44,
                LR_LOADFROMFILE,
            );
            assert!(!icon.is_null());
            a.size = (ui::W, ui::H);
            let panel = Surface::new(ui::W, ui::H).unwrap();
            (a.studio.rec, a.studio.replay, a.studio.buffered) = (true, true, 30);
            a.studio.start = std::time::Instant::now() - std::time::Duration::from_secs(754);
            a.studio.mic.on = true;
            a.studio.mic.pretend(0.7, false);
            gpu::pretend(Some(gpu::Kind::Nvenc));
            ui::paint(&mut a, panel.dc);
            // The icon resource only exists in the final executable.
            fill(panel.dc, R(20, 20, 44, 44), 0);
            DrawIconEx(panel.dc, 20, 20, icon, 44, 44, 0, null_mut(), DI_NORMAL);
            assert!(panel.save(Path::new("docs/images/gravando.png")));
            DestroyIcon(icon);
            a.studio.hot.release(null_mut());

            let mut d = Doc::new(Surface::new(960, 500).unwrap()).unwrap();
            d.insert_image_centered(Rc::new(Image::open(Path::new("tests/fixtures/scene.png")).unwrap()));
            Rc::make_mut(&mut d.layers[0]).bounds = R(0, 0, 960, 500);
            d.selected = None;
            for (tool, ink, width, from, to) in [
                (Tool::Box, 0xffc21a, 5, (560, 190), (722, 334)),
                (Tool::Arrow, 0xff2d46, 9, (470, 96), (556, 184)),
            ] {
                d.set(tool);
                (d.ink, d.width, d.style) = (ink, width, 0);
                let mut mark = d.mark(from);
                mark.points = vec![from, to];
                d.layers.push(Rc::new(mark));
            }
            d.set(Tool::Text);
            d.ink = 0xffffff;
            d.font.lfHeight = -40;
            d.font.lfWeight = 700;
            let mut note = d.mark((190, 40));
            note.caption = "Pôr do sol aqui".into();
            d.layers.push(Rc::new(note));
            d.render();
            d.selected = Some(d.layers.len() - 1);
            a.doc = Some(d);
            a.mode = Mode::Editor;
            a.size = (1140, 720);
            a.mouse = (-1, -1);
            let editor = Surface::new(1140, 720).unwrap();
            ui::paint(&mut a, editor.dc);
            assert!(editor.save(Path::new("docs/images/editor.png")));
        }
        gp::GdiplusShutdown(token);
    }
}
