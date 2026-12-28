import {
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { useTranslations } from "use-intl";
import { Button } from "../../../ui/Button";
import { APP } from "../../../ui/PageTitle";
import { Status } from "../../../ui/Status";
import { queryClient } from "../../queryClient";
import { useSessionEnded } from "../authStatus";
import { changeSession, isStillOurs, session } from "../watch";
import styles from "./index.module.css";

/** How long the server may take before the blank screen says why it is. */
const PATIENCE_MS = 5_000;

/**
 * The browser may keep a page whole when it is left, and bring it back
 * without loading anything (`persisted`): it missed what happened meanwhile.
 * So someone's page is covered as it is left, and stays so until the server
 * has said that the session is still theirs. Without an answer it stays
 * covered, however long. A modal dialog covers it: the page under it is out of
 * reach for keyboard and screen reader, and gets its focus back after.
 */
export function KeptPage() {
  const t = useTranslations("errors");
  const ended = useSessionEnded();
  const screen = useRef<HTMLDialogElement>(null);
  const isCovered = useRef(false);
  const isAway = useRef(false);
  /** The page's own title, which may name a trip. */
  const title = useRef("");
  // An answer counts only in the visit that asked for it: the page may be
  // left again before it comes, and the session change after.
  const visit = useRef(0);
  const [isStuck, setIsStuck] = useState(false);

  function uncover() {
    isCovered.current = false;
    screen.current?.close();
  }

  async function ask() {
    const asked = visit.current;
    const isLate = () => asked !== visit.current || !isCovered.current;
    const giveUp = () => {
      if (!isLate()) setIsStuck(true);
    };
    const patience = setTimeout(giveUp, PATIENCE_MS);
    try {
      const isOurs = await isStillOurs();
      if (isLate()) return;
      if (isOurs) {
        document.title = title.current;
        uncover();
        void queryClient.invalidateQueries();
      } else changeSession({ ended: true });
    } catch {
      giveUp();
    } finally {
      clearTimeout(patience);
    }
  }

  // Together with sign-in, which takes the page's place (`Shell`).
  useLayoutEffect(() => {
    if (ended) uncover();
  }, [ended]);

  const leave = useEffectEvent(({ persisted }: PageTransitionEvent) => {
    visit.current++;
    isAway.current = persisted;
    if (!persisted || isCovered.current || !session()?.user || ended) return;
    isCovered.current = true;
    title.current = document.title;
    document.title = APP;
    setIsStuck(false);
    screen.current?.showModal();
  });

  const askAgain = useEffectEvent(() => {
    if (isCovered.current) void ask();
  });

  const comeBack = useEffectEvent(({ persisted }: PageTransitionEvent) => {
    isAway.current = false;
    if (!persisted) return;
    // Left before it knew whose it is: what it has read may be anyone's.
    if (!session()) window.location.reload();
    else askAgain();
  });

  useEffect(() => {
    const listeners = new AbortController();
    const on = <Type extends keyof WindowEventMap>(
      type: Type,
      listener: (event: WindowEventMap[Type]) => void,
    ) => {
      window.addEventListener(type, listener, { signal: listeners.signal });
    };
    on("pagehide", (event) => {
      leave(event);
    });
    on("pageshow", (event) => {
      comeBack(event);
    });
    // A field that had the focus loses it after the page was left. React would
    // plan work for that, Firefox drops the plan with the page it puts away,
    // and React waits for it for good: it draws nothing more.
    for (const type of ["change", "blur", "focusout"])
      window.addEventListener(
        type,
        (event) => {
          if (isAway.current) event.stopImmediatePropagation();
        },
        { capture: true, signal: listeners.signal },
      );
    for (const type of ["online", "focus"] as const)
      on(type, () => {
        askAgain();
      });
    return () => {
      listeners.abort();
    };
  }, []);

  return createPortal(
    <dialog
      ref={screen}
      className={styles.screen}
      aria-label={APP}
      // An open dialog of React Aria's takes the rest of the page out of reach.
      data-react-aria-top-layer="true"
      // Escape, or Back on a phone, closes a dialog.
      onCancel={(event) => {
        event.preventDefault();
      }}
      onClose={() => {
        if (isCovered.current) screen.current?.showModal();
      }}
    >
      <div className={styles.message}>
        <Status>{isStuck && t("unreachable")}</Status>
        {isStuck && <Button onPress={() => void ask()}>{t("retry")}</Button>}
      </div>
    </dialog>,
    document.body,
  );
}
