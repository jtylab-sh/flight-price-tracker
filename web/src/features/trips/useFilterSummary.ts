import { useTranslations } from "use-intl";
import { useLanguage } from "../../app/i18n/useLanguage";
import { filterSummary, type TripFilters } from "./filters";

/** The summary line of a trip's filters, in the active language; null for none. */
export function useFilterSummary() {
  const t = useTranslations("filters.summary");
  const { language } = useLanguage();
  return (filters: TripFilters) => filterSummary(filters, language, t);
}
