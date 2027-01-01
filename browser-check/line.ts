// A slow line between the browser and the server, for the walks where it
// matters when a request was sent. One held by Playwright gets its cookies
// only when it is let go; here it left the browser before, with the cookies
// it had then.
import { createServer, request, type IncomingMessage } from "node:http";
import type { AddressInfo } from "node:net";
import { test as base } from "./guests.ts";

type Way = "request" | "answer";

interface Held {
  address: string;
  way: Way;
  arrived: () => void;
  released: Promise<void>;
}

class Line {
  #next: Held | undefined;
  #release = () => {};
  #unheard = 0;
  /** The calls that wait for an answer that never comes. */
  readonly hanging = new Set<IncomingMessage>();

  /** Never answers the next `calls` to the API. */
  hang(calls: number) {
    this.#unheard = calls;
  }

  /**
   * Holds the next request to `address` before the server sees it, or its
   * answer on the way back, until `release`. `asked` waits for it.
   */
  hold(address: string, way: Way) {
    let arrived = () => {};
    const asked = new Promise<void>((resolve) => (arrived = resolve));
    const released = new Promise<void>((resolve) => (this.#release = resolve));
    this.#next = { address, way, arrived, released };
    return { asked, release: this.#release };
  }

  /** What is held of this request, if it is the one. */
  #take({ url }: IncomingMessage) {
    const held = this.#next?.address === url ? this.#next : undefined;
    if (held) this.#next = undefined;
    return async (way: Way) => {
      if (held?.way !== way) return;
      held.arrived();
      await held.released;
    };
  }

  async start(target: string) {
    const server = createServer(async (asked, answer) => {
      if (this.#unheard > 0 && asked.url!.startsWith("/api/")) {
        this.#unheard--;
        this.hanging.add(asked);
        answer.on("close", () => this.hanging.delete(asked));
        return;
      }
      const wait = this.#take(asked);
      await wait("request");
      const passed = request(
        new URL(asked.url!, target),
        { method: asked.method!, headers: asked.headers },
        async (from) => {
          await wait("answer");
          answer.writeHead(from.statusCode!, from.headers);
          from.pipe(answer);
        },
      );
      // One side left: the other hears it too.
      passed.on("error", () => answer.destroy());
      answer.on("close", () => passed.destroy());
      asked.pipe(passed);
    });
    await new Promise<void>((resolve) =>
      server.listen(0, "127.0.0.1", resolve),
    );
    const { port } = server.address() as AddressInfo;
    return {
      url: `http://localhost:${port}`,
      stop: () => {
        this.#release();
        server.closeAllConnections();
        server.close();
      },
    };
  }
}

/** For walks whose page reaches the server over such a line. */
export const test = base.extend<{ line: Line }>({
  line: async ({}, use) => use(new Line()),
  baseURL: async ({ line }, use, { project }) => {
    const { url, stop } = await line.start(project.use.baseURL!);
    await use(url);
    stop();
  },
});
