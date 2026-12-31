import { defineConfig, type Project } from "@playwright/test";

// The browsers the owner uses (Firefox and Chrome), each at a desktop and
// a phone size; every walk runs in all four.
const desktop = { viewport: { width: 1280, height: 800 } };
const phone = { viewport: { width: 390, height: 844 }, hasTouch: true };
const projects: [string, Project["use"]][] = [
  ["firefox-desktop", { browserName: "firefox", ...desktop }],
  ["firefox-phone", { browserName: "firefox", ...phone }],
  ["chromium-desktop", { browserName: "chromium", ...desktop }],
  ["chromium-phone", { browserName: "chromium", ...phone }],
];

export default defineConfig({
  testMatch: "*.walk.ts",
  // A forgotten `test.only` would walk one page and pass.
  forbidOnly: Boolean(process.env.CI),
  globalSetup: "./setup.ts",
  timeout: 3 * 60_000,
  // Ends a run that hangs; it does not measure speed, so it stays well above
  // what a slow runner needs. Keep it below the `Walk` step's limit in
  // browser-check.yml, which would stop the report too, and move both together.
  globalTimeout: 20 * 60_000,
  expect: { timeout: 10_000 },
  workers: 2,
  reporter: [
    ["list"],
    // Puts each failure on the run's page.
    ...(process.env.CI ? [["github"] as const] : []),
    ["html", { open: "never", outputFolder: "report" }],
  ],
  use: {
    baseURL: process.env.FPT_URL ?? "http://localhost:8080",
    storageState: ".auth/state.json",
    locale: "en-US",
    timezoneId: "Europe/Rome",
    actionTimeout: 10_000,
    navigationTimeout: 20_000,
    screenshot: "only-on-failure",
    trace: "retain-on-failure",
  },
  projects: projects.map(([name, use]) => ({ name, use })),
});
