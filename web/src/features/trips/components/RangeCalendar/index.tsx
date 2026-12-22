import { parseDate } from "@internationalized/date";
import {
  Button,
  CalendarCell,
  CalendarGrid,
  Heading,
  RangeCalendar as AriaRangeCalendar,
} from "react-aria-components";
import { useTranslations } from "use-intl";
import { Icon } from "../../../../ui/Icon";
import { chevronLeft, chevronRight } from "../../../../ui/icons";
import styles from "./index.module.css";

/**
 * The month grid of the date range field's popover. A chunk of its own,
 * loaded when the popover first opens (or the pointer nears its button):
 * the form paints without it.
 */
export function RangeCalendar({ minDay }: { minDay: string }) {
  const t = useTranslations("tripForm");
  return (
    <AriaRangeCalendar minValue={parseDate(minDay)}>
      <header className={styles.header}>
        <Button
          slot="previous"
          className={styles.nav}
          aria-label={t("previousMonth")}
        >
          <Icon path={chevronLeft} />
        </Button>
        <Heading className={styles.month} />
        <Button slot="next" className={styles.nav} aria-label={t("nextMonth")}>
          <Icon path={chevronRight} />
        </Button>
      </header>
      <CalendarGrid className={styles.grid}>
        {(date) => <CalendarCell date={date} className={styles.cell} />}
      </CalendarGrid>
    </AriaRangeCalendar>
  );
}
