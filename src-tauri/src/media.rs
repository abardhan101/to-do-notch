//! One MTA worker owns Windows media sessions. Callbacks only enqueue work;
//! the UI receives snapshots and never polls Windows or blocks its UI thread.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::{
    sync::{mpsc, Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, State};
use windows::{
    Foundation::{EventRegistrationToken, TypedEventHandler},
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as SessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
    },
    Storage::Streams::DataReader,
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    revision: u64,
    ready: bool,
    media: Option<Media>,
    error: Option<String>,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Media {
    session_id: String,
    title: String,
    artist: String,
    source: String,
    artwork: Option<String>,
    playing: bool,
    can_toggle: bool,
    can_previous: bool,
    can_next: bool,
    can_seek: bool,
    position: f64,
    duration: f64,
    min_seek: f64,
    max_seek: f64,
    playback_rate: f64,
    sampled_at: f64,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Action {
    Toggle,
    Previous,
    Next,
    Seek { position: f64 },
}

enum Message {
    Refresh(bool),
    Control {
        session_id: String,
        action: Action,
        reply: mpsc::Sender<Result<(), String>>,
    },
}

pub struct MediaService {
    snapshot: Arc<Mutex<Snapshot>>,
    sender: mpsc::Sender<Message>,
}

impl MediaService {
    pub fn start(app: AppHandle) -> Self {
        let snapshot = Arc::new(Mutex::new(Snapshot::default()));
        let (sender, receiver) = mpsc::channel();
        let cached = snapshot.clone();
        let signals = sender.clone();
        std::thread::spawn(move || {
            if let Err(error) = run_worker(&app, &cached, signals, receiver) {
                publish(
                    &app,
                    &cached,
                    None,
                    Some(format!("Windows media unavailable: {error}")),
                );
            }
        });
        Self { snapshot, sender }
    }
}

fn publish(app: &AppHandle, cache: &Mutex<Snapshot>, media: Option<Media>, error: Option<String>) {
    let snapshot = {
        let mut current = cache.lock().unwrap();
        *current = Snapshot {
            revision: current.revision + 1,
            ready: true,
            media,
            error,
        };
        current.clone()
    };
    let _ = app.emit("media-changed", snapshot);
}

#[tauri::command]
pub fn load_media(service: State<'_, MediaService>) -> Snapshot {
    service.snapshot.lock().unwrap().clone()
}

#[tauri::command]
pub async fn control_media(
    service: State<'_, MediaService>,
    session_id: String,
    action: Action,
) -> Result<(), String> {
    let sender = service.sender.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (reply, response) = mpsc::channel();
        sender
            .send(Message::Control {
                session_id,
                action,
                reply,
            })
            .map_err(|_| "Windows media service is unavailable".to_owned())?;
        response
            .recv_timeout(Duration::from_secs(8))
            .map_err(|_| "The media app did not respond".to_owned())?
    })
    .await
    .map_err(|error| error.to_string())?
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() };
    }
}

struct Watch {
    session: Session,
    media: EventRegistrationToken,
    playback: EventRegistrationToken,
    timeline: EventRegistrationToken,
}
impl Watch {
    fn new(session: Session, sender: &mpsc::Sender<Message>) -> windows::core::Result<Self> {
        let tx = sender.clone();
        let media = session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
            let _ = tx.send(Message::Refresh(true));
            Ok(())
        }))?;
        let tx = sender.clone();
        let playback = match session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
            let _ = tx.send(Message::Refresh(false));
            Ok(())
        })) {
            Ok(token) => token,
            Err(error) => {
                let _ = session.RemoveMediaPropertiesChanged(media);
                return Err(error);
            }
        };
        let tx = sender.clone();
        let timeline =
            match session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                let _ = tx.send(Message::Refresh(false));
                Ok(())
            })) {
                Ok(token) => token,
                Err(error) => {
                    let _ = session.RemoveMediaPropertiesChanged(media);
                    let _ = session.RemovePlaybackInfoChanged(playback);
                    return Err(error);
                }
            };
        Ok(Self {
            session,
            media,
            playback,
            timeline,
        })
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.media);
        let _ = self.session.RemovePlaybackInfoChanged(self.playback);
        let _ = self.session.RemoveTimelinePropertiesChanged(self.timeline);
    }
}

fn run_worker(
    app: &AppHandle,
    cache: &Mutex<Snapshot>,
    sender: mpsc::Sender<Message>,
    receiver: mpsc::Receiver<Message>,
) -> windows::core::Result<()> {
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    let _apartment = Apartment;
    let manager = SessionManager::RequestAsync()?.get()?;
    let tx = sender.clone();
    let current_token = manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
        let _ = tx.send(Message::Refresh(true));
        Ok(())
    }))?;
    let tx = sender.clone();
    let sessions_token = manager.SessionsChanged(&TypedEventHandler::new(move |_, _| {
        let _ = tx.send(Message::Refresh(true));
        Ok(())
    }))?;
    let mut watch: Option<Watch> = None;
    let mut generation: u64 = 0;
    let mut metadata: Option<Media> = None;
    let _ = sender.send(Message::Refresh(true));
    while let Ok(message) = receiver.recv() {
        let refresh_metadata = match message {
            Message::Refresh(metadata) => metadata,
            Message::Control {
                session_id,
                action,
                reply,
            } => {
                // Reject a click issued for a session that Windows has since replaced.
                let current = manager.GetCurrentSession().ok();
                let result = match watch.as_ref() {
                    Some(w)
                        if session_id == generation.to_string()
                            && current.as_ref() == Some(&w.session) =>
                    {
                        control(&w.session, action).map_err(|error| error.to_string())
                    }
                    _ => Err("The active media app changed. Try again.".into()),
                };
                let _ = reply.send(result);
                false
            }
        };
        let session = manager.GetCurrentSession().ok();
        let changed = session.as_ref() != watch.as_ref().map(|w| &w.session);
        if changed {
            watch = None;
            metadata = None;
            generation += 1;
            if let Some(session) = session {
                match Watch::new(session, &sender) {
                    Ok(next) => watch = Some(next),
                    Err(error) => {
                        publish(app, cache, None, Some(error.to_string()));
                        continue;
                    }
                }
            }
        }
        if let Some(w) = &watch {
            match read_media(
                &w.session,
                generation,
                if refresh_metadata {
                    None
                } else {
                    metadata.as_ref()
                },
            ) {
                Ok(media) => {
                    metadata = Some(media.clone());
                    publish(app, cache, Some(media), None);
                }
                Err(error) => {
                    metadata = None;
                    publish(
                        app,
                        cache,
                        None,
                        Some(format!("Couldn't read media: {error}")),
                    );
                }
            }
        } else {
            publish(app, cache, None, None);
        }
    }
    let _ = manager.RemoveCurrentSessionChanged(current_token);
    let _ = manager.RemoveSessionsChanged(sessions_token);
    Ok(())
}

fn seconds(ticks: i64) -> f64 {
    ticks as f64 / 10_000_000.0
}

fn read_media(
    session: &Session,
    generation: u64,
    cached: Option<&Media>,
) -> windows::core::Result<Media> {
    let mut media = if let Some(cached) = cached {
        cached.clone()
    } else {
        let props = session.TryGetMediaPropertiesAsync()?.get()?;
        Media {
            session_id: generation.to_string(),
            title: props.Title()?.to_string(),
            artist: props.Artist()?.to_string(),
            source: session.SourceAppUserModelId()?.to_string(),
            // Artwork is optional: a broken/oversized image must not disable playback.
            artwork: read_artwork(&props).ok().flatten(),
            ..Default::default()
        }
    };
    let playback = session.GetPlaybackInfo()?;
    let controls = playback.Controls()?;
    media.playing = playback.PlaybackStatus()? == PlaybackStatus::Playing;
    media.can_toggle = controls.IsPlayPauseToggleEnabled().unwrap_or(false)
        || if media.playing {
            controls.IsPauseEnabled().unwrap_or(false)
        } else {
            controls.IsPlayEnabled().unwrap_or(false)
        };
    media.can_previous = controls.IsPreviousEnabled().unwrap_or(false);
    media.can_next = controls.IsNextEnabled().unwrap_or(false);
    media.playback_rate = playback
        .PlaybackRate()
        .and_then(|rate| rate.Value())
        .unwrap_or(1.0);
    if !media.playback_rate.is_finite() {
        media.playback_rate = 1.0;
    }
    media.can_seek = false;
    media.position = 0.0;
    media.duration = 0.0;
    if let Ok(timeline) = session.GetTimelineProperties() {
        let start = seconds(timeline.StartTime()?.Duration);
        media.duration = (seconds(timeline.EndTime()?.Duration) - start).max(0.0);
        media.position = (seconds(timeline.Position()?.Duration) - start).max(0.0);
        media.min_seek = (seconds(timeline.MinSeekTime()?.Duration) - start).max(0.0);
        media.max_seek =
            (seconds(timeline.MaxSeekTime()?.Duration) - start).clamp(0.0, media.duration);
        let now = unix_millis();
        let updated =
            timeline.LastUpdatedTime()?.UniversalTime as f64 / 10_000.0 - 11_644_473_600_000.0;
        if media.playing && updated > 0.0 && updated <= now {
            media.position += (now - updated) / 1000.0 * media.playback_rate;
        }
        media.position = media.position.clamp(0.0, media.duration);
        media.can_seek = controls.IsPlaybackPositionEnabled().unwrap_or(false)
            && media.duration > 0.0
            && media.max_seek > media.min_seek;
    }
    media.sampled_at = unix_millis();
    Ok(media)
}

fn unix_millis() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
        * 1000.0
}

fn read_artwork(
    props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> windows::core::Result<Option<String>> {
    let Ok(thumbnail) = props.Thumbnail() else {
        return Ok(None);
    };
    let stream = thumbnail.OpenReadAsync()?.get()?;
    let size = stream.Size()?;
    if size == 0 || size > 4 * 1024 * 1024 {
        return Ok(None);
    }
    let mime = stream.ContentType()?.to_string();
    if !matches!(
        mime.as_str(),
        "image/png" | "image/jpeg" | "image/webp" | "image/gif" | "image/bmp"
    ) {
        return Ok(None);
    }
    let input = stream.GetInputStreamAt(0)?;
    let reader = DataReader::CreateDataReader(&input)?;
    let loaded = reader.LoadAsync(size as u32)?.get()?;
    let mut bytes = vec![0; loaded as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(Some(format!(
        "data:{mime};base64,{}",
        STANDARD.encode(bytes)
    )))
}

fn control(session: &Session, action: Action) -> windows::core::Result<()> {
    let playback = session.GetPlaybackInfo()?;
    let controls = playback.Controls()?;
    let accepted = match action {
        Action::Toggle if controls.IsPlayPauseToggleEnabled()? => {
            session.TryTogglePlayPauseAsync()?.get()?
        }
        Action::Toggle
            if playback.PlaybackStatus()? == PlaybackStatus::Playing
                && controls.IsPauseEnabled()? =>
        {
            session.TryPauseAsync()?.get()?
        }
        Action::Toggle if controls.IsPlayEnabled()? => session.TryPlayAsync()?.get()?,
        Action::Previous if controls.IsPreviousEnabled()? => {
            session.TrySkipPreviousAsync()?.get()?
        }
        Action::Next if controls.IsNextEnabled()? => session.TrySkipNextAsync()?.get()?,
        Action::Seek { position }
            if position.is_finite() && controls.IsPlaybackPositionEnabled()? =>
        {
            let timeline = session.GetTimelineProperties()?;
            let start = timeline.StartTime()?.Duration;
            let end = timeline.EndTime()?.Duration;
            let min = timeline.MinSeekTime()?.Duration.max(start);
            let max = timeline.MaxSeekTime()?.Duration.min(end);
            if max <= min {
                return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                    0x80070057u32 as i32,
                )));
            }
            let target = (start as f64 + position.max(0.0) * 10_000_000.0)
                .clamp(min as f64, max as f64) as i64;
            session.TryChangePlaybackPositionAsync(target)?.get()?
        }
        _ => false,
    };
    if accepted {
        Ok(())
    } else {
        Err(windows::core::Error::new(
            windows::core::HRESULT(0x80004005u32 as i32),
            "This media app didn't accept the playback command",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_media_session_can_be_read() {
        // Read-only smoke test against the real broker, including artwork/timeline
        // when a player is present. An empty Windows session is a valid state.
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED).expect("initialize Windows Runtime");
        }
        let _apartment = Apartment;
        let manager = SessionManager::RequestAsync().unwrap().get().unwrap();
        if let Ok(session) = manager.GetCurrentSession() {
            let media =
                read_media(&session, 1, None).expect("read the current Windows media session");
            eprintln!(
                "Windows media: active session, artwork={}, duration={}s, playback controls={}",
                media.artwork.is_some(),
                media.duration,
                media.can_toggle
            );
            assert!(media.position.is_finite());
            assert!(media.position >= 0.0 && media.position <= media.duration);
            assert_eq!(media.session_id, "1");
        } else {
            eprintln!("Windows media: broker connected, no active session");
        }
    }
}
