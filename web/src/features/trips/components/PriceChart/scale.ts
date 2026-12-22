// Geometry of the price history chart, kept apart from React so it can be
// tested. Prices are in minor units, times in milliseconds.

export interface PricePoint {
  at: number;
  amount: number;
}

export interface Box {
  width: number;
  height: number;
  left: number;
  right: number;
  top: number;
  bottom: number;
}

/** Maps a domain onto a range; an empty domain maps to the range's start. */
export function linearScale(
  [d0, d1]: [number, number],
  [r0, r1]: [number, number],
): (value: number) => number {
  if (d0 === d1) return () => r0;
  return (value) => r0 + ((value - d0) / (d1 - d0)) * (r1 - r0);
}

/**
 * About `count` round tick values (1, 2 or 5 times a power of ten, never
 * finer than `minStep`) that cover min and max.
 */
export function niceTicks(
  min: number,
  max: number,
  count = 4,
  minStep = 1,
): number[] {
  const raw = Math.max((max - min) / count, minStep);
  const power = 10 ** Math.floor(Math.log10(raw));
  const step =
    [1, 2, 5, 10].map((m) => m * power).find((s) => s >= raw) ?? 10 * power;
  const first = Math.floor(min / step) * step;
  const last = Math.max(Math.ceil(max / step) * step, first + step);
  const ticks: number[] = [];
  for (let tick = first; tick <= last + step / 2; tick += step)
    ticks.push(tick);
  return ticks;
}

/**
 * An SVG path that holds each value until the next one, then steps: a price
 * stays the best until a check finds another. The last one runs to `endX`.
 */
export function stepPath(points: [number, number][], endX: number): string {
  const [first, ...rest] = points;
  if (!first) return "";
  const segments = [`M${fmt(first[0])} ${fmt(first[1])}`];
  for (const [x, y] of rest) segments.push(`H${fmt(x)}V${fmt(y)}`);
  segments.push(`H${fmt(endX)}`);
  return segments.join("");
}

/** Indexes of the points that set a new lowest price (the first never does). */
export function newLows(amounts: readonly number[]): number[] {
  const lows: number[] = [];
  let lowest = amounts[0] ?? Infinity;
  amounts.forEach((amount, index) => {
    if (index > 0 && amount < lowest) {
      lows.push(index);
      lowest = amount;
    }
  });
  return lows;
}

const fmt = (n: number) => String(Math.round(n * 10) / 10);

/** Everything the chart draws, in the coordinates of `box`. */
export function chartGeometry(
  points: readonly PricePoint[],
  box: Box,
  minStep = 1,
) {
  const amounts = points.map(({ amount }) => amount);
  const times = points.map(({ at }) => at);
  const ticks = niceTicks(
    Math.min(...amounts),
    Math.max(...amounts),
    4,
    minStep,
  );
  const bottomY = box.height - box.bottom;
  const endX = box.width - box.right;
  const x = linearScale(
    [Math.min(...times), Math.max(...times)],
    [box.left, endX],
  );
  const y = linearScale([ticks[0] ?? 0, ticks.at(-1) ?? 0], [bottomY, box.top]);
  const xy = points.map(({ at, amount }): [number, number] => [
    x(at),
    y(amount),
  ]);
  const line = stepPath(xy, endX);
  return {
    line,
    area: line && `${line}V${fmt(bottomY)}H${fmt(box.left)}Z`,
    ticks: ticks.map((value) => ({ value, y: y(value) })),
    lows: newLows(amounts).map((index) => ({
      index,
      x: xy[index]?.[0] ?? 0,
      y: xy[index]?.[1] ?? 0,
    })),
  };
}
