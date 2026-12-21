import type { Position } from "./nearest";

export type LocationFailure = "insecure" | "denied" | "unavailable" | "timeout";

export type LocationResult =
  { ok: true; position: Position } | { ok: false; failure: LocationFailure };

const OPTIONS: PositionOptions = {
  // City-level accuracy is enough and answers faster.
  enableHighAccuracy: false,
  timeout: 15_000,
  maximumAge: 10 * 60_000,
};

// Codes of GeolocationPositionError; the constants live only on the browser class.
const PERMISSION_DENIED = 1;
const TIMEOUT = 3;

export function failureOf(code: number): LocationFailure {
  if (code === PERMISSION_DENIED) return "denied";
  if (code === TIMEOUT) return "timeout";
  return "unavailable";
}

/**
 * The browser's position, once. Browsers only offer it on HTTPS (or
 * localhost) and answer "denied" otherwise, so that case is told apart first.
 * The position stays in the browser.
 */
export function locate(
  geolocation: Geolocation | undefined,
  secure: boolean,
): Promise<LocationResult> {
  if (!secure) return Promise.resolve({ ok: false, failure: "insecure" });
  if (!geolocation)
    return Promise.resolve({ ok: false, failure: "unavailable" });
  return new Promise((resolve) => {
    geolocation.getCurrentPosition(
      ({ coords }) => {
        resolve({
          ok: true,
          position: { latitude: coords.latitude, longitude: coords.longitude },
        });
      },
      (error) => {
        resolve({ ok: false, failure: failureOf(error.code) });
      },
      OPTIONS,
    );
  });
}

/** `locate` with this browser's geolocation, which old or locked-down browsers lack. */
export const locateHere = () =>
  locate(
    "geolocation" in navigator ? navigator.geolocation : undefined,
    window.isSecureContext,
  );
