import { useSyncExternalStore } from "react";
import { APP, coverTitle, showTitle } from "../../ui/PageTitle/title";
import { queryClient } from "../queryClient";
import { changeSession, isStillOurs, noteStartedLink, session } from "./watch";

// The browser may keep a page whole when it is left, and bring it back without
// loading anything (`persisted`): it missed what happened meanwhile. So it is
// covered as it is left, and stays so until the server has said that the
// session is still its person's. Without an answer it stays covered, however
// long.
//
// While a page is away nothing of React's may change. React plans its work by
// a message to itself, Firefox drops that message with the page it puts away,
// and React waits for it for good: it draws nothing more. So leaving touches
// only the document, and the events that leaving causes do not reach React.

/**
 * How long the server may take before the blank screen says why it is, and
 * sign-in before the page is loaded anew.
 */
const PATIENCE_MS = 5_000;

/**
 * What covers the page. A modal dialog: what is under it is out of reach for
 * keyboard and screen reader, and gets its focus back after. Not drawn by
 * React, so that it is there before the app is; `KeptPage` fills it.
 */
export const cover = document.createElement("dialog");
cover.setAttribute("aria-label", APP);
// An open dialog of React Aria's takes the rest of the page out of reach.
cover.dataset.reactAriaTopLayer = "true";
document.body.append(cover);

let isAway = false;
let isCovered = false;
/** Counts the questions: only the answer to the latest one says who is here. */
let question = 0;

/** Whether the app cannot be drawn, so that `KeptPage` never comes. */
let isBroken = false;

/**
 * Without its words the app cannot say anything on the cover, nor put sign-in
 * in the page's place. Nothing was typed yet: the page is loaded anew instead,
 * now or once it is back.
 */
export function startAgain(): void {
  isBroken = true;
  if (isCovered && !isAway) window.location.reload();
}

let isStuck = false;
let tell: (() => void) | undefined;

function setIsStuck(next: boolean): void {
  isStuck = next;
  tell?.();
}

function onStuck(listener: () => void) {
  tell = listener;
  return () => {
    tell = undefined;
  };
}

/** Whether the server gives no answer. */
export const useIsStuck = () => useSyncExternalStore(onStuck, () => isStuck);

/** Shows the page again, its tab under `title` if it is not the page's own. */
export function uncover(title?: string): void {
  if (!isCovered) return;
  isCovered = false;
  question++;
  showTitle(title);
  cover.close();
  setIsStuck(false);
}

let isSignInDrawn = false;
let signInPatience: ReturnType<typeof setTimeout> | undefined;

/** Sign-in has taken the page's place. From now on its code is here. */
export function signInDrawn(): void {
  isSignInDrawn = true;
  clearTimeout(signInPatience);
  uncover(APP);
}

/** Asks whose session it is, and shows the page to its own person. */
export async function ask(): Promise<void> {
  const asked = ++question;
  const giveUp = () => {
    if (asked === question) setIsStuck(true);
  };
  const patience = setTimeout(giveUp, PATIENCE_MS);
  try {
    const isOurs = await isStillOurs();
    if (asked !== question) return;
    if (isOurs) {
      uncover();
      void queryClient.invalidateQueries();
    } else changeSession({ ended: true });
  } catch {
    giveUp();
  } finally {
    clearTimeout(patience);
  }
}

function loadAnew(): void {
  // Else this reload would pass for the one that a link starts over with.
  noteStartedLink();
  window.location.reload();
}

window.addEventListener("pagehide", ({ persisted }) => {
  isAway = persisted;
  question++;
  clearTimeout(signInPatience);
  const status = session();
  // Nobody's page has nothing to cover, and sign-in hides one that ended.
  const isHidden = status?.ended && isSignInDrawn;
  const isSomeones = !status || (status.user && !isHidden);
  if (!persisted || isCovered || !isSomeones) return;
  isCovered = true;
  coverTitle();
  cover.showModal();
});

window.addEventListener("pageshow", () => {
  isAway = false;
  if (!isCovered) return;
  // Left before it knew whose it is: what it has read may be anyone's.
  const status = session();
  if (!status || isBroken) loadAnew();
  else if (status.ended)
    // Covered until sign-in is drawn. What was typed waits behind it, so the
    // page is given up only when the code of sign-in does not come. Not when
    // the same person signed in in another tab meanwhile.
    signInPatience = setTimeout(() => {
      if (session()?.ended) loadAnew();
      else void ask();
    }, PATIENCE_MS);
  else void ask();
});

// What had the focus loses it after the page was left.
for (const type of ["change", "blur", "focusout", "focus", "focusin"])
  window.addEventListener(
    type,
    (event) => {
      if (isAway) event.stopImmediatePropagation();
    },
    { capture: true },
  );

for (const type of ["online", "focus"])
  window.addEventListener(type, () => {
    if (isCovered) void ask();
  });

// Escape, or Back on a phone, closes a dialog.
cover.addEventListener("cancel", (event) => {
  event.preventDefault();
});
cover.addEventListener("close", () => {
  if (isCovered) cover.showModal();
});
