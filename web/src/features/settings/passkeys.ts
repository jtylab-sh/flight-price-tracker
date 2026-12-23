import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query";
import { ApiError, api, unwrap, type Schemas } from "../../api";
import { isWrongAddress } from "../../lib/passkeyErrors";
import { createPasskey } from "../../lib/webauthn";

export type Passkey = Schemas["PasskeyInfo"];

export const passkeysQuery = queryOptions({
  queryKey: ["passkeys"],
  queryFn: () => unwrap(api.GET("/api/me/passkeys")),
});

export const PASSKEY_NAME_MAX_LENGTH = 64;

export type NameProblem = "required" | "tooLong" | "controlCharacters";

/** The server's rule for a passkey's name: 1 to 64 characters, trimmed, none of them control characters. */
export function checkPasskeyName(value: string): NameProblem | null {
  const name = value.trim();
  if (!name) return "required";
  if (Array.from(name).length > PASSKEY_NAME_MAX_LENGTH) return "tooLong";
  return /\p{Cc}/u.test(name) ? "controlCharacters" : null;
}

/**
 * Makes a passkey on this device and saves it under `name`; null when the
 * person closed the browser's prompt.
 */
async function addPasskey(name: string): Promise<Passkey | null> {
  const challenge = await unwrap(api.POST("/api/me/passkeys/challenge"));
  const credential = await createPasskey(challenge.options);
  if (!credential) return null;
  return unwrap(
    api.POST("/api/me/passkeys", {
      body: {
        ceremonyId: challenge.ceremonyId,
        name,
        credential: credential as Record<string, never>,
      },
    }),
  );
}

export type AddProblem = "off" | "address" | "onDevice" | "notSaved" | "failed";

/** Why adding a passkey failed, as far as the browser and the server tell. */
export function addProblem(error: unknown): AddProblem {
  if (error instanceof DOMException && error.name === "InvalidStateError")
    return "onDevice";
  if (isWrongAddress(error)) return "address";
  if (!(error instanceof ApiError)) return "failed";
  if (error.problem?.code === "passkeys_off") return "off";
  return error.status === 422 ? "notSaved" : "failed";
}

const path = (id: number) => ({ params: { path: { id } } });

export function useAddPasskey() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: addPasskey,
    onSuccess: (added) => {
      if (added) void queryClient.invalidateQueries(passkeysQuery);
    },
  });
}

export function useRenamePasskey(id: number) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (name: string) =>
      unwrap(
        api.PATCH("/api/me/passkeys/{id}", { ...path(id), body: { name } }),
      ),
    onSettled: () => queryClient.invalidateQueries(passkeysQuery),
  });
}

/**
 * Removes a passkey; the server then ends every other session of the
 * account. `onSuccess` is the mutation's: the row's own callbacks go with it.
 */
export function useRemovePasskey(id: number, onSuccess: () => void) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => unwrap(api.DELETE("/api/me/passkeys/{id}", path(id))),
    onSuccess,
    onSettled: () => queryClient.invalidateQueries(passkeysQuery),
  });
}
