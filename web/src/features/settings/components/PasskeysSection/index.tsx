import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslations } from "use-intl";
import {
  browserHasPasskeys,
  usePasskeysOn,
} from "../../../../app/session/authStatus";
import { LoadError } from "../../../../ui/LoadError";
import { Rows } from "../../../../ui/Rows";
import { Skeleton } from "../../../../ui/Skeleton";
import { Status } from "../../../../ui/Status";
import { passkeysQuery } from "../../passkeys";
import { AddPasskey } from "../AddPasskey";
import { PasskeyRow } from "../PasskeyRow";
import styles from "./index.module.css";

const DOCS =
  "https://github.com/jtylab-sh/flight-price-tracker/blob/main/docs/configuration.md";

/**
 * The account's passkeys. They are listed (to rename or remove) even when
 * the server or the browser cannot use them; adding needs both.
 */
export function PasskeysSection() {
  const t = useTranslations("passkeys");
  const serverOn = usePasskeysOn();
  const passkeys = useQuery(passkeysQuery);
  const [change, setChange] = useState<"added" | "renamed" | "removed" | null>(
    null,
  );
  const [removed, setRemoved] = useState<number | null>(null);
  let body;
  if (passkeys.data) {
    body = (
      <Rows
        label={t("list")}
        headingId="passkeys-title"
        items={passkeys.data}
        removed={removed}
        empty={t("none")}
      >
        {(item) => (
          <PasskeyRow
            key={item.id}
            item={item}
            onChange={(what) => {
              setChange(what);
              if (what === "removed") setRemoved(item.id);
            }}
          />
        )}
      </Rows>
    );
  } else if (passkeys.isError) {
    body = (
      <LoadError
        message={t("loadError")}
        retryLabel={t("retry")}
        onRetry={() => {
          void passkeys.refetch();
        }}
      />
    );
  } else body = <Skeleton className={styles.skeleton} />;
  let add;
  if (!serverOn)
    add = (
      <p className={styles.quiet}>
        {t("off")}{" "}
        <a href={DOCS} target="_blank" rel="noreferrer">
          {t("offDocs")}
        </a>
      </p>
    );
  else if (!browserHasPasskeys())
    add = <p className={styles.quiet}>{t("unsupported")}</p>;
  else add = <AddPasskey onChange={setChange} />;
  return (
    <section className={styles.section} aria-labelledby="passkeys-title">
      <h2 id="passkeys-title" tabIndex={-1}>
        {t("title")}
      </h2>
      <p>{t("intro")}</p>
      {body}
      <Status>{change && t(change)}</Status>
      {add}
    </section>
  );
}
