import { useEffect, type ComponentProps } from "react";

/** A name, the same in every language, as in index.html. */
export const APP = "Flight Price Tracker";

type Props = Omit<ComponentProps<"h1">, "children"> & { children: string };

/** A page's heading, which also names its tab and its place in the history. */
export function PageTitle({ children, ...props }: Props) {
  useEffect(() => {
    document.title = `${children} · ${APP}`;
  }, [children]);
  return <h1 {...props}>{children}</h1>;
}
