/* What an agent's row opens under itself on the Talk tab: only what the
 * person decides about talking to this agent, in this order, each only
 * where it has it. What is wrong and how to fix it here; which route it is
 * used through, where it has a choice; what happens when it needs approval
 * and where that is answered, as every agent has it or its own; and the way
 * to all its settings. An agent none of whose apps was found opens one
 * thing: the place to say where its program is. Its quota is the Quota
 * tab's. */
import type { NativeMethod, Snapshot } from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import { LinkButton, Menu } from "../SettingsControls";
import { Card, Footnote, Row } from "../SettingsPrimitives";
import { AgentIssues } from "./AgentIssues";
import { AgentRoute } from "./AgentRoute";
import type { AgentItem, Issue } from "./agent-rows";
import { ClientPath, type SavePath } from "./ClientPath";
import { can, followAll, forAll, ownSwitch, switchForAll } from "./features";
import type { useAgentRows } from "./use-agent-rows";
import { usePerform } from "./use-perform";

const ALL = "all";

export function AgentExpanded({
  t,
  snapshot,
  item,
  issues,
  found,
  save,
  action,
  openAll,
}: {
  t: Translate;
  snapshot: Snapshot;
  item: AgentItem;
  /** What it needs the person for (`pageIssues`). */
  issues: Issue[];
  found: ReturnType<typeof useAgentRows>;
  save: SavePath;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  /** Opens the agent's page of all its settings. */
  openAll: () => void;
}) {
  const { pending, perform } = usePerform();
  const settings = snapshot.settings;
  const source = item.source;
  if (item.standing === "missing")
    return (
      <div className="agents-expanded">
        <Footnote>
          {t(
            "If this program is installed somewhere else, write its full path here.",
          )}
        </Footnote>
        {item.clients
          .filter((client) => client.pathSettable)
          .map((client) => (
            <ClientPath
              key={`${client.id}:${client.kind}`}
              t={t}
              client={client}
              pending={pending}
              save={save}
            />
          ))}
      </div>
    );
  const ids = item.rows.map((row) => row.id);
  const answers = item.rows.some((row) => can(row, "answer"));
  // One feature for this agent: as every agent has it, or its own.
  const choice = (
    feature: "answer" | "autoApprove",
    on: string,
    off: string,
  ) => {
    const own = ownSwitch(settings, feature, ids);
    const all = forAll(settings, feature) ? on : off;
    return (
      <Menu
        label={
          feature === "answer"
            ? t("Answer in the HUD")
            : t("When it needs approval")
        }
        value={own === null ? ALL : own ? "on" : "off"}
        options={[
          [ALL, t("Same as every agent · {{value}}", { value: all })],
          ["on", on],
          ["off", off],
        ]}
        width="auto"
        disabled={pending}
        change={(value) =>
          void perform(async () => {
            const pairs =
              value === ALL
                ? followAll(settings, feature, ids)
                : switchForAll(settings, feature, ids, value === "on");
            for (const [key, list] of pairs)
              await action("set_setting", { key, value: list });
          })
        }
      />
    );
  };
  return (
    <div className="agents-expanded">
      {item.turnEndOnly && (
        <Footnote>
          {t("A message reaches it when one of its turns ends.")}
        </Footnote>
      )}
      <AgentIssues
        t={t}
        issues={issues}
        items={[item]}
        action={action}
        pending={pending}
        checking={found.checking}
        recheck={() => void found.recheck()}
        save={save}
      />
      {source && (
        <AgentRoute
          t={t}
          source={source}
          action={action}
          perform={perform}
          pending={pending}
          footer={
            item.cliFirst &&
            source.route?.choices.some((one) => one.id === "languageServer")
              ? t(
                  "Its command line is used first. With the local language server on, it handles the sessions already in the desktop app.",
                )
              : undefined
          }
        />
      )}
      {answers && (
        <Card>
          <Row title={t("When it needs approval")}>
            {choice(
              "autoApprove",
              t("Allow automatically"),
              t("Ask every time"),
            )}
          </Row>
          <Row title={t("Answer in the HUD and on your phone")}>
            {choice("answer", t("On"), t("Off"))}
          </Row>
        </Card>
      )}
      <div>
        <LinkButton onClick={openAll}>{t("All settings")}</LinkButton>
      </div>
    </div>
  );
}

/** Whether something was set for this agent alone that the row should mark:
 * its approvals or where they are answered. */
export function setApart(snapshot: Snapshot, item: AgentItem) {
  const ids = item.rows.map((row) => row.id);
  return (["answer", "autoApprove"] as const).some(
    (feature) => ownSwitch(snapshot.settings, feature, ids) !== null,
  );
}
