import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";

type Volume = { level: number; muted: boolean };
type Change = { level?: number; muted?: boolean };

export function useVolume(active: boolean) {
  const [open, setOpen] = useState(false);
  const [volume, setVolume] = useState<Volume | null>(null);
  const [error, setError] = useState("");
  const queued = useRef<Change | null>(null);
  const writing = useRef(false);
  const reading = useRef(false);
  const revision = useRef(0);
  const mounted = useRef(true);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  useEffect(() => { if (!active) setOpen(false); }, [active]);

  async function refresh() {
    if (writing.current || reading.current) return;
    reading.current = true;
    const version = revision.current;
    try {
      const value = await invoke<Volume>("get_volume");
      if (mounted.current && version === revision.current) { setVolume(value); setError(""); }
    } catch (cause) {
      if (mounted.current && version === revision.current) setError(String(cause));
    } finally { reading.current = false; }
  }

  useEffect(() => {
    if (!open || !active) return;
    void refresh();
    // Observe hardware-key and Windows mixer changes only while the control is open.
    const timer = window.setInterval(() => void refresh(), 1000);
    const outside = (event: PointerEvent) => {
      if (event.target instanceof Element && !event.target.closest("[data-volume-control]")) setOpen(false);
    };
    const escape = (event: KeyboardEvent) => { if (event.key === "Escape") setOpen(false); };
    document.addEventListener("pointerdown", outside);
    document.addEventListener("keydown", escape);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("keydown", escape);
    };
  }, [open, active]);

  async function flush() {
    if (writing.current) return;
    writing.current = true;
    try {
      while (queued.current) {
        const change = queued.current;
        queued.current = null;
        try {
          const value = await invoke<Volume>("set_volume", change);
          if (mounted.current && !queued.current) { setVolume(value); setError(""); }
        } catch (cause) {
          if (mounted.current) setError(String(cause));
        }
      }
    } finally { writing.current = false; }
  }

  function change(change: Change) {
    revision.current++;
    queued.current = { ...queued.current, ...change };
    setVolume(current => current ? { ...current, ...change } : current);
    void flush();
  }

  return { open, volume, error, toggle: () => setOpen(current => !current), change };
}

export type VolumeControlState = ReturnType<typeof useVolume>;
