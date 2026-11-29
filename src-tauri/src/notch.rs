use std::{cell::RefCell, io, sync::Mutex};

use kurbo::{flatten, BezPath, PathEl, Point, Shape};
use tauri::{tray::TrayIconBuilder, AppHandle, Emitter, Manager, Monitor, WebviewWindow};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{CreatePolygonRgn, DeleteObject, SetWindowRgn, WINDING},
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            GetWindowLongW, GetWindowRect, IsWindowVisible, SetWindowLongW, SetWindowPos,
            ShowWindow, GWL_EXSTYLE, HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE,
            SWP_SHOWWINDOW, SW_HIDE, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_HOTKEY, WM_NCDESTROY,
            WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
        },
    },
};

use crate::{
    desktop, media, volume, weather,
    tasks::{self, TaskStore},
};

#[derive(Clone)]
struct Outline {
    width: f64,
    height: f64,
    viewport_width: f64,
    viewport_height: f64,
    points: Vec<Point>,
}

impl Outline {
    fn parse(
        data: &str,
        width: u32,
        height: u32,
        viewport_width: u32,
        viewport_height: u32,
    ) -> Result<Self, String> {
        if !(170..=360).contains(&width)
            || !(30..=400).contains(&height)
            || !(width..=360).contains(&viewport_width)
            || !(height..=400).contains(&viewport_height)
            || data.len() > 2048
        {
            return Err("Invalid notch dimensions or path length".into());
        }
        let width = f64::from(width);
        let height = f64::from(height);
        let path = BezPath::from_svg(data).map_err(|error| error.to_string())?;
        if path.elements().iter().any(|element| !element.is_finite()) {
            return Err("Invalid notch outline".into());
        }
        let bounds = path.bounding_box();
        if bounds.x0 < -0.01
            || bounds.y0 < -0.01
            || bounds.x1 > width + 0.01
            || bounds.y1 > height + 0.01
        {
            return Err("Notch outline exceeds the window bounds".into());
        }
        let mut points = Vec::new();
        flatten(path.elements().iter().copied(), 0.05, |element| {
            if let PathEl::MoveTo(point) | PathEl::LineTo(point) = element {
                points.push(point);
            }
        });
        if points.len() < 3 || points.len() > 512 {
            return Err("Invalid notch outline".into());
        }
        Ok(Self {
            width,
            height,
            viewport_width: f64::from(viewport_width),
            viewport_height: f64::from(viewport_height),
            points,
        })
    }
}

#[derive(Clone, Default)]
struct Placement {
    outline: Option<Outline>,
    display: Option<String>,
}

#[derive(Default)]
struct Notch(Mutex<Placement>);

impl Notch {
    fn placement(&self) -> Placement {
        self.0.lock().unwrap().clone()
    }

    fn update(&self, next: Placement) {
        *self.0.lock().unwrap() = next;
    }

    fn apply(&self, window: &WebviewWindow, placement: &Placement) -> Result<(), String> {
        let Some(shape) = &placement.outline else {
            return Ok(());
        };
        let display = monitor(window, placement.display.as_deref())?;
        let target = monitor_rect(&display);
        let dpi = display.scale_factor();
        let (x, y, width, height) =
            anchored_bounds(target, dpi, shape.viewport_width, shape.viewport_height);
        let visible_width = (shape.width * dpi).round();
        let visible_height = (shape.height * dpi).round();
        let inset = (f64::from(width) - visible_width) / 2.0;
        let hwnd = window.hwnd().map_err(|error| error.to_string())?.0 as HWND;
        if desktop::fullscreen_on(hwnd, target) {
            unsafe { ShowWindow(hwnd, SW_HIDE) };
            return Ok(());
        }
        let mut bounds = RECT::default();
        let visible = unsafe { IsWindowVisible(hwnd) } != 0;
        let stationary = visible
            && unsafe { GetWindowRect(hwnd, &mut bounds) } != 0
            && (bounds.left, bounds.top, bounds.right, bounds.bottom)
                == (x, y, x + width, y + height);

        let points: Vec<_> = shape
            .points
            .iter()
            .map(|point| POINT {
                x: (inset + point.x * visible_width / shape.width).round() as i32,
                y: (point.y * visible_height / shape.height).round() as i32,
            })
            .collect();

        // The window region excludes transparent pixels from hit testing, including WebView2's child window.
        let region = unsafe { CreatePolygonRgn(points.as_ptr(), points.len() as i32, WINDING) };
        if region.is_null() {
            return Err("Could not create the notch window region".into());
        }
        if unsafe { SetWindowRgn(hwnd, region, stationary.into()) } == 0 {
            unsafe { DeleteObject(region) };
            return Err(io::Error::last_os_error().to_string());
        }
        // Windows owns the region after SetWindowRgn succeeds.
        if stationary {
            return Ok(());
        }
        let mut flags = SWP_NOACTIVATE;
        if !visible {
            // The shell sees this as a tray utility even when the HWND is shown directly.
            let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
            let tray_style = (style & !WS_EX_APPWINDOW) | WS_EX_TOOLWINDOW;
            if tray_style != style {
                unsafe { SetWindowLongW(hwnd, GWL_EXSTYLE, tray_style as i32) };
                flags |= SWP_FRAMECHANGED;
            }
            flags |= SWP_SHOWWINDOW;
        }
        if unsafe { SetWindowPos(hwnd, HWND_TOPMOST, x, y, width, height, flags) } == 0 {
            return Err(io::Error::last_os_error().to_string());
        }
        Ok(())
    }
}

fn monitor(window: &WebviewWindow, preferred: Option<&str>) -> Result<Monitor, String> {
    if let Some(name) = preferred {
        let displays = window
            .available_monitors()
            .map_err(|error| error.to_string())?;
        if let Some(display) = displays
            .into_iter()
            .find(|display| display.name().map(String::as_str) == Some(name))
        {
            return Ok(display);
        }
    }
    window
        .primary_monitor()
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "No primary monitor available".into())
}

#[tauri::command]
fn set_notch(
    window: WebviewWindow,
    width: u32,
    height: u32,
    path: &str,
    viewport_width: u32,
    viewport_height: u32,
) -> Result<(), String> {
    let state = window.state::<Notch>();
    let mut next = state.placement();
    next.outline = Some(Outline::parse(
        path,
        width,
        height,
        viewport_width,
        viewport_height,
    )?);
    state.apply(&window, &next)?;
    state.update(next);
    Ok(())
}

fn monitor_rect(display: &Monitor) -> RECT {
    RECT {
        left: display.position().x,
        top: display.position().y,
        right: display.position().x + display.size().width as i32,
        bottom: display.position().y + display.size().height as i32,
    }
}

fn anchored_bounds(monitor: RECT, scale: f64, width: f64, height: f64) -> (i32, i32, i32, i32) {
    let width = (width * scale).round() as i32;
    let height = (height * scale).round() as i32;
    (
        monitor.left + (monitor.right - monitor.left - width) / 2,
        monitor.top,
        width,
        height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_top_center_on_displays_with_different_scales() {
        let primary = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let secondary = RECT {
            left: -2560,
            top: -360,
            right: 0,
            bottom: 1080,
        };
        assert_eq!(
            anchored_bounds(primary, 1.0, 170.0, 30.0),
            (875, 0, 170, 30)
        );
        assert_eq!(
            anchored_bounds(secondary, 1.25, 170.0, 30.0),
            (-1387, -360, 213, 38)
        );
        assert_eq!(
            anchored_bounds(secondary, 1.5, 360.0, 400.0),
            (-1550, -360, 540, 600)
        );
    }
}

fn select_display(app: &AppHandle, display: Option<String>) -> Result<(), String> {
    let window = app
        .get_webview_window("notch")
        .ok_or("Notch window missing")?;
    let state = window.state::<Notch>();
    let mut next = state.placement();
    next.display = display;
    state.apply(&window, &next)?;
    let saved = match &next.display {
        Some(name) => desktop::save_display(name),
        None => desktop::clear_display(),
    };
    if let Err(error) = saved {
        let _ = state.apply(&window, &state.placement());
        return Err(error.to_string());
    }
    state.update(next);
    Ok(())
}

thread_local! {
    static DISPLAY_WINDOW: RefCell<Option<WebviewWindow>> = const { RefCell::new(None) };
}

pub fn refresh_visibility() {
    let Ok(Some(window)) = DISPLAY_WINDOW.try_with(|current| current.borrow().clone()) else {
        return;
    };
    let state = window.state::<Notch>();
    let placement = state.placement();
    if placement.outline.is_none() {
        return;
    }
    let Ok(display) = monitor(&window, placement.display.as_deref()) else {
        return;
    };
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    let hwnd = hwnd.0 as HWND;
    let hidden = desktop::fullscreen_on(hwnd, monitor_rect(&display));
    let visible = unsafe { IsWindowVisible(hwnd) } != 0;
    if visible && hidden {
        unsafe { ShowWindow(hwnd, SW_HIDE) };
    } else if !visible && !hidden {
        let _ = state.apply(&window, &placement);
    }
}

fn refresh_menu(app: &AppHandle) -> tauri::Result<()> {
    if let Some(tray) = app.tray_by_id(desktop::TRAY) {
        tray.set_menu(Some(desktop::menu(app)?))?;
    }
    Ok(())
}

unsafe extern "system" fn display_changed(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    _: usize,
) -> LRESULT {
    match message {
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            // Queue repositioning after the framework handles the current native message.
            if let Some(window) = DISPLAY_WINDOW.with(|current| current.borrow().clone()) {
                let pending = window.clone();
                let _ = window.run_on_main_thread(move || {
                    let state = pending.state::<Notch>();
                    let placement = state.placement();
                    if let Err(error) = state.apply(&pending, &placement) {
                        eprintln!("Could not reattach the notch: {error}");
                    }
                    let _ = refresh_menu(pending.app_handle());
                });
            }
        }
        WM_HOTKEY if desktop::handles_hotkey(wparam) => {
            if unsafe { IsWindowVisible(hwnd) } != 0 {
                if let Some(window) = DISPLAY_WINDOW.with(|current| current.borrow().clone()) {
                    let _ = window.emit("notch-toggle", ());
                }
            }
            return 0;
        }
        WM_NCDESTROY => {
            desktop::cleanup(hwnd);
            unsafe { RemoveWindowSubclass(hwnd, Some(display_changed), subclass) };
            let _ = DISPLAY_WINDOW.try_with(|current| current.borrow_mut().take());
        }
        _ => {}
    }
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

pub fn run() {
    let context = tauri::generate_context!();
    let Ok(Some(_instance)) = desktop::single_instance(&context.config().identifier) else {
        return;
    };
    tauri::Builder::default()
        .manage(Notch(Mutex::new(Placement {
            outline: None,
            display: desktop::saved_display(),
        })))
        .invoke_handler(tauri::generate_handler![
            set_notch,
            tasks::load_tasks,
            tasks::change_task,
            media::load_media,
            media::control_media,
            volume::get_volume,
            volume::set_volume,
            weather::detect_device_location,
            weather::search_locations,
            weather::get_weather
        ])
        .setup(|app| {
            app.manage(media::MediaService::start(app.handle().clone()));
            app.manage(TaskStore::new(
                app.path().app_local_data_dir()?.join("tasks.json"),
            ));
            let window = app
                .get_webview_window("notch")
                .expect("configured notch window");
            let hwnd = window.hwnd()?.0 as HWND;
            if unsafe { SetWindowSubclass(hwnd, Some(display_changed), 1, 0) } == 0 {
                return Err(
                    io::Error::other("Could not subscribe to Windows display changes").into(),
                );
            }
            let _ = desktop::restore_shortcut(hwnd);
            DISPLAY_WINDOW.with(|current| current.replace(Some(window)));
            desktop::watch_fullscreen();
            let menu = desktop::menu(app.handle())?;
            let icon = app
                .default_window_icon()
                .expect("configured app icon")
                .clone();
            TrayIconBuilder::with_id(desktop::TRAY)
                .icon(icon)
                .tooltip("To-Do Notch")
                .menu(&menu)
                .on_menu_event(|app, event| {
                    let id = event.id().as_ref();
                    if id == "quit" {
                        app.exit(0);
                        return;
                    }
                    let Some(window) = app.get_webview_window("notch") else {
                        return;
                    };
                    let result = if id == "startup" {
                        desktop::toggle_startup().map_err(|error| error.to_string())
                    } else if let Some(index) = id
                        .strip_prefix("shortcut-")
                        .and_then(|index| index.parse().ok())
                    {
                        desktop::set_shortcut(&window, index)
                    } else if id == "display-primary" {
                        select_display(app, None)
                    } else if let Some(name) = id.strip_prefix("display:") {
                        select_display(app, Some(name.to_owned()))
                    } else {
                        return;
                    };
                    let _ = refresh_menu(app);
                    if let Err(error) = result {
                        let _ = window.emit("notch-error", error);
                    }
                })
                .build(app)?;
            Ok(())
        })
        .run(context)
        .expect("run To-Do Notch");
}
