import { describe, expect, it } from "vitest";
import { ApiError } from "../../api";
import { addProblem } from "./passkeys";

describe("addProblem", () => {
  const refused = (status: number, code?: string) =>
    new ApiError(status, { status, title: "", detail: "", code } as never);

  it("tells the browser's and the server's refusals apart", () => {
    expect(addProblem(new DOMException("", "InvalidStateError"))).toBe(
      "onDevice",
    );
    expect(addProblem(new DOMException("", "SecurityError"))).toBe("address");
    expect(addProblem(refused(409, "passkeys_off"))).toBe("off");
    expect(addProblem(refused(422))).toBe("notSaved");
    expect(addProblem(refused(500))).toBe("failed");
    expect(addProblem(new TypeError("offline"))).toBe("failed");
  });
});
