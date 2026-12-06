/* Settings → Agents → Messages: what holds for every agent at the top
 * (approvals, how long a request waits, messages between agents), then the
 * agents, a row each with its switch, and the chosen agent's own page. The
 * check at launch says in a line whether everything Agent HUD adds to the
 * agents is in place. */
import type {
  BrandRow,
  LaunchCheck,
  NativeMethod,
  Snapshot,
} from "@agent-hud/protocol";
import { useEffect, useState } from "react";
import { useT } from "@agent-hud/ui/format-context";
import { AgentMessagesRow } from "../agent-plugins/AgentMessagesRow";
import { usePerform } from "../agents/use-perform";
import { Menu, Segments, SmallButton, ToggleRow } from "../SettingsControls";
import { Collapsible, Notice, Page, Row, Section } from "../SettingsPrimitives";
import { BrandMessages } from "./BrandMessages";
import { BrandSplit, type BrandListItem } from "./BrandSplit";
import { useBrandRows } from "./use-brand-rows";
import { useLaunchCheck } from "./use-launch-check";

type Action = (
  method: NativeMethod,
  params?: Record<string, unknown>,
) => Promise<unknown>;

/** Whether any of a brand's engines is on. */
export function brandOn(snapshot: Snapshot, row: BrandRow) {
  const ids = row.engines.map((engine) => engine.id);
  const clients = (snapshot.clients ?? []).filter((one) =>
    ids.includes(one.id),
  );
  return clients.length ? clients.some((one) => one.enabled) : true;
}

/** What is wrong with a brand's fittings, in the one row its page shows:
 * none where everything is in place. A thing the person turned off or
 * took out is their choice, not a problem, so the check leaves it out of
 * `brands`; an older check without `brands` is read by its failures. */
export function brandProblem(check: LaunchCheck | null, brand: string) {
  if (check?.brands)
    return check.brands.find((row) => row.brand === brand) ?? null;
  return (
    (check?.rows ?? []).find(
      (row) => row.brand === brand && row.state === "failed",
    ) ?? null
  );
}

export function MessagesPage({
  snapshot,
  action,
  open,
}: {
  snapshot: Snapshot;
  action: Action;
  /** The agent whose page a link opened. */
  open?: string | null;
}) {
  const t = useT();
  const found = useBrandRows(snapshot, action);
  const launch = useLaunchCheck();
  const { pending, error, perform } = usePerform();
  // The check was run again by hand and is done: said for a moment.
  const [checked, setChecked] = useState(false);
  useEffect(() => {
    if (!checked) return;
    const timer = setTimeout(() => setChecked(false), 3000);
    return () => clearTimeout(timer);
  }, [checked]);
  const checking = launch.running || found.checking;
  const settings = snapshot.settings;
  const set = (key: string, value: unknown) =>
    action("set_setting", { key, value });
  // An agent with no engine has nothing here: only its quota is read, and
  // that is on the Quota page.
  const rows = (found.rows ?? []).filter((row) => row.engines.length > 0);
  const items: BrandListItem[] = rows.map((row) => {
    const on = brandOn(snapshot, row);
    const failed = brandProblem(launch.check, row.id) !== null;
    return {
      id: row.id,
      name: row.name,
      absent: !row.here,
      on: row.here ? on : undefined,
      dot: !row.here || !on ? "gray" : failed ? "orange" : "green",
      dotLabel: !row.here
        ? t("Not installed")
        : !on
          ? t("Off")
          : failed
            ? t("Needs attention")
            : t("Ready"),
    };
  });
  const toggle = (item: BrandListItem, on: boolean) =>
    void perform(async () => {
      const row = rows.find((one) => one.id === item.id);
      for (const engine of row?.engines ?? [])
        await action("set_provider", { id: engine.id, enabled: on });
    });
  // Each brand with something wrong, once; one alone says what, in its
  // own words.
  const problems = rows.flatMap((row) => {
    const problem = brandProblem(launch.check, row.id);
    return problem ? [problem] : [];
  });
  const failing = problems.map((problem) => problem.name);
  const only = problems.length === 1 ? problems[0].note : null;
  // Things the person turned off or took out are their choice, not a
  // problem: the line stays green but does not call everything in place.
  const chosenOff = [
    ...new Set(
      (launch.check?.rows ?? [])
        .filter((row) => row.state === "off" || row.state === "removed")
        .filter((row) => rows.some((one) => one.id === row.brand))
        .map((row) => row.name),
    ),
  ];
  const approval = t("When an agent needs approval");
  const above = (
    <>
      <div className="brand-check" role="status">
        <span
          className={`brand-dot is-${
            !launch.check ? "gray" : failing.length ? "orange" : "green"
          }`}
        />
        <span>
          {!launch.check
            ? t("Checking what Agent HUD adds to your agents…")
            : only
              ? t("Launch check: {{what}}", { what: only })
              : failing.length
                ? t(
                    "Launch check: something could not be added to {{agents}}.",
                    {
                      agents: failing.join(", "),
                    },
                  )
                : chosenOff.length
                  ? t(
                      "Launch check: nothing to fix. Some of it is turned off in {{agents}}.",
                      { agents: chosenOff.join(", ") },
                    )
                  : t(
                      "Launch check: everything Agent HUD adds to your agents is in place.",
                    )}
        </span>
        <button
          type="button"
          className="settings-link"
          disabled={checking || checked}
          onClick={() =>
            void Promise.all([launch.again(), found.recheck()]).finally(() =>
              setChecked(true),
            )
          }
        >
          {checking
            ? t("Checking…")
            : checked
              ? t("Checked just now")
              : t("Check again")}
        </button>
      </div>
      {error && <Notice tone="error">{error}</Notice>}
      <Section>
        <Row title={approval}>
          <Segments
            label={approval}
            value={settings.autoApprove === true ? "auto" : "ask"}
            options={[
              ["ask", t("Ask every time")],
              ["auto", t("Allow automatically")],
            ]}
            disabled={pending}
            change={(value) =>
              void perform(() => set("autoApprove", value === "auto"))
            }
          />
        </Row>
        <Row
          title={t("Wait for an answer")}
          subtitle={t("Then the request goes back to the client.")}
        >
          <Menu
            label={t("Wait for an answer")}
            value={String(settings.approvalWaitMinutes ?? 10)}
            options={[1, 3, 5, 10, 30, 60].map((minutes) => [
              String(minutes),
              t("{{count}} minutes", { count: minutes }),
            ])}
            disabled={pending}
            change={(value) =>
              void perform(() => set("approvalWaitMinutes", Number(value)))
            }
          />
        </Row>
        <ToggleRow
          title={t("Sessions Agent HUD starts ask before they act")}
          checked={settings.startsAsk !== false}
          disabled={pending}
          change={(on) => void perform(() => set("startsAsk", on))}
        />
      </Section>
      {settings.agentMessagesEarlier === "off" && (
        <Notice
          action={
            <SmallButton
              variant="default"
              disabled={pending}
              onClick={() =>
                void perform(() =>
                  action("set_agent_switch", {
                    id: "agentMessages.open",
                    on: true,
                  }),
                )
              }
            >
              {t("Turn on")}
            </SmallButton>
          }
        >
          {t(
            "Messages between agents were off before this update and are still off.",
          )}
        </Notice>
      )}
      <Collapsible title={t("Messages between agents")}>
        <AgentMessagesRow snapshot={snapshot} action={action} t={t} />
      </Collapsible>
    </>
  );
  return (
    <Page>
      <BrandSplit
        items={items}
        loading={found.loading}
        first={open}
        above={above}
        pending={pending}
        toggle={toggle}
        switchLabel={(item) => t("Enable {{agent}}", { agent: item.name })}
      >
        {(id) => {
          const row = rows.find((one) => one.id === id);
          return row ? (
            <BrandMessages
              key={id}
              t={t}
              snapshot={snapshot}
              row={row}
              check={launch.check}
              fix={launch.fix}
              action={action}
              reload={found.reload}
            />
          ) : null;
        }}
      </BrandSplit>
    </Page>
  );
}
