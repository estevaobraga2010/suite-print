use super::*;
pub const TRAY: u32 = WM_APP + 1;
pub const WAKE: u32 = WM_APP + 2;
pub fn keys() -> Vec<u32> {
    (65..=90).chain(112..=135).chain([44]).collect()
}
/// Any key that Windows accepts in a global shortcut, but for the ones that
/// change the meaning of others, Esc and Enter, which the sheet needs.
pub fn key_ok(k: u32) -> bool {
    matches!(k, 8 | 9 | 12 | 19 | 32..=40 | 44..=46 | 48..=57 | 65..=90 | 93 | 96..=107 | 109..=135
        | 145 | 173..=179 | 186..=194 | 219..=223 | 226)
}
/// Every key of the list in the shortcut sheet: the usual ones first.
pub fn all_keys() -> Vec<u32> {
    let usual: Vec<u32> = keys().into_iter().chain(48..=57).chain(96..=105).collect();
    let rest: Vec<u32> = (1..255).filter(|k| key_ok(*k) && !usual.contains(k)).collect();
    usual.into_iter().chain(rest).collect()
}
/// Alone, or only with Shift, it is a key people type or play with, and Windows
/// hands it to nobody else while it is a shortcut.
pub fn takes_typing(mods: u32, k: u32) -> bool {
    mods & 3 == 0 && !matches!(k, 19 | 44 | 93 | 112..=135 | 145 | 173..=179)
}
pub fn key_name(k: u32) -> String {
    let fixed = match k {
        8 => "Backspace",
        9 => "Tab",
        12 => "Clear",
        19 => "Pause",
        33 => "PgUp",
        34 => "PgDn",
        35 => "End",
        36 => "Home",
        37 => "←",
        38 => "↑",
        39 => "→",
        40 => "↓",
        44 => "PrtSc",
        45 => "Insert",
        46 => "Delete",
        93 => "Menu",
        106 => "Num *",
        107 => "Num +",
        109 => "Num -",
        110 => "Num .",
        111 => "Num /",
        145 => "Scroll Lock",
        173 => "Mute",
        174 => "Vol -",
        175 => "Vol +",
        176 => "Next",
        177 => "Previous",
        178 => "Stop",
        179 => "Play",
        _ => "",
    };
    match k {
        _ if !fixed.is_empty() => fixed.into(),
        96..=105 => format!("Num {}", k - 96),
        112..=135 => format!("F{}", k - 111),
        48..=57 | 65..=90 => char::from(k as u8).to_string(),
        _ => unsafe { local_name(k) },
    }
}
/// What the keyboard in use has on that key: "Ç", ";", "Espaço".
unsafe fn local_name(k: u32) -> String {
    // The top bit marks an accent that waits for a letter.
    let typed = char::from_u32(MapVirtualKeyW(k, MAPVK_VK_TO_CHAR) & 0x7fff_ffff);
    if let Some(c) = typed.filter(|c| !c.is_control() && !c.is_whitespace()) {
        return c.to_uppercase().collect();
    }
    let mut buf = [0u16; 40];
    GetKeyNameTextW((MapVirtualKeyW(k, MAPVK_VK_TO_VSC) << 16) as i32, buf.as_mut_ptr(), 40);
    let name = from_buf(&buf).to_lowercase();
    let mut letters = name.chars();
    match letters.next() {
        Some(c) => c.to_uppercase().chain(letters).collect(),
        None => format!("#{k}"),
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
    /// In games, save the whole screen at once. The window shows the opposite:
    /// "select an area inside games".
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
            .filter(|(m, k)| *m <= 7 && key_ok(*k))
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
/// Text of the clipboard, or nothing.
pub unsafe fn pasted(hwnd: HWND) -> String {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    const UNICODE_TEXT: u32 = 13;
    let mut text = String::new();
    if OpenClipboard(hwnd) != 0 {
        let data = GetClipboardData(UNICODE_TEXT);
        let from = if data.is_null() { null() } else { GlobalLock(data).cast::<u16>().cast_const() };
        if !from.is_null() {
            let most = GlobalSize(data) / 2;
            text = from_buf(std::slice::from_raw_parts(from, most.min(2000)));
            GlobalUnlock(data);
        }
        CloseClipboard();
    }
    text
}
pub unsafe fn known_folder(id: u32) -> Option<PathBuf> {
    let mut buf = [0u16; 260];
    let ok = SHGetFolderPathW(null_mut(), id as _, null_mut(), 0, buf.as_mut_ptr()) == 0;
    ok.then(|| PathBuf::from(from_buf(&buf)))
}
pub unsafe fn tray(hwnd: HWND, op: u32) {
    set_tray(hwnd, op, "Suite Print", false, false)
}
pub unsafe fn video_tray(hwnd: HWND, tip: &str, rec: bool, replay: bool) {
    set_tray(hwnd, NIM_MODIFY, tip, rec, replay)
}
/// Only the icon and its tip: messages belong to the window (see `toast.rs`).
unsafe fn set_tray(hwnd: HWND, op: u32, tip: &str, rec: bool, replay: bool) {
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
                    if rec { 0xff2d46 } else { 0x00e676 },
                    0x000000,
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
    Shell_NotifyIconW(op, &icon);
    if !active.is_null() {
        DestroyIcon(active);
    }
}
pub unsafe fn app_icon() -> HICON {
    // Tests have no resources: the pictures use the icon file itself.
    #[cfg(test)]
    {
        let file = wide(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/SuitePrint.ico"));
        let i = LoadImageW(null_mut(), file.as_ptr(), IMAGE_ICON, 48, 48, LR_LOADFROMFILE | LR_SHARED);
        if !i.is_null() {
            return i;
        }
    }
    let i = LoadIconW(GetModuleHandleW(null()), 1usize as _);
    if i.is_null() {
        LoadIconW(null_mut(), IDI_APPLICATION)
    } else {
        i
    }
}
