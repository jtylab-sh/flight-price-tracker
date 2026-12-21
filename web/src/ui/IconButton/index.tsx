import { Button, type ButtonProps } from "react-aria-components";
import { Icon } from "../Icon";
import styles from "./index.module.css";

interface Props extends Omit<ButtonProps, "children" | "className"> {
  icon: string;
  /** Accessible name of the button. */
  label: string;
}

export function IconButton({ icon, label, ...props }: Props) {
  return (
    <Button {...props} className={styles.button} aria-label={label}>
      <Icon path={icon} />
    </Button>
  );
}
