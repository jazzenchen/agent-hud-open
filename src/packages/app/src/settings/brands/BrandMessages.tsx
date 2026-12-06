/* One agent's page under Messages: what needs the person, its engines
 * (each form of it found on this computer, with its path), its switches
 * where its vendor does not allow a way by default, how its approvals are
 * handled, and, to read only, what Agent HUD added to it. */
import type {
  BrandCan,
  BrandReceipt,
  BrandRow,
  LaunchCheck,
  NativeMethod,
  Snapshot,
} from "@agent-hud/protocol";
import {
  listSeparator,
  snapshotLanguage,
  type Translate,
} from "@agent-hud/ui/format";
import type { AgentClient } from "../agents/agent-rows";
import { ClientLine } from "../agents/ClientLine";
import { followAll, forAll, ownSwitch, switchForAll } from "../agents/features";
import { usePerform } from "../agents/use-perform";
import { Menu, ToggleRow } from "../SettingsControls";
import { Footnote, Notice, Row, Section } from "../SettingsPrimitives";
import { ClaudePlugin } from "./ClaudePlugin";
import { failedFittings } from "./MessagesPage";

const ALL = "all";

function canName(t: Translate, can: BrandCan) {
  return {
    status: t("Show what its sessions are doing"),
    start: t("Start a session"),
    idle: t("Message a session"),
    turnEnd: t("Message a session when its turn ends"),
    answer: t("Answer approvals"),
    steer: t("Message a turn in progress"),
    stop: t("Stop a turn"),
    model: t("Choose the model for a message"),
    startModel: t("Choose the model for a new session"),
  }[can];
}

/** Why a thing does not go now, where the person can change that. */
function blocked(t: Translate, receipt: BrandReceipt) {
  const why = (state: string) =>
    receipt.passed.some((passed) => passed.why === state);
  if (receipt.reason === "off") return t("Turn on its switch below first");
  if (receipt.reason !== "nothingReady") return null;
  return why("tooOld")
    ? t("Needs a newer version")
    : why("absent")
      ? t("Needs an app that is not installed")
      : null;
}

export function fittingName(t: Translate, fitting: string) {
  const names: Record<string, string> = {
    hooks: t("Hooks"),
    plugin: t("Agent HUD plugin"),
    observer: t("Agent HUD observer"),
    tools: t("HUD tools"),
  };
  return names[fitting] ?? fitting;
}

export function BrandMessages({
  t,
  snapshot,
  row,
  check,
  action,
  reload,
}: {
  t: Translate;
  snapshot: Snapshot;
  row: BrandRow;
  check: LaunchCheck | null;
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
  const failed = failedFittings(check, row.id);
  // The things that do not go now for a reason the person can change,
  // each once.
  const stuck = new Map<string, string>();
  for (const ability of row.abilities) {
    const why = ability.receipt.means ? null : blocked(t, ability.receipt);
    const others = row.abilities.some(
      (one) => one.can === ability.can && one.receipt.means,
    );
    if (why && !others) stuck.set(canName(t, ability.can), why);
  }
  const answers = row.abilities.some((ability) => ability.can === "answer");
  const own = ownSwitch(settings, "autoApprove", ids);
  const all = forAll(settings, "autoApprove")
    ? t("Allow automatically")
    : t("Ask every time");
  // What the launch check found there; what it could not add is said at
  // the page's top.
  const inPlace = row.here
    ? row.fittings.filter((fitting) =>
        (check?.rows ?? []).some(
          (one) =>
            one.brand === row.id &&
            one.fitting === fitting &&
            one.state !== "failed",
        ),
      )
    : [];
  return (
    <>
      {error && <Notice tone="error">{error}</Notice>}
      {failed.map((one) => (
        <Notice key={one.fitting} tone="warning">
          {t("{{what}}: {{why}}", {
            what: fittingName(t, one.fitting),
            why: one.note ?? t("Not added"),
          })}
        </Notice>
      ))}
      {row.here &&
        [...stuck].map(([what, why]) => (
          <Notice key={what}>{t("{{what}}: {{why}}", { what, why })}</Notice>
        ))}
      {row.here && row.acp && !row.acp.ready && (
        <Notice tone="warning">{row.acp.helper ?? row.acp.server}</Notice>
      )}
      <Section title={t("Engines")}>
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
      {row.id === "claude" && row.here && <ClaudePlugin t={t} />}
      {(row.switches.length > 0 || row.agents) && (
        <Section>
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
      {inPlace.length > 0 && (
        <div className="brand-fittings" role="status">
          <span className="brand-dot is-green" />
          {t("In place: {{things}}.", {
            things: inPlace
              .map((fitting) => fittingName(t, fitting))
              .join(listSeparator(snapshotLanguage(snapshot))),
          })}
        </div>
      )}
    </>
  );
}
