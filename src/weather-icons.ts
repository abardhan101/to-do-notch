// Meteocons @meteocons/svg-static 0.1.0, fill style (MIT, Bas Milius).
const icons = import.meta.glob<string>("../design-reference/assets/weather/icons/*.svg", { query: "?url", import: "default", eager: true });
export const weatherAssets = Object.values(icons);

export function weatherIconName(code?: number, isDay = true): string {
  const period = isDay ? "day" : "night";
  if (code === 0 || code === 1) return `clear-${period}`;
  if (code === 2) return `partly-cloudy-${period}`;
  if (code === 3) return "overcast";
  if (code === 45 || code === 48) return "fog";
  if (code !== undefined && [51, 53, 55].includes(code)) return "drizzle";
  if (code !== undefined && [56, 57, 66, 67].includes(code)) return "sleet";
  if (code !== undefined && [61, 63, 65, 80, 81, 82].includes(code)) return "rain";
  if (code !== undefined && [71, 73, 75, 77, 85, 86].includes(code)) return "snow";
  if (code === 95) return `thunderstorms-${period}-rain`;
  if (code === 96 || code === 99) return "hail";
  return "not-available";
}

export function weatherIcon(code?: number, isDay = true) {
  return icons[`../design-reference/assets/weather/icons/${weatherIconName(code, isDay)}.svg`];
}
