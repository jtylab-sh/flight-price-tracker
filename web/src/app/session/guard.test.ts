import { describe, expect, it } from "vitest";
import { redirectFor, type Area } from "./guard";

const user = { id: 1, username: "ada", isAdmin: true, locale: "en" } as const;
const fresh = { setupRequired: true, user: null, passkeys: false };
const signedOut = { setupRequired: false, user: null, passkeys: false };
const signedIn = { setupRequired: false, user, passkeys: false };
const areas: Area[] = ["setup", "sign-in", "app"];

describe("redirectFor", () => {
  it("sends everyone to setup on a fresh install", () => {
    expect(areas.map((area) => redirectFor(fresh, area))).toEqual([
      null,
      "/setup",
      "/setup",
    ]);
  });

  it("sends signed-out visitors to sign-in", () => {
    expect(areas.map((area) => redirectFor(signedOut, area))).toEqual([
      "/sign-in",
      null,
      "/sign-in",
    ]);
  });

  it("keeps signed-in users in the app", () => {
    expect(areas.map((area) => redirectFor(signedIn, area))).toEqual([
      "/trips",
      "/trips",
      null,
    ]);
  });
});
