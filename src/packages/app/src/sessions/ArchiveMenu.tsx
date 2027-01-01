import type { ReactElement, ReactNode } from "react";
import { Archive, Ban, Clock } from "lucide-react";
import {
  HUDArtwork as HUDLogo,
  sessionArtworkSource,
} from "@agent-hud/hud/HUDArtwork";
import type { SessionKey } from "@agent-hud/protocol";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@agent-hud/ui/components/dropdown-menu";
import { useT } from "@agent-hud/ui/format-context";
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
          icon={
            <HUDLogo
              source={sessionArtworkSource({ source: session.source, client })}
              size={14}
              light={light}
            />
          }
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

/** One way, as it stands: done at once, later (a clock by its name), still
 * asked about (its line breathes), or not to be chosen (dimmed, and marked at
 * its end). Its line is to be read in every state, so it is never dimmed. */
function Way({
  way: { label, lines, state },
  icon,
  onChoose,
}: {
  way: ArchiveWay;
  icon: ReactNode;
  onChoose: () => void;
}) {
  const t = useT();
  const cannot = state === "cannot";
  return (
    <DropdownMenuItem
      className={`items-start text-xs data-[disabled]:pointer-events-auto data-[disabled]:opacity-100 ${cannot ? "cursor-not-allowed" : ""}`}
      disabled={cannot || state === "asking"}
      onSelect={onChoose}
    >
      <span
        className={`mt-px grid size-3.5 shrink-0 place-items-center ${cannot ? "opacity-35 grayscale" : ""}`}
      >
        {icon}
      </span>
      <span className="min-w-0 flex-1 wrap-anywhere">
        <span className={cannot ? "text-muted-foreground/60" : undefined}>
          {label}
        </span>
        {state === "waits" && (
          <>
            {" "}
            <Clock
              role="img"
              aria-label={t("Later")}
              className="ml-0.5 inline size-3 -translate-y-px"
            />
          </>
        )}
        {lines.map((line) => (
          <span
            key={line}
            className={`mt-0.5 block text-[11px] text-muted-foreground ${state === "asking" ? "breathes" : ""}`}
          >
            {line}
          </span>
        ))}
      </span>
      {cannot && (
        <Ban
          role="img"
          aria-label={t("Unavailable")}
          className="mt-px size-3.5 opacity-70"
        />
      )}
    </DropdownMenuItem>
  );
}
