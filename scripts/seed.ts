#!/usr/bin/env node
// Seeds a development or demo server with the trips in demo.ts: creates the
// first admin on a fresh server (or signs in), saves the notification
// addresses and adds each demo trip the account does not have yet (by
// name). A trip of a type no source of the server prices (an open jaw with
// only SerpApi) is skipped with a note. Running it again changes nothing.
// Plain Node, no dependencies;
// everything secret comes from the environment:
//   FPT_USERNAME=me FPT_PASSWORD=... FPT_SETUP_CODE=... node scripts/seed.ts
// FPT_URL: the server, http://localhost:8080 by default, without a path.
// FPT_SETUP_CODE: only needed on a fresh server; it is in the server's log.
// FPT_NOTIFICATION_URLS: Apprise URLs separated by spaces, optional.
import { createHash } from "node:crypto";
import type { components } from "../web/src/api/schema.d.ts";
import { TRIPS } from "./demo.ts";

type Schemas = components["schemas"];

function env(name: string) {
  return process.env[name]?.trim() || undefined;
}

function required(name: string) {
  const value = env(name);
  if (!value) throw new Error(`${name} is not set`);
  return value;
}

const SERVER = env("FPT_URL") ?? "http://localhost:8080";
// The API is at /api of the server's own address: a path would be dropped.
if (!URL.canParse(SERVER) || new URL(SERVER).pathname !== "/") {
  throw new Error(`FPT_URL=${SERVER}: give the server's address, no path`);
}
let cookie = "";

/** A refused call, with the server's problem body when it sent one. */
class ApiError extends Error {
  problem: Partial<Schemas["Problem"]>;
  constructor(message: string, problem: Partial<Schemas["Problem"]>) {
    super(message);
    this.problem = problem;
  }
}

function problemOf(text: string): Partial<Schemas["Problem"]> {
  try {
    return JSON.parse(text) as Schemas["Problem"];
  } catch {
    return {};
  }
}

/** One API call with the session cookie; keeps the cookie a sign-in sets. */
async function call<T>(method: string, path: string, body?: unknown) {
  const response = await fetch(new URL(path, SERVER), {
    method,
    headers: { "content-type": "application/json", cookie },
    body: body === undefined ? undefined : JSON.stringify(body),
  }).catch((error: unknown) => {
    throw new Error(`cannot reach FPT_URL=${SERVER}`, { cause: error });
  });
  const text = await response.text();
  if (!response.ok) {
    throw new ApiError(`${method} ${path}: ${text}`, problemOf(text));
  }
  const session = response.headers.getSetCookie()[0]?.split(";")[0];
  if (session) cookie = session;
  return (text ? JSON.parse(text) : undefined) as T;
}

/** A URL as the server masks it (`alerts/urls.rs`), to compare without seeing it. */
function masked(url: string) {
  const scheme = url.includes("://") ? url.split("://")[0] : "";
  const hash = createHash("sha256").update(url).digest("hex");
  return `${scheme}://… #${hash.slice(0, 6)}`;
}

async function signIn() {
  const username = required("FPT_USERNAME");
  const password = required("FPT_PASSWORD");
  const status = await call<Schemas["AuthStatus"]>("GET", "/api/auth/status");
  if (!status.setupRequired) {
    const credentials: Schemas["Credentials"] = { username, password };
    await call("POST", "/api/auth/login", credentials);
    return;
  }
  const setupCode = required("FPT_SETUP_CODE");
  const account: Schemas["NewAccount"] = {
    setupCode,
    username,
    password,
    locale: "en",
  };
  await call("POST", "/api/auth/setup", account);
  console.log(`created the admin ${username}`);
}

async function saveNotificationUrls() {
  const urls = [...new Set(env("FPT_NOTIFICATION_URLS")?.split(/\s+/))];
  if (urls.length === 0) return;
  const path = "/api/me/notifications";
  const saved = await call<Schemas["NotificationSettings"]>("GET", path);
  const same =
    urls.length === saved.maskedUrls.length &&
    urls.every((url) => saved.maskedUrls.includes(masked(url)));
  if (same) return;
  const changes: Schemas["NotificationChanges"] = { urls };
  await call("PUT", path, changes);
  console.log(`saved the notification addresses (${urls.length})`);
}

async function addTrips() {
  const trips = await call<Schemas["Trip"][]>("GET", "/api/trips");
  for (const trip of TRIPS) {
    if (trips.some((existing) => existing.name === trip.name)) continue;
    try {
      await call("POST", "/api/trips", trip);
    } catch (error) {
      const unpriced =
        error instanceof ApiError &&
        error.problem.errors?.some(
          (broken) => broken.code === "no_price_source",
        );
      if (!unpriced) throw error;
      const type = trip.tripType ?? "round_trip";
      console.log(
        `skipped the trip ${trip.name ?? ""}: no price source of this server prices its type (${type})`,
      );
      continue;
    }
    console.log(`added the trip ${trip.name ?? ""}`);
  }
}

await signIn();
await saveNotificationUrls();
await addTrips();
console.log(`seeded ${SERVER}`);
