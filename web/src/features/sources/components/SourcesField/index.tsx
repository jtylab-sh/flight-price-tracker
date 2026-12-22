import { useTranslations } from "use-intl";
import type { Schemas } from "../../../../api";
import { Checkboxes } from "../../../../ui/Checkboxes";
import { Select } from "../../../../ui/Select";
import { configuredSources, type Source } from "../../sources";
import { useSourceText } from "../../useSourceText";
import styles from "./index.module.css";

interface Props {
  /** The trip's sources; null for the server default. */
  value: Source[] | null;
  onChange: (sources: Source[] | null) => void;
  /** The sources the trip had when the form opened. */
  saved: readonly Source[] | null;
  server: Schemas["ServerInfo"];
  error: string | null;
}

const ALL = "all";
const CHOSEN = "chosen";

/**
 * Which price sources a trip asks: the server default, or some of them.
 * Shown on a server with more than one, and for a trip with its own list
 * (so it can go back to the default). The server decides the order.
 */
export function SourcesField(props: Props) {
  const { server, saved } = props;
  const shown = configuredSources(server.sources).length > 1 || saved !== null;
  return shown && <Field {...props} />;
}

function Field({ value, onChange, saved, server, error }: Props) {
  const t = useTranslations("tripForm");
  const sourcesT = useTranslations("sources");
  const text = useSourceText();
  // A source the trip chose stays on offer after the server drops it.
  const items = server.sources.filter(
    (info) => info.configured || saved?.includes(info.source),
  );
  return (
    <div className={styles.field}>
      <Select
        label={t("sources")}
        items={[
          { id: ALL, label: t("sourcesDefault") },
          { id: CHOSEN, label: t("sourcesChosen") },
        ]}
        selected={value === null ? ALL : CHOSEN}
        onSelect={(id) => {
          onChange(id === ALL ? null : [...(saved ?? server.defaultSources)]);
        }}
      />
      {value !== null && (
        <Checkboxes
          legend={t("sourcesPick")}
          items={items.map((info) => ({
            id: info.source,
            label: text.name(info.source),
            hint: info.configured
              ? text.limit(info)
              : sourcesT("check.notSetUp"),
          }))}
          value={value}
          onChange={onChange}
          error={error}
        />
      )}
    </div>
  );
}
