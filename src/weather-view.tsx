import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState, type FormEvent } from "react";
import { locationLabel, weatherDescription, type Location, type LocationWeatherState } from "./weather";
import { weatherIcon } from "./weather-icons";

export function LocationPicker({ state }: { state: LocationWeatherState }) {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<Location[]>([]);
  const [searching, setSearching] = useState(false);
  const [searched, setSearched] = useState(false);
  const [error, setError] = useState("");
  const request = useRef(0);
  useEffect(() => () => { request.current++; }, []);
  async function search(event: FormEvent) {
    event.preventDefault();
    if (query.trim().length < 2) return;
    const version = ++request.current;
    setSearching(true); setError(""); setSearched(false);
    try {
      const found = await invoke<Location[]>("search_locations", { query: query.trim() });
      if (request.current === version) { setResults(found); setSearched(true); }
    } catch (cause) { if (request.current === version) setError(String(cause)); }
    finally { if (request.current === version) setSearching(false); }
  }
  return <section className="location-picker" aria-label="Choose location">
    <div className="location-picker-heading"><strong>Location</strong><button type="button" className="text-button" onClick={() => state.setEditing(false)}>Done</button></div>
    <button className="device-location-button" type="button" disabled={state.detecting} onClick={() => void state.detect()}>{state.detecting ? "Detecting your location..." : "Use device location"}</button>
    <p className="location-help">Or choose a city for weather and local time.</p>
    <form className="location-search" onSubmit={event => void search(event)}>
      <input autoFocus type="text" aria-label="City name" placeholder="Search city or postcode" value={query} onChange={event => { request.current++; setQuery(event.target.value); setResults([]); setSearched(false); setSearching(false); setError(""); }} />
      <button type="submit" disabled={query.trim().length < 2 || searching}>{searching ? "..." : "Search"}</button>
    </form>
    <div className="location-results">
      {results.map((location, index) => <button type="button" className="location-result" key={`${location.latitude}:${location.longitude}:${index}`} onClick={() => state.choose(location)}>
        <span>{locationLabel(location)}</span><span>{location.admin1}</span>
      </button>)}
      {searched && !results.length && <p className="location-help" role="status">No cities found. Try the city and country.</p>}
      {(error || state.error) && <p className="location-error" role="status">{error || state.error}</p>}
    </div>
    <p className="location-help">Location and weather: Windows &amp; Open-Meteo</p>
  </section>;
}

export function CollapsedWeather({ state }: { state: LocationWeatherState }) {
  const current = state.weather?.current;
  return <div className="collapsed-weather" title={state.error || undefined}>
    <span className="collapsed-weather-condition"><WeatherIcon code={current?.weather_code} isDay={current?.is_day !== 0} small /><span>{degree(current?.temperature_2m)}</span></span>
    <span className="collapsed-weather-city">{state.location?.name || (state.detecting ? "Locating..." : "Set location")}</span>
  </div>;
}

const number = (value?: number) => typeof value === "number" && Number.isFinite(value) ? String(Math.round(value)) : "--";
const degree = (value?: number) => `${number(value)}\u00b0`;

function WeatherIcon({ code, isDay = true, small = false }: { code?: number; isDay?: boolean; small?: boolean }) {
  return <img className={small ? "weather-icon small" : "weather-icon"} src={weatherIcon(code, isDay)} alt="" aria-hidden="true" />;
}

export function WeatherPanel({ state }: { state: LocationWeatherState }) {
  const { weather, location } = state;
  if (!weather) return <section className="weather-empty" aria-label="Weather">
    <strong>{state.detecting ? "Finding your location..." : state.refreshing ? "Loading weather..." : location ? "Weather unavailable" : "Local weather"}</strong>
    <p role="status">{state.error || (location ? "Current conditions will appear here." : "Use Windows location or choose your city.")}</p>
    <div className="weather-actions"><button className="text-button" type="button" disabled={state.detecting} onClick={() => void state.detect()}>Use device location</button><button className="text-button" type="button" onClick={() => state.setEditing(true)}>Choose city</button>
      {location && <button className="text-button" type="button" disabled={state.refreshing} onClick={state.refresh}>Retry</button>}</div>
  </section>;
  const { current, daily } = weather;
  const days = daily?.time?.slice(0, 6) ?? [];
  const stale = Date.now() - state.updatedAt >= 30 * 60_000;
  const status = state.error || (stale ? "Showing saved weather" : `Updated ${new Date(state.updatedAt).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit", timeZone: weather.timezone })}`);
  return <section className="weather-content" aria-label="Weather in Celsius" title={`${status}. Weather data: Open-Meteo. Icons: Meteocons by Bas Milius.`}>
    <div className="weather-current">
      <button type="button" className="weather-condition" onClick={state.refresh} disabled={state.refreshing} aria-label={state.refreshing ? "Updating weather" : "Refresh weather"} title={`${status}. Click to refresh. Open-Meteo`}>
        <WeatherIcon code={current.weather_code} isDay={current.is_day !== 0} /><span>{state.refreshing ? "Updating..." : weatherDescription(current.weather_code)}</span>
        {(state.error || stale) && <span className="weather-stale" aria-label="Saved weather">*</span>}
      </button>
      <div className="weather-heading"><span className="weather-temperature" aria-label={`${number(current.temperature_2m)} degrees Celsius`}>{degree(current.temperature_2m)}</span>
        <button className="location-label" type="button" title={`Change location: ${locationLabel(location)}`} onClick={() => state.setEditing(true)}>{locationLabel(location)}</button></div>
      <span className="weather-high-low">H: {number(daily?.temperature_2m_max[0])}{"  "}L: {number(daily?.temperature_2m_min[0])}</span>
    </div>
    <ol className="weather-forecast" aria-label="Six day forecast in Celsius">{days.map((time, index) => <li key={time} title={weatherDescription(daily?.weather_code[index])}>
      <span className="forecast-day">{new Date(time * 1000).toLocaleDateString("en-GB", { weekday: "short", timeZone: weather.timezone })}</span>
      <WeatherIcon code={daily?.weather_code[index]} />
      <span className="forecast-temperatures"><span className="forecast-low" aria-label="Low">{number(daily?.temperature_2m_min[index])}</span><span aria-label="High">{number(daily?.temperature_2m_max[index])}</span></span>
    </li>)}{!days.length && <li className="forecast-unavailable">Forecast unavailable</li>}</ol>
    <span className="sr-only" role="status">{state.refreshing ? "Updating weather" : status}. Weather data by Open-Meteo.</span>
  </section>;
}
