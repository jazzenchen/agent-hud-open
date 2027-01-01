/* Settings → Agents: what holds for every agent at the top (approvals, how
 * long a request waits, messages between agents), then the agents, a row
 * each with its state, its quota in a few words and its switch, and the
 * chosen agent's own page: what Agent HUD can do with it and what it
 * added to it, then messages (its source, switches and approvals), then its
 * quota (where it is read from, its accounts and what the panel shows of
 * them).
 * The check at launch says in a line whether everything Agent HUD adds to
 * the agents is in place. */
import type { NativeMethod, PanelLayout, Snapshot } from "@agent-hud/protocol";
import { Fragment, useEffect, useState } from "react";
import { useT } from "@agent-hud/ui/format-context";
import { AgentMessagesRow } from "../agent-plugins/AgentMessagesRow";
import { usePerform } from "../agents/use-perform";
import { Menu, Segments } from "../SettingsControls";
import { Collapsible, Notice, Page, Row, Section } from "../SettingsPrimitives";
import { CustomAgentReports } from "./CustomAgentReports";
import { GeminiAccess } from "./GeminiAccess";
import {
  agentItems,
  brandOn,
  brandProblem,
  brandQuotas,
  fittingSources,
  quotaOnly,
  switchIds,
} from "./agent-items";
import { BrandMessages } from "./BrandMessages";
import { BrandQuota, RefreshButton } from "./BrandQuota";
import { BrandSplit, type BrandListItem } from "./BrandSplit";
import { BrandAbilities } from "./BrandAbilities";
import { BrandFittings, BrandFittingsLine } from "./BrandFittings";
import { useBrandRows } from "./use-brand-rows";
import { useLaunchCheck } from "./use-launch-check";

type Action = (
  method: NativeMethod,
  params?: Record<string, unknown>,
) => Promise<unknown>;

export function AgentsPage({
  snapshot,
  action,
  layout,
  onLayout,
  open,
}: {
  snapshot: Snapshot;
  action: Action;
  /** The selected screen's panel layout, and the way to save it. */
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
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
  const rows = found.rows ?? [];
  const items = agentItems(t, snapshot, layout, rows, launch.check);
  const toggle = (item: BrandListItem, on: boolean) =>
    void perform(async () => {
      const row = rows.find((one) => one.id === item.id);
      if (!row) return;
      for (const id of switchIds(row))
        await action("set_provider", { id, enabled: on });
    });
  // Each brand with something wrong, once; one alone says what, in its
  // own words.
  const problems = rows.flatMap((row) => {
    const problem = [row.id, ...fittingSources(row)]
      .map((source) => brandProblem(launch.check, source))
      .find(Boolean);
    return problem ? [{ ...problem, name: row.name }] : [];
  });
  const reviews = items.filter((item) => item.hookReview);
  const failing = problems.map((problem) => problem.name);
  const only = problems.length === 1 ? problems[0].note : null;
  // Keep explicit disables visible without flagging them as failures.
  const chosenOff = [
    ...new Set(
      (launch.check?.rows ?? [])
        .filter((row) => row.state === "off")
        .flatMap((off) =>
          rows
            .filter(
              (row) =>
                row.id === off.brand || fittingSources(row).has(off.brand),
            )
            .map((row) => row.name),
        ),
    ),
  ];
  const approval = t("When an agent needs approval");
  const above = (
    <>
      <div className="brand-check" role="status">
        <span
          className={`brand-dot is-${
            !launch.check
              ? "gray"
              : failing.length || reviews.length
                ? "orange"
                : "green"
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
                : reviews.length
                  ? t("Review Agent HUD hooks in {{agents}}.", {
                      agents: reviews.map((item) => item.name).join(", "),
                    })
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
          disabled={pending || checking || checked}
          onClick={() =>
            void perform(async () => {
              await Promise.all([launch.again(), found.recheck()]);
              setChecked(true);
            })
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
        <Row anchor="approvals" title={approval}>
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
      </Section>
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
        below={
          snapshot.mode !== "demo" && (
            <CustomAgentReports
              action={action}
              reports={snapshot.customAgentReports}
            />
          )
        }
        pending={pending}
        toggle={toggle}
        switchLabel={(item) => t("Enable {{agent}}", { agent: item.name })}
        headerAction={() => (
          <RefreshButton t={t} refresh={() => action("refresh")} />
        )}
      >
        {(id) => {
          const row = rows.find((one) => one.id === id);
          if (!row) return null;
          const hookReview = items.find((item) => item.id === id)?.hookReview;
          const quotas = brandQuotas(snapshot, layout, row);
          const [quota] = quotas;
          const unsupported = row.supportedOnOs === false;
          return (
            <>
              {unsupported && (
                <Notice>
                  {row.onlyOs
                    ? t(
                        "{{agent}} integration is currently supported on {{os}} only.",
                        { agent: row.name, os: row.onlyOs },
                      )
                    : t(
                        "{{agent}} integration is not supported on this operating system.",
                        { agent: row.name },
                      )}
                </Notice>
              )}
              {/* What Agent HUD can do with it, and what it added to it. */}
              {!unsupported && row.engines.length > 0 && (
                <>
                  {hookReview && <Notice tone="warning">{hookReview}</Notice>}
                  <BrandAbilities
                    t={t}
                    row={row}
                    more={
                      <BrandFittingsLine t={t} row={row} check={launch.check} />
                    }
                  />
                  <BrandFittings
                    t={t}
                    row={row}
                    check={launch.check}
                    fix={launch.fix}
                  />
                </>
              )}
              {row.engines.length > 0 && (
                <>
                  <h3 className="brand-part">{t("Messages")}</h3>
                  {!unsupported && quotaOnly(row, quota) && (
                    <Notice>
                      {t(
                        "A quota or balance can come from another app’s API key. No local client was detected. Check the app or command line below and open a session there.",
                      )}
                    </Notice>
                  )}
                  <BrandMessages
                    t={t}
                    snapshot={snapshot}
                    row={row}
                    action={action}
                    reload={found.reload}
                  />
                </>
              )}
              {row.id === "gemini" &&
                snapshot.connection.platformCapabilities?.os === "macos" &&
                snapshot.mode !== "demo" && (
                  <GeminiAccess
                    enabled={settings.geminiWindowAccess === true}
                    active={brandOn(snapshot, row)}
                    save={(value) => set("geminiWindowAccess", value)}
                  />
                )}
              {!unsupported &&
                row.quota.length > 0 &&
                (row.id !== "gemini" ||
                  settings.geminiWindowAccess === true) && (
                  <>
                    <h3 className="brand-part">{t("Quota")}</h3>
                    {quotas.length ? (
                      quotas.map((item) => (
                        <Fragment key={item.id}>
                          {row.quota.length > 1 && (
                            <h4>
                              {row.engines.find(
                                (engine) => engine.source === item.id,
                              )?.name ?? item.source.name}
                            </h4>
                          )}
                          <BrandQuota
                            t={t}
                            snapshot={snapshot}
                            action={action}
                            item={item}
                            brand={row}
                            layout={layout}
                            onLayout={onLayout}
                          />
                        </Fragment>
                      ))
                    ) : (
                      <Notice>
                        {row.here
                          ? t("Nothing read yet")
                          : t(
                              "Not on this computer, so there is nothing of it to read yet.",
                            )}
                      </Notice>
                    )}
                  </>
                )}
            </>
          );
        }}
      </BrandSplit>
    </Page>
  );
}
