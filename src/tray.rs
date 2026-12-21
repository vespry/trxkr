use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};
const CLICK: u32 = WM_APP + 721;
const MENU_OPEN: u32 = 1;
const MENU_EXIT: u32 = 2;
pub struct Tray(NOTIFYICONDATAW);

fn restore(hwnd: HWND) {
    unsafe {
        ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd);
    }
}

fn tray_menu(hwnd: HWND) {
    unsafe {
        let mut point: POINT = std::mem::zeroed();
        if GetCursorPos(&mut point) == 0 {
            return;
        }
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        AppendMenuW(menu, MF_STRING, MENU_OPEN as usize, windows_sys::w!("Open"));
        AppendMenuW(menu, MF_STRING, MENU_EXIT as usize, windows_sys::w!("Exit"));
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD,
            point.x,
            point.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        if cmd == MENU_OPEN as i32 {
            restore(hwnd);
        } else if cmd == MENU_EXIT as i32 {
            crate::QUIT.store(true, std::sync::atomic::Ordering::SeqCst);
            Shell_NotifyIconW(NIM_DELETE, &icon(hwnd));
            std::process::exit(0);
        }
    }
}

unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    w: usize,
    l: isize,
    id: usize,
    restart: usize,
) -> isize {
    if msg == CLICK {
        match l as u32 {
            WM_LBUTTONUP => restore(hwnd),
            WM_RBUTTONUP => tray_menu(hwnd),
            _ => {}
        }
        return 0;
    }
    if restart != 0 && msg as usize == restart {
        Shell_NotifyIconW(NIM_ADD, &icon(hwnd));
        ShowWindow(hwnd, SW_RESTORE);
    }
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(hwnd, Some(callback), id);
    }
    DefSubclassProc(hwnd, msg, w, l)
}
fn icon(hwnd: HWND) -> NOTIFYICONDATAW {
    unsafe {
        let mut data: NOTIFYICONDATAW = std::mem::zeroed();
        data.cbSize = std::mem::size_of_val(&data) as u32;
        data.hWnd = hwnd;
        data.uID = 1;
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        data.uCallbackMessage = CLICK;
        data.hIcon = LoadIconW(GetModuleHandleW(std::ptr::null()), 1 as _);
        if data.hIcon.is_null() {
            data.hIcon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
        }
        let tip = if crate::RUN.load(std::sync::atomic::Ordering::SeqCst) {
            "TRXKR · Tracking"
        } else {
            "TRXKR · Paused"
        };
        for (dst, c) in data.szTip.iter_mut().zip(tip.encode_utf16()) {
            *dst = c;
        }
        data
    }
}
impl Tray {
    pub fn hide(&self) {
        unsafe {
            ShowWindow(self.0.hWnd, SW_HIDE);
        }
    }
    pub fn new(cc: &eframe::CreationContext<'_>) -> Option<Self> {
        let RawWindowHandle::Win32(win) = cc.window_handle().ok()?.as_raw() else {
            return None;
        };
        let hwnd = win.hwnd.get() as HWND;
        let data = icon(hwnd);
        unsafe {
            let restart = RegisterWindowMessageW(windows_sys::w!("TaskbarCreated"));
            if SetWindowSubclass(hwnd, Some(callback), 1, restart as usize) == 0 {
                return None;
            }
            if Shell_NotifyIconW(NIM_ADD, &data) == 0 {
                RemoveWindowSubclass(hwnd, Some(callback), 1);
                return None;
            }
        }
        Some(Self(data))
    }
    pub fn update(&self) {
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &icon(self.0.hWnd));
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.0);
            RemoveWindowSubclass(self.0.hWnd, Some(callback), 1);
        }
    }
}
