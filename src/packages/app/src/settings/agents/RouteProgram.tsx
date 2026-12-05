/* What Settings says of the command line a route runs (the install
 * record's line for it): where it was found, or where Agent HUD looked and a
 * place to set its path. A path the person set is the only one used, so a
 * check of it shows as a reminder, beside any copy found elsewhere. */
import { useState } from "react";
import type { AgentRouteProgram } from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import { SmallButton } from "../SettingsControls";
import { Notice } from "../SettingsPrimitives";

export function RouteProgram({
  t,
  found,
  pending,
  checkAgain,
  savePath,
}: {
  t: Translate;
  found: AgentRouteProgram;
  pending: boolean;
  checkAgain: () => void;
  /** Saves the path as written, or forgets it (null), and looks again. */
  savePath: (client: string, path: string | null) => void;
}) {
  // The program path being written, before it is saved.
  const [written, setWritten] = useState<string | null>(null);
  const save = (client: string, path: string | null) => {
    setWritten(null);
    savePath(client, path);
  };
  const problem = (found: AgentRouteProgram) => {
    const values = { path: found.written ?? "", program: found.name };
    switch (found.problemKind) {
      case "notFullPath":
        return t(
          "{{path}} is not a full path. Write the whole path to the program.",
          values,
        );
      case "missing":
        return t("Nothing is at {{path}}.", values);
      case "folder":
        return t(
          "{{path}} is a folder. Write the path to the program inside it.",
          values,
        );
      case "notProgram":
        return t("{{path}} is not a program this computer can run.", values);
      case "otherProgram":
        return t(
          "{{path}} opens the Antigravity IDE. It is not the {{program}} command line.",
          values,
        );
      case "noVersion":
        return t(
          "{{path}} did not answer --version, so it may not be {{program}}.",
          values,
        );
      case "oldVersion":
        return t(
          "This is {{program}} {{version}}. Agent HUD needs {{needs}} or later. Update it, then choose Check again.",
          {
            program: found.name,
            version: found.version ?? "",
            needs: found.needs ?? "",
          },
        );
      case "signedOut":
        return t(
          "{{program}} is not signed in. Sign in with it in a terminal, then choose Check again.",
          values,
        );
      default:
        return null;
    }
  };
  // With a path set, the copy found without it: said, and left to the
  // person to switch to.
  const elsewhere = (found: AgentRouteProgram) =>
    found.problemKind && found.elsewhere ? (
      <p>
        {t(
          "Agent HUD also found {{program}} at {{path}}. To use that one, choose Forget this path.",
          { program: found.name, path: found.elsewhere },
        )}
      </p>
    ) : null;
  const client = found.client;
  if (found.found)
    // Run from the path the person set: say so, with what a check of it
    // found and the way back.
    return found.source === "manual" && client ? (
      <Notice
        tone={found.problemKind ? "warning" : undefined}
        action={
          <SmallButton disabled={pending} onClick={() => save(client, null)}>
            {t("Forget this path")}
          </SmallButton>
        }
      >
        {t("Agent HUD runs {{program}} from the path you wrote: {{path}}", {
          program: found.name,
          path: found.path ?? "",
        })}
        {found.problemKind && <p>{problem(found)}</p>}
        {elsewhere(found)}
      </Notice>
    ) : found.problemKind ? (
      // Found by the lookup, with a reminder about the program itself: too
      // old a version, or not signed in.
      <Notice
        tone="warning"
        action={
          <SmallButton disabled={pending} onClick={checkAgain}>
            {t("Check again")}
          </SmallButton>
        }
      >
        {problem(found)}
      </Notice>
    ) : null;
  const value = written ?? found.written ?? "";
  return (
    <Notice
      tone="warning"
      action={
        <SmallButton disabled={pending} onClick={checkAgain}>
          {t("Check again")}
        </SmallButton>
      }
    >
      {found.written ? (
        // A set path is never swapped for another copy.
        <>
          {t(
            "Agent HUD uses only the path you set for {{program}}, and nothing there can be run.",
            { program: found.name },
          )}
          {found.problemKind && <p>{problem(found)}</p>}
          {elsewhere(found)}
        </>
      ) : (
        <>
          {t(
            "{{program}} was not found on this computer. It is a separate program: installing the Antigravity app or the Antigravity IDE does not install it. Install it, then choose Check again. Agent HUD finds it without a restart.",
            { program: found.name },
          )}{" "}
          <a href={found.install} target="_blank" rel="noreferrer">
            {t("How to install {{program}}", { program: found.name })}
          </a>
        </>
      )}
      {found.looked && found.looked.length > 0 && (
        <details>
          <summary>{t("Where Agent HUD looked")}</summary>
          <ul className="agents-route-looked">
            {found.looked.map((place) => (
              <li key={place}>
                <code>{place}</code>
              </li>
            ))}
          </ul>
        </details>
      )}
      {client && (
        // No form: a button in one also submits it, so Forget this path
        // would save the old path again right after clearing it.
        <div className="agents-route-path">
          <label>
            {t(
              "Installed somewhere else? Write the full path to {{program}}:",
              { program: found.name },
            )}
            <input
              type="text"
              value={value}
              spellCheck={false}
              autoCapitalize="off"
              autoCorrect="off"
              disabled={pending}
              onChange={(event) => setWritten(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter" && !pending)
                  save(client, value.trim() || null);
              }}
            />
          </label>
          <SmallButton
            disabled={pending || value.trim() === (found.written ?? "")}
            onClick={() => save(client, value.trim() || null)}
          >
            {t("Use this path")}
          </SmallButton>
          {found.written && (
            <SmallButton disabled={pending} onClick={() => save(client, null)}>
              {t("Forget this path")}
            </SmallButton>
          )}
        </div>
      )}
    </Notice>
  );
}
