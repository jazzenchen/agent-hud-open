import { useEffect, useState } from "react";
import { useT } from "@agent-hud/ui/format-context";
import {
  Section,
  Row,
  Notice,
  type SettingsPaneProps,
} from "./SettingsPrimitives";
import { FieldRow } from "./SettingsFields";
import { SmallButton } from "./SettingsControls";

type Agent = { id: string; name: string };
export function CustomAgents({ action }: Pick<SettingsPaneProps, "action">) {
  const t = useT();
  const [agents, setAgents] = useState<(Agent & { example: string })[]>([]);
  const [id, setId] = useState("");
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState("");
  async function load(change?: Agent | { id: string; remove: true }) {
    setBusy(true);
    setError("");
    try {
      const rows = await action("custom_agents", change ? { change } : {});
      if (!Array.isArray(rows)) throw Error("custom_agents");
      setAgents(rows);
      if (change && "name" in change) {
        setId("");
        setName("");
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }
  useEffect(() => {
    void load();
  }, []);
  const valid =
    /^custom-[a-z0-9]+(-[a-z0-9]+)*$/.test(id) &&
    id.length <= 63 &&
    !agents.some((a) => a.id === id) &&
    name.trim() &&
    Array.from(name.trim()).length <= 80;
  return (
    <Section
      title={t("Custom agents")}
      subtitle={t(
        "Manual setup. Register the agent, then configure it to send one JSON event per command via stdin.",
      )}
    >
      {agents.map((a) => (
        <Row
          key={a.id}
          title={a.name}
          subtitle={
            <code className="configuration-text">{`agent-hud hook ${a.id}`}</code>
          }
          detail={
            <details>
              <summary>{t("Terminal example")}</summary>
              <code className="configuration-text">{a.example}</code>
            </details>
          }
        >
          <SmallButton
            disabled={busy}
            onClick={() => void load({ id: a.id, remove: true })}
          >
            {t("Remove")}
          </SmallButton>
        </Row>
      ))}
      <FieldRow
        label={t("Agent ID")}
        value={id}
        placeholder="custom-demo"
        change={setId}
        disabled={busy}
      />
      <FieldRow
        label={t("Name")}
        value={name}
        change={setName}
        disabled={busy}
      />
      {error && <Notice tone="error">{error}</Notice>}
      <Row
        title={t(
          "Use custom- followed by lowercase letters, numbers or hyphens.",
        )}
      >
        <SmallButton
          disabled={busy || !valid}
          onClick={() => void load({ id, name: name.trim() })}
        >
          {t("Add")}
        </SmallButton>
      </Row>
    </Section>
  );
}
