import { useEffect, useRef } from "react";
import { say } from "./say";

interface Props {
  className?: string;
  children: string | false | null | undefined;
}

/**
 * A line that says what just happened. Screen readers hear its words when they
 * change, not those it is first drawn with, whatever is open over the page.
 * The same words again are news only if it was empty in between. They are heard
 * from one place outside the page (`say`), so the line has no role of its own.
 */
export function Status({ className, children }: Props) {
  const last = useRef(children);
  useEffect(() => {
    const isNews = children !== last.current;
    last.current = children;
    return children && isNews ? say(children) : undefined;
  }, [children]);
  return children ? <p className={className}>{children}</p> : null;
}
