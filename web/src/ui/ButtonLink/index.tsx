import { Link, type LinkProps } from "react-router";
import type { ButtonVariant } from "../Button";
import styles from "../Button/index.module.css";

interface Props extends Omit<LinkProps, "className"> {
  variant?: ButtonVariant;
}

/** A link that looks like a Button, for actions that open a page. */
export function ButtonLink({ variant = "filled", ...props }: Props) {
  return <Link {...props} className={styles.button} data-variant={variant} />;
}
