import {
  formatDate,
  formatDateRange,
  formatDistance,
  formatDuration,
  formatList,
  formatPrice,
  formatRegion,
  formatRelativeTime,
  formatTime,
  formatWeekday,
  pluralCategory,
} from "../../lib/format";
import { useLanguage } from "./useLanguage";

const bind =
  <A extends unknown[], R>(
    format: (locale: string, ...args: A) => R,
    locale: string,
  ) =>
  (...args: A) =>
    format(locale, ...args);

/** The `lib/format` helpers bound to the active language. */
export function useFormat() {
  const { language } = useLanguage();
  return {
    price: bind(formatPrice, language),
    date: bind(formatDate, language),
    dateRange: bind(formatDateRange, language),
    relativeTime: bind(formatRelativeTime, language),
    list: bind(formatList, language),
    plural: bind(pluralCategory, language),
    distance: bind(formatDistance, language),
    duration: bind(formatDuration, language),
    region: bind(formatRegion, language),
    weekday: bind(formatWeekday, language),
    time: bind(formatTime, language),
  };
}
