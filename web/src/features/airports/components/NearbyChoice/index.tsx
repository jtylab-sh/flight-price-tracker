import { useEffect, useRef, useState } from "react";
import { Button as AriaButton } from "react-aria-components";
import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { isOverlayFocused } from "../../../../lib/focus";
import { Button } from "../../../../ui/Button";
import { Checkboxes } from "../../../../ui/Checkboxes";
import type { NearbyAirport } from "../../nearest";
import styles from "./index.module.css";

interface Props {
  nearby: NearbyAirport[];
  onConfirm: (codes: string[]) => void;
  onCancel: () => void;
}

/** The airports near the user, the pre-selected ones ticked, to confirm. */
export function NearbyChoice({ nearby, onConfirm, onCancel }: Props) {
  const t = useTranslations("airports");
  const format = useFormat();
  const [chosen, setChosen] = useState(() =>
    nearby
      .filter((entry) => entry.preselected)
      .map(({ airport }) => airport.code),
  );
  // The list appears after a button press: take the focus there, so keyboard
  // and screen reader users land on it.
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!isOverlayFocused()) root.current?.querySelector("input")?.focus();
  }, []);

  return (
    <div className={styles.panel} ref={root}>
      <Checkboxes
        legend={t("nearbyTitle")}
        items={nearby.map(({ airport, distanceKm }) => ({
          id: airport.code,
          label: (
            <>
              <span className={styles.code}>{airport.code}</span>
              <span className={styles.name}>{airport.name}</span>
              <span className={styles.distance}>
                {format.distance(distanceKm)}
              </span>
            </>
          ),
        }))}
        value={chosen}
        onChange={setChosen}
      />
      <div className={styles.actions}>
        <Button
          isDisabled={chosen.length === 0}
          onPress={() => {
            onConfirm(chosen);
          }}
        >
          {t("addNearby", { count: chosen.length })}
        </Button>
        <AriaButton className={styles.cancel} onPress={onCancel}>
          {t("cancel")}
        </AriaButton>
      </div>
    </div>
  );
}
