import { parseDate, type CalendarDate } from "@internationalized/date";
import {
  Button,
  CalendarCell,
  CalendarGrid,
  DateInput,
  DateRangePicker,
  DateSegment,
  Dialog,
  FieldError,
  Group,
  Heading,
  Label,
  RangeCalendar,
  Text,
} from "react-aria-components";
import { useTranslations } from "use-intl";
import { Icon } from "../../../../ui/Icon";
import {
  arrowForward,
  calendarMonth,
  chevronLeft,
  chevronRight,
} from "../../../../ui/icons";
import { Popover } from "../../../../ui/Popover";
import styles from "./index.module.css";

interface Props {
  label: string;
  description: string;
  /** ISO days, null while not picked. */
  start: string | null;
  end: string | null;
  onChange: (start: string | null, end: string | null) => void;
  /** First day that can be picked, ISO. */
  minDay: string;
  error: string | null;
}

/**
 * A first and a last day, typed or picked on a calendar. Its code (and the
 * calendar's) loads with the trip form only.
 */
export function DateRangeField(props: Props) {
  const t = useTranslations("tripForm");
  const { start, end, error } = props;
  const value =
    start && end ? { start: parseDate(start), end: parseDate(end) } : null;
  return (
    <DateRangePicker
      className={styles.field}
      value={value}
      onChange={(range) => {
        props.onChange(
          range?.start.toString() ?? null,
          range?.end.toString() ?? null,
        );
      }}
      isInvalid={error !== null}
      validationBehavior="aria"
    >
      <Label className={styles.label}>{props.label}</Label>
      <Group className={styles.group}>
        <DateInput slot="start" className={styles.input}>
          {(segment) => (
            <DateSegment segment={segment} className={styles.segment} />
          )}
        </DateInput>
        <span className={styles.arrow}>
          <Icon path={arrowForward} />
        </span>
        <DateInput slot="end" className={styles.input}>
          {(segment) => (
            <DateSegment segment={segment} className={styles.segment} />
          )}
        </DateInput>
        <Button className={styles.open} aria-label={t("openCalendar")}>
          <Icon path={calendarMonth} />
        </Button>
      </Group>
      <Text slot="description" className={styles.description}>
        {props.description}
      </Text>
      <FieldError className={styles.error}>{error}</FieldError>
      <Popover>
        <Dialog className={styles.dialog}>
          <Calendar minValue={parseDate(props.minDay)} />
        </Dialog>
      </Popover>
    </DateRangePicker>
  );
}

function Calendar({ minValue }: { minValue: CalendarDate }) {
  const t = useTranslations("tripForm");
  return (
    <RangeCalendar className={styles.calendar} minValue={minValue}>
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
    </RangeCalendar>
  );
}
