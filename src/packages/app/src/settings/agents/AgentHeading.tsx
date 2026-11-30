import { ChevronLeft, RefreshCw } from "lucide-react";
import { Button } from "@agent-hud/ui/components/button";
import { useT } from "@agent-hud/ui/format-context";
import { AgentLogo } from "../AgentLogo";
import { LinkButton } from "../SettingsControls";

export function AgentHeading({
  source,
  name,
  note,
  back,
  refresh,
  refreshLabel,
  pending,
}: {
  source: string;
  name: string;
  note?: string;
  back: () => void;
  refresh?: () => void;
  refreshLabel?: string;
  pending?: boolean;
}) {
  const t = useT();
  return (
    <>
      <div className="agents-back">
        <LinkButton onClick={back}>
          <ChevronLeft size={13} />
          {t("Agents")}
        </LinkButton>
      </div>
      <header className="agents-detail-header">
        <AgentLogo source={source} size={24} />
        <div className="agents-detail-title">
          <h2>{name}</h2>
          {note && <p>{note}</p>}
        </div>
        {refresh && (
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={refreshLabel ?? t("Refresh")}
            title={refreshLabel ?? t("Refresh")}
            disabled={pending}
            onClick={refresh}
          >
            <RefreshCw size={14} />
          </Button>
        )}
      </header>
    </>
  );
}
