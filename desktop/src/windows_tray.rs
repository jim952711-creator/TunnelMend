//! The tray lives on eframe's window thread. Callbacks only queue intent;
//! the same worker handles the main window, the tray and confirmed shutdown.
use crate::menu::{Action, State};
use eframe::egui::Context;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    cell::Cell,
    ptr::{null, null_mut},
    rc::Rc,
    sync::atomic::{AtomicPtr, Ordering},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};

const CALLBACK: u32 = WM_APP + 0x45;
const ID: usize = 1;
const PROPERTY: *const u16 = w!("TunnelMend.Desktop.Tray.1");

// Hidden windows may not get invalidation-driven WM_PAINT. Wake the UI
// explicitly when the worker has a reply, including stop confirmation.
static HIDDEN: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(null_mut());

pub fn wake_hidden() {
    let hwnd = HIDDEN.load(Ordering::Acquire);
    if !hwnd.is_null() {
        unsafe {
            PostMessageW(hwnd, WM_PAINT, 0, 0);
        }
    }
}

pub fn restore_existing() -> bool {
    unsafe {
        let hwnd = FindWindowW(null(), w!("TunnelMend"));
        if hwnd.is_null() || GetPropW(hwnd, PROPERTY).is_null() {
            return false;
        }
        ShowWindowAsync(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd);
        true
    }
}

struct Data {
    hwnd: HWND,
    ctx: Context,
    state: Cell<State>,
    pending: Cell<Option<Action>>,
    registered: Cell<bool>,
    taskbar_created: u32,
}
pub struct Tray(Rc<Data>);

impl Tray {
    pub fn install(ctx: &Context, frame: &eframe::Frame) -> Option<Self> {
        let RawWindowHandle::Win32(handle) = frame.window_handle().ok()?.as_raw() else {
            return None;
        };
        let hwnd = handle.hwnd.get() as HWND;
        // SAFETY: install and remove on the owning thread. The Rc keeps the
        // callback data at a stable address until the subclass is removed.
        unsafe {
            let restarted = RegisterWindowMessageW(w!("TaskbarCreated"));
            let data = Rc::new(Data {
                hwnd,
                ctx: ctx.clone(),
                state: Cell::new(State::Loading),
                pending: Cell::new(None),
                registered: Cell::new(false),
                taskbar_created: restarted,
            });
            if SetWindowSubclass(hwnd, Some(callback), ID, Rc::as_ptr(&data) as usize) == 0 {
                return None;
            }
            if restarted != 0 {
                ChangeWindowMessageFilterEx(hwnd, restarted, MSGFLT_ALLOW, null_mut());
            }
            SetPropW(hwnd, PROPERTY, hwnd);
            let tray = Self(data);
            tray.0.publish();
            Some(tray)
        }
    }

    pub fn take_request(&self) -> Option<Action> {
        self.0.pending.take()
    }

    pub fn update(&self, state: State) {
        if self.0.state.replace(state) != state || !self.0.registered.get() {
            self.0.publish();
        }
    }
    pub fn hide(&self) {
        // Never hide the only way to operate the VPN if Explorer is down.
        self.0.publish();
        if self.0.registered.get() {
            unsafe {
                HIDDEN.store(self.0.hwnd, Ordering::Release);
                ShowWindow(self.0.hwnd, SW_HIDE);
            }
        }
    }
    pub fn show(&self) {
        self.0.show();
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        HIDDEN.store(null_mut(), Ordering::Release);
        unsafe {
            RemoveWindowSubclass(self.0.hwnd, Some(callback), ID);
            RemovePropW(self.0.hwnd, PROPERTY);
            Shell_NotifyIconW(NIM_DELETE, &self.0.notification());
        }
    }
}

impl Data {
    fn notification(&self) -> NOTIFYICONDATAW {
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.uID = ID as u32;
        data.hWnd = self.hwnd;
        data.uCallbackMessage = CALLBACK;
        data.uFlags = NIF_MESSAGE | NIF_TIP | NIF_ICON;
        let tip = format!("TunnelMend · {}", self.state.get().labels().0);
        for (slot, ch) in data.szTip.iter_mut().zip(tip.encode_utf16()) {
            *slot = ch;
        }
        data
    }
    fn publish(&self) {
        let mut data = self.notification();
        // Shell copies the icon during the call.
        unsafe {
            data.hIcon = icon(self.state.get());
            let added = !data.hIcon.is_null()
                && (Shell_NotifyIconW(NIM_MODIFY, &data) != 0
                    || Shell_NotifyIconW(NIM_ADD, &data) != 0);
            if !data.hIcon.is_null() {
                DestroyIcon(data.hIcon);
            }
            self.registered.set(added);
            if !added && IsWindowVisible(self.hwnd) == 0 {
                self.show();
            }
        }
    }
    fn show(&self) {
        unsafe {
            ShowWindow(
                self.hwnd,
                if IsIconic(self.hwnd) != 0 {
                    SW_RESTORE
                } else {
                    SW_SHOW
                },
            );
            SetForegroundWindow(self.hwnd);
        }
        self.ctx.request_repaint();
    }
    fn popup(&self) {
        let (label, _, toggle, action) = self.state.get().labels();
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let add = |id: usize, title: &str, enabled: bool| {
                let s: Vec<_> = title.encode_utf16().chain([0]).collect();
                AppendMenuW(
                    menu,
                    if enabled { MF_STRING } else { MF_GRAYED },
                    id,
                    s.as_ptr(),
                );
            };
            add(0, &format!("TunnelMend · {label}"), false);
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            add(1, toggle, action.is_some());
            add(2, "打开 TunnelMend", true);
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            add(3, "断开 VPN 并退出", self.state.get() != State::Quitting);
            let mut pos = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pos);
            SetForegroundWindow(self.hwnd);
            let id = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
                pos.x,
                pos.y,
                0,
                self.hwnd,
                null(),
            );
            DestroyMenu(menu);
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            let request = match id {
                1 => action,
                2 => {
                    self.show();
                    None
                }
                3 => Some(Action::Quit),
                _ => None,
            };
            if let Some(request) = request
                && (self.pending.get().is_none() || request == Action::Quit)
            {
                self.pending.set(Some(request));
                self.ctx.request_repaint();
                PostMessageW(self.hwnd, WM_PAINT, 0, 0);
            }
        }
    }
}

unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    ptr: usize,
) -> LRESULT {
    // Only winit's own window is subclassed. Keep a strong reference across
    // the modal menu loop in case it dispatches nested window messages.
    unsafe {
        let ptr = ptr as *const Data;
        Rc::increment_strong_count(ptr);
        let data = Rc::from_raw(ptr);
        if msg == CALLBACK && wp == ID {
            match lp as u32 {
                WM_LBUTTONUP => data.show(),
                WM_RBUTTONUP | WM_CONTEXTMENU => data.popup(),
                _ => {}
            }
            return 0;
        }
        if msg != 0 && msg == data.taskbar_created {
            data.publish();
        }
        if msg == WM_NCDESTROY || (msg == WM_SHOWWINDOW && wp != 0) {
            HIDDEN.store(null_mut(), Ordering::Release);
        }
        if msg == WM_NCDESTROY {
            Shell_NotifyIconW(NIM_DELETE, &data.notification());
            RemoveWindowSubclass(hwnd, Some(callback), id);
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}

// High-contrast shield with a check, dash, or clock. CreateIcon consumes
// bottom-up rows of BGRA pixels and a word-aligned monochrome AND mask.
fn icon(state: State) -> HICON {
    let mut pixels = [0u32; 32 * 32];
    let mut mask = [255u8; 128];
    for y in 1i32..31 {
        for x in 1i32..31 {
            let dx = x - 16;
            let dy = y - 15;
            if dx.abs() > 13
                || y < 2 + dx.abs() / 3
                || (dy > 2 && dx * dx + dy * dy > 216)
                || y > 30 - dx.abs() / 2
            {
                continue;
            }
            let (color, mark) = match state {
                State::Connected => (
                    0xff008574,
                    (-8..=-2).contains(&dx) && (dy - dx - 6).abs() <= 2
                        || (-2..=8).contains(&dx) && (dy + dx - 2).abs() <= 2,
                ),
                State::Disconnected => (0xff596d83, dx.abs() <= 7 && dy.abs() <= 2),
                State::Unavailable | State::Setup => (
                    0xffbf4525,
                    dx.abs() <= 2 && (-7..=7).contains(&dy) && !(2..=3).contains(&dy),
                ),
                _ => (
                    0xffbc6b06,
                    (dx.abs() <= 1 && (-7..=1).contains(&dy))
                        || (dy.abs() <= 1 && (0..=6).contains(&dx)),
                ),
            };
            let i = ((31 - y) * 32 + x) as usize;
            pixels[i] = if mark { 0xffffffff } else { color };
            mask[i / 8] &= !(0x80 >> (i % 8));
        }
    }
    unsafe {
        CreateIcon(
            GetModuleHandleW(null()),
            32,
            32,
            1,
            32,
            mask.as_ptr(),
            pixels.as_ptr().cast(),
        )
    }
}
