import { useState, type ReactElement } from "react";
import { Archive } from "lucide-react";
import { HUDArtwork as HUDLogo } from "@agent-hud/hud/HUDArtwork";
import type { SessionKey, SessionStanding } from "@agent-hud/protocol";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@agent-hud/ui/components/dropdown-menu";
import { useT } from "@agent-hud/ui/format-context";
import type { SessionArchive } from "../lib/use-archive";
import { useArchiveChoice } from "./archive-words";

type Archived = SessionKey & { title: string | null };

/** What archiving `session` offers, and the press that does it: where its
 * client archives it too the menu opens, elsewhere it is archived at once. */
export function useArchiveMenu(archive: SessionArchive, session: Archived) {
  const t = useT();
  const choiceOf = useArchiveChoice();
  const [open, setOpen] = useState(false);
  const looked: SessionStanding | undefined = archive.looked(session);
  const choice = choiceOf(looked);
  const look = () => archive.look(session);
  const press = async () => {
    // Asked anew all the same: its client may have started or quit since the
    // button was pointed at.
    const asked = look();
    const told = looked ?? (await asked);
    if (!told) archive.cannot(t("This session can't be archived"));
    else if (choiceOf(told)) setOpen(true);
    else void archive.archive(session, true);
  };
  return {
    choice,
    look: () => void look(),
    press: () => void press(),
    open: open && choice !== null,
    close: () => setOpen(false),
    /** What the press does, for the button to say. */
    label: looked && !choice ? t("Archive · Agent HUD only") : t("Archive"),
  };
}

/** The button that archives a session (`children`), with the two ways to do
 * it where its client archives it too: there as well, with what that does
 * said under it, or in Agent HUD alone. */
export function ArchiveMenu({
  session,
  archive,
  menu,
  light,
  children,
}: {
  session: Archived;
  archive: SessionArchive;
  menu: ReturnType<typeof useArchiveMenu>;
  light: boolean;
  children: ReactElement;
}) {
  const { choice } = menu;
  return (
    <DropdownMenu
      open={menu.open}
      onOpenChange={(open) => (open ? menu.press() : menu.close())}
    >
      <DropdownMenuTrigger
        asChild
        // A mouse opens it as it is let go of (`onClick`), not as it goes
        // down: where there is nothing to choose, this archives.
        onPointerDown={(event) => event.preventDefault()}
        onClick={menu.press}
        onPointerEnter={menu.look}
        onFocus={menu.look}
      >
        {children}
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-72">
        <DropdownMenuItem
          className="items-start text-xs"
          onSelect={() => void archive.archive(session, false)}
        >
          <span className="mt-px flex shrink-0">
            <HUDLogo source={session.source} size={14} light={light} />
          </span>
          <span className="min-w-0 wrap-anywhere">
            {choice?.there}
            {choice?.notes.map((note) => (
              <span
                key={note}
                className="mt-0.5 block text-[11px] text-muted-foreground"
              >
                {note}
              </span>
            ))}
          </span>
        </DropdownMenuItem>
        <DropdownMenuItem
          className="items-start text-xs"
          onSelect={() => void archive.archive(session, true)}
        >
          <Archive className="mt-px size-3.5" />
          {choice?.here}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
