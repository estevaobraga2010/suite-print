use super::*;
use std::ffi::c_void;
use windows_sys::core::GUID;
pub type Ptr = *mut c_void;

type FactoryFn = unsafe extern "system" fn(*const GUID, *mut Ptr) -> i32;
pub type DeviceFn =
    unsafe extern "system" fn(Ptr, u32, Ptr, u32, Ptr, u32, u32, *mut Ptr, Ptr, *mut Ptr) -> i32;
// Resolve the two entry points only for fullscreen captures.
pub struct Library(pub HMODULE);
impl Library {
    pub unsafe fn load(name: &str) -> Option<Self> {
        let h = LoadLibraryExW(
            wide(name).as_ptr(),
            null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        (!h.is_null()).then(|| Self(h))
    }
}
impl Drop for Library {
    fn drop(&mut self) {
        unsafe {
            FreeLibrary(self.0);
        }
    }
}
// Each COM reference is owned exactly once. The vtable indices below follow
// the Windows SDK interfaces (including IUnknown and inherited methods).
#[derive(Default)]
pub struct Com(pub Ptr);
macro_rules! call {
 ($obj:expr,$slot:expr,($($t:ty),*)->$r:ty $(,$v:expr)*) => {{
 let obj=$obj.0;
 let table=*(obj as *const *const Ptr);
 let f:unsafe extern "system" fn(Ptr,$($t),*)->$r=std::mem::transmute(*table.add($slot));
 f(obj,$($v),*)
 }}
}
pub(crate) use call;
impl Drop for Com {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                call!(self,2,()->u32);
            }
        }
    }
}
impl Com {
    unsafe fn query(&self, iid: u128) -> Option<Com> {
        let mut out = Com::default();
        (call!(self,0,(*const GUID,*mut Ptr)->i32,&GUID::from_u128(iid),&mut out.0) == 0)
            .then_some(out)
    }
    unsafe fn item(&self, slot: usize, i: u32) -> Option<Com> {
        let mut out = Com::default();
        (call!(self,slot,(u32,*mut Ptr)->i32,i,&mut out.0) == 0).then_some(out)
    }
}
#[repr(C)]
struct Output {
    name: [u16; 32],
    rect: RECT,
    attached: i32,
    rotation: i32,
    monitor: HMONITOR,
}
#[repr(C)]
pub struct Texture {
    pub width: u32,
    pub height: u32,
    pub mips: u32,
    pub array: u32,
    pub format: u32,
    pub samples: u32,
    pub quality: u32,
    pub usage: u32,
    pub bind: u32,
    pub cpu: u32,
    pub misc: u32,
}
#[repr(C)]
pub struct Map {
    pub ptr: Ptr,
    pub pitch: u32,
    pub depth: u32,
}

unsafe fn frame(device: &Com, ctx: &Com, res: &Com, rotation: i32) -> Option<Surface> {
    let src = res.query(0x6f15aaf2_d208_4e89_9ab4_489535d34f9c)?;
    let mut d: Texture = zeroed();
    call!(src,10,(*mut Texture)->(),&mut d);
    if (d.format != 87 && d.format != 28) || d.samples != 1 {
        return None;
    }
    let swap_rb = d.format == 28;
    d.usage = 3;
    d.cpu = 0x20000;
    d.bind = 0;
    d.misc = 0;
    let mut staging = Com::default();
    if call!(device,5,(*const Texture,Ptr,*mut Ptr)->i32,&d,null_mut(),&mut staging.0) != 0 {
        return None;
    }
    call!(ctx,47,(Ptr,Ptr)->(),staging.0,src.0);
    let (w, h) = (d.width as i32, d.height as i32);
    let mut out = if rotation == 2 || rotation == 4 {
        Surface::new(h, w)?
    } else {
        Surface::new(w, h)?
    };
    let mut map: Map = zeroed();
    if call!(ctx,14,(Ptr,u32,u32,u32,*mut Map)->i32,staging.0,0,1,0,&mut map) != 0 {
        return None;
    }
    let pixels = out.pixels();
    for y in 0..h {
        let row = std::slice::from_raw_parts(
            map.ptr
                .cast::<u8>()
                .add(y as usize * map.pitch as usize)
                .cast::<u32>(),
            w as usize,
        );
        if rotation <= 1 && !swap_rb {
            pixels[(y * w) as usize..((y + 1) * w) as usize].copy_from_slice(row);
        } else {
            for x in 0..w {
                let mut px = row[x as usize];
                if swap_rb {
                    px = ((px & 0xff) << 16) | (px & 0xff00ff00) | ((px >> 16) & 0xff);
                }
                let pos = match rotation {
                    0 | 1 => y * w + x,
                    2 => x * h + h - 1 - y,
                    3 => (h - y) * w - 1 - x,
                    _ => (w - 1 - x) * h + y,
                };
                pixels[pos as usize] = px;
            }
        }
    }
    call!(ctx,15,(Ptr,u32)->(),staging.0,0);
    Some(out)
}

unsafe fn duplicate(adapter: &Com, output: &Com, rotation: i32) -> Option<Surface> {
    let dll = Library::load("d3d11.dll")?;
    let create_device: DeviceFn =
        std::mem::transmute(GetProcAddress(dll.0, c"D3D11CreateDevice".as_ptr().cast())?);
    let (mut device, mut ctx, mut dup) = (Com::default(), Com::default(), Com::default());
    if create_device(
        adapter.0,
        0,
        null_mut(),
        0,
        null_mut(),
        0,
        7,
        &mut device.0,
        null_mut(),
        &mut ctx.0,
    ) != 0
    {
        return None;
    }
    let out = output.query(0x00cddea8_939b_4b83_a340_a685226666cc)?;
    if call!(out,22,(Ptr,*mut Ptr)->i32,device.0,&mut dup.0) != 0 {
        return None;
    }
    const DXGI_ERROR_WAIT_TIMEOUT: i32 = 0x887A0027u32 as i32;
    for _ in 0..6 {
        let mut res = Com::default();
        // DXGI_OUTDUPL_FRAME_INFO begins with LastPresentTime. Ignore mouse-only frames.
        let mut info = [0i64; 6];
        let hr = call!(dup,8,(u32,*mut i64,*mut Ptr)->i32,160,info.as_mut_ptr(),&mut res.0);
        if hr == DXGI_ERROR_WAIT_TIMEOUT {
            continue;
        }
        if hr != 0 {
            break;
        }
        let image = if info[0] != 0 {
            frame(&device, &ctx, &res, rotation)
        } else {
            None
        };
        drop(res);
        call!(dup,14,()->i32);
        if let Some(mut image) = image {
            if !image.black() {
                return Some(image);
            }
        }
    }
    None
}
#[repr(C)]
struct Card {
    name: [u16; 128],
    vendor: u32,
    device: u32,
    subsystem: u32,
    revision: u32,
    memory: [usize; 3],
    luid: [u32; 2],
}
/// Graphics cards, in the order FFmpeg counts them.
pub unsafe fn adapters() -> Vec<gpu::Adapter> {
    let mut list = vec![];
    let Some(dll) = Library::load("dxgi.dll") else { return list };
    let Some(create) = GetProcAddress(dll.0, c"CreateDXGIFactory1".as_ptr().cast()) else { return list };
    let create: FactoryFn = std::mem::transmute(create);
    let mut factory = Com::default();
    if create(&GUID::from_u128(0x770aae78_f26f_4dba_a829_253c83d1b387), &mut factory.0) != 0 {
        return list;
    }
    let main = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
    for index in 0..32 {
        let Some(adapter) = factory.item(12, index) else { break };
        let mut card: Card = zeroed();
        if call!(adapter,8,(*mut Card)->i32,&mut card) != 0 {
            continue;
        }
        // The version of the driver, asked through IDXGIDevice.
        let mut driver = 0i64;
        let device = GUID::from_u128(0x54ec77fa_1377_44e6_8c32_88fd5f44c84c);
        call!(adapter,9,(*const GUID,*mut i64)->i32,&device,&mut driver);
        let output = (0..32).map_while(|j| adapter.item(7, j)).position(|output| {
            let mut desc: Output = zeroed();
            call!(output,7,(*mut Output)->i32,&mut desc) == 0 && desc.attached != 0 && desc.monitor == main
        });
        list.push(gpu::Adapter {
            index,
            vendor: card.vendor,
            name: from_buf(&card.name),
            driver,
            output: output.map(|j| j as u32),
        });
    }
    list
}
pub unsafe fn dxgi(window: HWND) -> Option<Surface> {
    let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
    let dll = Library::load("dxgi.dll")?;
    let create_factory: FactoryFn = std::mem::transmute(GetProcAddress(
        dll.0,
        c"CreateDXGIFactory1".as_ptr().cast(),
    )?);
    let mut factory = Com::default();
    if create_factory(
        &GUID::from_u128(0x770aae78_f26f_4dba_a829_253c83d1b387),
        &mut factory.0,
    ) != 0
    {
        return None;
    }
    for i in 0..32 {
        let Some(adapter) = factory.item(12, i) else {
            break;
        };
        for j in 0..32 {
            let Some(output) = adapter.item(7, j) else {
                break;
            };
            let mut desc: Output = zeroed();
            if call!(output,7,(*mut Output)->i32,&mut desc) == 0
                && desc.attached != 0
                && desc.monitor == monitor
            {
                return duplicate(&adapter, &output, desc.rotation);
            }
        }
    }
    None
}
pub unsafe fn monitor(hwnd: HWND) -> R {
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as _;
    GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info);
    rect(info.rcMonitor)
}
pub unsafe fn desktop() -> R {
    R(
        GetSystemMetrics(SM_XVIRTUALSCREEN),
        GetSystemMetrics(SM_YVIRTUALSCREEN),
        GetSystemMetrics(SM_CXVIRTUALSCREEN),
        GetSystemMetrics(SM_CYVIRTUALSCREEN),
    )
}
pub unsafe fn game(hwnd: HWND, b: R) -> bool {
    if hwnd.is_null() || hwnd == GetShellWindow() {
        return false;
    }
    let mut class = [0u16; 128];
    let n = GetClassNameW(hwnd, class.as_mut_ptr(), 128);
    if matches!(
        String::from_utf16_lossy(&class[..n as usize]).as_str(),
        "Progman" | "WorkerW"
    ) {
        return false;
    }
    let mut r: RECT = zeroed();
    let mut client = zeroed();
    if GetWindowRect(hwnd, &mut r) != 0
        && GetClientRect(hwnd, &mut client) != 0
        && r.left <= b.0
        && r.top <= b.1
        && r.right >= b.0 + b.2
        && r.bottom >= b.1 + b.3
        && (client.right >= b.2 && client.bottom >= b.3
            || GetWindowLongW(hwnd, GWL_STYLE) & WS_CAPTION as i32 == 0)
    {
        return true;
    }
    // GPU scaling can leave CS2's client smaller than the physical display.
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if handle.is_null() {
        return false;
    }
    let mut name = [0u16; 1024];
    let mut len = 1024;
    let ok = QueryFullProcessImageNameW(handle, 0, name.as_mut_ptr(), &mut len);
    CloseHandle(handle);
    ok != 0
        && String::from_utf16_lossy(&name[..len as usize])
            .to_lowercase()
            .ends_with("\\cs2.exe")
}
pub unsafe fn grab(hwnd: HWND, b: R, full: bool) -> Option<Surface> {
    if full {
        for _ in 0..3 {
            if GetForegroundWindow() != hwnd {
                return None;
            }
            let shot = dxgi(hwnd);
            if GetForegroundWindow() != hwnd {
                return None;
            }
            if shot.is_some() {
                return shot;
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        if monitor(hwnd) != b || GetForegroundWindow() != hwnd {
            return None;
        }
    }
    let mut shot = Surface::new(b.2, b.3)?;
    let dc = GetDC(null_mut());
    let ok = BitBlt(shot.dc, 0, 0, b.2, b.3, dc, b.0, b.1, SRCCOPY);
    ReleaseDC(null_mut(), dc);
    if ok == 0 || full && (GetForegroundWindow() != hwnd || shot.black()) {
        None
    } else {
        Some(shot)
    }
}
