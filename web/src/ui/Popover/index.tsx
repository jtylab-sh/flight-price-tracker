import {
  Popover as AriaPopover,
  type PopoverProps,
} from "react-aria-components";
import styles from "./index.module.css";

/** Material 3 menu surface for the options of a select. */
export function Popover(props: Omit<PopoverProps, "className">) {
  return <AriaPopover {...props} className={styles.popover} />;
}
