import { arrive, typeSlowly } from "./hands.ts";
import { en, expect, it, test } from "./watch.ts";

// Its own session: signing out ends only this one.
test.use({
  storageState: { cookies: [], origins: [] },
  // A page asks for its data while the app finds out that nobody is signed in.
  expected: [/^401 GET \/api\/(trips|server)$/],
});

test("sign in and out", async ({ page }) => {
  for (const address of ["/setup", "/trips"]) {
    await page.goto(address);
    await arrive(page, "/sign-in", en.auth.signInTitle);
  }
  await page.getByLabel(en.auth.username, { exact: true }).click();
  await typeSlowly(page, process.env.FPT_USERNAME ?? "");
  await page.getByLabel(en.auth.password, { exact: true }).click();
  await typeSlowly(page, process.env.FPT_PASSWORD ?? "");
  await page.keyboard.press("Enter");
  await page.waitForURL("**/trips");

  // By address, not by name: the account's language may be either while
  // another walk switches it.
  await page.locator('nav a[href="/settings"]').click();
  const signOut = new RegExp(`^(${en.auth.signOut}|${it.auth.signOut})$`);
  await page.getByRole("button", { name: signOut }).click();
  await page.waitForURL("**/sign-in");

  // Nobody is signed in any more, so opening the app asks for no trips.
  const asked: string[] = [];
  page.on("request", (request) => asked.push(new URL(request.url()).pathname));
  await page.goto("/");
  await page.waitForURL("**/sign-in");
  await page.locator("input[type=password]").waitFor();
  expect(asked).toContain("/api/auth/status");
  expect(asked).not.toContain("/api/trips");
});
