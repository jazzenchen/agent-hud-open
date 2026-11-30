import { useT } from "@agent-hud/ui/format-context";
import { LinkButton } from "../../SettingsControls";
import { Row } from "../../SettingsPrimitives";
import type { Request, Status } from "./service";
export function Challenge({
  challenge,
  error,
  pending,
  run,
}: {
  challenge: NonNullable<Status["challenge"]>;
  error: string | null;
  pending: boolean;
  run: (request: Request) => Promise<boolean>;
}) {
  const t = useT();
  return (
    <Row
      title={t("Matching code")}
      detail={<code className="text-lg tracking-wider">{challenge.code}</code>}
      subtitle={t(
        "Compare this code with the login card in MausBot, then click Allow there.",
      )}
    >
      {error && (
        <LinkButton
          disabled={pending}
          onClick={() => void run({ action: "check" })}
        >
          {t("Check again")}
        </LinkButton>
      )}
      <LinkButton
        disabled={pending}
        onClick={() => void run({ action: "cancel" })}
      >
        {t("Stop waiting")}
      </LinkButton>
    </Row>
  );
}
