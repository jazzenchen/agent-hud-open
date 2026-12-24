import { invoke } from "@tauri-apps/api/core";
import { useEffect, useEffectEvent, useState } from "react";
import { useT } from "@agent-hud/ui/format-context";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@agent-hud/ui/components/dialog";
import { SmallButton, ToggleRow } from "../SettingsControls";
import { Notice, Section } from "../SettingsPrimitives";
import { usePerform } from "../agents/use-perform";

const access = (prompt: boolean) =>
  invoke<boolean>("native_gemini_accessibility", { prompt });

export function GeminiAccess({
  enabled,
  active,
  save,
}: {
  enabled: boolean;
  active: boolean;
  save: (value: boolean) => Promise<unknown>;
}) {
  const t = useT();
  const { perform, pending, error, setError } = usePerform();
  const [step, setStep] = useState<"explain" | "waiting" | null>(null);
  const [revoked, setRevoked] = useState(false);
  const begin = () => {
    setError(null);
    setStep("explain");
  };
  const confirm = () =>
    void perform(async () => {
      if (!(await access(step === "explain"))) {
        setStep("waiting");
        return;
      }
      if (!enabled) await save(true);
      setRevoked(false);
      setStep(null);
    });
  // Returning from System Settings should finish the opt-in only while
  // the user is still waiting. A focus check never prompts macOS again.
  const onReturn = useEffectEvent(() => {
    if (step === "waiting" && !pending) confirm();
  });
  useEffect(() => {
    if (!active || (!enabled && step !== "waiting")) return;
    let live = true;
    const check = () => {
      if (step === "waiting") return onReturn();
      void access(false).then(
        (trusted) => {
          if (live) setRevoked(!trusted);
        },
        (failure) => {
          if (live) setError(String(failure));
        },
      );
    };
    if (enabled && !step) check();
    window.addEventListener("focus", check);
    return () => {
      live = false;
      window.removeEventListener("focus", check);
    };
  }, [enabled, active, step, setError]);

  const title = t("Quota and Task approval alerts");
  const instructions = t(
    "Allow Agent HUD in System Settings → Privacy & Security → Accessibility. Agent HUD checks automatically when you return.",
  );
  return (
    <>
      <Section
        footer={
          enabled
            ? t(
                "For quota, open Settings → Usage limits in Gemini in English, then refresh here. Review Task requests in Gemini.",
              )
            : undefined
        }
      >
        <ToggleRow
          title={title}
          subtitle={t(
            "Read quota and notify you when a visible Gemini Task asks for folder access. Agent HUD, connected MCP agents and paired Web and mobile clients can exchange messages through this Mac with Chat, Task and the Antigravity conversation currently open in Gemini.",
          )}
          checked={enabled}
          disabled={pending || (!active && !enabled)}
          change={(on) => (on ? begin() : void perform(() => save(false)))}
        />
      </Section>
      {enabled && active && revoked && (
        <Notice
          tone="warning"
          action={<SmallButton onClick={begin}>{t("Check again")}</SmallButton>}
        >
          {instructions}
        </Notice>
      )}
      {error && !step && <Notice tone="error">{error}</Notice>}
      <Dialog
        open={step !== null}
        onOpenChange={(open) => {
          if (!open && !pending) setStep(null);
        }}
      >
        <DialogContent className="agents-dialog" showCloseButton={false}>
          <DialogHeader>
            <DialogTitle>{title}</DialogTitle>
            <DialogDescription>
              {step === "waiting"
                ? instructions
                : t(
                    "macOS grants Accessibility access to Agent HUD across apps. This feature reads Gemini’s Usage limits, uses Reload when you refresh, and checks for folder approval buttons. Agent HUD can switch Gemini chats, send messages for connected MCP agents and paired Web and mobile clients, and save and sync these exchanges. Agent HUD never approves requests. Turning it off stops these checks. You can revoke access in System Settings.",
                  )}
            </DialogDescription>
          </DialogHeader>
          {error && <Notice tone="error">{error}</Notice>}
          <DialogFooter>
            <SmallButton disabled={pending} onClick={() => setStep(null)}>
              {t("Cancel")}
            </SmallButton>
            <SmallButton variant="default" disabled={pending} onClick={confirm}>
              {step === "waiting" ? t("Check again") : t("Continue")}
            </SmallButton>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}
