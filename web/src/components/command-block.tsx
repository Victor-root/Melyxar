/*
 * Commands to be typed in another place, with a button that copies them.
 */

import { useState } from "react";
import { putOnTheClipboard } from "../clipboard";
import { useSettings } from "../settings";

export function CommandBlock({ text }: { text: string }) {
  const { t } = useSettings();
  const [copied, setCopied] = useState(false);
  return (
    <div className="command-block">
      <pre className="log">{text}</pre>
      <button
        type="button"
        className="button button-small command-block-copy"
        onClick={() => void putOnTheClipboard(text).then(setCopied)}
      >
        {t(copied ? "command.copied" : "command.copy")}
      </button>
    </div>
  );
}
