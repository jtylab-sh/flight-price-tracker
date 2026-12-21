import { describe, expect, it } from "vitest";
import { detectLanguage } from "./language";

describe("detectLanguage", () => {
  it("prefers the saved choice", () => {
    expect(detectLanguage("it", ["en-US"])).toBe("it");
  });

  it("ignores a saved value that is not supported", () => {
    expect(detectLanguage("fr", ["it-IT"])).toBe("it");
  });

  it("takes the first supported browser language, region ignored", () => {
    expect(detectLanguage(null, ["de-DE", "IT-ch", "en"])).toBe("it");
  });

  it("falls back to English", () => {
    expect(detectLanguage(null, ["de", "fr"])).toBe("en");
    expect(detectLanguage(null, [])).toBe("en");
  });
});
