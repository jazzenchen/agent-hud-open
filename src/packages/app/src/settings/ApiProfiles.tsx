/* The API page's rows for balances read with a key found in an agent's
 * configuration, and what the person does with any API there: give it a
 * name, say it is the same account as another, or set it apart again. A key
 * is never shown. */
import { useState } from "react";
import type { ApiProfile, NativeMethod, Snapshot } from "@agent-hud/protocol";
import {
  moneyAmount,
  snapshotLanguage,
  type Translate,
} from "@agent-hud/ui/format";
import { LinkButton, Menu, SmallButton, Unavailable } from "./SettingsControls";
import { FormActions, InlineForm, TextInput } from "./SettingsFields";
import { Row, RowValue } from "./SettingsPrimitives";

type Action = (
  method: NativeMethod,
  params?: Record<string, unknown>,
) => Promise<unknown>;
type Perform = (work: () => Promise<unknown>) => Promise<boolean>;

/** What the person calls an API. */
export function apiName(profile: ApiProfile) {
  return profile.renamed ?? profile.name;
}

/** The name of an account or an API by its id. */
function nameOf(snapshot: Snapshot, id: string) {
  const profile = (snapshot.apis ?? []).find((one) => one.id === id);
  if (profile) return apiName(profile);
  const account = (snapshot.accounts ?? []).find((one) => one.id === id);
  return account?.label ?? id;
}

/** A new name for an API; empty gives it its own name back. */
export function ApiRename({
  t,
  profile,
  pending,
  save,
  onCancel,
}: {
  t: Translate;
  profile: ApiProfile;
  pending: boolean;
  save: (name: string | null) => void;
  onCancel: () => void;
}) {
  // The box opens with the name it has now; its own name, or none, gives
  // that one back.
  const [name, setName] = useState(apiName(profile));
  const typed = name.trim();
  return (
    <InlineForm
      onSubmit={() => save(typed && typed !== profile.name ? typed : null)}
    >
      <Row title={t("Name")}>
        <TextInput
          label={t("Name")}
          value={name}
          change={setName}
          placeholder={profile.name}
          autoFocus
        />
      </Row>
      <FormActions
        t={t}
        pending={pending}
        ready
        submit={t("Save")}
        onCancel={onCancel}
      />
    </InlineForm>
  );
}

/** The accounts and APIs of the same vendor one can be merged into. */
function targets(snapshot: Snapshot, profile: ApiProfile) {
  const apis = snapshot.apis ?? [];
  const merged = new Set(
    apis.filter((one) => one.mergedInto).map((one) => one.id),
  );
  return (snapshot.accounts ?? [])
    .filter(
      (account) =>
        account.provider === profile.vendor &&
        account.id !== profile.id &&
        !merged.has(account.id),
    )
    .map((account): [string, string] => [
      account.id,
      nameOf(snapshot, account.id),
    ]);
}

/** One balance read with a key: its name, who uses it, what it has left,
 * and whether it is the same account as another. */
export function ApiProfileRow({
  t,
  snapshot,
  profile,
  action,
  pending,
  perform,
}: {
  t: Translate;
  snapshot: Snapshot;
  profile: ApiProfile;
  action: Action;
  pending: boolean;
  perform: Perform;
}) {
  const language = snapshotLanguage(snapshot);
  const [editing, setEditing] = useState<"name" | "merge" | null>(null);
  const others = profile.mergedInto ? [] : targets(snapshot, profile);
  const [into, setInto] = useState<string | null>(null);
  const target = into ?? profile.sameAs?.id ?? others[0]?.[0] ?? "";
  // Set apart, its own balance is read again at once, so what is said of
  // it (the same balance as another) does not wait for the next reading.
  const set = (change: Record<string, unknown>) =>
    void perform(async () => {
      await action("set_api_profile", { id: profile.id, ...change });
      if (change.mergedInto === null) await action("refresh");
    }).then((saved) => {
      if (saved) setEditing(null);
    });
  const left = profile.mergedInto ? undefined : profile.balance ? (
    t("Balance {{amount}}", {
      amount: moneyAmount(
        profile.balance.amount,
        profile.balance.currency,
        language,
      ),
    })
  ) : profile.reason ? (
    <Unavailable reason={profile.reason}>
      {t("Balance not read yet")}
    </Unavailable>
  ) : (
    t("Balance not read yet")
  );
  return (
    <>
      <Row
        title={apiName(profile)}
        tag={t("Found in an agent's settings")}
        subtitle={profile.renamed ? profile.name : undefined}
        detail={
          profile.mergedInto
            ? t("Merged into {{name}}: its figures are the ones shown.", {
                name: nameOf(snapshot, profile.mergedInto),
              })
            : profile.sameAs
              ? t("Same balance as {{name}}: perhaps the same account.", {
                  name: nameOf(snapshot, profile.sameAs.id),
                })
              : undefined
        }
      >
        <RowValue>{left}</RowValue>
        {editing === null && (
          <LinkButton disabled={pending} onClick={() => setEditing("name")}>
            {t("Rename")}
          </LinkButton>
        )}
        {profile.mergedInto ? (
          <SmallButton
            disabled={pending}
            onClick={() => set({ mergedInto: null })}
          >
            {t("Set apart")}
          </SmallButton>
        ) : (
          others.length > 0 &&
          editing === null && (
            <SmallButton disabled={pending} onClick={() => setEditing("merge")}>
              {t("Merge…")}
            </SmallButton>
          )
        )}
      </Row>
      {editing === "name" && (
        <ApiRename
          t={t}
          profile={profile}
          pending={pending}
          save={(name) => set({ name })}
          onCancel={() => setEditing(null)}
        />
      )}
      {editing === "merge" && (
        <InlineForm onSubmit={() => set({ mergedInto: target })}>
          <Row
            title={t("The same account as")}
            subtitle={t(
              "Its balance is then shown once, with every agent that uses it.",
            )}
          >
            <Menu
              label={t("The same account as")}
              value={target}
              options={others}
              width="auto"
              disabled={pending}
              change={setInto}
            />
          </Row>
          <FormActions
            t={t}
            pending={pending}
            ready={Boolean(target)}
            submit={t("Merge")}
            onCancel={() => setEditing(null)}
          />
        </InlineForm>
      )}
    </>
  );
}
