import { useEffect, useState } from "react";

/**
 * False until the browser is first idle after the component mounted, so
 * heavy work that is not needed for the first paint can wait for it.
 * Safari has no `requestIdleCallback`: there a short timeout stands in.
 */
export function useIdle(): boolean {
  const [idle, setIdle] = useState(false);
  useEffect(() => {
    const done = () => {
      setIdle(true);
    };
    if (typeof requestIdleCallback !== "function") {
      const timer = setTimeout(done, 200);
      return () => {
        clearTimeout(timer);
      };
    }
    const handle = requestIdleCallback(done, { timeout: 2000 });
    return () => {
      cancelIdleCallback(handle);
    };
  }, []);
  return idle;
}
