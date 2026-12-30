import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  ChartNoAxesColumn,
  Check,
  ChevronDown,
  CircleHelp,
  MessagesSquare,
  MoreHorizontal,
  Power,
  Settings,
} from "lucide-react";
import { toast } from "sonner";
import { Button } from "@agent-hud/ui/components/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@agent-hud/ui/components/tooltip";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@agent-hud/ui/components/dropdown-menu";
import type { NativeMethod } from "@agent-hud/protocol";
import { emit } from "@tauri-apps/api/event";
import { useT } from "@agent-hud/ui/format-context";
import appIcon from "./assets/app-icon.png";
import { guideEvents } from "./guide/use-hud-guide";

function showStatistics() {
  if (isTauri()) void invoke("open_statistics", { tab: "tokens" });
  else window.open("?window=statistics", "_blank");
}

const startTour = () => void emit(guideEvents.open, "tour");
const quit = () => void invoke("quit_app");

/** One mode selector above both lists. */
export function SidebarMode({
  inSessions,
  select,
}: {
  inSessions: boolean;
  select: (view: "sessions" | "settings") => void;
}) {
  const t = useT();
  const modes = [
    { id: "sessions", name: t("Sessions"), Icon: MessagesSquare },
    { id: "settings", name: t("Settings"), Icon: Settings },
  ] as const;
  const current = modes[inSessions ? 0 : 1];
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className="sidebar-mode"
          aria-label={current.name}
        >
          <span>{current.name}</span>
          <ChevronDown size={14} />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="min-w-40">
        {modes.map(({ id, name, Icon }) => (
          <DropdownMenuItem
            key={id}
            onSelect={() => select(id)}
            aria-current={current.id === id ? "page" : undefined}
          >
            <Icon />
            {name}
            {current.id === id && <Check className="ml-auto" />}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

export function SidebarFooter({
  productName,
  version,
}: {
  productName: string;
  version: string | null;
}) {
  const t = useT();
  return (
    <footer className="sidebar-footer">
      <div
        className="sidebar-brand"
        title={version ? `${productName} v${version}` : productName}
      >
        <img
          src={appIcon}
          alt={productName}
          width={24}
          height={24}
          draggable={false}
        />
        {version && <span className="sidebar-version">v{version}</span>}
      </div>
      <Tooltip>
        <TooltipTrigger asChild>
          <button
            type="button"
            className="sidebar-action"
            aria-label={t("Statistics…")}
            onClick={showStatistics}
          >
            <ChartNoAxesColumn size={17} />
          </button>
        </TooltipTrigger>
        <TooltipContent>{t("Statistics…")}</TooltipContent>
      </Tooltip>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            className="sidebar-action"
            data-guide="more-menu"
            aria-label={t("More options")}
            title={t("More options")}
          >
            <MoreHorizontal size={17} />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent side="top" align="end" className="min-w-40">
          <DropdownMenuItem onSelect={startTour}>
            <CircleHelp />
            {t("Getting Started…")}
          </DropdownMenuItem>
          {isTauri() && (
            <>
              <DropdownMenuSeparator />
              <DropdownMenuItem variant="destructive" onSelect={quit}>
                <Power />
                {t("Quit")}
              </DropdownMenuItem>
            </>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
    </footer>
  );
}

/** The More options menu of the Settings window. */
export function SourceMenu({
  hudVisible,
  act,
}: {
  hudVisible: boolean;
  act: (
    method: NativeMethod,
    params?: Record<string, unknown>,
  ) => Promise<unknown>;
}) {
  const t = useT();
  function toggleHUDVisibility() {
    // The menu has no place for a failure, so it shows as a toast.
    void act("set_setting", { key: "hudVisible", value: !hudVisible }).catch(
      (failure) => toast.error(String(failure)),
    );
  }
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          variant="ghost"
          size="icon"
          data-guide="more-menu"
          aria-label={t("More options")}
        >
          <MoreHorizontal size={16} />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <DropdownMenuItem onClick={showStatistics}>
          {t("Statistics…")}
        </DropdownMenuItem>
        <DropdownMenuItem onClick={startTour}>
          {t("Getting Started…")}
        </DropdownMenuItem>
        <DropdownMenuItem onClick={() => void emit(guideEvents.open, "news")}>
          {t("What’s New…")}
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem onClick={toggleHUDVisibility}>
          {hudVisible ? t("Hide HUD") : t("Show HUD")}
        </DropdownMenuItem>
        {isTauri() && (
          <>
            <DropdownMenuSeparator />
            <DropdownMenuItem onClick={quit}>{t("Quit")}</DropdownMenuItem>
          </>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
