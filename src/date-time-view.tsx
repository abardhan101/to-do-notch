import { calendarDate, clockParts, localDateKey, upcomingWeek } from "./date-time";
import { locationLabel, type LocationWeatherState } from "./weather";

export function CollapsedDateTime({ now, state }: { now: Date; state: LocationWeatherState }) {
  const timezone = state.location?.timezone || undefined;
  const date = calendarDate(now, timezone);
  const clock = clockParts(now, timezone);
  return <div className="collapsed-date-time">
    <time dateTime={now.toISOString()}>{clock.time} {clock.period}</time>
    <time dateTime={localDateKey(date)}>{date.toLocaleDateString("en-GB", { day: "2-digit", month: "short" })}</time>
  </div>;
}

export function DateTimePanel({ now, state }: { now: Date; state: LocationWeatherState }) {
  const timezone = state.location?.timezone || undefined;
  const date = calendarDate(now, timezone);
  const clock = clockParts(now, timezone);
  const today = localDateKey(date);
  const weekdayClass = date.getDay() === 0 ? "sunday" : date.getDay() === 6 ? "saturday" : "";
  return <section className="date-time-content" aria-label="Time and date">
    <div className="date-time-row">
      <time className="clock-value" dateTime={now.toISOString()}>{clock.time}<span className="clock-period">{clock.period}</span></time>
      <button className="date-time-detail location-label" type="button" title={timezone ? `Timezone: ${timezone}. Click to change location.` : "Using device time until a location is selected"}
        onClick={() => state.setEditing(true)}>{state.detecting ? "Detecting location..." : timezone ? locationLabel(state.location) : "Set location"}</button>
    </div>
    <div className="date-time-row">
      <time className="clock-value" dateTime={today}>
        <span className={weekdayClass}>{date.toLocaleDateString("en-GB", { weekday: "short" })}</span> {date.getDate()}
      </time>
      <span className="date-time-detail">{date.toLocaleDateString("en-GB", { month: "long" })}, {date.getFullYear()}</span>
    </div>
    <ol className="week-strip" aria-label="Upcoming week, Sunday to Saturday">
      {upcomingWeek(date).map((date, index) => <li className={`week-date ${index === 0 ? "sunday" : index === 6 ? "saturday" : ""}`} key={localDateKey(date)}>
        <time dateTime={localDateKey(date)} aria-current={localDateKey(date) === today ? "date" : undefined}
          aria-label={date.toLocaleDateString("en-GB", { weekday: "long", day: "numeric", month: "long", year: "numeric" })}>
          {String(date.getDate()).padStart(2, "0")}
        </time>
      </li>)}
    </ol>
    {state.error && <button className="location-status" type="button" title={state.error} onClick={() => state.setEditing(true)}>Location / weather unavailable · Choose city</button>}
  </section>;
}
