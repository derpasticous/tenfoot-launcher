// Strictly two-dimensional focus movement (plan §4.1): pressing a direction
// chooses the nearest item whose centre lies in that direction. Items that
// line up with the current one (overlap it across the movement axis) win
// outright; only when none lies ahead does focus go to an item that does not
// line up (so Right in a row of buttons of different widths stays on the
// row). If there is none at all, focus stays.

export type Direction = "up" | "down" | "left" | "right";

export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** How much a sideways offset counts against a candidate, relative to distance. */
const ALIGNMENT_WEIGHT = 2;

export function nextIndex(boxes: Box[], current: number, direction: Direction): number {
  const from = boxes[current];
  if (!from) return current;
  const fx = from.x + from.width / 2;
  const fy = from.y + from.height / 2;
  let best = current;
  let bestScore = Number.POSITIVE_INFINITY;
  let bestAligned = false;
  boxes.forEach((box, index) => {
    if (index === current) return;
    const cx = box.x + box.width / 2;
    const cy = box.y + box.height / 2;
    const dx = cx - fx;
    const dy = cy - fy;
    const [ahead, sideways] =
      direction === "right" ? [dx, dy] : direction === "left" ? [-dx, dy] : direction === "down" ? [dy, dx] : [-dy, dx];
    if (ahead <= 1) return;
    // Tiles that overlap the current one across the movement axis count as aligned.
    const overlaps =
      direction === "left" || direction === "right"
        ? box.y < from.y + from.height && box.y + box.height > from.y
        : box.x < from.x + from.width && box.x + box.width > from.x;
    if (bestAligned && !overlaps) return;
    const score = ahead + (overlaps ? 0 : Math.abs(sideways) * ALIGNMENT_WEIGHT);
    if ((overlaps && !bestAligned) || score < bestScore) {
      bestScore = score;
      best = index;
      bestAligned = overlaps;
    }
  });
  return best;
}

