/* On the Quota tab, under an agent's row: where its quota is read from.
 * Which way reads it, where the agent has several the person can choose
 * between, with what each came to last; which way read each account;
 * whether several accounts show apart or as one row; and the third-party
 * APIs the agent goes through. What the person chose is what is read: a
 * way that reads nothing says why, and another that would is offered, never
 * taken by itself. */
import type {
  NativeMethod,
  QuotaReadingLevel,
  QuotaWay,
  Snapshot,
} from "@agent-hud/protocol";
import {
  moneyAmount,
  snapshotLanguage,
  type Translate,
} from "@agent-hud/ui/format";
import { LinkButton, Menu, Segments, SmallButton } from "../SettingsControls";
import {
  Card,
  Footnote,
  MoreRows,
  Notice,
  Row,
  Section,
} from "../SettingsPrimitives";
import { useOpenSettingsPage } from "../SettingsNavigation";
import { choiceName, type EngineChoice } from "../brands/BrandAbilities";
import type { QuotaItem } from "./quota-rows";
import type { Perform } from "./use-perform";

interface Shared {
  t: Translate;
  snapshot: Snapshot;
  item: QuotaItem;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  perform: Perform;
  pending: boolean;
}

const AUTO = "auto";

/** A way as the menu lists it: its name, and whether it reads now. */
function wayName(t: Translate, way: QuotaWay) {
  switch (way.state) {
    case "read":
      return t("{{source}} · reads", { source: way.name });
    case "unread":
      return t("{{source}} · reads nothing", { source: way.name });
    case "notAllowed":
      return t("{{source}} · not allowed now", { source: way.name });
    default:
      return way.name;
  }
}

/** The way an agent's quota is read by: a menu where it has several, else
 * nothing. Under it, why the chosen way reads nothing, and another way that
 * does, to switch to with one click. */
export function QuotaSource({
  t,
  snapshot,
  item,
  action,
  perform,
  pending,
  flat,
}: Shared & {
  /** On the agent's own page, where Quota reading is the next row. */
  flat?: boolean;
}) {
  const sources = item.source.accountStatus?.quotaSources;
  if (!sources) return null;
  const set = (id: string) =>
    void perform(() =>
      action("set_setting", {
        key: "quotaSource",
        value: { ...(snapshot.settings.quotaSource ?? {}), [item.id]: id },
      }),
    );
  // Where the agent has more than one engine, the source is chosen by
  // engine, as on its Messages page, but apart from it.
  const engines = sources as typeof sources & {
    engineChoices?: EngineChoice[];
    engineChoice?: EngineChoice;
  };
  if (engines.engineChoices?.length)
    return (
      <Card>
        <Row title={t("Source")}>
          <Segments
            label={t("Source")}
            value={engines.engineChoice ?? "smart"}
            options={engines.engineChoices.map((one) => [
              one,
              choiceName(t, one),
            ])}
            disabled={pending}
            change={set}
          />
        </Row>
      </Card>
    );
  const chosen = sources.ways.find((way) => way.id === sources.choice);
  const other =
    chosen && chosen.state !== "read"
      ? sources.ways.find((way) => way.id !== chosen.id && way.state === "read")
      : undefined;
  const levels: Record<QuotaReadingLevel, string> = {
    off: t("Off"),
    official: t("Own app only"),
    full: t("Everything"),
  };
  return (
    <Card>
      <Row title={t("Source")}>
        <Menu
          label={t("Source")}
          value={sources.choice}
          options={[
            [AUTO, t("Automatic")],
            ...sources.ways.map((way): [string, string] => [
              way.id,
              wayName(t, way),
            ]),
          ]}
          width="auto"
          disabled={pending}
          change={set}
        />
      </Row>
      {chosen?.state === "notAllowed" && (
        <Notice tone="warning">
          {flat
            ? t("This source needs Quota reading set to {{level}}.", {
                level: levels[chosen.level],
              })
            : t(
                "This source needs Quota reading set to {{level}}, under More.",
                { level: levels[chosen.level] },
              )}
        </Notice>
      )}
      {chosen?.state === "unread" && chosen.reason && (
        <Notice tone="warning">{chosen.reason}</Notice>
      )}
      {other && (
        <Notice
          action={
            <SmallButton disabled={pending} onClick={() => set(other.id)}>
              {t("Use it")}
            </SmallButton>
          }
        >
          {t("Another source reads it: {{source}}.", { source: other.name })}
        </Notice>
      )}
    </Card>
  );
}

/** Which way read each account, in a line each; with the other ways that
 * read the same account. */
export function AccountOrigins({ t, item }: Pick<Shared, "t" | "item">) {
  const read = item.accounts.filter(
    (account) => account.readFrom && !account.merged,
  );
  if (!read.length) return null;
  return (
    <>
      {read.map((account) => {
        const values = {
          account: account.name ?? account.label ?? account.id,
          source: account.readFrom?.name ?? "",
        };
        const also = (account.alsoReadFrom ?? []).map((one) => one.name);
        return (
          <Footnote key={account.id}>
            {also.length
              ? t(
                  "{{account}}: read through {{source}}. {{others}} read it too.",
                  { ...values, others: also.join(", ") },
                )
              : t("{{account}}: read through {{source}}.", values)}
          </Footnote>
        );
      })}
    </>
  );
}

/** Several accounts of one agent: apart, or as one row that shows the most
 * used of each window, with each account's numbers behind it. Only where
 * the agent has two accounts or more. */
export function QuotaAccounts({
  t,
  snapshot,
  item,
  action,
  perform,
  pending,
  flat,
}: Shared & {
  /** On the agent's own page: each account's numbers show without a row
   * to open. */
  flat?: boolean;
}) {
  const mode = item.source.accountStatus?.quotaAccounts;
  const several = item.accounts.filter((account) => !account.merged).length > 1;
  if (!mode || !several) return null;
  const merged = item.quotas.filter((quota) => quota.merged);
  const percent = (value: number | null) =>
    value === null ? "–" : `${Math.round(value)}%`;
  const numbers = merged.map((quota) => (
    <Row
      key={quota.id}
      // By its own name: a window with no stated length is none of the
      // usual kinds.
      title={quota.name}
      subtitle={(quota.parts ?? [])
        .map(
          (part) =>
            `${part.account ?? part.accountId} ${percent(part.usedPercent)}`,
        )
        .join(" · ")}
    />
  ));
  return (
    <Card>
      <Row title={t("Several accounts")}>
        <Segments
          label={t("Several accounts")}
          value={mode}
          options={[
            ["apart", t("Show apart")],
            ["merged", t("As one row")],
          ]}
          disabled={pending}
          change={(value) =>
            void perform(() =>
              action("set_setting", {
                key: "quotaAccounts",
                value: {
                  ...(snapshot.settings.quotaAccounts ?? {}),
                  [item.id]: value,
                },
              }),
            )
          }
        />
      </Row>
      {merged.length > 0 &&
        (flat ? (
          numbers
        ) : (
          <MoreRows label={t("Each account's numbers")}>{numbers}</MoreRows>
        ))}
    </Card>
  );
}

/** The third-party APIs an agent goes through, each with its balance or why
 * there is none. Reading one the person has not agreed to is agreed to on
 * the Relays page. */
export function ThirdPartyApis({
  t,
  snapshot,
  item,
}: Pick<Shared, "t" | "snapshot" | "item">) {
  const openPage = useOpenSettingsPage();
  const apis = item.source.thirdPartyApis ?? [];
  if (!apis.length) return null;
  const relays = openPage && (
    <LinkButton onClick={() => openPage("relays")}>
      {t("API settings")}
    </LinkButton>
  );
  return (
    <Section title={t("Third-party APIs")}>
      {apis.map((api) => {
        const under = snapshot.providers.find(
          (provider) => provider.id === api.shownUnder,
        );
        const says = under
          ? t("Shown under {{agent}}", { agent: under.name })
          : api.state === "read" && api.balance
            ? t("Balance {{amount}}", {
                amount: moneyAmount(
                  api.balance.amount,
                  api.balance.currency,
                  snapshotLanguage(snapshot),
                ),
              })
            : api.state === "needsConsent"
              ? t("Not read. Allow reading it on the API page.")
              : (api.reason ??
                (api.state === "noBalance"
                  ? t("This API offers no balance that Agent HUD can read.")
                  : t("Balance not read yet")));
        return (
          <Row key={api.id} title={api.name} subtitle={says}>
            {api.state === "needsConsent" && relays}
          </Row>
        );
      })}
    </Section>
  );
}
