// A save and its answer, for the walks: the account changed on another
// device meanwhile, and answers held on their way back.
import type { Locator, Page, Request } from "@playwright/test";
import { MADEIRA } from "../scripts/demo.ts";
import { Held } from "./hands.ts";
import { expect } from "./watch.ts";

export const SETTINGS = "/api/me/notifications";

export const button = (page: Page, name: string | RegExp) =>
  page.getByRole("button", { name, exact: true });

/** A change made on another device of the account. */
export async function elsewhere(
  page: Page,
  method: "PUT" | "PATCH",
  address: string,
  data: object,
) {
  const answer = await page.request.fetch(address, { method, data });
  expect(answer.ok(), `${method} ${address}`).toBe(true);
}

export const read = async <T>(page: Page, address: string) =>
  (await (await page.request.get(address)).json()) as T;

/** A trip that is not checked, so that nothing reads it again by itself. */
export async function addTrip(page: Page, name = MADEIRA.name) {
  const added = await page.request.post("/api/trips", {
    data: { ...MADEIRA, name, paused: true },
  });
  const { trip } = (await added.json()) as { trip: { id: number } };
  return trip.id;
}

export async function replace(field: Locator, text: string) {
  await field.click();
  await field.press("ControlOrMeta+a");
  await field.pressSequentially(text);
}

/**
 * The next read of `address`, answered at once and held on its way back.
 * `asked` waits until the server has answered it.
 */
export async function lateRead(page: Page, address: string) {
  const held = new Held(address);
  const isRead = (request: Request) =>
    request.method() === "GET" && request.url().endsWith(address);
  await page.route(`**${address}`, async (route) => {
    if (!isRead(route.request())) return route.fallback();
    const response = await route.fetch();
    held.came();
    await held.released;
    await route.fulfill({ response });
  });
  return held;
}

/** Lets a held answer arrive, and the page do what it does with it. */
export async function answer(
  page: Page,
  held: { release: () => void },
  address: string,
) {
  const answered = page.waitForResponse(`**${address}`);
  held.release();
  await answered;
  await page.waitForTimeout(500);
}
