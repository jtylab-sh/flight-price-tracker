import { ApiError, type Schemas } from "../../api";
import { isWrongAddress } from "../../lib/passkeyErrors";

// The server's account rules (server/src/auth/user.rs). Checked here first so
// people see the message before sending anything.
export const USERNAME_MAX_LENGTH = 64;
export const PASSWORD_MIN_LENGTH = 12;
export const PASSWORD_MAX_LENGTH = 256;

export type Problem =
  | "required"
  | "usernameTooLong"
  | "usernameCharacters"
  | "usernameEnds"
  | "passwordTooShort"
  | "passwordTooLong"
  | "passwordsDiffer"
  | "usernameTaken"
  | "wrongCredentials"
  | "wrongSetupCode"
  | "alreadySetUp"
  | "passkeyFailed"
  | "passkeysOff"
  | "passkeyAddress"
  | "throttled"
  | "busy"
  | "generic";

/** Characters as the server counts them (code points, not UTF-16 units). */
const length = (value: string) => Array.from(value).length;

export function checkFilled(value: string): Problem | null {
  return value.trim() ? null : "required";
}

/** Passwords are never trimmed: a password of spaces is still a password. */
export function checkPassword(value: string): Problem | null {
  return value ? null : "required";
}

/** Plain ASCII, so no two usernames look alike. */
const USERNAME_CHARACTERS = /^[A-Za-z0-9._-]+$/;
const USERNAME_ENDS = /^[A-Za-z0-9](.*[A-Za-z0-9])?$/;

export function checkUsername(value: string): Problem | null {
  const username = value.trim();
  if (!username) return "required";
  if (length(username) > USERNAME_MAX_LENGTH) return "usernameTooLong";
  if (!USERNAME_CHARACTERS.test(username)) return "usernameCharacters";
  return USERNAME_ENDS.test(username) ? null : "usernameEnds";
}

export function checkNewPassword(value: string): Problem | null {
  if (!value) return "required";
  if (length(value) < PASSWORD_MIN_LENGTH) return "passwordTooShort";
  return length(value) > PASSWORD_MAX_LENGTH ? "passwordTooLong" : null;
}

export function checkRepeat(value: string, password: string): Problem | null {
  if (!value) return "required";
  return value === password ? null : "passwordsDiffer";
}

const BY_STATUS: Partial<Record<number, Problem>> = {
  409: "alreadySetUp",
  429: "throttled",
  503: "busy",
};

/**
 * What to tell the user about a failed sign-in or setup. A 401 means a wrong
 * password on one form and a wrong setup code on the other.
 */
export function submitProblem(error: unknown, unauthorized: Problem): Problem {
  if (!(error instanceof ApiError)) return "generic";
  if (error.status === 401) return unauthorized;
  return BY_STATUS[error.status] ?? "generic";
}

/**
 * What to tell about a failed sign-in. A name no account can have, such as an
 * email address (422), is as wrong as one that nobody has.
 */
export function signInProblem(error: unknown): Problem {
  if (error instanceof ApiError && error.status === 422)
    return "wrongCredentials";
  return submitProblem(error, "wrongCredentials");
}

const USERNAME_RULES: Partial<Record<Schemas["Rule"], Problem>> = {
  required: "required",
  too_long: "usernameTooLong",
  not_allowed_characters: "usernameCharacters",
  punctuation_at_ends: "usernameEnds",
};

/** The server's word on a username it refused (taken, or against its rules), shown on the field. */
export function usernameRefusal(error: unknown): Problem | null {
  if (!(error instanceof ApiError)) return null;
  if (error.problem?.code === "username_taken") return "usernameTaken";
  const rule = error.problem?.errors?.find(
    ({ field }) => field === "username",
  )?.code;
  return rule ? (USERNAME_RULES[rule] ?? "usernameCharacters") : null;
}

/**
 * What to tell the user about a failed passkey sign-in: the server answers
 * every failure of the passkey itself with the same 401, so that is all
 * the page can say.
 */
export function passkeyProblem(error: unknown): Problem {
  if (isWrongAddress(error)) return "passkeyAddress";
  if (error instanceof ApiError && error.problem?.code === "passkeys_off")
    return "passkeysOff";
  return submitProblem(error, "passkeyFailed");
}

/** A text field's value from submitted form data. */
export function formText(form: FormData, name: string): string {
  const value = form.get(name);
  return typeof value === "string" ? value : "";
}
