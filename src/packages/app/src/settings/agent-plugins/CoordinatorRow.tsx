import { useState } from "react";
import type { Snapshot } from "@agent-hud/protocol";
import { toast } from "sonner";
import { Row, type SettingsPaneProps } from "../SettingsPrimitives";
import { LinkButton } from "../SettingsControls";

/** An external client is not a native agent session. Only the owner may grant
 * it an expiring, limited identity from the local Settings window. */
export function CoordinatorRow({
  snapshot,
  action,
}: {
  snapshot: Snapshot;
  action: SettingsPaneProps["action"];
}) {
  const [name, setName] = useState("");
  const [selected, setSelected] = useState<string[]>([]);
  const [token, setToken] = useState("");
  const [pending, setPending] = useState(false);
  const sessions = snapshot.sessions.filter((s) => !s.parentId && !s.archived && !s.source.startsWith("custom-") && !s.id.startsWith("custom-"));
  const issue = async () => {
    setPending(true);
    try {
      const response = (await action("coordinator_owner", {
        action: "issue",
        name: name.trim(),
        targets: sessions
          .filter((s) => selected.includes(JSON.stringify([s.source, s.id])))
          .map((s) => ({ id: s.id, source: s.source })),
      })) as { token: string };
      setToken(response.token);
    } catch (failure) {
      toast.error(String(failure));
    } finally {
      setPending(false);
    }
  };
  const revoke = async () => {
    setPending(true);
    try {
      const response = (await action("coordinator_owner", {
        action: "revoke",
      })) as { withdrawal: { withdrawn: number; mayStillRun: number } | null };
      setToken("");
      const result = response.withdrawal;
      toast.success("Coordinator access revoked", {
        description: result
          ? `${result.withdrawn} pending withdrawals confirmed; ${result.mayStillRun} may still run. Work already handed off may continue. No new requests or reply reads.`
          : "Queue cleanup was not confirmed. Previously handed-off work may continue. No new requests or reply reads.",
      });
    } catch (failure) {
      toast.error(String(failure));
    } finally {
      setPending(false);
    }
  };
  return (
    <>
      <Row
        title="External coordinator (experimental)"
        subtitle="Choose sessions an external local assistant can read, queue messages to and receive replies from for 30 minutes. No approval, steering or session creation. Revoking cannot undo work already handed off."
        detail={
          <>
            <input
              aria-label="Coordinator name"
              placeholder="Coordinator name"
              value={name}
              onChange={(event) => setName(event.target.value)}
              maxLength={32}
            />
            {sessions.map((s) => {
              const key = JSON.stringify([s.source, s.id]);
              return (
                <div key={key}>
                  <label>
                    <input
                      type="checkbox"
                      checked={selected.includes(key)}
                      onChange={(event) =>
                        setSelected((old) =>
                          event.target.checked
                            ? [...old, key]
                            : old.filter((id) => id !== key),
                        )
                      }
                    />{" "}
                    {s.source}: {s.title}
                  </label>
                </div>
              );
            })}
            {token && (
              <div>
                <p>
                  Keep this token private. It expires after 30 minutes or when
                  Agent HUD closes.
                </p>
                <input
                  aria-label="Coordinator grant token"
                  type="password"
                  readOnly
                  value={token}
                />
                <LinkButton
                  onClick={() =>
                    void navigator.clipboard
                      .writeText(token)
                      .catch(() => toast.error("Could not copy token"))
                  }
                >
                  Copy token
                </LinkButton>
              </div>
            )}
          </>
        }
      >
        <LinkButton
          disabled={
            pending ||
            !name.trim() ||
            !selected.length ||
            !snapshot.settings.agentMessages
          }
          onClick={() => void issue()}
        >
          Grant selected sessions
        </LinkButton>
        <LinkButton
          tone="destructive"
          disabled={pending}
          onClick={() => void revoke()}
        >
          Revoke
        </LinkButton>
      </Row>
    </>
  );
}
