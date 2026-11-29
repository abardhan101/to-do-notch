use serde::Serialize;
use windows::Win32::{
    Media::Audio::{
        eMultimedia, eRender, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator,
        MMDeviceEnumerator,
    },
    System::{
        Com::{CoCreateInstance, CLSCTX_ALL},
        WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
    },
};

#[derive(Serialize)]
pub struct Volume {
    level: f32,
    muted: bool,
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() };
    }
}

fn endpoint() -> windows::core::Result<IAudioEndpointVolume> {
    // Resolve the default device for every request, including after headphones
    // are connected or Windows switches to a different output.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        devices
            .GetDefaultAudioEndpoint(eRender, eMultimedia)?
            .Activate(CLSCTX_ALL, None)
    }
}

fn read(endpoint: &IAudioEndpointVolume) -> windows::core::Result<Volume> {
    unsafe {
        Ok(Volume {
            level: endpoint.GetMasterVolumeLevelScalar()? * 100.0,
            muted: endpoint.GetMute()?.as_bool(),
        })
    }
}

async fn access(level: Option<f32>, muted: Option<bool>) -> Result<Volume, String> {
    if let Some(level) = level {
        if !level.is_finite() || !(0.0..=100.0).contains(&level) {
            return Err("Volume must be between 0 and 100".into());
        }
    }
    tauri::async_runtime::spawn_blocking(move || -> windows::core::Result<Volume> {
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED)?;
        }
        let _apartment = Apartment;
        let endpoint = endpoint()?;
        unsafe {
            if let Some(level) = level {
                endpoint.SetMasterVolumeLevelScalar(level / 100.0, std::ptr::null())?;
            }
            if let Some(muted) = muted {
                endpoint.SetMute(muted, std::ptr::null())?;
            }
        }
        read(&endpoint)
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| format!("Couldn't access Windows volume: {error}"))
}

#[tauri::command]
pub async fn get_volume() -> Result<Volume, String> {
    access(None, None).await
}

#[tauri::command]
pub async fn set_volume(level: Option<f32>, muted: Option<bool>) -> Result<Volume, String> {
    access(level, muted).await
}
