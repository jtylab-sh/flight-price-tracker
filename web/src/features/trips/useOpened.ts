import { useState } from "react";
import { useLoaderData } from "react-router";

/**
 * When the page was opened, as its loader says. A trip form starts only from
 * an answer newer than this: a copy in the cache may miss a change made
 * elsewhere, and saving would write the old values back. The time of the
 * last answer only grows, so a form on screen stays, with what was typed.
 */
export function useOpened(): number {
  const [opened] = useState(useLoaderData<number>());
  return opened;
}
