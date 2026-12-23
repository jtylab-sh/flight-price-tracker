import type { Page } from "@playwright/test";
import { PASSWORD, SIGNED_OUT, test } from "./guests.ts";
import { arrive, pressOnce, typeSlowly } from "./hands.ts";
import { en, expect } from "./watch.ts";

const { auth } = en;

test.use({
  storageState: SIGNED_OUT,
  // The refused invite.
  expected: [/^401 POST \/api\/auth\/accept-invite$/],
});

/**
 * Opens a link in the tab as it is: on the invite page only the part after #
 * changes. That part is the secret, and leaves the address at once.
 */
async function openLink(page: Page, token: string) {
  await page.evaluate((link) => {
    window.location.href = link;
  }, `/invite#${token}`);
  await page.waitForFunction(
    () => window.location.pathname === "/invite" && !window.location.hash,
  );
}

async function fill(page: Page, label: string, text: string) {
  const field = page.getByLabel(label, { exact: true });
  await field.click();
  await typeSlowly(page, text);
  await expect(field).toHaveValue(text);
}

async function fillForm(page: Page, username: string) {
  await fill(page, auth.username, username);
  await fill(page, auth.password, PASSWORD);
  await fill(page, auth.repeatPassword, PASSWORD);
}

const create = (page: Page) =>
  pressOnce(page.getByRole("button", { name: auth.createAccount }));

test("an invite refused, others opened after it in the same tab, one used", async ({
  page,
  admin,
}) => {
  const [first, second] = [await admin.invite(), await admin.invite()];
  await page.goto(`/invite#${"0".repeat(64)}`);
  await arrive(page, "/invite", auth.inviteTitle);
  await expect(page).toHaveURL(/\/invite$/);
  await fillForm(page, "nobody");
  // An error, then its fix: the first press after it counts.
  await page.keyboard.press("s");
  await create(page);
  await page.getByText(auth.problems.passwordsDiffer).waitFor();
  await page.keyboard.press("Backspace");
  await create(page);
  await arrive(page, "/invite", auth.inviteNotWorking);

  // A new link takes the refusal's place, and the next one the form's.
  await openLink(page, first.token);
  await arrive(page, "/invite", auth.inviteTitle);
  await fill(page, auth.username, "unsent");
  await openLink(page, second.token);
  await expect(page.getByLabel(auth.username, { exact: true })).toHaveValue("");

  // The link's secret is only in memory: a reload loses it.
  await page.reload();
  await arrive(page, "/invite", auth.inviteReopen);
  await openLink(page, second.token);
  await arrive(page, "/invite", auth.inviteTitle);
  await fillForm(page, admin.newName());
  const sent = page.waitForRequest("**/api/auth/accept-invite");
  await create(page);
  expect((await sent).postDataJSON()).toMatchObject({ token: second.token });
  await arrive(page, "/trips", en.trips.title);
});

test("an invite opened by someone signed in", async ({ page, admin }) => {
  const username = await admin.guest(page);
  const { token } = await admin.invite();
  const signedIn = auth.signedInAs.replace("{username}", username);
  await page.goto(`/invite#${token}`);
  await arrive(page, "/invite", signedIn);
  await page.getByRole("link", { name: en.errors.backToTrips }).click();
  await arrive(page, "/trips", en.trips.title);

  await page.goto(`/invite#${token}`);
  await arrive(page, "/invite", signedIn);
  await page.getByRole("button", { name: auth.signOut }).click();
  await arrive(page, "/invite", auth.inviteTitle);
  await fillForm(page, admin.newName());
  await create(page);
  await arrive(page, "/trips", en.trips.title);
});
