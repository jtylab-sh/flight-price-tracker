import { describe, expect, it } from "vitest";
import {
  creationOptions,
  credentialJSON,
  fromBase64url,
  isCancelled,
  requestOptions,
  toBase64url,
  type BrowserCredential,
} from ".";

const bytes = (...values: number[]) => new Uint8Array(values).buffer;
const asArray = (buffer: BufferSource) =>
  Array.from(new Uint8Array(buffer as ArrayBuffer));

describe("base64url", () => {
  it("round-trips bytes that need the URL-safe letters, without padding", () => {
    const data = bytes(251, 255, 191, 0, 62);
    expect(toBase64url(data)).toBe("-_-_AD4");
    expect(asArray(fromBase64url("-_-_AD4"))).toEqual(asArray(data));
    expect(asArray(fromBase64url("-_-_AD4="))).toEqual(asArray(data));
  });
});

describe("options from the server's JSON", () => {
  const creation = {
    rp: { id: "flights.example.com", name: "Flight Price Tracker" },
    user: { id: "AQID", name: "ada", displayName: "ada" },
    challenge: "BAUG",
    pubKeyCredParams: [{ type: "public-key", alg: -7 }],
    excludeCredentials: [
      { type: "public-key", id: "Bwg", transports: ["usb"] },
    ],
    authenticatorSelection: { residentKey: "required" },
  } as PublicKeyCredentialCreationOptionsJSON;

  it("use the browser's own conversion when it has one", () => {
    const parsed = {
      challenge: bytes(9),
    } as PublicKeyCredentialCreationOptions;
    const native = { parseCreationOptionsFromJSON: () => parsed };
    expect(creationOptions(creation, native)).toBe(parsed);
  });

  it("turn every base64url field into bytes otherwise", () => {
    const options = creationOptions(creation, {});
    expect(asArray(options.challenge)).toEqual([4, 5, 6]);
    expect(asArray(options.user.id)).toEqual([1, 2, 3]);
    expect(options.user.name).toBe("ada");
    const [excluded] = options.excludeCredentials ?? [];
    expect(excluded && asArray(excluded.id)).toEqual([7, 8]);
    expect(excluded?.transports).toEqual(["usb"]);
    expect(options.authenticatorSelection).toEqual({ residentKey: "required" });
  });

  it("leave a request's options as they are but for the bytes", () => {
    const options = requestOptions(
      { challenge: "BAUG", rpId: "localhost", userVerification: "required" },
      {},
    );
    expect(asArray(options.challenge)).toEqual([4, 5, 6]);
    expect(options.allowCredentials).toBeUndefined();
    expect(options.rpId).toBe("localhost");
  });
});

/** A response whose fields are getters on its prototype, as in browsers. */
function responseOf(fields: Record<string, unknown>) {
  const getters = Object.fromEntries(
    Object.entries(fields).map(([key, value]) => [key, { get: () => value }]),
  );
  return Object.create(
    Object.defineProperties({}, getters),
  ) as AuthenticatorResponse;
}

const credential = (response: AuthenticatorResponse): BrowserCredential => ({
  id: "Bwg",
  rawId: bytes(7, 8),
  type: "public-key",
  response,
  getClientExtensionResults: () => ({ credProps: { rk: true } }),
});

describe("credentials to JSON", () => {
  it("use the browser's toJSON when it has one", () => {
    const json = { id: "Bwg" };
    expect(
      credentialJSON({ ...credential(responseOf({})), toJSON: () => json }),
    ).toBe(json);
  });

  it("build a new passkey's answer by hand otherwise", () => {
    const response = responseOf({
      clientDataJSON: bytes(1),
      attestationObject: bytes(2),
      getTransports: () => ["internal"],
    });
    expect(credentialJSON(credential(response))).toEqual({
      id: "Bwg",
      rawId: "Bwg",
      type: "public-key",
      response: {
        clientDataJSON: "AQ",
        attestationObject: "Ag",
        transports: ["internal"],
      },
      clientExtensionResults: { credProps: { rk: true } },
    });
  });

  it("build it by hand too when an extension's toJSON throws", () => {
    const broken = {
      ...credential(responseOf({ clientDataJSON: bytes(1) })),
      toJSON: () => {
        throw new TypeError("Illegal invocation");
      },
    };
    expect(credentialJSON(broken)).toMatchObject({
      id: "Bwg",
      response: { clientDataJSON: "AQ" },
    });
  });

  it("build a sign-in's answer by hand otherwise", () => {
    const response = responseOf({
      clientDataJSON: bytes(1),
      authenticatorData: bytes(2),
      signature: bytes(3),
      userHandle: bytes(4),
    });
    expect(credentialJSON(credential(response))).toMatchObject({
      rawId: "Bwg",
      response: {
        clientDataJSON: "AQ",
        authenticatorData: "Ag",
        signature: "Aw",
        userHandle: "BA",
      },
    });
  });
});

describe("isCancelled", () => {
  it("is a closed prompt or a request taken back, nothing else", () => {
    expect(isCancelled(new DOMException("", "NotAllowedError"))).toBe(true);
    expect(isCancelled(new DOMException("", "AbortError"))).toBe(true);
    expect(isCancelled(new DOMException("", "InvalidStateError"))).toBe(false);
    expect(isCancelled(new Error("NotAllowedError"))).toBe(false);
  });
});
