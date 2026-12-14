import { useT } from "@agent-hud/ui/format-context";
import { useState } from "react";
import type { Approval, RequestDecision } from "@agent-hud/protocol";
import { PermissionArchiveCard } from "./permissions/PermissionArchiveCard";
import { PermissionPlanCard } from "./permissions/PermissionPlanCard";
import { PermissionQuestionCard } from "./permissions/PermissionQuestionCard";
import { PermissionToolCard } from "./permissions/PermissionToolCard";
import { useGround } from "./ground";
import { alertText } from "./tokens";
import { cardColumn } from "./card-column";

export interface RequestActionsProps {
  request: Approval;
  onDecision?: (decision: RequestDecision) => void | Promise<void>;
  /** Settings, on a page such as "agents/claude". */
  onOpenSettings?: (page: string) => void;
  light?: boolean;
}

/**
 * Mirrors PermissionAlertViews.swift, PermissionPlanViews.swift, and PermissionQuestionViews.swift.
 * Preserves native capabilities and exact answer keys.
 */
export function RequestActions({
  request,
  onDecision,
  onOpenSettings,
  light = false,
}: RequestActionsProps) {
  const t = useT();
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const ground = useGround(light);
  const errorColor = ground.seeThrough
    ? alertText("warning", ground)
    : "#e9a16d";

  const answer = async (decision: RequestDecision) => {
    if (!onDecision || pending) return;
    setPending(true);
    setError(null);
    try {
      await onDecision(decision);
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setPending(false);
    }
  };

  const disabled = !onDecision || pending || Boolean(request.answered);
  const isQuestion = request.kind === "question";
  const isPlan = request.kind === "plan";

  return (
    <div
      className="hud-request-actions"
      data-request-id={request.id}
      style={{ ...cardColumn(9), fontSize: 12 }}
    >
      {request.archive ? (
        <PermissionArchiveCard
          title={request.title}
          proposal={request.archive}
          disabled={disabled}
          pending={pending}
          light={light}
          answer={answer}
        />
      ) : isQuestion ? (
        <PermissionQuestionCard
          request={request}
          disabled={disabled}
          pending={pending}
          light={light}
          answer={answer}
          openSettings={onOpenSettings}
        />
      ) : isPlan ? (
        <PermissionPlanCard
          request={request}
          disabled={disabled}
          light={light}
          answer={answer}
        />
      ) : (
        <PermissionToolCard
          request={request}
          disabled={disabled}
          pending={pending}
          light={light}
          answer={answer}
        />
      )}
      {!onDecision && (
        <p style={{ margin: 0, fontSize: 11, opacity: 0.6 }}>
          {t("Approval delivery is not connected.")}
        </p>
      )}
      {error && (
        <p
          role="alert"
          style={{
            margin: 0,
            color: errorColor,
            fontSize: 11,
            lineHeight: 1.4,
          }}
        >
          {error}
        </p>
      )}
    </div>
  );
}
export default RequestActions;
