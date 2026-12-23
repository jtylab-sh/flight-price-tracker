// Passkeys through the browser's own WebAuthn API. The server speaks its
// JSON form (base64url strings for bytes); browsers convert it themselves
// since 2024 (`parseCreationOptionsFromJSON`, `toJSON`), older ones get the
// small fallback here, which only turns base64url into bytes and back.
// Nothing here talks to the server, so the sign-in page can load it on
// demand without pulling app code along.

export function fromBase64url(text: string): ArrayBuffer {
  const base64 = text.replaceAll("-", "+").replaceAll("_", "/");
  const binary = atob(base64.padEnd(Math.ceil(base64.length / 4) * 4, "="));
  return Uint8Array.from(binary, (char) => char.charCodeAt(0)).buffer;
}

export function toBase64url(bytes: ArrayBuffer): string {
  const binary = String.fromCharCode(...new Uint8Array(bytes));
  return btoa(binary)
    .replaceAll("+", "-")
    .replaceAll("/", "_")
    .replace(/=+$/, "");
}

/** The parts of `PublicKeyCredential` that convert, any of them missing in older browsers. */
export type Converters = Partial<
  Pick<
    typeof PublicKeyCredential,
    "parseCreationOptionsFromJSON" | "parseRequestOptionsFromJSON"
  >
>;

const descriptor = ({
  id,
  transports,
}: PublicKeyCredentialDescriptorJSON): PublicKeyCredentialDescriptor => ({
  id: fromBase64url(id),
  type: "public-key",
  ...(transports && { transports: transports as AuthenticatorTransport[] }),
});

export function creationOptions(
  json: PublicKeyCredentialCreationOptionsJSON,
  native: Converters,
): PublicKeyCredentialCreationOptions {
  if (native.parseCreationOptionsFromJSON)
    return native.parseCreationOptionsFromJSON(json);
  return {
    ...(json as unknown as PublicKeyCredentialCreationOptions),
    challenge: fromBase64url(json.challenge),
    user: { ...json.user, id: fromBase64url(json.user.id) },
    ...(json.excludeCredentials && {
      excludeCredentials: json.excludeCredentials.map(descriptor),
    }),
  };
}

export function requestOptions(
  json: PublicKeyCredentialRequestOptionsJSON,
  native: Converters,
): PublicKeyCredentialRequestOptions {
  if (native.parseRequestOptionsFromJSON)
    return native.parseRequestOptionsFromJSON(json);
  return {
    ...(json as unknown as PublicKeyCredentialRequestOptions),
    challenge: fromBase64url(json.challenge),
    ...(json.allowCredentials && {
      allowCredentials: json.allowCredentials.map(descriptor),
    }),
  };
}

/** A credential as the browser gives it; `toJSON` is missing in older ones. */
export type BrowserCredential = Pick<
  PublicKeyCredential,
  "id" | "rawId" | "type" | "response" | "getClientExtensionResults"
> & { toJSON?: () => object };

type Responses = Partial<
  AuthenticatorAttestationResponse & AuthenticatorAssertionResponse
>;

/** What the server wants back: the credential's `toJSON()`, or the same built by hand. */
export function credentialJSON(credential: BrowserCredential): object {
  try {
    if (credential.toJSON) return credential.toJSON();
  } catch {
    // The object a password manager's extension puts in the browser's place
    // can have a toJSON that throws: build the same by hand.
  }
  // The response's fields are getters on its prototype: read each by name.
  const raw = credential.response as Responses;
  const bytes = (value: ArrayBuffer | null | undefined) =>
    value ? toBase64url(value) : undefined;
  const response = raw.attestationObject
    ? {
        clientDataJSON: bytes(raw.clientDataJSON),
        attestationObject: bytes(raw.attestationObject),
        transports: raw.getTransports?.() ?? [],
      }
    : {
        clientDataJSON: bytes(raw.clientDataJSON),
        authenticatorData: bytes(raw.authenticatorData),
        signature: bytes(raw.signature),
        userHandle: bytes(raw.userHandle),
      };
  return {
    id: credential.id,
    rawId: toBase64url(credential.rawId),
    type: credential.type,
    response,
    clientExtensionResults: credential.getClientExtensionResults(),
  };
}

/**
 * Whether an error only says the person closed the browser's prompt (or it
 * timed out, which browsers do not tell apart), or the page took it back.
 */
export const isCancelled = (error: unknown) =>
  error instanceof DOMException &&
  (error.name === "NotAllowedError" || error.name === "AbortError");

/** The browser's answer, `navigator.credentials` style, or null when the person cancelled. */
async function ask(
  request: () => Promise<Credential | null>,
): Promise<object | null> {
  try {
    const credential = await request();
    return credential && credentialJSON(credential as PublicKeyCredential);
  } catch (error) {
    if (isCancelled(error)) return null;
    throw error;
  }
}

/** Makes a passkey with the server's creation options; its JSON for the server. */
export const createPasskey = (options: object) =>
  ask(() =>
    navigator.credentials.create({
      publicKey: creationOptions(
        options as PublicKeyCredentialCreationOptionsJSON,
        PublicKeyCredential,
      ),
    }),
  );

/**
 * Asks for a passkey with the server's request options, in the browser's
 * prompt or, with `conditional` mediation, among the username field's
 * suggestions until `signal` takes the request back.
 */
export const getPasskey = (
  options: object,
  mediation?: CredentialMediationRequirement,
  signal?: AbortSignal,
) =>
  ask(() =>
    navigator.credentials.get({
      publicKey: requestOptions(
        options as PublicKeyCredentialRequestOptionsJSON,
        PublicKeyCredential,
      ),
      ...(mediation && { mediation }),
      ...(signal && { signal }),
    }),
  );
