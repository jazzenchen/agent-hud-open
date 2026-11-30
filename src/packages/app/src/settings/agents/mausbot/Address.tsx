import { Input } from "@agent-hud/ui/components/input";
import { useT } from "@agent-hud/ui/format-context";
import { LinkButton } from "../../SettingsControls";
import { Row } from "../../SettingsPrimitives";

export function Address({
  address,
  detail,
  editable,
  waiting,
  connected,
  finding,
  pending,
  find,
  change,
}: {
  address: string;
  detail?: string;
  editable: boolean;
  waiting: boolean;
  connected: boolean;
  finding: boolean;
  pending: boolean;
  find: () => void;
  change: (value: string) => void;
}) {
  const t = useT();
  const label = t("Local MausBot address");
  return (
    <Row
      title={label}
      detail={detail}
      below={
        editable && (
          <Input
            aria-label={label}
            value={address}
            autoComplete="off"
            spellCheck={false}
            disabled={pending}
            onChange={(event) => change(event.target.value)}
          />
        )
      }
    >
      {!waiting && (
        <LinkButton disabled={finding || !address.trim()} onClick={find}>
          {t(connected ? "Refresh" : "Find local bots")}
        </LinkButton>
      )}
    </Row>
  );
}
