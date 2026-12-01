import { useMemo } from "react";
import type { Session, Snapshot } from "@agent-hud/protocol";
import { useT } from "@agent-hud/ui/format-context";
import { usePanelServices } from "../PanelContext";
import { useGround } from "../ground";
import { noButtonChrome, palette, SOURCE_PANEL, tabular } from "./theme";

function sessionTimestamp(session: Session): number {
  const raw = session.lastMessageAt ?? session.updatedAt;
  const parsed = raw ? Date.parse(raw) : Number.NaN;
  return Number.isFinite(parsed) ? parsed : 0;
}

/** Status row for Gemini Web in the hover panel: Gemini's web client exposes
 * no live quota API, so the block surfaces Chrome bridge readiness and the
 * newest tracked conversation instead of a blank "--" quota line. */
export function GeminiWebRow({
  snapshot,
  light,
}: {
  snapshot: Snapshot;
  light: boolean;
}) {
  const t = useT();
  const services = usePanelServices();
  const colors = palette(useGround(light));

  const provider = useMemo(
    () => snapshot.providers.find((item) => item.id === "gemini-web"),
    [snapshot.providers],
  );
  const sessions = useMemo(
    () =>
      snapshot.sessions
        .filter((session) => session.source === "gemini-web")
        .sort((a, b) => sessionTimestamp(b) - sessionTimestamp(a)),
    [snapshot.sessions],
  );
  const running = sessions.find((session) => session.state === "running");
  const latest = running ?? sessions[0] ?? null;
  const installed = Boolean(provider?.detected);

  const dotColor = running
    ? colors.warning
    : installed || sessions.length > 0
      ? colors.ok
      : colors.tertiary;
  const statusText = running
    ? t("Answering…")
    : sessions.length > 0
      ? t("Connected")
      : installed
        ? t("Ready")
        : t("Not installed");
  const statusColor = running
    ? colors.warningText
    : installed || sessions.length > 0
      ? colors.okText
      : colors.secondary;
  const activeGlow = Boolean(running || installed || sessions.length > 0);
  const latestModel =
    latest?.modelName ||
    (latest?.model && latest.model !== "gemini-web"
      ? latest.model
      : "gemini.google.com");
  const canOpenLatest = Boolean(latest && services?.openSession);

  return (
    <div
      className="hud-gemini-web-status"
      style={{
        display: "flex",
        flexDirection: "column",
        gap: 6,
      }}
    >
      <div
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 8,
          minHeight: 20,
          fontSize: SOURCE_PANEL.rowSize,
        }}
      >
        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: 8,
            minWidth: 0,
          }}
        >
          <span
            aria-hidden
            style={{
              width: SOURCE_PANEL.marker,
              height: SOURCE_PANEL.marker,
              borderRadius: "50%",
              flexShrink: 0,
              background: dotColor,
              boxShadow: activeGlow ? `0 0 6px ${dotColor}66` : undefined,
            }}
          />
          <span
            style={{
              color: colors.text,
              fontWeight: 500,
              whiteSpace: "nowrap",
            }}
          >
            {t("Web bridge")}
          </span>
        </div>
        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: 6,
            minWidth: 0,
            fontSize: SOURCE_PANEL.detailSize,
            ...tabular,
          }}
        >
          <span style={{ color: statusColor, fontWeight: 500 }}>
            {statusText}
          </span>
          {sessions.length > 0 ? (
            <span style={{ color: colors.secondary, whiteSpace: "nowrap" }}>
              {"· "}
              {t("{{count}} sessions", { count: sessions.length })}
            </span>
          ) : installed ? (
            <span style={{ color: colors.secondary, whiteSpace: "nowrap" }}>
              · gemini.google.com
            </span>
          ) : services?.openSettingsPage ? (
            <button
              type="button"
              onClick={() => services.openSettingsPage?.("agents/gemini-web")}
              style={{
                ...noButtonChrome,
                color: colors.accent,
                cursor: "pointer",
                fontWeight: 500,
              }}
            >
              {t("Setup guide")}
            </button>
          ) : null}
        </div>
      </div>
      {latest &&
        (canOpenLatest ? (
          <button
            type="button"
            onClick={() => void services?.openSession?.(latest)}
            title={latest.title || t("Untitled session")}
            style={{
              ...noButtonChrome,
              width: "100%",
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 10,
              paddingLeft: SOURCE_PANEL.marker + 8,
              fontSize: SOURCE_PANEL.detailSize,
              color: colors.secondary,
              cursor: "pointer",
            }}
          >
            <span
              style={{
                minWidth: 0,
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
              }}
            >
              {latest.title || t("Untitled session")}
            </span>
            <span
              style={{
                flexShrink: 0,
                color: colors.tertiary,
                whiteSpace: "nowrap",
              }}
            >
              {latestModel} ↗
            </span>
          </button>
        ) : (
          <div
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 10,
              paddingLeft: SOURCE_PANEL.marker + 8,
              fontSize: SOURCE_PANEL.detailSize,
              color: colors.secondary,
            }}
          >
            <span
              style={{
                minWidth: 0,
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
              }}
            >
              {latest.title || t("Untitled session")}
            </span>
            <span
              style={{
                flexShrink: 0,
                color: colors.tertiary,
                whiteSpace: "nowrap",
              }}
            >
              {latestModel}
            </span>
          </div>
        ))}
    </div>
  );
}
