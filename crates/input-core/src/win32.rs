//! Windows Raw Input capture. The only module in inputviz that uses `unsafe`.
//!
//! # What this does (and nothing more)
//!
//! A dedicated thread creates a hidden **message-only window owned by this
//! process** and calls `RegisterRawInputDevices` for keyboards (usage page 1,
//! usage 6) and mice (usage page 1, usage 2) with `RIDEV_INPUTSINK` (receive
//! input while another app is focused) and `RIDEV_DEVNOTIFY` (plug/unplug
//! notifications). `WM_INPUT` packets are read with `GetRawInputData`, decoded
//! by the platform-independent [`KeyboardDecoder`]/[`MouseDecoder`], and sent
//! to the async side over an unbounded channel (non-blocking, so the message
//! pump never waits).
//!
//! Devices are listed with `GetRawInputDeviceList`/`GetRawInputDeviceInfoW`.
//! For a friendly name, the device's own HID interface is opened with
//! **zero access rights** (`CreateFileW(path, 0, …)`), which only permits
//! queries such as `HidD_GetProductString`, then closed again.
//!
//! The session-lock notification (`WTSRegisterSessionNotification`) lets us
//! release held keys when Windows locks, since their key-ups never arrive.
//!
//! No hooks, no other processes, no injection. See `docs/SAFETY.md`.
//!
//! # Safety conventions
//!
//! Every `unsafe` block has a `// SAFETY:` comment. Nothing in the window
//! procedure may panic (a panic across `extern "system"` aborts the process),
//! so it uses `try_borrow_mut`, avoids `unwrap`, and recovers poisoned locks.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::thread::JoinHandle;

use shared::devices::{DeviceInfo, DeviceKind, DevicesSnapshot, KeyboardDetails, SharedDevices};
use shared::InputEvent;
use tokio::sync::mpsc::UnboundedSender;
use windows_sys::Win32::Devices::HumanInterfaceDevice::HidD_GetProductString;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_CLASS_ALREADY_EXISTS, ERROR_INSUFFICIENT_BUFFER, HANDLE, HWND,
    INVALID_HANDLE_VALUE, LPARAM, LRESULT, WPARAM,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
use windows_sys::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, GetRawInputDeviceList, RegisterRawInputDevices,
    HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTDEVICELIST, RAWINPUTHEADER, RAWKEYBOARD, RAWMOUSE,
    RIDEV_DEVNOTIFY, RIDEV_INPUTSINK, RIDEV_REMOVE, RIDI_DEVICEINFO, RIDI_DEVICENAME,
    RID_DEVICE_INFO, RID_INPUT, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetSystemMetrics, PostMessageW, PostQuitMessage, RegisterClassExW, GIDC_REMOVAL, HWND_MESSAGE,
    MSG, SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN, SM_CYVIRTUALSCREEN, WM_CLOSE, WM_DESTROY,
    WM_INPUT, WM_INPUT_DEVICE_CHANGE, WM_WTSSESSION_CHANGE, WNDCLASSEXW, WTS_SESSION_LOCK,
};

use crate::device::{self, CaptureFilter, Source};
use crate::keyboard::{KeyboardDecoder, RawKey};
use crate::mouse::{MouseDecoder, RawMouse, ScreenSize};
use crate::SharedFilter;

const USAGE_PAGE_GENERIC: u16 = 0x01;
const USAGE_MOUSE: u16 = 0x02;
const USAGE_KEYBOARD: u16 = 0x06;

/// A running capture thread. Dropping it stops capture.
pub struct Capture {
    hwnd: usize,
    thread: Option<JoinHandle<()>>,
}

impl Capture {
    /// Stop capturing and wait for the thread to exit.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if let Some(thread) = self.thread.take() {
            // SAFETY: PostMessageW is safe to call with any HWND value; if the
            // window is already gone it just fails.
            unsafe { PostMessageW(self.hwnd as HWND, WM_CLOSE, 0, 0) };
            let _ = thread.join();
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Start Raw Input capture on its own thread.
pub fn start(
    tx: UnboundedSender<InputEvent>,
    devices: SharedDevices,
    filter: SharedFilter,
) -> std::io::Result<Capture> {
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<std::io::Result<usize>>();
    let thread = std::thread::Builder::new()
        .name("raw-input".into())
        .spawn(move || run_thread(tx, devices, filter, ready_tx))?;
    match ready_rx.recv() {
        Ok(Ok(hwnd)) => Ok(Capture {
            hwnd,
            thread: Some(thread),
        }),
        Ok(Err(e)) => {
            let _ = thread.join();
            Err(e)
        }
        Err(_) => Err(std::io::Error::other(
            "raw input thread exited during startup",
        )),
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn run_thread(
    tx: UnboundedSender<InputEvent>,
    devices: SharedDevices,
    filter: SharedFilter,
    ready: std::sync::mpsc::Sender<std::io::Result<usize>>,
) {
    let hwnd = match create_window() {
        Ok(h) => h,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };

    let mut ctx = Ctx {
        tx,
        devices,
        filter,
        known: HashMap::new(),
        unknown_seen: HashSet::new(),
        keyboard: KeyboardDecoder::new(),
        mouse: MouseDecoder::new(),
        buf: Vec::new(),
        events: Vec::new(),
        active_keyboard: None,
        active_mouse: None,
    };
    ctx.refresh_devices();
    CTX.with(|c| *c.borrow_mut() = Some(ctx));

    if let Err(e) = register_devices(hwnd) {
        // SAFETY: hwnd is the window we created on this thread.
        unsafe { DestroyWindow(hwnd) };
        CTX.with(|c| *c.borrow_mut() = None);
        let _ = ready.send(Err(e));
        return;
    }
    // SAFETY: valid window handle owned by this thread. Failure is
    // non-fatal (we just miss lock notifications), so the result is only logged.
    if unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) } == 0 {
        tracing::debug!("session notifications unavailable");
    }

    let _ = ready.send(Ok(hwnd as usize));
    tracing::info!("raw input capture started");

    // SAFETY: MSG is plain data; all-zero is a valid initial value.
    let mut msg: MSG = unsafe { zeroed() };
    // SAFETY: standard message loop on the thread that owns the window.
    // GetMessageW returns 0 on WM_QUIT and -1 on error; both end the loop.
    while unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } > 0 {
        // SAFETY: msg was filled in by GetMessageW.
        unsafe { DispatchMessageW(&msg) };
    }

    unregister_devices();
    CTX.with(|c| *c.borrow_mut() = None);
    tracing::info!("raw input capture stopped");
}

fn create_window() -> std::io::Result<HWND> {
    let class_name = wide("inputviz_raw_input");
    // SAFETY: a null module name returns the handle of our own executable.
    let hinstance = unsafe { GetModuleHandleW(null()) };
    // SAFETY: WNDCLASSEXW is plain data; zero is valid for unused fields.
    let mut wc: WNDCLASSEXW = unsafe { zeroed() };
    wc.cbSize = size_of::<WNDCLASSEXW>() as u32;
    wc.lpfnWndProc = Some(wndproc);
    wc.hInstance = hinstance;
    wc.lpszClassName = class_name.as_ptr();
    // SAFETY: wc is fully initialized and class_name outlives the call.
    if unsafe { RegisterClassExW(&wc) } == 0 {
        // SAFETY: reads this thread's last-error value.
        let err = unsafe { GetLastError() };
        if err != ERROR_CLASS_ALREADY_EXISTS {
            return Err(std::io::Error::from_raw_os_error(err as i32));
        }
    }
    let title = wide("inputviz raw input");
    // SAFETY: class is registered; HWND_MESSAGE creates an invisible
    // message-only window that receives no broadcasts and is never shown.
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            hinstance,
            null(),
        )
    };
    if hwnd.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    Ok(hwnd)
}

fn register_devices(hwnd: HWND) -> std::io::Result<()> {
    let flags = RIDEV_INPUTSINK | RIDEV_DEVNOTIFY;
    let rids = [
        RAWINPUTDEVICE {
            usUsagePage: USAGE_PAGE_GENERIC,
            usUsage: USAGE_KEYBOARD,
            dwFlags: flags,
            hwndTarget: hwnd,
        },
        RAWINPUTDEVICE {
            usUsagePage: USAGE_PAGE_GENERIC,
            usUsage: USAGE_MOUSE,
            dwFlags: flags,
            hwndTarget: hwnd,
        },
    ];
    // SAFETY: pointer and count describe the local array; cbSize is correct.
    let ok = unsafe {
        RegisterRawInputDevices(
            rids.as_ptr(),
            rids.len() as u32,
            size_of::<RAWINPUTDEVICE>() as u32,
        )
    };
    if ok == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

fn unregister_devices() {
    let rids = [USAGE_KEYBOARD, USAGE_MOUSE].map(|usage| RAWINPUTDEVICE {
        usUsagePage: USAGE_PAGE_GENERIC,
        usUsage: usage,
        dwFlags: RIDEV_REMOVE,
        // Must be null with RIDEV_REMOVE.
        hwndTarget: null_mut(),
    });
    // SAFETY: as in register_devices.
    unsafe {
        RegisterRawInputDevices(
            rids.as_ptr(),
            rids.len() as u32,
            size_of::<RAWINPUTDEVICE>() as u32,
        )
    };
}

thread_local! {
    /// State for the window procedure. Lives on the capture thread only.
    static CTX: RefCell<Option<Ctx>> = const { RefCell::new(None) };
}

struct KnownDevice {
    id: String,
    is_virtual: bool,
}

struct Ctx {
    tx: UnboundedSender<InputEvent>,
    devices: SharedDevices,
    filter: SharedFilter,
    /// hDevice → identity, for every enumerated handle.
    known: HashMap<usize, KnownDevice>,
    /// Handles that sent input before we enumerated them (refresh once each).
    unknown_seen: HashSet<usize>,
    keyboard: KeyboardDecoder,
    mouse: MouseDecoder,
    /// Reused, 8-byte-aligned buffer for GetRawInputData.
    buf: Vec<u64>,
    events: Vec<InputEvent>,
    active_keyboard: Option<usize>,
    active_mouse: Option<usize>,
}

/// The window procedure. Must never panic.
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let with_ctx = |f: &mut dyn FnMut(&mut Ctx)| {
        CTX.with(|c| {
            if let Ok(mut guard) = c.try_borrow_mut() {
                if let Some(ctx) = guard.as_mut() {
                    f(ctx);
                }
            }
        });
    };
    match msg {
        WM_INPUT => {
            with_ctx(&mut |ctx| ctx.on_input(lparam as HRAWINPUT));
            // DefWindowProc must see WM_INPUT so the system can free the data.
            // SAFETY: forwarding the message we were given.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_INPUT_DEVICE_CHANGE => {
            with_ctx(&mut |ctx| {
                ctx.refresh_devices();
                if wparam as u32 == GIDC_REMOVAL {
                    // A removed keyboard can't send its key-ups.
                    ctx.release_all();
                }
            });
            0
        }
        WM_WTSSESSION_CHANGE => {
            if wparam as u32 == WTS_SESSION_LOCK {
                with_ctx(&mut |ctx| ctx.release_all());
            }
            0
        }
        WM_CLOSE => {
            // SAFETY: destroying our own window on its owning thread.
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_DESTROY => {
            // SAFETY: hwnd is still valid during WM_DESTROY.
            unsafe { WTSUnRegisterSessionNotification(hwnd) };
            // SAFETY: ends this thread's message loop.
            unsafe { PostQuitMessage(0) };
            0
        }
        // SAFETY: default handling for everything else.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

impl Ctx {
    fn filter(&self) -> CaptureFilter {
        match self.filter.read() {
            Ok(f) => f.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    fn release_all(&mut self) {
        let _ = self.tx.send(InputEvent::ReleaseAll);
    }

    fn on_input(&mut self, handle: HRAWINPUT) {
        let header_size = size_of::<RAWINPUTHEADER>() as u32;
        let mut size = 0u32;
        // SAFETY: a null data pointer asks for the required size only.
        let r = unsafe { GetRawInputData(handle, RID_INPUT, null_mut(), &mut size, header_size) };
        if r != 0 || size == 0 {
            return;
        }
        // Zeroed, at least size_of::<RAWINPUT>() bytes and 8-byte aligned, so
        // reading any union member below stays in bounds even if Windows
        // returned fewer bytes.
        let words = (size as usize).max(size_of::<RAWINPUT>()).div_ceil(8);
        self.buf.clear();
        self.buf.resize(words, 0);
        // SAFETY: the buffer holds at least `size` bytes.
        let got = unsafe {
            GetRawInputData(
                handle,
                RID_INPUT,
                self.buf.as_mut_ptr().cast::<c_void>(),
                &mut size,
                header_size,
            )
        };
        if got == u32::MAX || (got as usize) < size_of::<RAWINPUTHEADER>() {
            return;
        }
        // SAFETY: buf is aligned for u64 (≥ RAWINPUT's alignment), at least
        // size_of::<RAWINPUT>() bytes, and initialized (zeroed, then filled).
        let raw: &RAWINPUT = unsafe { &*self.buf.as_ptr().cast::<RAWINPUT>() };
        let device = raw.header.hDevice as usize;
        let payload = got as usize - size_of::<RAWINPUTHEADER>();

        match raw.header.dwType {
            RIM_TYPEKEYBOARD if payload >= size_of::<RAWKEYBOARD>() => {
                // SAFETY: dwType says the union holds a RAWKEYBOARD.
                let k = unsafe { raw.data.keyboard };
                let key = RawKey {
                    make_code: k.MakeCode,
                    flags: k.Flags,
                    vkey: k.VKey,
                };
                if !self.allowed(DeviceKind::Keyboard, device) {
                    return;
                }
                if let Some(event) = self.keyboard.decode(key) {
                    self.note_active(DeviceKind::Keyboard, device);
                    let _ = self.tx.send(event);
                }
            }
            RIM_TYPEMOUSE if payload >= size_of::<RAWMOUSE>() => {
                // SAFETY: dwType says the union holds a RAWMOUSE. The
                // button fields live in an anonymous union of plain integers.
                let (m, button_flags, button_data) = unsafe {
                    let m = raw.data.mouse;
                    (
                        m,
                        m.Anonymous.Anonymous.usButtonFlags,
                        m.Anonymous.Anonymous.usButtonData,
                    )
                };
                if !self.allowed(DeviceKind::Mouse, device) {
                    return;
                }
                let packet = RawMouse {
                    device,
                    flags: m.usFlags,
                    button_flags,
                    button_data,
                    last_x: m.lLastX,
                    last_y: m.lLastY,
                };
                let (screen, virtual_screen) = if m.usFlags & crate::mouse::MOUSE_MOVE_ABSOLUTE != 0
                {
                    screen_sizes()
                } else {
                    let zero = ScreenSize {
                        width: 0,
                        height: 0,
                    };
                    (zero, zero)
                };
                self.events.clear();
                self.mouse
                    .decode(packet, screen, virtual_screen, &mut self.events);
                if !self.events.is_empty() {
                    self.note_active(DeviceKind::Mouse, device);
                }
                for ev in self.events.drain(..) {
                    let _ = self.tx.send(ev);
                }
            }
            _ => {}
        }
    }

    fn allowed(&mut self, kind: DeviceKind, device: usize) -> bool {
        if device != 0 && !self.known.contains_key(&device) && self.unknown_seen.insert(device) {
            // Input from a handle we haven't listed yet: list again, once.
            self.refresh_devices();
        }
        let source = if device == 0 {
            Source::Injected
        } else {
            match self.known.get(&device) {
                Some(d) => Source::Known {
                    id: &d.id,
                    is_virtual: d.is_virtual,
                },
                None => Source::Unknown,
            }
        };
        self.filter().allows(kind, source)
    }

    fn note_active(&mut self, kind: DeviceKind, device: usize) {
        let slot = match kind {
            DeviceKind::Keyboard => &mut self.active_keyboard,
            DeviceKind::Mouse => &mut self.active_mouse,
        };
        if *slot == Some(device) {
            return;
        }
        *slot = Some(device);
        let id = self.known.get(&device).map(|d| d.id.clone());
        let mut snap = match self.devices.write() {
            Ok(s) => s,
            Err(p) => p.into_inner(),
        };
        match kind {
            DeviceKind::Keyboard => snap.active_keyboard = id,
            DeviceKind::Mouse => snap.active_mouse = id,
        }
    }

    fn refresh_devices(&mut self) {
        let iso = system_language_is_iso();
        let mut infos: Vec<DeviceInfo> = Vec::new();
        self.known.clear();
        for entry in list_devices() {
            let kind = match entry.dwType {
                RIM_TYPEKEYBOARD => DeviceKind::Keyboard,
                RIM_TYPEMOUSE => DeviceKind::Mouse,
                _ => continue,
            };
            let handle = entry.hDevice as usize;
            let Some(path) = device_name(entry.hDevice) else {
                continue;
            };
            let parsed = device::parse_device_path(&path);
            let keyboard = match kind {
                DeviceKind::Keyboard => keyboard_details(entry.hDevice),
                DeviceKind::Mouse => None,
            };
            self.known.insert(
                handle,
                KnownDevice {
                    id: parsed.stable_id.clone(),
                    is_virtual: parsed.is_virtual,
                },
            );
            // One physical keyboard often shows up as several handles with
            // the same id (e.g. extra HID collections): list it once and
            // keep the most informative key count.
            if let Some(existing) = infos
                .iter_mut()
                .find(|d| d.kind == kind && d.id == parsed.stable_id)
            {
                let better = match (&existing.keyboard, &keyboard) {
                    (Some(a), Some(b)) => b.total_keys > a.total_keys,
                    (None, Some(_)) => true,
                    _ => false,
                };
                if better {
                    existing.suggested_layout =
                        keyboard.as_ref().map(|k| device::suggest_layout(k, iso));
                    existing.keyboard = keyboard;
                }
                continue;
            }
            let name = product_string(&path).unwrap_or_else(|| fallback_name(kind, &parsed));
            infos.push(DeviceInfo {
                id: parsed.stable_id,
                name,
                kind,
                vendor_id: parsed.vendor_id,
                product_id: parsed.product_id,
                is_virtual: parsed.is_virtual,
                suggested_layout: keyboard.as_ref().map(|k| device::suggest_layout(k, iso)),
                keyboard,
            });
        }
        tracing::info!(
            keyboards = infos
                .iter()
                .filter(|d| d.kind == DeviceKind::Keyboard)
                .count(),
            mice = infos.iter().filter(|d| d.kind == DeviceKind::Mouse).count(),
            "input devices enumerated"
        );
        self.mouse.reset();
        let active_keyboard = self
            .active_keyboard
            .and_then(|h| self.known.get(&h))
            .map(|d| d.id.clone());
        let active_mouse = self
            .active_mouse
            .and_then(|h| self.known.get(&h))
            .map(|d| d.id.clone());
        let mut snap = match self.devices.write() {
            Ok(s) => s,
            Err(p) => p.into_inner(),
        };
        *snap = DevicesSnapshot {
            source: "raw-input".into(),
            devices: infos,
            active_keyboard,
            active_mouse,
            iso_language: iso,
        };
    }
}

fn fallback_name(kind: DeviceKind, parsed: &device::ParsedPath) -> String {
    let what = match kind {
        DeviceKind::Keyboard => "Keyboard",
        DeviceKind::Mouse => "Mouse",
    };
    if parsed.is_virtual && parsed.stable_id.contains("RDP_") {
        return format!("Remote Desktop {}", what.to_lowercase());
    }
    match (parsed.vendor_id, parsed.product_id) {
        (Some(v), Some(p)) => format!("{what} ({v:04X}:{p:04X})"),
        _ => what.to_owned(),
    }
}

fn screen_sizes() -> (ScreenSize, ScreenSize) {
    // SAFETY: GetSystemMetrics has no preconditions.
    unsafe {
        (
            ScreenSize {
                width: GetSystemMetrics(SM_CXSCREEN),
                height: GetSystemMetrics(SM_CYSCREEN),
            },
            ScreenSize {
                width: GetSystemMetrics(SM_CXVIRTUALSCREEN),
                height: GetSystemMetrics(SM_CYVIRTUALSCREEN),
            },
        )
    }
}

fn system_language_is_iso() -> bool {
    // SAFETY: 0 = the calling thread's layout; no preconditions.
    let hkl = unsafe { GetKeyboardLayout(0) } as usize;
    device::is_iso_language((hkl & 0xFFFF) as u16)
}

fn list_devices() -> Vec<RAWINPUTDEVICELIST> {
    let entry_size = size_of::<RAWINPUTDEVICELIST>() as u32;
    // Devices can appear between the two calls; retry a few times.
    for _ in 0..4 {
        let mut count = 0u32;
        // SAFETY: null list pointer asks for the count only.
        if unsafe { GetRawInputDeviceList(null_mut(), &mut count, entry_size) } == u32::MAX {
            return Vec::new();
        }
        // SAFETY: RAWINPUTDEVICELIST is plain data (a handle and a u32).
        let mut list: Vec<RAWINPUTDEVICELIST> = vec![unsafe { zeroed() }; count as usize];
        // SAFETY: the list has room for `count` entries.
        let got = unsafe { GetRawInputDeviceList(list.as_mut_ptr(), &mut count, entry_size) };
        if got == u32::MAX {
            // SAFETY: reads this thread's last-error value.
            if unsafe { GetLastError() } == ERROR_INSUFFICIENT_BUFFER {
                continue;
            }
            return Vec::new();
        }
        list.truncate(got as usize);
        return list;
    }
    Vec::new()
}

fn device_name(handle: HANDLE) -> Option<String> {
    let mut chars = 0u32;
    // SAFETY: null buffer asks for the length in characters.
    unsafe { GetRawInputDeviceInfoW(handle, RIDI_DEVICENAME, null_mut(), &mut chars) };
    if chars == 0 || chars > 4096 {
        return None;
    }
    let mut buf = vec![0u16; chars as usize];
    // SAFETY: buf holds `chars` UTF-16 units, as requested.
    let got = unsafe {
        GetRawInputDeviceInfoW(
            handle,
            RIDI_DEVICENAME,
            buf.as_mut_ptr().cast::<c_void>(),
            &mut chars,
        )
    };
    if got == 0 || got == u32::MAX {
        return None;
    }
    let len = (got as usize).min(buf.len());
    let name = String::from_utf16_lossy(&buf[..len]);
    Some(name.trim_end_matches('\0').to_owned())
}

fn keyboard_details(handle: HANDLE) -> Option<KeyboardDetails> {
    // SAFETY: RID_DEVICE_INFO is plain data.
    let mut info: RID_DEVICE_INFO = unsafe { zeroed() };
    info.cbSize = size_of::<RID_DEVICE_INFO>() as u32;
    let mut size = info.cbSize;
    // SAFETY: info is a correctly sized RID_DEVICE_INFO with cbSize set.
    let got = unsafe {
        GetRawInputDeviceInfoW(
            handle,
            RIDI_DEVICEINFO,
            (&mut info as *mut RID_DEVICE_INFO).cast::<c_void>(),
            &mut size,
        )
    };
    if got == u32::MAX || got == 0 || info.dwType != RIM_TYPEKEYBOARD {
        return None;
    }
    // SAFETY: dwType says the union holds keyboard info.
    let k = unsafe { info.Anonymous.keyboard };
    Some(KeyboardDetails {
        kb_type: k.dwType,
        kb_subtype: k.dwSubType,
        mode: k.dwKeyboardMode,
        function_keys: k.dwNumberOfFunctionKeys,
        indicators: k.dwNumberOfIndicators,
        total_keys: k.dwNumberOfKeysTotal,
    })
}

/// The HID product string, e.g. "G915 TKL". Opens the device interface with
/// zero access rights (query only) and closes it immediately.
fn product_string(path: &str) -> Option<String> {
    let wpath = wide(path);
    // SAFETY: wpath is NUL-terminated; zero desired access only allows
    // attribute queries; no template handle.
    let handle = unsafe {
        CreateFileW(
            wpath.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE || handle.is_null() {
        return None;
    }
    let mut buf = [0u16; 127];
    // SAFETY: valid handle; buffer length is given in bytes.
    let ok = unsafe {
        HidD_GetProductString(
            handle,
            buf.as_mut_ptr().cast::<c_void>(),
            (buf.len() * 2) as u32,
        )
    };
    // SAFETY: closing the handle we opened above.
    unsafe { CloseHandle(handle) };
    if !ok {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(&buf[..len]).trim().to_owned();
    (!s.is_empty()).then_some(s)
}
