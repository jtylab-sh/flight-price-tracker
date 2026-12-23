import type { Page } from "@playwright/test";
import { PASSWORD, SIGNED_OUT, test } from "./guests.ts";
import { arrive, comeBack, pressOnce, typeSlowly } from "./hands.ts";
import { en, expect } from "./watch.ts";

const { auth, passkeys } = en;

test.use({ storageState: SIGNED_OUT });

/**
 * A device with a passkey store, in Chromium only: Playwright has none for
 * Firefox, where the walk goes as far as the browser's own prompt.
 */
async function addDevice(page: Page) {
  const devtools = await page.context().newCDPSession(page);
  await devtools.send("WebAuthn.enable");
  const { authenticatorId } = await devtools.send(
    "WebAuthn.addVirtualAuthenticator",
    {
      options: {
        protocol: "ctap2",
        transport: "internal",
        hasResidentKey: true,
        hasUserVerification: true,
        isUserVerified: true,
        automaticPresenceSimulation: true,
      },
    },
  );
  /** Whether the person answers what the browser asks from now on. */
  return (enabled: boolean) =>
    devtools.send("WebAuthn.setAutomaticPresenceSimulation", {
      authenticatorId,
      enabled,
    });
}

/**
 * Signs out from Settings with a slow network, and visits another tab
 * before the sign-in page has come: Settings, still on screen, must not ask
 * the server for anything more.
 */
async function signOutSlowly(page: Page) {
  let arrived = () => {};
  const code = new Promise<void>((resolve) => (arrived = resolve));
  const asked = page.waitForRequest(/\/assets\/SignInPage.*\.js$/);
  await page.route(/\/assets\/SignInPage.*\.js$/, async (route) => {
    await code;
    await route.continue();
  });
  await signOut(page);
  await asked;
  await comeBack(page);
  arrived();
  await arrive(page, "/sign-in", auth.signInTitle);
}

const signOut = (page: Page) =>
  page.getByRole("button", { name: auth.signOut, exact: true }).click();

const signInButton = (page: Page) =>
  page.getByRole("button", { name: auth.passkeySignIn, exact: true });

/** Renames the only passkey, after an empty name was refused. */
async function rename(page: Page, from: string, to: string) {
  const name = passkeys.renameLabel.replace("{name}", from);
  await page.getByRole("button", { name, exact: true }).click();
  const row = page.getByRole("list", { name: passkeys.list });
  const field = row.getByLabel(passkeys.name, { exact: true });
  await expect(field).toBeFocused();
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.press("Delete");
  const save = row.getByRole("button", { name: passkeys.save });
  await save.click();
  await row.getByText(passkeys.problems.required).waitFor();
  await typeSlowly(page, to);
  await expect(field).toHaveValue(to);
  await pressOnce(save);
  await page.getByText(passkeys.renamed, { exact: true }).waitFor();
  const renamed = passkeys.renameLabel.replace("{name}", to);
  await expect(
    page.getByRole("button", { name: renamed, exact: true }),
  ).toBeFocused();
}

async function remove(page: Page, name: string) {
  const label = passkeys.removeLabel.replace("{name}", name);
  await page.getByRole("button", { name: label, exact: true }).click();
  const dialog = page.getByRole("alertdialog");
  await dialog.getByRole("button", { name: passkeys.remove }).click();
  await page.getByText(passkeys.none, { exact: true }).waitFor();
  await expect(
    page.getByRole("heading", { name: passkeys.title }),
  ).toBeFocused();
}

test("a passkey added, renamed, used to sign in and removed", async ({
  page,
  admin,
  browserName,
}) => {
  const hasDevice = browserName === "chromium";
  const answer = hasDevice ? await addDevice(page) : undefined;
  await admin.guest(page);
  await page.goto("/settings");
  const add = page.getByRole("button", { name: passkeys.add, exact: true });
  await add.click();
  await page.getByText(passkeys.problems.required).waitFor();
  const name = page.getByLabel(passkeys.name, { exact: true });
  await name.click();
  await typeSlowly(page, "Laptop");
  await expect(name).toHaveValue("Laptop");
  await pressOnce(add);
  if (!answer) {
    await page.getByText(passkeys.waiting, { exact: true }).waitFor();
    await signOutSlowly(page);
    await signInButton(page).click();
    await page.getByText(passkeys.waiting, { exact: true }).waitFor();
    return;
  }
  await page.getByText(passkeys.added, { exact: true }).waitFor();
  await rename(page, "Laptop", "Work laptop");

  // Nobody picks the suggestion in the username field; the button is
  // pressed instead.
  await answer(false);
  await signOutSlowly(page);
  await signInButton(page).waitFor();
  await answer(true);
  await signInButton(page).click();
  await arrive(page, "/trips", en.trips.title);

  // The suggestion alone, which the device answers by itself.
  await page.goto("/settings");
  await signOut(page);
  await arrive(page, "/trips", en.trips.title);
  await page.goto("/settings");
  await remove(page, "Work laptop");
});

interface Offers {
  made: number;
  open: Set<number>;
  most: number;
  /** The person closes the browser's prompt. */
  close: () => void;
}

/**
 * The browser's part of the suggestions in the username field, in both
 * browsers: it offers until the page takes the offer back or `close`.
 */
function offerPasskeys() {
  const offers: Offers = {
    made: 0,
    open: new Set(),
    most: 0,
    close: () => {},
  };
  Object.assign(window, { offers });
  PublicKeyCredential.isConditionalMediationAvailable = () =>
    Promise.resolve(true);
  navigator.credentials.get = (options) =>
    new Promise((_, reject) => {
      const offer = ++offers.made;
      offers.open.add(offer);
      offers.most = Math.max(offers.most, offers.open.size);
      const end = (name: string) => () => {
        offers.open.delete(offer);
        reject(new DOMException("", name));
      };
      offers.close = end("NotAllowedError");
      options?.signal?.addEventListener("abort", end("AbortError"));
    });
}

test("passkeys suggested for as long as the sign-in page is open", async ({
  page,
  admin,
}) => {
  const username = await admin.guest(page);
  await page.context().clearCookies();
  await page.addInitScript(offerPasskeys);
  await page.clock.install();
  const offers = () =>
    page.evaluate(() => {
      const { made, open, most } = (window as unknown as { offers: Offers })
        .offers;
      return { made, open: open.size, most };
    });
  await page.goto("/sign-in");
  await expect.poll(offers).toEqual({ made: 1, open: 1, most: 1 });
  // The server forgets a started sign-in after five minutes.
  for (const made of [2, 3]) {
    await page.clock.runFor("05:00");
    await expect.poll(offers).toEqual({ made, open: 1, most: 1 });
  }
  await page.clock.runFor("00:05");
  await page.evaluate(() => {
    (window as unknown as { offers: Offers }).offers.close();
  });
  await expect.poll(offers).toEqual({ made: 4, open: 1, most: 1 });

  await page.getByLabel(auth.username, { exact: true }).click();
  await typeSlowly(page, username);
  await page.getByLabel(auth.password, { exact: true }).click();
  await typeSlowly(page, PASSWORD);
  await page.keyboard.press("Enter");
  await arrive(page, "/trips", en.trips.title);
  await page.clock.runFor("10:00");
  expect(await offers()).toEqual({ made: 4, open: 0, most: 1 });
});
