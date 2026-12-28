export const NAME_MAX_LENGTH = 64;

export type NameProblem = "required" | "tooLong" | "controlCharacters";

/** The server's rule for the name of a passkey or an API key: 1 to 64 characters, trimmed, none of them control characters. */
export function checkName(value: string): NameProblem | null {
  const name = value.trim();
  if (!name) return "required";
  if (Array.from(name).length > NAME_MAX_LENGTH) return "tooLong";
  return /\p{Cc}/u.test(name) ? "controlCharacters" : null;
}
