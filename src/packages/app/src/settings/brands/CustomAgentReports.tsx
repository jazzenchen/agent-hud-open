import { useEffect, useState } from "react";
import { monthDayTime } from "@agent-hud/ui/format";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import { AgentLogo } from "../AgentLogo";
import { LinkButton } from "../SettingsControls";
import { useOpenSettingsPage } from "../SettingsNavigation";
import { Section, type SettingsPaneProps } from "../SettingsPrimitives";

type Registration = { id: string; name: string };

export function CustomAgentReports({
  action,
  reports,
}: Pick<SettingsPaneProps, "action"> & {
  reports?: Record<string, number>;
}) {
  const t = useT();
  const { calendar, language } = useFormat();
  const open = useOpenSettingsPage();
  const [agents, setAgents] = useState<Registration[]>([]);
  useEffect(() => {
    let current = true;
    // The registry is available in desktop Settings. Report times update
    // with the snapshot, without polling the registry on every event.
    void action("custom_agents").then(
      (rows) => {
        if (current && Array.isArray(rows)) setAgents(rows);
      },
      () => {},
    );
    return () => {
      current = false;
    };
  }, [action]);

  if (!agents.length) return null;
  return (
    <Section
      plain
      title={t("Custom agents")}
      action={
        open && (
          <LinkButton onClick={() => open("experimental/custom-agents")}>
            {t("Manage")}
          </LinkButton>
        )
      }
    >
      <div className="settings-card brand-rows">
        {agents.map(({ id, name }) => {
          const at = reports?.[id];
          return (
            <div key={id} className="brand-row">
              <div className="brand-row-open">
                <span
                  aria-hidden="true"
                  className={`brand-dot is-${at ? "green" : "gray"}`}
                />
                <AgentLogo source={id} size={18} />
                <span className="brand-row-name" title={name}>
                  {name}
                </span>
              </div>
              <span className="brand-row-value">
                {at
                  ? t("Last report {{time}}", {
                      time: monthDayTime(at, calendar, language),
                    })
                  : t("No recent reports")}
              </span>
            </div>
          );
        })}
      </div>
    </Section>
  );
}
