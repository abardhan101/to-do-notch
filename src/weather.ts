import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";

export type Location = { name: string; country: string; admin1: string; latitude: number; longitude: number; timezone: string; mode: "device" | "manual" };
export type Weather = {
  timezone: string;
  current: { time: number; temperature_2m: number; apparent_temperature?: number; relative_humidity_2m?: number; wind_speed_10m?: number; weather_code?: number; is_day?: number };
  daily?: { time: number[]; temperature_2m_max: number[]; temperature_2m_min: number[]; weather_code: number[] };
};
type Cache = { location: Location; weather: Weather | null; updatedAt: number };
const storageKey = "notch-location-weather-v1";
const refreshInterval = 15 * 60_000;

export function validTimezone(timezone: string) {
  if (typeof timezone !== "string" || !timezone.trim()) return false;
  try { new Intl.DateTimeFormat("en", { timeZone: timezone }).format(); return true; } catch { return false; }
}

function readCache(): Cache | null {
  try {
    const cache = JSON.parse(localStorage.getItem(storageKey) || "null") as Cache | null;
    const location = cache?.location;
    if (!location || !["device", "manual"].includes(location.mode) || typeof location.name !== "string"
      || !Number.isFinite(location.latitude) || Math.abs(location.latitude) > 90
      || !Number.isFinite(location.longitude) || Math.abs(location.longitude) > 180
      || typeof location.timezone !== "string" || (location.timezone && !validTimezone(location.timezone))) return null;
    if (cache.weather && (!Number.isFinite(cache.weather.current?.temperature_2m) || !validTimezone(cache.weather.timezone))) cache.weather = null;
    if (!Number.isFinite(cache.updatedAt) || cache.updatedAt < 0) cache.updatedAt = 0;
    return cache;
  } catch { return null; }
}

export function locationLabel(location: Location | null) {
  if (!location) return "Set location";
  let country = location.country;
  if (country?.length === 2) {
    try { country = new Intl.DisplayNames(["en"], { type: "region" }).of(country.toUpperCase()) || country; } catch { /* keep supplied label */ }
  }
  return [location.name, country].filter(Boolean).join(", ");
}

export function useLocationWeather(active: boolean) {
  const [cache, setCache] = useState<Cache | null>(readCache);
  const [editing, setEditing] = useState(false);
  const [detecting, setDetecting] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [error, setError] = useState("");
  const current = useRef(cache);
  current.current = cache;
  const generation = useRef(0);
  const attempted = useRef(false);
  const mounted = useRef(true);
  const fetching = useRef(0);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  useEffect(() => { if (!active) setEditing(false); }, [active]);
  const accepts = (version: number) => mounted.current && generation.current === version;

  function commit(next: Cache) {
    current.current = next;
    setCache(next);
    try { localStorage.setItem(storageKey, JSON.stringify(next)); }
    catch { setError("Couldn't save this location. It will need to be selected again after restart."); }
  }

  async function fetchWeather(location: Location, version: number) {
    if (accepts(version)) setRefreshing(true);
    fetching.current++;
    try {
      const weather = await invoke<Weather>("get_weather", { latitude: location.latitude, longitude: location.longitude });
      if (!Number.isFinite(weather.current?.temperature_2m) || !validTimezone(weather.timezone)) throw new Error("Weather service returned invalid conditions or timezone");
      if (accepts(version)) {
        setError("");
        commit({ location: { ...location, timezone: weather.timezone }, weather, updatedAt: Date.now() });
      }
    } catch (cause) {
      if (accepts(version)) setError(`${String(cause)}${current.current?.weather ? " Showing saved weather." : ""}`);
    } finally {
      fetching.current--;
      if (accepts(version)) setRefreshing(false);
    }
  }

  async function detect() {
    const version = ++generation.current;
    attempted.current = true;
    setDetecting(true);
    setError("");
    try {
      const location = await invoke<Location>("detect_device_location");
      if (!accepts(version)) return;
      commit({ location, weather: null, updatedAt: 0 });
      await fetchWeather(location, version);
    } catch (cause) {
      if (accepts(version)) setError(String(cause));
    } finally { if (accepts(version)) setDetecting(false); }
  }

  function choose(location: Location) {
    if (!validTimezone(location.timezone)) { setError("This city doesn't have a valid timezone. Choose another result."); return; }
    const version = ++generation.current;
    attempted.current = true;
    setDetecting(false);
    setEditing(false);
    setError("");
    const selected = { ...location, mode: "manual" as const };
    commit({ location: selected, weather: null, updatedAt: 0 });
    void fetchWeather(selected, version);
  }

  function refresh() {
    if (current.current?.location && fetching.current === 0) void fetchWeather(current.current.location, generation.current);
  }

  useEffect(() => {
    if (!active) return;
    if (!attempted.current) {
      attempted.current = true;
      if (!current.current || current.current.location.mode === "device") void detect();
      else if (!current.current.weather || (current.current.weather.daily?.time.length ?? 0) < 6 || Date.now() - current.current.updatedAt > refreshInterval) refresh();
    } else if (current.current && !detecting && (!current.current.weather || Date.now() - current.current.updatedAt > refreshInterval)) refresh();
    const timer = window.setInterval(refresh, refreshInterval);
    window.addEventListener("online", refresh);
    return () => { window.clearInterval(timer); window.removeEventListener("online", refresh); };
  }, [active]);

  return { location: cache?.location ?? null, weather: cache?.weather ?? null, updatedAt: cache?.updatedAt ?? 0,
    editing, setEditing, detecting, refreshing, error, detect, choose, refresh };
}

export type LocationWeatherState = ReturnType<typeof useLocationWeather>;

export function weatherDescription(code?: number) {
  if (code === 0) return "Clear sky";
  if (code === 1) return "Mainly clear";
  if (code === 2) return "Partly cloudy";
  if (code === 3) return "Overcast";
  if (code === 45 || code === 48) return "Fog";
  if (code !== undefined && [51, 53, 55, 56, 57].includes(code)) return "Drizzle";
  if (code !== undefined && [61, 63, 65, 66, 67, 80, 81, 82].includes(code)) return "Rain";
  if (code !== undefined && [71, 73, 75, 77, 85, 86].includes(code)) return "Snow";
  if (code !== undefined && [95, 96, 99].includes(code)) return "Thunderstorm";
  return "Current conditions";
}
