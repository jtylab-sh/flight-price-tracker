import type { Locator, Page } from "@playwright/test";
import { test } from "./guests.ts";
import { arrive, comeBack, navigate } from "./hands.ts";
import { en, expect } from "./watch.ts";

const { people } = en;

/**
 * Shows only this walk's invites: the others make and use theirs beside it,
 * on the same account, and invites have no names to tell them apart.
 */
async function showOwnInvites(page: Page, own: Set<number>) {
  await page.route("**/api/invites", async (route) => {
    const response = await route.fetch();
    if (route.request().method() === "POST") {
      own.add(((await response.json()) as { id: number }).id);
      return route.fulfill({ response });
    }
    const all = (await response.json()) as { id: number }[];
    return route.fulfill({
      response,
      json: all.filter(({ id }) => own.has(id)),
    });
  });
}

/**
 * Comes back to the tab after an invite went elsewhere. Nobody pressed
 * anything in the list, so the focus is on no button in it, and the next
 * keys remove nothing.
 */
async function comeBackToFewer(page: Page, rows: Locator, left: number) {
  const removals: string[] = [];
  page.on("request", (request) => {
    if (request.method() === "DELETE") removals.push(request.url());
  });
  await comeBack(page);
  await expect(rows).toHaveCount(left);
  for (const key of ["Space", "Enter"]) await page.keyboard.press(key);
  // One more reading, so that a removal would have been sent and seen.
  const again = page.waitForResponse("**/api/invites");
  await comeBack(page);
  await again;
  expect(removals).toEqual([]);
  await expect(rows).toHaveCount(left);
  await expect(rows.locator(":focus")).toHaveCount(0);
}

// Revoke pressed on an invite that was gone already.
test.use({ expected: [/^404 DELETE \/api\/invites\/\d+$/] });

test("invites made, used elsewhere and revoked, and a person removed", async ({
  page,
  admin,
  playwright,
  baseURL,
  browserName,
}) => {
  // Firefox lets a press on a button copy; Chromium without a window asks.
  if (browserName === "chromium")
    await page.context().grantPermissions(["clipboard-write"]);
  await showOwnInvites(page, admin.invites);
  await page.goto("/trips");
  await navigate(page, en, "settings");
  await page.getByRole("link", { name: people.manage, exact: true }).click();
  await arrive(page, "/settings/people", people.title);
  const rows = page
    .getByRole("list", { name: people.pending })
    .getByRole("listitem");
  const link = page.getByLabel(people.link, { exact: true });

  /** Makes an invite, copies its link and says which it is. */
  const invite = async () => {
    const count = await rows.count();
    const made = page.waitForResponse(
      (answer) =>
        answer.url().endsWith("/api/invites") &&
        answer.request().method() === "POST",
    );
    await page.getByRole("button", { name: people.createInvite }).click();
    const { id, token } = (await (await made).json()) as {
      id: number;
      token: string;
    };
    await expect(link).toHaveValue(new RegExp(`/invite#${token}$`));
    await expect(rows).toHaveCount(count + 1);
    await page.getByRole("button", { name: people.copyLink }).click();
    await page.getByText(people.copied, { exact: true }).waitFor();
    return { id, token };
  };
  const ids = [];
  for (let made = 0; made < 5; made++) ids.push((await invite()).id);

  // Someone joins while the admin is away, right after the link was copied.
  const guest = await playwright.request.newContext({ baseURL: baseURL! });
  const username = await admin.join(guest, await invite());
  await guest.dispose();
  await comeBackToFewer(page, rows, 5);
  await expect(link).toHaveCount(0);

  // The same on a page nobody has touched, and with the focus on the very
  // button that goes.
  await page.reload();
  await expect(rows).toHaveCount(5);
  await admin.revoke(ids[0]!);
  await comeBackToFewer(page, rows, 4);
  await rows.first().getByRole("button").focus();
  await admin.revoke(ids[1]!);
  await comeBackToFewer(page, rows, 3);

  // Gone elsewhere, and still listed here when its Revoke is pressed.
  await admin.revoke(ids[2]!);
  await rows.first().getByRole("button").focus();
  await page.keyboard.press("Enter");
  await expect(rows).toHaveCount(2);
  await page.getByText(people.alreadyGone, { exact: true }).waitFor();
  await expect(rows.first().getByRole("button")).toBeFocused();

  // Revoked here, by keyboard: the focus goes on to what is left.
  await rows.last().getByRole("button").focus();
  await page.keyboard.press("Enter");
  await expect(rows).toHaveCount(1);
  await expect(rows.getByRole("button")).toBeFocused();
  await page.keyboard.press("Enter");
  await page.getByText(people.noInvites, { exact: true }).waitFor();
  await expect(
    page.getByRole("heading", { name: people.pending }),
  ).toBeFocused();

  const removeUser = people.removeUser.replace("{username}", username);
  const remove = page.getByRole("button", { name: removeUser, exact: true });
  const dialog = page.getByRole("alertdialog");
  await remove.click();
  await dialog.getByRole("button", { name: people.cancel }).click();
  await dialog.waitFor({ state: "hidden" });
  await remove.click();
  await dialog.getByRole("button", { name: people.remove }).click();
  await remove.waitFor({ state: "hidden" });
  await page
    .getByText(people.userRemoved.replace("{username}", username))
    .waitFor();
  await expect(page.locator("section :focus")).toHaveCount(1);
});
