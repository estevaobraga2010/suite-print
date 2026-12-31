use super::*;

pub const EDIT_KEY: usize = 140;
pub const EDIT_LAST: usize = EDIT_KEY + 3;
/// The shortcut buttons of the tabs: the four of video, then capture.
pub const ROW_KEY: usize = 160;
pub const ROW_LAST: usize = ROW_KEY + CAPTURE;
/// Index of the pause among the shortcuts of video.
pub const HOLD_KEY: usize = 3;
/// Index of the capture shortcut in the editor, after the four of video.
pub const CAPTURE: usize = 4;
/// What each shortcut of video does. Their hotkey ids are these, or `+ 200` after
/// a rebind.
const ACTIONS: [usize; 4] = [REC, REPLAY, CLIP, PAUSE];
pub const KEY_CTRL: usize = 150;
pub const KEY_ALT: usize = 151;
pub const KEY_SHIFT: usize = 152;
pub const KEY_MENU: usize = 153;
pub const KEY_DEFAULT: usize = 154;
pub const KEY_CANCEL: usize = 155;
pub const KEY_SAVE: usize = 156;
/// Listens for the shortcut again.
pub const KEY_RECORD: usize = 157;
const FILES: [&str; 4] = [
    "atalho-gravacao.txt",
    "atalho-replay.txt",
    "atalho-clipe.txt",
    "atalho-pausa.txt",
];

pub fn names(index: usize, lang: usize) -> &'static str {
    const STRINGS: &[[&str; 5]] = &[
        ["Recording", "Gravação", "Запись", "录制", "録画"],
        ["Replay", "Replay", "Повтор", "回放", "リプレイ"],
        ["Clip", "Clipe", "Клип", "片段", "クリップ"],
        [
            "Press the shortcut you want",
            "Pressione o comando que você quer",
            "Нажмите нужное сочетание",
            "请按下想要的快捷键",
            "使いたいキーを押してください",
        ],
        ["Default", "Padrão", "По умолчанию", "默认", "既定値"],
        [
            "This key cannot be used.",
            "Esta tecla não pode ser usada.",
            "Эту клавишу нельзя использовать.",
            "此按键无法使用。",
            "このキーは使用できません。",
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
            "On its own, this key stops working in other programs while Suite Print is open.",
            "Sozinha, esta tecla para de funcionar nos outros programas enquanto o Suite Print estiver aberto.",
            "Без Ctrl или Alt эта клавиша перестанет работать в других программах, пока открыт Suite Print.",
            "单独使用时，只要 Suite Print 开着，此按键在其他程序中将失效。",
            "単独で使うと、Suite Print の起動中は他のアプリでこのキーが効かなくなります。",
        ],
        ["Record again", "Gravar de novo", "Записать заново", "重新录制", "もう一度記録"],
        ["Now: ", "Atual: ", "Сейчас: ", "当前：", "現在："],
        [
            "Any key works, alone or with Ctrl, Alt and Shift.",
            "Vale qualquer tecla, sozinha ou com Ctrl, Alt e Shift.",
            "Подойдёт любая клавиша, одна или с Ctrl, Alt и Shift.",
            "任意按键均可，可单独使用或配合 Ctrl、Alt、Shift。",
            "どのキーでも使えます。Ctrl、Alt、Shift との組み合わせも可能です。",
        ],
        ["Or choose here", "Ou escolha por aqui", "Или выберите здесь", "或在此选择", "またはここで選択"],
        ["Pause", "Pausa", "Пауза", "暂停", "一時停止"],
    ];
    STRINGS[index][lang]
}
/// Name of a shortcut of video.
pub fn key_title(index: usize, lang: usize) -> &'static str {
    names(if index == HOLD_KEY { 13 } else { index }, lang)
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
            // F8 to F10 came first; the pause took the one beside them.
            key: if index == HOLD_KEY { VK_F7 as u32 } else { VK_F8 as u32 + index as u32 },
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
        self.mods <= 7 && key_ok(self.key)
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
    /// Nothing was pressed yet: the sheet asks for it.
    pub waiting: bool,
    /// Ctrl, Alt and Shift held down right now.
    pub held: u32,
}
impl Draft {
    fn new(index: usize, binding: Binding) -> Self {
        Self { index, binding, error: String::new(), waiting: true, held: 0 }
    }
}
pub struct VideoKeys {
    pub values: [Binding; 4],
    ids: [usize; 4],
    pub draft: Option<Draft>,
}
impl VideoKeys {
    pub fn load(dir: &Path) -> Self {
        Self {
            values: std::array::from_fn(|i| Binding::from_file(dir, i)),
            ids: [0; 4],
            draft: None,
        }
    }
    pub unsafe fn register(&mut self, h: HWND) {
        for (i, b) in self.values.iter().enumerate() {
            let id = ACTIONS[i];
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
            .map(|i| ACTIONS[i])
    }
    /// As registered, even with the app open.
    #[cfg(test)]
    pub fn pretend(&mut self) {
        self.ids = ACTIONS;
    }
    #[cfg(test)]
    pub fn id(&self, i: usize) -> usize {
        self.ids[i]
    }
    pub fn begin(&mut self, index: usize) {
        self.draft = Some(Draft::new(index, self.values[index]));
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
                .map(|(i, _)| key_title(i, lang))
        };
        if let Some(other) = other {
            return Err(format!("{} • {other}", names(6, lang)));
        }
        let old = self.ids[index];
        let keep = old != 0 && self.values[index] == b;
        let next = if old == ACTIONS[index] {
            ACTIONS[index] + 200
        } else {
            ACTIONS[index]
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
unsafe fn mods_down() -> u32 {
    let down = |key: u16| (GetKeyState(key as i32) < 0) as u32;
    down(VK_MENU) | down(VK_CONTROL) << 1 | down(VK_SHIFT) << 2
}
/// Factory shortcut of the capture, as `Prefs::load` has it.
const CAPTURE_KEY: Binding = Binding { mods: 6, key: 83 };
impl App {
    pub fn begin_key(&mut self, index: usize) {
        if index == CAPTURE {
            let binding = Binding { mods: self.cfg.mods, key: self.cfg.key };
            self.studio.hot.draft = Some(Draft::new(index, binding));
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
        // Choosing by hand answers the question too.
        d.waiting = match id {
            KEY_RECORD => true,
            KEY_CTRL | KEY_ALT | KEY_SHIFT | KEY_DEFAULT => false,
            _ => d.waiting,
        };
        match id {
            KEY_CTRL => d.binding.mods ^= MOD_CONTROL,
            KEY_ALT => d.binding.mods ^= MOD_ALT,
            KEY_SHIFT => d.binding.mods ^= MOD_SHIFT,
            KEY_MENU => {
                let items: Vec<_> = all_keys().into_iter().map(|k| (k as usize, key_name(k))).collect();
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
                            key_title(index, self.cfg.lang),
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
        if !matches!(id, KEY_CANCEL | KEY_SAVE | KEY_RECORD) {
            self.stage.motion.kick((Part::Cap, 0), 260.);
        }
        self.redraw();
    }
    /// Ctrl, Alt and Shift show up as they go down, before the last key.
    pub unsafe fn hold_keys(&mut self, mods: u32) {
        let Some(d) = self.studio.hot.draft.as_mut().filter(|d| d.held != mods) else { return };
        d.held = mods;
        if d.waiting {
            self.redraw();
        }
    }
    /// A key went up. Windows tells about PrtSc only then.
    pub unsafe fn key_up(&mut self, w: usize) {
        if w == VK_SNAPSHOT as usize {
            self.capture_key(WM_KEYDOWN, w, 0);
        }
        self.hold_keys(mods_down());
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
                self.hold_keys(mods_down());
                return;
            }
            Binding {
                mods: mods_down(),
                key: w as u32,
            }
        };
        if key_ok(b.key) {
            d.binding = b;
            d.waiting = false;
            d.error.clear();
            self.stage.motion.kick((Part::Cap, 0), 260.);
        } else {
            d.error = names(5, self.cfg.lang).into();
        }
        self.redraw();
    }
}
