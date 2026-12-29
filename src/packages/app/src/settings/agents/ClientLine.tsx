/* One client of an agent on this computer, as a row: its name, where it
 * was found (path, version, where from) and a place to set its path. */
import { useState, type ReactNode } from "react";
import type { Translate } from "@agent-hud/ui/format";
import { SmallButton } from "../SettingsControls";
import { Pill, Row, type PillTone } from "../SettingsPrimitives";
import type { AgentClient } from "./agent-rows";
import { ClientPath, type SavePath } from "./ClientPath";
import { aboutPath, installLine } from "./install-words";

/** What a client's line says at its right, in a word or two. */
export function clientState(
  t: Translate,
  client: AgentClient,
): [PillTone, string] {
  const install = client.install;
  if (install?.problemKind === "signedOut")
    return ["orange", t("Not signed in")];
  if (
    install?.found &&
    (client.needsVersion || install.problemKind === "oldVersion")
  )
    return ["orange", t("Needs an update")];
  if (install?.written && install.problemKind)
    return ["orange", t("Check the path")];
  if (install?.found)
    return install.source === "app" && install.surface === "cli"
      ? ["gray", t("From the desktop app")]
      : ["green", t("Found")];
  return ["gray", client.here ? t("Seen") : t("Not found")];
}

export function ClientLine({
  t,
  client,
  title,
  icon,
  pending,
  save,
  unsupportedLabel,
  children,
}: {
  t: Translate;
  client: AgentClient;
  /** The row's name where it is not the client's own. */
  title?: ReactNode;
  icon?: ReactNode;
  pending: boolean;
  save: SavePath;
  /** Shown instead of Found/Not found when this engine is not supported on this OS. */
  unsupportedLabel?: string | null;
  /** More controls at the row's end: the client's switch. */
  children?: ReactNode;
}) {
  const install = client.install;
  // Open at once where the person has something to read about their path.
  const [open, setOpen] = useState(
    !unsupportedLabel &&
      Boolean(install?.written && install && aboutPath(install)),
  );
  const [tone, state] = unsupportedLabel
    ? (["gray", unsupportedLabel] as [PillTone, string])
    : clientState(t, client);
  return (
    <Row
      title={title ?? client.name}
      icon={icon}
      subtitle={unsupportedLabel ? undefined : installLine(t, client)}
      below={
        open && (
          <ClientPath t={t} client={client} pending={pending} save={save} />
        )
      }
    >
      <Pill tone={tone}>{state}</Pill>
      {!unsupportedLabel && client.pathSettable && (
        <SmallButton onClick={() => setOpen((value) => !value)}>
          {t("Set path…")}
        </SmallButton>
      )}
      {children}
    </Row>
  );
}
