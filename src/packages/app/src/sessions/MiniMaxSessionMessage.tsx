import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { Button } from "@agent-hud/ui/components/button";
import { Card } from "@agent-hud/ui/components/card";
import { useT } from "@agent-hud/ui/format-context";
import type { InspectSendResult, Session } from "@agent-hud/protocol";
import { card, CardTitle, type Theme } from "./SessionTheme";
import { minimaxMessageShown, type SendReadiness } from "./minimax-message";

export function MiniMaxSessionMessage({
  session,
  theme,
}: {
  session: Session;
  theme: Theme;
}) {
  const t = useT();
  const [text, setText] = useState("");
  const [pending, setPending] = useState(false);
  const [note, setNote] = useState("");
  const [readiness, setReadiness] = useState<SendReadiness | null>(null);
  const sending = useRef(false);
  useEffect(() => {
    let live = true;
    void invoke<SendReadiness>("inspect_request", {
      method: "minimax_send_ready",
      params: {},
    })
      .then((status) => {
        if (live) setReadiness(status);
      })
      .catch(() => {
        if (live) setReadiness({ ready: false, note: null });
      });
    return () => {
      live = false;
    };
  }, []);
  if (!isTauri() || !minimaxMessageShown(readiness)) return null;
  const busy = session.state !== "idle";
  const label = t("Message a session");
  const send = async () => {
    if (!text.trim() || busy || sending.current) return;
    sending.current = true;
    setPending(true);
    setNote("");
    try {
      const result = await invoke<InspectSendResult>("inspect_request", {
        method: "send_minimax_text",
        params: { sessionId: session.id, text },
      });
      if (result.state === "started" || result.state === "taken") {
        setText("");
        setNote(t("Sent"));
      } else if (result.state === "uncertain") {
        setNote(t("The client may have taken it; it was not confirmed"));
      } else {
        setNote(t(result.reason || "Message not sent"));
      }
    } catch (error) {
      setNote(String(error));
    } finally {
      sending.current = false;
      setPending(false);
    }
  };
  return (
    <Card style={card(theme)}>
      <CardTitle title={label} theme={theme} />
      <textarea
        aria-label={label}
        rows={3}
        value={text}
        onChange={(event) => setText(event.target.value)}
        disabled={pending}
        style={{
          width: "100%",
          border: `1px solid ${theme.divider}`,
          borderRadius: 8,
          background: "transparent",
          color: "inherit",
          resize: "vertical",
          padding: 8,
        }}
      />
      <div
        style={{ display: "flex", alignItems: "center", gap: 8, marginTop: 8 }}
      >
        <Button
          size="sm"
          disabled={!text.trim() || busy || pending}
          onClick={() => void send()}
        >
          {t("Send")}
        </Button>
        <span role="status" style={{ color: theme.secondary, fontSize: 12 }}>
          {pending
            ? t("Sending…")
            : note ||
              (busy ? t("Wait until the MiniMax Code session is idle.") : "")}
        </span>
      </div>
    </Card>
  );
}
