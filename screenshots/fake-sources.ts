// Stand-ins for the three price sources and the model that reads texts, so
// the server of the screenshots and the browser check makes real checks
// without calling a real service. Its base URL of each points at its own
// path here: `/travelpayouts`, `/ryanair`, `/serpapi` and `/model`.
import { createServer, type IncomingHttpHeaders } from "node:http";
import { text } from "node:stream/consumers";
import { model } from "./fake-model.ts";
import { ryanair } from "./fake-ryanair.ts";
import { serpapi } from "./fake-serpapi.ts";
import { travelpayouts } from "./fake-travelpayouts.ts";

/** An HTTP status, a JSON body and any more headers. */
export type Reply = [number, unknown, Record<string, string>?];

const PORT = Number(process.env.FAKE_SOURCES_PORT ?? 8099);
const SOURCES: Record<
  string,
  (url: URL, headers: IncomingHttpHeaders, body: string) => Reply
> = { travelpayouts, ryanair, serpapi, model };

createServer(async (request, response) => {
  const url = new URL(request.url ?? "/", "http://fake");
  const [, name = "", ...rest] = url.pathname.split("/");
  const source = SOURCES[name];
  url.pathname = `/${rest.join("/")}`;
  const asked = await text(request);
  const [status, body, headers] = source
    ? source(url, request.headers, asked)
    : [404, { error: "no such source" }];
  // Never logged: the key, a query parameter of SerpApi's calls, and the
  // body, what a person typed.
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
