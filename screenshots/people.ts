// What the people, invite and passkey shots need: a second person, who
// joined by invite and has a passkey, and an invite left pending.
import type { BrowserContext, Page } from "playwright";
import type { Language } from "../web/src/app/i18n/language.ts";
import en from "../web/src/app/i18n/messages/en.json" with { type: "json" };
import { CATALOGS } from "./trip.ts";

// Lives only in the throwaway database of one CI run.
const GUEST = { username: "guest", password: "screenshots-guest-password" }; // betterleaks:allow

/** The invites of the shots: their tokens, and the id of the pending one. */
export const invites = { pending: "", used: "", pendingId: 0 };

async function createInvite(page: Page) {
  const response = await page.request.post("/api/invites");
  if (!response.ok()) throw new Error(`invite: ${response.status()}`);
  return (await response.json()) as { id: number; token: string };
}

/** The admin's part: one invite for the guest, one left pending for the shots. */
export async function inviteGuest(page: Page) {
  invites.used = (await createInvite(page)).token;
  const pending = await createInvite(page);
  invites.pending = pending.token;
  invites.pendingId = pending.id;
}

/** A browser that answers passkey prompts itself, as a person with a laptop would. */
async function addAuthenticator(context: BrowserContext, page: Page) {
  const cdp = await context.newCDPSession(page);
  await cdp.send("WebAuthn.enable");
  await cdp.send("WebAuthn.addVirtualAuthenticator", {
    options: {
      protocol: "ctap2",
      transport: "internal",
      hasResidentKey: true,
      hasUserVerification: true,
      isUserVerified: true,
      automaticPresenceSimulation: true,
    },
  });
}

/**
 * The guest's part, in a browser with a passkey authenticator: joins with the
 * invite, adds a passkey in Settings and signs in with it once, so the
 * picture shows when it was last used.
 */
export async function guestJoins(page: Page, context: BrowserContext) {
  await addAuthenticator(context, page);
  const joined = await page.request.post("/api/auth/accept-invite", {
    data: { token: invites.used, ...GUEST, locale: "en" },
  });
  if (!joined.ok()) throw new Error(`accept-invite: ${joined.status()}`);
  const { auth, passkeys } = en;
  await page.goto("/settings");
  await page.getByLabel(passkeys.name, { exact: true }).fill("Laptop");
  await page.getByRole("button", { name: passkeys.add, exact: true }).click();
  await page.getByRole("list", { name: passkeys.list }).waitFor();
  await page.getByRole("button", { name: auth.signOut, exact: true }).click();
  // The sign-in page suggests the passkey, and the authenticator accepts.
  await page.waitForURL("**/trips");
}

/**
 * Keeps only the pending invite of the shots: the people shots create one
 * in every variant.
 */
async function keepPendingInvite(page: Page) {
  const listed = (await (await page.request.get("/api/invites")).json()) as {
    id: number;
  }[];
  for (const { id } of listed) {
    if (id !== invites.pendingId)
      await page.request.delete(`/api/invites/${id}`);
  }
  await page.reload();
}

/** The people screen with the guest, the admin and one pending invite. */
export async function showPeople(page: Page, language: Language) {
  await keepPendingInvite(page);
  await page
    .getByRole("list", { name: CATALOGS[language].people.pending })
    .waitFor();
}

/** A new invite's link, shown once with its copy button. */
export async function createShownInvite(page: Page, language: Language) {
  const people = CATALOGS[language].people;
  await showPeople(page, language);
  await page
    .getByRole("button", { name: people.createInvite, exact: true })
    .click();
  await page.getByLabel(people.link, { exact: true }).waitFor();
}

/** An invite already used: the page says it does not work. */
export async function submitUsedInvite(page: Page, language: Language) {
  const auth = CATALOGS[language].auth;
  await page.getByLabel(auth.username, { exact: true }).fill("latecomer");
  await page.getByLabel(auth.password, { exact: true }).fill(GUEST.password);
  await page
    .getByLabel(auth.repeatPassword, { exact: true })
    .fill(GUEST.password);
  await page
    .getByRole("button", { name: auth.createAccount, exact: true })
    .click();
  await page.getByRole("heading", { name: auth.inviteNotWorking }).waitFor();
}

/**
 * Settings as a server without a public HTTPS address shows it: the
 * server's answer is changed in the browser, since this run's server has
 * passkeys on.
 */
export async function passkeysOff(page: Page) {
  await page.route("**/api/auth/status", async (route) => {
    const response = await route.fetch();
    const status = (await response.json()) as object;
    await route.fulfill({ response, json: { ...status, passkeys: false } });
  });
  await page.reload();
  await page.getByRole("heading", { level: 1 }).waitFor();
}

/** Two API keys in the list, the same in every variant. */
export async function showApiKeys(page: Page, language: Language) {
  const path = "/api/me/api-keys";
  const listed = (await (await page.request.get(path)).json()) as {
    id: number;
  }[];
  for (const { id } of listed) await page.request.delete(`${path}/${id}`);
  for (const data of [
    { name: "Claude", kind: "change" },
    { name: "Home dashboard", kind: "read" },
  ])
    await page.request.post(path, { data });
  await page.reload();
  await page
    .getByRole("list", { name: CATALOGS[language].apiKeys.title })
    .waitFor();
}

/** A third key made on the screen, shown this once. */
export async function createShownApiKey(page: Page, language: Language) {
  const apiKeys = CATALOGS[language].apiKeys;
  await showApiKeys(page, language);
  await page.getByLabel(apiKeys.name, { exact: true }).fill("Laptop");
  await page.getByRole("button", { name: apiKeys.add, exact: true }).click();
  await page.getByLabel(apiKeys.key, { exact: true }).waitFor();
}
