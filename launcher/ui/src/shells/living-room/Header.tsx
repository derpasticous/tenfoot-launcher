// The top of the Living Room: the time, the date and a small status line on
// the left; the weather card on the right. It steps back (fades) while the family
// browses the lower rows, as in the owner's reference.

import { useLayoutEffect, useRef } from "react";
import { screen } from "../../core/actions";
import { useClock, useStatus, useWeather } from "../../core/data/hooks";
import type { Weather, WeatherDay, WeatherKind } from "../../core/data/types";
import { useFocusable } from "../../core/focus";
import { GearIcon, NetworkIcon, UsbIcon, WeatherIcon } from "./icons";

export function Header({ hidden, onFocusHeader }: { hidden: boolean; onFocusHeader: () => void }) {
  return (
    <header className="lr-header" data-hidden={hidden}>
      <div className="lr-clock">
        <Clock />
        <StatusLine onFocused={onFocusHeader} />
      </div>
      <WeatherCard />
    </header>
  );
}

const timeFormat = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });
const dateFormat = new Intl.DateTimeFormat(undefined, { weekday: "long", month: "long", day: "numeric" });

function Clock() {
  const now = useClock();
  const parts = timeFormat.formatToParts(now);
  const time = parts
    .filter((p) => p.type !== "dayPeriod")
    .map((p) => p.value)
    .join("")
    .trim();
  const period = parts.find((p) => p.type === "dayPeriod")?.value;
  return (
    <>
      <p className="lr-time">
        <time dateTime={now.toISOString()}>{time}</time>
        {period ? <span className="lr-period">{period}</span> : null}
      </p>
      <p className="lr-date">{dateFormat.format(now)}</p>
    </>
  );
}

function StatusLine({ onFocused }: { onFocused: () => void }) {
  const status = useStatus();
  const online = status.network === "online";
  return (
    <div className="lr-status">
      {status.usb ? (
        <span className="lr-status-item">
          <UsbIcon />
          <span>USB stick plugged in</span>
        </span>
      ) : null}
      <span className="lr-status-item" data-warning={!online}>
        <NetworkIcon online={online} />
        {online ? <span className="visually-hidden">Connected to the internet</span> : <span>No internet</span>}
      </span>
      <SettingsButton onFocused={onFocused} />
    </div>
  );
}

function SettingsButton({ onFocused }: { onFocused: () => void }) {
  const f = useFocusable("living-room-settings", () => screen.set("settings"));
  const notify = useRef(onFocused);
  useLayoutEffect(() => {
    notify.current = onFocused;
  });
  useLayoutEffect(() => {
    if (f.focused) notify.current();
  }, [f.focused]);
  return (
    <button
      type="button"
      id="living-room-settings-button"
      ref={f.ref}
      {...f.props}
      className="lr-status-button"
>
      <GearIcon />
      <span>Settings</span>
    </button>
  );
}

const round = (n: number) => Math.round(n);

/** Spoken names for the forecast pictures (screen readers). */
const CONDITION: Record<WeatherKind, string> = {
  clear: "Sunny",
  partlyCloudy: "Partly cloudy",
  cloudy: "Cloudy",
  rain: "Rain",
  snow: "Snow",
  storm: "Thunderstorms",
  fog: "Fog",
};

/** "Today", then short weekday names, from local ISO dates. */
function dayName(day: WeatherDay, index: number): string {
  if (index === 0) return "Today";
  const [y, m, d] = day.date.split("-").map(Number);
  return new Date(y, m - 1, d).toLocaleDateString(undefined, { weekday: "short" });
}

const shortTime = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });

function WeatherCard() {
  const weather = useWeather();
  if (!weather) {
    return (
      <section className="lr-weather" aria-label="Weather">
        <p className="lr-weather-empty">The weather will show here once the TV is online.</p>
      </section>
    );
  }
  return <Forecast weather={weather} />;
}

function Forecast({ weather }: { weather: Weather }) {
  const today = weather.days[0];
  return (
    <section className="lr-weather" aria-label={`Weather in ${weather.place}`}>
      <div className="lr-weather-now">
        <WeatherIcon kind={weather.now.kind} className="lr-weather-now-icon" />
        <div>
          <p className="lr-temperature">
            {round(weather.now.temperature)}°{weather.unit}
          </p>
          <p className="lr-weather-text">
            {weather.now.description}
            {today ? `. High ${round(today.high)}°, low ${round(today.low)}°` : ""}
          </p>
        </div>
      </div>
      <ol className="lr-days">
        {weather.days.slice(0, 5).map((day, i) => (
          <li key={day.date} className="lr-day">
            <span className="lr-day-name">{dayName(day, i)}</span>
            <WeatherIcon kind={day.kind} className="lr-day-icon" />
            <span className="visually-hidden">{CONDITION[day.kind]}</span>
            <span className="lr-day-temps">
              <span className="lr-day-high">{round(day.high)}°</span>{" "}
              <span className="lr-day-low">{round(day.low)}°</span>
            </span>
          </li>
        ))}
      </ol>
      <p className="lr-credit">
        {weather.stale ? `Last checked at ${shortTime.format(new Date(weather.fetchedAt))}. ` : ""}
        {weather.attribution}
      </p>
    </section>
  );
}
