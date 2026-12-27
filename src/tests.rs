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
            assert_eq!((image.1, image.2), (640, 480));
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
            for (i, y) in [204, 278, 352].into_iter().enumerate() {
                assert_eq!(a.hit((330, y)), EDIT_KEY + i);
                assert_eq!(a.hit((80, y)), REC + i);
            }
            // Every control that existed before the redesign must stay reachable.
            for id in [
                1, 2, 4, 8, 9, 10, 11, 12, 13, 49, FOLDER, GAME, AUDIO, SIZE, FPS, RATE, LENGTH,
                LESS, MORE, CODEC, RC,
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
            for lang in [1, 0, 2, 3, 4] {
                (a.studio.lang, a.cfg.lang) = (lang, lang);
                ui::paint(&mut a, panel.dc);
                assert!(panel.save(Path::new(&format!("target/qa/live-{lang}.png"))));
            }
            (a.studio.rec, a.studio.replay, a.studio.buffered) = (false, false, 0);
            (a.studio.lang, a.cfg.lang) = (1, 1);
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
            assert_eq!(a.hit((720, 536)), KEY_SAVE);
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
            for tool in [Tool::Pen, Tool::Text] {
                a.doc.as_mut().unwrap().set(tool);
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
                assert!(narrow.save(Path::new("target/qa/editor-narrow.png")));
            }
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
                3 if app.studio.note.contains("Clip-") => {
                    app.event(WM_HOTKEY, ids[1], 0);
                    step += 1;
                }
                4 if app.studio.running.is_none() => break,
                _ => {}
            }
        }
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
        }
        gp::GdiplusShutdown(token);
    }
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
            let run = |a: &mut App, name: &str, area: R, change: &mut dyn FnMut(&mut App)| {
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
            };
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
            a.dialog = None;
            a.mode = Mode::Editor;
            a.size = (1050, 630);
            let image = Surface::new(1920, 1080).unwrap();
            fill(image.dc, R(0, 0, 1920, 1080), 0x284453);
            a.doc = Doc::new(image);
            run(&mut a, "tool", R(0, 0, 420, 130), &mut |a| {
                a.doc.as_mut().unwrap().set(Tool::Text)
            });
            run(&mut a, "ink", R(0, 560, 420, 70), &mut |a| a.doc.as_mut().unwrap().ink = SWATCHES[3]);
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
