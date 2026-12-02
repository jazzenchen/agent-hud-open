import { isTauri } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import type {
  Snapshot,
  AccountProfileLaunchCommand,
  AccountProfileProvider,
  AccountProfileSignInStatus,
} from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import { LinkButton, Menu, SmallButton } from "./SettingsControls";
import {
  Notice,
  Row,
  Section,
  type SettingsPaneProps,
} from "./SettingsPrimitives";
import { usePending } from "./use-pending";

export default function AccountProfiles({
  provider,
  snapshot,
  active,
  t,
  action,
}: {
  provider: AccountProfileProvider;
  snapshot: Snapshot;
  active: boolean;
  t: Translate;
  action: SettingsPaneProps["action"];
}) {
  const [status, setStatus] = useState<AccountProfileSignInStatus | null>(null);
  const [statusError, setStatusError] = useState("");
  const [revision, setRevision] = useState(0);
  const { pending, error, run } = usePending();
  const request = useRef(action);
  request.current = action;
  const homes =
    (provider === "claude"
      ? snapshot.settings.claudeHomes
      : snapshot.settings.codexHomes) ?? [];
  const identities = snapshot.accounts
    ?.filter((account) => account.provider === provider)
    .map(({ id, label }) => [id, label]);
  const profileInputs = JSON.stringify([homes, identities]);
  const available = !!status && status.signInAvailable !== false;
  const signingIn = status?.state === "signing_in";
  const canCancel = signingIn || status?.state === "completed";

  useEffect(() => {
    if (!active || pending) return;
    let live = true;
    let timer: ReturnType<typeof setTimeout>;
    async function readStatus() {
      try {
        const next = (await request.current("account_profile_sign_in_status", {
          provider,
        })) as AccountProfileSignInStatus;
        if (!live) return;
        setStatus(next);
        setStatusError(next.state === "completed" ? (next.error ?? "") : "");
        if (next.state === "signing_in") timer = setTimeout(readStatus, 1000);
        if (next.added) await request.current("snapshot");
      } catch (failure) {
        if (live) setStatusError(String(failure));
      }
    }
    void readStatus();
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [provider, profileInputs, active, pending, revision]);

  const [selected, setSelected] = useState("");
  // An imported folder can be removed while the pane is open.
  const home = homes.includes(selected) ? selected : "";
  const [result, setResult] = useState<{
    home: string;
    command?: string;
    shell?: AccountProfileLaunchCommand["shell"];
    error?: string;
  } | null>(null);
  const [copyState, setCopyState] = useState<"idle" | "copied" | "manual">(
    "idle",
  );
  useEffect(() => {
    if (!active || !available) return;
    let live = true;
    setCopyState("idle");
    void request
      .current("account_profile_launch_command", {
        provider,
        home: home || null,
      })
      .then(
        (value) => {
          if (live)
            setResult({
              home,
              ...(value as AccountProfileLaunchCommand),
            });
        },
        (failure) => {
          if (live) setResult({ home, error: String(failure) });
        },
      );
    return () => {
      live = false;
    };
  }, [active, available, provider, home]);
  const command = result?.home === home ? result.command : undefined;
  const field = useRef<HTMLInputElement>(null);
  function copyCommand() {
    if (!command) return;
    // A direct click retains clipboard activation in the desktop webview.
    field.current?.select();
    const fallback = () =>
      setCopyState(document.execCommand("copy") ? "copied" : "manual");
    if (navigator.clipboard) {
      void navigator.clipboard
        .writeText(command)
        .then(() => setCopyState("copied"), fallback);
    } else {
      fallback();
    }
  }

  async function signIn() {
    await run(async () => {
      const method = canCancel
        ? "account_profile_sign_in_cancel"
        : "account_profile_sign_in_start";
      const next = (await action(method, {
        provider,
      })) as AccountProfileSignInStatus;
      setStatus(next);
      setRevision((value) => value + 1);
    });
  }

  const authUrl = status?.authUrl;
  return (
    <Section
      title={t("Managed accounts")}
      subtitle={t("Sign in with the official CLI in a separate folder.")}
      action={
        <SmallButton
          disabled={pending || !available}
          onClick={() => void signIn()}
        >
          {canCancel ? t("Cancel sign-in") : t("+ Sign in new account")}
        </SmallButton>
      }
    >
      {signingIn && (
        <Notice
          tone="info"
          action={
            authUrl ? (
              isTauri() ? (
                <LinkButton
                  onClick={() =>
                    void run(() => action("open_link", { url: authUrl }))
                  }
                >
                  {t("Open sign-in link")}
                </LinkButton>
              ) : (
                <LinkButton href={authUrl}>{t("Open sign-in link")}</LinkButton>
              )
            ) : undefined
          }
        >
          {t("Complete sign-in in your browser.")}
        </Notice>
      )}
      {status?.state === "failed" && status.error && (
        <Notice tone="error">{status.error}</Notice>
      )}
      {statusError && (
        <Notice
          tone="error"
          action={
            <LinkButton onClick={() => setRevision(revision + 1)}>
              {t("Retry")}
            </LinkButton>
          }
        >
          {statusError}
        </Notice>
      )}
      {error && <Notice tone="error">{error}</Notice>}
      {status?.signInAvailable === false && (
        <Notice tone="info">{t("The demo leaves this setting alone.")}</Notice>
      )}
      {available && (
        <Row
          title={t("Launch command")}
          tag={
            result?.home === home && result.shell === "powershell"
              ? "PowerShell"
              : undefined
          }
          below={
            command && (
              <div className="settings-field">
                <input
                  ref={field}
                  readOnly
                  value={command}
                  spellCheck={false}
                  aria-label={t("Launch command")}
                  onFocus={(event) => event.currentTarget.select()}
                />
                <div className="settings-actions">
                  <LinkButton onClick={copyCommand}>
                    {copyState === "copied" ? t("Copied") : t("Copy command")}
                  </LinkButton>
                </div>
                {copyState === "manual" && (
                  <Notice tone="info">
                    {t("Copy the selected command from the text field.")}
                  </Notice>
                )}
              </div>
            )
          }
        >
          <Menu
            label={t("Account folder")}
            value={home ? `home:${home}` : "default"}
            options={[
              ["default", t("Default account")],
              ...homes.map((path): [string, string] => {
                const profile = status?.profiles?.find(
                  (item) => item.settingPath === path,
                );
                return [
                  `home:${path}`,
                  profile?.label ? `${profile.label} · ${path}` : path,
                ];
              }),
            ]}
            change={(value) =>
              setSelected(value === "default" ? "" : value.slice(5))
            }
          />
        </Row>
      )}
      {result?.home === home && result.error && (
        <Notice tone="error">{result.error}</Notice>
      )}
    </Section>
  );
}
