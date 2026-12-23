import { describe, expect, it } from "vitest";
import { redirectFor, type Area } from "./guard";

const user = { id: 1, username: "ada", isAdmin: true, locale: "en" } as const;
const fresh = { setupRequired: true, user: null, passkeys: false };
const signedOut = { setupRequired: false, user: null, passkeys: false };
const signedIn = { setupRequired: false, user, passkeys: false };
const areas: Area[] = ["setup", "sign-in", "app"];
const at = (address: string) => new URL(address, "http://localhost");

describe("redirectFor", () => {
  it("sends everyone to setup on a fresh install", () => {
    const targets = areas.map((area) => redirectFor(fresh, area, at("/")));
    expect(targets).toEqual([null, "/setup", "/setup"]);
  });

  it("sends signed-out visitors to sign-in, which keeps their address", () => {
    const to = (area: Area, address: string) =>
      redirectFor(signedOut, area, at(address));
    expect(to("app", "/trips/12")).toBe("/sign-in?next=%2Ftrips%2F12");
    expect(to("app", "/explore?from=MXP&stay=5-7")).toBe(
      "/sign-in?next=%2Fexplore%3Ffrom%3DMXP%26stay%3D5-7",
    );
    expect(to("sign-in", "/sign-in")).toBeNull();
  });

  it("keeps signed-in users in the app", () => {
    const targets = areas.map((area) =>
      redirectFor(signedIn, area, at("/x?next=%2Ftrips%2F12")),
    );
    expect(targets).toEqual(["/trips", "/trips", null]);
  });

  it("lets the sign-in page say who signed in elsewhere", () => {
    const elsewhere = at("/sign-in?elsewhere");
    expect(redirectFor(signedIn, "sign-in", elsewhere)).toBeNull();
  });
});
