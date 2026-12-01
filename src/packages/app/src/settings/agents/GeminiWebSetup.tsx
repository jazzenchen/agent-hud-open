/* Setup guide, one-click native bridge installer, and sanitized copyable
 * templates for Gemini Web on its own Settings → Agents page, so new users
 * downloading the packaged app can set up Gemini Web without cloning source. */
import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { Check } from "lucide-react";
import type { Translate } from "@agent-hud/ui/format";
import {
  Card,
  MoreRows,
  Notice,
  Pill,
  Row,
  Section,
} from "../SettingsPrimitives";
import { LinkButton, SmallButton } from "../SettingsControls";
import { useBriefly } from "../agent-plugins/use-status";
import {
  AGENT_SETUP_PROMPT,
  BRIDGE_DIR,
  EXTENSION_DIR,
  GEMINI_GEM_INSTRUCTIONS,
  GEMINI_WEB_URL,
} from "./gemini-web-guide";

interface GeminiWebStatus {
  installed: boolean;
  bundled: boolean;
  nodeFound: boolean;
  extensionDir: string;
  installerPath: string | null;
}

function CopyButton({
  text,
  label,
  t,
}: {
  text: string;
  label: string;
  t: Translate;
}) {
  const [copied, setCopied] = useBriefly<true>(2000);
  return (
    <SmallButton
      onClick={() =>
        void navigator.clipboard
          ?.writeText(text)
          .then(() => setCopied(true))
          .catch(() => {})
      }
    >
      {copied ? (
        <>
          <Check size={13} aria-hidden />
          {t("Copied")}
        </>
      ) : (
        label
      )}
    </SmallButton>
  );
}

export function GeminiWebSetup({
  t,
  detected,
  onRefresh,
}: {
  t: Translate;
  detected: boolean;
  onRefresh?: () => Promise<unknown>;
}) {
  const native = isTauri();
  const [status, setStatus] = useState<GeminiWebStatus | null>(null);
  const [busy, setBusy] = useState<"install" | "uninstall" | "open" | null>(
    null,
  );
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!native) return;
    let alive = true;
    invoke<GeminiWebStatus>("native_gemini_web", { action: "status" }).then(
      (next) => {
        if (alive) setStatus(next);
      },
      () => {},
    );
    return () => {
      alive = false;
    };
  }, [native, detected]);

  const runAction = async (kind: "install" | "uninstall" | "open") => {
    if (!native || busy) return;
    setBusy(kind);
    setError(null);
    const rpc = kind === "open" ? "open_extension" : kind;
    try {
      const next = await invoke<GeminiWebStatus>("native_gemini_web", {
        action: rpc,
      });
      setStatus(next);
      if (kind !== "open") {
        await onRefresh?.();
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(null);
    }
  };

  const installed = status ? status.installed : detected;
  const extensionPath = status?.extensionDir || EXTENSION_DIR;
  const installDisabled =
    !native || busy !== null || (status != null && !status.bundled);

  return (
    <Section
      plain
      title={t("Chrome extension & setup")}
      action={
        <Pill tone={installed ? "green" : "orange"} dot>
          {installed ? t("Installed") : t("Not installed")}
        </Pill>
      }
      footer={t(
        "No personal paths or credentials are included in these templates.",
      )}
    >
      {error && (
        <Notice
          tone="error"
          action={
            <LinkButton onClick={() => setError(null)}>
              {t("Dismiss")}
            </LinkButton>
          }
        >
          {error}
        </Notice>
      )}
      <Card>
        <Row
          title={t("1. Install the native bridge")}
          subtitle={
            installed
              ? t("Bridge and extension are installed in {{path}}.", {
                  path: BRIDGE_DIR,
                })
              : t(
                  "Extracts the bundled Chrome extension to {{path}} and registers Chrome native messaging.",
                  { path: BRIDGE_DIR },
                )
          }
        >
          {installed && native && (
            <LinkButton
              tone="destructive"
              disabled={busy !== null}
              onClick={() => void runAction("uninstall")}
            >
              {busy === "uninstall" ? t("Removing…") : t("Remove")}
            </LinkButton>
          )}
          <SmallButton
            variant={installed ? "outline" : "default"}
            disabled={installDisabled}
            onClick={() => void runAction("install")}
          >
            {busy === "install"
              ? t("Installing…")
              : installed
                ? t("Reinstall")
                : t("Install")}
          </SmallButton>
        </Row>
        <Row
          title={t("2. Load the Chrome extension")}
          subtitle={t(
            "Open chrome://extensions, enable Developer mode, and load {{path}}.",
            { path: EXTENSION_DIR },
          )}
        >
          {native && (
            <SmallButton
              disabled={!installed || busy !== null}
              onClick={() => void runAction("open")}
            >
              {t("Open folder")}
            </SmallButton>
          )}
          <CopyButton text={extensionPath} label={t("Copy path")} t={t} />
        </Row>
        <Row
          title={t("3. Open Gemini Web")}
          subtitle={t(
            "Open gemini.google.com in Chrome. Tip: install it as a Chrome app so Agent HUD reuses one window; click the extension icon to toggle its panel.",
          )}
        >
          <LinkButton href={GEMINI_WEB_URL}>gemini.google.com ↗</LinkButton>
        </Row>
      </Card>
      <Card>
        <Row
          title={t("Set up with an agent")}
          subtitle={t(
            "Paste into Claude Code, Codex, or Antigravity to install the bridge and verify Chrome setup.",
          )}
        >
          <CopyButton
            text={AGENT_SETUP_PROMPT}
            label={t("Copy prompt")}
            t={t}
          />
        </Row>
        <MoreRows label={t("Preview setup prompt")}>
          <pre className="settings-code-block">{AGENT_SETUP_PROMPT}</pre>
        </MoreRows>
        <Row
          title={t("Gem instructions")}
          subtitle={t(
            "Paste into a new Gem on gemini.google.com so Gemini Web can collaborate with local agents.",
          )}
        >
          <CopyButton
            text={GEMINI_GEM_INSTRUCTIONS}
            label={t("Copy instructions")}
            t={t}
          />
        </Row>
        <MoreRows label={t("Preview Gem instructions")}>
          <pre className="settings-code-block">{GEMINI_GEM_INSTRUCTIONS}</pre>
        </MoreRows>
      </Card>
    </Section>
  );
}
