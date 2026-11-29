import { useEffect, useRef, useState } from "react";
import type { CSSProperties } from "react";
import previous from "../design-reference/assets/music/previous.svg";
import next from "../design-reference/assets/music/next.svg";
import pause from "../design-reference/assets/music/pause.svg";
import recording from "../design-reference/assets/music/recording.svg";
import recordingSmall from "../design-reference/assets/music/recording-small.svg";
import { formatTime, playbackPosition, type Media, type MediaAction } from "./media";
import type { VolumeControlState } from "./volume";

export const musicAssets = [previous, next, pause, recording, recordingSmall];

function Artwork({ media, small = false }: { media: Media | null; small?: boolean }) {
  const [failed, setFailed] = useState(false);
  useEffect(() => setFailed(false), [media?.artwork]);
  return (
    <span className={small ? "artwork small" : "artwork"}>
      {media?.artwork && !failed
        ? <img src={media.artwork} alt="" onError={() => setFailed(true)} />
        : <span className="artwork-fallback" aria-hidden="true">♪</span>}
    </span>
  );
}

function VolumeControl({ state, onToggle, small = false }: {
  state: VolumeControlState; onToggle: () => void; small?: boolean;
}) {
  const { volume } = state;
  return <span className={small ? "volume-control small" : "volume-control"} data-volume-control>
    <button type="button" className="volume-button" aria-label="Volume" aria-haspopup="dialog"
      aria-expanded={state.open} aria-controls="volume-popover" onClick={onToggle}
      title="Windows volume">
      <img className={volume?.muted || volume?.level === 0 ? "media-indicator paused" : "media-indicator"}
        src={small ? recordingSmall : recording} alt="" />
    </button>
    {!small && state.open && <span className="volume-popover" id="volume-popover" role="dialog" aria-label="Volume controls">
      <span className="volume-caption">
        <span>Volume</span>
        <button type="button" className="mute-button" disabled={!volume}
          aria-label={volume?.muted ? "Unmute" : "Mute"} aria-pressed={volume?.muted ?? false}
          onClick={() => state.change({ muted: !volume?.muted })}>{volume?.muted ? "Unmute" : "Mute"}</button>
      </span>
      <span className="volume-row">
        <input className="volume-slider" type="range" min="0" max="100" step="1"
          aria-label="Windows volume" aria-valuetext={volume ? `${Math.round(volume.level)} percent${volume.muted ? ", muted" : ""}` : "Loading"}
          value={volume?.level ?? 0} disabled={!volume}
          style={{ "--volume": `${volume?.muted ? 0 : volume?.level ?? 0}%` } as CSSProperties}
          onChange={event => state.change({ level: event.currentTarget.valueAsNumber, muted: false })}
          onPointerDown={event => event.currentTarget.setPointerCapture(event.pointerId)}
          onPointerUp={event => { if (!event.currentTarget.matches(":hover")) event.currentTarget.blur(); }}
          onPointerCancel={event => event.currentTarget.blur()} />
        <span className="volume-value">{volume ? `${Math.round(volume.level)}%` : "..."}</span>
      </span>
      {state.error && <span className="volume-error" role="status" title={state.error}>Volume unavailable</span>}
    </span>}
  </span>;
}

export function CollapsedMusic({ media, volume, onVolumeToggle }: {
  media: Media | null; volume: VolumeControlState; onVolumeToggle: () => void;
}) {
  return <div className="collapsed-music">
    <Artwork media={media} small />
    <span className="collapsed-title" title={media?.title}>{media ? media.title || "Untitled media" : "Music"}</span>
    <VolumeControl state={volume} onToggle={onVolumeToggle} small />
  </div>;
}

export function MusicPanel({ media, ready, pending, error, control, volume, onVolumeToggle }: {
  media: Media | null; ready: boolean; pending: boolean; error: string;
  control: (action: MediaAction) => Promise<void>;
  volume: VolumeControlState; onVolumeToggle: () => void;
}) {
  const [now, setNow] = useState(Date.now);
  const [seek, setSeek] = useState<number | null>(null);
  const seekDraft = useRef<number | null>(null);
  useEffect(() => {
    setSeek(null);
    seekDraft.current = null;
  }, [media?.sessionId, media?.title, media?.duration]);
  useEffect(() => {
    setNow(Date.now());
    if (!media?.playing || media.duration <= 0) return;
    const tick = window.setInterval(() => setNow(Date.now()), 250);
    return () => window.clearInterval(tick);
  }, [media]);

  const position = media ? seek ?? playbackPosition(media, now) : 0;
  const percentage = media?.duration ? position / media.duration * 100 : 0;
  const commitSeek = () => {
    const value = seekDraft.current;
    seekDraft.current = null;
    if (value !== null) void control({ type: "seek", position: value }).finally(() => { setSeek(null); setNow(Date.now()); });
  };

  if (!media) return <>
    <div className="empty-volume"><VolumeControl state={volume} onToggle={onVolumeToggle} /></div>
    <div className="music-empty" role="status">
    <span>{!ready ? "Connecting to Windows…" : error ? "Music unavailable" : "Nothing playing"}</span>
    <span>{error || "Play something in a media app or browser."}</span>
  </div></>;

  return <section className="music-content" aria-label="Music player">
    <div className="track-info">
      <Artwork media={media} />
      <div className="track-text">
        <p className="track-title" title={media.title}>{media.title || "Untitled media"}</p>
        <p className="track-artist" title={media.artist || media.source}>{media.artist || media.source}</p>
      </div>
      <VolumeControl state={volume} onToggle={onVolumeToggle} />
    </div>
    <div className="music-controls">
      <div className="timeline">
        <span>{formatTime(position)}</span>
        <input type="range" className="seek" aria-label="Playback position"
          aria-valuetext={`${formatTime(position)} of ${formatTime(media.duration)}`}
          min={0} max={media.duration || 1} step={0.1} value={position}
          disabled={!media.canSeek || pending}
          style={{ "--played": `${percentage}%` } as CSSProperties}
          onChange={event => {
            const value = Math.min(media.maxSeek, Math.max(media.minSeek, event.currentTarget.valueAsNumber));
            seekDraft.current = value; setSeek(value);
          }}
          onPointerDown={event => event.currentTarget.setPointerCapture(event.pointerId)}
          onPointerUp={event => {
            commitSeek();
            if (!event.currentTarget.matches(":hover")) event.currentTarget.blur();
          }}
          onPointerCancel={event => { seekDraft.current = null; setSeek(null); event.currentTarget.blur(); }}
          onKeyUp={event => { if (["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End", "PageUp", "PageDown"].includes(event.key)) commitSeek(); }}
          onBlur={commitSeek}
        />
        <span>{media.duration > 0 ? formatTime(media.duration) : "–:––"}</span>
      </div>
      <div className="transport">
        <button className="icon" type="button" aria-label="Previous track" disabled={!media.canPrevious || pending} onClick={() => void control({ type: "previous" })}><img src={previous} alt="" /></button>
        <button className="icon play-toggle" type="button" aria-label={media.playing ? "Pause" : "Play"} disabled={!media.canToggle || pending} onClick={() => void control({ type: "toggle" })}>
          {media.playing ? <img src={pause} alt="" /> : <span className="play-symbol" aria-hidden="true" />}
        </button>
        <button className="icon" type="button" aria-label="Next track" disabled={!media.canNext || pending} onClick={() => void control({ type: "next" })}><img src={next} alt="" /></button>
      </div>
    </div>
    {error && <p className="media-error" role="status" title={error}>{error}</p>}
  </section>;
}
