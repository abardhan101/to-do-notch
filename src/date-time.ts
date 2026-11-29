import { useEffect, useState } from "react";

export function useLocalClock() {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    let timer: number;
    const update = () => {
      window.clearTimeout(timer);
      setNow(new Date());
      // Align to the next minute and read the real clock again after sleep,
      // clock adjustments, or a timezone change; don't accumulate ticks.
      timer = window.setTimeout(update, 60_000 - Date.now() % 60_000 + 10);
    };
    update();
    document.addEventListener("visibilitychange", update);
    window.addEventListener("focus", update);
    window.addEventListener("pageshow", update);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", update);
      window.removeEventListener("focus", update);
      window.removeEventListener("pageshow", update);
    };
  }, []);
  return now;
}

export function upcomingWeek(now: Date) {
  const offset = (7 - now.getDay()) % 7;
  // Construct each local date separately so DST never adds/removes a date.
  return Array.from({ length: 7 }, (_, index) =>
    new Date(now.getFullYear(), now.getMonth(), now.getDate() + offset + index, 12));
}

export function clockParts(now: Date, timeZone?: string) {
  const parts = new Intl.DateTimeFormat("en-US", {
    hour: "2-digit", minute: "2-digit", hour12: true, timeZone,
  }).formatToParts(now);
  const part = (type: Intl.DateTimeFormatPartTypes) => parts.find(value => value.type === type)?.value ?? "";
  return { time: `${part("hour")}:${part("minute")}`, period: part("dayPeriod") };
}

export function calendarDate(now: Date, timeZone?: string) {
  if (!timeZone) return now;
  const parts = new Intl.DateTimeFormat("en", { year: "numeric", month: "numeric", day: "numeric", timeZone }).formatToParts(now);
  const part = (type: string) => Number(parts.find(value => value.type === type)?.value);
  return new Date(part("year"), part("month") - 1, part("day"), 12);
}

export function localDateKey(date: Date) {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
}
