import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FullLoad } from "./shell/FullLoad";

const Page = () => null;
const found = () => Promise.resolve(Page);
const gone = () => Promise.reject(new TypeError("no such file"));
const server = (answer: () => Promise<unknown>) => {
  vi.stubGlobal("fetch", vi.fn(answer));
};

describe("loadPage", () => {
  // Each test is a tab of its own.
  let loadPage: typeof import("./loadPage").loadPage;
  beforeEach(async () => {
    vi.resetModules();
    vi.doMock("./shell/FullLoad", () => ({ FullLoad }));
    ({ loadPage } = await import("./loadPage"));
    server(() => Promise.resolve({ ok: true }));
  });
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("loads in full a page whose code went with a release", async () => {
    expect(await loadPage(found)).toBe(Page);
    expect(await loadPage(gone)).toBe(FullLoad);
  });

  it("never does so for the first page of a tab, which would repeat", async () => {
    await expect(loadPage(gone)).rejects.toThrow("no such file");
  });

  it("keeps the tab while the server does not answer", async () => {
    await loadPage(found);
    server(() => Promise.reject(new TypeError("offline")));
    await expect(loadPage(gone)).rejects.toThrow("no such file");
    server(() => Promise.resolve({ ok: false }));
    await expect(loadPage(gone)).rejects.toThrow("no such file");
  });
});
