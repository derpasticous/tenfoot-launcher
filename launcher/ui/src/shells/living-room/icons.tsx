// The Living Room's own line icons: weather, launcher symbols and status.
// One 24-unit grid, one stroke weight (--shell-living-room-stroke), round
// joins. Colours come from CSS classes (living-room.css), never from here.

import type { ReactNode } from "react";
import type { SymbolName, WeatherKind } from "../../core/data/types";

function Svg({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <svg viewBox="0 0 24 24" className={`lr-icon ${className ?? ""}`} aria-hidden="true" focusable="false">
      {children}
    </svg>
  );
}

/** A cloud whose flat base sits on y = `base`. */
const cloud = (base: number) =>
  `M6.6 ${base}h10.6a3.6 3.6 0 0 0 .5-7.17 5.2 5.2 0 0 0-10.05-.9A4.05 4.05 0 0 0 6.6 ${base}z`;

const rays = (cx: number, cy: number, inner: number, outer: number, count = 8) =>
  Array.from({ length: count }, (_, i) => {
    const a = (i * 2 * Math.PI) / count;
    const p = (r: number) => `${(cx + r * Math.cos(a)).toFixed(2)} ${(cy + r * Math.sin(a)).toFixed(2)}`;
    return `M${p(inner)}L${p(outer)}`;
  }).join("");

export function WeatherIcon({ kind, className }: { kind: WeatherKind; className?: string }) {
  switch (kind) {
    case "clear":
      return (
        <Svg className={className}>
          <g className="lr-sun">
            <circle cx="12" cy="12" r="4.2" />
            <path d={rays(12, 12, 6.8, 9.4)} />
          </g>
        </Svg>
      );
    case "partlyCloudy":
      return (
        <Svg className={className}>
          <g className="lr-sun">
            <circle cx="8.4" cy="8" r="3" />
            <path d={rays(8.4, 8, 4.9, 6.6, 6)} />
          </g>
          <path className="lr-cloud" d={cloud(20)} />
        </Svg>
      );
    case "cloudy":
      return (
        <Svg className={className}>
          <path className="lr-cloud" d={cloud(18.5)} />
        </Svg>
      );
    case "rain":
      return (
        <Svg className={className}>
          <path className="lr-cloud" d={cloud(15)} />
          <path className="lr-rain" d="M8.6 18l-1 3M12.6 18l-1 3M16.6 18l-1 3" />
        </Svg>
      );
    case "snow":
      return (
        <Svg className={className}>
          <path className="lr-cloud" d={cloud(15)} />
          <path className="lr-snow" d="M8 19.2h.01M12 21h.01M16 19.2h.01M10 22.6h.01M14 22.6h.01" />
        </Svg>
      );
    case "storm":
      return (
        <Svg className={className}>
          <path className="lr-cloud" d={cloud(15)} />
          <path className="lr-bolt" d="M12.8 16l-2.6 3.8h3.2l-2 3.4" />
        </Svg>
      );
    case "fog":
      return (
        <Svg className={className}>
          <path className="lr-cloud" d={cloud(13.5)} />
          <path className="lr-cloud" d="M4 17h16M6 20.5h12" />
        </Svg>
      );
  }
}

/** An eight-tooth gear outline, computed once. */
const GEAR = (() => {
  const teeth = 8;
  const pitch = (2 * Math.PI) / teeth;
  const pt = (r: number, a: number) => `${(12 + r * Math.cos(a)).toFixed(2)} ${(12 + r * Math.sin(a)).toFixed(2)}`;
  const parts: string[] = [];
  for (let i = 0; i < teeth; i++) {
    const a = i * pitch;
    parts.push(pt(7.1, a - pitch * 0.3), pt(9.6, a - pitch * 0.17), pt(9.6, a + pitch * 0.17), pt(7.1, a + pitch * 0.3));
  }
  return `M${parts.join("L")}z`;
})();

export function GearIcon() {
  return (
    <Svg>
      <path d={GEAR} />
      <circle cx="12" cy="12" r="2.8" />
    </Svg>
  );
}

export function SymbolIcon({ name }: { name: SymbolName }) {
  switch (name) {
    case "settings":
      return <GearIcon />;
    case "add":
      return (
        <Svg>
          <path d="M12 4.5v15M4.5 12h15" />
        </Svg>
      );
    case "picture":
      return (
        <Svg>
          <rect x="3" y="4.5" width="18" height="15" rx="2.2" />
          <circle cx="15.5" cy="9.5" r="1.8" />
          <path d="M3.5 17.5l5.2-5.4 4.3 4.4 2.2-2.2 4.8 4.6" />
        </Svg>
      );
    case "themes":
      return (
        <Svg>
          <path d="M12 3.4c-4.9 0-8.6 3.7-8.6 8.4s3.8 8.6 8.2 8.6c1.2 0 1.8-.8 1.8-1.7 0-.5-.2-.9-.5-1.3-.3-.3-.5-.8-.5-1.3 0-1 .8-1.8 1.8-1.8h2.1c2.6 0 4.3-1.9 4.3-4.3 0-3.7-3.8-6.6-8.6-6.6z" />
          <circle cx="7.6" cy="11.4" r="1.2" />
          <circle cx="10.4" cy="7.4" r="1.2" />
          <circle cx="15" cy="7.6" r="1.2" />
        </Svg>
      );
    case "power":
      return (
        <Svg>
          <path d="M12 3.5v8" />
          <path d="M7.1 6.6a7.2 7.2 0 1 0 9.8 0" />
        </Svg>
      );
    case "usb":
      return <UsbIcon />;
  }
}

export function NetworkIcon({ online }: { online: boolean }) {
  return (
    <Svg className={online ? undefined : "lr-icon-off"}>
      <path d="M2.8 9.2a13.4 13.4 0 0 1 18.4 0M6 12.6a8.8 8.8 0 0 1 12 0M9.2 16a4.2 4.2 0 0 1 5.6 0" />
      <path d="M12 19.4h.01" className="lr-dot" />
      {online ? null : <path d="M4 3.5l16 17" />}
    </Svg>
  );
}

export function WarningIcon() {
  return (
    <Svg>
      <path d="M10.3 4.2L2.7 17.6a2 2 0 0 0 1.7 3h15.2a2 2 0 0 0 1.7-3L13.7 4.2a2 2 0 0 0-3.4 0z" />
      <path d="M12 9.5v4.5M12 17.4h.01" />
    </Svg>
  );
}

export function UsbIcon() {
  return (
    <Svg>
      <rect x="7.5" y="9" width="9" height="12" rx="1.8" />
      <path d="M9.5 9V3.5h5V9M11 5.8h.01M13 5.8h.01" />
    </Svg>
  );
}
