// Stand-ins for the three price sources, so the screenshot job's server
// makes real checks without calling a real source. Started by the
// `screenshots` workflow; the server's base URL of each source points at
// its own path here: `/travelpayouts`, `/ryanair` and `/serpapi`.
import { createServer, type IncomingHttpHeaders } from "node:http";
import { ryanair } from "./fake-ryanair.ts";
import { serpapi } from "./fake-serpapi.ts";
import { travelpayouts } from "./fake-travelpayouts.ts";

/** An HTTP status, a JSON body and any more headers. */
export type Reply = [number, unknown, Record<string, string>?];

const PORT = Number(process.env.FAKE_SOURCES_PORT ?? 8099);
const SOURCES: Record<
  string,
  (url: URL, headers: IncomingHttpHeaders) => Reply
> = { travelpayouts, ryanair, serpapi };

createServer((request, response) => {
  const url = new URL(request.url ?? "/", "http://fake");
  const [, name = "", ...rest] = url.pathname.split("/");
  const source = SOURCES[name];
  url.pathname = `/${rest.join("/")}`;
  const [status, body, headers] = source
    ? source(url, request.headers)
    : [404, { error: "no such source" }];
  // The key is a query parameter of SerpApi's calls: never logged.
  url.searchParams.delete("api_key");
  console.log(request.method, name, url.pathname, url.search, status);
  response.writeHead(status, {
    "content-type": "application/json",
    ...headers,
  });
  response.end(JSON.stringify(body));
}).listen(PORT, () => {
  console.log(`fake price sources on port ${PORT}`);
});
