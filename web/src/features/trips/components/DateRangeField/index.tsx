import { parseDate } from "@internationalized/date";
import {
  Component,
  lazy,
  Suspense,
  type FocusEvent,
  type ReactNode,
} from "react";
import {
  Button,
  DateInput,
  DateRangePicker,
  DateSegment,
  Dialog,
  FieldError,
  Group,
  Label,
  Text,
} from "react-aria-components";
import { flushSync } from "react-dom";
import { useTranslations } from "use-intl";
import { Icon } from "../../../../ui/Icon";
import { arrowForward, calendarMonth } from "../../../../ui/icons";
import { Popover } from "../../../../ui/Popover";
import { Skeleton } from "../../../../ui/Skeleton";
import styles from "./index.module.css";

const loadCalendar = () => import("../RangeCalendar");
const RangeCalendar = lazy(async () => ({
  default: (await loadCalendar()).RangeCalendar,
}));
// A failed preload is shown, if at all, when the calendar opens.
const preload = () => void loadCalendar().catch(() => undefined);

/**
 * Keeps a calendar that could not load (offline, a new deploy) to its
 * popover: the form and what was typed stay.
 */
class CalendarBoundary extends Component<
  { fallback: ReactNode; children: ReactNode },
  { failed: boolean }
> {
  override state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  override render() {
    return this.state.failed ? this.props.fallback : this.props.children;
  }
}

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
 * The last digit of a year moves the focus on, and the field left corrects
 * a day that does not exist (February 30th) from what it last rendered: so
 * that digit is rendered first, or the year would lose it. Only on the way
 * to another part: opening the calendar takes the focus in an effect, where
 * React cannot render at once.
 */
const renderTyped = ({ relatedTarget }: FocusEvent) => {
  if (relatedTarget?.role === "spinbutton") flushSync(() => undefined);
};

/**
 * A first and a last day, typed or picked on a calendar. Its code loads
 * with the trip form; the calendar's when it is about to open.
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
      <Group className={styles.group} onBlurCapture={renderTyped}>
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
        <Button
          className={styles.open}
          aria-label={t("openCalendar")}
          onHoverStart={preload}
          onFocus={preload}
        >
          <Icon path={calendarMonth} />
        </Button>
      </Group>
      <Text slot="description" className={styles.description}>
        {props.description}
      </Text>
      <FieldError className={styles.error}>{error}</FieldError>
      <Popover>
        <Dialog className={styles.dialog}>
          <CalendarBoundary
            fallback={<p className={styles.failed}>{t("calendarFailed")}</p>}
          >
            <Suspense fallback={<Skeleton className={styles.loading} />}>
              <RangeCalendar minDay={props.minDay} />
            </Suspense>
          </CalendarBoundary>
        </Dialog>
      </Popover>
    </DateRangePicker>
  );
}
