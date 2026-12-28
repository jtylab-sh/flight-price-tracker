import type { Locator, Page } from "@playwright/test";
import { signIn, SIGNED_OUT, test } from "./guests.ts";
import { arrive, comeBack, navigate, pressOnce, typeSlowly } from "./hands.ts";
import { dropMessages, isCovered, tell } from "./kept.ts";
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
    /^(4(01|09) POST \/api\/me\/api-keys|404 DELETE \/api\/me\/api-keys\/\d+|(401|no answer) GET .+|no answer POST \/api\/me\/api-keys: .+)$/,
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
      { stateNode: { current: Fiber } }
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
    // `current`: the fiber kept here is the first one, empty until the page
    // draws a second time.
    const client = find(root[container]!.stateNode.current)!;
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

/**
 * Whether a script on the page could read `text`: from what React keeps on
 * the page's elements, by reading properties, as in the browser's console.
 */
const inReach = (page: Page, text: string) =>
  page.evaluate((wanted) => {
    const queue: unknown[] = [...document.querySelectorAll("*")].flatMap(
      (element) =>
        Object.entries(element)
          .filter(([key]) => key.startsWith("__react"))
          .map(([, value]) => value as unknown),
    );
    if (queue.length === 0) throw new Error("nothing of React's on the page");
    const seen = new Set<unknown>();
    for (const value of queue) {
      if (typeof value === "string" && value.includes(wanted)) return true;
      const isPlain =
        (typeof value === "object" && value !== null) ||
        typeof value === "function";
      if (!isPlain || value === window || seen.has(value)) continue;
      seen.add(value);
      if (value instanceof Map) queue.push(...value.keys(), ...value.values());
      if (value instanceof Set) queue.push(...value);
      for (const property of Object.values(
        Object.getOwnPropertyDescriptors(value),
      ))
        queue.push(property.value);
    }
    return false;
  }, text);

/** Whether `text` is anywhere in the page's memory; Chromium only. */
async function inMemory(page: Page, text: string) {
  const devtools = await page.context().newCDPSession(page);
  let snapshot = "";
  devtools.on("HeapProfiler.addHeapSnapshotChunk", ({ chunk }) => {
    snapshot += chunk;
  });
  await devtools.send("HeapProfiler.collectGarbage");
  await devtools.send("HeapProfiler.takeHeapSnapshot");
  await devtools.detach();
  return snapshot.includes(text);
}

/** Nobody is signed in: the page behind sign-in must have nothing of a key. */
async function expectForgotten(page: Page, key: string, browser: string) {
  // First, as the search below brings the key to the page.
  if (browser === "chromium") expect(await inMemory(page, key)).toBe(false);
  expect(await leftovers(page)).not.toContain(key);
  expect(await inReach(page, key)).toBe(false);
}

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

/** The server makes the key, and the page never hears of it. */
const loseAnswer = (page: Page, address: string) =>
  page.route(`**${address}`, async (route) => {
    if (route.request().method() !== "POST") return route.fallback();
    await route.fetch();
    await route.abort();
  });

test("a key whose answer gets lost before the list has come", async ({
  page,
  admin,
}) => {
  const address = "/api/me/api-keys";
  await admin.guest(page);
  const list = await lateRead(page, address);
  await loseAnswer(page, address);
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

test("a key whose answer gets lost while the list is late", async ({
  page,
  admin,
}) => {
  const address = "/api/me/api-keys";
  await admin.guest(page);
  const data = { name: "Other", kind: "read" };
  await page.request.post(address, { data });
  await page.goto("/settings");
  const rows = page.getByRole("list", { name: apiKeys.title });
  await rows.getByText("Other", { exact: true }).waitFor();
  const list = await lateRead(page, address);
  await loseAnswer(page, address);
  await page.getByLabel(apiKeys.name, { exact: true }).fill("Lost");
  await page.keyboard.press("Enter");
  const warning = page.getByText(apiKeys.unanswered);
  await warning.waitFor();

  // Nothing on the page tells of the lost key yet but these words.
  await revokeByHand(page, "Other");
  await expect(warning).toBeVisible();
  await answer(page, list, address);
  await rows.getByText("Lost", { exact: true }).waitFor();
  await expect(warning).toBeVisible();
  await revokeByHand(page, "Lost");
  await expect(warning).toHaveCount(0);
});

test("a session that ends while a key is made", async ({
  page,
  admin,
  browserName,
}) => {
  const username = await admin.guest(page);
  const address = "/api/me/api-keys";
  const data = { name: "Other", kind: "read" };
  await page.request.post(address, { data });
  const { auth } = en;
  const name = page.getByLabel(apiKeys.name, { exact: true });
  const shown = page.getByLabel(apiKeys.key, { exact: true });
  const rows = page.getByRole("list", { name: apiKeys.title });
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
  await rows.getByText("Other", { exact: true }).waitFor();
  await name.fill("Late");
  await page.keyboard.press("Enter");
  const first = await saved;
  await page.context().clearCookies();
  await comeBack(page);
  await page.getByText(auth.sessionEnded).waitFor();
  await answer(page, { release }, address);
  await expectForgotten(page, first, browserName);

  // The same person is told, can revoke it, and make another.
  await signIn(page, username);
  await rows.getByText("Late", { exact: true }).waitFor();
  const forgotten = page.getByText(apiKeys.forgotten, { exact: true });
  await forgotten.waitFor();
  // Another one revoked meanwhile is said beside it.
  await revokeByHand(page, "Other");
  await expect(forgotten).toBeVisible();
  await revokeByHand(page, "Late");
  await expect(forgotten).toHaveCount(0);
  await name.fill("Next");
  await page.keyboard.press("Enter");
  await expect(shown).toHaveValue(/^fpt_/);
});

test("a session that ends while a key is shown", async ({
  page,
  admin,
  browserName,
}) => {
  const other = await admin.guest(page);
  const username = await admin.guest(page);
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
  // What the searches below must not find any more, they find now.
  expect(await leftovers(page)).toContain(secret);
  expect(await inReach(page, secret)).toBe(true);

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
  await expectForgotten(page, secret, browserName);

  // The same person goes on with what was typed, and is told of the key.
  await signIn(page, username);
  await page.getByText(apiKeys.forgotten, { exact: true }).waitFor();
  await expect(name).toHaveValue("Refused");

  // Someone else gets a new page, with nothing of it.
  await page.context().clearCookies();
  // Not `comeBack`: the lists may still be on their way from signing in, and
  // are then not asked for again.
  await page.getByRole("button", { name: apiKeys.add, exact: true }).click();
  await page.getByText(auth.sessionEnded).waitFor();
  await signIn(page, other);
  await arrive(page, "/trips", en.trips.title);
  expect(await leftovers(page)).not.toContain(secret);
  await navigate(page, en, "settings");
  await page.getByText(apiKeys.none, { exact: true }).waitFor();
  expect(await leftovers(page)).not.toContain(secret);
});

test("a page that shows a key, kept by the browser", async ({
  page,
  admin,
  browserName,
}) => {
  await dropMessages(page);
  await admin.guest(page);
  await page.goto("/settings");
  await page
    .getByRole("textbox", { name: apiKeys.name, exact: true })
    .fill("Kept");
  await page.getByRole("button", { name: apiKeys.add, exact: true }).click();
  const shown = page.getByRole("textbox", { name: apiKeys.key, exact: true });
  await expect(shown).toBeFocused();
  const key = await shown.inputValue();

  // Covered, out of reach of the keyboard, and there again for its person.
  await page.route("**/api/auth/status", (route) => route.abort());
  await tell(page, "pagehide");
  await tell(page, "pageshow");
  const retry = page.getByRole("button", {
    name: en.errors.retry,
    exact: true,
  });
  await retry.waitFor();
  await isCovered(page);
  await page.keyboard.press("Tab");
  await expect(retry).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(shown).not.toBeFocused();
  await page.unroute("**/api/auth/status");
  await retry.click();
  await expect(shown).toBeFocused();
  await expect(shown).toHaveValue(key);

  // The session ends while the page is away: the key is thrown away.
  await tell(page, "pagehide");
  await page.request.post("/api/auth/logout");
  await tell(page, "pageshow");
  await page.getByText(en.auth.sessionEnded).waitFor();
  await expect(shown).toHaveCount(0);
  await expectForgotten(page, key, browserName);
});
