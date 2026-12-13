import { Card } from "@agent-hud/ui/components/card";
import { HUDArtwork as HUDLogo } from "@agent-hud/hud/HUDArtwork";
import { goesAlong } from "@agent-hud/hud/archive-along";
import type { ArchivingClient } from "@agent-hud/protocol";
import { useT } from "@agent-hud/ui/format-context";
import { reveal } from "./SessionMotion";
import { card, CardTitle, row, type Theme } from "./SessionTheme";

/** Every client whose sessions Agent HUD reads, by whether it archives them
 * too: as the computer decides it (`archive` with `list`), never a list kept
 * here. */
export function ArchivingAgents({
  agents,
  theme,
}: {
  agents: ArchivingClient[];
  theme: Theme;
}) {
  const t = useT();
  if (agents.length === 0) return null;
  const note = ({ along, waitsFor }: ArchivingClient) => {
    switch (along) {
      case "whenRunning":
        return waitsFor === "session"
          ? t("once a session is open there")
          : t("once open");
      case "needsPlugin":
        return t("needs Agent HUD's plugin");
      default:
        return null;
    }
  };
  const groups = [
    {
      title: t("Archived there too"),
      clients: agents.filter(({ along }) => goesAlong(along)),
    },
    {
      title: t("In Agent HUD only"),
      clients: agents.filter(({ along }) => !goesAlong(along)),
    },
  ].filter((group) => group.clients.length > 0);
  return (
    <Card
      className={reveal}
      style={{ ...card(theme), marginTop: 14, display: "grid", gap: 12 }}
    >
      <CardTitle title={t("Which agents archive too")} theme={theme} />
      {groups.map((group) => (
        <div key={group.title} style={{ display: "grid", gap: 6 }}>
          <strong style={{ fontSize: 12, fontWeight: 500 }}>
            {group.title}
          </strong>
          <div style={{ display: "flex", flexWrap: "wrap", gap: "6px 14px" }}>
            {group.clients.map((client) => (
              <span
                key={client.name}
                style={{ ...row, gap: 5, fontSize: 12, whiteSpace: "nowrap" }}
              >
                <HUDLogo source={client.agent} size={13} light={theme.light} />
                {client.name}
                {note(client) && (
                  <span style={{ color: theme.secondary, fontSize: 11 }}>
                    {note(client)}
                  </span>
                )}
              </span>
            ))}
          </div>
        </div>
      ))}
    </Card>
  );
}
