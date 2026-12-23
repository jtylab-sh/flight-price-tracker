// The check that a second person joins by invite, adds a passkey, signs in
// with it, sees only their own trips and none of the admin's screens (the
// roadmap's "done when" of v0.6), and what the people and passkey shots need.
import type { BrowserContext, Page } from "playwright";
import type { Language } from "../web/src/app/i18n/language.ts";
import en from "../web/src/app/i18n/messages/en.json" with { type: "json" };
import { CATALOGS } from "./trip.ts";

// Lives only in the throwaway database of one CI run.
const GUEST = { username: "guest", password: "screenshots-guest-password" }; // betterleaks:allow
const PASSKEY_NAME = "Laptop";

/** What the shots after the check use: the invites' tokens. */
export const invites = { pending: "", used: "", pendingId: 0 };

function fail(what: string): never {
  throw new Error(what);
}

/** Makes an invite on the people screen and reads its link, as the admin would copy it. */
async function createInvite(page: Page) {
  const people = en.people;
  await page.goto("/settings/people");
  await page
    .getByRole("button", { name: people.createInvite, exact: true })
    .click();
  const field = page.getByLabel(people.link, { exact: true });
  await field.waitFor();
  const link = new URL(await field.inputValue());
  const token = link.hash.slice(1);
  if (link.pathname !== "/invite" || !/^[0-9a-f]{64}$/.test(token))
    fail(`the invite link is ${link.pathname}#<${token.length} characters>`);
  return token;
}

/** The admin's part: one invite for the guest, one left pending for the shots. */
export async function inviteGuest(page: Page) {
  invites.used = await createInvite(page);
  invites.pending = await createInvite(page);
  const pending = (await (await page.request.get("/api/invites")).json()) as {
    id: number;
  }[];
  invites.pendingId = pending.at(-1)?.id ?? fail("no pending invite listed");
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

/** Fails unless the signed-in account is the guest and has no trip of the admin's. */
async function expectOwnTripsOnly(page: Page) {
  const status = (await (
    await page.request.get("/api/auth/status")
  ).json()) as {
    user: { username: string; isAdmin: boolean } | null;
  };
  if (status.user?.username !== GUEST.username || status.user.isAdmin)
    fail(`signed in as ${JSON.stringify(status.user)}, expected the guest`);
  const trips = (await (await page.request.get("/api/trips")).json()) as [];
  if (trips.length !== 0) fail(`the guest sees ${trips.length} trips`);
  const admins = await page.request.get("/api/trips/1");
  if (admins.status() !== 404)
    fail(`the admin's trip 1 answers ${admins.status()} to the guest`);
  await page.goto("/trips");
  await page
    .getByRole("heading", { name: en.trips.emptyTitle, exact: true })
    .waitFor();
}

/** Fails unless the people screen sends the guest to Settings, without the admin's parts. */
async function expectNoAdminScreens(page: Page) {
  await page.goto("/settings/people");
  await page.waitForURL("**/settings");
  // The parts load on their own: the API keys are the last one a guest has.
  await page.getByLabel(en.apiKeys.name, { exact: true }).waitFor();
  for (const name of [en.people.title, en.sources.title]) {
    if ((await page.getByRole("heading", { name, exact: true }).count()) > 0)
      fail(`the guest's Settings shows "${name}"`);
  }
}

/**
 * The guest's part, in a browser with a passkey authenticator: accepts the
 * invite, adds a passkey in Settings, signs out, signs in with the passkey
 * and sees none of the admin's trips or screens. Every step fails the run when it
 * breaks. Returns nothing; the context's state is the guest's session.
 */
export async function guestJoins(page: Page, context: BrowserContext) {
  const auth = en.auth;
  await addAuthenticator(context, page);
  // The sign-in below is the button's: without the username field's
  // suggestion, which only a person picking it would finish.
  await context.addInitScript(() => {
    PublicKeyCredential.isConditionalMediationAvailable = () =>
      Promise.resolve(false);
  });
  await page.goto(`/invite#${invites.used}`);
  await page.getByRole("heading", { name: auth.inviteTitle }).waitFor();
  const shown = await page.evaluate(() => window.location.href);
  if (shown.includes(invites.used) || shown.includes("#"))
    fail("the invite token is still in the address");
  await page.getByLabel(auth.username, { exact: true }).fill(GUEST.username);
  await page.getByLabel(auth.password, { exact: true }).fill(GUEST.password);
  await page
    .getByLabel(auth.repeatPassword, { exact: true })
    .fill(GUEST.password);
  await page
    .getByRole("button", { name: auth.createAccount, exact: true })
    .click();
  await page.waitForURL("**/trips");
  await expectOwnTripsOnly(page);

  const passkeys = en.passkeys;
  await page.goto("/settings");
  await page
    .getByLabel(passkeys.name, { exact: true })
    .fill(` ${PASSKEY_NAME} `);
  await page.getByRole("button", { name: passkeys.add, exact: true }).click();
  await page
    .getByRole("list", { name: passkeys.list })
    .getByText(PASSKEY_NAME, { exact: true })
    .waitFor();

  await page.getByRole("button", { name: auth.signOut, exact: true }).click();
  await page.waitForURL("**/sign-in");
  await page
    .getByRole("button", { name: auth.passkeySignIn, exact: true })
    .click();
  await page.waitForURL("**/trips");
  const [saved] = (await (
    await page.request.get("/api/me/passkeys")
  ).json()) as {
    name: string;
    lastUsedAt: string | null;
  }[];
  if (saved?.name !== PASSKEY_NAME || !saved.lastUsedAt)
    fail(`the guest's passkey is ${JSON.stringify(saved)}`);
  await expectOwnTripsOnly(page);
  await expectNoAdminScreens(page);
  console.log("guest joined by invite and signed in with a passkey");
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
