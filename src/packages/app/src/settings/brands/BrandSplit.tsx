/* A list of agents and the page of the one chosen. In a wide window the
 * list stays at the left and the page is beside it; in a narrow one the
 * list is the page, and choosing a row opens that agent's page in its
 * place, with a way back. */
import { useEffect, useState, type ReactNode } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { Switch } from "@agent-hud/ui/components/switch";
import { useT } from "@agent-hud/ui/format-context";
import { AgentLogo } from "../AgentLogo";
import { dropAmong, Grip, moveAmong } from "../agents/Reorder";
import "./brands.css";

const dragType = "text/agent-hud-brand";

export type Dot = "green" | "orange" | "gray";

export interface BrandListItem {
  id: string;
  name: string;
  dot: Dot;
  /** What the dot stands for, for a screen reader and on hover. */
  dotLabel: string;
  /** Its switch; none for a row with nothing to turn on. */
  on?: boolean;
  /** Under "Not installed", at the list's end. */
  absent?: boolean;
  /** It has no place to move to (nothing of it is in the panel yet). */
  fixed?: boolean;
}

/** Whether the window is wide enough for the list and a page side by side. */
function useWide() {
  const query = "(min-width: 1180px)";
  const [wide, setWide] = useState(() => window.matchMedia(query).matches);
  useEffect(() => {
    const media = window.matchMedia(query);
    const changed = () => setWide(media.matches);
    media.addEventListener("change", changed);
    return () => media.removeEventListener("change", changed);
  }, []);
  return wide;
}

export function BrandSplit({
  items,
  first,
  above,
  pending,
  toggle,
  switchLabel,
  reorder,
  children,
}: {
  /** Where the list's order is the person's to set (the order of the
   * panel's blocks): the rows' ids in their new order. Rows are then
   * dragged by a handle, or moved with the arrow keys on it. */
  reorder?: (ids: string[]) => void;
  items: BrandListItem[];
  /** The agent whose page a link opened. */
  first?: string | null;
  /** What stands above the list: the settings for every agent. */
  above?: ReactNode;
  pending?: boolean;
  toggle: (item: BrandListItem, on: boolean) => void;
  switchLabel: (item: BrandListItem) => string;
  /** The page of the agent with this id. */
  children: (id: string) => ReactNode;
}) {
  const t = useT();
  const wide = useWide();
  const [chosen, setChosen] = useState<string | null>(first ?? null);
  const present = items.filter((item) => !item.absent);
  const absent = items.filter((item) => item.absent);
  // Side by side, some agent's page always shows: the first, until one is
  // chosen.
  const shown =
    items.find((item) => item.id === chosen)?.id ??
    (wide ? (present[0] ?? absent[0])?.id : undefined) ??
    null;
  const [target, setTarget] = useState<string | null>(null);
  const movable = present.filter((item) => !item.fixed).map((item) => item.id);
  const all = present.map((item) => item.id);
  const row = (item: BrandListItem) => {
    const moves =
      reorder && !item.absent && !item.fixed && movable.length > 1 && !pending;
    return (
      <div
        key={item.id}
        className={`brand-row${shown === item.id ? " is-chosen" : ""}${target === item.id ? " is-target" : ""}`}
        draggable={Boolean(moves)}
        onDragStart={(event) => event.dataTransfer.setData(dragType, item.id)}
        onDragOver={(event) => {
          if (!moves) return;
          event.preventDefault();
          setTarget(item.id);
        }}
        onDragLeave={() => setTarget(null)}
        onDragEnd={() => setTarget(null)}
        onDrop={(event) => {
          event.preventDefault();
          setTarget(null);
          const from = event.dataTransfer.getData(dragType);
          if (moves && from) reorder?.(dropAmong(all, movable, from, item.id));
        }}
      >
        {reorder && !item.absent && (
          <span className="brand-row-grip">
            {moves && (
              <Grip
                t={t}
                name={item.name}
                move={(direction) =>
                  reorder(moveAmong(all, movable, item.id, direction))
                }
              />
            )}
          </span>
        )}
        <button
          type="button"
          className="brand-row-open"
          aria-current={shown === item.id ? "true" : undefined}
          onClick={() => setChosen(item.id)}
        >
          <span
            className={`brand-dot is-${item.dot}`}
            role="img"
            aria-label={item.dotLabel}
            title={item.dotLabel}
          />
          <AgentLogo source={item.id} size={18} />
          <span className="brand-row-name">{item.name}</span>
        </button>
        {item.on !== undefined && (
          <Switch
            aria-label={switchLabel(item)}
            checked={item.on}
            disabled={pending}
            onCheckedChange={(value) => toggle(item, value)}
          />
        )}
        {!wide && <ChevronRight className="brand-row-chevron" size={14} />}
      </div>
    );
  };
  const list = (
    <div className="brand-list">
      {above}
      <div className="settings-card brand-rows">{present.map(row)}</div>
      {absent.length > 0 && (
        <section className="settings-section">
          <header className="settings-section-header">
            <div>
              <h2>{t("Not installed")}</h2>
            </div>
          </header>
          <div className="settings-card brand-rows is-absent">
            {absent.map(row)}
          </div>
        </section>
      )}
      <div className="settings-footnote">
        {t("Agents not listed here yet are under Earlier settings.")}
      </div>
    </div>
  );
  if (wide)
    return (
      <div className="brand-split is-wide">
        {list}
        <div className="brand-page" key={shown ?? ""}>
          {shown && (
            <header className="brand-page-header">
              <AgentLogo source={shown} size={22} />
              <h2>{items.find((one) => one.id === shown)?.name}</h2>
            </header>
          )}
          {shown && children(shown)}
        </div>
      </div>
    );
  if (!shown) return <div className="brand-split">{list}</div>;
  const item = items.find((one) => one.id === shown);
  return (
    <div className="brand-split">
      <div className="brand-page" key={shown}>
        <button
          type="button"
          className="settings-link brand-back"
          onClick={() => setChosen(null)}
        >
          <ChevronLeft size={14} />
          {t("Back")}
        </button>
        <header className="brand-page-header">
          <AgentLogo source={shown} size={22} />
          <h2>{item?.name}</h2>
        </header>
        {children(shown)}
      </div>
    </div>
  );
}
