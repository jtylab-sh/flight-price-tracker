/** A place on the globe, in degrees; airports fit as they are. */
export interface Point {
  latitude: number;
  longitude: number;
}

type Vector = [number, number, number];

const RADIANS = Math.PI / 180;

function toVector({ latitude, longitude }: Point): Vector {
  const lat = latitude * RADIANS;
  const lon = longitude * RADIANS;
  return [
    Math.cos(lat) * Math.cos(lon),
    Math.cos(lat) * Math.sin(lon),
    Math.sin(lat),
  ];
}

function toPoint([x, y, z]: Vector): Point {
  return {
    latitude: Math.atan2(z, Math.hypot(x, y)) / RADIANS,
    longitude: Math.atan2(y, x) / RADIANS,
  };
}

/**
 * `[longitude, latitude]` points along the shorter great circle between two
 * places. Longitudes run on without a jump where the arc crosses the date
 * line (Tokyo to Los Angeles ends at 241.6, not -118.4), which is how
 * MapLibre wants a line that crosses it.
 */
export function greatCircle(
  from: Point,
  to: Point,
  segments = 64,
): [number, number][] {
  const a = toVector(from);
  const b = toVector(to);
  const angle = Math.acos(
    Math.min(1, Math.max(-1, a[0] * b[0] + a[1] * b[1] + a[2] * b[2])),
  );
  // The same place, or opposite ends of the Earth: no single shorter arc.
  if (Math.sin(angle) < 1e-9) {
    return [
      [from.longitude, from.latitude],
      [to.longitude, to.latitude],
    ];
  }
  const line: [number, number][] = [];
  let previous = from.longitude;
  for (let step = 0; step <= segments; step++) {
    const share = step / segments;
    const wa = Math.sin((1 - share) * angle) / Math.sin(angle);
    const wb = Math.sin(share * angle) / Math.sin(angle);
    const { latitude, longitude } = toPoint([
      wa * a[0] + wb * b[0],
      wa * a[1] + wb * b[1],
      wa * a[2] + wb * b[2],
    ]);
    previous = longitude + 360 * Math.round((previous - longitude) / 360);
    line.push([previous, latitude]);
  }
  return line;
}

/** The middle of some places on the sphere; null when there is none. */
export function centerOf(points: readonly Point[]): Point | null {
  const sum: Vector = [0, 0, 0];
  for (const point of points) {
    const [x, y, z] = toVector(point);
    sum[0] += x;
    sum[1] += y;
    sum[2] += z;
  }
  return Math.hypot(...sum) < 1e-9 ? null : toPoint(sum);
}

/**
 * The MapLibre zoom at which the whole globe fills 90% of the shorter side
 * of a box. A globe's radius in pixels is 512 * 2^zoom / (2 pi), divided by
 * the cosine of the latitude at the centre; seen through MapLibre's camera
 * the disc comes out about 80% as wide (measured in the screenshots).
 */
export function wholeGlobeZoom(
  width: number,
  height: number,
  latitude: number,
): number {
  const radius = Math.max(1, (0.45 * Math.min(width, height)) / 0.8);
  return Math.log2((2 * Math.PI * radius * Math.cos(latitude * RADIANS)) / 512);
}
