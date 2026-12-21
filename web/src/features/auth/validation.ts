import { ApiError } from "../../api";

// The server's account rules (server/src/auth/user.rs). Checked here first so
// people see the message before sending anything.
export const USERNAME_MAX_LENGTH = 64;
export const PASSWORD_MIN_LENGTH = 12;
export const PASSWORD_MAX_LENGTH = 256;

export type Problem =
  | "required"
  | "usernameTooLong"
  | "passwordTooShort"
  | "passwordTooLong"
  | "passwordsDiffer"
  | "wrongCredentials"
  | "wrongSetupCode"
  | "alreadySetUp"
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

export function checkUsername(value: string): Problem | null {
  if (!value.trim()) return "required";
  return length(value.trim()) > USERNAME_MAX_LENGTH ? "usernameTooLong" : null;
}

export function checkNewPassword(value: string): Problem | null {
  if (!value) return "required";
  if (length(value) < PASSWORD_MIN_LENGTH) return "passwordTooShort";
  return length(value) > PASSWORD_MAX_LENGTH ? "passwordTooLong" : null;
}

export function checkRepeat(value: string, password: string): Problem | null {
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

/** A text field's value from submitted form data. */
export function formText(form: FormData, name: string): string {
  const value = form.get(name);
  return typeof value === "string" ? value : "";
}
