import { useEffect, useState } from "react";
import type { Translate } from "@agent-hud/ui/format";
import { SmallButton } from "./SettingsControls";
import { Notice } from "./SettingsPrimitives";
import { usePending } from "./use-pending";

/** A list of folders typed one per line, saved as a whole: blank lines and
 * repeats are dropped, and a failure shows under the field. */
export function FolderLines({
  t,
  label,
  placeholder,
  folders,
  onSave,
}: {
  t: Translate;
  label: string;
  placeholder: string;
  folders: string[];
  onSave: (folders: string[]) => Promise<unknown>;
}) {
  const saved = folders.join("\n");
  const [text, setText] = useState(saved);
  const { pending, error, run } = usePending();
  useEffect(() => setText(saved), [saved]);

  async function save() {
    const next = [
      ...new Set(
        text
          .split(/\r?\n/)
          .map((path) => path.trim())
          .filter(Boolean),
      ),
    ];
    if (await run(() => onSave(next))) setText(next.join("\n"));
  }

  return (
    <>
      <div className="settings-field">
        <textarea
          aria-label={label}
          value={text}
          onChange={(event) => setText(event.target.value)}
          disabled={pending}
          rows={3}
          spellCheck={false}
          placeholder={placeholder}
        />
        <div className="settings-actions">
          <SmallButton
            variant="default"
            disabled={pending || text === saved}
            onClick={() => void save()}
          >
            {pending ? t("Saving…") : t("Save")}
          </SmallButton>
        </div>
      </div>
      {error && <Notice tone="error">{error}</Notice>}
    </>
  );
}
