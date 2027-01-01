import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslations } from "use-intl";
import {
  browserHasPasskeys,
  usePasskeysOn,
} from "../../../../app/session/authStatus";
import { ExternalLink } from "../../../../ui/ExternalLink";
import { Loaded } from "../../../../ui/Loaded";
import { Rows } from "../../../../ui/Rows";
import { Section } from "../../../../ui/Section";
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
  let add;
  if (!serverOn)
    add = (
      <p className={styles.quiet}>
        {t("off")} <ExternalLink href={DOCS}>{t("offDocs")}</ExternalLink>
      </p>
    );
  else if (!browserHasPasskeys())
    add = <p className={styles.quiet}>{t("unsupported")}</p>;
  else add = <AddPasskey onChange={setChange} />;
  return (
    <Section
      title={t("title")}
      titleId="passkeys-title"
      isFocusable
      className={styles.section}
    >
      <p>{t("intro")}</p>
      <Loaded
        read={passkeys}
        failed={t("loadError")}
        skeleton={styles.skeleton}
      >
        {(items) => (
          <Rows
            label={t("list")}
            headingId="passkeys-title"
            items={items}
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
        )}
      </Loaded>
      <Status>{change && t(change)}</Status>
      {add}
    </Section>
  );
}
