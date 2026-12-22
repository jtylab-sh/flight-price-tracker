import { describe, expect, it } from "vitest";
import { ApiError } from "../../api";
import { failureOutcome, lastTest, parseUrls } from "./notifications";

describe("notification settings", () => {
  it("read one URL per line and skip blank lines", () => {
    const text = " ntfy://ntfy.sh/topic \n\n  \ntgram://123/456\r\n";
    expect(parseUrls(text)).toEqual([
      "ntfy://ntfy.sh/topic",
      "tgram://123/456",
    ]);
    expect(parseUrls("")).toEqual([]);
  });

  it("word refusals and broken rules by their code", () => {
    const problem = (fields: object) =>
      new ApiError(409, { title: "", status: 409, detail: "", ...fields });
    expect(failureOutcome(problem({ code: "test_sent_recently" }))).toBe(
      "testSentRecently",
    );
    const rule = { errors: [{ field: "urls", code: "scheme_not_allowed" }] };
    expect(failureOutcome(problem(rule))).toBe("schemeNotAllowed");
    expect(failureOutcome(problem({}))).toBe("generic");
    expect(failureOutcome(new Error("offline"))).toBe("generic");
  });

  it("say what became of a test", () => {
    expect(lastTest(null, undefined)).toBeNull();
    expect(lastTest(null, { delivered: true, error: null })).toBe(
      "testDelivered",
    );
    expect(lastTest(null, { delivered: false, error: "refused" })).toBe(
      "refused",
    );
  });

  it("say what became of a digest sent now", () => {
    const sent = { delivered: true, error: null };
    expect(lastTest(null, sent, "digestDelivered")).toBe("digestDelivered");
    const problem = new ApiError(409, {
      title: "",
      status: 409,
      detail: "",
      code: "no_active_trips",
    });
    expect(lastTest(problem, undefined, "digestDelivered")).toBe(
      "noActiveTrips",
    );
  });
});
