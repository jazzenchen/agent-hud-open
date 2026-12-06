/* One agent's page under Messages: what needs the person, its engines
 * (each form of it found on this computer, with its path), its switches
 * where its vendor does not allow a way by default, how its approvals are
 * handled, and, to read only, what Agent HUD added to it. */
import type {
  BrandRow,
  LaunchCheck,
  NativeMethod,
  Snapshot,
} from "@agent-hud/protocol";
import type { ComponentProps } from "react";
import type { Translate } from "@agent-hud/ui/format";
import type { AgentClient } from "../agents/agent-rows";
import { ClientLine } from "../agents/ClientLine";
import { followAll, forAll, ownSwitch, switchForAll } from "../agents/features";
import { usePerform } from "../agents/use-perform";
import { Menu, Segments, ToggleRow } from "../SettingsControls";
import { Footnote, Notice, Row, Section } from "../SettingsPrimitives";
import { BrandAbilities, choiceName, SWITCHES } from "./BrandAbilities";
import { BrandFittings } from "./BrandFittings";

const ALL = "all";

export function BrandMessages({
  t,
  snapshot,
  row,
  check,
  fix,
  action,
  reload,
}: {
  t: Translate;
  snapshot: Snapshot;
  row: BrandRow;
  check: LaunchCheck | null;
  fix: ComponentProps<typeof BrandFittings>["fix"];
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  reload: () => Promise<void>;
}) {
  const { pending, error, perform } = usePerform();
  const settings = snapshot.settings;
  const ids = [...new Set(row.engines.map((engine) => engine.id))];
  const save = (client: AgentClient, path: string | null) =>
    void perform(async () => {
      await action("set_program_path", {
        client: client.id,
        path,
        surface: client.kind === "cli" ? "cli" : "app",
      });
      await reload();
    });
  // Which engines its things may go through, where it has a choice.
  const choices = row.engineChoices ?? [];
  const choice = row.engineChoice ?? "smart";
  const answers = row.abilities.some((ability) => ability.can === "answer");
  const own = ownSwitch(settings, "autoApprove", ids);
  const all = forAll(settings, "autoApprove")
    ? t("Allow automatically")
    : t("Ask every time");
  return (
    <>
      {error && <Notice tone="error">{error}</Notice>}
      <BrandAbilities t={t} row={row} />
      <BrandFittings t={t} row={row} check={check} fix={fix} />
      {row.here && row.acp && !row.acp.ready && (
        <Notice tone="warning">{row.acp.helper ?? row.acp.server}</Notice>
      )}
      <Section
        title={t("Engines")}
        footer={
          choices.length > 0 && choice !== "smart"
            ? // Codex's command line puts a message in Codex's own queue,
              // which its app runs where it has the thread open.
              row.id === "codex" && choice === "cli"
              ? t(
                  "Agent HUD uses only the command line. Messages go in through Codex's queue; if the Codex app has the thread open, it runs them after its current turn.",
                )
              : t(
                  "Agent HUD uses only this engine. What it cannot do is not done another way.",
                )
            : undefined
        }
        action={
          choices.length > 0 && (
            <Segments
              label={t("Engines")}
              value={choice}
              options={choices.map((one) => [one, choiceName(t, one)])}
              disabled={pending}
              change={(value) =>
                void perform(async () => {
                  await action("set_agent_engine", {
                    brand: row.id,
                    choice: value,
                  });
                  await reload();
                })
              }
            />
          )
        }
      >
        {row.engines.map((engine) => (
          <ClientLine
            key={`${engine.id}:${engine.kind}`}
            t={t}
            client={{
              ...engine,
              pathSettable: true,
              installPage: null,
              needsVersion: null,
            }}
            pending={pending}
            save={save}
          />
        ))}
      </Section>
      {(row.switches.length > 0 || row.agents) && (
        <Section anchor={SWITCHES}>
          {[...row.switches, ...(row.agents ? [row.agents] : [])].map((one) => (
            <ToggleRow
              key={one.id}
              title={one.name}
              subtitle={one.line}
              checked={one.on}
              disabled={pending}
              change={(on) =>
                void perform(async () => {
                  await action("set_agent_switch", { id: one.id, on });
                  await reload();
                })
              }
            />
          ))}
        </Section>
      )}
      {answers && row.here && (
        <Section>
          <Row title={t("When it needs approval")}>
            <Menu
              label={t("When it needs approval")}
              value={own === null ? ALL : own ? "on" : "off"}
              options={[
                [ALL, t("Same as every agent · {{value}}", { value: all })],
                ["on", t("Allow automatically")],
                ["off", t("Ask every time")],
              ]}
              width="auto"
              disabled={pending}
              change={(value) =>
                void perform(async () => {
                  const pairs =
                    value === ALL
                      ? followAll(settings, "autoApprove", ids)
                      : switchForAll(
                          settings,
                          "autoApprove",
                          ids,
                          value === "on",
                        );
                  for (const [key, list] of pairs)
                    await action("set_setting", { key, value: list });
                })
              }
            />
          </Row>
        </Section>
      )}
      {row.here && row.startsAsk === "own" && (
        <Footnote>
          {t(
            "A session Agent HUD starts for {{agent}} asks before it acts only where {{agent}}'s own settings say so.",
            { agent: row.name },
          )}
        </Footnote>
      )}
    </>
  );
}
