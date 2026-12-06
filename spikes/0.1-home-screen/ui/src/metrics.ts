// Frame timing for focus moves. A measurement runs only while a move is in
// progress, so the idle screen has no animation loop (plan §6.4 rule 7).

export interface MoveSample {
  /** Milliseconds from the key press to the frame that completes the move. */
  total: number;
  /** Longest gap between two frames during the move, in milliseconds. */
  worstFrame: number;
  /** Frames that took longer than one and a half frame periods at 60 Hz. */
  dropped: number;
}

const FRAME_60HZ = 1000 / 60;
const EXTRA_FRAMES = 2;

/** Reads a duration variable such as --motion-focus ("150ms" or "0.15s") in milliseconds. */
export function durationVar(name: string): number {
  const raw = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  const value = Number.parseFloat(raw);
  if (Number.isNaN(value)) return 0;
  return raw.endsWith("ms") ? value : value * 1000;
}

export function measureMove(startedAt: number, transition: number): Promise<MoveSample> {
  return new Promise((resolve) => {
    let last = startedAt;
    let worst = 0;
    let dropped = 0;
    const until = startedAt + transition + EXTRA_FRAMES * FRAME_60HZ;
    const tick = (now: number) => {
      const gap = now - last;
      worst = Math.max(worst, gap);
      if (gap > FRAME_60HZ * 1.5) dropped += 1;
      last = now;
      if (now >= until) {
        resolve({ total: now - startedAt, worstFrame: worst, dropped });
      } else {
        requestAnimationFrame(tick);
      }
    };
    requestAnimationFrame(tick);
  });
}

export function percentile(values: number[], p: number): number {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  const index = Math.min(sorted.length - 1, Math.ceil((p / 100) * sorted.length) - 1);
  return sorted[Math.max(0, index)];
}
