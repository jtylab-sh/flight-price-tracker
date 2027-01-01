import createClient from "openapi-fetch";
import { takeEarly } from "./early";
import type { components, paths } from "./schema";

export type Schemas = components["schemas"];
export type Problem = Schemas["Problem"];

/**
 * How long an answer may take: the server gives Explore's source, and the
 * model that reads a trip, 20 seconds.
 */
const TIMEOUT_MS = 25_000;

/**
 * The one API client: typed from docs/openapi.json, cookies included. Wrap
 * every call in `unwrap` so all failures take the same path.
 */
export const api = createClient<paths>({
  credentials: "include",
  // The browser keeps no answer: on Back, or in a tab it restores, it would
  // show what it stored without asking, also to the next person.
  cache: "no-store",
  fetch: (request) => {
    const limit = AbortSignal.timeout(TIMEOUT_MS);
    return takeEarly(request, limit) ?? fetch(request, { signal: limit });
  },
});

/** The options of a call whose address holds an id. */
export const path = (id: number) => ({ params: { path: { id } } });

/**
 * How long a page's read stays fresh: long enough that the one its loader
 * started is not repeated when the page mounts.
 */
export const STALE_MS = 30_000;

/**
 * Any answer that is not a success. `problem` is the server's JSON problem;
 * `retryAfter` the seconds its `Retry-After` header asks to wait, if any.
 */
export class ApiError extends Error {
  readonly status: number;
  readonly problem: Problem | undefined;
  readonly retryAfter: number | null;

  constructor(
    status: number,
    problem: Problem | undefined,
    retryAfter: number | null = null,
  ) {
    super(problem?.detail ?? `HTTP ${String(status)}`);
    this.name = "ApiError";
    this.status = status;
    this.problem = problem;
    this.retryAfter = retryAfter;
  }
}

/**
 * Whether the server may have done what was asked all the same: no answer
 * came, or one that is not its own, as from a proxy that gave up on it.
 */
export const isUnanswered = (error: unknown) =>
  !(error instanceof ApiError && error.problem);

/** Whether a call failed because the thing does not exist (or is not yours). */
export function isNotFound(error: unknown): boolean {
  return error instanceof ApiError && error.status === 404;
}

/** Seconds from a `Retry-After` header; the server sends only seconds. */
function retryAfter(response: Response): number | null {
  const seconds = Number(response.headers.get("Retry-After") ?? NaN);
  return Number.isFinite(seconds) && seconds >= 0 ? seconds : null;
}

function isProblem(body: unknown): body is Problem {
  return (
    typeof body === "object" &&
    body !== null &&
    "status" in body &&
    "detail" in body
  );
}

/** The data of a successful response; anything else throws an `ApiError`. */
export async function unwrap<Data>(
  request: Promise<{ data?: Data; error?: unknown; response: Response }>,
): Promise<Data> {
  const { data, error, response } = await request;
  if (!response.ok)
    throw new ApiError(
      response.status,
      isProblem(error) ? error : undefined,
      retryAfter(response),
    );
  return data as Data;
}
