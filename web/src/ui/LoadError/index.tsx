import { useTranslations } from "use-intl";
import { focusMain } from "../../app/shell/Shell";
import { Button } from "../Button";
import { FormError } from "../FormError";
import styles from "./index.module.css";

interface Props {
  message: string;
  retryLabel: string;
  onRetry: () => void;
  /** An earlier answer is still on screen: only its refresh failed. */
  stale?: boolean;
}

/** A read that failed, with a way to try it again, which goes when pressed. */
export function LoadError({ message, retryLabel, onRetry, stale }: Props) {
  const t = useTranslations("errors");
  return (
    <div className={styles.error}>
      <FormError>{stale ? t("refreshFailed") : message}</FormError>
      <Button
        onPress={() => {
          focusMain();
          onRetry();
        }}
      >
        {retryLabel}
      </Button>
    </div>
  );
}
