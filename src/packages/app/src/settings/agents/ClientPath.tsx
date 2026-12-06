/* Where one end of a client is, as the person sets it: its command line's
 * program or its application. What they write is saved and used as it is;
 * a check of it shows as a reminder on the client's line. */
import { useState } from "react";
import type { Translate } from "@agent-hud/ui/format";
import { SmallButton } from "../SettingsControls";
import { Steps } from "../SettingsSteps";
import type { AgentClient } from "./agent-rows";
import { pathProblem, programName, shownPath } from "./install-words";

export type SavePath = (client: AgentClient, path: string | null) => void;

/** The places looked at, the reminder about a set path, and the field that
 * sets one: what a client's line opens under itself. */
export function ClientPath({
  t,
  client,
  pending,
  save,
  said = false,
}: {
  t: Translate;
  client: AgentClient;
  /** The reminder about the set path is already said above. */
  said?: boolean;
  pending: boolean;
  save: SavePath;
}) {
  const install = client.install;
  const [written, setWritten] = useState<string | null>(null);
  if (!install) return null;
  const value = written ?? install.written ?? "";
  const program = programName(client);
  const problem = pathProblem(t, install, program);
  const submit = (path: string | null) => {
    setWritten(null);
    save(client, path);
  };
  return (
    <Steps>
      {problem && !said && <p>{problem}</p>}
      {install.written && install.elsewhere && (
        <p>
          {t(
            "Agent HUD also found {{program}} at {{path}}. To use that one, choose Forget this path.",
            { program, path: install.elsewhere },
          )}
        </p>
      )}
      {!install.written &&
        (install.also ?? []).map((path) => (
          <p key={path}>
            {t(
              "Agent HUD also found {{program}} at {{path}}. To use that one, enter its path below.",
              { program, path: shownPath(path) },
            )}
          </p>
        ))}
      {!install.found && (install.looked ?? []).length > 0 && (
        <details>
          <summary>{t("Where Agent HUD looked")}</summary>
          <ul>
            {(install.looked ?? []).map((place) => (
              <li key={place}>
                <code>{place}</code>
              </li>
            ))}
          </ul>
        </details>
      )}
      <form
        onSubmit={(event) => {
          event.preventDefault();
          submit(value.trim() || null);
        }}
      >
        <input
          type="text"
          aria-label={t("Full path to {{program}}", { program })}
          placeholder={t("Full path to {{program}}", { program })}
          value={value}
          spellCheck={false}
          autoCapitalize="off"
          autoCorrect="off"
          disabled={pending}
          onChange={(event) => setWritten(event.target.value)}
        />
        <SmallButton
          disabled={pending || value.trim() === (install.written ?? "")}
          onClick={() => submit(value.trim() || null)}
        >
          {t("Use this path")}
        </SmallButton>
        {install.written && (
          <SmallButton disabled={pending} onClick={() => submit(null)}>
            {t("Forget this path")}
          </SmallButton>
        )}
      </form>
    </Steps>
  );
}
