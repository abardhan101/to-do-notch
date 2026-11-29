import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";

export type Media = {
  sessionId: string;
  title: string;
  artist: string;
  source: string;
  artwork: string | null;
  playing: boolean;
  canToggle: boolean;
  canPrevious: boolean;
  canNext: boolean;
  canSeek: boolean;
  position: number;
  duration: number;
  minSeek: number;
  maxSeek: number;
  playbackRate: number;
  sampledAt: number;
};
type Snapshot = { revision: number; ready: boolean; media: Media | null; error: string | null };
export type MediaAction = { type: "toggle" | "previous" | "next" } | { type: "seek"; position: number };

export function useMedia() {
  const [snapshot, setSnapshot] = useState<Snapshot>({ revision: -1, ready: false, media: null, error: null });
  const [commandError, setCommandError] = useState("");
  const [pending, setPending] = useState(false);
  const busy = useRef(false);
  const mounted = useRef(true);
  const currentSession = useRef<string | undefined>(undefined);
  currentSession.current = snapshot.media?.sessionId;

  useEffect(() => {
    let active = true;
    mounted.current = true;
    const accept = (next: Snapshot) => {
      if (active) setSnapshot(current => next.revision >= current.revision ? next : current);
    };
    // Subscribe first so a load response can never overwrite a newer event.
    const subscription = listen<Snapshot>("media-changed", ({ payload }) => accept(payload));
    void subscription.then(() => invoke<Snapshot>("load_media")).then(accept).catch((cause: unknown) => {
      if (active) setSnapshot(current => ({ ...current, ready: true, error: "Couldn't connect to Windows media" }));
      console.error(cause);
    });
    return () => {
      active = false;
      mounted.current = false;
      void subscription.then(unlisten => unlisten(), () => undefined);
    };
  }, []);

  useEffect(() => { setCommandError(""); }, [snapshot.media?.sessionId, snapshot.media?.title]);

  async function control(action: MediaAction) {
    if (!snapshot.media || busy.current) return;
    const sessionId = snapshot.media.sessionId;
    busy.current = true;
    setPending(true);
    setCommandError("");
    try {
      await invoke("control_media", { sessionId, action });
    } catch (cause) {
      if (mounted.current && currentSession.current === sessionId) setCommandError(String(cause));
    } finally {
      busy.current = false;
      if (mounted.current) setPending(false);
    }
  }

  return { ...snapshot, pending, control, error: commandError || snapshot.error || "" };
}

export function playbackPosition(media: Media, now: number) {
  const elapsed = media.playing ? Math.max(0, now - media.sampledAt) / 1000 * media.playbackRate : 0;
  return Math.min(media.duration, Math.max(0, media.position + elapsed));
}

export function formatTime(seconds: number) {
  const value = Math.floor(Math.max(0, Number.isFinite(seconds) ? seconds : 0));
  const hours = Math.floor(value / 3600);
  const minutes = Math.floor(value / 60) % 60;
  return hours ? `${hours}:${String(minutes).padStart(2, "0")}:${String(value % 60).padStart(2, "0")}`
    : `${minutes}:${String(value % 60).padStart(2, "0")}`;
}
