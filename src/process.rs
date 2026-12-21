use std::collections::BTreeSet;
use windows_sys::Win32::{
    Foundation::*,
    System::{SystemInformation::GetTickCount, Threading::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

#[derive(Clone)]
pub struct App {
    pub name: String,
    pub pid: u32,
    pub instance: String,
}

pub fn inspect(pid: u32) -> Option<App> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut path = [0u16; 4096];
        let mut len = path.len() as u32;
        let mut times = [FILETIME {
            dwHighDateTime: 0,
            dwLowDateTime: 0,
        }; 4];
        let ok = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut len) != 0
            && GetProcessTimes(
                handle,
                &mut times[0],
                &mut times[1],
                &mut times[2],
                &mut times[3],
            ) != 0;
        CloseHandle(handle);
        if !ok {
            return None;
        }
        let name = String::from_utf16_lossy(&path[..len as usize])
            .rsplit('\\')
            .next()?
            .to_owned();
        if matches!(
            name.to_ascii_lowercase().as_str(),
            "lockapp.exe" | "logonui.exe" | ""
        ) {
            return None;
        }
        let created =
            (u64::from(times[0].dwHighDateTime) << 32) | u64::from(times[0].dwLowDateTime);
        Some(App {
            name,
            pid,
            instance: format!("{pid}:{created}"),
        })
    }
}

// Only apps with visible top-level windows. No window captions in this list.
unsafe extern "system" fn collect(window: HWND, data: LPARAM) -> BOOL {
    if IsWindowVisible(window) != 0 && GetWindow(window, GW_OWNER).is_null() {
        let mut pid = 0;
        GetWindowThreadProcessId(window, &mut pid);
        if pid != std::process::id() {
            (*(data as *mut BTreeSet<u32>)).insert(pid);
        }
    }
    1
}

pub fn running() -> Vec<App> {
    let mut ids = BTreeSet::<u32>::new();
    unsafe {
        EnumWindows(Some(collect), &mut ids as *mut _ as LPARAM);
    }
    let mut list = ids.into_iter().filter_map(inspect).collect::<Vec<_>>();
    list.sort_by_cached_key(|app| app.name.to_lowercase());
    list
}

pub fn foreground() -> Option<(App, String)> {
    unsafe {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut info) == 0 || GetTickCount().wrapping_sub(info.dwTime) >= 300000 {
            return None;
        }
        let mut pid = 0;
        let window = GetForegroundWindow();
        GetWindowThreadProcessId(window, &mut pid);
        let app = inspect(pid)?;
        let manual = crate::LABELS
            .lock()
            .unwrap()
            .lookup(&app.instance, &app.name);
        let label = manual.unwrap_or_else(|| {
            if matches!(
                app.name.to_ascii_lowercase().as_str(),
                "java.exe" | "javaw.exe"
            ) {
                let mut caption = [0u16; 256];
                let n = GetWindowTextW(window, caption.as_mut_ptr(), caption.len() as i32);
                if let Some(game) =
                    crate::game::classify(&String::from_utf16_lossy(&caption[..n as usize]))
                {
                    return game.to_owned();
                }
            }
            app.name.clone()
        });
        Some((app, label))
    }
}
