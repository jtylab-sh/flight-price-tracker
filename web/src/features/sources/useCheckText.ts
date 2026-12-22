import { useTranslations } from "use-intl";
import type { CheckState } from "./sources";
import { useSourceText } from "./useSourceText";

/** Where the trip's check stands, for the words of each source's part in it. */
export interface CheckContext {
  /** When the check ran: the trip's last check. */
  checkedAt: string | null;
  currency: string;
  /** From `useNow`. */
  now: number;
}

/** What a source did in the trip's last check, in the active language. */
export function useCheckText() {
  const t = useTranslations("sources");
  const { since, interval } = useSourceText();
  return (state: CheckState, { checkedAt, currency, now }: CheckContext) => {
    switch (state.key) {
      case "answered": {
        const time = since(checkedAt, now);
        // "Answered 2 hours ago: found the way out, nothing back yet"
        const answered = state.found
          ? t(`check.found.${state.found}`, { time })
          : t("check.answered", { prices: state.prices, time });
        // "Answered 2 hours ago, 4 prices, 2 left out by your filters"
        return state.leftOut > 0
          ? `${answered}, ${t("check.leftOut", { count: state.leftOut })}`
          : answered;
      }
      case "failed":
        return t("check.failed", {
          time: since(checkedAt, now),
          reason: t(`failures.${state.failure}`),
        });
      case "held":
        return t("check.held", { time: since(state.until, now) });
      case "currency":
        return t("check.currency", { currency });
      case "trip_interval":
        return t("check.trip_interval", { interval: interval(state.hours) });
      default:
        return t(`check.${state.key}`);
    }
  };
}
