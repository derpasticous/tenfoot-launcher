// Frame timing for the heartbeat (plan §3.5 rule 6, §6.4), ported from spike
// 0.1's meter. A short sampler runs only after a focus move, for the length
// of the move plus two frames; the idle screen has no animation loop (§6.4
// rule 7). The heartbeat takes the worst frame since the last heartbeat, or 0
// when nothing moved.

const FRAME_60HZ = 1000 / 60;
const EXTRA_FRAMES = 2;

/** Reads a duration variable such as --motion-focus ("150ms" or "0.15s") in milliseconds. */
export function durationVar(name: string): number {
  const raw = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  const value = Number.parseFloat(raw);
  if (Number.isNaN(value)) return 0;
  return raw.endsWith("ms") ? value : value * 1000;
}

export interface FrameMeter {
  /** A focus move started now: sample frames until it has finished. */
  moved(): void;
  /** The longest gap between two frames since the last call, in ms (0 if nothing moved). */
  takeWorst(): number;
  stop(): void;
}

export function createFrameMeter(): FrameMeter {
  let worst = 0;
  let last = 0;
  let until = 0;
  let frame: number | null = null;

  const tick = (now: number) => {
    worst = Math.max(worst, now - last);
    last = now;
    frame = now < until ? requestAnimationFrame(tick) : null;
  };

  return {
    moved() {
      const now = performance.now();
      until = now + durationVar("--motion-focus") + EXTRA_FRAMES * FRAME_60HZ;
      if (frame === null) {
        last = now;
        frame = requestAnimationFrame(tick);
      }
    },
    takeWorst() {
      const value = Math.round(worst * 10) / 10;
      worst = 0;
      return value;
    },
    stop() {
      if (frame !== null) cancelAnimationFrame(frame);
      frame = null;
    },
  };
}

/** Starts the meter on every move key, remote button, wheel step or swipe. */
export function watchMoves(meter: FrameMeter): () => void {
  const onMove = () => meter.moved();
  const types = ["keydown", "tvl-action", "wheel", "pointerup"];
  for (const t of types) window.addEventListener(t, onMove, { capture: true, passive: true });
  return () => {
    for (const t of types) window.removeEventListener(t, onMove, { capture: true });
    meter.stop();
  };
}
