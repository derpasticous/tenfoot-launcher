// The colour editor (plan §4.8, brief §4): choose a colour role, then a swatch
// or a lighter/darker step. Changes show at once in the preview; contrast
// problems are listed but never stop saving.

import { useMemo, useState } from "react";
import type { SkinV1 } from "../../core/skin";
import { adjustLightness, contrastWarnings, isHexColour, withAlphaOf, type ColourRole } from "../../theme/colour";
import { FocusButton } from "./parts";

/** Every colour role, in the order of ColorRoles::ROLES, in plain words. */
export const ROLE_NAMES: [ColourRole, string][] = [
  ["background", "Background"],
  ["surface", "Panels over the picture"],
  ["surfaceStrong", "Solid panels"],
  ["text", "Text"],
  ["textMuted", "Quiet text"],
  ["accent", "Highlight"],
  ["onAccent", "Text on the highlight"],
  ["focus", "Focus outline"],
  ["focusInner", "Focus inner ring"],
  ["scrim", "Shade over the picture"],
  ["warning", "Warnings"],
];

/** How much one Lighter or Darker press changes (HSL lightness). */
const STEP = 0.05;

/** The swatches defined in tokens.css (--swatch-1 ...), read once. */
function readSwatches(): string[] {
  const style = getComputedStyle(document.documentElement);
  const count = Number(style.getPropertyValue("--swatch-count").trim()) || 0;
  const out: string[] = [];
  for (let i = 1; i <= count; i++) {
    const value = style.getPropertyValue(`--swatch-${i}`).trim();
    if (isHexColour(value)) out.push(value);
  }
  return out;
}

export function ColourEditor({ skin, onChange }: { skin: SkinV1; onChange: (skin: SkinV1) => void }) {
  const [role, setRole] = useState<ColourRole>("background");
  const swatches = useMemo(() => readSwatches(), []);
  const warnings = contrastWarnings(skin);
  const roleName = ROLE_NAMES.find(([r]) => r === role)?.[1] ?? role;

  const setColour = (value: string) => onChange({ ...skin, colors: { ...skin.colors, [role]: value } });

  return (
    <div className="themes-editor">
      <fieldset className="themes-group themes-roles">
        <legend className="visually-hidden">Which colour to change</legend>
        {ROLE_NAMES.map(([r, name]) => (
          <FocusButton key={r} id={`themes-role-${r}`} className="themes-role" pressed={r === role} onSelect={() => setRole(r)}>
            <span className="themes-chip" style={{ background: skin.colors[r] }} aria-hidden="true" />
            {name}
          </FocusButton>
        ))}
      </fieldset>

      <fieldset className="themes-group themes-picker">
        <legend className="themes-picker-title">
          Changing: <strong>{roleName}</strong>
        </legend>
        <div className="themes-swatches">
          {swatches.map((value, i) => (
            <FocusButton
              key={value}
              id={`themes-swatch-${i + 1}`}
              className="themes-swatch"
              label={`Colour ${i + 1}`}
              pressed={withAlphaOf(value, skin.colors[role]) === skin.colors[role].toLowerCase()}
              onSelect={() => setColour(withAlphaOf(value, skin.colors[role]))}
            >
              <span className="themes-swatch-fill" style={{ background: value }} aria-hidden="true" />
            </FocusButton>
          ))}
        </div>
        <div className="themes-row">
          <FocusButton id="themes-lighter" onSelect={() => setColour(adjustLightness(skin.colors[role], STEP))}>
            Lighter
          </FocusButton>
          <FocusButton id="themes-darker" onSelect={() => setColour(adjustLightness(skin.colors[role], -STEP))}>
            Darker
          </FocusButton>
        </div>
      </fieldset>

      <output className="themes-warnings" aria-live="polite">
        {warnings.length > 0 && (
          <>
            <p className="themes-warnings-title">Some text may be hard to read. You can still save.</p>
            <ul>
              {warnings.map((w) => (
                <li key={`${w.foreground}-${w.background}`}>{w.message}</li>
              ))}
            </ul>
          </>
        )}
      </output>
    </div>
  );
}
