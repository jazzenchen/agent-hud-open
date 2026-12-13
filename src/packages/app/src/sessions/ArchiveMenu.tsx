import type { ReactElement, ReactNode } from "react";
import { Archive } from "lucide-react";
import { HUDArtwork as HUDLogo } from "@agent-hud/hud/HUDArtwork";
import type { SessionKey } from "@agent-hud/protocol";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@agent-hud/ui/components/dropdown-menu";
import type { SessionArchive } from "../lib/use-archive";
import { useArchiveChoice, type ArchiveWay } from "./archive-words";

/** The button that archives a session (`children`). It opens the two ways to
 * do it, its client too or Agent HUD alone, each with what it does; nothing
 * is archived before one is chosen. Where its client cannot, that way stays
 * in sight and says why. */
export function ArchiveMenu({
  session,
  client,
  archive,
  light,
  children,
}: {
  session: SessionKey & { title: string | null };
  /** The client that drives it, by name. */
  client: string;
  archive: SessionArchive;
  light: boolean;
  children: ReactElement;
}) {
  const { there, here } = useArchiveChoice()(archive.looked(session), client);
  // Asked as it is pointed at, and as it opens: its client may have started
  // or quit since.
  const look = () => void archive.look(session);
  return (
    <DropdownMenu onOpenChange={(open) => open && look()}>
      <DropdownMenuTrigger asChild onPointerEnter={look} onFocus={look}>
        {children}
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" collisionPadding={8} className="w-72">
        <Way
          way={there}
          icon={<HUDLogo source={session.source} size={14} light={light} />}
          onChoose={() => void archive.archive(session, false)}
        />
        <Way
          way={here}
          icon={<Archive className="size-3.5" />}
          onChoose={() => void archive.archive(session, true)}
        />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

function Way({
  way,
  icon,
  onChoose,
}: {
  way: ArchiveWay;
  icon: ReactNode;
  onChoose: () => void;
}) {
  return (
    <DropdownMenuItem
      // Its reason is to be read, so only its mark is dimmed.
      className="items-start text-xs data-[disabled]:opacity-100"
      disabled={!way.offered}
      onSelect={onChoose}
    >
      <span
        className={`mt-px grid size-3.5 shrink-0 place-items-center ${way.offered ? "" : "opacity-45"}`}
      >
        {icon}
      </span>
      <span className="min-w-0 wrap-anywhere">
        <span className={way.offered ? undefined : "text-muted-foreground"}>
          {way.label}
        </span>
        {way.lines.map((line) => (
          <span
            key={line}
            className={`mt-0.5 block text-[11px] text-muted-foreground ${way.asking ? "breathes" : ""}`}
          >
            {line}
          </span>
        ))}
      </span>
    </DropdownMenuItem>
  );
}
