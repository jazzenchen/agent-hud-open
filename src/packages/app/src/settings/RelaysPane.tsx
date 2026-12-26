import { Fragment, useState, type ReactNode } from "react";
import { Info } from "lucide-react";
import { Switch } from "@agent-hud/ui/components/switch";
import {
  listSeparator,
  moneyAmount,
  snapshotLanguage,
} from "@agent-hud/ui/format";
import { useT } from "@agent-hud/ui/format-context";
import type { RelaySource } from "@agent-hud/protocol";
import { LinkButton, Menu, SmallButton, Unavailable } from "./SettingsControls";
import {
  Notice,
  Page,
  Row,
  RowValue,
  Section,
  type SettingsPaneProps,
} from "./SettingsPrimitives";
import { ApiProfileRow, ApiRename } from "./ApiProfiles";
import { RelayForm, RelayKindForm } from "./RelayForms";
import { usePending } from "./use-pending";

/**
 * The API page: every API or relay an agent goes through once, by its address, whether a client's
 * configuration names it or the owner added it by hand. Each row says where
 * it was found, which agents use it, what kind of relay it is and what it has
 * left; its switch lets Agent HUD read the balance (a relay added by hand is
 * always read, and is removed instead). The type is chosen by hand only when
 * sniffing found none, or to change that choice. A balance read with a key
 * from an agent's own settings has a row too (`ApiProfileRow`); any of them
 * can be given a name.
 */
export function RelaysPane({ snapshot, action }: SettingsPaneProps) {
  const t = useT();
  const language = snapshotLanguage(snapshot);
  const { pending, error, run: perform } = usePending();
  const [adding, setAdding] = useState(false);
  // The relay address whose type is being chosen by hand.
  const [choosing, setChoosing] = useState<string | null>(null);
  // The relay whose name is being changed.
  const [naming, setNaming] = useState<string | null>(null);
  const relays = snapshot.relays ?? [];
  const apis = snapshot.apis ?? [];
  const keyed = apis.filter((profile) => profile.vendor !== "relay");
  const profileOf = (relay: RelaySource) =>
    apis.find((profile) => profile.host === relay.provider);
  const marks = snapshot.settings.apiProfiles?.hud ?? {};
  const readings = new Set([
    ...snapshot.quotas.map((q) => q.vendor),
    ...snapshot.billing.filter((b) => !b.standalone).map((b) => b.vendor),
  ]);
  const occupied = new Set([...readings, ...Object.values(marks)]);
  const markOptions = (selected?: string): [string, string][] => [
    ["off", t("Off")],
    ...snapshot.providers
      .filter(
        ({ id, enabled }) => id === selected || (enabled && !occupied.has(id)),
      )
      .map(({ id, name }): [string, string] => [id, name]),
  ];
  const consented = snapshot.settings.relayReading ?? [];
  const agentName = (id: string) =>
    snapshot.providers.find((provider) => provider.id === id)?.name ?? id;
  const names = (ids: string[]) =>
    ids.map(agentName).join(listSeparator(language));
  const kinds: Record<string, string> = {
    newapi: "New API",
    sub2api: "Sub2API",
    openrouter: "OpenRouter",
    custom: t("Custom endpoint"),
  };
  /** Where the relay came from, next to its name. */
  const origin = (relay: RelaySource) => {
    if (relay.manual) return t("Added by hand");
    const clients = relay.clients ?? [];
    if (clients.length === 0) return undefined;
    return t("Found in {{clients}}", { clients: names(clients) });
  };
  /** Who uses it, beyond the clients its tag already names. */
  const users = (relay: RelaySource) => {
    const clients = relay.clients ?? [];
    const agents = relay.agents ?? [];
    if (relay.manual || clients.length === 0)
      return agents.length
        ? t("Used by {{agents}}", { agents: names(agents) })
        : t("Not used yet");
    const others = agents.filter((agent) => !clients.includes(agent));
    return others.length
      ? t("Also used by {{agents}}", { agents: names(others) })
      : undefined;
  };
  const kind = (relay: RelaySource) => {
    const shown = relay.chosen ?? relay.kind;
    if (!shown || !kinds[shown]) return undefined;
    return relay.chosen
      ? t("{{kind}} (chosen)", { kind: kinds[shown] })
      : kinds[shown];
  };
  /** What it has left; nothing while reading it is off. A missing balance
   * keeps its reason on hover. */
  const balance = (relay: RelaySource, agreed: boolean): ReactNode => {
    if (!agreed) return undefined;
    if (relay.balance)
      return t("Balance {{amount}}", {
        amount: moneyAmount(
          relay.balance.amount,
          relay.balance.currency,
          language,
        ),
      });
    if (relay.notice)
      return (
        <Unavailable reason={relay.notice}>
          {t("No balance")}
          <Info className="ml-1 size-3 self-center" aria-hidden />
        </Unavailable>
      );
    return t("Balance not read yet");
  };
  const facts = (relay: RelaySource) =>
    [
      relay.name || profileOf(relay)?.renamed ? relay.provider : undefined,
      users(relay),
      kind(relay),
    ]
      .filter(Boolean)
      .map((part, index) => (
        <Fragment key={index}>
          {index > 0 && " · "}
          {part}
        </Fragment>
      ));
  return (
    <Page>
      {error && <Notice tone="error">{error}</Notice>}
      <Section
        action={
          // The header's action slot is muted for counts and notes; the
          // page's main button keeps the normal text colour.
          <span className="contents text-foreground">
            <LinkButton
              disabled={pending}
              onClick={() => void perform(() => action("refresh"))}
            >
              {t("Read again")}
            </LinkButton>
            <SmallButton
              disabled={pending || adding}
              onClick={() => setAdding(true)}
            >
              {t("Add an API")}
            </SmallButton>
          </span>
        }
        footer={
          relays.some((relay) => !relay.manual)
            ? t(
                "Turn an API on to read its balance with its own key. The key stays on this computer and goes only to that API.",
              )
            : t(
                "Balances are read with each API's own key. The key stays on this computer and goes only to that API.",
              )
        }
      >
        {adding && (
          <RelayForm
            t={t}
            pending={pending}
            onCancel={() => setAdding(false)}
            onSave={(relay) =>
              void perform(() => action("add_relay_source", relay)).then(
                (saved) => {
                  if (saved) setAdding(false);
                },
              )
            }
          />
        )}
        {keyed.map((profile) => (
          <ApiProfileRow
            key={profile.id}
            t={t}
            snapshot={snapshot}
            profile={profile}
            action={action}
            pending={pending}
            perform={perform}
          />
        ))}
        {relays.map((relay) => {
          const profile = profileOf(relay);
          const mark = profile && marks[profile.id];
          const agreed = relay.manual || consented.includes(relay.provider);
          // The type is chosen by hand only when sniffing found none, or to
          // change a choice made before.
          const choosable = (relay.unrecognized || relay.chosen) && agreed;
          return (
            <Fragment key={relay.provider}>
              <Row
                title={profile?.renamed ?? relay.name ?? relay.provider}
                tag={origin(relay)}
                detail={facts(relay)}
              >
                <RowValue>{balance(relay, agreed)}</RowValue>
                {profile && naming !== relay.provider && (
                  <LinkButton
                    disabled={pending}
                    onClick={() => setNaming(relay.provider)}
                  >
                    {t("Rename")}
                  </LinkButton>
                )}
                {choosable && choosing !== relay.provider && (
                  <LinkButton
                    disabled={pending}
                    onClick={() => setChoosing(relay.provider)}
                  >
                    {relay.chosen ? t("Change type") : t("Choose type")}
                  </LinkButton>
                )}
                {relay.manual ? (
                  <SmallButton
                    disabled={pending}
                    onClick={() =>
                      void perform(() =>
                        action("remove_relay_source", { id: relay.id }),
                      )
                    }
                  >
                    {t("Remove")}
                  </SmallButton>
                ) : (
                  <Switch
                    checked={agreed}
                    disabled={pending}
                    aria-label={t("Read {{relay}}'s balance", {
                      relay: relay.provider,
                    })}
                    onCheckedChange={(value) =>
                      void perform(() =>
                        action("set_setting", {
                          key: "relayReading",
                          value: value
                            ? [...consented, relay.provider]
                            : consented.filter(
                                (host) => host !== relay.provider,
                              ),
                        }),
                      )
                    }
                  />
                )}
              </Row>
              {profile && relay.manual && !relay.agents?.length && (
                <Row
                  title={t("Balance on HUD")}
                  detail={
                    mark && readings.has(mark)
                      ? t(
                          "This icon already shows a quota or balance. Choose another icon to show this balance.",
                        )
                      : t(
                          "Choose an unused icon. This does not change where requests go or how usage is counted.",
                        )
                  }
                >
                  <Menu
                    label={t("Balance on HUD")}
                    width={164}
                    disabled={pending}
                    value={mark ?? "off"}
                    options={markOptions(mark)}
                    change={(value) =>
                      void perform(() =>
                        action("set_api_profile", {
                          id: profile.id,
                          hudAgent: value === "off" ? null : value,
                        }),
                      )
                    }
                  />
                </Row>
              )}
              {profile && naming === relay.provider && (
                <ApiRename
                  t={t}
                  profile={profile}
                  pending={pending}
                  save={(name) =>
                    void perform(() =>
                      action("set_api_profile", { id: profile.id, name }),
                    ).then((saved) => {
                      if (saved) setNaming(null);
                    })
                  }
                  onCancel={() => setNaming(null)}
                />
              )}
              {choosing === relay.provider && (
                <RelayKindForm
                  t={t}
                  pending={pending}
                  kind={relay.chosen ?? "auto"}
                  custom={relay.custom}
                  onCancel={() => setChoosing(null)}
                  onSave={(choice) =>
                    void perform(() =>
                      action("set_relay_kind", {
                        ...choice,
                        host: relay.provider,
                      }),
                    ).then((saved) => {
                      if (saved) setChoosing(null);
                    })
                  }
                />
              )}
            </Fragment>
          );
        })}
        {relays.length + keyed.length === 0 && !adding && (
          <Row muted title={t("No APIs yet")} />
        )}
      </Section>
    </Page>
  );
}
