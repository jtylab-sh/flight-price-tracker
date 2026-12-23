import { useQuery } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { useTranslations } from "use-intl";
import type { Checkboxes as CheckboxesType } from "../../../../ui/Checkboxes";
import { LoadError } from "../../../../ui/LoadError";
import { Rows } from "../../../../ui/Rows";
import { Skeleton } from "../../../../ui/Skeleton";
import { apiKeysQuery, type Said } from "../../apiKeys";
import { ApiKeyRow } from "../ApiKeyRow";
import { ConnectAgent } from "../ConnectAgent";
import { NewApiKey } from "../NewApiKey";
import styles from "./index.module.css";

interface Props {
  /**
   * `ui/Checkboxes`, from the page, which has it: imported here too, the
   * build would split the chunk that Settings, Explore and the trip form
   * share, about 350 bytes more for each.
   */
  Checkboxes: typeof CheckboxesType;
}

/** The account's API keys: the list, a new one, and how an agent uses one. */
export function ApiKeysSection({ Checkboxes }: Props) {
  const t = useTranslations("apiKeys");
  const errors = useTranslations("errors");
  const passkeys = useTranslations("passkeys");
  const keys = useQuery(apiKeysQuery);
  const [said, setSaid] = useState<Said>(null);
  const [revoked, setRevoked] = useState<number | null>(null);
  const addButton = useRef<HTMLButtonElement>(null);
  let list;
  if (keys.data) {
    list = (
      <Rows
        label={t("title")}
        headingId="api-keys-title"
        items={keys.data}
        removed={revoked}
        // Not the next row: its only button revokes that key.
        focusAfter={addButton}
        empty={t("none")}
      >
        {(item) => (
          <ApiKeyRow
            key={item.id}
            item={item}
            onChange={(change) => {
              setSaid(change);
              if (change) setRevoked(item.id);
            }}
          />
        )}
      </Rows>
    );
  } else if (keys.isError) {
    list = (
      <LoadError
        message={errors("loadError")}
        retryLabel={passkeys("retry")}
        onRetry={() => {
          void keys.refetch();
        }}
      />
    );
  } else list = <Skeleton className={styles.skeleton} />;
  return (
    <section className={styles.section} aria-labelledby="api-keys-title">
      <h2 id="api-keys-title">{t("title")}</h2>
      <p>{t("intro")}</p>
      {list}
      <NewApiKey
        said={said}
        setSaid={setSaid}
        addButton={addButton}
        Checkboxes={Checkboxes}
      />
      <ConnectAgent />
    </section>
  );
}
