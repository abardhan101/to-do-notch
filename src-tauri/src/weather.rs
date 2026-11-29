use serde::Serialize;
use serde_json::Value;
use std::{ffi::c_void, io, ptr, sync::mpsc, time::Duration};
use windows::{
    Devices::Geolocation::{GeolocationAccessStatus, Geolocator},
    Foundation::TimeSpan,
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};
use windows_sys::Win32::Networking::WinHttp::*;

#[derive(Serialize)]
pub struct Location {
    name: String,
    country: String,
    admin1: String,
    latitude: f64,
    longitude: f64,
    timezone: String,
    mode: String,
}

#[tauri::command]
pub async fn detect_device_location(window: tauri::WebviewWindow) -> Result<Location, String> {
    // Windows requires the permission request to originate on the foreground UI
    // thread. Only the asynchronous result and position lookup run on a worker.
    let (sender, receiver) = mpsc::channel();
    window
        .run_on_main_thread(move || {
            let _ = sender.send(Geolocator::RequestAccessAsync());
        })
        .map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || -> Result<Location, String> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED).map_err(|error| error.to_string())?; }
        struct Apartment;
        impl Drop for Apartment { fn drop(&mut self) { unsafe { RoUninitialize() }; } }
        let _apartment = Apartment;
        let request = receiver.recv_timeout(Duration::from_secs(5)).map_err(|_| "Couldn't request Windows location permission")?
            .map_err(|_| "Windows location is unavailable. Choose a city or enable Location Services in Windows Settings.")?;
        let access = request.get().map_err(|_| "Windows couldn't grant location access. Choose a city instead.")?;
        if access != GeolocationAccessStatus::Allowed {
            return Err("Windows location permission was not granted. Enable Location Services or choose a city.".into());
        }
        let position = (|| -> windows::core::Result<_> {
            Geolocator::new()?.GetGeopositionAsyncWithAgeAndTimeout(
                TimeSpan { Duration: 3_000_000_000 }, TimeSpan { Duration: 100_000_000 })?.get()
        })().map_err(|_| "Windows couldn't find your location. Choose a city or try again.")?;
        let point = position.Coordinate().and_then(|coordinate| coordinate.Point()).and_then(|point| point.Position())
            .map_err(|error| error.to_string())?;
        let address = position.CivicAddress().ok();
        let city = address.as_ref().and_then(|address| address.City().ok()).map(|value| value.to_string()).filter(|value| !value.trim().is_empty());
        let country = address.as_ref().and_then(|address| address.Country().ok()).map(|value| value.to_string()).unwrap_or_default();
        Ok(Location { name: city.unwrap_or_else(|| "Current location".into()), country, admin1: String::new(),
            latitude: point.Latitude, longitude: point.Longitude, timezone: String::new(), mode: "device".into() })
    }).await.map_err(|error| error.to_string())?
}

struct Internet(*mut c_void);
impl Internet {
    fn new(handle: *mut c_void) -> Result<Self, String> {
        if handle.is_null() {
            Err(format!(
                "Network unavailable: {}",
                io::Error::last_os_error()
            ))
        } else {
            Ok(Self(handle))
        }
    }
}
impl Drop for Internet {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
fn checked(value: i32) -> Result<(), String> {
    if value == 0 {
        Err(format!(
            "Couldn't connect to weather service: {}",
            io::Error::last_os_error()
        ))
    } else {
        Ok(())
    }
}

fn get_json(host: &str, path: &str) -> Result<Value, String> {
    // Only fixed weather-provider hosts are passed by the commands below. Use
    // Windows' HTTPS/proxy/certificate stack; no browser permissions or API keys.
    unsafe {
        let session = Internet::new(WinHttpOpen(
            wide("To-Do-Notch/0.1").as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        ))?;
        checked(WinHttpSetTimeouts(session.0, 5000, 10000, 10000, 10000))?;
        let connection = Internet::new(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
        let request = Internet::new(WinHttpOpenRequest(
            connection.0,
            wide("GET").as_ptr(),
            wide(path).as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        checked(WinHttpSendRequest(
            request.0,
            ptr::null(),
            0,
            ptr::null(),
            0,
            0,
            0,
        ))?;
        checked(WinHttpReceiveResponse(request.0, ptr::null_mut()))?;
        let mut status = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        checked(WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            ptr::null(),
            &mut status as *mut _ as _,
            &mut size,
            ptr::null_mut(),
        ))?;
        if status != 200 {
            return Err(format!(
                "Weather service returned HTTP {status}. Try again shortly."
            ));
        }
        let mut body = Vec::new();
        loop {
            let mut buffer = [0u8; 8192];
            let mut read = 0;
            checked(WinHttpReadData(
                request.0,
                buffer.as_mut_ptr() as _,
                buffer.len() as u32,
                &mut read,
            ))?;
            if read == 0 {
                break;
            }
            body.extend_from_slice(&buffer[..read as usize]);
            if body.len() > 512 * 1024 {
                return Err("Weather response was too large".into());
            }
        }
        serde_json::from_slice(&body)
            .map_err(|_| "Weather service returned an invalid response".into())
    }
}

fn encode_query(value: &str) -> String {
    value
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                (byte as char).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

#[tauri::command]
pub async fn search_locations(query: String) -> Result<Vec<Location>, String> {
    let query = query.trim().to_owned();
    if !(2..=100).contains(&query.chars().count()) {
        return Err("Enter at least two characters to search for a city".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let data = get_json(
            "geocoding-api.open-meteo.com",
            &format!(
                "/v1/search?name={}&count=5&language=en&format=json",
                encode_query(&query)
            ),
        )?;
        let text = |row: &Value, key: &str| row[key].as_str().unwrap_or_default().to_owned();
        Ok(data["results"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| {
                Some(Location {
                    name: text(row, "name"),
                    country: text(row, "country"),
                    admin1: text(row, "admin1"),
                    latitude: row["latitude"].as_f64()?,
                    longitude: row["longitude"].as_f64()?,
                    timezone: text(row, "timezone"),
                    mode: "manual".into(),
                })
            })
            .collect())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_weather(latitude: f64, longitude: f64) -> Result<Value, String> {
    if !latitude.is_finite()
        || !longitude.is_finite()
        || !(-90.0..=90.0).contains(&latitude)
        || !(-180.0..=180.0).contains(&longitude)
    {
        return Err("Invalid weather location".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let path = format!("/v1/forecast?latitude={latitude}&longitude={longitude}&current=temperature_2m,relative_humidity_2m,apparent_temperature,weather_code,wind_speed_10m,is_day&daily=temperature_2m_max,temperature_2m_min,weather_code&forecast_days=6&temperature_unit=celsius&timezone=auto&timeformat=unixtime");
        let data = get_json("api.open-meteo.com", &path)?;
        if !data["current"]["temperature_2m"].is_number() || data["timezone"].as_str().is_none() {
            return Err("Weather service didn't return current conditions".into());
        }
        Ok(data)
    }).await.map_err(|error| error.to_string())?
}
