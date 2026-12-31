//! What the "?" beside each setting explains.
use super::*;

pub const HELP: usize = 700;
pub const HELP_LAST: usize = HELP + TEXTS.len() - 1;
/// Settings with an explanation, in the order of `TEXTS`.
#[derive(Clone, Copy)]
pub(super) enum About {
    Delay,
    Area,
    Size,
    Fps,
    Rate,
    RateType,
    Format,
    Source,
    Game,
    Mic,
    Length,
    CaptureKey,
    RecordKey,
    PauseKey,
    ReplayKey,
    ClipKey,
}
const GOT_IT: [&str; 5] = ["Got it", "Entendi", "Понятно", "知道了", "わかりました"];
/// EN, PT, RU, ZH, JA. The title is the name of the setting.
pub const TEXTS: &[[&str; 5]] = &[
    [
        "Waits a few seconds before the capture.\nUseful when you need to open a menu or place the mouse first.",
        "Espera alguns segundos antes de capturar.\nÚtil quando você precisa abrir um menu ou posicionar o mouse antes.",
        "Ждёт несколько секунд перед снимком.\nПолезно, если сначала нужно открыть меню или поставить мышь.",
        "截图前等待几秒。\n适合需要先打开菜单或移动鼠标的情况。",
        "撮影の前に数秒待ちます。\n先にメニューを開いたり、マウスを動かしたりしたいときに便利です。",
    ],
    [
        "On: the screen freezes, you drag to choose the area, and the editor opens.\nOff: the whole screen goes straight to the Captures folder, without leaving the game.",
        "Ligado: a tela congela, você arrasta para escolher a área e o editor abre.\nDesligado: a tela inteira vai direto para a pasta Capturas, sem tirar você do jogo.",
        "Вкл.: экран замирает, вы выделяете область, и открывается редактор.\nВыкл.: весь экран сразу сохраняется в папку снимков, не прерывая игру.",
        "开启：画面会定格，拖动选择区域后打开编辑器。\n关闭：整个屏幕直接保存到截图文件夹，不会离开游戏。",
        "オン：画面を止め、ドラッグで範囲を選ぶとエディターが開きます。\nオフ：ゲームを離れずに、画面全体を撮影フォルダーへ直接保存します。",
    ],
    [
        "Size of the video picture.\n1080p is the most balanced choice. 2K and 4K are sharper, but take more space and more from the PC.",
        "Tamanho da imagem do vídeo.\n1080p é a escolha mais equilibrada. 2K e 4K são mais nítidos, mas ocupam mais espaço e exigem mais do PC.",
        "Размер изображения в видео.\n1080p — самый сбалансированный вариант. 2K и 4K чётче, но занимают больше места и сильнее нагружают ПК.",
        "视频画面的大小。\n1080p 最均衡。2K 和 4K 更清晰，但占用更多空间，对电脑要求也更高。",
        "動画の画面サイズです。\n1080p が最もバランスの良い設定です。2K と 4K は鮮明ですが、容量と PC の負荷が増えます。",
    ],
    [
        "How smooth the video is.\n60 makes fast movement, as in shooters, much smoother. 30 is lighter on the PC.",
        "Define a fluidez do vídeo.\n60 deixa movimentos rápidos, como em jogos de tiro, bem mais suaves. 30 é mais leve para o PC.",
        "Плавность видео.\nПри 60 быстрые движения, например в шутерах, заметно плавнее. 30 меньше нагружает ПК.",
        "决定视频的流畅度。\n60 帧让射击游戏等快速画面更流畅。30 帧对电脑负担更小。",
        "動画のなめらかさです。\n60 はシューティングなどの速い動きがずっとなめらかになります。30 は PC の負荷が軽くなります。",
    ],
    [
        "How much data is recorded each second.\nThe higher the number, the sharper the scenes with a lot of movement, and the larger the file.",
        "É a quantidade de dados gravada a cada segundo.\nQuanto maior o número, mais nítidas ficam as cenas com muito movimento, e maior fica o arquivo.",
        "Сколько данных записывается за секунду.\nЧем больше число, тем чётче динамичные сцены и тем больше файл.",
        "每秒记录的数据量。\n数值越高，动作多的画面越清晰，文件也越大。",
        "1 秒ごとに記録するデータの量です。\n数値が高いほど動きの多い場面が鮮明になり、ファイルも大きくなります。",
    ],
    [
        "VBR, the recommended one, adapts the quality to each scene.\nCBR keeps the same rate from beginning to end.",
        "VBR, o recomendado, ajusta a qualidade conforme a cena.\nCBR mantém a mesma taxa do começo ao fim.",
        "VBR (рекомендуется) подстраивает качество под сцену.\nCBR держит одинаковый битрейт от начала до конца.",
        "VBR（推荐）会根据画面自动调整质量。\nCBR 从头到尾保持相同码率。",
        "VBR（推奨）は場面に合わせて品質を調整します。\nCBR は最初から最後まで同じレートを保ちます。",
    ],
    [
        "Videos are recorded in H.264, which opens in almost any player or site.\nThe app recognizes your graphics card and uses it to record. If that is not possible, it uses the processor (CPU), which takes more from the game.",
        "Os vídeos são gravados em H.264, que abre em quase qualquer reprodutor ou site.\nO aplicativo reconhece a sua placa de vídeo e grava com ela. Se não for possível, usa o processador (CPU), o que pesa mais no jogo.",
        "Видео записывается в H.264, который открывается почти в любом плеере и на сайтах.\nПрограмма определяет видеокарту и использует её. Если это невозможно, работает процессор (CPU), что сильнее замедляет игру.",
        "视频以 H.264 录制，几乎所有播放器和网站都能打开。\n程序会识别你的显卡并用它录制。如果无法使用，则改用处理器（CPU），对游戏影响更大。",
        "動画は H.264 で録画され、ほとんどのプレーヤーやサイトで開けます。\nアプリがグラフィックカードを認識して録画に使います。使えない場合はプロセッサ（CPU）を使い、ゲームが重くなります。",
    ],
    [
        "Chooses which sound goes into the video.\nThe whole desktop records everything you hear on the PC: game, music, calls. Game only records just the chosen game.",
        "Escolhe qual som entra no vídeo.\nDesktop inteiro grava tudo o que toca no PC: jogo, música, chamadas. Só o jogo grava apenas o jogo escolhido.",
        "Какой звук попадёт в видео.\nВесь рабочий стол: всё, что звучит на ПК, то есть игра, музыка, звонки. Только игра: лишь выбранная игра.",
        "选择录入视频的声音。\n整个桌面会录制电脑上的所有声音：游戏、音乐、通话。仅游戏只录制所选游戏。",
        "動画に入れる音を選びます。\nデスクトップ全体は、ゲーム、音楽、通話など PC の音をすべて録音します。ゲームのみは、選んだゲームの音だけです。",
    ],
    [
        "The game whose sound is recorded when the audio source is set to the game only.\nOpen the game first, so that it shows up in the list. The picture is always the whole screen 1.",
        "O jogo que terá o som gravado quando a fonte de áudio for só o jogo.\nAbra o jogo antes, para ele aparecer na lista. A imagem é sempre a tela 1 inteira.",
        "Игра, звук которой записывается, если выбран источник «только игра».\nСначала запустите игру, чтобы она появилась в списке. Изображение — всегда весь экран 1.",
        "当音频来源设为仅游戏时，录制该游戏的声音。\n请先打开游戏，它才会出现在列表中。画面始终是整个屏幕 1。",
        "音源をゲームのみにしたとき、音を録音するゲームです。\n先にゲームを起動すると一覧に表示されます。映像は常に画面 1 全体です。",
    ],
    [
        "Adds your voice to the video. Click the microphone to turn it on or mute it, even while recording. The bar shows whether your voice is arriving.\nMuted, Suite Print closes the microphone and hears nothing.",
        "Soma a sua voz ao vídeo. Clique no microfone para ligar ou mutar, mesmo durante a gravação. A barra mostra se a sua voz está chegando.\nMutado, o Suite Print fecha o microfone e não escuta nada.",
        "Добавляет ваш голос в видео. Щёлкните микрофон, чтобы включить или выключить его, даже во время записи. Полоса показывает, слышно ли вас.\nВыключенный микрофон закрыт: Suite Print ничего не слышит.",
        "将你的声音加入视频。点击麦克风即可开启或静音，录制中也可以。指示条显示是否收到声音。\n静音时，Suite Print 会关闭麦克风，不会听到任何内容。",
        "動画に自分の声を加えます。マイクをクリックするとオンとミュートを切り替えられ、録画中も使えます。バーは声が届いているかを示します。\nミュート中はマイクを閉じ、何も聞き取りません。",
    ],
    [
        "How many seconds stay in memory while the replay is on.\nWhen you save a clip, that stretch becomes an MP4 file, and the replay goes on.",
        "Quantos segundos ficam na memória enquanto o replay está ligado.\nAo salvar um clipe, esse trecho vira um arquivo MP4, e o replay continua ligado.",
        "Сколько секунд хранится в памяти, пока включён повтор.\nПри сохранении клипа этот отрезок становится файлом MP4, а повтор продолжает работать.",
        "回放开启时，内存中保留的秒数。\n保存片段时，这段内容会变成 MP4 文件，回放继续运行。",
        "リプレイがオンの間、メモリに残しておく秒数です。\nクリップを保存するとその部分が MP4 になり、リプレイはそのまま続きます。",
    ],
    [
        "Takes a capture from any window or game, even with Suite Print hidden next to the clock.\nClick the shortcut to change it.",
        "Captura a tela a partir de qualquer janela ou jogo, mesmo com o Suite Print escondido perto do relógio.\nClique no atalho para trocar.",
        "Делает снимок из любого окна или игры, даже если Suite Print скрыт у часов.\nЩёлкните сочетание, чтобы изменить его.",
        "在任何窗口或游戏中截图，即使 Suite Print 隐藏在时钟旁。\n点击快捷键即可更改。",
        "Suite Print が時計の横に隠れていても、どのウィンドウやゲームからでも撮影できます。\nショートカットをクリックすると変更できます。",
    ],
    [
        "Press once to start recording the screen, and again to stop. It works inside games.\nThe video goes to the Videos folder.",
        "Aperte uma vez para começar a gravar a tela e outra para parar. Funciona dentro do jogo.\nO vídeo vai para a pasta Vídeos.",
        "Нажмите, чтобы начать запись экрана, и ещё раз, чтобы остановить. Работает в играх.\nВидео попадёт в папку «Видео».",
        "按一次开始录制屏幕，再按一次停止。在游戏中也可使用。\n视频保存到视频文件夹。",
        "一度押すと画面の録画を開始し、もう一度押すと停止します。ゲーム中も使えます。\n動画は動画フォルダーに入ります。",
    ],
    [
        "Holds the recording and, pressed again, goes on in the same video. What happens in between is left out.\nIt comes back within a second, and a sound tells you when.",
        "Segura a gravação e, apertado de novo, continua no mesmo vídeo. O que acontece no meio fica de fora.\nEla volta em até um segundo, e um som avisa.",
        "Приостанавливает запись, а повторное нажатие продолжает то же видео. Всё, что было между ними, не попадёт в запись.\nЗапись возобновляется в течение секунды, об этом сообщит звук.",
        "暂停录制，再按一次则在同一视频中继续。中间的内容不会录入。\n录制会在一秒内恢复，并有提示音。",
        "録画を一時停止し、もう一度押すと同じ動画で再開します。その間の内容は入りません。\n1 秒以内に再開し、音でお知らせします。",
    ],
    [
        "Turns the replay on or off. While it is on, the last seconds are always kept in memory, and nothing is written to the disk.\nTurn it on before you play.",
        "Liga ou desliga o replay. Ligado, ele guarda sempre os últimos segundos na memória, sem gravar nada no disco.\nLigue antes de jogar.",
        "Включает и выключает повтор. Пока он включён, последние секунды хранятся в памяти, а на диск ничего не пишется.\nВключите его перед игрой.",
        "开启或关闭回放。开启时，最近几秒始终保留在内存中，不写入磁盘。\n请在游戏前开启。",
        "リプレイのオンとオフを切り替えます。オンの間は直近の数秒を常にメモリに残し、ディスクには書き込みません。\n遊ぶ前にオンにしてください。",
    ],
    [
        "Saves what has just happened, using the seconds kept by the replay.\nIt only works with the replay on. The clip goes to the Videos folder.",
        "Salva o que acabou de acontecer, com os segundos guardados pelo replay.\nSó funciona com o replay ligado. O clipe vai para a pasta Vídeos.",
        "Сохраняет то, что только что произошло, из секунд, которые хранит повтор.\nРаботает только при включённом повторе. Клип попадёт в папку «Видео».",
        "用回放保留的内容保存刚刚发生的画面。\n仅在回放开启时有效。片段保存到视频文件夹。",
        "リプレイが残している数秒から、たった今の場面を保存します。\nリプレイがオンのときだけ使えます。クリップは動画フォルダーに入ります。",
    ],
];
impl App {
    /// Opens the explanation of a setting.
    pub unsafe fn explain(&mut self, i: usize) {
        use About::*;
        let (lang, v) = (self.cfg.lang, &self.studio);
        const ALL: [About; TEXTS.len()] = [
            Delay, Area, Size, Fps, Rate, RateType, Format, Source, Game, Mic, Length, CaptureKey, RecordKey, PauseKey, ReplayKey, ClipKey,
        ];
        let title = match ALL[i] {
            Delay => self.cfg.s(60),
            Area => self.cfg.s(48),
            Size => TEXT[0][lang],
            Fps => TEXT[1][lang],
            Rate => TEXT[2][lang],
            RateType => TEXT[4][lang],
            Format => TEXT[3][lang],
            Source => v.s(8),
            Game => TEXT[5][lang],
            Mic => v.s(41),
            Length => v.s(12),
            CaptureKey => self.cfg.s(1),
            RecordKey => word(11, lang),
            PauseKey => v.s(45),
            ReplayKey => word(12, lang),
            ClipKey => word(13, lang),
        };
        self.close_popup();
        self.dialog = Some(Dialog {
            title: title.into(),
            body: TEXTS[i][lang].into(),
            confirm: GOT_IT[lang].into(),
            cancel: None,
            kind: DialogKind::Info,
        });
        self.redraw();
    }
}
