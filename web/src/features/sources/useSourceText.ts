import { useTranslations } from "use-intl";
import type { Schemas } from "../../api";
import { useFormat } from "../../app/i18n/useFormat";
import {
  capsOf,
  isPair,
  sourceKey,
  usageOf,
  type SourceInfo,
  type SourceStatus,
} from "./sources";

type PriceOption = Pick<
  Schemas["PriceOption"],
  "source" | "observedAt" | "returnDate" | "returnTicket"
>;

const RESET_DAY: Intl.DateTimeFormatOptions = {
  dateStyle: "medium",
  timeZone: "UTC",
};

/** The words for price sources, in the active language. */
export function useSourceText() {
  const t = useTranslations("sources");
  const format = useFormat();
  /** "5 hours ago"; "now" when it is not known. */
  const since = (at: string | null, now: number) =>
    format.relativeTime(at ? new Date(at) : new Date(now), now);
  /** "at most once a day per trip" */
  const interval = (hours: number) =>
    t("interval", { hours, duration: format.duration(hours * 60, "long") });
  /** "Google Flights via SerpApi"; a neutral name for an unknown source. */
  const name = (source: string) => t(`names.${sourceKey(source)}`);

  return {
    name,
    since,
    interval,
    /**
     * Where an option's price comes from and how old it is, "Seen on
     * Travelpayouts 2 hours ago"; a trip made of two one-way fares says
     * this app paired them.
     */
    seen: (option: PriceOption, now: number) => {
      const time = since(option.observedAt, now);
      const source = name(option.source);
      return t(isPair(option) ? "seenPair" : "seen", { source, time });
    },
    /** The caps of a configured source with a quota; null for others. */
    limit: (info: SourceInfo) => {
      const caps = capsOf(info);
      return (
        caps &&
        t("limit", { monthly: caps.monthly, interval: interval(caps.hours) })
      );
    },
    /** The admin's view of the calls a source with a quota made; else null. */
    usage: (info: SourceInfo) => {
      const usage = usageOf(info);
      return (
        usage &&
        t("usage", {
          ...usage,
          date: format.date(new Date(usage.resetsAt), RESET_DAY),
        })
      );
    },
    /** Whether Settings shows a source as on, held, or off and why. */
    status: (status: SourceStatus, setting: string, now: number): string =>
      status.key === "held"
        ? t("check.held", { time: since(status.until, now) })
        : t(`status.${status.key}`, { setting }),
  };
}
