// Plain line symbols for launcher action tiles and the "more" arrows. Drawn
// here (no icon library, no copied artwork); they take the text colour.

import type { ReactElement } from "react";
import type { SymbolName } from "../../core/data/types";

/** A cog with eight teeth, as one closed outline. */
function gearOutline(): string {
  const teeth = 8;
  const outer = 10;
  const inner = 7.6;
  const points: string[] = [];
  for (let i = 0; i < teeth * 4; i++) {
    const angle = (i / (teeth * 4)) * Math.PI * 2;
    const r = i % 4 < 2 ? outer : inner;
    points.push(`${(12 + r * Math.cos(angle)).toFixed(2)} ${(12 + r * Math.sin(angle)).toFixed(2)}`);
  }
  return `M${points.join("L")}Z`;
}

const GEAR = gearOutline();

const shapes: Record<SymbolName | "arrowLeft" | "arrowRight", ReactElement> = {
  settings: (
    <>
      <path d={GEAR} />
      <circle cx="12" cy="12" r="3" />
    </>
  ),
  add: <path d="M12 4v16M4 12h16" />,
  picture: (
    <>
      <rect x="3" y="5" width="18" height="14" rx="2" />
      <circle cx="9" cy="10" r="1.8" />
      <path d="M3.5 17.5l5.5-5 4 3.5 3-2.5 4.5 4" />
    </>
  ),
  themes: (
    <>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M12 3.5a8.5 8.5 0 0 1 0 17z" fill="currentColor" />
    </>
  ),
  power: <path d="M12 3v8M7 6.5a7.5 7.5 0 1 0 10 0" />,
  usb: (
    <>
      <path d="M8 3h8v6H8z" />
      <path d="M6 9h12v7a5 5 0 0 1-5 5h-2a5 5 0 0 1-5-5z" />
      <path d="M10.5 5.5v1M13.5 5.5v1" />
    </>
  ),
  arrowLeft: <path d="M15 4l-8 8 8 8" />,
  arrowRight: <path d="M9 4l8 8-8 8" />,
};

export function LineSymbol({ name, className }: { name: keyof typeof shapes; className: string }) {
  return (
    <svg
      className={className}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      {shapes[name]}
    </svg>
  );
}
