import type { Locator, Page } from "@playwright/test";
import { signIn, SIGNED_OUT, test } from "./guests.ts";
import { arrive, comeBack, navigate, pressOnce, typeSlowly } from "./hands.ts";
import { answer, lateRead } from "./saves.ts";
import { en, expect } from "./watch.ts";

const { apiKeys } = en;

/** As many keys as an account may have (`MAX_KEYS` on the server). */
const MOST = 20;

test.use({
  storageState: SIGNED_OUT,
  // One key too many, a key revoked twice, a session that ends, and an
  // answer that gets lost.
  expected: [
    /^(4(01|09) POST \/api\/me\/api-keys|404 DELETE \/api\/me\/api-keys\/\d+|401 GET .+|no answer POST \/api\/me\/api-keys: .+)$/,
  ],
});

interface QueryClient {
  getMutationCache(): { getAll(): { state: unknown }[] };
  getQueryCache(): { getAll(): { state: unknown }[] };
}

interface Fiber {
  child: Fiber | null;
  sibling: Fiber | null;
  memoizedProps: { client?: QueryClient } | null;
}

/**
 * Everything the page keeps or shows, where a secret must not stay. The
 * app's own caches are found through React's tree, as nothing else has them.
 */
const leftovers = (page: Page) =>
  page.evaluate(() => {
    const root = document.getElementById("root") as unknown as Record<
      string,
      Fiber
    >;
    const find = (fiber: Fiber | null): QueryClient | undefined =>
      fiber
        ? (fiber.memoizedProps?.client ??
          find(fiber.child) ??
          find(fiber.sibling))
        : undefined;
    const container = Object.keys(root).find((key) =>
      key.startsWith("__reactContainer$"),
    )!;
    const client = find(root[container]!)!;
    return JSON.stringify([
      window.location.href,
      { ...localStorage },
      { ...sessionStorage },
      document.documentElement.outerHTML,
      [...document.querySelectorAll("input")].map(({ value }) => value),
      [client.getMutationCache(), client.getQueryCache()].map((cache) =>
        cache.getAll().map(({ state }) => state),
      ),
    ]);
  });

/** Revokes a key from the list. */
async function revokeByHand(page: Page, name: string) {
  const label = apiKeys.revokeLabel.replace("{name}", name);
  await page.getByRole("button", { name: label, exact: true }).click();
  await page
    .getByRole("alertdialog")
    .getByRole("button", { name: apiKeys.revoke, exact: true })
    .click();
  await page.getByText(apiKeys.revoked, { exact: true }).waitFor();
}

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

  /** Makes a key by hand and reads it where it is shown, selected to copy. */
  const make = async (name: string, send = () => pressOnce(add)) => {
    await page.getByLabel(apiKeys.name, { exact: true }).click();
    await typeSlowly(page, name);
    await send();
    await expect(shown).toBeFocused();
    await expect(shown).toHaveValue(/^fpt_[0-9a-f]{64}$/);
    expect(
      await shown.evaluate((field: HTMLInputElement) =>
        field.value.slice(field.selectionStart!, field.selectionEnd!),
      ),
    ).toBe(await shown.inputValue());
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

  /** Revokes every key as another tab would. */
  const revokeElsewhere = async () => {
    const path = "/api/me/api-keys";
    const keys = (await (await page.request.get(path)).json()) as {
      id: number;
    }[];
    for (const { id } of keys) await page.request.delete(`${path}/${id}`);
  };

  await add.click();
  await page.getByText(en.passkeys.problems.required).waitFor();
  await page.getByText(apiKeys.mayChange, { exact: true }).click();
  // Sent twice at once, as by two presses of Enter on a frozen page, and
  // again while the answer takes its time: one key.
  let sent = 0;
  await page.route("**/api/me/api-keys", async (route) => {
    if (route.request().method() === "POST") {
      sent++;
      await new Promise((resolve) => setTimeout(resolve, 500));
    }
    await route.continue();
  });
  const first = await make("Claude", async () => {
    await page
      .getByLabel(apiKeys.name, { exact: true })
      .evaluate((field: HTMLInputElement) => {
        field.form!.requestSubmit();
        field.form!.requestSubmit();
      });
    await page.waitForTimeout(100);
    await page.keyboard.press("Enter");
  });
  expect(sent).toBe(1);
  await page.unroute("**/api/me/api-keys");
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
  // 401, or 429 after too many wrong keys: every walk's count as one.
  expect(await status(second)).not.toBe(200);
  await agent.dispose();

  await page.reload();
  await rows.getByText("Claude", { exact: true }).waitFor();
  await expect(shown).toHaveCount(0);
  expect(await leftovers(page)).not.toContain(first);

  await press(apiKeys.copyCommand);
  await page.getByText(apiKeys.copied, { exact: true }).waitFor();
  if (browserName === "chromium")
    expect(await page.evaluate(() => navigator.clipboard.readText())).toContain(
      ` ${baseURL}/api/mcp --header "Authorization: Bearer fpt_your-key"`,
    );

  await press(apiKeys.revokeLabel.replace("{name}", "Claude"));
  await press(en.passkeys.cancel, page.getByRole("alertdialog"));
  await revoke("Claude");
  await page.getByText(apiKeys.none, { exact: true }).waitFor();

  // Revoked elsewhere a moment before: the same as revoked here.
  const last = await make("Last");
  await expect(page.getByText(apiKeys.revoked, { exact: true })).toHaveCount(0);
  await revokeElsewhere();
  await revoke("Last");
  await expect(shown).toHaveCount(0);
  expect(await leftovers(page)).not.toContain(last);

  const kept = await make("Kept");
  for (let made = 1; made < MOST; made++) {
    const data = { name: `Key ${made}`, kind: "read" };
    const answer = await page.request.post("/api/me/api-keys", { data });
    expect(answer.ok(), "a key made elsewhere").toBe(true);
  }
  await page.getByLabel(apiKeys.name, { exact: true }).click();
  await typeSlowly(page, "One more");
  await page.keyboard.press("Enter");
  await page.getByText(apiKeys.tooMany, { exact: true }).waitFor();
  // The last key's words are gone: they would speak of this one.
  await expect(page.getByText(apiKeys.created, { exact: true })).toHaveCount(0);
  // The refused one takes nothing away; a key revoked elsewhere goes.
  await expect(shown).toHaveValue(kept);
  await revokeElsewhere();
  await comeBack(page);
  await expect(shown).toHaveCount(0);
});

test("a key made before the list has come stays on screen", async ({
  page,
  admin,
}) => {
  const address = "/api/me/api-keys";
  await admin.guest(page);
  const list = await lateRead(page, address);
  await page.goto("/settings");
  await list.asked;
  await page.getByLabel(apiKeys.name, { exact: true }).click();
  await typeSlowly(page, "Early");
  await page.keyboard.press("Enter");
  const shown = page.getByLabel(apiKeys.key, { exact: true });
  await expect(shown).toBeFocused();

  // The first answer, from before the key, must not hide it.
  await answer(page, list, address);
  await expect(shown).toHaveValue(/^fpt_/);
  await page
    .getByRole("list", { name: apiKeys.title })
    .getByText("Early", { exact: true })
    .waitFor();
});

test("a key whose answer gets lost before the list has come", async ({
  page,
  admin,
}) => {
  const address = "/api/me/api-keys";
  await admin.guest(page);
  const list = await lateRead(page, address);
  await page.route(`**${address}`, async (route) => {
    if (route.request().method() !== "POST") return route.fallback();
    await route.fetch();
    await route.abort();
  });
  await page.goto("/settings");
  await list.asked;
  await page.getByLabel(apiKeys.name, { exact: true }).click();
  await typeSlowly(page, "Lost");
  await page.keyboard.press("Enter");
  await page.getByText(apiKeys.unanswered).waitFor();

  // The key exists: listed, to revoke, and said to be beyond showing.
  await answer(page, list, address);
  await page
    .getByRole("list", { name: apiKeys.title })
    .getByText("Lost", { exact: true })
    .waitFor();
  await revokeByHand(page, "Lost");
  await expect(page.getByText(apiKeys.unanswered)).toHaveCount(0);
});

test("a session that ends while a key is made", async ({ page, admin }) => {
  const username = await admin.guest(page);
  const address = "/api/me/api-keys";
  const { auth } = en;
  const name = page.getByLabel(apiKeys.name, { exact: true });
  const shown = page.getByLabel(apiKeys.key, { exact: true });
  const made = page
    .getByRole("list", { name: apiKeys.title })
    .getByText("Late", { exact: true });
  let arrived = (_key: string) => {};
  const saved = new Promise<string>((resolve) => (arrived = resolve));
  let release = () => {};
  const late = new Promise<void>((resolve) => (release = resolve));
  await page.route(`**${address}`, async (route) => {
    if (route.request().method() !== "POST") return route.fallback();
    const response = await route.fetch();
    arrived(((await response.json()) as { key: string }).key);
    await late;
    await route.fulfill({ response });
  });
  await page.goto("/settings");
  await page.getByText(apiKeys.none, { exact: true }).waitFor();
  await name.fill("Late");
  await page.keyboard.press("Enter");
  const first = await saved;
  await page.context().clearCookies();
  await comeBack(page);
  await page.getByText(auth.sessionEnded).waitFor();
  await answer(page, { release }, address);
  // Nobody is signed in: the page behind sign-in must not have it.
  expect(await leftovers(page)).not.toContain(first);

  // The same person is told, can revoke it, and make another.
  await signIn(page, username);
  await made.waitFor();
  const forgotten = page.getByText(apiKeys.forgotten, { exact: true });
  await forgotten.waitFor();
  await revokeByHand(page, "Late");
  await expect(forgotten).toHaveCount(0);
  await name.fill("Next");
  await page.keyboard.press("Enter");
  await expect(shown).toHaveValue(/^fpt_/);
});

test("a session that ends while a key is shown", async ({ page, admin }) => {
  const other = await admin.guest(page);
  await admin.guest(page);
  const address = "/api/me/api-keys";
  const { auth } = en;
  const name = page.getByLabel(apiKeys.name, { exact: true });
  const shown = page.getByLabel(apiKeys.key, { exact: true });
  await page.goto("/settings");
  await page.getByText(apiKeys.none, { exact: true }).waitFor();
  await name.fill("Shown");
  await page.keyboard.press("Enter");
  await expect(shown).toHaveValue(/^fpt_/);
  const secret = await shown.inputValue();
  expect(await leftovers(page)).toContain(secret);

  // A key refused because the session is gone: nothing is asked after that.
  await page.waitForLoadState("networkidle");
  await page.context().clearCookies();
  const asked: string[] = [];
  page.on("request", (request) => {
    asked.push(`${request.method()} ${new URL(request.url()).pathname}`);
  });
  await name.fill("Refused");
  await page.keyboard.press("Enter");
  await page.getByText(auth.sessionEnded).waitFor();
  await page.waitForTimeout(500);
  expect(asked.filter((line) => line.includes("/api/me"))).toEqual([
    `POST ${address}`,
  ]);
  // Nobody is signed in: the page behind sign-in has forgotten the key.
  expect(await leftovers(page)).not.toContain(secret);

  // Someone else gets a new page, with nothing of it.
  await signIn(page, other);
  await arrive(page, "/trips", en.trips.title);
  expect(await leftovers(page)).not.toContain(secret);
  await navigate(page, en, "settings");
  await page.getByText(apiKeys.none, { exact: true }).waitFor();
  expect(await leftovers(page)).not.toContain(secret);
});
