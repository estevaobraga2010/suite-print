use super::*;
use chime::Cue;
use record::{Action, Config, Event, Job};
use std::{cell::RefCell, sync::mpsc::Sender, time::Instant};
pub const REC: usize = 101;
pub const REPLAY: usize = 102;
pub const CLIP: usize = 103;
pub const FOLDER: usize = 104;
pub const GAME: usize = 105;
pub const AUDIO: usize = 106;
pub const SIZE: usize = 107;
pub const FPS: usize = 108;
pub const RATE: usize = 109;
pub const LENGTH: usize = 110;
pub const LESS: usize = 111;
pub const MORE: usize = 112;
pub const PAUSE: usize = 113;
pub const RC: usize = 114;
pub const MIC: usize = 115;
pub const MICS: usize = 116;
/// Answers to "which game?": pick one, take every sound, or not now.
pub const ASK_GAME: usize = 180;
pub const ASK_ALL: usize = 181;
pub const ASK_NO: usize = 182;
/// Refreshes the level of the microphone while it is on screen.
pub const METER: usize = 50;
pub const POLL: usize = 48;
/// Turns the seconds of the recording clock.
pub const CLOCK: usize = 51;
thread_local! {
    /// The running job's input, kept for when a dialog holds the app.
    static LIVE: RefCell<Option<Sender<Action>>> = const { RefCell::new(None) };
}
/// Hotkey ids are the action itself, or `+ 200` after a rebind (`bindings.rs`).
fn action_of(id: usize) -> usize {
    if (REC..REC + 400).contains(&id) {
        REC + (id - REC) % 200
    } else {
        id
    }
}
/// A hotkey that arrives while a dialog holds the app: clips still go to the job.
pub fn busy_hotkey(id: usize) {
    let clip = action_of(id) == CLIP;
    let sent = clip
        && LIVE.with(|c| {
            c.borrow()
                .as_ref()
                .is_some_and(|tx| tx.send(Action::Clip).is_ok())
        });
    if !sent {
        Cue::Fail.play();
    }
}
pub struct Studio {
    pub cfg: Config,
    pub mic: mic::Mic,
    pub running: Option<Job>,
    pub rec: bool,
    pub replay: bool,
    pub ready: bool,
    pub stopping: bool,
    /// Seconds in memory. Never shown: the buffer always rolls, there is nothing
    /// to wait for.
    #[cfg_attr(not(test), allow(dead_code))]
    pub buffered: u32,
    pub note: String,
    pub bad: bool,
    /// The recording or replay that waits for the game whose sound it needs.
    pub ask: Option<usize>,
    pub hot: VideoKeys,
    /// When the recording would have started without its pauses.
    pub start: Instant,
    /// When the recording was paused.
    pub paused: Option<Instant>,
    /// Asked to go on; the recorder answers at its next whole picture.
    returning: bool,
    /// Second the clock is showing, while it is on screen.
    second: Option<u64>,
    pub target: Option<(u32, String)>,
    pub lang: usize,
    pub exit: bool,
    /// What the window should announce.
    pub news: Vec<News>,
    /// Tests note the sounds instead of playing them.
    #[cfg(test)]
    pub heard: Vec<Cue>,
}
/// Messages the recorder sends in Portuguese: EN, PT, RU, ZH, JA.
const SAYINGS: &[[&str; 5]] = &[
    [
        "Select the game or use the shortcut inside it.",
        "Selecione o jogo ou use o atalho nele.",
        "Выберите игру или используйте горячую клавишу в ней.",
        "请选择游戏，或在游戏中使用快捷键。",
        "ゲームを選ぶか、ゲーム内でショートカットを使ってください。",
    ],
    [
        "No video encoder.",
        "Sem codificador de vídeo.",
        "Нет видеокодека.",
        "没有视频编码器。",
        "ビデオエンコーダーがありません。",
    ],
    [
        "Game closed. Capture stopped.",
        "Jogo encerrado. Captura interrompida.",
        "Игра закрыта. Запись остановлена.",
        "游戏已关闭，录制已停止。",
        "ゲームが終了しました。録画を中断しました。",
    ],
    [
        "Replay has no frames yet.",
        "Replay ainda sem quadros.",
        "В повторе пока нет кадров.",
        "回放暂无画面。",
        "リプレイにはまだフレームがありません。",
    ],
    [
        "Wait for the previous clip.",
        "Aguarde o clipe anterior.",
        "Дождитесь предыдущего клипа.",
        "请等待上一个剪辑完成。",
        "前のクリップを待ってください。",
    ],
    [
        "Disk full. Recording stopped.",
        "Disco cheio. A gravação parou.",
        "Диск заполнен. Запись остановлена.",
        "磁盘已满，录制已停止。",
        "ディスクがいっぱいです。録画を停止しました。",
    ],
];
impl Studio {
    /// Translates a message from the recorder when it matches the Portuguese exactly.
    fn said(&self, text: String) -> String {
        // What comes after the dot is the path of a file.
        let end = text.find(" • ").unwrap_or(text.len());
        let known = SAYINGS.iter().find(|row| row[1] == &text[..end]);
        known.map_or_else(|| text.clone(), |row| format!("{}{}", row[self.lang], &text[end..]))
    }
}
fn label(i: usize, lang: usize) -> &'static str {
    const TEXT: &[[&str; 5]] = &[
        ["Record", "Gravar", "Запись", "录制", "録画"],
        [
            "Stop recording",
            "Parar gravação",
            "Остановить",
            "停止录制",
            "録画停止",
        ],
        [
            "Enable replay",
            "Ativar replay",
            "Включить повтор",
            "开启回放",
            "リプレイ開始",
        ],
        [
            "Disable replay",
            "Desligar replay",
            "Стоп повтора",
            "关闭回放",
            "リプレイ停止",
        ],
        [
            "Save clip",
            "Salvar clipe",
            "Сохранить клип",
            "保存片段",
            "クリップ保存",
        ],
        ["Videos", "Vídeos", "Видео", "视频", "動画"],
        [
            "Capture studio",
            "Central de captura",
            "Панель захвата",
            "捕获中心",
            "キャプチャ",
        ],
        [
            "Video & replay",
            "Gravação e replay",
            "Запись и повтор",
            "录制与回放",
            "録画とリプレイ",
        ],
        [
            "Audio source",
            "Fonte de áudio",
            "Источник звука",
            "音频来源",
            "音声",
        ],
        [
            "Desktop",
            "Desktop inteiro",
            "Рабочий стол",
            "桌面",
            "デスクトップ",
        ],
        [
            "Game only",
            "Só o jogo",
            "Только игра",
            "仅游戏",
            "ゲームのみ",
        ],
        [
            "Foreground game",
            "Jogo em foco",
            "Активная игра",
            "当前游戏",
            "最前面のゲーム",
        ],
        [
            "Clip length",
            "Duração do clipe",
            "Длина клипа",
            "片段时长",
            "クリップの長さ",
        ],
        ["Output", "Saída", "Выход", "输出", "出力"],
        ["Ready", "Pronto", "Готово", "就绪", "準備完了"],
        ["Starting…", "Iniciando…", "Запуск…", "正在启动", "起動中"],
        [
            "Finalizing…",
            "Finalizando…",
            "Завершение…",
            "正在完成",
            "保存中",
        ],
        ["Recording", "Gravando", "Запись", "正在录制", "録画中"],
        [
            "Enable replay before you play.",
            "Ligue o replay antes da jogada.",
            "Включите повтор до игры.",
            "请提前开启回放。",
            "プレイ前に有効にしてください。",
        ],
        [
            "Select a game or start with the shortcut in-game.",
            "Selecione o jogo ou use o atalho com ele em foco.",
            "Выберите игру или запустите запись в игре.",
            "请选择游戏或在游戏内按快捷键。",
            "ゲームを選択するか、ゲーム内で開始してください。",
        ],
        [
            "Stop recording and replay first.",
            "Pare a gravação e o replay para alterar.",
            "Сначала остановите запись и повтор.",
            "先停止录制与回放。",
            "先に録画とリプレイを停止してください。",
        ],
        [
            "Saving clip…",
            "Salvando clipe…",
            "Сохранение…",
            "保存中",
            "保存中",
        ],
        ["Saved", "Salvo", "Сохранено", "已保存", "保存済み"],
        [
            "Shortcut unavailable",
            "Atalho indisponível",
            "Недоступно",
            "快捷键不可用",
            "使用できません",
        ],
        [
            "Display 1, stretched to fill 16:9",
            "Tela 1, esticada para preencher 16:9",
            "Экран 1, растянуть до 16:9",
            "屏幕 1，拉伸至 16:9",
            "画面 1、16:9 に拡大",
        ],
        [
            "Select game",
            "Selecionar jogo",
            "Выбрать игру",
            "选择游戏",
            "ゲームを選択",
        ],
        [
            "Screen capture",
            "Captura de tela",
            "Снимок экрана",
            "截图",
            "画面撮影",
        ],
        [
            "Replay off",
            "Replay desligado",
            "Повтор выкл.",
            "回放关闭",
            "リプレイ停止中",
        ],
        [
            "Default Windows sound output.",
            "Saída de som padrão do Windows.",
            "Устройство вывода по умолчанию.",
            "Windows 默认输出设备。",
            "Windows の既定の出力。",
        ],
        [
            "Audio locked to the selected app.",
            "Áudio isolado do aplicativo escolhido.",
            "Только звук выбранной игры.",
            "仅所选程序声音。",
            "選択したアプリの音声のみ。",
        ],
        ["Recording started", "Gravação iniciada", "Запись началась", "开始录制", "録画を開始"],
        ["Recording stopped", "Gravação encerrada", "Запись остановлена", "录制已停止", "録画を停止"],
        ["Recording saved", "Gravação salva", "Запись сохранена", "录制已保存", "録画を保存しました"],
        ["Replay on", "Replay ligado", "Повтор включён", "回放已开启", "リプレイ開始"],
        ["Capture saved", "Captura salva", "Снимок сохранён", "截图已保存", "画像を保存しました"],
        ["Could not save", "Não foi possível salvar", "Не удалось сохранить", "保存失败", "保存できません"],
        ["Clip saved", "Clipe salvo", "Клип сохранён", "片段已保存", "クリップを保存しました"],
        ["Video problem", "Problema no vídeo", "Ошибка видео", "视频出错", "動画のエラー"],
        ["Notice", "Aviso", "Внимание", "提示", "お知らせ"],
        ["Unmute microphone", "Desmutar microfone", "Включить микрофон", "开启麦克风", "マイクをオン"],
        ["Mute microphone", "Mutar microfone", "Выключить микрофон", "麦克风静音", "マイクをミュート"],
        ["Microphone", "Microfone", "Микрофон", "麦克风", "マイク"],
        ["Windows default", "Padrão do Windows", "По умолчанию", "Windows 默认", "Windows の既定"],
        [
            "Microphone unavailable",
            "Microfone indisponível",
            "Микрофон недоступен",
            "麦克风不可用",
            "マイクを使用できません",
        ],
        [
            "Check the connection and Windows permission.",
            "Confira a conexão e a permissão no Windows.",
            "Проверьте подключение и разрешение Windows.",
            "请检查连接和 Windows 权限。",
            "接続と Windows の許可を確認してください。",
        ],
        ["Pause recording", "Pausar gravação", "Приостановить запись", "暂停录制", "録画を一時停止"],
        ["Continue recording", "Continuar gravação", "Продолжить запись", "继续录制", "録画を再開"],
        ["Recording paused", "Gravação pausada", "Запись на паузе", "录制已暂停", "録画を一時停止中"],
        ["Recording again", "Gravando de novo", "Запись продолжается", "已继续录制", "録画を再開しました"],
        ["Start a recording first", "Comece uma gravação primeiro", "Сначала начните запись", "请先开始录制", "先に録画を開始してください"],
    ];
    TEXT[i][lang]
}
pub fn process(pid: u32) -> Option<String> {
    unsafe {
        if pid == std::process::id() || pid == 0 {
            return None;
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut n = 1024;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n);
        CloseHandle(h);
        if ok == 0 {
            return None;
        }
        let name = PathBuf::from(String::from_utf16_lossy(&buf[..n as usize]))
            .file_name()?
            .to_string_lossy()
            .into_owned();
        if [
            "explorer.exe",
            "ShellExperienceHost.exe",
            "SearchApp.exe",
            "ApplicationFrameHost.exe",
        ]
        .iter()
        .any(|x| x.eq_ignore_ascii_case(&name))
        {
            None
        } else {
            Some(name)
        }
    }
}
unsafe fn target(w: HWND) -> Option<(u32, String)> {
    let mut pid = 0;
    GetWindowThreadProcessId(w, &mut pid);
    process(pid).map(|name| (pid, name))
}
unsafe extern "system" fn list(w: HWND, l: isize) -> i32 {
    if IsWindowVisible(w) != 0 && GetWindowTextLengthW(w) > 0 && GetWindow(w, GW_OWNER).is_null() {
        if let Some(pair) = target(w) {
            let out = &mut *(l as *mut Vec<(u32, String)>);
            if !out.contains(&pair) {
                out.push(pair);
            }
        }
    }
    1
}
impl Studio {
    pub fn new(p: &Prefs) -> Self {
        let cfg = Config::load(p);
        let saved = fs::read_to_string(p.dir.join("mic.txt")).unwrap_or_default();
        Self {
            mic: mic::Mic::new(&saved, cfg.mic.clone()),
            cfg,
            running: None,
            rec: false,
            replay: false,
            ready: false,
            stopping: false,
            buffered: 0,
            note: String::new(),
            bad: false,
            ask: None,
            hot: VideoKeys::load(&p.dir),
            start: Instant::now(),
            paused: None,
            returning: false,
            second: None,
            target: None,
            lang: p.lang,
            exit: false,
            news: vec![],
            #[cfg(test)]
            heard: vec![],
        }
    }

    pub fn s(&self, i: usize) -> &'static str {
        label(i, self.lang)
    }
    /// How much has been recorded, without the pauses.
    pub fn clock(&self) -> std::time::Duration {
        self.paused.unwrap_or_else(Instant::now).saturating_duration_since(self.start)
    }
    pub fn state(&self) -> String {
        if self.stopping {
            return self.s(16).into();
        }
        if self.running.is_some() && !self.ready {
            return self.s(15).into();
        }
        let mut items = vec![];
        if self.rec {
            let secs = self.clock().as_secs();
            let name = self.s(if self.paused.is_some() { 47 } else { 17 });
            items.push(format!("{name}  {:02}:{:02}", secs / 60, secs % 60));
        }
        if self.replay {
            items.push(self.s(33).into());
        }
        if items.is_empty() {
            self.s(14).into()
        } else {
            items.join("    ·    ")
        }
    }
    pub fn title(&self, id: usize) -> &'static str {
        self.s(match id {
            REC => self.rec as usize,
            REPLAY => 2 + self.replay as usize,
            CLIP => 4,
            PAUSE => 45 + self.paused.is_some() as usize,
            MIC => 39 + self.mic.on as usize,
            _ => 5,
        })
    }
    unsafe fn tell(&mut self, h: HWND, text: String, bad: bool) {
        self.bad = bad;
        self.note = text;
        self.ask = None;
        self.icon(h);
    }
    fn report(&mut self, topic: Topic, title: usize, detail: String) {
        let title = self.s(title).into();
        self.news.push(News { topic, title, detail });
    }
    fn cue(&mut self, cue: Cue) {
        #[cfg(test)]
        self.heard.push(cue);
        #[cfg(not(test))]
        cue.play();
    }
    /// Keeps the microphone open only while it is on and either its meter is
    /// `seen` or a session is running. Returns whether it is open.
    pub fn hear(&mut self, seen: bool) -> bool {
        let live = self.mic.on && (seen || self.running.is_some());
        self.mic.listen(live);
        let fault = self.mic.fault();
        if fault && !self.mic.told {
            self.report(Topic::Fail, 43, self.s(44).into());
        }
        self.mic.told = fault;
        live
    }
    /// Asks for the next frame exactly when the clock changes. A steady timer
    /// would show some seconds shorter than others.
    pub unsafe fn tick(&mut self, h: HWND, seen: bool) {
        let now = (seen && self.rec && self.paused.is_none()).then(|| self.clock().as_secs());
        if now == self.second {
            return;
        }
        self.second = now;
        if now.is_some() {
            let left = 1000 - self.clock().subsec_millis();
            // Windows 11 can be a tick of 15.6 ms early, and the old second would show.
            SetTimer(h, CLOCK, left + 16, None);
        } else {
            KillTimer(h, CLOCK);
        }
    }
    /// The timer went off: `tick` measures the next second again.
    pub fn turned(&mut self) {
        self.second = None;
    }
    /// What the screen shows of the recorder, to redraw only when it changes.
    pub fn shown(&self) -> (bool, bool, bool, bool, bool, bool, String, Option<usize>) {
        (self.rec, self.replay, self.paused.is_some(), self.ready, self.stopping, self.bad, self.note.clone(), self.ask)
    }
    /// Announces recording or replay, whichever has just changed.
    fn switched(&mut self, id: usize) {
        self.cue(match (id, self.rec, self.replay) {
            (REC, true, _) => Cue::RecOn,
            (REC, false, _) => Cue::RecOff,
            (_, _, true) => Cue::ReplayOn,
            _ => Cue::ReplayOff,
        });
        match (id, self.rec, self.replay) {
            (REC, true, _) => self.report(Topic::Rec, 30, String::new()),
            (REC, false, _) => self.report(Topic::Rec, 31, self.s(16).into()),
            (_, _, true) => {
                let keep = format!("{}: {} s", self.s(12), self.cfg.seconds);
                self.report(Topic::Replay, 33, keep)
            }
            _ => self.report(Topic::Replay, 27, String::new()),
        }
    }
    pub unsafe fn icon(&self, h: HWND) {
        video_tray(
            h,
            &format!("Suite Print • {}", self.state()),
            self.rec,
            self.replay,
        );
    }
    pub unsafe fn poll(&mut self, h: HWND) {
        // Read first: a job that ends now may still have sent its last message.
        let finished = self.running.as_ref().is_some_and(|j| j.handle.is_finished());
        while let Some(evt) = self.running.as_ref().and_then(|job| job.rx.try_recv().ok()) {
            match evt {
                Event::Ready => {
                    self.ready = true;
                    if self.rec {
                        self.switched(REC);
                    }
                    if self.replay {
                        self.switched(REPLAY);
                    }
                    // The screen already shows what is on.
                    self.tell(h, String::new(), false);
                }
                Event::Resumed(at) => {
                    if let Some(from) = self.paused.take() {
                        self.start += at.saturating_duration_since(from);
                        self.returning = false;
                        self.cue(Cue::RecOn);
                        self.report(Topic::Rec, 48, String::new());
                        self.icon(h);
                    }
                }
                Event::Buffer(n, _) => {
                    if self.replay {
                        self.buffered = n;
                    }
                }
                Event::Saved(p) => {
                    let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    self.tell(h, format!("{} • {name}", self.s(22)), false);
                    if name.starts_with("Clip") {
                        self.report(Topic::Clip, 36, name);
                        self.cue(Cue::Clip);
                    } else {
                        self.report(Topic::Rec, 32, name);
                    }
                }
                Event::Fail(e) => {
                    let e = self.said(e);
                    self.report(Topic::Fail, 37, e.clone());
                    self.cue(Cue::Fail);
                    self.tell(h, e, true);
                }
                Event::Lost(e) => {
                    let e = self.said(e);
                    self.report(Topic::Fail, 37, e.clone());
                    self.cue(Cue::Fail);
                    self.rec = false;
                    self.paused = None;
                    self.stopping |= !self.replay;
                    self.tell(h, e, true);
                }
                Event::Info(e) => {
                    let e = self.said(e);
                    self.report(Topic::Fail, 38, e.clone());
                    self.cue(Cue::Fail);
                    self.tell(h, e, false);
                }
                Event::Stopped => {
                    self.reset(h);
                    return;
                }
            }
        }
        if finished {
            self.reset(h);
        }
    }
    /// Windows is ending the session: finish the file before it closes us.
    pub unsafe fn end(&mut self, h: HWND) {
        if let Some(job) = &self.running {
            let _ = job.tx.send(Action::Exit);
        }
        self.reset(h);
    }
    unsafe fn reset(&mut self, h: HWND) {
        LIVE.with(|c| c.borrow_mut().take());
        if let Some(j) = self.running.take() {
            let _ = j.handle.join();
        }
        self.rec = false;
        self.replay = false;
        self.paused = None;
        self.returning = false;
        self.stopping = false;
        self.ready = false;
        self.buffered = 0;
        KillTimer(h, POLL);
        self.icon(h);
        if self.exit {
            PostQuitMessage(0);
        }
    }
    pub unsafe fn quit(&mut self) {
        if let Some(job) = &self.running {
            self.exit = true;
            self.stopping = true;
            let _ = job.tx.send(Action::Exit);
        } else {
            PostQuitMessage(0);
        }
    }
    pub unsafe fn invoke(&mut self, id: usize, h: HWND, _p: P, prefs: &Prefs, hotkey: bool) {
        if id == FOLDER {
            if let Err(e) = fs::create_dir_all(&self.cfg.folder) {
                self.tell(h, e.to_string(), true);
                return;
            }
            ShellExecuteW(
                h,
                wide("open").as_ptr(),
                wide(&self.cfg.folder.to_string_lossy()).as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            );
            return;
        }
        if self.stopping {
            return;
        }
        if id == PAUSE {
            if !self.rec {
                self.tell(h, self.s(49).into(), true);
                self.cue(Cue::Fail);
                return;
            }
            // Before the first picture there is nothing to hold.
            let Some(job) = self.running.as_ref().filter(|_| self.rec && self.ready && !self.returning) else {
                return;
            };
            self.bad = false;
            self.note.clear();
            let hold = self.paused.is_none();
            let _ = job.tx.send(Action::Pause(hold));
            if hold {
                self.paused = Some(Instant::now());
                self.cue(Cue::Pause);
                self.report(Topic::Rec, 47, String::new());
                self.icon(h);
            } else {
                self.returning = true;
            }
            return;
        }
        if id == CLIP {
            if !self.replay {
                self.tell(h, self.s(18).into(), true);
                self.cue(Cue::Fail);
                return;
            }
            if let Some(j) = &self.running {
                let _ = j.tx.send(Action::Clip);
                self.note = self.s(21).into();
            }
            return;
        }
        if id == REC || id == REPLAY {
            if self.running.is_none() {
                self.cfg.pid = None;
                if self.cfg.game {
                    let choice = match self.target.clone() {
                        Some((pid, name)) => match process(pid).filter(|n| *n == name) {
                            Some(n) => Some((pid, n)),
                            // The chosen game is gone: a hotkey takes the program in front.
                            None if hotkey => {
                                let fg = target(GetForegroundWindow());
                                if let Some((fpid, fname)) = fg.as_ref().filter(|(_, n)| *n == name) {
                                    self.target = Some((*fpid, fname.clone()));
                                }
                                fg
                            }
                            None => None,
                        },
                        None if hotkey => target(GetForegroundWindow()),
                        None => None,
                    };
                    let Some((pid, _)) = choice else {
                        self.tell(h, self.s(19).into(), true);
                        self.ask = Some(id);
                        self.cue(Cue::Fail);
                        return;
                    };
                    self.cfg.pid = Some(pid);
                }
            }
            if id == REC {
                self.rec = !self.rec;
                (self.paused, self.returning) = (None, false);
                if self.rec {
                    self.start = Instant::now();
                }
            } else {
                self.replay = !self.replay;
                self.buffered = 0;
            }
            self.note.clear();
            self.bad = false;
            self.ask = None;
            if let Some(job) = &self.running {
                let _ = job.tx.send(Action::Set(self.rec, self.replay));
                self.stopping = !self.rec && !self.replay;
                // Until the first frame there is nothing to announce or to end.
                if self.ready {
                    self.switched(id);
                }
                self.tell(h, String::new(), false);
            } else {
                self.running = Some(record::start(self.cfg.clone(), self.rec, self.replay));
                LIVE.with(|c| *c.borrow_mut() = self.running.as_ref().map(|j| j.tx.clone()));
                SetTimer(h, POLL, 300, None);
                self.icon(h);
            }
            return;
        }
        if self.running.is_some() {
            self.tell(h, self.s(20).into(), true);
            return;
        }
        self.note.clear();
        self.bad = false;
        self.ask = None;
        match id {
            GAME => {}
            AUDIO => self.cfg.game = !self.cfg.game,
            SIZE => {}
            FPS => self.cfg.fps = 90 - self.cfg.fps,
            RATE => {}
            RC => self.cfg.vbr = !self.cfg.vbr,
            LENGTH => {}
            LESS => self.cfg.seconds = (self.cfg.seconds - 1).max(5),
            MORE => self.cfg.seconds = (self.cfg.seconds + 1).min(120),
            _ => {}
        }
        if let Err(e) = prefs.write("video.txt", &self.cfg.prefs()) {
            self.tell(h, e.to_string(), true);
        }
    }
    pub fn menu_data(&self, id: usize) -> Option<(Vec<(usize, String)>, usize)> {
        match id {
            SIZE => Some((
                [
                    (720, "720p   1280 × 720"),
                    (1080, "1080p   1920 × 1080"),
                    (1440, "2K   2560 × 1440"),
                    (2160, "4K   3840 × 2160"),
                ]
                .into_iter()
                .map(|(n, s)| (n, s.to_string()))
                .collect(),
                self.cfg.res as usize,
            )),
            RATE => Some((
                record::BITRATES
                    .into_iter()
                    .map(|n| (n as usize, format!("{n} Mb/s")))
                    .collect(),
                self.cfg.rate as usize,
            )),
            LENGTH => Some((
                [5, 10, 15, 20, 30, 45, 60, 90, 120]
                    .into_iter()
                    .map(|n| (n, format!("{n} s")))
                    .collect(),
                self.cfg.seconds as usize,
            )),
            GAME => {
                let mut candidates: Vec<(u32, String)> = Vec::new();
                unsafe {
                    EnumWindows(
                        Some(list),
                        (&mut candidates as *mut Vec<(u32, String)>) as isize,
                    );
                }
                candidates.sort_by(|a, b| a.1.cmp(&b.1));
                let mut items = vec![(1, self.s(11).to_string())];
                for (pid, name) in candidates.iter().take(52) {
                    items.push((*pid as usize, format!("{name}   {pid}")));
                }
                Some((items, self.target.as_ref().map_or(1, |t| t.0 as usize)))
            }
            _ => None,
        }
    }
    pub unsafe fn apply_menu(&mut self, id: usize, chosen: usize, h: HWND, prefs: &Prefs) {
        if self.running.is_some() {
            self.tell(h, self.s(20).into(), true);
            return;
        }
        self.note.clear();
        self.bad = false;
        self.ask = None;
        match id {
            SIZE => self.cfg.res = chosen as u32,
            RATE => self.cfg.rate = chosen as u32,
            LENGTH => self.cfg.seconds = chosen as u32,
            GAME => {
                self.cfg.game = true;
                self.target = if chosen == 1 {
                    None
                } else {
                    process(chosen as u32).map(|name| (chosen as u32, name))
                };
            }
            _ => return,
        }
        if let Err(e) = prefs.write("video.txt", &self.cfg.prefs()) {
            self.tell(h, e.to_string(), true);
        }
    }
}
