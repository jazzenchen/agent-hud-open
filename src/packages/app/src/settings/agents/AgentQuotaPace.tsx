/* How often one agent's quota is read on its own (`quotaPace`): one slider
 * from 15 s to an hour, with "only on refresh" at the right, and a switch
 * for the random spread that moves each reading a little later. An agent is
 * read one way at a time; the slider is that way's clock (its own schedule,
 * or the Claude desktop app's sign-in, or Antigravity's agy /usage), as
 * Core names it with its pace and default (agents `pace::clock_of`). An
 * agent with none shows nothing. */
import { useEffect, useState } from "react";
import type {
  NativeMethod,
  Provider,
  QuotaPace,
  QuotaPaceStep,
  Snapshot,
} from "@agent-hud/protocol";
import { Slider } from "@agent-hud/ui/components/slider";
import { Switch } from "@agent-hud/ui/components/switch";
import type { Translate } from "@agent-hud/ui/format";
import { Notice, Row, Section } from "../SettingsPrimitives";
import type { Perform } from "./use-perform";

const STEPS: QuotaPaceStep[] = [
  "15s",
  "30s",
  "1m",
  "3m",
  "5m",
  "15m",
  "30m",
  "1h",
  "manual",
];
/** The steps that may read faster than a vendor lets a program. */
const FAST: QuotaPaceStep[] = ["15s", "30s"];

export function AgentQuotaPace({
  t,
  snapshot,
  source,
  action,
  perform,
  pending,
}: {
  t: Translate;
  snapshot: Snapshot;
  source: Provider;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  perform: Perform;
  pending: boolean;
}) {
  const clocks = source.quotaPace;
  if (!clocks?.length) return null;
  const saved = snapshot.settings.quotaPace ?? {};
  const save = (clock: string, change: Partial<QuotaPace>) =>
    void perform(() =>
      action("set_setting", {
        key: "quotaPace",
        value: { ...saved, [clock]: { ...saved[clock], ...change } },
      }),
    );
  return (
    <Section title={t("How often it is read")}>
      {clocks.map((clock) => (
        <Clock
          key={clock.id}
          t={t}
          clock={clock}
          own={clock.id === source.id}
          disabled={pending}
          save={(change) => save(clock.id, change)}
        />
      ))}
    </Section>
  );
}

function Clock({
  t,
  clock,
  own,
  disabled,
  save,
}: {
  t: Translate;
  clock: QuotaPace & { id: string; default: QuotaPace };
  own: boolean;
  disabled: boolean;
  save: (change: Partial<QuotaPace>) => void;
}) {
  const names: Record<QuotaPaceStep, string> = {
    "15s": t("15 s"),
    "30s": t("30 s"),
    "1m": t("1 min"),
    "3m": t("3 min"),
    "5m": t("5 min"),
    "15m": t("15 min"),
    "30m": t("30 min"),
    "1h": t("1 h"),
    manual: t("On refresh"),
  };
  // Dragged, the step shows at once; it is saved where it is let go.
  const [index, setIndex] = useState(STEPS.indexOf(clock.every));
  useEffect(() => setIndex(STEPS.indexOf(clock.every)), [clock.every]);
  const step = STEPS[index] ?? clock.every;
  const title =
    clock.id === "claude.desktop"
      ? t("Through the Claude desktop app's sign-in")
      : clock.id === "antigravity.usage"
        ? t("The Antigravity CLI's /usage")
        : own
          ? t("On its own")
          : clock.id;
  const what =
    step === "manual"
      ? t("Read only when you press refresh.")
      : t("Read every {{step}}, a little sooner while the agent works.", {
          step: names[step],
        });
  const usual = t("Default: {{step}}.", { step: names[clock.default.every] });
  return (
    <>
      <Row
        title={title}
        subtitle={`${what} ${usual}`}
        below={
          <div className="settings-pace">
            <Slider
              aria-label={title}
              min={0}
              max={STEPS.length - 1}
              step={1}
              value={[index]}
              disabled={disabled}
              onValueChange={(values) => setIndex(values[0])}
              onValueCommit={(values) => {
                const next = STEPS[values[0]];
                if (next && next !== clock.every) save({ every: next });
              }}
              className="settings-pace-slider"
            />
            <div className="settings-pace-ends" aria-hidden>
              <span>{names["15s"]}</span>
              <span>{names.manual}</span>
            </div>
          </div>
        }
      >
        <output className="settings-pace-value">{names[step]}</output>
      </Row>
      {clock.id === "antigravity.usage" && step !== "manual" && (
        <Notice tone="warning">
          {t(
            "We recommend refreshing manually. Automatic checks require the agy usage command. On older versions, a manual refresh may open Google sign-in or interrupt a running session.",
          )}
        </Notice>
      )}
      {FAST.includes(step) && (
        <Notice tone="warning">
          {t(
            "Reading this often may make the service limit or refuse Agent HUD's requests.",
          )}
        </Notice>
      )}
      {step !== "manual" && (
        <Row
          title={t("Spread readings at random")}
          subtitle={t(
            "Moves each reading a little later, so agents and the vendor's clock are not met at the same moment.",
          )}
        >
          <Switch
            aria-label={t("Spread readings at random")}
            checked={clock.spread}
            disabled={disabled}
            onCheckedChange={(spread) => save({ spread })}
          />
        </Row>
      )}
    </>
  );
}
