// Apart from `lib/webauthn`, which loads only when a passkey is asked for.

/**
 * The browser refuses passkeys at any address but the server's public one
 * (`PUBLIC_URL`): trying again there cannot help.
 */
export const isWrongAddress = (error: unknown) =>
  error instanceof DOMException && error.name === "SecurityError";
