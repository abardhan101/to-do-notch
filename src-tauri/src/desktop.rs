use std::{
    cell::{Cell, RefCell},
    io, ptr,
};

use tauri::{
    menu::{CheckMenuItem, Menu, MenuBuilder, SubmenuBuilder},
    AppHandle, Manager, WebviewWindow,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, RECT},
    Graphics::{
        Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS},
        Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONULL},
    },
    System::Threading::CreateMutexW,
    UI::{
        Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK},
        Input::KeyboardAndMouse::{
            RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VK_F9,
            VK_SPACE,
        },
        WindowsAndMessaging::{
            GetClassNameW, GetForegroundWindow, GetShellWindow, IsIconic,
            EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT,
        },
    },
};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

pub const TRAY: &str = "notch-tray";
const PREFS: &str = "Software\\To-Do Notch";
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_NAME: &str = "To-Do Notch";
const SHORTCUTS: [(&str, u32, u32); 3] = [
    ("Ctrl+Alt+Space", MOD_CONTROL | MOD_ALT, VK_SPACE as u32),
    ("Ctrl+Shift+Space", MOD_CONTROL | MOD_SHIFT, VK_SPACE as u32),
    ("Ctrl+Alt+F9", MOD_CONTROL | MOD_ALT, VK_F9 as u32),
];
const HOTKEY_BASE: i32 = 71;

thread_local! {
    static SHORTCUT: Cell<Option<usize>> = const { Cell::new(None) };
    static HOOKS: RefCell<Vec<HWINEVENTHOOK>> = const { RefCell::new(Vec::new()) };
}

fn preferences() -> io::Result<RegKey> {
    RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(PREFS)
        .map(|(key, _)| key)
}

pub fn saved_display() -> Option<String> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(PREFS)
        .ok()?
        .get_value("Display")
        .ok()
}

pub fn save_display(name: &str) -> io::Result<()> {
    preferences()?.set_value("Display", &name)
}

pub fn startup_enabled() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN)
        .and_then(|key| key.get_value::<String, _>(RUN_NAME))
        .is_ok()
}

pub fn toggle_startup() -> io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN)?;
    update_startup(&key, !startup_enabled(), &std::env::current_exe()?)
}

fn update_startup(key: &RegKey, enabled: bool, executable: &std::path::Path) -> io::Result<()> {
    if enabled {
        key.set_value(RUN_NAME, &format!("\"{}\"", executable.display()))
    } else {
        key.delete_value(RUN_NAME)
    }
}

fn register(hwnd: HWND, index: usize) -> io::Result<()> {
    let (_, modifiers, key) = SHORTCUTS[index];
    if unsafe {
        RegisterHotKey(
            hwnd,
            HOTKEY_BASE + index as i32,
            modifiers | MOD_NOREPEAT,
            key,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn restore_shortcut(hwnd: HWND) -> io::Result<()> {
    let saved: u32 = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(PREFS)
        .and_then(|key| key.get_value("Shortcut"))
        .unwrap_or(0);
    let index = (saved as usize).min(SHORTCUTS.len() - 1);
    if saved as usize == SHORTCUTS.len() {
        return Ok(());
    }
    register(hwnd, index)?;
    SHORTCUT.set(Some(index));
    Ok(())
}

pub fn set_shortcut(window: &WebviewWindow, index: usize) -> Result<(), String> {
    if index > SHORTCUTS.len() {
        return Err("Unknown shortcut".into());
    }
    let next = (index < SHORTCUTS.len()).then_some(index);
    let previous = SHORTCUT.get();
    if next == previous {
        return Ok(());
    }
    let hwnd = window.hwnd().map_err(|error| error.to_string())?.0 as HWND;
    if let Some(index) = next {
        register(hwnd, index).map_err(|_| format!("{} is already in use", SHORTCUTS[index].0))?;
    }
    if let Err(error) = preferences().and_then(|key| key.set_value("Shortcut", &(index as u32))) {
        if let Some(index) = next {
            unsafe { UnregisterHotKey(hwnd, HOTKEY_BASE + index as i32) };
        }
        return Err(error.to_string());
    }
    if let Some(index) = previous {
        unsafe { UnregisterHotKey(hwnd, HOTKEY_BASE + index as i32) };
    }
    SHORTCUT.set(next);
    Ok(())
}

pub fn handles_hotkey(id: usize) -> bool {
    SHORTCUT
        .get()
        .is_some_and(|index| id == HOTKEY_BASE as usize + index)
}

pub fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let startup = CheckMenuItem::with_id(
        app,
        "startup",
        "Start with Windows",
        true,
        startup_enabled(),
        None::<&str>,
    )?;
    let mut shortcuts = SubmenuBuilder::new(app, "Global shortcut");
    for (index, label) in SHORTCUTS
        .iter()
        .map(|entry| entry.0)
        .chain(["Off"])
        .enumerate()
    {
        let selected = SHORTCUT.get().unwrap_or(SHORTCUTS.len()) == index;
        let item = CheckMenuItem::with_id(
            app,
            format!("shortcut-{index}"),
            label,
            true,
            selected,
            None::<&str>,
        )?;
        shortcuts = shortcuts.item(&item);
    }
    let screens = SubmenuBuilder::new(app, "Display");
    let preferred = saved_display();
    let mut screens = screens.item(&CheckMenuItem::with_id(
        app,
        "display-primary",
        "Primary display",
        true,
        preferred.is_none(),
        None::<&str>,
    )?);
    if let Some(window) = app.get_webview_window("notch") {
        for display in window.available_monitors()? {
            if let Some(name) = display.name() {
                let item = CheckMenuItem::with_id(
                    app,
                    format!("display:{name}"),
                    name,
                    true,
                    preferred.as_ref() == Some(name),
                    None::<&str>,
                )?;
                screens = screens.item(&item);
            }
        }
    }
    MenuBuilder::new(app)
        .item(&startup)
        .item(&shortcuts.build()?)
        .item(&screens.build()?)
        .separator()
        .text("quit", "Quit To-Do Notch")
        .build()
}

pub fn clear_display() -> io::Result<()> {
    match preferences()?.delete_value("Display") {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn covers_monitor(window: RECT, monitor: RECT) -> bool {
    (i64::from(window.left) - i64::from(monitor.left)).abs() <= 2
        && (i64::from(window.top) - i64::from(monitor.top)).abs() <= 2
        && (i64::from(window.right) - i64::from(monitor.right)).abs() <= 2
        && (i64::from(window.bottom) - i64::from(monitor.bottom)).abs() <= 2
}

pub fn fullscreen_on(notch: HWND, target: RECT) -> bool {
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.is_null()
            || foreground == notch
            || foreground == GetShellWindow()
            || IsIconic(foreground) != 0
        {
            return false;
        }
        let mut class = [0u16; 128];
        let count =
            GetClassNameW(foreground, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
        if matches!(
            String::from_utf16_lossy(&class[..count]).as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return false;
        }
        let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTONULL);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if monitor.is_null()
            || GetMonitorInfoW(monitor, &mut info) == 0
            || !covers_monitor(info.rcMonitor, target)
        {
            return false;
        }
        let mut bounds = RECT::default();
        let result = DwmGetWindowAttribute(
            foreground,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&mut bounds as *mut RECT).cast(),
            std::mem::size_of::<RECT>() as u32,
        );
        if result < 0
            && windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(foreground, &mut bounds)
                == 0
        {
            return false;
        }
        covers_monitor(bounds, target)
    }
}

unsafe extern "system" fn window_changed(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if event == EVENT_SYSTEM_FOREGROUND
        || (object == 0 && child == 0 && hwnd == unsafe { GetForegroundWindow() })
    {
        crate::notch::refresh_visibility();
    }
}

pub fn watch_fullscreen() {
    HOOKS.with(|hooks| {
        for event in [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_LOCATIONCHANGE] {
            let hook = unsafe {
                SetWinEventHook(
                    event,
                    event,
                    ptr::null_mut(),
                    Some(window_changed),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                )
            };
            if !hook.is_null() {
                hooks.borrow_mut().push(hook);
            }
        }
    });
}

pub fn cleanup(hwnd: HWND) {
    if let Some(index) = SHORTCUT.replace(None) {
        unsafe { UnregisterHotKey(hwnd, HOTKEY_BASE + index as i32) };
    }
    let _ = HOOKS.try_with(|hooks| {
        for hook in hooks.borrow_mut().drain(..) {
            unsafe { UnhookWinEvent(hook) };
        }
    });
}

pub struct Instance(HANDLE);
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub fn single_instance(identifier: &str) -> io::Result<Option<Instance>> {
    let name: Vec<u16> = format!("Local\\{identifier}.instance")
        .encode_utf16()
        .chain([0])
        .collect();
    let (handle, error) = unsafe {
        let handle = CreateMutexW(ptr::null(), 0, name.as_ptr());
        (handle, GetLastError())
    };
    if handle.is_null() {
        return Err(io::Error::from_raw_os_error(error as i32));
    }
    let instance = Instance(handle);
    Ok((error != ERROR_ALREADY_EXISTS).then_some(instance))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_registry_value_round_trips_with_a_quoted_path() {
        let root = RegKey::predef(HKEY_CURRENT_USER);
        let name = format!("Software\\To-Do Notch test {}", uuid::Uuid::new_v4());
        {
            let (key, _) = root.create_subkey(&name).unwrap();
            let executable = std::path::Path::new(r"C:\A Folder\todo-notch.exe");
            update_startup(&key, true, executable).unwrap();
            assert_eq!(
                key.get_value::<String, _>(RUN_NAME).unwrap(),
                format!("\"{}\"", executable.display())
            );
            update_startup(&key, false, executable).unwrap();
            assert_eq!(
                key.get_value::<String, _>(RUN_NAME).unwrap_err().kind(),
                io::ErrorKind::NotFound
            );
        }
        root.delete_subkey(&name).unwrap();
    }

    #[test]
    fn fullscreen_uses_bounds_including_negative_monitor_coordinates() {
        let monitor = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        assert!(covers_monitor(monitor, monitor));
        assert!(!covers_monitor(
            RECT {
                bottom: 1040,
                ..monitor
            },
            monitor
        ));
        assert!(!covers_monitor(
            RECT {
                left: 0,
                right: 1920,
                ..monitor
            },
            monitor
        ));
    }
}
