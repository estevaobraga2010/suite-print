use super::*;
pub const TRAY: u32 = WM_APP + 1;
pub const WAKE: u32 = WM_APP + 2;
pub fn keys() -> Vec<u32> {
    (65..=90).chain(112..=135).chain([44]).collect()
}
pub fn key_name(k: u32) -> String {
    match k {
        44 => "PrtSc".into(),
        96..=105 => format!("Num {}", k - 96),
        112..=135 => format!("F{}", k - 111),
        _ => char::from_u32(k).unwrap_or('?').to_string(),
    }
}
pub fn combo(m: u32, k: u32) -> String {
    let mut name = String::new();
    for (flag, s) in [(2, "Ctrl"), (1, "Alt"), (4, "Shift")] {
        if m & flag != 0 {
            name.push_str(s);
            name.push_str(" + ")
        }
    }
    name + &key_name(k)
}
pub struct Prefs {
    pub dir: PathBuf,
    pub shots: PathBuf,
    pub lang: usize,
    pub mods: u32,
    pub key: u32,
    pub quick: bool,
    pub delay: u32,
}
impl Prefs {
    pub fn load() -> Self {
        let exe = std::env::current_exe().unwrap();
        let here = exe.parent().unwrap();
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default());
        let dir = local.join("Estevão Braga\\Suite Print\\1.0.0.0");
        let language = fs::read_to_string(here.join("SuitePrint.language")).ok();
        let lang = ["en", "pt-BR", "ru", "zh-CN", "ja"]
            .iter()
            .position(|s| {
                Some(*s)
                    == language
                        .as_deref()
                        .map(|s| s.trim_start_matches('\u{feff}').trim())
            })
            .unwrap_or(1);
        let shots = if language.is_some() {
            let mut buf = [0u16; 260];
            if unsafe {
                SHGetFolderPathW(
                    null_mut(),
                    CSIDL_MYPICTURES as _,
                    null_mut(),
                    0,
                    buf.as_mut_ptr(),
                )
            } == 0
            {
                PathBuf::from(from_buf(&buf)).join("Suite Print")
            } else {
                here.join("Capturas")
            }
        } else {
            here.join("Capturas")
        };
        let (mods, key) = fs::read_to_string(dir.join("atalho.txt"))
            .ok()
            .and_then(|s| {
                let (m, k) = s.trim().split_once(',')?;
                Some((m.parse().ok()?, k.parse().ok()?))
            })
            .filter(|(m, k)| *m <= 7 && keys().contains(k))
            .unwrap_or((6, 83));
        let quick = dir.join("quick-save.txt").exists();
        let delay = fs::read_to_string(dir.join("delay.txt"))
            .ok()
            .and_then(|s| s.parse().ok())
            .filter(|n| [0, 3, 5, 10].contains(n))
            .unwrap_or(0);
        Self {
            dir,
            shots,
            lang,
            mods,
            key,
            quick,
            delay,
        }
    }
    pub fn write(&self, name: &str, val: &str) -> std::io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let file = self.dir.join(name);
        if val.is_empty() {
            if file.exists() {
                fs::remove_file(file)?
            }
            Ok(())
        } else {
            fs::write(file, val)
        }
    }
    pub fn s(&self, n: usize) -> &'static str {
        if n < 49 {
            strings::WORDS[n][self.lang]
        } else {
            strings::EXTRA[n - 49][self.lang]
        }
    }
    pub unsafe fn name(&self) -> String {
        let mut t = zeroed();
        GetLocalTime(&mut t);
        format!(
            "{}{:04}-{:02}-{:02}_{:02}-{:02}-{:02}-{:03}.png",
            self.s(43),
            t.wYear,
            t.wMonth,
            t.wDay,
            t.wHour,
            t.wMinute,
            t.wSecond,
            t.wMilliseconds
        )
    }
}
pub fn from_buf(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|&x| x == 0).unwrap_or(buf.len())])
}
pub unsafe fn file(hwnd: HWND, c: &Prefs, save: bool) -> Option<PathBuf> {
    let mut buf = [0u16; 32768];
    let mut of: OPENFILENAMEW = zeroed();
    let filter = wide(&(c.s(if save { 42 } else { 34 }).replace('|', "\0") + "\0"));
    let ext = wide("png");
    let dir = wide(&c.shots.to_string_lossy());
    of.lStructSize = size_of::<OPENFILENAMEW>() as _;
    of.hwndOwner = hwnd;
    of.lpstrFilter = filter.as_ptr();
    of.nFilterIndex = 1;
    of.lpstrFile = buf.as_mut_ptr();
    of.nMaxFile = buf.len() as _;
    of.Flags = OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | OFN_EXPLORER;
    let ok = if save {
        let _ = fs::create_dir_all(&c.shots);
        let suggested = wide(&c.name());
        buf[..suggested.len()].copy_from_slice(&suggested);
        of.lpstrInitialDir = dir.as_ptr();
        of.lpstrDefExt = ext.as_ptr();
        of.Flags |= OFN_OVERWRITEPROMPT;
        GetSaveFileNameW(&mut of)
    } else {
        of.Flags |= OFN_FILEMUSTEXIST;
        GetOpenFileNameW(&mut of)
    };
    (ok != 0).then(|| PathBuf::from(from_buf(&buf)))
}
pub unsafe fn color(hwnd: HWND, ink: u32) -> Option<u32> {
    let mut custom = [0u32; 16];
    let mut cc: CHOOSECOLORW = zeroed();
    cc.lStructSize = size_of::<CHOOSECOLORW>() as _;
    cc.hwndOwner = hwnd;
    cc.lpCustColors = custom.as_mut_ptr();
    cc.rgbResult = bgr(ink);
    cc.Flags = CC_RGBINIT | CC_FULLOPEN;
    (ChooseColorW(&mut cc) != 0).then(|| bgr(cc.rgbResult))
}
pub unsafe fn font(hwnd: HWND, current: LOGFONTW) -> Option<LOGFONTW> {
    let mut f = current;
    let mut cf: CHOOSEFONTW = zeroed();
    cf.lStructSize = size_of::<CHOOSEFONTW>() as _;
    cf.hwndOwner = hwnd;
    cf.lpLogFont = &mut f;
    cf.Flags =
        CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT | CF_LIMITSIZE | CF_FORCEFONTEXIST | CF_EFFECTS;
    cf.nSizeMin = 6;
    cf.nSizeMax = 300;
    (ChooseFontW(&mut cf) != 0).then_some(f)
}
pub unsafe fn tray(hwnd: HWND, op: u32, msg: &str) {
    set_tray(hwnd, op, msg, "Suite Print", false, false)
}
pub unsafe fn video_tray(hwnd: HWND, msg: &str, tip: &str, rec: bool, replay: bool) {
    set_tray(hwnd, NIM_MODIFY, msg, tip, rec, replay)
}
unsafe fn set_tray(hwnd: HWND, op: u32, msg: &str, tip: &str, rec: bool, replay: bool) {
    let mut icon: NOTIFYICONDATAW = zeroed();
    icon.cbSize = size_of::<NOTIFYICONDATAW>() as _;
    icon.hWnd = hwnd;
    icon.uID = 1;
    icon.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    icon.uCallbackMessage = TRAY;
    icon.hIcon = app_icon();
    let text = wide(tip);
    let n = text.len().min(127);
    icon.szTip[..n].copy_from_slice(&text[..n]);
    let mut active = null_mut();
    if rec || replay {
        let mut info: ICONINFO = zeroed();
        if GetIconInfo(icon.hIcon, &mut info) != 0 {
            if !info.hbmColor.is_null() {
                let mem = CreateCompatibleDC(null_mut());
                let old = SelectObject(mem, info.hbmColor);
                let mut b: BITMAP = zeroed();
                GetObjectW(
                    info.hbmColor,
                    size_of::<BITMAP>() as i32,
                    (&mut b as *mut BITMAP).cast(),
                );
                let w = b.bmWidth;
                round(
                    mem,
                    R(w / 2, 0, w / 2, w / 2),
                    w / 2,
                    if rec { 0xff4b50 } else { 0x66ffbb },
                    0x122128,
                );
                SelectObject(mem, old);
                DeleteDC(mem);
                active = CreateIconIndirect(&info);
                DeleteObject(info.hbmColor);
                if !active.is_null() {
                    icon.hIcon = active;
                }
            }
            DeleteObject(info.hbmMask);
        }
    }
    if !msg.is_empty() {
        icon.uFlags |= NIF_INFO;
        let text = wide(msg);
        let n = text.len().min(255);
        icon.szInfo[..n].copy_from_slice(&text[..n]);
        icon.szInfoTitle[..12].copy_from_slice(&wide("Suite Print"));
    }
    Shell_NotifyIconW(op, &icon);
    if !active.is_null() {
        DestroyIcon(active);
    }
}
pub unsafe fn app_icon() -> HICON {
    let i = LoadIconW(GetModuleHandleW(null()), 1usize as _);
    if i.is_null() {
        LoadIconW(null_mut(), IDI_APPLICATION)
    } else {
        i
    }
}
pub unsafe fn menu(hwnd: HWND, p: P, items: &[(usize, String)], active: usize) -> usize {
    let m = CreatePopupMenu();
    for (i, (id, s)) in items.iter().enumerate() {
        AppendMenuW(
            m,
            MF_STRING
                | if *id == active { MF_CHECKED } else { 0 }
                | if i > 0 && i % 13 == 0 {
                    MF_MENUBARBREAK
                } else {
                    0
                },
            *id,
            wide(s).as_ptr(),
        );
    }
    SetForegroundWindow(hwnd);
    let id = TrackPopupMenu(
        m,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        p.0,
        p.1,
        0,
        hwnd,
        null(),
    ) as usize;
    DestroyMenu(m);
    PostMessageW(hwnd, WM_NULL, 0, 0);
    id
}
