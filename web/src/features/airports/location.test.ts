import { describe, expect, it } from "vitest";
import { failureOf, locate } from "./location";

type Outcome =
  { coords: { latitude: number; longitude: number } } | { code: number };

function fakeGeolocation(outcome: Outcome): Geolocation {
  return {
    getCurrentPosition: (onSuccess, onError) => {
      if ("coords" in outcome) onSuccess(outcome as GeolocationPosition);
      else onError?.(outcome as GeolocationPositionError);
    },
  } as Geolocation;
}

describe("locate", () => {
  it("returns the position", async () => {
    const geolocation = fakeGeolocation({
      coords: { latitude: 45.46, longitude: 9.19 },
    });
    expect(await locate(geolocation, true)).toEqual({
      ok: true,
      position: { latitude: 45.46, longitude: 9.19 },
    });
  });

  it("says when the page is not on HTTPS, before asking", async () => {
    const geolocation = fakeGeolocation({ code: 1 });
    expect(await locate(geolocation, false)).toEqual({
      ok: false,
      failure: "insecure",
    });
  });

  it("treats a browser without geolocation as unavailable", async () => {
    expect(await locate(undefined, true)).toMatchObject({
      failure: "unavailable",
    });
  });

  it("maps each browser error", async () => {
    expect(await locate(fakeGeolocation({ code: 1 }), true)).toMatchObject({
      failure: "denied",
    });
    expect([failureOf(2), failureOf(3)]).toEqual(["unavailable", "timeout"]);
  });
});
