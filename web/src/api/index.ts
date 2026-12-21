import createClient from "openapi-fetch";
import type { components, paths } from "./schema";

export type Schemas = components["schemas"];
export type Problem = Schemas["Problem"];

/**
 * The one API client: typed from docs/openapi.json, cookies included. Wrap
 * every call in `unwrap` so all failures take the same path.
 */
export const api = createClient<paths>({ credentials: "include" });

/** Any answer that is not a success. `problem` is the server's JSON problem. */
export class ApiError extends Error {
  readonly status: number;
  readonly problem: Problem | undefined;

  constructor(status: number, problem: Problem | undefined) {
    super(problem?.detail ?? `HTTP ${String(status)}`);
    this.name = "ApiError";
    this.status = status;
    this.problem = problem;
  }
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
    throw new ApiError(response.status, isProblem(error) ? error : undefined);
  return data as Data;
}
