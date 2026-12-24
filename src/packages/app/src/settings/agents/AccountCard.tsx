import { useState } from "react";
import { GripVertical } from "lucide-react";
import type { PanelBlockLayout, Quota, Snapshot } from "@agent-hud/protocol";
import { Switch } from "@agent-hud/ui/components/switch";
import {
  accountRow,
  quotaAccountKey,
  quotaRowHidden,
  quotaRowKey,
  quotaRowMatches,
  withRowShown,
} from "@agent-hud/hud/model";
import { quotaPercentLabel, type Translate } from "@agent-hud/ui/format";
import { Card, Row } from "../SettingsPrimitives";
import { dropAmong, Grip, moveAmong, ReorderButtons } from "./Reorder";
import { grabReorder } from "./pointer-reorder";
import { accountLine } from "./ClientSections";
import { mergedFrom } from "./steps";

/** One account's card: the account, then its quota windows, which can be
 * dragged or moved with the arrows within the account. */
export function AccountCard({
  t,
  snapshot,
  account,
  accounts,
  profile,
  windows,
  windowOrder,
  block,
  changeBlock,
  pending,
  arrange,
}: {
  /** Whether the controls that move a window are out: its grip and arrows,
   * or, with "grip", a handle alone that the arrow keys work too. */
  arrange: boolean | "grip";
  t: Translate;
  snapshot: Snapshot;
  account: string;
  accounts: string[];
  profile?: NonNullable<Snapshot["accounts"]>[number];
  windows: Quota[];
  windowOrder: string[];
  block: PanelBlockLayout;
  changeBlock: (patch: Partial<PanelBlockLayout>) => Promise<boolean>;
  pending: boolean;
}) {
  const [target, setTarget] = useState<string | null>(null);
  const accountWindows = windows.filter(
    (quota) => quotaAccountKey(quota) === account,
  );
  const ordered = windowOrder
    .map((id) => accountWindows.find((quota) => quotaRowMatches(quota, id)))
    .filter((quota): quota is Quota => Boolean(quota));
  const ids = ordered.map(quotaRowKey);
  const name =
    profile?.name ??
    accountWindows[0]?.account ??
    profile?.label ??
    t("Unknown account");
  const merged = mergedFrom(snapshot, profile);
  // By the panel's own rule where the account has windows: a merged row is
  // among a block's named accounts when any of its accounts is.
  const checked =
    !block.hidden &&
    (accountWindows.length
      ? accountWindows.some((quota) => accountRow(quota, block) !== null)
      : !(block.hiddenAccounts ?? []).includes(account) &&
        (!block.accounts?.length || block.accounts.includes(account)));

  const showAccount = (show: boolean) => {
    let selected = block.hidden
      ? []
      : block.accounts?.length
        ? [...block.accounts]
        : [...accounts];
    selected = show
      ? [...new Set([...selected, account])]
      : selected.filter((id) => id !== account);
    void changeBlock({
      accounts: block.accounts?.length ? selected : undefined,
      hiddenAccounts: show
        ? (block.hiddenAccounts ?? []).filter((id) => id !== account)
        : [...new Set([...(block.hiddenAccounts ?? []), account])],
      hidden: false,
    });
  };

  return (
    <Card>
      <Row
        title={name}
        tag={merged ? t("Merged") : undefined}
        subtitle={accountLine(profile?.planLabel ?? profile?.plan, merged)}
      >
        <Switch
          checked={checked}
          disabled={pending}
          aria-label={t("Show account {{name}}", { name })}
          onCheckedChange={showAccount}
        />
      </Row>
      {ordered.map((window, index) => {
        const id = quotaRowKey(window);
        return (
          <div
            key={id}
            className={`${arrange ? "agents-draggable" : ""}${target === id ? " is-target" : ""}`}
            data-reorder-item={arrange && ids.length > 1 ? id : undefined}
            style={
              arrange && ids.length > 1 ? { userSelect: "none" } : undefined
            }
            onPointerDown={
              arrange
                ? (event) =>
                    grabReorder(event, {
                      items: ids,
                      source: id,
                      disabled: pending,
                      container: event.currentTarget.parentElement,
                      onTarget: setTarget,
                      onDrop: (to) =>
                        void changeBlock({
                          rows: dropAmong(windowOrder, ids, id, to),
                        }),
                    })
                : undefined
            }
          >
            <Row
              icon={
                arrange === "grip" ? (
                  ordered.length > 1 ? (
                    <Grip
                      t={t}
                      name={window.name}
                      disabled={pending}
                      move={(direction) =>
                        void changeBlock({
                          rows: moveAmong(windowOrder, ids, id, direction),
                        })
                      }
                    />
                  ) : undefined
                ) : arrange ? (
                  <GripVertical size={13} className="agents-grip" />
                ) : undefined
              }
              title={window.name}
              tag={
                window.resetAt && Date.parse(window.resetAt) <= Date.now()
                  ? "--"
                  : quotaPercentLabel(
                      window.usedPercent,
                      snapshot.settings.quotaDisplay,
                    )
              }
            >
              {arrange === true && (
                <ReorderButtons
                  t={t}
                  name={window.name}
                  first={index === 0}
                  last={index === ordered.length - 1}
                  disabled={pending}
                  move={(direction) =>
                    void changeBlock({
                      rows: moveAmong(windowOrder, ids, id, direction),
                    })
                  }
                />
              )}
              <Switch
                checked={!quotaRowHidden(window, block.hiddenRows ?? [])}
                disabled={pending}
                aria-label={t("Show {{name}}", { name: window.name })}
                onCheckedChange={(show) =>
                  void changeBlock({
                    hiddenRows: show
                      ? withRowShown(block.hiddenRows ?? [], window, windows)
                      : [...new Set([...(block.hiddenRows ?? []), id])],
                  })
                }
              />
            </Row>
          </div>
        );
      })}
    </Card>
  );
}
