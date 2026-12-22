import { useTranslations } from "use-intl";
import { ApiError } from "../../api";
import { useFormat } from "../../app/i18n/useFormat";

export type Action = "check" | "update" | "delete";

/** What a problem is worked out from: a mutation's error and when it was sent. */
export interface Attempt {
  error: Error | null;
  submittedAt: number;
}

/**
 * The words for an action on a trip that failed: the server's reason when it
 * gave one, with when to try again after a `429`, relative to `now`.
 */
export function useActionProblem(
  checkNowGapMinutes: number | undefined,
  now: number,
) {
  const t = useTranslations("trip");
  const format = useFormat();
  return (action: Action, { error, submittedAt }: Attempt): string | null => {
    if (!error) return null;
    const apiError = error instanceof ApiError ? error : null;
    const code = apiError?.problem?.code;
    if (!code) return t(`failed.${action}`);
    const retryAt = submittedAt + (apiError.retryAfter ?? 0) * 1000;
    return t(`refusals.${code}`, {
      time: format.relativeTime(new Date(retryAt), now),
      gap: format.duration(checkNowGapMinutes ?? 60, "long"),
    });
  };
}
