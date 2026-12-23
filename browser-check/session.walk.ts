import type { Page } from "@playwright/test";
import { addTrip, PASSWORD, SIGNED_OUT, test } from "./guests.ts";
import { arrive, navigate } from "./hands.ts";
import { en, expect } from "./watch.ts";

const { auth } = en;

test.use({
  storageState: SIGNED_OUT,
  // Sessions that end while their page is open.
  expected: [/^401 (GET|PATCH) \/api\//],
});

const button = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true });

async function signIn(page: Page, username: string) {
  await page.getByLabel(auth.username, { exact: true }).fill(username);
  await page.getByLabel(auth.password, { exact: true }).fill(PASSWORD);
  await button(page, auth.signIn).click();
}

const says = (page: Page, username: string) =>
  page.getByRole("heading", {
    name: auth.signedInAs.replace("{username}", username),
  });

test("a session that ends while a form is filled in", async ({
  page,
  admin,
}) => {
  const other = await admin.guest(page);
  const username = await admin.guest(page);
  const id = await addTrip(page.request, "Holiday");
  const name = page.getByLabel(en.tripForm.name, { exact: true });

  // A link opened signed out leads to its page once signed in.
  await page.context().clearCookies();
  await page.goto(`/trips/${id}/edit`);
  await arrive(page, "/sign-in", auth.signInTitle);
  await signIn(page, username);
  await arrive(page, `/trips/${id}/edit`, en.tripForm.editTitle);

  // The same person finds the form as it was, and saves it.
  await name.fill("Half typed");
  await page.context().clearCookies();
  await button(page, en.tripForm.save).click();
  await page.getByText(auth.sessionEnded).waitFor();
  await expect(name).toBeHidden();
  await signIn(page, username);
  await expect(name).toHaveValue("Half typed");
  await button(page, en.tripForm.save).click();
  await arrive(page, `/trips/${id}`, "Half typed");

  // Someone else finds nothing of it.
  await page.goto(`/trips/${id}/edit`);
  await name.fill("Not for others");
  await page.context().clearCookies();
  await button(page, en.tripForm.save).click();
  await page.getByText(auth.sessionEnded).waitFor();
  await signIn(page, other);
  await arrive(page, "/trips", en.trips.title);
  await page.getByText(en.trips.emptyTitle).waitFor();
  await expect(name).toHaveCount(0);
});

test("another account signs in in another tab", async ({ page, admin }) => {
  const other = await admin.guest(page);
  const theirs = await addTrip(page.request, "Theirs");
  const username = await admin.guest(page);
  const id = await addTrip(page.request, "Mine");

  // A save whose answer comes only when the next person is here.
  let arrived = () => {};
  const late = new Promise<void>((resolve) => (arrived = resolve));
  await page.route(`**/api/trips/${id}`, async (route) => {
    if (route.request().method() !== "PATCH") return route.fallback();
    const response = await route.fetch();
    await late;
    await route.fulfill({ response }).catch(() => {});
  });
  await page.goto(`/trips/${id}/edit`);
  await page.getByLabel(en.tripForm.name, { exact: true }).fill("My secret");
  const sent = page.waitForRequest((request) => request.method() === "PATCH");
  await button(page, en.tripForm.save).click();
  await sent;

  const tab = await page.context().newPage();
  await tab.goto("/settings");
  await button(tab, auth.signOut).click();
  await arrive(tab, "/sign-in", auth.signInTitle);
  await arrive(page, "/sign-in", auth.signInTitle);
  await page.getByText(auth.signedOutElsewhere).waitFor();
  await signIn(tab, other);
  await arrive(tab, "/trips", en.trips.title);
  await says(page, other).waitFor();
  arrived();
  await page.getByRole("link", { name: en.errors.backToTrips }).click();
  await page.getByRole("link", { name: "Theirs" }).waitFor();
  await expect(page.getByText("My secret")).toHaveCount(0);

  // A change of account that no tab tells about: the server refuses the page.
  await page.goto(`/trips/${theirs}/edit`);
  const name = page.getByLabel(en.tripForm.name, { exact: true });
  await name.fill("Whose?");
  const login = { username, password: PASSWORD };
  await page.request.post("/api/auth/login", { data: login });
  await button(page, en.tripForm.save).click();
  await page.getByText(auth.sessionEnded).waitFor();
  // Another tab brings the page back to its own person.
  await tab.goto("/settings");
  await button(tab, auth.signOut).click();
  await arrive(page, "/sign-in", auth.signInTitle);
  await page.getByText(auth.signedOutElsewhere).waitFor();
  await expect(name).toHaveCount(0);
  await signIn(page, other);
  await arrive(page, "/trips", en.trips.title);
  await navigate(page, en, "settings");
});
