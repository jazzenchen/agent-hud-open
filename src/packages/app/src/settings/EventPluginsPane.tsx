import { useEffect, useState } from "react";
import manifest from "../../../../../examples/plugins/turn-log/plugin.json?raw";
import script from "../../../../../examples/plugins/turn-log/record.py?raw";
import { Puzzle } from "lucide-react";
import { useT } from "@agent-hud/ui/format-context";
import {
  Page,
  Section,
  Row,
  MoreRows,
  Notice,
  Pill,
  type SettingsPaneProps,
} from "./SettingsPrimitives";
import { SmallButton, ToggleRow } from "./SettingsControls";

type Plugin = {
  name: string;
  enabled: boolean;
  configured: boolean;
} & (
  | { valid: false }
  | {
      valid: true;
      revision: string;
      requiresContent: boolean;
      targets: string[];
      events: string[];
      selected: string[];
    }
);

type Edit = { name: string; events: string[]; content: boolean };
type Change =
  | (Edit & { enabled: true; revision: string })
  | { name: string; enabled: false };

export function EventPluginsPane({
  action,
}: Pick<SettingsPaneProps, "action">) {
  const t = useT();
  const [rows, setRows] = useState<Plugin[]>([]);
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState("");
  const [edit, setEdit] = useState<Edit | null>(null);

  async function load(change?: Change) {
    setBusy(true);
    setError("");
    try {
      const result = await action("standard_plugins", change ? { change } : {});
      if (!Array.isArray(result)) throw new Error("standard_plugins");
      setRows(result);
      setEdit(null);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }
  useEffect(() => {
    void load();
  }, [action]);
  return (
    <Page>
      <Section
        plain
        title={t("Custom plugins")}
        subtitle={t(
          "Run a script or send a webhook when an agent finishes a turn. Plugins can observe events but cannot approve requests.",
        )}
        action={
          <SmallButton disabled={busy} onClick={() => void load()}>
            {t("Refresh")}
          </SmallButton>
        }
      >
        <Notice tone="warning">
          {t(
            "Only enable trusted plugins. Commands run with your account permissions. Webhooks send data to the listed sites.",
          )}
        </Notice>
      </Section>
      {error && <Notice tone="error">{error}</Notice>}
      <Section>
        <Row
          title={
            rows.length || busy || error
              ? t("Choose which events each plugin receives.")
              : t("No event plugins found")
          }
          subtitle={t("Add a plugin folder here, then refresh.")}
          detail={
            <code className="configuration-text">~/.agent-hud/plugins/</code>
          }
          below={
            <span className="settings-row-subtitle">
              {t("Refresh")} → {t("Choose events")} → {t("Enable")}
            </span>
          }
        />
        <MoreRows label={t("Example · Log completed turns with Python 3")}>
          <Row
            title="1 · ~/.agent-hud/plugins/turn-log/"
            subtitle={t(
              "Create this folder and save the two files below. On macOS or Linux, make record.py executable.",
            )}
            detail={
              <code className="configuration-text">
                chmod +x ~/.agent-hud/plugins/turn-log/record.py
              </code>
            }
          />
          <Row
            title="plugin.json"
            detail={
              <code className="configuration-text">{manifest.trimEnd()}</code>
            }
          />
          <Row
            title="record.py"
            detail={
              <code className="configuration-text">{script.trimEnd()}</code>
            }
          />
          <Row
            title="2 · session.turn.completed"
            subtitle={t(
              "Refresh, select only this event for turn-log and enable it. This example needs no access to prompts or replies.",
            )}
          />
          <Row
            title="3 · turns.log"
            subtitle={t(
              "Finish a turn in a connected agent, then check the log in the plugin folder.",
            )}
            detail={
              <code className="configuration-text">
                tail ~/.agent-hud/plugins/turn-log/turns.log
              </code>
            }
          />
        </MoreRows>
      </Section>
      {rows.map((plugin) => {
        const { name, enabled, configured } = plugin;
        const draft = edit?.name === name ? edit : null;
        const current = plugin.valid && enabled && plugin.selected.length > 0;
        const revoke =
          current && plugin.requiresContent && draft && !draft.content;
        const detail = plugin.valid ? plugin.targets.join(" · ") : undefined;
        return (
          <Section key={name}>
            <Row
              icon={<Puzzle size={16} />}
              title={name}
              tag={
                <Pill tone={enabled ? "green" : "gray"} dot>
                  {enabled ? t("On") : t("Off")}
                </Pill>
              }
              subtitle={detail}
              detail={
                !plugin.valid
                  ? t("Check the plugin manifest and its destinations.")
                  : enabled && !current
                    ? t("Plugin changed. Review it again.")
                    : [
                        plugin.requiresContent
                          ? t("Requires content access")
                          : t("Metadata only"),
                        plugin.selected.length + " / " + plugin.events.length,
                      ].join(" · ")
              }
            >
              {(enabled || configured) && !draft && (
                <SmallButton
                  disabled={busy}
                  onClick={() => void load({ name, enabled: false })}
                >
                  {t("Disable and revoke")}
                </SmallButton>
              )}
              {plugin.valid && !draft && (
                <SmallButton
                  disabled={busy || !!edit}
                  onClick={() =>
                    setEdit({
                      name,
                      events: current ? plugin.selected : plugin.events,
                      content: current && plugin.requiresContent,
                    })
                  }
                >
                  {t("Choose events")}
                </SmallButton>
              )}
            </Row>
            {draft && plugin.valid && (
              <>
                {plugin.requiresContent && (
                  <ToggleRow
                    title={t("Allow content access")}
                    subtitle={t(
                      "Includes prompts, replies, approval details and file changes. Disabling the plugin revokes access.",
                    )}
                    checked={draft.content}
                    disabled={busy}
                    change={(content) => setEdit({ ...draft, content })}
                  />
                )}
                <Row
                  title={t("Choose events")}
                  tag={draft.events.length + " / " + plugin.events.length}
                >
                  <SmallButton
                    disabled={busy}
                    onClick={() => setEdit({ ...draft, events: plugin.events })}
                  >
                    {t("All")}
                  </SmallButton>
                  <SmallButton
                    disabled={busy}
                    onClick={() => setEdit({ ...draft, events: [] })}
                  >
                    {t("None")}
                  </SmallButton>
                </Row>
                {plugin.events.map((event) => (
                  <ToggleRow
                    key={event}
                    title={event}
                    checked={draft.events.includes(event)}
                    disabled={busy}
                    change={(on) =>
                      setEdit({
                        ...draft,
                        events: on
                          ? [...draft.events, event]
                          : draft.events.filter((e) => e !== event),
                      })
                    }
                  />
                ))}
                <Row title={name}>
                  <SmallButton disabled={busy} onClick={() => setEdit(null)}>
                    {t("Cancel")}
                  </SmallButton>
                  <SmallButton
                    variant={revoke ? "destructive" : "default"}
                    disabled={
                      busy ||
                      (!revoke &&
                        (!draft.events.length ||
                          (plugin.requiresContent && !draft.content)))
                    }
                    onClick={() =>
                      void load(
                        revoke
                          ? { name, enabled: false }
                          : {
                              ...draft,
                              enabled: true,
                              revision: plugin.revision,
                            },
                      )
                    }
                  >
                    {revoke
                      ? t("Disable and revoke")
                      : enabled
                        ? t("Save")
                        : t("Enable")}
                  </SmallButton>
                </Row>
              </>
            )}
          </Section>
        );
      })}
    </Page>
  );
}
