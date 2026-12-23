// Takes every shot in shots.ts against a fresh server. Run by the
// `screenshots` workflow; see docs/development.md.
import { mkdir } from "node:fs/promises";
import { join } from "node:path";
import {
  chromium,
  type Browser,
  type BrowserContext,
  type Page,
} from "playwright";
import {
  blockAirlines,
  createAdmin,
  saveNotificationUrl,
  signIn,
} from "./account.ts";
import { failOnErrors, failOnErrorScreen, watchErrors } from "./errors.ts";
import { shots, type Shot, type Stage } from "./shots.ts";
import { NOW } from "../scripts/demo.ts";
import { exploreToTrip } from "./explore.ts";
import { mapFromMemory } from "./globe.ts";
import { guestJoins, inviteGuest } from "./people.ts";
import { addTrip, backdateChecks, waitForCheck } from "./trip.ts";
import { addTripTypes } from "./types.ts";
import {
  contextOptions,
  fileName,
  MAIN_VARIANT,
  savedSettings,
  VARIANTS,
  variantName,
  type Variant,
} from "./variants.ts";

const BASE_URL = process.env.BASE_URL ?? "http://localhost:8080";
const OUT_DIR = process.env.OUT_DIR ?? "out";
const TRACES_DIR = process.env.TRACES_DIR ?? "traces";

type StorageState = Awaited<ReturnType<BrowserContext["storageState"]>>;

/**
 * Runs `work` in a new browser context and fails on any error in the page
 * that `work` has not taken out of `errors`; when it fails, saves a
 * Playwright trace named `label`.
 */
async function inContext<T>(
  browser: Browser,
  variant: Variant,
  label: string,
  work: (page: Page, context: BrowserContext, errors: string[]) => Promise<T>,
  storageState?: StorageState,
): Promise<T> {
  const context = await browser.newContext({
    ...contextOptions(variant),
    baseURL: BASE_URL,
    storageState,
  });
  context.setDefaultTimeout(15_000);
  await mapFromMemory(context);
  await context.clock.setFixedTime(NOW);
  await context.addInitScript((entries) => {
    if (window.origin === "null") return; // about:blank has no storage
    for (const [key, value] of Object.entries(entries)) {
      localStorage.setItem(key, value);
    }
  }, savedSettings(variant));
  await context.tracing.start({ screenshots: true, snapshots: true });
  try {
    const page = await context.newPage();
    const errors = watchErrors(page);
    const result = await work(page, context, errors);
    failOnErrors(errors, label);
    await context.tracing.stop();
    return result;
  } catch (error) {
    await context.tracing.stop({ path: join(TRACES_DIR, `${label}.zip`) });
    throw error;
  } finally {
    await context.close();
  }
}

/** Waits until nothing moves: no requests in flight and the web font loaded. */
async function settle(page: Page) {
  await page.waitForLoadState("networkidle");
  await page.evaluate(async () => {
    await document.fonts.ready;
  });
}

async function take(
  page: Page,
  shot: Shot,
  variant: Variant,
  errors: string[],
) {
  const where = `${shot.name}.${variantName(variant)}`;
  for (const url of shot.block ?? []) {
    await page.route(url, (route) => route.abort());
  }
  if (shot.hash) {
    // A new document: from the same page, only the fragment would change.
    await page.goto("about:blank");
    await page.goto(`${shot.path}#${shot.hash()}`);
  } else await page.goto(shot.path);
  await page.getByRole("heading", { level: 1 }).waitFor();
  await shot.prepare?.(page, variant.language);
  // Filling a form scrolls; every picture starts at the top of the page.
  await page.evaluate(() => {
    window.scrollTo(0, 0);
  });
  if (shot.scrollTo) {
    const name = { name: shot.scrollTo(variant.language), exact: true };
    await page
      .getByRole("heading", name)
      .or(page.getByRole("group", name))
      .evaluate((heading) => {
        heading.scrollIntoView({ block: "start" });
      });
  }
  await settle(page);
  // The globe draws after the rest (WebGL in software here, tiles from
  // OpenFreeMap): wait until it has drawn, or given up and left its
  // placeholder.
  await page.locator('[data-globe="loading"]').waitFor({ state: "detached" });
  if ((await page.locator('[data-globe="failed"]').count()) > 0) {
    console.warn(`${where}: the globe did not draw`);
  }
  await failOnErrorScreen(page, variant.language, where);
  failOnErrors(errors, where, shot.expectedErrors);
  const { pathname, search } = new URL(page.url());
  const landed = pathname + search;
  if (landed !== shot.path) {
    throw new Error(`${shot.name}: ${shot.path} redirected to ${landed}`);
  }
  const shoot = async (file: string, fullPage: boolean) => {
    await page.screenshot({
      path: join(OUT_DIR, file),
      fullPage,
      animations: "disabled",
      caret: "hide",
    });
    return file;
  };
  const files = [await shoot(fileName(shot, variant), false)];
  if (variantName(variant) === variantName(MAIN_VARIANT)) {
    files.push(await shoot(fileName(shot, variant, true), true));
  }
  await page.unrouteAll();
  return files;
}

async function captureStage(
  browser: Browser,
  stage: Stage,
  storageState?: StorageState,
) {
  const files: string[] = [];
  const stageShots = shots.filter((shot) => shot.stage === stage);
  if (stageShots.length === 0) return files;
  for (const variant of VARIANTS) {
    const label = `${stage}.${variantName(variant)}`;
    await inContext(
      browser,
      variant,
      label,
      async (page, _context, errors) => {
        for (const shot of stageShots)
          files.push(...(await take(page, shot, variant, errors)));
      },
      storageState,
    );
  }
  return files;
}

async function main() {
  const setupCode = process.env.SETUP_CODE;
  if (!setupCode) throw new Error("SETUP_CODE is not set");
  await mkdir(OUT_DIR, { recursive: true });
  await mkdir(TRACES_DIR, { recursive: true });
  // WebGL in software, for the globe: the runner has no GPU.
  const browser = await chromium.launch({
    args: ["--enable-unsafe-swiftshader"],
  });
  try {
    const files = await captureStage(browser, "first-run");
    await inContext(browser, MAIN_VARIANT, "create-admin", (page) =>
      createAdmin(page, setupCode),
    );
    files.push(...(await captureStage(browser, "signed-out")));
    const signedIn = await inContext(
      browser,
      MAIN_VARIANT,
      "sign-in",
      async (page, context) => {
        await signIn(page);
        await saveNotificationUrl(page);
        await blockAirlines(page);
        return context.storageState();
      },
    );
    files.push(...(await captureStage(browser, "signed-in", signedIn)));
    await inContext(
      browser,
      MAIN_VARIANT,
      "add-trip",
      async (page) => {
        await waitForCheck(page, await addTrip(page));
      },
      signedIn,
    );
    backdateChecks(NOW, 1);
    files.push(...(await captureStage(browser, "with-trip", signedIn)));
    // After the Madeira trip's pictures, whose globe click finds its arc.
    const types = await inContext(
      browser,
      MAIN_VARIANT,
      "add-trip-types",
      addTripTypes,
      signedIn,
    );
    for (const id of types) backdateChecks(NOW, id);
    files.push(...(await captureStage(browser, "all-types", signedIn)));
    // After the trips' pictures: it adds a second trip, which none shows.
    await inContext(
      browser,
      MAIN_VARIANT,
      "explore-to-trip",
      exploreToTrip,
      signedIn,
    );
    files.push(...(await captureStage(browser, "held", signedIn)));
    // Last, as no trip picture shows the second account.
    await inContext(
      browser,
      MAIN_VARIANT,
      "invite-guest",
      inviteGuest,
      signedIn,
    );
    const guest = await inContext(
      browser,
      MAIN_VARIANT,
      "guest-joins",
      async (page, context) => {
        await guestJoins(page, context);
        return context.storageState();
      },
    );
    files.push(...(await captureStage(browser, "invited")));
    files.push(...(await captureStage(browser, "accounts", signedIn)));
    files.push(...(await captureStage(browser, "guest", guest)));
    console.log(`${files.length} pictures in ${OUT_DIR}`);
  } finally {
    await browser.close();
  }
}

await main();
