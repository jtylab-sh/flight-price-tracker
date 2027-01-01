import type { ReactNode } from "react";
import { Link, useNavigate } from "react-router";
import { useTranslations } from "use-intl";
import type { Schemas } from "../../../../api";
import { useFormat } from "../../../../app/i18n/useFormat";
import { Button } from "../../../../ui/Button";
import { Checkboxes } from "../../../../ui/Checkboxes";
import { Form } from "../../../../ui/Form";
import { FormError } from "../../../../ui/FormError";
import { Select } from "../../../../ui/Select";
import { Status } from "../../../../ui/Status";
import { TextField } from "../../../../ui/TextField";
import { SourcesField } from "../../../sources/components/SourcesField";
import {
  changesFilters,
  type TripField,
  type TripFormValues,
} from "../../form";
import { notifyChoices, notifyList, type NotifyChoices } from "../../notify";
import { DateRangeField } from "../DateRangeField";
import { TripFilters } from "../TripFilters";
import { TripLengthFields } from "../TripLengthFields";
import { TripRoute } from "../TripRoute";
import { useTripForm, type TripFormState } from "./useTripForm";
import styles from "./index.module.css";

interface Props {
  initial: TripFormValues;
  /** The server's limits, default and choices. */
  server: Schemas["ServerInfo"];
  serverErrors: Partial<Record<TripField, string>>;
  /** A problem the server named that belongs to no field. */
  formError: string | null;
  isPending: boolean;
  submitLabel: string;
  cancelTo: string;
  /** Cancel steps back in history (to `cancelTo`) instead of opening it again. */
  cancelBack?: boolean;
  /** The checked values, and the ones the form started with. */
  onSubmit: (values: TripFormValues, start: TripFormValues) => void;
  /** An existing trip: a change of its filters starts its search over. */
  isEdit?: boolean;
  /** Filled in from a text: what is missing or wrong shows from the start. */
  isFilled?: boolean;
  /** Whether the server sends notifications: without, what a trip sends is not asked. */
  alertsAvailable: boolean;
}

/** Add and edit trip: route, window, stay, filters and how often to check. */
export function TripForm(props: Props) {
  const t = useTranslations("tripForm");
  const navigate = useNavigate();
  const form = useTripForm(
    props.initial,
    props.server,
    props.serverErrors,
    props.onSubmit,
    props.isEdit ?? false,
    props.isFilled ?? false,
  );
  const formError =
    props.formError ??
    (form.isOutdated ? t("refused") : form.isUntold && t("problems.generic"));
  return (
    <Form
      validationBehavior="aria"
      onSubmit={(event) => {
        event.preventDefault();
        form.submit(event.currentTarget);
      }}
    >
      <Section title={t("route")}>
        <TripRoute
          form={form}
          savedType={props.isEdit ? form.start.tripType : undefined}
          sources={props.server.sources}
        />
      </Section>
      <WhenSection form={form} maxStay={props.server.maxStayDays} />
      <TripFilters form={form} server={props.server} />
      <MoreSection
        form={form}
        server={props.server}
        alertsAvailable={props.alertsAvailable}
      />
      {formError && <FormError>{formError}</FormError>}
      {props.isEdit && (
        <Status className={styles.note} isAlwaysKnown>
          {changesFilters(form.values, form.start) && t("restarts")}
        </Status>
      )}
      <div className={styles.actions}>
        <Link
          to={props.cancelTo}
          className={styles.cancel}
          onClick={(event) => {
            // A new tab or window still opens the address.
            const plain = !event.metaKey && !event.ctrlKey && !event.shiftKey;
            if (!props.cancelBack || !plain) return;
            event.preventDefault();
            void navigate(-1);
          }}
        >
          {t("cancel")}
        </Link>
        <Button type="submit" isPending={props.isPending}>
          {props.submitLabel}
        </Button>
      </div>
    </Form>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <fieldset className={styles.section}>
      <legend className={styles.legend}>{title}</legend>
      {children}
    </fieldset>
  );
}

function WhenSection({
  form,
  maxStay,
}: {
  form: TripFormState;
  maxStay: number;
}) {
  const t = useTranslations("tripForm");
  const { values } = form;
  const oneWay = values.tripType === "one_way";
  return (
    <Section title={t("when")}>
      <DateRangeField
        label={t("window")}
        description={oneWay ? t("windowHintOneWay") : t("windowHint")}
        start={values.windowStart}
        end={values.windowEnd}
        minDay={form.today}
        onChange={(windowStart, windowEnd) => {
          form.change({ windowStart, windowEnd });
        }}
        error={form.errorOf("window")}
      />
      {!oneWay && (
        <TripLengthFields
          minDays={values.minDays}
          maxDays={values.maxDays}
          onChange={(minDays, maxDays) => {
            form.change({ minDays, maxDays });
          }}
          maxStay={maxStay}
          minError={form.errorOf("minDays")}
          maxError={form.errorOf("maxDays")}
        />
      )}
    </Section>
  );
}

/** What the trip sends: its own switches, a new trip's from the account. */
function NotifyField({
  form,
  notify,
}: {
  form: TripFormState;
  notify: NotifyChoices;
}) {
  const t = useTranslations("tripForm");
  const on = notifyList(notify);
  return (
    <>
      <Checkboxes
        legend={t("notify")}
        description={t("notifyHint")}
        items={[
          { id: "newLowAlerts", label: t("newLowAlerts") },
          { id: "weeklyDigest", label: t("weeklyDigest") },
        ]}
        value={on}
        onChange={(chosen) => {
          form.change({ notify: notifyChoices(chosen) });
        }}
      />
      <Status className={styles.note}>
        {on.length === 0 && t("notifyNone")}
      </Status>
    </>
  );
}

const DEFAULT = "default";

function MoreSection({
  form,
  server,
  alertsAvailable,
}: {
  form: TripFormState;
  server: Schemas["ServerInfo"];
  alertsAvailable: boolean;
}) {
  const t = useTranslations("tripForm");
  const format = useFormat();
  const { intervalMinutes } = form.values;
  const intervals = [
    {
      id: DEFAULT,
      label: t("intervalDefault", {
        duration: format.duration(server.defaultCheckIntervalMinutes, "long"),
      }),
    },
    ...server.checkIntervalChoices.map((minutes) => ({
      id: String(minutes),
      label: format.duration(minutes, "long"),
    })),
  ];
  return (
    <Section title={t("more")}>
      <Select
        label={t("interval")}
        items={intervals}
        selected={intervalMinutes === null ? DEFAULT : String(intervalMinutes)}
        onSelect={(id) => {
          form.change({ intervalMinutes: id === DEFAULT ? null : Number(id) });
        }}
      />
      <SourcesField
        value={form.values.sources}
        onChange={(sources) => {
          form.change({ sources });
        }}
        saved={form.start.sources}
        server={server}
        error={form.errorOf("sources")}
      />
      {alertsAvailable && form.values.notify && (
        <NotifyField form={form} notify={form.values.notify} />
      )}
      <TextField
        label={t("name")}
        description={t("nameHint")}
        value={form.values.name}
        onChange={(name) => {
          form.change({ name });
        }}
        validate={() => form.errorOf("name")}
      />
    </Section>
  );
}
