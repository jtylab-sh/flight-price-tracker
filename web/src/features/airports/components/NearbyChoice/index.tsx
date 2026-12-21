import { useEffect, useRef, useState } from "react";
import {
  Button as AriaButton,
  CheckboxButton,
  CheckboxField,
  CheckboxGroup,
  Label,
} from "react-aria-components";
import { useTranslations } from "use-intl";
import { useFormat } from "../../../../app/i18n/useFormat";
import { Button } from "../../../../ui/Button";
import { Icon } from "../../../../ui/Icon";
import { check } from "../../../../ui/icons";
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
    root.current?.querySelector("input")?.focus();
  }, []);

  return (
    <div className={styles.panel} ref={root}>
      <CheckboxGroup
        className={styles.group}
        value={chosen}
        onChange={setChosen}
      >
        <Label className={styles.title}>{t("nearbyTitle")}</Label>
        {nearby.map(({ airport, distanceKm }) => (
          <CheckboxField key={airport.code} value={airport.code}>
            <CheckboxButton className={styles.option}>
              <span className={styles.box}>
                <Icon path={check} />
              </span>
              <span className={styles.code}>{airport.code}</span>
              <span className={styles.name}>{airport.name}</span>
              <span className={styles.distance}>
                {format.distance(distanceKm)}
              </span>
            </CheckboxButton>
          </CheckboxField>
        ))}
      </CheckboxGroup>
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
