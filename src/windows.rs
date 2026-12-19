//! Native Win32 window + GDI software bitmap; no installer, media player, DLL or font files.
use crate::{
    scene::{Scene, H, PERIOD, W},
    score,
    winaudio::Audio,
};
use std::{
    ffi::c_void,
    mem::{size_of, zeroed},
    path::PathBuf,
    ptr,
    time::Instant,
};
type Handle = isize;
#[repr(C)]
#[derive(Default, Copy, Clone)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
#[repr(C)]
#[derive(Default, Copy, Clone)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
struct Msg {
    hwnd: Handle,
    msg: u32,
    wp: usize,
    lp: isize,
    time: u32,
    pt: Point,
    private_: u32,
}
#[repr(C)]
struct WinClass {
    size: u32,
    style: u32,
    proc_: unsafe extern "system" fn(Handle, u32, usize, isize) -> isize,
    cls_extra: i32,
    wnd_extra: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    background: Handle,
    menu: *const u16,
    name: *const u16,
    icon_small: Handle,
}
#[repr(C)]
struct Paint {
    dc: Handle,
    erase: i32,
    rect: Rect,
    restore: i32,
    inc: i32,
    reserved: [u8; 32],
}
#[repr(C)]
struct Bmi {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bitcount: u16,
    compression: u32,
    image_size: u32,
    xppm: i32,
    yppm: i32,
    colors: u32,
    important: u32,
}
#[repr(C)]
struct MonitorInfo {
    size: u32,
    monitor: Rect,
    work: Rect,
    flags: u32,
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Handle;
}
#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(w: *const WinClass) -> u16;
    fn CreateWindowExW(
        ex: u32,
        c: *const u16,
        n: *const u16,
        s: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Handle,
        menu: Handle,
        inst: Handle,
        par: *mut c_void,
    ) -> Handle;
    fn DefWindowProcW(h: Handle, m: u32, w: usize, l: isize) -> isize;
    fn DestroyWindow(h: Handle) -> i32;
    fn ShowWindow(h: Handle, cmd: i32) -> i32;
    fn UpdateWindow(h: Handle) -> i32;
    fn GetMessageW(m: *mut Msg, h: Handle, from: u32, to: u32) -> i32;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn PostQuitMessage(x: i32);
    fn SetWindowLongPtrW(h: Handle, index: i32, n: isize) -> isize;
    fn GetWindowLongPtrW(h: Handle, idx: i32) -> isize;
    fn SetTimer(h: Handle, id: usize, millis: u32, cb: usize) -> usize;
    fn KillTimer(h: Handle, id: usize) -> i32;
    fn InvalidateRect(h: Handle, r: *const Rect, erase: i32) -> i32;
    fn GetClientRect(h: Handle, r: *mut Rect) -> i32;
    fn BeginPaint(h: Handle, p: *mut Paint) -> Handle;
    fn EndPaint(h: Handle, p: *const Paint) -> i32;
    fn GetDC(h: Handle) -> Handle;
    fn ReleaseDC(h: Handle, dc: Handle) -> i32;
    fn LoadCursorW(inst: Handle, r: *const u16) -> Handle;
    fn LoadIconW(inst: Handle, r: *const u16) -> Handle;
    fn GetWindowRect(h: Handle, r: *mut Rect) -> i32;
    fn AdjustWindowRectEx(r: *mut Rect, style: u32, menu: i32, ex: u32) -> i32;
    fn MonitorFromWindow(h: Handle, flags: u32) -> Handle;
    fn GetMonitorInfoW(m: Handle, i: *mut MonitorInfo) -> i32;
    fn SetWindowPos(h: Handle, a: Handle, x: i32, y: i32, w: i32, height: i32, flags: u32) -> i32;
    fn SystemParametersInfoW(a: u32, p: u32, r: *mut Rect, opts: u32) -> i32;
    fn SetProcessDPIAware() -> i32;
    fn IsIconic(h: Handle) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn StretchDIBits(
        d: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        b: *const c_void,
        bmi: *const Bmi,
        usage: u32,
        rop: u32,
    ) -> i32;
    fn PatBlt(d: Handle, x: i32, y: i32, w: i32, h: i32, op: u32) -> i32;
    fn SetStretchBltMode(d: Handle, mode: i32) -> i32;
    fn CreateCompatibleDC(d: Handle) -> Handle;
    fn CreateCompatibleBitmap(d: Handle, w: i32, h: i32) -> Handle;
    fn SelectObject(d: Handle, o: Handle) -> Handle;
    fn DeleteObject(o: Handle) -> i32;
    fn DeleteDC(d: Handle) -> i32;
    fn GetPixel(d: Handle, x: i32, y: i32) -> u32;
}
const WS_OVERLAPPEDWINDOW: u32 = 0x00cf0000;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn bmi() -> Bmi {
    Bmi {
        size: size_of::<Bmi>() as u32,
        width: W as i32,
        height: -(H as i32),
        planes: 1,
        bitcount: 32,
        compression: 0,
        image_size: 0,
        xppm: 0,
        yppm: 0,
        colors: 0,
        important: 0,
    }
}
struct State {
    sc: Scene,
    pix: Vec<u32>,
    audio: Audio,
    time: f64,
    last: Instant,
    paused: bool,
    muted: bool,
    full: Option<Rect>,
    ticks: u32,
    smoke: Option<PathBuf>,
    played: bool,
    passed: bool,
}
impl State {
    fn advance(&mut self) {
        let now = Instant::now();
        if !self.paused {
            self.time = (self.time + (now - self.last).as_secs_f64()).rem_euclid(PERIOD as f64);
        }
        self.last = now;
    }
    fn update_audio(&mut self) {
        if self.paused || self.muted {
            self.audio.stop();
        } else {
            self.played = self.audio.play_from(self.time, self.smoke.is_some());
        }
    }
    fn frame(&mut self) {
        self.sc.render(
            self.time as f32,
            self.muted || !self.audio.available(),
            self.paused,
            &mut self.pix,
        );
    }
}
unsafe fn blit(dc: Handle, r: Rect, buf: &[u32]) -> bool {
    let (cw, ch) = (r.right - r.left, r.bottom - r.top);
    if cw <= 0 || ch <= 0 {
        return false;
    }
    let scale = (cw as f64 / W as f64).min(ch as f64 / H as f64);
    let (w, h) = (
        (W as f64 * scale).round().max(1.) as i32,
        (H as f64 * scale).round().max(1.) as i32,
    );
    let (x, y) = ((cw - w) / 2, (ch - h) / 2);
    if x > 0 {
        PatBlt(dc, 0, 0, x, ch, 0x00000042);
        PatBlt(dc, x + w, 0, cw - x - w, ch, 0x00000042);
    }
    if y > 0 {
        PatBlt(dc, 0, 0, cw, y, 0x00000042);
        PatBlt(dc, 0, y + h, cw, ch - y - h, 0x00000042);
    }
    SetStretchBltMode(dc, 3);
    StretchDIBits(
        dc,
        x,
        y,
        w,
        h,
        0,
        0,
        W as i32,
        H as i32,
        buf.as_ptr().cast(),
        &bmi(),
        0,
        0x00cc0020,
    ) > 0
}
unsafe fn offscreen(hwnd: Handle, pix: &[u32]) -> bool {
    let dc = GetDC(hwnd);
    if dc == 0 {
        return false;
    }
    let mem = CreateCompatibleDC(dc);
    let bmp = CreateCompatibleBitmap(dc, W as i32, H as i32);
    if mem == 0 || bmp == 0 {
        if bmp != 0 {
            DeleteObject(bmp);
        }
        if mem != 0 {
            DeleteDC(mem);
        }
        ReleaseDC(hwnd, dc);
        return false;
    }
    let old = SelectObject(mem, bmp);
    let ok = blit(
        mem,
        Rect {
            left: 0,
            top: 0,
            right: W as i32,
            bottom: H as i32,
        },
        pix,
    );
    let idx = pix
        .iter()
        .enumerate()
        .find(|(_, p)| (**p & 0x00ff0000) > 0x00a00000)
        .map(|p| p.0)
        .unwrap_or_default();
    let p = pix[idx];
    let bgr = ((p & 255) << 16) | (p & 0x00ff00) | ((p >> 16) & 255);
    let g = GetPixel(mem, (idx % W) as i32, (idx / W) as i32);
    SelectObject(mem, old);
    DeleteObject(bmp);
    DeleteDC(mem);
    ReleaseDC(hwnd, dc);
    ok && g == bgr && idx > 0
}
unsafe fn set_full(h: Handle, s: &mut State) {
    if let Some(r) = s.full.take() {
        SetWindowLongPtrW(h, -16, (WS_OVERLAPPEDWINDOW | 0x10000000) as isize);
        SetWindowPos(
            h,
            0,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            0x0034,
        );
        return;
    }
    let mut r = Rect::default();
    GetWindowRect(h, &mut r);
    let mut m: MonitorInfo = zeroed();
    m.size = size_of::<MonitorInfo>() as u32;
    if GetMonitorInfoW(MonitorFromWindow(h, 2), &mut m) != 0 {
        s.full = Some(r);
        SetWindowLongPtrW(h, -16, (0x80000000u32 | 0x10000000) as isize);
        SetWindowPos(
            h,
            0,
            m.monitor.left,
            m.monitor.top,
            m.monitor.right - m.monitor.left,
            m.monitor.bottom - m.monitor.top,
            0x0034,
        );
    }
}
unsafe extern "system" fn proc_(h: Handle, msg: u32, wp: usize, lp: isize) -> isize {
    if msg == 2 {
        KillTimer(h, 1);
        PostQuitMessage(0);
        return 0;
    }
    if msg == 0x14 {
        return 1;
    }
    let ptr = GetWindowLongPtrW(h, -21) as *mut State;
    if ptr.is_null() {
        return DefWindowProcW(h, msg, wp, lp);
    }
    match msg {
        0x113 => {
            // timer
            let s = &mut *ptr;
            s.advance();
            s.ticks = s.ticks.saturating_add(1);
            if s.smoke.is_some() && s.ticks >= 5 {
                s.sc.render(16., false, false, &mut s.pix);
                let drawn = offscreen(h, &s.pix);
                s.passed = drawn && (!s.audio.available() || s.played);
                if let Some(path) = s.smoke.as_ref() {
                    let _=std::fs::write(path,format!("window=created\ntimer_ticks={}\ngdi_pixels={}\naudio_device={}\nsilent_pcm_submitted={}\n",s.ticks,drawn,s.audio.available(),s.played));
                }
                DestroyWindow(h);
                return 0;
            }
            if IsIconic(h) == 0 && !s.paused {
                s.frame();
                InvalidateRect(h, ptr::null(), 0);
            }
            0
        }
        0x0f => {
            let mut p: Paint = zeroed();
            let d = BeginPaint(h, &mut p);
            let mut r = Rect::default();
            GetClientRect(h, &mut r);
            if d != 0 {
                blit(d, r, &(*ptr).pix);
            }
            EndPaint(h, &p);
            0
        }
        0x100 => {
            // only key presses delivered to this window; ignore autorepeat
            if (lp as usize) & (1 << 30) != 0 {
                return 0;
            }
            let s = &mut *ptr;
            s.advance();
            match wp {
                0x1b => {
                    DestroyWindow(h);
                    return 0;
                }
                0x20 => {
                    s.paused = !s.paused;
                    s.update_audio();
                }
                0x4d => {
                    s.muted = !s.muted;
                    s.update_audio();
                }
                0x52 => {
                    s.time = 0.;
                    s.update_audio();
                }
                0x7a => {
                    set_full(h, s);
                }
                _ => return DefWindowProcW(h, msg, wp, lp),
            }
            s.frame();
            InvalidateRect(h, ptr::null(), 0);
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}
pub fn run(smoke: Option<PathBuf>) -> bool {
    unsafe {
        SetProcessDPIAware();
        let inst = GetModuleHandleW(ptr::null());
        let name = wide("SnowGlobe.WinterScene.v1");
        let mut icon = LoadIconW(inst, 101usize as *const u16);
        if icon == 0 {
            icon = LoadIconW(0, 32512usize as *const u16);
        }
        let wc = WinClass {
            size: size_of::<WinClass>() as u32,
            style: 3,
            proc_,
            cls_extra: 0,
            wnd_extra: 0,
            instance: inst,
            icon,
            cursor: LoadCursorW(0, 32512usize as *const u16),
            background: 0,
            menu: ptr::null(),
            name: name.as_ptr(),
            icon_small: icon,
        };
        if RegisterClassExW(&wc) == 0 {
            return false;
        }
        let mut work = Rect {
            left: 0,
            top: 0,
            right: 1152,
            bottom: 864,
        };
        SystemParametersInfoW(48, 0, &mut work, 0);
        let factor = ((work.bottom - work.top - 48).max(200) as f64 / H as f64)
            .min((work.right - work.left - 32).max(160) as f64 / W as f64)
            .min(1.0);
        let mut bounds = Rect {
            left: 0,
            top: 0,
            right: (W as f64 * factor) as i32,
            bottom: (H as f64 * factor) as i32,
        };
        AdjustWindowRectEx(&mut bounds, WS_OVERLAPPEDWINDOW, 0, 0);
        let (w, h) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
        let title = wide("SnowGlobe | M: Sound   Space: Pause   R: Restart   F11: Full screen");
        let hwnd = CreateWindowExW(
            0,
            name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            work.left + (work.right - work.left - w) / 2,
            work.top + (work.bottom - work.top - h) / 2,
            w,
            h,
            0,
            0,
            inst,
            ptr::null_mut(),
        );
        if hwnd == 0 {
            return false;
        }
        let mut sc = Scene::new();
        let mut pix = vec![0; W * H];
        sc.render(0., false, false, &mut pix);
        let mut st = Box::new(State {
            sc,
            pix,
            audio: Audio::new(score::render()),
            time: 0.,
            last: Instant::now(),
            paused: false,
            muted: false,
            full: None,
            ticks: 0,
            smoke,
            played: false,
            passed: false,
        });
        SetWindowLongPtrW(hwnd, -21, &mut *st as *mut State as isize);
        st.update_audio();
        st.last = Instant::now();
        if st.smoke.is_none() {
            ShowWindow(hwnd, 5);
            UpdateWindow(hwnd);
        }
        if SetTimer(hwnd, 1, 33, 0) == 0 {
            DestroyWindow(hwnd);
            return false;
        }
        let mut msg: Msg = zeroed();
        loop {
            let r = GetMessageW(&mut msg, 0, 0, 0);
            if r <= 0 {
                if r < 0 {
                    return false;
                }
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        st.smoke.is_none() || st.passed
    }
}
