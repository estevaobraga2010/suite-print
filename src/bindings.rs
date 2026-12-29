use super::*;

pub const EDIT_KEY: usize = 140;
pub const EDIT_LAST: usize = EDIT_KEY + 2;
/// The shortcut buttons of the tabs: the three of video, then capture.
pub const ROW_KEY: usize = 160;
pub const ROW_LAST: usize = ROW_KEY + CAPTURE;
/// Index of the capture shortcut in the editor, after the three of video.
pub const CAPTURE: usize = 3;
pub const KEY_CTRL: usize = 150;
pub const KEY_ALT: usize = 151;
pub const KEY_SHIFT: usize = 152;
pub const KEY_MENU: usize = 153;
pub const KEY_DEFAULT: usize = 154;
pub const KEY_CANCEL: usize = 155;
pub const KEY_SAVE: usize = 156;
const FILES: [&str; 3] = [
    "atalho-gravacao.txt",
    "atalho-replay.txt",
    "atalho-clipe.txt",
];

pub fn names(index: usize, lang: usize) -> &'static str {
    const STRINGS: &[[&str; 5]] = &[
        ["Recording", "Gravação", "Запись", "录制", "録画"],
        ["Replay", "Replay", "Повтор", "回放", "リプレイ"],
        ["Clip", "Clipe", "Клип", "片段", "クリップ"],
        [
            "Press a shortcut or use the controls below.",
            "Pressione a combinação ou escolha as teclas abaixo.",
            "Нажмите сочетание или выберите клавиши ниже.",
            "请按快捷键或在下方选择。",
            "キーを押すか、下のボタンで選択してください。",
        ],
        ["Default", "Padrão", "По умолчанию", "默认", "既定値"],
        [
            "Use Ctrl, Alt or Shift with letters and numbers.",
            "Combine letras e números com Ctrl, Alt ou Shift.",
            "Добавьте Ctrl, Alt или Shift к букве или цифре.",
            "字母和数字需要 Ctrl、Alt 或 Shift。",
            "英数字には Ctrl、Alt、Shift のいずれかが必要です。",
        ],
        [
            "Shortcut in use",
            "Atalho em uso",
            "Сочетание занято",
            "快捷键已使用",
            "使用中",
        ],
        [
            "Could not save the shortcut.",
            "Não foi possível salvar o atalho.",
            "Не удалось сохранить сочетание.",
            "无法保存快捷键。",
            "ショートカットを保存できません。",
        ],
        [
            "Use A–Z, 0–9, Num 0–9, F1–F24 or PrtSc.",
            "Use A–Z, 0–9, Num 0–9, F1–F24 ou PrtSc.",
            "Выберите A–Z, 0–9, Num 0–9, F1–F24 или PrtSc.",
            "使用 A–Z、0–9、Num 0–9、F1–F24 或 PrtSc。",
            "A–Z、0–9、Num 0–9、F1–F24、PrtSc を選択してください。",
        ],
    ];
    STRINGS[index][lang]
}
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct Binding {
    pub mods: u32,
    pub key: u32,
}
impl Binding {
    pub fn default_for(index: usize) -> Self {
        Self {
            mods: MOD_CONTROL | MOD_SHIFT,
            key: VK_F8 as u32 + index as u32,
        }
    }
    fn from_file(dir: &Path, index: usize) -> Self {
        fs::read_to_string(dir.join(FILES[index]))
            .ok()
            .and_then(|data| {
                let (m, k) = data.trim().split_once(',')?;
                let item = Self {
                    mods: m.parse().ok()?,
                    key: k.parse().ok()?,
                };
                item.valid().then_some(item)
            })
            .unwrap_or_else(|| Self::default_for(index))
    }
    fn valid(self) -> bool {
        self.mods <= 7
            && (matches!(self.key, 44 | 112..=135)
                || self.mods != 0 && matches!(self.key,48..=57|65..=90|96..=105))
    }
    pub fn text(self) -> String {
        combo(self.mods, self.key)
    }
    fn store(self, dir: &Path, index: usize) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let path = dir.join(FILES[index]);
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, format!("{},{}", self.mods, self.key))?;
        if let Err(e) = fs::rename(&tmp, &path) {
            let _ = fs::remove_file(tmp);
            return Err(e);
        }
        Ok(())
    }
}

pub struct Draft {
    pub index: usize,
    pub binding: Binding,
    pub error: String,
}
pub struct VideoKeys {
    pub values: [Binding; 3],
    ids: [usize; 3],
    pub draft: Option<Draft>,
}
impl VideoKeys {
    pub fn load(dir: &Path) -> Self {
        Self {
            values: std::array::from_fn(|i| Binding::from_file(dir, i)),
            ids: [0; 3],
            draft: None,
        }
    }
    pub unsafe fn register(&mut self, h: HWND) {
        for (i, b) in self.values.iter().enumerate() {
            let id = REC + i;
            if RegisterHotKey(h, id as i32, b.mods | MOD_NOREPEAT, b.key) != 0 {
                self.ids[i] = id;
            }
        }
    }
    pub unsafe fn release(&mut self, h: HWND) {
        for id in &mut self.ids {
            if *id != 0 {
                UnregisterHotKey(h, *id as i32);
                *id = 0;
            }
        }
    }
    pub fn active(&self, i: usize) -> bool {
        self.ids[i] != 0
    }
    pub fn action(&self, id: usize) -> Option<usize> {
        self.ids
            .iter()
            .position(|v| id != 0 && *v == id)
            .map(|i| REC + i)
    }
    #[cfg(test)]
    pub fn id(&self, i: usize) -> usize {
        self.ids[i]
    }
    pub fn begin(&mut self, index: usize) {
        self.draft = Some(Draft {
            index,
            binding: self.values[index],
            error: String::new(),
        });
    }
    // Keep the old hotkey alive until Windows accepts the new one and the
    // settings file is committed. Stale messages won't fire the new action.
    unsafe fn save(
        &mut self,
        h: HWND,
        cfg: &Prefs,
        index: usize,
        b: Binding,
    ) -> Result<(), String> {
        let lang = cfg.lang;
        if !b.valid() {
            return Err(names(5, lang).into());
        }
        let other = if (cfg.mods, cfg.key) == (b.mods, b.key) {
            Some(cfg.s(1))
        } else {
            self.values
                .iter()
                .enumerate()
                .find(|(i, k)| *i != index && **k == b)
                .map(|(i, _)| names(i, lang))
        };
        if let Some(other) = other {
            return Err(format!("{} • {other}", names(6, lang)));
        }
        let old = self.ids[index];
        let keep = old != 0 && self.values[index] == b;
        let next = if old == REC + index {
            REC + index + 200
        } else {
            REC + index
        };
        if !keep && RegisterHotKey(h, next as i32, b.mods | MOD_NOREPEAT, b.key) == 0 {
            return Err(cfg.s(9).into());
        }
        if b.store(&cfg.dir, index).is_err() {
            if !keep {
                UnregisterHotKey(h, next as i32);
            }
            return Err(names(7, lang).into());
        }
        if !keep {
            if old != 0 {
                UnregisterHotKey(h, old as i32);
            }
            self.ids[index] = next;
            self.values[index] = b;
        }
        Ok(())
    }
}
/// Factory shortcut of the capture, as `Prefs::load` has it.
const CAPTURE_KEY: Binding = Binding { mods: 6, key: 83 };
impl App {
    pub fn begin_key(&mut self, index: usize) {
        if index == CAPTURE {
            let binding = Binding { mods: self.cfg.mods, key: self.cfg.key };
            self.studio.hot.draft = Some(Draft { index, binding, error: String::new() });
        } else {
            self.studio.hot.begin(index);
        }
    }
    /// Same checks and messages as ever, in `apply`; a refusal stays in the sheet.
    unsafe fn save_capture(&mut self, b: Binding) {
        (self.mods, self.key) = (b.mods, b.key);
        self.apply(true);
        // In use but not written to disk: the status says so.
        let active = self.hot != 0 && (self.cfg.mods, self.cfg.key) == (b.mods, b.key);
        if !self.error || active {
            self.studio.hot.draft = None;
            if !self.error {
                self.done(ROW_KEY + CAPTURE);
            }
            return;
        }
        let why = self.status.clone();
        (self.mods, self.key) = (self.cfg.mods, self.cfg.key);
        self.apply(false);
        if let Some(d) = self.studio.hot.draft.as_mut() {
            d.error = why;
        }
        self.stage.motion.kick((Part::Shake, KEY_SAVE), 380.);
    }
    pub unsafe fn edit_key(&mut self, id: usize, _p: P) {
        let Some(d) = self.studio.hot.draft.as_mut() else {
            return;
        };
        d.error.clear();
        match id {
            KEY_CTRL => d.binding.mods ^= MOD_CONTROL,
            KEY_ALT => d.binding.mods ^= MOD_ALT,
            KEY_SHIFT => d.binding.mods ^= MOD_SHIFT,
            KEY_MENU => {
                // Capture takes letters, function keys and PrtSc only.
                let digits = if d.index == CAPTURE { 0..0 } else { 48..58 };
                let pad = if d.index == CAPTURE { 0..0 } else { 96..106 };
                let items: Vec<_> = keys()
                    .into_iter()
                    .chain(digits)
                    .chain(pad)
                    .map(|k| (k as usize, key_name(k)))
                    .collect();
                let active = d.binding.key as usize;
                self.open_popup(KEY_MENU, items, active);
                return;
            }
            KEY_DEFAULT if d.index == CAPTURE => d.binding = CAPTURE_KEY,
            KEY_DEFAULT => d.binding = Binding::default_for(d.index),
            KEY_CANCEL => self.studio.hot.draft = None,
            KEY_SAVE if d.index == CAPTURE => {
                let b = d.binding;
                self.save_capture(b);
            }
            KEY_SAVE => {
                let (index, b) = (d.index, d.binding);
                match self.studio.hot.save(self.hwnd, &self.cfg, index, b) {
                    Ok(()) => {
                        self.studio.hot.draft = None;
                        self.studio.bad = false;
                        self.studio.note = format!(
                            "{}: {}{}",
                            names(index, self.cfg.lang),
                            self.cfg.s(10),
                            b.text()
                        );
                    }
                    Err(e) => {
                        self.studio.hot.draft.as_mut().unwrap().error = e;
                        self.stage.motion.kick((Part::Shake, KEY_SAVE), 380.);
                    }
                }
            }
            _ => {}
        }
        if !matches!(id, KEY_CANCEL | KEY_SAVE) {
            self.stage.motion.kick((Part::Cap, 0), 260.);
        }
        self.redraw();
    }
    pub unsafe fn capture_key(&mut self, msg: u32, w: usize, l: isize) {
        if msg != WM_HOTKEY && w == VK_ESCAPE as usize {
            self.edit_key(KEY_CANCEL, (0, 0));
            return;
        }
        if msg != WM_HOTKEY && w == VK_RETURN as usize {
            self.edit_key(KEY_SAVE, (0, 0));
            return;
        }
        let Some(d) = self.studio.hot.draft.as_mut() else {
            return;
        };
        let b = if msg == WM_HOTKEY {
            Binding {
                mods: (l as u32) & 7,
                key: ((l as u32) >> 16) & 0xffff,
            }
        } else {
            if matches!(w,16..=18|91|92|160..=165) {
                return;
            }
            let down = |key: u16| GetKeyState(key as i32) < 0;
            let mods = down(VK_MENU) as u32
                | (down(VK_CONTROL) as u32) << 1
                | (down(VK_SHIFT) as u32) << 2;
            Binding {
                mods,
                key: w as u32,
            }
        };
        let capture = d.index == CAPTURE;
        if keys().contains(&b.key) || !capture && matches!(b.key, 48..=57 | 96..=105) {
            d.binding = b;
            d.error.clear();
            self.stage.motion.kick((Part::Cap, 0), 260.);
        } else {
            d.error = if capture {
                ui::word(19, self.cfg.lang).into()
            } else {
                names(8, self.cfg.lang).into()
            };
        }
        self.redraw();
    }
}
