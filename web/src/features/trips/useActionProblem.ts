import { useTranslations } from "use-intl";
import { ApiError, type Schemas } from "../../api";
import { useFormat } from "../../app/i18n/useFormat";

export type Action = "check" | "update" | "delete";

/** Refusals of Explore, a trip's description, notification settings and accounts: a trip's answer never gives them. */
const OTHER_REFUSALS = [
  "explore_calls_used",
  "readings_used",
  "alerts_off",
  "no_notification_urls",
  "test_sent_recently",
  "no_active_trips",
  "username_taken",
  "last_admin",
  "passkeys_off",
  "too_many_api_keys",
] as const;

type TripRefusal = Exclude<Schemas["Refusal"], (typeof OTHER_REFUSALS)[number]>;

function isTripRefusal(code: Schemas["Refusal"]): code is TripRefusal {
  return !(OTHER_REFUSALS as readonly string[]).includes(code);
}

/** What a problem is worked out from: a mutation's error and when it was sent. */
export interface Attempt {
  error: Error | null;
  submittedAt: number;
}

/**
 * The words for an action on a trip that failed: the server's reason when it
 * gave one, with when to try again after a `429`, relative to `now`. Once
 * that time has come there is nothing left to say.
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
    if (!code || !isTripRefusal(code)) return t(`failed.${action}`);
    const retryAt = submittedAt + (apiError.retryAfter ?? 0) * 1000;
    if (apiError.retryAfter !== null && retryAt <= now) return null;
    return t(`refusals.${code}`, {
      time: format.relativeTime(new Date(retryAt), now),
      gap: format.duration(checkNowGapMinutes ?? 60, "long"),
    });
  };
}
