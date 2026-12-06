// A live copy of the home screen in an inert frame (theme/preview.ts). Only one
// is ever on screen, so only the highlighted look runs live.

import { useEffect, useRef, useState } from "react";
import { useDisplay } from "../../core/data/hooks";
import type { SkinV1 } from "../../core/skin";
import { PREVIEW_READY, postPreviewSkin, previewUrl } from "../../theme/preview";

/** Wait this long after the highlight moves before loading another look. */
const SETTLE = 250;

export function LivePreview({ shellId, skin, caption }: { shellId: string; skin: SkinV1; caption: string }) {
  const display = useDisplay();
  const frame = useRef<HTMLIFrameElement>(null);
  const latest = useRef(skin);
  const [src, setSrc] = useState(() => previewUrl(shellId, display));

  useEffect(() => {
    latest.current = skin;
    postPreviewSkin(frame.current, skin);
  }, [skin]);

  useEffect(() => {
    const next = previewUrl(shellId, { lite: display.lite, reduceMotion: display.reduceMotion, textScale: display.textScale });
    const timer = window.setTimeout(() => setSrc(next), SETTLE);
    return () => window.clearTimeout(timer);
  }, [shellId, display.lite, display.reduceMotion, display.textScale]);

  useEffect(() => {
    const onMessage = (event: MessageEvent) => {
      if (event.source !== frame.current?.contentWindow) return;
      if ((event.data as { type?: string })?.type === PREVIEW_READY) postPreviewSkin(frame.current, latest.current);
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, []);

  return (
    <figure className="themes-preview">
      {/* The frame shows the launcher's own page: a sandbox would give it an
          opaque origin, and then its module scripts could not load. It is inert instead. */}
      {/* oxlint-disable-next-line react/iframe-missing-sandbox */}
      <iframe
        ref={frame}
        className="themes-preview-frame"
        src={src}
        title={caption}
        tabIndex={-1}
        inert
        aria-hidden="true"
        onLoad={() => {
          postPreviewSkin(frame.current, latest.current);
          // If the frame took the keyboard anyway, give it back to the highlighted item.
          if (document.activeElement === frame.current) {
            document.querySelector<HTMLElement>('[data-focused="true"]')?.focus({ preventScroll: true });
          }
        }}
      />
      <figcaption className="themes-preview-caption">{caption}</figcaption>
    </figure>
  );
}
