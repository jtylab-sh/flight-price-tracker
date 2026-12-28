import { useQuery } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { useTranslations } from "use-intl";
import { useSessionEnded } from "../../../../app/session/authStatus";
import type { Checkboxes as CheckboxesType } from "../../../../ui/Checkboxes";
import { Loaded } from "../../../../ui/Loaded";
import { Rows } from "../../../../ui/Rows";
import { Section } from "../../../../ui/Section";
import {
  afterRevoke,
  apiKeysQuery,
  type Making,
  type Said,
} from "../../apiKeys";
import { ApiKeyRow } from "../ApiKeyRow";
import { ConnectAgent } from "../ConnectAgent";
import { NewApiKey } from "../NewApiKey";
import styles from "./index.module.css";

interface Props {
  /**
   * `ui/Checkboxes`, from the page, which has it: imported here too, the
   * build would split the chunk that Settings, Explore and the trip form
   * share, about 400 bytes more for each.
   */
  Checkboxes: typeof CheckboxesType;
}

/** The account's API keys: the list, a new one, and how an agent uses one. */
export function ApiKeysSection({ Checkboxes }: Props) {
  const t = useTranslations("apiKeys");
  const keys = useQuery(apiKeysQuery);
  const [said, setSaid] = useState<Said>(null);
  const [making, setMaking] = useState<Making>({
    name: "",
    allowed: [],
    isSent: false,
    made: null,
    problem: null,
  });
  const ended = useSessionEnded();
  const [revoked, setRevoked] = useState<number | null>(null);
  const addButton = useRef<HTMLButtonElement>(null);
  return (
    <Section
      title={t("title")}
      titleId="api-keys-title"
      className={styles.section}
    >
      <p>{t("intro")}</p>
      <Loaded read={keys} skeleton={styles.skeleton}>
        {(items) => (
          <Rows
            label={t("title")}
            headingId="api-keys-title"
            items={items}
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
                  if (!change) return;
                  setRevoked(item.id);
                  setMaking((now) => afterRevoke(now, item, items));
                }}
              />
            )}
          </Rows>
        )}
      </Loaded>
      <NewApiKey
        // Another one once the session ends: React drops all it had of the
        // old one, also the key it showed, which the hidden page would keep
        // in reach of anyone at the browser.
        key={ended ? "ended" : "here"}
        making={making}
        setMaking={(change) => {
          setMaking((now) => ({ ...now, ...change }));
        }}
        said={said}
        setSaid={setSaid}
        addButton={addButton}
        Checkboxes={Checkboxes}
      />
      <ConnectAgent />
    </Section>
  );
}
