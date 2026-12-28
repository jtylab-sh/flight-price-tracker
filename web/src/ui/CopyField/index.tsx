import type { Ref } from "react";
import { Button } from "../Button";
import { Icon } from "../Icon";
import { contentCopy } from "../icons";
import { TextField } from "../TextField";

interface Props {
  label: string;
  value: string;
  description?: string;
  copyLabel: string;
  inputRef?: Ref<HTMLInputElement>;
  /** How the copy went; null as it starts, so that the same words are announced again. */
  onCopy: (outcome: "copied" | "failed" | null) => void;
}

/** A text to take elsewhere, in a field to select it from, and its copy button. */
export function CopyField({ value, copyLabel, onCopy, ...field }: Props) {
  return (
    <>
      <TextField {...field} value={value} isReadOnly />
      {/* The clipboard needs a secure context (https or localhost). */}
      {window.isSecureContext && (
        <Button
          variant="tonal"
          onPress={() => {
            onCopy(null);
            navigator.clipboard.writeText(value).then(
              () => {
                onCopy("copied");
              },
              () => {
                onCopy("failed");
              },
            );
          }}
        >
          <Icon path={contentCopy} />
          {copyLabel}
        </Button>
      )}
    </>
  );
}
