/* What the panel shows of each agent's quota on the selected screen, and in
 * what order: a block per agent, moved by its handle, with its switch; in
 * it, each account and each window or balance with a switch, the windows
 * moved by their handles too; and whether several accounts show apart or
 * as one row. Where a quota is read from is on the Quota page. */
import { useState } from "react";
import type { NativeMethod, PanelLayout, Snapshot } from "@agent-hud/protocol";
import { Switch } from "@agent-hud/ui/components/switch";
import type { Translate } from "@agent-hud/ui/format";
import { AgentLogo } from "../AgentLogo";
import { PanelBlocks } from "../agents/PanelBlocks";
import { quotaItems } from "../agents/quota-rows";
import { QuotaAccounts } from "../agents/QuotaSources";
import { dropAmong, Grip, moveAmong } from "../agents/Reorder";
import { usePerform } from "../agents/use-perform";
import { LinkButton } from "../SettingsControls";
import { useOpenSettingsPage } from "../SettingsNavigation";
import { Notice, Row, Section } from "../SettingsPrimitives";

const dragType = "text/agent-hud-block";

export function QuotaBlocks({
  t,
  snapshot,
  action,
  layout,
  onLayout,
}: {
  t: Translate;
  snapshot: Snapshot;
  action: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
}) {
  const { pending, error, perform } = usePerform();
  const openPage = useOpenSettingsPage();
  const [target, setTarget] = useState<string | null>(null);
  // In the panel's order: the blocks the layout has placed, then the rest.
  const placed = layout.order ?? [];
  const place = (block: string) =>
    placed.includes(block) ? placed.indexOf(block) : placed.length;
  const items = quotaItems(snapshot, layout)
    .flatMap((item, index) =>
      item.block ? [{ item, block: item.block, index }] : [],
    )
    .sort((a, b) => place(a.block) - place(b.block) || a.index - b.index);
  if (!items.length) return null;
  const blocks = items.map((one) => one.block);
  // Blocks with no row here (a balance block beside a quota block) keep
  // their places after these.
  const reorder = (next: string[]) =>
    void perform(() =>
      onLayout({
        ...layout,
        order: [...next, ...placed.filter((id) => !next.includes(id))],
      }),
    );
  const show = (block: string, shown: boolean) =>
    void perform(() =>
      onLayout({
        ...layout,
        blocks: {
          ...layout.blocks,
          [block]: { ...(layout.blocks?.[block] ?? {}), hidden: !shown },
        },
      }),
    );
  return (
    <Section
      plain
      anchor="quota-blocks"
      title={t("Quota in the panel")}
      action={
        openPage && (
          <LinkButton onClick={() => openPage("quota")}>
            {t("Where each is read from")}
          </LinkButton>
        )
      }
    >
      {error && <Notice tone="error">{error}</Notice>}
      {items.map(({ item, block }) => (
        <div key={item.id} className="display-block">
          <div
            className={`settings-card${target === block ? " is-target" : ""}`}
            draggable={blocks.length > 1 && !pending}
            onDragStart={(event) => event.dataTransfer.setData(dragType, block)}
            onDragOver={(event) => {
              event.preventDefault();
              setTarget(block);
            }}
            onDragLeave={() => setTarget(null)}
            onDragEnd={() => setTarget(null)}
            onDrop={(event) => {
              event.preventDefault();
              setTarget(null);
              const from = event.dataTransfer.getData(dragType);
              if (from) reorder(dropAmong(blocks, blocks, from, block));
            }}
          >
            <Row
              icon={
                <span className="display-block-icon">
                  {blocks.length > 1 && (
                    <Grip
                      t={t}
                      name={item.name}
                      disabled={pending}
                      move={(direction) =>
                        reorder(moveAmong(blocks, blocks, block, direction))
                      }
                    />
                  )}
                  <AgentLogo source={item.id} size={18} />
                </span>
              }
              title={item.name}
            >
              <Switch
                aria-label={t("Show {{agent}} on the HUD", {
                  agent: item.name,
                })}
                checked={item.shown}
                disabled={pending}
                onCheckedChange={(value) => show(block, value)}
              />
            </Row>
          </div>
          {item.shown && (
            <div className="display-block-rows">
              <QuotaAccounts
                t={t}
                snapshot={snapshot}
                item={item}
                action={action}
                perform={perform}
                pending={pending}
                flat
              />
              <PanelBlocks
                t={t}
                snapshot={snapshot}
                source={item.source}
                layout={layout}
                onLayout={onLayout}
                perform={perform}
                pending={pending}
                own={false}
              />
            </div>
          )}
        </div>
      ))}
    </Section>
  );
}
