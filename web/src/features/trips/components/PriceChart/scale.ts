// Geometry of the price history chart, kept apart from React so it can be
// tested. Prices are in minor units, times in milliseconds.

export interface PricePoint {
  at: number;
  amount: number;
}

/** How far a value is from `from` to `to`, in percent; 0 when they are equal. */
const percent = (value: number, from: number, to: number) =>
  from === to ? 0 : ((value - from) / (to - from)) * 100;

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

/** Everything the chart draws, in percent of its plot, from the top left. */
export function chartGeometry(points: readonly PricePoint[], minStep = 1) {
  const amounts = points.map(({ amount }) => amount);
  const times = points.map(({ at }) => at);
  const ticks = niceTicks(
    Math.min(...amounts),
    Math.max(...amounts),
    4,
    minStep,
  );
  const start = Math.min(...times);
  const end = Math.max(...times);
  const y = (amount: number) =>
    100 - percent(amount, ticks[0] ?? 0, ticks.at(-1) ?? 0);
  const xy = points.map(({ at, amount }): [number, number] => [
    percent(at, start, end),
    y(amount),
  ]);
  const line = stepPath(xy, 100);
  return {
    line,
    area: line && `${line}V100H0Z`,
    ticks: ticks.map((value) => ({ value, y: y(value) })),
    lows: newLows(amounts).map((index) => ({
      index,
      x: xy[index]?.[0] ?? 0,
      y: xy[index]?.[1] ?? 0,
    })),
  };
}
