import type { Ref } from "react";
import { Button as AriaButton, type ButtonProps } from "react-aria-components";
import styles from "./index.module.css";

export type ButtonVariant = "filled" | "tonal" | "text" | "danger";

interface Props extends Omit<ButtonProps, "className"> {
  variant?: ButtonVariant;
  ref?: Ref<HTMLButtonElement>;
}

/** Material 3 common button: filled by default. */
export function Button({ variant = "filled", ...props }: Props) {
  return (
    <AriaButton {...props} className={styles.button} data-variant={variant} />
  );
}
