import { useEffect } from "react";
import { useNavigate, useNavigation } from "react-router";
import { focusPageState } from "./shell/Shell";

/**
 * Goes on to `path` once a save is done and there is one. Not when the
 * person left meanwhile, or is on the way to another page: a late answer
 * never takes them away from there.
 */
export function useGoOn(path: string | false | undefined) {
  const navigate = useNavigate();
  const isStaying = useNavigation().state === "idle";
  useEffect(() => {
    if (path && isStaying)
      void navigate(path, { replace: true, state: focusPageState });
  }, [path, isStaying, navigate]);
}
