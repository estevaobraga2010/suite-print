//! Where to save a capture and which picture to insert: the windows of Windows,
//! which everyone already knows. They run in a thread of their own, so that the
//! clock, the shortcuts and the recording go on while one is open.
use super::*;
use std::sync::Mutex;
use windows_sys::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::UI::Controls::Dialogs::*;

/// Posted when the window of Windows closes.
pub const ANSWER: u32 = WM_APP + 7;
/// The file chosen, nothing if the person gave up, or the error of Windows.
type Choice = Result<Option<PathBuf>, u32>;
static CHOICE: Mutex<Option<(bool, Choice)>> = Mutex::new(None);
#[cfg(test)]
thread_local! {
    /// Tests answer by themselves, unless they ask for the real window.
    pub static REAL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The picture is always a PNG. A name with another ending gets the right one, and
/// Windows did not ask about replacing that: another file is never touched.
fn as_png(path: PathBuf) -> PathBuf {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
        return path;
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut to = path.with_file_name(format!("{name}.png"));
    for i in 2.. {
        if !to.exists() {
            break;
        }
        to = path.with_file_name(format!("{name} ({i}).png"));
    }
    to
}
/// `start` is the suggested file, or the folder to look into.
unsafe fn ask(owner: HWND, save: bool, title: &str, kinds: &str, start: &Path) -> Choice {
    let mut buf = vec![0u16; 32768];
    // The window of Windows refuses a path with the other slash.
    let start = PathBuf::from(start.to_string_lossy().replace('/', "\\"));
    let filter = wide(&(kinds.replace('|', "\0") + "\0"));
    let (title, ending) = (wide(title), wide("png"));
    let folder = wide(&(if save { start.parent().unwrap_or(&start) } else { &start }).to_string_lossy());
    let mut of: OPENFILENAMEW = zeroed();
    of.lStructSize = size_of::<OPENFILENAMEW>() as _;
    of.hwndOwner = owner;
    of.lpstrFilter = filter.as_ptr();
    of.nFilterIndex = 1;
    of.lpstrTitle = title.as_ptr();
    of.lpstrInitialDir = folder.as_ptr();
    of.lpstrFile = buf.as_mut_ptr();
    of.nMaxFile = buf.len() as _;
    of.Flags = OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | OFN_EXPLORER | OFN_HIDEREADONLY;
    let ok = if save {
        // With its folder, or Windows would go to the last one it remembers.
        let name = wide(&start.to_string_lossy());
        if name.len() < buf.len() {
            buf[..name.len()].copy_from_slice(&name);
        }
        of.lpstrDefExt = ending.as_ptr();
        of.Flags |= OFN_OVERWRITEPROMPT;
        GetSaveFileNameW(&mut of)
    } else {
        of.Flags |= OFN_FILEMUSTEXIST;
        GetOpenFileNameW(&mut of)
    };
    if ok != 0 {
        let path = PathBuf::from(from_buf(&buf));
        return Ok(Some(if save { as_png(path) } else { path }));
    }
    match CommDlgExtendedError() {
        0 => Ok(None),
        error => Err(error),
    }
}

impl App {
    /// Asks where to save (`save`) or which picture to insert.
    pub unsafe fn open_files(&mut self, save: bool) {
        if std::mem::replace(&mut self.asking, true) {
            return;
        }
        self.close_popup();
        self.close_picker();
        self.close_palette();
        // Each question starts where the last one of its kind ended.
        let last = self.files_at[save as usize].clone().filter(|p| p.is_dir());
        let mut start = last.unwrap_or_else(|| {
            // It is only made when something is saved to it.
            let _ = fs::create_dir_all(&self.cfg.shots);
            self.cfg.shots.clone()
        });
        if save {
            start.push(self.cfg.name());
        }
        let title = self.cfg.s(if save { 23 } else { 21 });
        let kinds = self.cfg.s(if save { 42 } else { 34 });
        let window = self.hwnd as usize;
        self.redraw();
        #[cfg(test)]
        if !REAL.get() {
            return;
        }
        std::thread::spawn(move || {
            // It moves the whole program to the folder shown, and would hold it there.
            let here = std::env::current_dir();
            CoInitializeEx(null(), COINIT_APARTMENTTHREADED as _);
            let choice = ask(window as HWND, save, title, kinds, &start);
            CoUninitialize();
            if let Ok(here) = here {
                let _ = std::env::set_current_dir(here);
            }
            *CHOICE.lock().unwrap() = Some((save, choice));
            PostMessageW(window as HWND, ANSWER, 0, 0);
        });
    }
    /// The window of Windows closed.
    pub unsafe fn files_answer(&mut self) {
        let Some((save, choice)) = CHOICE.lock().unwrap().take() else { return };
        self.files_chosen(save, choice);
    }
    pub unsafe fn files_chosen(&mut self, save: bool, choice: Choice) {
        self.asking = false;
        match choice {
            Ok(Some(path)) => {
                self.files_at[save as usize] = path.parent().map(Path::to_path_buf);
                if save {
                    self.save_to(&path);
                } else {
                    self.insert_from(&path);
                }
            }
            Ok(None) => self.redraw(),
            Err(e) => {
                let why = format!("{}Windows {e:#06x}", self.cfg.s(if save { 45 } else { 35 }));
                self.warn(&why);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn always_a_png() {
        let dir = std::env::current_dir().unwrap().join(format!("target/qa/png-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("b.jpg.png"), "x").unwrap();
        for (from, to) in [("a.png", "a.png"), ("a.PNG", "a.PNG"), ("a.jpg", "a.jpg.png"), ("v1.2", "v1.2.png"), ("b.jpg", "b.jpg (2).png")] {
            assert_eq!(as_png(dir.join(from)), dir.join(to));
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
