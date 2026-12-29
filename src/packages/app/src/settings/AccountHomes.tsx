import { Section } from "./SettingsPrimitives";
import type { Translate } from "@agent-hud/ui/format";
import { FolderLines } from "./FolderLines";

/** Extra client folders (CODEX_HOME, CLAUDE_CONFIG_DIR), one per signed-in
 * account, read beside the default one. */
export default function AccountHomes({
  t,
  label,
  variable,
  placeholder,
  homes,
  onSave,
}: {
  t: Translate;
  label: string;
  /** The variable that names the client's folder. */
  variable: string;
  placeholder: string;
  homes: string[];
  onSave: (homes: string[]) => Promise<unknown>;
}) {
  return (
    <Section
      title={label}
      footer={t(
        "Enter one {{variable}} folder per line to check quotas alongside the default account. Sessions and messages still use the default configuration.",
        { variable },
      )}
    >
      <FolderLines
        t={t}
        label={label}
        placeholder={placeholder}
        folders={homes}
        onSave={onSave}
      />
    </Section>
  );
}
