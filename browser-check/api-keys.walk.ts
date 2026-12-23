import type { Locator, Page } from "@playwright/test";
import { SIGNED_OUT, test } from "./guests.ts";
import { pressOnce, typeSlowly } from "./hands.ts";
import { en, expect } from "./watch.ts";

const { apiKeys } = en;

/** As many keys as an account may have (`MAX_KEYS` on the server). */
const MOST = 20;

test.use({
  storageState: SIGNED_OUT,
  // One key too many.
  expected: [/^409 POST \/api\/me\/api-keys$/],
});

/** Everything the page keeps or shows, where a secret must not stay. */
const leftovers = (page: Page) =>
  page.evaluate(() =>
    JSON.stringify([
      window.location.href,
      { ...localStorage },
      { ...sessionStorage },
      document.documentElement.outerHTML,
    ]),
  );

test("API keys made, copied, used, revoked and one too many", async ({
  page,
  admin,
  playwright,
  baseURL,
  browserName,
}) => {
  // Firefox lets a press on a button copy; Chromium without a window asks.
  if (browserName === "chromium")
    await page
      .context()
      .grantPermissions(["clipboard-read", "clipboard-write"]);
  await admin.guest(page);
  await page.goto("/settings");
  await page.getByText(apiKeys.none, { exact: true }).waitFor();

  const rows = page
    .getByRole("list", { name: apiKeys.title })
    .getByRole("listitem");
  const add = page.getByRole("button", { name: apiKeys.add, exact: true });
  const shown = page.getByLabel(apiKeys.key, { exact: true });
  const press = (name: string, within: Page | Locator = page) =>
    within.getByRole("button", { name, exact: true }).click();

  /** Makes a key by hand and reads it where it is shown. */
  const make = async (name: string) => {
    await page.getByLabel(apiKeys.name, { exact: true }).click();
    await typeSlowly(page, name);
    await pressOnce(add);
    await expect(shown).toBeFocused();
    await expect(shown).toHaveValue(/^fpt_[0-9a-f]{64}$/);
    await page.getByText(apiKeys.created, { exact: true }).waitFor();
    return shown.inputValue();
  };

  /** Presses Revoke with the focus on it, then confirms. */
  const revoke = async (name: string) => {
    const label = apiKeys.revokeLabel.replace("{name}", name);
    await page.getByRole("button", { name: label, exact: true }).focus();
    await page.keyboard.press("Enter");
    await press(apiKeys.revoke, page.getByRole("alertdialog"));
    await page.getByText(apiKeys.revoked, { exact: true }).waitFor();
    // Never on another key's Revoke.
    await expect(add).toBeFocused();
  };

  await add.click();
  await page.getByText(en.passkeys.problems.required).waitFor();
  await page.getByText(apiKeys.mayChange, { exact: true }).click();
  const first = await make("Claude");
  await expect(rows).toHaveCount(1);
  await press(apiKeys.copyKey);
  await page.getByText(apiKeys.copied, { exact: true }).waitFor();
  if (browserName === "chromium")
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(
      first,
    );
  await press(apiKeys.done);
  await expect(shown).toHaveCount(0);
  await expect(add).toBeFocused();
  expect(await leftovers(page)).not.toContain(first);

  const agent = await playwright.request.newContext({ baseURL: baseURL! });
  const status = async (key: string) => {
    const headers = { authorization: `Bearer ${key}` };
    return (await agent.get("/api/trips", { headers })).status();
  };
  expect(await status(first)).toBe(200);

  // Revoked while it is still shown: it goes from the screen too.
  const second = await make("Script");
  // The box is empty again after each key: this one only reads.
  await rows.getByText(apiKeys.read, { exact: true }).waitFor();
  await revoke("Script");
  await expect(shown).toHaveCount(0);
  await expect(rows).toHaveCount(1);
  expect(await status(second)).toBe(401);
  await agent.dispose();

  await page.reload();
  await rows.getByText("Claude", { exact: true }).waitFor();
  await expect(shown).toHaveCount(0);
  expect(await leftovers(page)).not.toContain(first);

  await press(apiKeys.copyCommand);
  await page.getByText(apiKeys.copied, { exact: true }).waitFor();

  await press(apiKeys.revokeLabel.replace("{name}", "Claude"));
  await press(en.passkeys.cancel, page.getByRole("alertdialog"));
  await revoke("Claude");
  await page.getByText(apiKeys.none, { exact: true }).waitFor();

  for (let made = 0; made < MOST; made++) {
    const data = { name: `Key ${made}`, kind: "read" };
    const answer = await page.request.post("/api/me/api-keys", { data });
    expect(answer.ok(), "a key made elsewhere").toBe(true);
  }
  await page.getByLabel(apiKeys.name, { exact: true }).click();
  await typeSlowly(page, "One more");
  await page.keyboard.press("Enter");
  await page.getByText(apiKeys.tooMany, { exact: true }).waitFor();
});
