use super::*;
use motion::{lerp, mix, Curve};
use sprite::Spot;

#[path = "picker.rs"]
mod picker;
#[path = "toast.rs"]
mod toast;
#[path = "tray.rs"]
mod tray;
pub use picker::Picker;
pub use toast::*;
pub use tray::*;

// Logical window size of the home screen and height of the editor bars.
pub const W: i32 = 1140;
pub const H: i32 = 860;
pub const ED_TOP: i32 = 64;
pub const ED_BOTTOM: i32 = 88;

// Pure black with filled panels. Each function owns one vivid colour:
// blue = capture and selection, red = recording, green = replay,
// amber = clip and warnings. Text on red, green and amber is black.
const BG: u32 = 0x000000;
const PANEL: u32 = 0x131316;
const TILE: u32 = 0x1d1d22;
pub const WELL: u32 = 0x000000;
const CONTROL: u32 = 0x2a2a30;
const CONTROL_HOVER: u32 = 0x3b3b44;
const LINE: u32 = 0x26262b;
const EDGE: u32 = 0xff3b3b44;
pub const FG: u32 = 0xffffff;
const SOFT: u32 = 0xd6d6dc;
const MUTED: u32 = 0x9c9ca6;
const FAINT: u32 = 0x5e5e68;
const INK: u32 = 0x000000;
const ACCENT: u32 = 0x2b65ff;
const ACCENT_HOVER: u32 = 0x4a7dff;
const REC_INK: u32 = 0xff2d46;
const LIVE_INK: u32 = 0x00e676;
const WARN: u32 = 0xffc21a;

const BODY: i32 = 15;
const SMALL: i32 = 14;
const RADIUS: i32 = 10;

// Home screen grid: actions on the left, filled setting panels on the right.
const GAP: i32 = 20;
const RX: i32 = GAP;
const RW: i32 = 352;
const PX: i32 = RX + RW + GAP;
const PW: i32 = W - GAP - PX;
const LX: i32 = PX + 22;
const LR: i32 = PX + PW - 22;
const HEAD: i32 = 46;
const ROW: i32 = 48;
const CTL: i32 = 36;

/// Left end and length of the line of the size slider drawn at `r`.
pub fn track(r: R, scale: f64) -> (f32, f32) {
    let k = scale as f32;
    (r.0 as f32 + 18. * k, r.2 as f32 - (18. + 66.) * k)
}
/// Size at a point of the slider, from 0 to 1. Small sizes, where one pixel
/// matters most, get more room.
pub fn size_at(t: f32, least: i32) -> i32 {
    let t = t.clamp(0., 1.);
    least + ((100 - least) as f32 * t * t).round() as i32
}
pub fn size_place(n: i32, least: i32) -> f32 {
    ((n - least).max(0) as f32 / (100 - least) as f32).sqrt().min(1.)
}
/// Entries of a menu: `n` texts in a row.
pub fn words(from: usize, n: usize, lang: usize) -> Vec<(usize, String)> {
    (0..n).map(|i| (i, TEXT[from + i][lang].to_string())).collect()
}
const TEXT: &[[&str; 5]] = &[
    ["Resolution", "Resolução", "Разрешение", "分辨率", "解像度"],
    ["Frames per second", "Quadros por segundo", "Кадров в секунду", "每秒帧数", "フレームレート"],
    ["Bitrate", "Bitrate", "Битрейт", "码率", "ビットレート"],
    ["Format", "Formato", "Формат", "格式", "形式"],
    ["Rate mode", "Modo de taxa", "Режим битрейта", "码率模式", "レート制御"],
    ["Application", "Aplicativo", "Приложение", "应用", "アプリ"],
    ["Audio", "Áudio", "Звук", "音频", "音声"],
    ["Video", "Vídeo", "Видео", "视频", "動画"],
    ["Zoom out", "Reduzir", "Уменьшить", "缩小", "縮小"],
    ["Zoom in", "Ampliar", "Увеличить", "放大", "拡大"],
    [
        "Drag to move, corners resize, top handle rotates, Delete removes.",
        "Arraste para mover, use os cantos para redimensionar e a alça para girar. Delete remove.",
        "Перетащите; углы меняют размер, верхний маркер вращает, Delete удаляет.",
        "拖动移动，四角缩放，顶部手柄旋转，Delete 删除。",
        "ドラッグで移動、角でサイズ変更、上で回転、Delete で削除。",
    ],
    ["More colors", "Mais cores", "Другие цвета", "更多颜色", "その他の色"],
    ["Search fonts", "Buscar fonte", "Поиск шрифта", "搜索字体", "フォントを検索"],
    ["No font found", "Nenhuma fonte encontrada", "Шрифт не найден", "未找到字体", "見つかりません"],
    ["Text size", "Tamanho do texto", "Размер текста", "文字大小", "文字サイズ"],
    ["Centered", "Centralizado", "По центру", "已居中", "中央揃え"],
    [
        "Hold Shift to move or rotate without snapping.",
        "Segure Shift para mover ou girar sem o ímã.",
        "Удерживайте Shift, чтобы отключить привязку.",
        "按住 Shift 可关闭自动吸附。",
        "Shift を押している間は吸着しません。",
    ],
    [
        "Save clip keeps the last {} s.",
        "Salvar clipe guarda os últimos {} s.",
        "Клип сохранит последние {} с.",
        "保存片段会保留最近 {} 秒。",
        "クリップ保存で直近 {} 秒を残します。",
    ],
    ["Delete image", "Excluir imagem", "Удалить изображение", "删除图片", "画像を削除"],
    ["Eraser", "Borracha", "Ластик", "橡皮擦", "消しゴム"],
    ["Delete", "Excluir", "Удалить", "删除", "削除"],
    ["Separate lines", "Separar traços", "Разделить линии", "拆分线条", "線を分ける"],
    ["Smoothing", "Suavização", "Сглаживание", "平滑", "手ぶれ補正"],
    ["None", "Nenhuma", "Нет", "无", "なし"],
    ["Light", "Leve", "Слабое", "轻", "弱"],
    ["Medium", "Média", "Среднее", "中", "中"],
    ["Strong", "Forte", "Сильное", "强", "強"],
    ["Only where it touches", "Só onde passar", "Только под ластиком", "仅擦过处", "なぞった所だけ"],
    ["Whole line", "Traço inteiro", "Линию целиком", "整条线", "線ごと"],
    ["Arrow", "Seta", "Стрелка", "箭头", "矢印"],
    ["Two heads", "Duas pontas", "Две стрелки", "双箭头", "両矢印"],
    ["Line", "Linha", "Линия", "直线", "直線"],
    ["Outline", "Contorno", "Контур", "边框", "枠線"],
    ["Filled", "Preenchido", "Заливка", "填充", "塗りつぶし"],
    ["Highlight", "Destaque", "Выделение", "高亮", "ハイライト"],
    [
        "Drag to move, use the handles to adjust, Delete removes. Click outside to let go.",
        "Arraste para mover e use as alças para ajustar. Delete remove. Clique fora para soltar.",
        "Перетащите, маркеры меняют форму, Delete удаляет. Щелчок снаружи снимает выделение.",
        "拖动移动，手柄调整，Delete 删除。点击外部取消选择。",
        "ドラッグで移動、ハンドルで調整、Delete で削除。外側をクリックで解除。",
    ],
    [
        "Drag over drawings, arrows and rectangles to erase.",
        "Passe sobre desenhos, setas e retângulos para apagar.",
        "Проведите по рисункам, стрелкам и рамкам, чтобы стереть.",
        "在绘图、箭头和矩形上拖动以擦除。",
        "描画、矢印、四角形をなぞって消します。",
    ],
    [
        "Drag to draw, Shift keeps it straight. Click a drawing to edit it.",
        "Arraste para desenhar, Shift deixa reto. Clique em um desenho para editar.",
        "Рисуйте мышью, Shift выравнивает. Щёлкните рисунок, чтобы изменить его.",
        "拖动绘制，按住 Shift 画直线。点击图形可编辑。",
        "ドラッグで描画、Shift でまっすぐ。描いた物をクリックで編集。",
    ],
    ["Style", "Estilo", "Стиль", "样式", "スタイル"],
    [
        "Drag to move, Delete removes. Double-click a line to take only that one.",
        "Arraste para mover, Delete remove. Dois cliques em um traço pegam só ele.",
        "Перетащите, Delete удаляет. Двойной щелчок по линии выделяет только её.",
        "拖动移动，Delete 删除。双击某条线只选中该线。",
        "ドラッグで移動、Delete で削除。線をダブルクリックするとその線だけ選択。",
    ],
];

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Primary,
    Normal,
    Quiet,
    /// Selected tool: the sliding pill behind it is drawn separately.
    Bare,
    On,
    Danger,
}
#[derive(Clone, Copy, PartialEq)]
enum Icon {
    Capture,
    Record,
    Stop,
    Replay,
    Clip,
    Folder,
    Pen,
    Arrow,
    Rect,
    Text,
    Image,
    Undo,
    Redo,
    Minus,
    Plus,
    Check,
    Search,
    Alert,
    Window,
    Exit,
    Mic,
    Muted,
    Eraser,
    Trash,
    Split,
    Wave,
}

// Floating layers: they fade and scale in, and leave a fading picture behind.
const MENU: usize = 0;
const DIALOG: usize = 1;
const SHEET: usize = 2;
#[derive(Default)]
struct Layer {
    /// Where the layer was in the last frame, if it was open.
    r: Option<R>,
    origin: (f32, f32),
    radius: i32,
    ghost: Option<(Surface, R)>,
}
/// What survives from one frame to the next.
pub struct Stage {
    pub motion: Motion,
    layers: [Layer; 3],
    /// Scaled picture of the editor, reused until the document or view changes.
    canvas: Option<((usize, R, R), Surface)>,
    float: Option<Float>,
    /// What is selected (layer and line of it), and what was until a moment ago.
    chosen: Option<(usize, Option<usize>)>,
    mark: Option<Rc<Mark>>,
    leaving: Option<Rc<Mark>>,
}
/// The editor without the picture being moved: what is below it and, if there
/// is anything above, that drawn over black and over white.
struct Float {
    key: (usize, usize, R, R),
    below: Surface,
    above: Option<(Surface, Surface)>,
}
impl Stage {
    pub fn new(motion: Motion) -> Self {
        Self {
            motion,
            layers: Default::default(),
            canvas: None,
            float: None,
            chosen: None,
            mark: None,
            leaving: None,
        }
    }
    pub fn clear(&mut self) {
        self.layers = Default::default();
        self.canvas = None;
        self.float = None;
        self.chosen = None;
        self.mark = None;
        self.leaving = None;
    }
}
/// A control being drawn: its area, what was under it, press depth and shake.
type Lift = (R, Option<Surface>, f32, f32);

pub struct Ui {
    buf: Surface,
    pub dc: HDC,
    pub scale: f64,
    pub mouse: P,
    pub hits: Vec<(usize, R)>,
    pub w: i32,
    pub h: i32,
    stage: Stage,
    lifted: Vec<Lift>,
    held: usize,
    menu: usize,
    hwnd: HWND,
    /// Fill of the last button, for content that fades over it.
    face: u32,
}
impl Ui {
    /// Colour that moves to its new value instead of switching.
    fn tint(&mut self, part: Part, id: usize, argb: u32) -> u32 {
        self.stage.motion.color((part, id), argb, 130.)
    }
    fn ink(&mut self, part: Part, id: usize, c: u32) -> u32 {
        self.tint(part, id, 0xff00_0000 | c)
    }
    /// 0 to 1 while `on`, for things that travel.
    fn slide(&mut self, id: usize, target: f32) -> f32 {
        self.stage.motion.to((Part::Slide, id), target, 220., Curve::InOut)
    }
    /// Everything drawn until `settle` sinks with the press and shakes on refusal.
    unsafe fn lift(&mut self, id: usize, r: R) {
        let down = self.held == id;
        let m = &mut self.stage.motion;
        let ms = if down { 90. } else { 180. };
        let mut press = m.to((Part::Press, id), down as u8 as f32, ms, Curve::Out);
        let mut shake = m.pulse((Part::Shake, id)).map_or(0., |t| {
            (t * std::f32::consts::TAU * 3.).sin() * (1. - t) * 5. * self.scale as f32
        });
        if m.reduced {
            (press, shake) = (0., 0.);
        }
        let moved = press > 0.002 || shake != 0.;
        let under = if moved { grab(self.dc, r) } else { None };
        self.lifted.push((r, under, press, shake));
    }
    unsafe fn settle(&mut self) {
        let Some((r, Some(under), press, shake)) = self.lifted.pop() else {
            return;
        };
        let Some(face) = grab(self.dc, r) else { return };
        // A little deeper on small buttons, or the change would be invisible.
        let depth = 0.018 + 2.2 * self.scale as f32 / r.2.max(1) as f32;
        let pose = Pose {
            scale: 1. - depth * press,
            origin: (0.5, 0.5),
            shift: (shake, 0.),
            alpha: 1.,
        };
        compose(self.dc, r, &face, &under, pose, 0);
    }
    fn layer(&mut self, k: usize, open: bool) -> f32 {
        let ms = match (open, k) {
            (true, MENU) => 180.,
            (true, _) => 230.,
            (_, MENU) => 120.,
            _ => 150.,
        };
        let to = open as u8 as f32;
        self.stage.motion.enter((Part::Layer, k), to, ms, Curve::Out)
    }
    fn pose(&self, v: f32, origin: (f32, f32)) -> Pose {
        Pose {
            scale: if self.stage.motion.reduced { 1. } else { lerp(0.95, 1., v) },
            origin,
            shift: (0., 0.),
            alpha: v,
        }
    }
    /// Finishes an open layer drawn at `r` over `under`.
    unsafe fn raise(&mut self, k: usize, r: R, under: Option<Surface>, radius: i32, origin: (f32, f32), v: f32) {
        if let (Some(under), Some(card)) = (under, grab(self.dc, r)) {
            compose(self.dc, r, &card, &under, self.pose(v, origin), radius);
        }
        self.stage.layers[k] = Layer { r: Some(r), origin, radius, ghost: None };
    }
    /// What is left of a layer that has just closed.
    unsafe fn ghost(&mut self, k: usize) {
        let v = self.layer(k, false);
        if v <= 0. {
            self.stage.layers[k].ghost = None;
            return;
        }
        if k != MENU {
            self.shade((190. * v) as u8);
        }
        let l = &self.stage.layers[k];
        if let Some((card, r)) = &l.ghost {
            if let Some(under) = grab(self.dc, *r) {
                compose(self.dc, *r, card, &under, self.pose(v, l.origin), l.radius);
            }
        }
    }
    /// Lets a block of the status area fade and rise in when it appears.
    unsafe fn appear(&mut self, i: usize, r: R) -> (R, Option<Surface>, f32) {
        let v = self.stage.motion.enter((Part::Show, i), 1., 260., Curve::Out);
        (r, if v < 1. { grab(self.dc, r) } else { None }, v)
    }
    unsafe fn appeared(&mut self, (r, under, v): (R, Option<Surface>, f32)) {
        if let (Some(under), Some(face)) = (under, grab(self.dc, r)) {
            let rise = if self.stage.motion.reduced { 0. } else { self.u(12) as f32 };
            let pose = Pose { scale: 1., origin: (0., 0.), shift: (0., (1. - v) * rise), alpha: v };
            compose(self.dc, r, &face, &under, pose, 0);
        }
    }
    unsafe fn blob(&self, r: (f32, f32, f32, f32), radius: f32, argb: u32) {
        round_f(self.dc, r, radius, argb, 0);
    }
    fn u(&self, n: i32) -> i32 {
        (n as f64 * self.scale).round() as i32
    }
    fn r(&self, x: i32, y: i32, w: i32, h: i32) -> R {
        R(self.u(x), self.u(y), self.u(w), self.u(h))
    }
    unsafe fn text(&self, x: i32, y: i32, w: i32, h: i32, s: &str, size: i32, bold: bool, c: u32) {
        label(self.dc, self.r(x, y, w, h), s, self.u(size), bold, c, false);
    }
    unsafe fn text_right(&self, x: i32, y: i32, w: i32, h: i32, s: &str, size: i32, c: u32) {
        label_at(self.dc, self.r(x, y, w, h), s, self.u(size), false, c, DT_RIGHT);
    }
    /// Width of `s` in logical units, rounded up.
    unsafe fn width(&self, s: &str, size: i32, bold: bool) -> i32 {
        (text_width(self.dc, s, self.u(size), bold) as f64 / self.scale).ceil() as i32
    }
    unsafe fn panel(&self, r: R, radius: i32, c: u32) {
        round_argb(self.dc, r, self.u(radius), 0xff00_0000 | c, 0);
    }
    unsafe fn hline(&self, x: i32, y: i32, w: i32) {
        let r = self.r(x, y, w, 1);
        fill(self.dc, R(r.0, r.1, r.2, 1), LINE);
    }
    /// Dims everything already painted.
    unsafe fn shade(&mut self, alpha: u8) {
        self.buf.dim(alpha);
    }
    /// Menu arrow, pointing up while its menu is open.
    unsafe fn chevron(&mut self, id: usize, r: R, size: i32) {
        let open = (self.menu == id) as u8 as f32;
        let t = self.stage.motion.to((Part::Chevron, id), open, 200., Curve::Out);
        let px = size as f32 * self.scale as f32;
        let x = r.0 as f32 + (r.2 as f32 - px) / 2.0;
        let y = r.1 as f32 + (r.3 as f32 - px) / 2.0;
        let (ends, tip) = (lerp(9., 16., t), lerp(16., 9., t));
        let line = [(5., ends), (12., tip), (19., ends)];
        let stroke = (2.3 * self.scale).max(1.4) as f32;
        glyph(self.dc, x, y, px, &[Shape::Line(&line)], SOFT, stroke);
    }
    /// Check mark drawn up to `t` of its length.
    unsafe fn check(&self, r: R, t: f32, ink: u32) {
        let px = 22. * self.scale as f32;
        let x = r.0 as f32 + (r.2 as f32 - px) / 2.0;
        let y = r.1 as f32 + (r.3 as f32 - px) / 2.0;
        let (a, b, c) = ((4., 12.5), (9.5, 18.), (20., 6.5));
        // The short stroke is a third of the whole.
        let part = |p: (f32, f32), q: (f32, f32), k: f32| (lerp(p.0, q.0, k), lerp(p.1, q.1, k));
        let mut line = vec![a, part(a, b, (t * 3.).min(1.))];
        if t > 1. / 3. {
            line.push(part(b, c, (t - 1. / 3.) * 1.5));
        }
        glyph(self.dc, x, y, px, &[Shape::Line(&line)], ink, 3. * self.scale as f32);
    }
    unsafe fn icon(&self, r: R, icon: Icon, size: i32, ink: u32) {
        self.icon_at(r, icon, size as f32, ink, 0.)
    }
    unsafe fn icon_at(&self, r: R, icon: Icon, size: f32, ink: u32, turn: f32) {
        use Shape::*;
        let px = size * self.scale as f32;
        let x = r.0 as f32 + (r.2 as f32 - px) / 2.0;
        let y = r.1 as f32 + (r.3 as f32 - px) / 2.0;
        let stroke = (2.3 * self.scale).max(1.4) as f32;
        let draw = |s: &[Shape]| glyph(self.dc, x, y, px, s, ink, stroke);
        match icon {
            Icon::Capture => draw(&[
                Line(&[(4., 9.), (4., 4.), (9., 4.)]),
                Line(&[(15., 4.), (20., 4.), (20., 9.)]),
                Line(&[(20., 15.), (20., 20.), (15., 20.)]),
                Line(&[(9., 20.), (4., 20.), (4., 15.)]),
            ]),
            Icon::Record => draw(&[Ring(12., 12., 9.), Dot(12., 12., 4.)]),
            Icon::Stop => draw(&[Fill(&[(6., 6.), (18., 6.), (18., 18.), (6., 18.)])]),
            Icon::Replay => replay_icon(
                self.dc,
                x + px / 2.0,
                y + px / 2.0,
                px * 9.0 / 24.0,
                ink,
                stroke,
                turn,
            ),
            Icon::Clip => draw(&[
                Line(&[(3., 5.), (21., 5.), (21., 19.), (3., 19.), (3., 5.)]),
                Fill(&[(10., 8.5), (15.5, 12.), (10., 15.5)]),
            ]),
            Icon::Folder => draw(&[Line(&[
                (3., 19.),
                (3., 5.),
                (9., 5.),
                (11.5, 8.),
                (21., 8.),
                (21., 19.),
                (3., 19.),
            ])]),
            Icon::Pen => draw(&[
                Line(&[(4., 20.), (5., 15.5), (16.5, 4.), (20., 7.5), (8.5, 19.), (4., 20.)]),
                Line(&[(13.5, 7.), (17., 10.5)]),
            ]),
            Icon::Arrow => draw(&[
                Line(&[(5., 19.), (19., 5.)]),
                Line(&[(9.5, 5.), (19., 5.), (19., 14.5)]),
            ]),
            Icon::Rect => draw(&[Line(&[(3., 5.), (21., 5.), (21., 19.), (3., 19.), (3., 5.)])]),
            Icon::Text => draw(&[
                Line(&[(5., 8.), (5., 5.), (19., 5.), (19., 8.)]),
                Line(&[(12., 5.), (12., 19.5)]),
                Line(&[(9., 19.5), (15., 19.5)]),
            ]),
            Icon::Image => draw(&[
                Line(&[(3., 4.), (21., 4.), (21., 20.), (3., 20.), (3., 4.)]),
                Ring(8.5, 9., 1.6),
                Line(&[(3., 18.), (9.5, 13.), (13., 16.), (16.5, 12.), (21., 16.5)]),
            ]),
            Icon::Undo | Icon::Redo => {
                let m = |v: f32| if matches!(icon, Icon::Redo) { 24. - v } else { v };
                let head = [(m(8.), 5.), (m(4.), 9.), (m(8.), 13.)];
                let mut tail = vec![(m(4.), 9.), (m(15.), 9.)];
                for i in 1..=12 {
                    let a = (-90.0 + i as f32 * 15.0).to_radians();
                    tail.push((m(15. + 4.75 * a.cos()), 13.75 + 4.75 * a.sin()));
                }
                tail.push((m(9.), 18.5));
                draw(&[Line(&head), Line(&tail)])
            }
            Icon::Minus => draw(&[Line(&[(5., 12.), (19., 12.)])]),
            Icon::Plus => draw(&[
                Line(&[(5., 12.), (19., 12.)]),
                Line(&[(12., 5.), (12., 19.)]),
            ]),

            Icon::Window => draw(&[
                Line(&[(3., 4.), (21., 4.), (21., 20.), (3., 20.), (3., 4.)]),
                Line(&[(3., 9.), (21., 9.)]),
            ]),
            Icon::Exit => draw(&[
                Line(&[(10., 4.), (4., 4.), (4., 20.), (10., 20.)]),
                Line(&[(10., 12.), (20.5, 12.)]),
                Line(&[(16., 7.5), (20.5, 12.), (16., 16.5)]),
            ]),
            Icon::Eraser => draw(&[
                Line(&[(8.5, 20.), (3.5, 15.), (14.5, 4.), (20.5, 10.), (10.5, 20.), (8.5, 20.)]),
                Line(&[(9., 9.5), (15., 15.5)]),
                Line(&[(10.5, 20.), (20.5, 20.)]),
            ]),
            Icon::Trash => draw(&[
                Line(&[(4., 6.5), (20., 6.5)]),
                Line(&[(9., 6.5), (9., 3.5), (15., 3.5), (15., 6.5)]),
                Line(&[(6., 7.5), (7., 20.5), (17., 20.5), (18., 7.5)]),
            ]),
            Icon::Split => draw(&[
                Line(&[(3., 7.), (6., 4.), (9., 7.), (12., 4.)]),
                Line(&[(12., 20.), (15., 17.), (18., 20.), (21., 17.)]),
                Line(&[(4., 20.), (20., 4.)]),
            ]),
            Icon::Wave => {
                let wave: Vec<_> = (0..=24)
                    .map(|i| (2.5 + i as f32 * 19. / 24., 12. - 5.5 * (i as f32 * 15f32.to_radians()).sin()))
                    .collect();
                draw(&[Line(&wave)])
            }
            Icon::Mic => self.mic(r, size, ink, 0., 0),
            Icon::Muted => self.mic(r, size, ink, 1., BG),
            Icon::Search => draw(&[Ring(10.5, 10.5, 6.5), Line(&[(15.5, 15.5), (20.5, 20.5)])]),
            Icon::Alert => draw(&[Line(&[(12., 5.), (12., 13.5)]), Dot(12., 18.8, 1.5)]),
            Icon::Check => draw(&[Line(&[(4., 12.5), (9.5, 18.), (20., 6.5)])]),
        }
    }
    /// Microphone, crossed out in red up to `cut` of the way. `face` is the
    /// colour behind it, which keeps the stroke apart from the drawing.
    unsafe fn mic(&self, r: R, size: f32, ink: u32, cut: f32, face: u32) {
        let px = size * self.scale as f32;
        let x = r.0 as f32 + (r.2 as f32 - px) / 2.0;
        let y = r.1 as f32 + (r.3 as f32 - px) / 2.0;
        let stroke = (2.3 * self.scale).max(1.4) as f32;
        let arc = |cy: f32, rad: f32, from: f32| {
            (0..=12).map(move |i| {
                let a = (from + i as f32 * 15.).to_radians();
                (12. + rad * a.cos(), cy + rad * a.sin())
            })
        };
        let mut head: Vec<_> = arc(6., 3.5, 180.).chain(arc(11., 3.5, 0.)).collect();
        head.push(head[0]);
        let cup: Vec<_> = arc(11., 7.5, 0.).collect();
        let shape = [
            Shape::Fill(&head),
            Shape::Line(&cup),
            Shape::Line(&[(12., 18.5), (12., 21.5)]),
            Shape::Line(&[(8.5, 21.5), (15.5, 21.5)]),
        ];
        glyph(self.dc, x, y, px, &shape, ink, stroke);
        if cut > 0.01 {
            let line = [(3.5, 3.), (lerp(3.5, 20.5, cut), lerp(3., 21., cut))];
            glyph(self.dc, x, y, px, &[Shape::Line(&line)], 0xff00_0000 | face, stroke * 2.1);
            glyph(self.dc, x, y, px, &[Shape::Line(&line)], REC_INK, stroke * 1.1);
        }
    }
    /// Level, switch and choice of the microphone. All of it works during a
    /// recording, unlike the other settings.
    unsafe fn mic_row(&mut self, y: i32, v: &Studio) {
        let (on, fault) = (v.mic.on, v.mic.on && v.mic.fault());
        let r = self.r(LR - 372, y + 6, 44, CTL);
        self.hits.push((MIC, r));
        self.lift(MIC, r);
        let fill = match (on, r.inside(self.mouse)) {
            (true, false) => LIVE_INK,
            (true, true) => mix(LIVE_INK, FG, 0.18) & 0xff_ffff,
            (_, true) => CONTROL_HOVER,
            _ => CONTROL,
        };
        let fill = self.ink(Part::Fill, MIC, fill);
        self.panel(r, RADIUS, fill);
        let ink = self.ink(Part::Ink, MIC, if on { INK } else { FG });
        let cut = self.slide(MIC, !on as u8 as f32);
        self.mic(r, 24., ink, cut, fill);
        self.settle();

        // The meter is not animated here: it changes only when the voice does.
        let lit = if on { v.mic.lights() } else { 0 };
        for i in 0..mic::LIGHTS {
            let c = match (i < lit, i + 2 >= mic::LIGHTS) {
                (false, _) => CONTROL,
                (_, true) => WARN,
                _ => LIVE_INK,
            };
            self.panel(self.r(LR - 511 + i as i32 * 8, y + 15, 5, 18), 2, c);
        }
        let name = v.mic.device.as_ref().map_or(v.s(42), |d| d.1.as_str());
        let ink = match (fault, on) {
            (true, _) => WARN,
            (_, true) => FG,
            _ => MUTED,
        };
        self.select(MICS, LR, y + 6, 320, name, ink);
    }
    unsafe fn surface_btn(&mut self, id: usize, r: R, look: Look) -> u32 {
        self.hits.push((id, r));
        self.lift(id, r);
        let hover = r.inside(self.mouse);
        let (bg, ink) = match look {
            Look::Primary | Look::On => (Some(if hover { ACCENT_HOVER } else { ACCENT }), FG),
            Look::Normal => (Some(if hover { CONTROL_HOVER } else { CONTROL }), FG),
            Look::Quiet => (hover.then_some(CONTROL), if hover { FG } else { SOFT }),
            Look::Bare => (None, FG),
            Look::Danger => (Some(if hover { 0xf23b54 } else { 0xdc1f38 }), FG),
        };
        self.face = self.tint(Part::Fill, id, bg.map_or(CONTROL, |c| 0xff00_0000 | c));
        round_argb(self.dc, r, self.u(RADIUS), self.face, 0);
        self.ink(Part::Ink, id, ink)
    }
    /// Label of a button, replaced by a check mark for a moment after it worked.
    unsafe fn caption(&mut self, id: usize, r: R, s: &str, bold: bool, ink: u32) {
        let mut ink = ink;
        if let Some(t) = self.stage.motion.pulse((Part::Done, id)) {
            let ms = t * 1300.;
            if ms < 1180. {
                let gone = (1180. - ms) / 100.;
                self.check(r, Curve::Out.at(ms / 320.), mix(self.face, ink, gone));
                return;
            }
            ink = mix(self.face, ink, (ms - 1180.) / 120.);
        }
        label(self.dc, r, s, self.u(BODY), bold, ink, true);
    }
    unsafe fn btn(&mut self, id: usize, x: i32, y: i32, w: i32, h: i32, s: &str, look: Look) {
        let r = self.r(x, y, w, h);
        let ink = self.surface_btn(id, r, look);
        let strong = matches!(look, Look::Primary | Look::Danger);
        self.caption(id, r, s, strong, ink);
        self.settle();
    }
    unsafe fn icon_btn(&mut self, id: usize, x: i32, y: i32, w: i32, h: i32, i: Icon, on: bool, live: bool) {
        let r = self.r(x, y, w, h);
        let ink = self.surface_btn(id, r, if on { Look::Bare } else { Look::Quiet });
        let ink = if live { ink } else { FAINT };
        let ink = self.ink(Part::Extra, id, ink);
        self.icon(r, i, 22, ink);
        self.settle();
    }
    /// Right-anchored drop-down: value on the left, chevron on the right.
    unsafe fn select(&mut self, id: usize, right: i32, y: i32, w: i32, s: &str, ink: u32) {
        let x = right - w;
        self.surface_btn(id, self.r(x, y, w, CTL), Look::Normal);
        self.text(x + 14, y, w - 44, CTL, s, BODY, false, ink);
        self.chevron(id, self.r(right - 32, y, 20, CTL), 14);
        self.settle();
    }
    /// Two-way choice. Only the unselected half reacts, because the action toggles.
    unsafe fn segments(&mut self, id: usize, y: i32, w: i32, names: [&str; 2], sel: usize, ink: u32) {
        let x = LR - w * 2;
        let all = self.r(x, y, w * 2, CTL);
        self.lift(id, all);
        self.panel(all, RADIUS, WELL);
        // The pill travels to the chosen side.
        let at = self.slide(id, sel as f32);
        let (half, inset) = (self.u(w) as f32, self.u(3) as f32);
        let pill = (
            all.0 as f32 + half * at + inset,
            all.1 as f32 + inset,
            half - inset * 2.,
            all.3 as f32 - inset * 2.,
        );
        // Locked while a session runs: neutral instead of blue.
        let fill = self.ink(Part::Fill, id, if ink == FG { ACCENT } else { CONTROL });
        self.blob(pill, self.u(RADIUS - 3) as f32, fill);
        for (i, name) in names.into_iter().enumerate() {
            let r = self.r(x + w * i as i32, y, w, CTL);
            let c = if i == sel {
                ink
            } else {
                self.hits.push((id, r));
                if r.inside(self.mouse) { FG } else { MUTED }
            };
            let c = self.ink([Part::Ink, Part::Extra][i], id, c);
            label(self.dc, r, name, self.u(BODY), false, c, true);
        }
        self.settle();
    }
    unsafe fn stepper(&mut self, ids: [usize; 3], x: i32, y: i32, w: i32, s: &str, menu: bool, ink: u32) {
        self.panel(self.r(x, y, w, CTL), RADIUS, CONTROL);
        for (id, bx, bw) in [(ids[0], x, 36), (ids[1], x + 36, w - 72), (ids[2], x + w - 36, 36)] {
            let r = self.r(bx, y, bw, CTL);
            let hover = id != FONT_PX && r.inside(self.mouse);
            if id != FONT_PX {
                self.hits.push((id, r));
            }
            self.lift(id, r);
            let alpha = if hover { 0xff00_0000 } else { 0 };
            let fill = self.tint(Part::Fill, id, alpha | CONTROL_HOVER);
            round_argb(self.dc, r, self.u(RADIUS), fill, 0);
            let c = self.ink(Part::Ink, id, if hover { FG } else { SOFT });
            if id == ids[0] {
                self.icon(r, Icon::Minus, 16, c);
            } else if id == ids[2] {
                self.icon(r, Icon::Plus, 16, c);
            } else if menu {
                self.text(bx + 8, y, bw - 30, CTL, s, BODY, false, ink);
                self.chevron(id, self.r(bx + bw - 22, y, 18, CTL), 13);
            } else {
                label(self.dc, r, s, self.u(BODY), false, ink, true);
            }
            self.settle();
        }
    }
    /// Filled group of `rows` settings. Returns the top of the first row.
    unsafe fn section(&self, y: i32, rows: i32, title: &str, note: &str, ink: u32) -> i32 {
        self.panel(self.r(PX, y, PW, HEAD + rows * ROW + 6), 16, PANEL);
        self.text(LX, y + 8, 260, 34, title, 19, true, FG);
        let from = LX + self.width(title, 19, true) + 20;
        self.text_right(from, y + 9, LR - from, 34, note, SMALL, ink);
        y + HEAD
    }
    /// Setting row: name on the left (click for help), control drawn by the caller.
    unsafe fn row(&mut self, y: i32, name: &str, help: Option<usize>, line: bool) {
        let w = self.width(name, BODY, false);
        let mut ink = SOFT;
        if let Some(i) = help {
            let id = HELP_BASE + i;
            let area = self.r(LX, y, w + 34, ROW);
            self.hits.push((id, area));
            let hover = area.inside(self.mouse);
            ink = self.ink(Part::Ink, id, if hover { FG } else { SOFT });
            let dot = self.r(LX + w + 10, y + (ROW - 20) / 2, 20, 20);
            self.lift(id, dot);
            let fill = self.ink(Part::Fill, id, if hover { ACCENT } else { CONTROL });
            self.panel(dot, 10, fill);
            let mark = self.ink(Part::Extra, id, if hover { FG } else { MUTED });
            label(self.dc, dot, "?", self.u(SMALL), false, mark, true);
            self.settle();
        }
        self.text(LX, y, w + 4, ROW, name, BODY, false, ink);
        if line {
            self.hline(LX, y + ROW, LR - LX);
        }
    }
    /// Rail action: the whole tile runs it, the shortcut on the right edits it.
    /// The tile floods with its own colour while the function is running.
    unsafe fn action_row(&mut self, i: usize, y: i32, a: &App) {
        const TH: i32 = 64;
        let v = &a.studio;
        let id = [REC, REPLAY, CLIP][i];
        let r = self.r(RX, y, RW, TH);
        self.hits.push((id, r));

        let keys = v.shortcut(i).replace(" + ", "+");
        let chip_w = self.width(&keys, SMALL, false) + 20;
        let chip = self.r(RX + RW - chip_w - 14, y + 17, chip_w, 30);
        self.hits.push((EDIT_KEY + i, chip));
        let on_chip = chip.inside(self.mouse);
        let hover = r.inside(self.mouse) && !on_chip;

        let (icon, color, live) = match i {
            0 => (if v.rec { Icon::Stop } else { Icon::Record }, REC_INK, v.rec),
            1 => (Icon::Replay, LIVE_INK, v.replay),
            _ => (Icon::Clip, WARN, false),
        };
        // A clip needs the replay buffer, so it stays dim until replay is on.
        let off = i == 2 && !v.replay;
        self.lift(id, r);
        let bg = self.ink(Part::Fill, id, if hover { CONTROL } else { TILE });
        self.panel(r, 14, bg);
        let block = self.r(RX + 12, y + 12, 40, 40);
        let block_bg = self.ink(Part::Extra, id, if off { CONTROL } else { color });

        // The colour floods the tile from the icon, and drains back into it.
        let m = &mut self.stage.motion;
        let flash = m.pulse((Part::Flash, id));
        let ms = if live { 380. } else { 260. };
        let on = m.to((Part::Live, id), live as u8 as f32, ms, Curve::Out);
        // A saved clip lights the whole tile once and fades.
        let lit = flash.map_or(on, |t| 1. - Curve::Ease.at(t));
        let flood = if flash.is_some() || m.reduced { 1. } else { on };
        let side = |a: i32, b: i32| lerp(a as f32, b as f32, flood);
        let area = (side(block.0, r.0), side(block.1, r.1), side(block.2, r.2), side(block.3, r.3));
        let radius = lerp(10., 14., flood) * self.scale as f32;
        let fades = flash.is_some() || self.stage.motion.reduced;
        let title_ink = if off { MUTED } else { FG };
        let title_w = RW - chip_w - 14 - 64 - 8;
        let title = v.title(id);
        self.text(RX + 64, y, title_w, TH, title, 16, true, title_ink);
        if lit > 0.001 {
            let c = if fades { mix(bg, 0xff00_0000 | color, lit) } else { 0xff00_0000 | color };
            self.blob(area, radius, c);
            // Where the flood has passed, the same words are black.
            let ink = if fades { mix(title_ink, INK, lit) } else { INK };
            let saved = SaveDC(self.dc);
            IntersectClipRect(self.dc, r.0, r.1, (area.0 + area.2) as i32, r.1 + r.3);
            self.text(RX + 64, y, title_w, TH, title, 16, true, ink);
            RestoreDC(self.dc, saved);
        }
        let block_bg = mix(block_bg, 0xff00_0000 | INK, lit);
        self.panel(block, 10, block_bg);
        let idle_ink = self.ink(Part::Ink, id, if off { MUTED } else { INK });
        let icon_ink = mix(idle_ink, 0xff00_0000 | color, lit);
        if i == 0 {
            // Record and stop swap places instead of blinking.
            let faded = |a: f32| icon_ink & 0xff_ffff | ((a * 255.).clamp(1., 255.) as u32) << 24;
            if on < 1. {
                self.icon_at(block, Icon::Record, 24. * lerp(1., 0.6, on), faded(1. - on), 0.);
            }
            if on > 0. {
                self.icon_at(block, Icon::Stop, 24. * lerp(0.6, 1., on), faded(on), 0.);
            }
        } else {
            // Replay winds back one turn when it starts.
            let key = (Part::Spin, id);
            let turn = self.stage.motion.to(key, live as u8 as f32, 560., Curve::InOut);
            let pop = flash.map_or(0., |t| (t * std::f32::consts::PI).sin() * 4.);
            self.icon_at(block, icon, 24. + pop, icon_ink, -360. * turn);
        }

        let chip_id = EDIT_KEY + i;
        self.lift(chip_id, chip);
        let fill = self.ink(Part::Fill, chip_id, if on_chip { CONTROL_HOVER } else { INK });
        self.panel(chip, 8, fill);
        let ink = if !v.hot.active(i) {
            WARN
        } else if on_chip {
            FG
        } else {
            SOFT
        };
        label(self.dc, chip, &keys, self.u(SMALL), false, ink, true);
        self.settle();
        self.settle();
    }
    /// Clock in fixed-width cells, so it does not shift as digits change.
    unsafe fn clock(&self, x: i32, y: i32, size: i32, s: &str) {
        let cell = self.width("0", size, true);
        let mut at = x;
        for c in s.chars() {
            let w = if c == ':' { cell / 2 } else { cell };
            let r = self.r(at - 4, y, w + 8, size + 8);
            label(self.dc, r, c.encode_utf8(&mut [0; 4]), self.u(size), true, FG, true);
            at += w;
        }
    }
    unsafe fn rail(&mut self, a: &App) {
        let dc = self.dc;
        let v = &a.studio;

        let icon = LoadImageW(
            GetModuleHandleW(null()),
            1usize as _,
            IMAGE_ICON,
            self.u(44),
            self.u(44),
            LR_SHARED,
        );
        let icon = if icon.is_null() { app_icon() } else { icon };
        DrawIconEx(dc, self.u(RX), self.u(20), icon, self.u(44), self.u(44), 0, null_mut(), DI_NORMAL);
        self.text(RX + 56, 20, 220, 44, "Suite Print", 24, true, FG);
        self.text_right(RX + RW - 60, 22, 60, 44, "2.2.0", SMALL, MUTED);

        // Capture is what the app is for, so it is the only tile always lit.
        let r = self.r(RX, 84, RW, 76);
        self.hits.push((13, r));
        self.lift(13, r);
        let hover = r.inside(self.mouse);
        let fill = self.ink(Part::Fill, 13, if hover { ACCENT_HOVER } else { ACCENT });
        self.panel(r, 14, fill);
        // The viewfinder opens a little under the mouse.
        let key = (Part::Grow, 13);
        let grow = self.stage.motion.to(key, hover as u8 as f32, 200., Curve::Out);
        self.icon_at(self.r(RX + 12, 84, 40, 76), Icon::Capture, 30. + 4. * grow, FG, 0.);
        let keys = combo(a.cfg.mods, a.cfg.key).replace(" + ", "+");
        let keys_w = self.width(&keys, SMALL, false) + 4;
        self.text(RX + 64, 84, RW - 64 - keys_w - 28, 76, a.cfg.s(4), 18, true, FG);
        self.text_right(RX + RW - 20 - keys_w, 84, keys_w, 76, &keys, SMALL, FG);
        self.settle();

        for i in 0..3 {
            self.action_row(i, 172 + i as i32 * 74, a);
        }

        // Live readout: only present while something is running.
        let mut y = 408;
        let busy = v.stopping || v.running.is_some() && !v.ready;
        // A block that is not on screen starts over the next time it appears.
        let shown = [v.rec && !busy, v.replay && !busy, busy];
        self.stage.motion.forget(|(part, i)| {
            part == Part::Show && !shown[i]
                || part == Part::Place && i == REPLAY && !shown[1]
        });
        if busy {
            let block = self.appear(2, self.r(RX, y, RW, 30));
            self.text(RX, y, RW, 24, &v.state(), BODY, false, SOFT);
            self.appeared(block);
            y += 36;
        } else {
            if v.rec {
                let block = self.appear(0, self.r(RX, y, RW, 96));
                let secs = v.start.elapsed().as_secs();
                let time = if secs >= 3600 {
                    format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
                } else {
                    format!("{:02}:{:02}", secs / 60, secs % 60)
                };
                self.text(RX, y, RW, 22, v.s(17), BODY, true, REC_INK);
                self.clock(RX, y + 22, 60, &time);
                self.appeared(block);
                y += 106;
            }
            if v.replay {
                // Slides when the recording clock comes or goes above it.
                let key = (Part::Place, REPLAY);
                let y = self.stage.motion.to(key, y as f32, 240., Curve::InOut).round() as i32;
                let block = self.appear(1, self.r(RX, y, RW, 50));
                // No bar and no counter: the buffer always holds the latest
                // seconds, so a clip can be saved at any time.
                self.text(RX, y, RW, 22, v.s(33), BODY, true, LIVE_INK);
                let keeps = TEXT[17][v.lang].replace("{}", &v.cfg.seconds.to_string());
                self.text(RX, y + 24, RW, 22, &keeps, BODY, false, SOFT);
                self.appeared(block);
            }
            if v.replay {
                y += 64;
            }
        }
        let note = if !v.note.is_empty() && v.note != v.state() {
            v.note.as_str()
        } else if v.replay || v.rec || busy {
            ""
        } else {
            v.s(18)
        };
        let ink = if v.bad { REC_INK } else { MUTED };
        let foot = H - GAP - 44;
        wrap_label(dc, self.r(RX, y, RW, (foot - 64 - y).max(20)), note, self.u(BODY), false, ink);

        let half = (RW - 10) / 2;
        for (id, x, s) in [(49, RX, a.cfg.s(49)), (FOLDER, RX + half + 10, v.s(5))] {
            let r = self.r(x, foot - 54, half, 44);
            let ink = self.surface_btn(id, r, Look::Normal);
            self.icon(self.r(x + 14, foot - 54, 22, 44), Icon::Folder, 20, FG);
            self.text(x + 46, foot - 54, half - 52, 44, s, BODY, false, ink);
            self.settle();
        }
        self.btn(12, RX, foot, RW, 44, a.cfg.s(5), Look::Normal);
    }
    unsafe fn settings(&mut self, a: &App) {
        let s = |i| a.cfg.s(i);
        let v = &a.studio;
        let l = |i: usize| TEXT[i][v.lang];
        let c = &v.cfg;

        fill(self.dc, R(0, 0, self.w, self.h), BG);
        self.rail(a);

        // Screen capture
        let mut y = self.section(GAP, 3, v.s(26), &a.status, if a.error { WARN } else { MUTED });
        self.row(y, s(1), Some(7), true);
        let changed = (a.mods, a.key) != (a.cfg.mods, a.cfg.key);
        let save_w = (self.width(s(3), BODY, true) + 32).max(88);
        let mut x = LR - save_w;
        let look = if changed { Look::Primary } else { Look::Normal };
        self.btn(9, x, y + 6, save_w, CTL, s(3), look);
        x -= 8;
        self.select(8, x, y + 6, 100, &key_name(a.key), FG);
        x -= 100 + 8;
        for (name, flag, w) in [("Shift", 4u32, 60), ("Alt", 1, 48), ("Ctrl", 2, 54)] {
            x -= w;
            let on = a.mods & flag != 0;
            let r = self.r(x, y + 6, w, CTL);
            let id = flag as usize;
            let ink = self.surface_btn(id, r, if on { Look::On } else { Look::Normal });
            let ink = self.ink(Part::Extra, id, if on { ink } else { MUTED });
            label(self.dc, r, name, self.u(BODY), false, ink, true);
            self.settle();
            x -= 4;
        }
        y += ROW;
        self.row(y, s(60), Some(8), true);
        let delay = if a.cfg.delay == 0 {
            s(61).to_string()
        } else {
            format!("{} s", a.cfg.delay)
        };
        self.select(10, LR, y + 6, 170, &delay, FG);
        y += ROW;
        self.row(y, s(48), Some(9), false);
        let area = self.r(LR - 56, y, 60, ROW);
        self.hits.push((11, area));
        let on = !a.cfg.quick;
        let track = match (on, area.inside(self.mouse)) {
            (true, false) => ACCENT,
            (true, true) => ACCENT_HOVER,
            (false, true) => FAINT,
            _ => CONTROL_HOVER,
        };
        let box_ = self.r(LR - 50, y + 10, 50, 28);
        self.lift(11, box_);
        let track = self.ink(Part::Fill, 11, track);
        self.panel(box_, 14, track);
        let (at, k) = (self.slide(11, on as u8 as f32), self.scale as f32);
        let x = lerp((LR - 47) as f32, (LR - 25) as f32, at) * k;
        let knob = (x, box_.1 as f32 + 3. * k, 22. * k, 22. * k);
        self.blob(knob, 11. * k, 0xff00_0000 | FG);
        self.settle();
        y += ROW + 6 + 12;

        // Video. Values dim while a session runs because they are locked.
        let ink = if v.running.is_some() { MUTED } else { FG };
        y = self.section(y, 5, l(7), v.s(24), MUTED);
        self.row(y, l(0), Some(0), true);
        self.select(SIZE, LR, y + 6, 170, &c.res_label(), ink);
        y += ROW;
        self.row(y, l(1), Some(1), true);
        self.segments(FPS, y + 6, 85, ["30", "60"], (c.fps != 30) as usize, ink);
        y += ROW;
        self.row(y, l(2), Some(2), true);
        self.select(RATE, LR, y + 6, 170, &format!("{} Mb/s", c.rate), ink);
        y += ROW;
        self.row(y, l(3), Some(3), true);
        // Only one format: it plays everywhere, and Windows has no HEVC decoder.
        let format = gpu::found().map_or("H.264".into(), |k| format!("H.264 · {}", k.name()));
        // The processor works, but it takes speed from the game.
        let tone = if gpu::found() == Some(gpu::Kind::Cpu) { WARN } else { ink };
        self.text_right(LR - 260, y, 260, ROW, &format, BODY, tone);
        y += ROW;
        self.row(y, l(4), Some(4), false);
        self.segments(RC, y + 6, 85, ["CBR", "VBR"], c.vbr as usize, ink);
        y += ROW + 6 + 12;

        // Audio
        y = self.section(y, 3, l(6), v.s(if c.game { 29 } else { 28 }), MUTED);
        self.row(y, v.s(8), Some(5), true);
        self.segments(AUDIO, y + 6, 160, [v.s(9), v.s(10)], c.game as usize, ink);
        y += ROW;
        self.row(y, l(5), None, true);
        let who = match (&v.target, c.game) {
            (_, false) => v.s(25),
            (Some((_, n)), _) => n.as_str(),
            _ => v.s(11),
        };
        self.select(GAME, LR, y + 6, 320, who, if c.game { ink } else { MUTED });
        y += ROW;
        self.row(y, v.s(41), Some(10), false);
        self.mic_row(y, v);
        y += ROW + 6 + 12;

        // Replay
        let (ram, disk) = c.estimate_mb();
        let cost = format!("~{ram} MB RAM, ~{disk} MB/min");
        y = self.section(y, 1, names(1, v.lang), &cost, MUTED);
        self.row(y, v.s(12), Some(6), false);
        let len = format!("{} s", c.seconds);
        self.stepper([LESS, LENGTH, MORE], LR - 170, y + 6, 170, &len, true, ink);

        if v.hot.draft.is_some() {
            self.shortcut_editor(a);
        }
    }
    unsafe fn shortcut_editor(&mut self, a: &App) {
        let v = &a.studio;
        let s = |i| a.cfg.s(i);
        let Some(d) = &v.hot.draft else { return };
        self.hits.clear();
        self.mouse = if a.popup.is_none() && a.dialog.is_none() { a.mouse } else { (-1, -1) };
        let v_in = self.layer(SHEET, true);
        self.shade((190. * v_in) as u8);
        let (w, h) = (500, 340);
        let (x, y) = ((W - w) / 2, (H - h) / 2);
        let r = self.r(x, y, w, h);
        let sheet = r;
        let under = if v_in < 1. { grab(self.dc, r) } else { None };
        round_argb(self.dc, r, self.u(18), 0xff00_0000 | PANEL, EDGE);
        let title = format!("{}: {}", s(6), names(d.index, v.lang));
        self.text(x + 24, y + 20, w - 48, 32, &title, 20, true, FG);
        self.text(x + 24, y + 54, w - 48, 24, names(3, v.lang), BODY, false, SOFT);

        // The combination as key caps, the way it is pressed.
        let b = d.binding;
        let text = b.text();
        let caps: Vec<&str> = text.split(" + ").collect();
        let widths: Vec<i32> = caps
            .iter()
            .map(|k| (self.width(k, 20, true) + 32).max(54))
            .collect();
        let mut cx = x + (w - widths.iter().sum::<i32>() - 10 * (caps.len() as i32 - 1)) / 2;
        // Keys go down when the combination changes and come back up.
        let motion = &self.stage.motion;
        let down = motion.pulse((Part::Cap, 0)).filter(|_| !motion.reduced);
        let sink = down.map_or(0, |t| self.u(4) - (Curve::Out.at(t) * self.u(4) as f32).round() as i32);
        for (cap, cw) in caps.iter().zip(&widths) {
            let r = self.r(cx, y + 98, *cw, 54);
            self.panel(R(r.0, r.1 + self.u(4), r.2, r.3), 12, INK);
            let r = R(r.0, r.1 + sink, r.2, r.3);
            self.panel(r, 12, CONTROL_HOVER);
            label(self.dc, r, cap, self.u(20), true, FG, true);
            cx += cw + 10;
        }
        let error = self.r(x + 24, y + 164, w - 48, 24);
        label(self.dc, error, &d.error, self.u(SMALL), false, WARN, true);

        let mut bx = x + 24;
        for (id, name, flag) in [
            (KEY_CTRL, "Ctrl", MOD_CONTROL),
            (KEY_ALT, "Alt", MOD_ALT),
            (KEY_SHIFT, "Shift", MOD_SHIFT),
        ] {
            let on = b.mods & flag != 0;
            self.btn(id, bx, y + 200, 76, 40, name, if on { Look::On } else { Look::Normal });
            bx += 84;
        }
        let right = x + w - 24;
        self.select(KEY_MENU, right, y + 202, right - bx, &key_name(b.key), FG);

        self.hline(x + 24, y + 260, w - 48);
        let default_w = self.width(names(4, v.lang), BODY, false) + 28;
        self.btn(KEY_DEFAULT, x + 14, y + 280, default_w, 40, names(4, v.lang), Look::Quiet);
        self.btn(KEY_CANCEL, right - 140 - 10 - 116, y + 280, 116, 40, s(39), Look::Normal);
        self.btn(KEY_SAVE, right - 140, y + 280, 140, 40, s(3), Look::Primary);
        self.raise(SHEET, sheet, under, self.u(17), (0.5, 0.5), v_in);
    }
    unsafe fn selection(&mut self, a: &App) {
        let Some(shot) = &a.shot else { return };
        let dc = self.dc;
        let view = R(0, 0, self.w, self.h);
        let r = a.selection();
        let chosen = r.2 > 0 && r.3 > 0;
        // The dimmed screen is prepared once; dragging only copies pixels.
        let key = (shot.dc as usize, view, R::default());
        if self.stage.canvas.as_ref().is_none_or(|c| c.0 != key) {
            self.stage.canvas = Surface::new(self.w, self.h).map(|mut s| {
                shot.draw(s.dc, view);
                s.dim(130);
                (key, s)
            });
        }
        match &self.stage.canvas {
            Some((_, s)) => s.draw(dc, view),
            None => shot.draw(dc, view),
        }
        if chosen {
            let saved = SaveDC(dc);
            IntersectClipRect(dc, r.0, r.1, r.0 + r.2, r.1 + r.3);
            shot.draw(dc, view);
            RestoreDC(dc, saved);
            // Dark outline under the white one keeps it visible on any image.
            border(dc, R(r.0 - 1, r.1 - 1, r.2 + 2, r.3 + 2), INK);
            border(dc, r, 0xffffff);
            let arm = self.u(22).min(r.2 / 3).min(r.3 / 3);
            let t = self.u(5).max(3);
            if arm > t {
                let (x2, y2) = (r.0 + r.2, r.1 + r.3);
                for (x, y) in [
                    (r.0 - t, r.1 - t),
                    (x2 - arm, r.1 - t),
                    (r.0 - t, y2),
                    (x2 - arm, y2),
                ] {
                    fill(dc, R(x, y, arm + t, t), 0xffffff);
                }
                for (x, y) in [
                    (r.0 - t, r.1 - t),
                    (x2, r.1 - t),
                    (r.0 - t, y2 - arm),
                    (x2, y2 - arm),
                ] {
                    fill(dc, R(x, y, t, arm + t), 0xffffff);
                }
            }
            let crop = r.source(view, shot.w, shot.h);
            let size = format!("{} × {}", crop.2, crop.3);
            let tw = self.u(self.width(&size, BODY, true) + 24);
            let th = self.u(32);
            let above = r.1 - th - self.u(10);
            let tag = R(
                r.0.min(self.w - tw - self.u(6)).max(self.u(4)),
                if above >= self.u(6) { above } else { r.1 + self.u(8) },
                tw,
                th,
            );
            self.panel(tag, RADIUS, ACCENT);
            label(dc, tag, &size, self.u(BODY), true, 0xffffff, true);
        } else {
            let (main, extra) = (a.cfg.s(15), a.cfg.s(59));
            let (mw, ew) = (self.width(main, 17, true), self.width(extra, BODY, false));
            let ww = self.u(mw + ew + 68).min(self.w - 16);
            let hint = R((self.w - ww) / 2, self.u(28), ww, self.u(54));
            self.panel(hint, 16, INK);
            let left = R(hint.0 + self.u(24), hint.1, self.u(mw + 4), hint.3);
            label(dc, left, main, self.u(17), true, 0xffffff, false);
            let from = left.0 + left.2 + self.u(16);
            let right = R(from, hint.1, hint.0 + hint.2 - from - self.u(16), hint.3);
            label(dc, right, extra, self.u(BODY), false, SOFT, false);
        }
    }
    unsafe fn editor(&mut self, a: &App, d: &Doc) {
        let dc = self.dc;
        let s = |i| a.cfg.s(i);
        let l = |i: usize| TEXT[i][a.cfg.lang];
        let w = (self.w as f64 / self.scale) as i32;
        let h = (self.h as f64 / self.scale) as i32;

        fill(dc, R(0, 0, self.w, self.h), BG);
        fill(dc, self.r(0, 0, w + 2, ED_TOP), PANEL);
        let foot = h - 58;
        fill(dc, self.r(0, foot, w + 2, 62), PANEL);

        // Top bar: tools, history, output.
        let mut tips: Vec<(usize, String)> = vec![];
        let mut x = 14;
        let tools = [
            (20, 19, Tool::Pen, Icon::Pen),
            (21, 50, Tool::Arrow, Icon::Arrow),
            (22, 51, Tool::Box, Icon::Rect),
            (ERASER, 0, Tool::Eraser, Icon::Eraser),
            (24, 20, Tool::Text, Icon::Text),
            (25, 21, Tool::Image, Icon::Image),
        ];
        if let Some(i) = tools.iter().position(|t| t.2 == d.tool) {
            // One pill slides from tool to tool.
            let (at, k) = (self.slide(20, i as f32), self.scale as f32);
            let pill = ((14. + 52. * at) * k, 10. * k, 46. * k, 44. * k);
            self.blob(pill, self.u(RADIUS) as f32, 0xff00_0000 | ACCENT);
        }
        for (id, n, t, icon) in tools {
            self.icon_btn(id, x, 10, 46, 44, icon, t == d.tool, true);
            let name = if id == ERASER { l(19) } else { s(n) };
            let key = match t {
                Tool::Pen => "  P",
                Tool::Arrow => "  A",
                Tool::Box => "  R",
                Tool::Eraser => "  E",
                Tool::Text => "  T",
                _ => "",
            };
            tips.push((id, format!("{name}{key}")));
            x += 52;
        }
        x += 8;
        fill(dc, self.r(x, 20, 2, 24), CONTROL_HOVER);
        x += 13;
        for (id, n, icon, redo, key) in [
            (28, 55, Icon::Undo, false, "Ctrl+Z"),
            (29, 56, Icon::Redo, true, "Ctrl+Y"),
        ] {
            self.icon_btn(id, x, 10, 46, 44, icon, false, d.can(redo));
            tips.push((id, format!("{}  {key}", s(n))));
            x += 52;
        }
        let save_w = self.width(s(23), BODY, true) + 36;
        let copy_w = self.width(s(53), BODY, false) + 36;
        self.btn(27, w - 14 - save_w, 11, save_w, 42, s(23), Look::Primary);
        self.btn(26, w - 24 - save_w - copy_w, 11, copy_w, 42, s(53), Look::Normal);
        tips.push((27, "Ctrl+S".into()));
        tips.push((26, "Ctrl+C".into()));

        // Canvas
        let area = a.area();
        let v = d.view(area);
        let band = R(0, area.1 - 6, self.w, area.3 + 12);
        let key = (d.rev, v, band);
        let float = self.float(d, v, band);
        if float.is_some() {
            // Drawn after the clip is set.
        } else if self.stage.canvas.as_ref().is_none_or(|c| c.0 != key) {
            // Scaling a whole screenshot is slow, so do it only when it changes.
            let old = self.stage.canvas.take().map(|c| c.1);
            let old = old.filter(|s| (s.w, s.h) == (band.2, band.3));
            if let Some(s) = old.or_else(|| Surface::new(band.2, band.3)) {
                fill(s.dc, R(0, 0, band.2, band.3), BG);
                d.composed.draw(s.dc, R(v.0, v.1 - band.1, v.2, v.3));
                self.stage.canvas = Some((key, s));
            }
        }
        let fresh = self.choose(d);
        let saved = SaveDC(dc);
        IntersectClipRect(dc, 0, band.1, self.w, band.1 + band.3);
        if let Some((mark, lift, alpha)) = &float {
            self.moving(d, mark, v, band, *lift, *alpha);
            self.guides(d, v, band);
            self.let_go(d, v);
            if d.selected.is_some() {
                self.glow(d, mark, v, fresh);
                self.handles(d, mark, v, *lift, *alpha, fresh);
            }
        } else {
            match &self.stage.canvas {
                Some((_, s)) => s.draw(dc, band),
                None => d.composed.draw(dc, v),
            }
            self.guides(d, v, band);
            self.let_go(d, v);
            if let Some(m) = d.selected.and_then(|i| d.layers.get(i)) {
                self.glow(d, m, v, fresh);
                self.handles(d, m, v, 0., 1., fresh);
            }
        }
        if d.tool == Tool::Eraser && area.inside(self.mouse) && v.inside(self.mouse) {
            // Dark under white, to be seen over anything.
            let r = (d.rubber as f32 / 2. * v.2 as f32 / d.base.w as f32).max(2.);
            let (x, y) = (self.mouse.0 as f32, self.mouse.1 as f32);
            let ring = [Shape::Ring(0., 0., r)];
            glyph(dc, x, y, 24., &ring, 0xa000_0000 | INK, 3.2 * self.scale as f32);
            glyph(dc, x, y, 24., &ring, FG, 1.5 * self.scale as f32);
        }
        RestoreDC(dc, saved);
        self.badge(d, area, l(15));

        // One line of guidance between the canvas and the bottom bar.
        let image = d
            .selected
            .and_then(|i| d.layers.get(i))
            .is_some_and(|m| m.tool == Tool::Image);
        let hint = if !a.notice.is_empty() {
            a.notice.as_str()
        } else if matches!(d.moving(), Some(DragKind::Move | DragKind::Rotate)) {
            l(16)
        } else if image {
            l(10)
        } else {
            match d.tool {
                Tool::Text => s(if d.selected.is_some() { 32 } else { 29 }),
                Tool::Image => "",
                Tool::Eraser => l(36),
                _ if d.joined() => l(39),
                _ => l(if d.selected.is_some() { 35 } else { 37 }),
            }
        };
        let ink = if a.notice.is_empty() { MUTED } else { FG };
        label(dc, self.r(16, foot - 28, w - 32, 24), hint, self.u(SMALL), false, ink, true);

        // Bottom bar: properties of the current tool, then zoom.
        let y = foot + 11;
        let mut x = 14;
        self.remove_btn(y, l(18), d.tool == Tool::Image, image && d.tool == Tool::Image, &mut tips);
        if !matches!(d.tool, Tool::Image | Tool::Eraser) {
            for (i, c) in SWATCHES.iter().enumerate() {
                let cell = self.r(x, y, 32, CTL);
                self.hits.push((70 + i, cell));
                let on = d.ink == *c;
                self.lift(70 + i, cell);
                // The ring grows out of the colour it selects.
                let wide = on || cell.inside(self.mouse);
                let key = (Part::Grow, 70 + i);
                let t = self.stage.motion.to(key, wide as u8 as f32, 180., Curve::Out);
                let ring = self.ink(Part::Fill, 70 + i, if on { FG } else { FAINT });
                if t > 0.01 {
                    let k = self.scale as f32;
                    let (mx, my) = ((x + 16) as f32 * k, (y + 18) as f32 * k);
                    let disc = |r: f32| (mx - r * k, my - r * k, r * 2. * k, r * 2. * k);
                    let r = lerp(9., 15., t);
                    self.blob(disc(r), r * k, ring);
                    self.blob(disc(r - 3.), (r - 3.) * k, 0xff00_0000 | PANEL);
                }
                round_argb(dc, self.r(x + 6, y + 8, 20, 20), self.u(10), 0xff00_0000 | *c, 0x50ff_ffff);
                self.settle();
                x += 32;
            }
            x += 6;
            let color_w = self.width(s(22), BODY, false) + 52;
            let r = self.r(x, y, color_w, CTL);
            self.surface_btn(30, r, Look::Normal);
            let dot = self.r(x + 11, y + 9, 18, 18);
            round_argb(dc, dot, self.u(9), 0xff00_0000 | d.ink, 0x66ff_ffff);
            self.text(x + 38, y, color_w - 42, CTL, s(22), BODY, false, FG);
            self.settle();
            tips.push((30, l(11).into()));
            x += color_w + 8;
        }
        if d.tool.draws() {
            let name = match d.tool {
                Tool::Pen => s(24 + d.style),
                Tool::Arrow => l(29 + d.style.min(2)),
                _ => l(32 + d.style.min(2)),
            };
            self.select(31, x + 138, y, 138, name, FG);
            tips.push((31, l(38).into()));
            x += 146;
        } else if d.tool == Tool::Eraser {
            self.select(RUBBER, x + 230, y, 230, l(27 + d.whole as usize), FG);
            x += 238;
        }
        let mut ball = None;
        if d.tool.draws() || d.tool == Tool::Eraser {
            // Longer where there is room.
            let wide = (148 + w - 890).clamp(148, 240);
            ball = Some(self.size_bar(d, self.r(x, y, wide, CTL)));
            tips.push((SIZE_BAR, s(17).into()));
            x += wide + 8;
            if d.tool == Tool::Pen && d.selected.is_none() {
                // The wave stands for the name, which the tooltip gives in full.
                self.surface_btn(SMOOTHING, self.r(x, y, 126, CTL), Look::Normal);
                self.icon(self.r(x + 9, y, 20, CTL), Icon::Wave, 18, FG);
                self.text(x + 35, y, 66, CTL, l(23 + d.smoothing), BODY, false, FG);
                self.chevron(SMOOTHING, self.r(x + 102, y, 18, CTL), 13);
                self.settle();
                tips.push((SMOOTHING, l(22).into()));
            }
        } else if d.tool == Tool::Text {
            self.font_select(x, y, 196, CTL, &from_buf(&d.font.lfFaceName));
            tips.push((35, s(40).into()));
            x += 204;
            let px = format!("{} px", d.font.lfHeight.abs());
            self.stepper([TEXT_LESS, TEXT_SIZE, TEXT_MORE], x, y, 156, &px, true, FG);
            tips.push((TEXT_SIZE, l(14).into()));
            x += 164;
        }
        if d.selected.is_some() && d.tool != Tool::Image {
            self.icon_btn(REMOVE, x, y, 40, CTL, Icon::Trash, false, true);
            tips.push((REMOVE, format!("{}  Delete", l(20))));
            if d.joined() {
                self.icon_btn(SPLIT, x + 44, y, 40, CTL, Icon::Split, false, true);
                tips.push((SPLIT, l(21).into()));
            }
            x += 88;
        } else if d.tool == Tool::Pen {
            x += 134;
        }
        let zoom = (v.2 as f64 * 100. / d.base.w as f64).round();
        self.stepper([36, 37, 38], w - 14 - 132, y, 132, &format!("{zoom}%"), false, FG);
        tips.push((36, l(8).into()));
        tips.push((37, format!("{}  Ctrl+0", s(57))));
        tips.push((38, l(9).into()));
        // The image size yields its place when the tool needs a wide bar.
        let size = format!("{} × {}", d.base.w, d.base.h);
        let size_w = self.width(&size, SMALL, false) + 4;
        let left = w - 14 - 132 - 14 - size_w;
        if left > x + 12 {
            self.text_right(left, y, size_w, CTL, &size, SMALL, MUTED);
        }

        if !a.input.is_null() {
            self.hits.clear();
            self.mouse = if a.picker.is_none() { a.mouse } else { (-1, -1) };
            self.stage.motion.tooltip(None);
            let (x, y) = (w / 2 - 241, h / 2 - 132);
            round_argb(dc, self.r(x, y, 482, 264), self.u(18), 0xff00_0000 | PANEL, EDGE);
            let title = s(if d.selected.is_some() { 37 } else { 36 });
            self.text(x + 19, y + 10, 440, 32, title, 18, true, FG);
            round_argb(dc, self.r(x + 12, y + 47, 458, 146), self.u(RADIUS), 0xff00_0000 | WELL, EDGE);
            if let Some(text) = a.picker.as_ref().and_then(|p| p.text.as_ref()) {
                // The field is hidden under the font list: show the text here.
                let mut f = d.font;
                f.lfHeight = -self.u(20);
                let f = CreateFontIndirectW(&f);
                let r = self.r(x + 20, y + 54, 442, 132);
                let saved = SaveDC(dc);
                IntersectClipRect(dc, r.0, r.1, r.0 + r.2, r.1 + r.3);
                sample(dc, r, text, f, FG, DT_WORDBREAK);
                RestoreDC(dc, saved);
                DeleteObject(f);
            }
            self.font_select(x + 12, y + 208, 198, 40, &from_buf(&d.font.lfFaceName));
            self.btn(39, x + 220, y + 208, 118, 40, s(39), Look::Normal);
            self.btn(40, x + 348, y + 208, 122, 40, s(38), Look::Primary);
        } else {
            let free = a.popup.is_none() && a.picker.is_none() && a.dialog.is_none() && d.drag.is_none();
            let sizing = d.sizing.is_some() || self.stage.motion.pulse((Part::Size, 0)).is_some();
            self.tooltip(if free && !sizing { &tips } else { &[] });
            if let Some(at) = ball {
                self.size_circle(d, at, v.2 as f32 / d.base.w as f32, sizing, self.u(foot - 36));
            }
        }
    }
    /// Slider for the size of the brush or eraser. Returns the middle of the ball.
    unsafe fn size_bar(&mut self, d: &Doc, r: R) -> f32 {
        self.hits.push((SIZE_BAR, r));
        let k = self.scale as f32;
        let held = d.sizing.is_some();
        let hot = held || r.inside(self.mouse);
        let face = self.ink(Part::Fill, SIZE_BAR, if hot { CONTROL_HOVER } else { CONTROL });
        round_argb(self.dc, r, self.u(RADIUS), face, 0);
        let (from, len) = track(r, self.scale);
        // Just enough delay to glide between whole pixels.
        let place = size_place(d.tool_size(), d.least());
        let t = self.stage.motion.to((Part::Slide, SIZE_BAR), place, 90., Curve::Out);
        let (x, y) = (from + len * t, r.1 as f32 + r.3 as f32 / 2.);
        let line = |w: f32| (from - 2.5 * k, y - 2.5 * k, w + 5. * k, 5. * k);
        self.blob(line(len), 2.5 * k, 0xff00_0000 | FAINT);
        self.blob(line(len * t), 2.5 * k, 0xff00_0000 | ACCENT_HOVER);
        let size = if held { 10. } else if hot { 9. } else { 8. };
        let size = k * self.stage.motion.to((Part::Grow, SIZE_BAR), size, 140., Curve::Out);
        self.blob((x - size, y - size, size * 2., size * 2.), size, 0xff00_0000 | FG);
        let text = R(r.0, r.1, r.2 - self.u(12), r.3);
        let px = format!("{} px", d.tool_size());
        label_at(self.dc, text, &px, self.u(BODY), false, FG, DT_RIGHT);
        x
    }
    /// The size as it will be on the screen, over the ball while it changes.
    unsafe fn size_circle(&mut self, d: &Doc, x: f32, zoom: f32, on: bool, bottom: i32) {
        let motion = &mut self.stage.motion;
        let ms = if on { 160. } else { 130. };
        let v = motion.to((Part::Size, 1), on as u8 as f32, ms, Curve::Out);
        let size = motion.to((Part::Size, 2), d.tool_size() as f32, 90., Curve::Out);
        if v <= 0. {
            return;
        }
        let room = (bottom - self.u(ED_TOP + 12)) as f32;
        let mut r = (size * zoom).max(2.).min(room) / 2.;
        let (x, y) = (x.max(r + 8.).min(self.w as f32 - r - 8.), bottom as f32 - r);
        if !self.stage.motion.reduced {
            r *= lerp(0.6, 1., v);
        }
        // Zero alpha would mean opaque.
        let fade = |a: f32, c: u32| ((a * v) as u32).max(1) << 24 | c;
        let (alpha, ink) = match d.tool {
            Tool::Eraser => (70., FG),
            Tool::Pen if d.style == 2 => (102., d.ink),
            _ => (255., d.ink),
        };
        let (k, dc) = (self.scale as f32, self.dc);
        glyph(dc, x, y, 24., &[Shape::Dot(0., 0., r)], fade(alpha, ink), 1.);
        // Dark under white, to be seen over anything.
        let ring = [Shape::Ring(0., 0., r + 1.5 * k)];
        glyph(dc, x, y, 24., &ring, fade(160., INK), 3.6 * k);
        glyph(dc, x, y, 24., &ring, fade(255., FG), 1.6 * k);
    }
    /// Notices a new selection. Returns how far its animation is, from 0 to 1.
    fn choose(&mut self, d: &Doc) -> f32 {
        let now = d.selected.map(|i| (i, d.focus.as_ref().map(|f| f.line)));
        let stage = &mut self.stage;
        if now != stage.chosen {
            stage.chosen = now;
            stage.leaving = stage.mark.take();
            stage.motion.kick((Part::Pick, 1), 140.);
            // A picture that has just arrived has an entrance of its own.
            if now.is_some() && stage.motion.pulse((Part::Pop, 0)).is_none() {
                stage.motion.kick((Part::Pick, 0), 320.);
            }
        }
        stage.mark = d.selected.and_then(|i| d.layers.get(i)).cloned();
        stage.motion.pulse((Part::Pick, 0)).unwrap_or(1.)
    }
    /// The frame of what is no longer selected fades out.
    unsafe fn let_go(&mut self, d: &Doc, v: R) {
        let t = self.stage.motion.pulse((Part::Pick, 1));
        self.stage.leaving = self.stage.leaving.take().filter(|_| t.is_some());
        if let (Some(m), Some(t)) = (&self.stage.leaving, t) {
            self.handles(d, m, v, 0., 1. - Curve::Out.at(t), 1.);
        }
    }
    /// Light that runs out of the lines of what has just been selected.
    unsafe fn glow(&self, d: &Doc, m: &Mark, v: R, t: f32) {
        if t >= 1. || !m.tool.draws() {
            return;
        }
        let k = v.2 as f32 / d.base.w as f32;
        let ink = ((170. * (1. - t)) as u32).max(1) << 24 | ACCENT_HOVER;
        let extra = lerp(2., 14., Curve::Out.at(t)) * self.scale as f32;
        let saved = SaveDC(self.dc);
        IntersectClipRect(self.dc, v.0, v.1, v.0 + v.2, v.1 + v.3);
        m.glow(self.dc, draw::View { k, x: v.0 as f32, y: v.1 as f32 }, ink, extra);
        RestoreDC(self.dc, saved);
    }
    unsafe fn tooltip(&mut self, tips: &[(usize, String)]) {
        let over = self.hits.iter().rev().find(|(_, r)| r.inside(self.mouse)).copied();
        let tip = over.and_then(|(id, r)| Some((r, tips.iter().find(|t| t.0 == id)?)));
        let v = self.stage.motion.tooltip(tip.map(|t| t.1 .0));
        let Some((r, (_, text))) = tip.filter(|_| v > 0.) else {
            return;
        };
        let (tw, th) = (self.u(self.width(text, SMALL, false) + 22), self.u(32));
        let x = (r.0 + (r.2 - tw) / 2).clamp(self.u(6), (self.w - tw - self.u(6)).max(self.u(6)));
        let y = if r.1 > self.h / 2 {
            r.1 - th - self.u(14)
        } else {
            r.1 + r.3 + self.u(14)
        };
        let tip = R(x, y, tw, th);
        let under = if v < 1. { grab(self.dc, tip) } else { None };
        round_argb(self.dc, tip, self.u(9), 0xff00_0000 | CONTROL, EDGE);
        label(self.dc, tip, text, self.u(SMALL), false, FG, true);
        if let (Some(under), Some(card)) = (under, grab(self.dc, tip)) {
            let origin = (0.5, if r.1 > self.h / 2 { 1. } else { 0. });
            compose(self.dc, tip, &card, &under, self.pose(v, origin), self.u(8));
        }
    }
    /// Centre lines of the capture. They appear as the picture gets close, and
    /// turn blue when it rests on them.
    unsafe fn guides(&mut self, d: &Doc, v: R, band: R) {
        let held = d.moving() == Some(DragKind::Move);
        let Some(p) = &d.pull else { return };
        let mut to = |i: usize, on: bool| {
            self.stage.motion.enter((Part::Guide, i), on as u8 as f32, 160., Curve::Out)
        };
        let show = to(0, held);
        let lit = [to(1, held && p.on[0]), to(2, held && p.on[1])];
        let (cx, cy) = ((v.0 + v.2 / 2) as f32, (v.1 + v.3 / 2) as f32);
        let (left, right) = (v.0.max(0) as f32, (v.0 + v.2).min(self.w) as f32);
        let (top, low) = (v.1.max(band.1) as f32, (v.1 + v.3).min(band.1 + band.3) as f32);
        let lines = [((cx, top), (cx, low)), ((left, cy), (right, cy))];
        let k = self.scale as f32;
        for (i, (a, b)) in lines.into_iter().enumerate() {
            let alpha = show * lerp(0.6 * p.near[i], 1., lit[i]);
            if alpha < 0.01 {
                continue;
            }
            let ink = |c: u32, a: f32| ((a * 255.) as u32).max(1) << 24 | c & 0xff_ffff;
            let wide = lerp(1., 1.6, lit[i]) * k;
            // The dark edge keeps the line visible over any picture.
            line_f(self.dc, a.0, a.1, b.0, b.1, ink(INK, alpha * 0.45), wide + 2.);
            line_f(self.dc, a.0, a.1, b.0, b.1, ink(mix(FG, ACCENT_HOVER, lit[i]), alpha), wide);
        }
    }
    /// Pill over the canvas: the angle while a picture turns, or that it is
    /// exactly in the middle.
    unsafe fn badge(&mut self, d: &Doc, area: R, centered: &str) {
        let Some(p) = &d.pull else { return };
        let turning = p.kind == DragKind::Rotate;
        let open = d.moving().is_some() && (turning || p.on[0] && p.on[1]);
        let id = p.token * 2;
        let motion = &mut self.stage.motion;
        motion.forget(|k| k.0 == Part::Badge && k.1 / 2 != p.token);
        let ms = if open { 180. } else { 140. };
        let v = motion.enter((Part::Badge, id), open as u8 as f32, ms, Curve::Out);
        let lock = motion.enter((Part::Badge, id + 1), p.on[2] as u8 as f32, 160., Curve::Out);
        if v <= 0. {
            return;
        }
        let (text, lock) = if turning {
            // Adding zero turns -0 into 0.
            (format!("{}°", p.angle.round() + 0.).replace('-', "−"), lock)
        } else {
            (centered.to_string(), 1.)
        };
        // Sized for the longest angle, so the pill holds still while counting.
        let tw = self.width(if turning { "−180°" } else { &text }, 18, true) + 4;
        let (w, h) = (self.u(tw + 60), self.u(42));
        let r = R(area.0 + (area.2 - w) / 2, area.1 + self.u(12), w, h);
        let under = if v < 1. { grab(self.dc, r) } else { None };
        let face = mix(0xff00_0000 | CONTROL, 0xff00_0000 | ACCENT, lock);
        let edge = mix(EDGE, 0xff00_0000 | ACCENT, lock);
        round_argb(self.dc, r, h / 2, face, edge);
        let spot = R(r.0 + self.u(12), r.1, self.u(26), h);
        if lock > 0.5 {
            self.check(spot, if turning { (lock - 0.5) * 2. } else { v }, FG);
        } else {
            // A small dial whose hand follows the picture.
            let px = 22. * self.scale as f32;
            let (x, y) = (spot.0 as f32 + (spot.2 as f32 - px) / 2., r.1 as f32 + (h as f32 - px) / 2.);
            let (sin, cos) = p.angle.to_radians().sin_cos();
            let hand = [(12., 12.), (12. + 6.5 * sin, 12. - 6.5 * cos)];
            let dial = [Shape::Ring(12., 12., 10.), Shape::Line(&hand)];
            glyph(self.dc, x, y, px, &dial, FG, 2.2 * self.scale as f32);
        }
        let from = spot.0 + spot.2 + self.u(4);
        let words = R(from, r.1, r.0 + r.2 - self.u(14) - from, h);
        label(self.dc, words, &text, self.u(18), true, FG, true);
        if let (Some(under), Some(card)) = (under, grab(self.dc, r)) {
            compose(self.dc, r, &card, &under, self.pose(v, (0.5, 0.)), h / 2);
        }
    }
    /// Removes the selected picture. Comes and goes with the selection; the
    /// lid of the bin opens under the mouse.
    unsafe fn remove_btn(&mut self, y: i32, text: &str, room: bool, on: bool, tips: &mut Vec<(usize, String)>) {
        let ms = if on { 220. } else { 140. };
        let v = self.stage.motion.enter((Part::Trash, 0), on as u8 as f32, ms, Curve::Out);
        // Another tool needs the space at once.
        if v <= 0. || !room {
            return;
        }
        let r = self.r(14, y, self.width(text, BODY, true) + 62, CTL);
        let under = if v < 1. { grab(self.dc, r) } else { None };
        let over = on && r.inside(self.mouse);
        let ink = self.surface_btn(REMOVE, r, Look::Danger);
        if on {
            tips.push((REMOVE, "Delete".into()));
        } else {
            self.hits.pop();
        }
        let t = self.stage.motion.to((Part::Trash, 1), over as u8 as f32, 180., Curve::Out);
        let t = if self.stage.motion.reduced { 0. } else { t };
        let px = 20. * self.scale as f32;
        let (bx, by) = ((r.0 + self.u(14)) as f32, r.1 as f32 + (r.3 as f32 - px) / 2.);
        // The lid turns around its left end.
        let (sin, cos) = (-0.42 * t).sin_cos();
        let lid = |x: f32, y: f32| {
            let (x, y) = (x - 4., y - 6.5);
            (4. + x * cos - y * sin, 6.5 + x * sin + y * cos - t)
        };
        let bin = [
            Shape::Line(&[lid(4., 6.5), lid(20., 6.5)]),
            Shape::Line(&[lid(9., 6.5), lid(9., 3.5), lid(15., 3.5), lid(15., 6.5)]),
            Shape::Line(&[(6., 7.5), (7., 20.5), (17., 20.5), (18., 7.5)]),
            Shape::Line(&[(10.2, 11.), (10.2, 16.8)]),
            Shape::Line(&[(13.8, 11.), (13.8, 16.8)]),
        ];
        glyph(self.dc, bx, by, px, &bin, ink, (2.1 * self.scale).max(1.4) as f32);
        let from = self.u(42);
        label(self.dc, R(r.0 + from, r.1, r.2 - from, r.3), text, self.u(BODY), true, ink, false);
        self.settle();
        if let (Some(under), Some(face)) = (under, grab(self.dc, r)) {
            compose(self.dc, r, &face, &under, self.pose(v, (0., 0.5)), 0);
        }
    }
    /// While a picture arrives, is held or settles: how to draw it in this
    /// frame, how far it is lifted and how visible.
    unsafe fn float(&mut self, d: &Doc, v: R, band: R) -> Option<(Mark, f32, f32)> {
        let held = d.drag.is_some() && !matches!(d.tool, Tool::Text | Tool::Eraser)
            || d.sizing == Some(true);
        let ms = if held { 140. } else { 200. };
        let motion = &mut self.stage.motion;
        let lift = motion.to((Part::Lift, 0), held as u8 as f32, ms, Curve::Out);
        let pop = motion.pulse((Part::Pop, 0));
        // A mark being drawn is not selected, and is always the last one.
        let new = matches!(d.drag, Some((_, _, DragKind::Draw))) && held;
        let i = if new { d.layers.len().checked_sub(1) } else { d.selected };
        let (Some(token), Some(i)) = (d.float, i) else {
            self.stage.float = None;
            return None;
        };
        if !held && lift <= 0. && pop.is_none() {
            return None;
        }
        let key = (token, i, v, band);
        if self.stage.float.as_ref().is_none_or(|f| f.key != key) {
            let (below, above) = d.split(i)?;
            let scaled = |s: Surface| {
                let out = Surface::new(band.2, band.3)?;
                s.draw(out.dc, R(v.0, v.1 - band.1, v.2, v.3));
                Some(out)
            };
            let above = match above {
                Some((black, white)) => {
                    let white = scaled(white)?;
                    Some((scaled(black)?, white))
                }
                None => None,
            };
            self.stage.float = Some(Float { key, below: scaled(below)?, above });
        }
        let mut mark = (*d.layers[i]).clone();
        let mut alpha = 1.;
        if let Some(t) = pop.filter(|_| !held) {
            alpha = Curve::Out.at(t * 1.6);
            if !self.stage.motion.reduced {
                let k = lerp(0.82, 1., Curve::Back.at(t));
                let b = mark.bounds;
                let (w, h) = ((b.2 as f32 * k) as i32, (b.3 as f32 * k) as i32);
                mark.bounds = R(b.0 + (b.2 - w) / 2, b.1 + (b.3 - h) / 2, w, h);
            }
        }
        Some((mark, lift, alpha))
    }
    /// The canvas with the picture of `m` drawn on its own.
    unsafe fn moving(&mut self, d: &Doc, m: &Mark, v: R, band: R, lift: f32, alpha: f32) {
        let Some(f) = &self.stage.float else { return };
        f.below.draw(self.dc, band);
        let k = v.2 as f32 / d.base.w as f32;
        let Some(image) = &m.image.as_ref().filter(|_| m.tool == Tool::Image) else {
            let saved = SaveDC(self.dc);
            IntersectClipRect(self.dc, v.0, v.1, v.0 + v.2, v.1 + v.3);
            m.draw(self.dc, draw::View { k, x: v.0 as f32, y: v.1 as f32 });
            RestoreDC(self.dc, saved);
            if let Some(pair) = &f.above {
                let (top, low) = (v.1.max(band.1), (v.1 + v.3).min(band.1 + band.3));
                sprite::cover(&mut self.buf, R(v.0, top, v.2, (low - top).max(0)), pair, band.1);
            }
            return;
        };
        let (cx, cy) = m.center();
        let at = Spot {
            cx: v.0 as f32 + cx * k,
            cy: v.1 as f32 + cy * v.3 as f32 / d.base.h as f32,
            w: m.bounds.2 as f32 * k,
            h: m.bounds.3 as f32 * k,
            angle: m.angle,
        };
        // Only what will be saved is visible: nothing outside the capture.
        let (top, bottom) = (v.1.max(band.1), (v.1 + v.3).min(band.1 + band.3));
        let clip = R(v.0, top, v.2, (bottom - top).max(0));
        if image.solid && lift > 0. {
            sprite::shadow(&mut self.buf, clip, at, 34. * self.scale as f32, 0.55 * lift);
        }
        sprite::stamp(&mut self.buf, clip, image, at, alpha);
        if let Some(pair) = &f.above {
            sprite::cover(&mut self.buf, clip, pair, band.1);
        }
    }
    /// Selection frame. Turns blue while held. With `t` from 0 to 1 it closes
    /// in on what was selected, and its handles grow.
    unsafe fn handles(&self, d: &Doc, m: &Mark, v: R, lift: f32, alpha: f32, t: f32) {
        let dc = self.dc;
        let near = Curve::Out.at(t);
        let alpha = alpha * (near * 1.4).min(1.);
        let still = self.stage.motion.reduced;
        let near = if still { 1. } else { near };
        let gap = (1. - near) * 16. * self.scale as f32;
        let part = |n: i32| (n as f32 * lerp(0.3, 1., near)).round() as i32;
        // Zero alpha would mean opaque.
        let fade = ((alpha * 255.) as u32).max(1) << 24;
        let line = mix(0xff_ffff, ACCENT_HOVER, lift) & 0xff_ffff | fade;
        let edge = fade | INK;
        let (white, dark) = (0xff_ffff | fade, edge);
        let sx = v.2 as f32 / d.base.w as f32;
        let sy = v.3 as f32 / d.base.h as f32;
        if m.tool == Tool::Arrow {
            let r = part(self.u(7));
            for p in [m.points[0], *m.points.last().unwrap()] {
                let x = (v.0 as f32 + (p.0 as f32 + 0.5) * sx).round() as i32;
                let y = (v.1 as f32 + (p.1 as f32 + 0.5) * sy).round() as i32;
                let face = mix(white, fade | ACCENT_HOVER, lift);
                round_argb(dc, R(x - r, y - r, r * 2 + 1, r * 2 + 1), r, face, dark);
            }
        } else if m.tool == Tool::Image || m.tool.draws() {
            let b = m.bounds;
            let at = |p: (f32, f32)| (v.0 as f32 + p.0 * sx, v.1 as f32 + p.1 * sy);
            let (cx, cy) = at(m.center());
            let (bw, bh) = (b.2 as f32 * sx + gap * 2., b.3 as f32 * sy + gap * 2.);
            frame(dc, cx, cy, bw, bh, m.angle, edge, 3.0);
            frame(dc, cx, cy, bw, bh, m.angle, line, 1.4 + lift);
            let (hw, hh) = (b.2 as f32 / 2.0 + gap / sx, b.3 as f32 / 2.0 + gap / sy);
            let reach = (b.2.max(b.3) as f32 * 0.08).clamp(24.0, 48.0) * lerp(0.3, 1., near);
            let top = at(m.world_pt(0.0, -hh));
            let knob = at(m.world_pt(0.0, -hh - reach));
            line_f(dc, top.0, top.1, knob.0, knob.1, edge, 3.0);
            line_f(dc, top.0, top.1, knob.0, knob.1, line, 1.4 + lift);
            let (kx, ky) = (knob.0.round() as i32, knob.1.round() as i32);
            let q = part(7);
            round_argb(dc, R(kx - q, ky - q, q * 2 + 1, q * 2 + 1), q, white, dark);
            let q = part(5);
            for (lx, ly) in [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)] {
                let p = at(m.world_pt(lx, ly));
                let (hx, hy) = (p.0.round() as i32, p.1.round() as i32);
                round_argb(dc, R(hx - q, hy - q, q * 2 + 1, q * 2 + 1), 2, white, dark);
            }
        } else {
            let b = m.bounds;
            let r = R(
                v.0 + b.0 * v.2 / d.base.w,
                v.1 + b.1 * v.3 / d.base.h,
                b.2 * v.2 / d.base.w,
                b.3 * v.3 / d.base.h,
            );
            let g = gap.round() as i32;
            let r = R(r.0 - g, r.1 - g, r.2 + g * 2, r.3 + g * 2);
            if alpha < 1. {
                let (x, y) = (r.0 as f32 + r.2 as f32 / 2., r.1 as f32 + r.3 as f32 / 2.);
                frame(dc, x, y, r.2 as f32, r.3 as f32, 0., edge, 3.);
                frame(dc, x, y, r.2 as f32, r.3 as f32, 0., line, 1.);
            } else {
                border(dc, R(r.0 - 1, r.1 - 1, r.2 + 2, r.3 + 2), INK);
                border(dc, r, 0xffffff);
            }
            let q = part(5);
            round_argb(dc, R(r.0 + r.2 - 1 - q, r.1 + r.3 - 1 - q, q * 2 + 1, q * 2 + 1), 2, white, dark);
        }
    }
    unsafe fn popup(&mut self, p: &Popup) {
        let dc = self.dc;
        let row_h = self.u(38).max(24);
        let pad = self.u(6);
        let max_vis = 8usize;
        let vis = p.items.len().min(max_vis);
        if vis == 0 {
            return;
        }
        let full_h = vis as i32 * row_h + pad * 2;
        // Grow to fit the longest entry instead of clipping it.
        let widest = p
            .items
            .iter()
            .map(|(_, t)| self.width(t, BODY, false))
            .max()
            .unwrap_or(0);
        let menu_w = p
            .anchor
            .2
            .max(self.u(widest + 66))
            .min(self.w - self.u(20));
        // Keep the menu flush with the edge of the control it belongs to.
        let left = if p.anchor.0 > self.w / 2 {
            p.anchor.0 + p.anchor.2 - menu_w
        } else {
            p.anchor.0
        };
        let x = left.clamp(self.u(8), (self.w - menu_w - self.u(8)).max(self.u(8)));
        let space_below = self.h - (p.anchor.1 + p.anchor.3) - self.u(8);
        let y = if space_below >= full_h || space_below >= p.anchor.1 - self.u(8) {
            (p.anchor.1 + p.anchor.3 + self.u(4)).min(self.h - full_h - self.u(8)).max(self.u(8))
        } else {
            (p.anchor.1 - full_h - self.u(4)).max(self.u(8))
        };

        // Grows out of the control that opened it.
        let (cur_h, cur_y) = (full_h, y);
        let v = self.layer(MENU, true);
        let all = R(x, y, menu_w, full_h + self.u(3));
        let under = if v < 1. { grab(dc, all) } else { None };
        let middle = (p.anchor.0 + p.anchor.2 / 2 - x) as f32 / menu_w as f32;
        let origin = (middle.clamp(0., 1.), if y > p.anchor.1 { 0. } else { 1. });

        let below = R(x, cur_y + self.u(3), menu_w, cur_h);
        round_argb(dc, below, self.u(14), 0x5000_0000, 0);
        let card = R(x, cur_y, menu_w, cur_h);
        round_argb(dc, card, self.u(14), 0xff00_0000 | TILE, EDGE);

        let saved = SaveDC(dc);
        IntersectClipRect(dc, x, cur_y + pad, x + menu_w, cur_y + cur_h - pad);
        self.hits.clear();
        let has_scroll = p.items.len() > max_vis;
        let item_w = menu_w - pad * 2 - if has_scroll { self.u(8) } else { 0 };
        let start = (p.scroll as usize).min(p.items.len().saturating_sub(vis));
        for (slot, (idx, (id, text))) in
            p.items.iter().enumerate().skip(start).take(vis).enumerate()
        {
            let r = R(x + pad, cur_y + pad + slot as i32 * row_h, item_w, row_h);
            let active = *id == p.active;
            let id = MENU_ITEM + idx;
            self.hits.push((id, r));
            self.lift(id, r);
            let hover = r.inside(self.mouse);
            let c = if active {
                0xff00_0000 | ACCENT
            } else if hover {
                0xff00_0000 | CONTROL_HOVER
            } else {
                CONTROL_HOVER
            };
            // Shorter than on buttons: the mouse runs through the list.
            let c = self.stage.motion.color((Part::Fill, id), c, 80.);
            round_argb(dc, r, self.u(9), c, 0);
            let text_r = R(r.0 + self.u(10), r.1, r.2 - self.u(40), r.3);
            let ink = if active || hover { FG } else { SOFT };
            label(dc, text_r, text, self.u(BODY), false, ink, false);
            if active {
                let mark = R(r.0 + r.2 - self.u(28), r.1, self.u(18), r.3);
                self.icon(mark, Icon::Check, 16, FG);
            }
            self.settle();
        }
        if has_scroll {
            let track_h = (vis as i32 * row_h - self.u(4)).max(12);
            let thumb_h = ((track_h as f32 * vis as f32 / p.items.len() as f32).round() as i32)
                .max(self.u(18));
            let max_s = (p.items.len() - vis).max(1) as f32;
            let offset = ((track_h - thumb_h) as f32 * start as f32 / max_s).round() as i32;
            let thumb = R(
                x + menu_w - pad - self.u(4),
                cur_y + pad + self.u(2) + offset,
                self.u(3),
                thumb_h,
            );
            self.panel(thumb, 1, FAINT);
        }
        RestoreDC(dc, saved);
        self.raise(MENU, all, under, 0, origin, v);
    }
    unsafe fn dialog(&mut self, dlg: &Dialog) {
        let dc = self.dc;
        self.hits.clear();
        let v = self.layer(DIALOG, true);
        self.shade((190. * v) as u8);
        let cw = self.u(480).min(self.w - self.u(32));
        let pad = self.u(24);
        // Measure the body off-screen so the card is only as tall as its text.
        let probe = R(0, self.h * 2, cw - pad * 2, self.h);
        let text_h = wrap_label(dc, probe, &dlg.body, self.u(BODY), false, SOFT);
        let ch = self.u(62 + 26 + 40 + 22) + text_h;
        let cx = (self.w - cw) / 2;
        let cy = (self.h - ch) / 2;
        let all = R(cx, cy, cw, ch);
        let under = if v < 1. { grab(dc, all) } else { None };
        round_argb(dc, all, self.u(18), 0xff00_0000 | PANEL, EDGE);
        let title = R(cx + pad, cy + self.u(20), cw - pad * 2, self.u(32));
        label(dc, title, &dlg.title, self.u(20), true, FG, false);
        let body = R(cx + pad, cy + self.u(62), cw - pad * 2, text_h);
        wrap_label(dc, body, &dlg.body, self.u(BODY), false, SOFT);

        let bh = self.u(40);
        let by = cy + ch - bh - self.u(22);
        let look = if dlg.kind == DialogKind::CloseDiscard {
            Look::Danger
        } else {
            Look::Primary
        };
        let bw = self.u((self.width(&dlg.confirm, BODY, true) + 36).max(100));
        let ok = R(cx + cw - pad - bw, by, bw, bh);
        let ink = self.surface_btn(DIALOG_OK, ok, look);
        label(dc, ok, &dlg.confirm, self.u(BODY), true, ink, true);
        self.settle();
        if let Some(cancel) = &dlg.cancel {
            let bw = self.u((self.width(cancel, BODY, false) + 36).max(100));
            let r = R(ok.0 - self.u(8) - bw, by, bw, bh);
            let ink = self.surface_btn(DIALOG_CANCEL, r, Look::Normal);
            label(dc, r, cancel, self.u(BODY), false, ink, true);
            self.settle();
        }
        self.raise(DIALOG, all, under, self.u(17), (0.5, 0.5), v);
    }
}
pub unsafe fn paint(a: &mut App, dc: HDC) {
    JAPANESE.store(a.cfg.lang == 4, std::sync::atomic::Ordering::Relaxed);
    let (w, h) = a.size;
    let last = a.back.take().filter(|b| (b.w, b.h) == (w, h));
    let repeat = last.is_some();
    let Some(buf) = last.or_else(|| Surface::new(w, h)) else {
        return;
    };
    let now = std::time::Instant::now();
    let (held, until) = a.held(now);
    let mut stage = std::mem::replace(&mut a.stage, Stage::new(Motion::new(true)));
    stage.motion.begin(now);
    if let Some(t) = until {
        stage.motion.keep(t);
    }
    // A layer that closed since the last frame leaves its picture, still in
    // the back buffer, to fade out.
    let sheet = a.mode == Mode::Settings && a.studio.hot.draft.is_some();
    let open = [a.popup.is_some() || a.picker.is_some(), a.dialog.is_some(), sheet];
    for (k, l) in stage.layers.iter_mut().enumerate() {
        if open[k] {
            continue;
        }
        if let Some(r) = l.r.take() {
            if repeat && !stage.motion.instant {
                l.ghost = grab(buf.dc, r).map(|s| (s, r));
            }
            if k == MENU {
                stage.motion.forget(|key| key.1 >= MENU_ITEM);
            }
        }
    }
    // Nothing behind an open layer reacts to the mouse.
    let toast = (TOAST..TOAST + TOAST_IDS).contains(&a.hit(a.mouse));
    let covered = open.contains(&true) || toast || !a.input.is_null();
    let mut ui = Ui {
        dc: buf.dc,
        buf,
        scale: a.scale,
        mouse: if covered { (-1, -1) } else { a.mouse },
        hits: vec![],
        w,
        h,
        stage,
        lifted: vec![],
        held,
        menu: a.popup.as_ref().map_or(if a.picker.is_some() { 35 } else { 0 }, |p| p.target),
        face: 0,
        hwnd: a.hwnd,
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
    if a.mode != Mode::Selection {
        ui.mouse = a.mouse;
        if !sheet {
            ui.ghost(SHEET);
        }
        match (&a.popup, &a.picker, &a.doc) {
            (Some(p), ..) => ui.popup(p),
            (_, Some(p), Some(d)) => ui.picker(p, &d.font, a.cfg.lang),
            _ => ui.ghost(MENU),
        }
        match &a.dialog {
            Some(dlg) => ui.dialog(dlg),
            None => ui.ghost(DIALOG),
        }
        let gone = ui.toasts(&a.toasts, a.mode == Mode::Editor);
        a.toasts.retain(|t| !gone.contains(&t.id));
    }
    a.hits = ui.hits;
    a.stage = ui.stage;
    ui.buf.draw(dc, R(0, 0, w, h));
    // Always reuse the backbuffer across all modes to eliminate hover/animation stutter.
    a.back = Some(ui.buf);
}
