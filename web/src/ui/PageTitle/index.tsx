import { useEffect, type ComponentProps } from "react";
import { setTitle } from "./title";

type Props = Omit<ComponentProps<"h1">, "children"> & { children: string };

/** A page's heading, which also names its tab and its place in the history. */
export function PageTitle({ children, ...props }: Props) {
  useEffect(() => {
    setTitle(children);
  }, [children]);
  return <h1 {...props}>{children}</h1>;
}
