/* A list of agents and the page of the one chosen. In a wide window the
 * list stays at the left and the page is beside it; in a narrow one the
 * list is the page, and choosing a row opens that agent's page in its
 * place, with a way back. */
import { useEffect, useState, type ReactNode } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { Switch } from "@agent-hud/ui/components/switch";
import { useT } from "@agent-hud/ui/format-context";
import { AgentLogo } from "../AgentLogo";
import { Collapsible } from "../SettingsPrimitives";
import { SkeletonPage, SkeletonRows } from "./BrandSkeleton";
import "./brands.css";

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
  /** In a quiet group of its own before "Not installed": installed, with
   * nothing for this page. */
  quiet?: boolean;
  /** A short reading at the row's end, where it has no switch. */
  value?: string | null;
  /** Instructions from the client while it waits for hook approval. */
  hookReview?: string;
  /** Other ids a link may open this agent's page by. */
  aliases?: string[];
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
  below,
  pending,
  toggle,
  switchLabel,
  quietTitle,
  loading,
  headerAction,
  children,
}: {
  items: BrandListItem[];
  /** The agent whose page a link opened. */
  first?: string | null;
  /** What stands above the list: the settings for every agent. */
  above?: ReactNode;
  below?: ReactNode;
  pending?: boolean;
  /** What a row's switch does; none on a list whose rows have none. */
  toggle?: (item: BrandListItem, on: boolean) => void;
  switchLabel?: (item: BrandListItem) => string;
  /** A control at the end of an agent's page heading. */
  headerAction?: (id: string) => ReactNode;
  /** The list is still being read: its shapes stand in for it. */
  loading?: boolean;
  /** The heading of the quiet group. */
  quietTitle?: string;
  /** The page of the agent with this id. */
  children: (id: string) => ReactNode;
}) {
  const t = useT();
  const wide = useWide();
  const [chosen, setChosen] = useState<string | null>(first ?? null);
  const present = items.filter((item) => !item.absent && !item.quiet);
  const quiet = items.filter((item) => item.quiet && !item.absent);
  const absent = items.filter((item) => item.absent);
  // Side by side, some agent's page always shows: the first, until one is
  // chosen.
  const shown =
    items.find(
      (item) => item.id === chosen || item.aliases?.includes(chosen ?? ""),
    )?.id ??
    (wide ? (present[0] ?? quiet[0] ?? absent[0])?.id : undefined) ??
    null;
  const row = (item: BrandListItem) => (
    <div
      key={item.id}
      className={`brand-row${shown === item.id ? " is-chosen" : ""}`}
    >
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
      {item.value && <span className="brand-row-value">{item.value}</span>}
      {item.on !== undefined && toggle && (
        <Switch
          aria-label={switchLabel?.(item)}
          checked={item.on}
          disabled={pending}
          onCheckedChange={(value) => toggle(item, value)}
        />
      )}
      {!wide && <ChevronRight className="brand-row-chevron" size={14} />}
    </div>
  );
  const list = (
    <div className="brand-list">
      {above}
      {loading ? (
        <SkeletonRows />
      ) : (
        <div className="settings-card brand-rows" data-guide="agents-list">
          {present.map(row)}
        </div>
      )}
      {quiet.length > 0 && quietTitle && (
        <section className="settings-section">
          <header className="settings-section-header">
            <div>
              <h2>{quietTitle}</h2>
            </div>
          </header>
          <div className="settings-card brand-rows is-absent">
            {quiet.map(row)}
          </div>
        </section>
      )}
      {absent.length > 0 && (
        // Most agents are not on any one computer: folded, unless the page
        // shown is one of theirs.
        <Collapsible
          key={absent.some((item) => item.id === shown) ? "open" : "closed"}
          title={t("Not installed")}
          summary={String(absent.length)}
          defaultOpen={absent.some((item) => item.id === shown)}
        >
          <div className="brand-rows is-absent">{absent.map(row)}</div>
        </Collapsible>
      )}
      {below}
    </div>
  );
  if (wide)
    return (
      <div className="brand-split is-wide">
        {list}
        {loading && <SkeletonPage />}
        <div className="brand-page" key={shown ?? ""} hidden={loading}>
          {shown && (
            <header className="brand-page-header">
              <AgentLogo source={shown} size={22} />
              <h2>{items.find((one) => one.id === shown)?.name}</h2>
              {headerAction && (
                <div className="brand-page-action">{headerAction(shown)}</div>
              )}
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
          {headerAction && (
            <div className="brand-page-action">{headerAction(shown)}</div>
          )}
        </header>
        {children(shown)}
      </div>
    </div>
  );
}
