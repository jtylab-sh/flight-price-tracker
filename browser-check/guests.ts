// Second accounts for the walks: made by invite through the API, each walk's
// own, and removed when it ends.
import type { APIRequestContext, Page } from "@playwright/test";
import { MADEIRA } from "../scripts/demo.ts";
import { en, expect, test as base } from "./watch.ts";

/** The password of every account the walks make, in a throwaway database. */
export const PASSWORD = "walker-guest"; // betterleaks:allow

export const SIGNED_OUT = { cookies: [], origins: [] };

/** Fills in sign-in for an account the walks made, and sends it. */
export async function signIn(page: Page, username: string) {
  const { auth } = en;
  await page.getByLabel(auth.username, { exact: true }).fill(username);
  await page.getByLabel(auth.password, { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: auth.signIn, exact: true }).click();
}

/** Add trip, filled in as Explore does. */
export async function fillTrip(page: Page, name: string) {
  await page.goto("/trips/new");
  const trip = {
    origins: MADEIRA.origins,
    destinations: MADEIRA.destinations,
    windowStart: MADEIRA.earliestDeparture,
    windowEnd: MADEIRA.latestReturn,
    minDays: MADEIRA.minStayDays,
    maxDays: MADEIRA.maxStayDays,
  };
  await page.evaluate(
    (usr) => history.replaceState({ usr, key: "x", idx: 0 }, ""),
    { cancelTo: "/trips", trip },
  );
  await page.reload();
  await page.getByLabel(en.tripForm.name, { exact: true }).fill(name);
}

interface Invite {
  id: number;
  token: string;
}

/** What the admin does elsewhere while the walk's page is open. */
class Admin {
  #api: APIRequestContext;
  /** What this walk made: other walks run beside it on the same account. */
  readonly invites = new Set<number>();
  readonly #names: string[] = [];

  constructor(api: APIRequestContext) {
    this.#api = api;
  }

  /** A username nobody has, for an account this walk makes. */
  newName(): string {
    const { parallelIndex } = base.info();
    const name = `walk${parallelIndex}-${Date.now().toString(36)}`;
    this.#names.push(name);
    return name;
  }

  async invite(): Promise<Invite> {
    const answer = await this.#api.post("/api/invites");
    expect(answer.ok(), "an invite made").toBe(true);
    const invite = (await answer.json()) as Invite;
    this.invites.add(invite.id);
    return invite;
  }

  async revoke(id: number) {
    await this.#api.delete(`/api/invites/${id}`);
  }

  /** Makes an account with an invite, signed in where `request` is. */
  async join(request: APIRequestContext, { token }: { token: string }) {
    const username = this.newName();
    const answer = await request.post("/api/auth/accept-invite", {
      data: { token, username, password: PASSWORD, locale: "en" },
    });
    expect(answer.ok(), "an account made").toBe(true);
    return username;
  }

  /** The page's own session becomes that of a new account. */
  async guest(page: Page) {
    return this.join(page.request, await this.invite());
  }

  async tidy() {
    for (const id of this.invites) await this.revoke(id);
    const users = (await (await this.#api.get("/api/users")).json()) as {
      id: number;
      username: string;
    }[];
    for (const { id, username } of users) {
      if (this.#names.includes(username))
        await this.#api.delete(`/api/users/${id}`);
    }
  }
}

export const test = base.extend<{ admin: Admin }>({
  admin: async ({ playwright, baseURL }, use) => {
    const api = await playwright.request.newContext({
      baseURL: baseURL!,
      storageState: ".auth/state.json",
    });
    const admin = new Admin(api);
    await use(admin);
    await admin.tidy();
    await api.dispose();
  },
});
