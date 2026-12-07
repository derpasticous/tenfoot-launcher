// Share a theme as a short code, or use one someone sent (brief §4).
// Pasting needs a keyboard or the Paste button; everything else works with the remote.

import { useState } from "react";
import type { SkinV1 } from "../../core/skin";
import { themeAdapter } from "../../theme/adapter";
import { FocusButton, Status, useThemeFocusable } from "./parts";

export function ShareCode({ skin, onImported }: { skin: SkinV1; onImported: (skin: SkinV1) => Promise<string> }) {
  const [code, setCode] = useState<string | null>(null);
  const [pasted, setPasted] = useState("");
  const [message, setMessage] = useState<{ text: string; tone: "info" | "warning" } | null>(null);
  const input = useThemeFocusable("themes-code-input");

  const show = async () => {
    const result = await themeAdapter().exportCode(skin);
    if (result.ok) {
      setCode(result.code);
      setMessage({ text: "This is your theme code. Copy it and send it to someone.", tone: "info" });
    } else setMessage({ text: result.message, tone: "warning" });
  };

  const copy = async () => {
    if (!code) return;
    try {
      await navigator.clipboard.writeText(code);
      setMessage({ text: "The code is copied.", tone: "info" });
    } catch {
      setMessage({ text: "The code could not be copied here. Copy it from the box by hand.", tone: "warning" });
    }
  };

  const paste = async () => {
    try {
      setPasted(await navigator.clipboard.readText());
      setMessage({ text: "Pasted. Choose \"Use this code\".", tone: "info" });
    } catch {
      setMessage({ text: "Nothing to paste. Copy a theme code first.", tone: "warning" });
    }
  };

  const use = async () => {
    if (!pasted.trim()) {
      setMessage({ text: "Paste a theme code into the box first.", tone: "warning" });
      return;
    }
    const result = await themeAdapter().importCode(pasted);
    if (!result.ok) {
      setMessage({ text: result.message, tone: "warning" });
      return;
    }
    // The daemon saves an imported theme itself; the preview's mock does not.
    const saved = result.applied ? "" : ` ${await onImported(result.skin)}`;
    setMessage({ text: `${result.message}${saved}`, tone: "info" });
  };

  return (
    <div className="themes-share">
      <div className="themes-row">
        <FocusButton id="themes-export" onSelect={show}>
          Show my theme code
        </FocusButton>
        {code && (
          <FocusButton id="themes-copy" onSelect={copy}>
            Copy the code
          </FocusButton>
        )}
      </div>
      {code && <p className="themes-code">{code}</p>}

      <label className="themes-label" htmlFor="themes-code-input">
        Theme code from someone else
      </label>
      <textarea
        id="themes-code-input"
        ref={input.ref}
        {...input.props}
        className="themes-code-input"
        value={pasted}
        onChange={(e) => setPasted(e.target.value)}
        placeholder="TVL1-..."
        spellCheck={false}
      />
      <div className="themes-row">
        <FocusButton id="themes-paste" onSelect={paste}>
          Paste
        </FocusButton>
        <FocusButton id="themes-import" onSelect={use}>
          Use this code
        </FocusButton>
      </div>
      <Status text={message?.text ?? null} tone={message?.tone} />
    </div>
  );
}
